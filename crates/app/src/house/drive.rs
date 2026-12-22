use eravon_literals::json::{read, In, Out};

use crate::action::{Action as Fam, Applied};
use crate::house::act::Act;
use crate::house::action::Action;
use crate::house::i18n::Lang;
use crate::house::seam;
use crate::shell::Shell;

mod cli;
pub(crate) mod fam;
mod gate;
mod menu;
mod wizard;

pub struct Run<'a> {
    pub data: &'a str,
    pub lang: Lang,
    pub budget_ms: u64,
    pub now: u64,
    pub door_tallied: std::cell::Cell<usize>,
    pub registries: Vec<String>,
    pub home: String,
    pub passcode: Option<String>,
}

pub struct Driven {
    pub shell: Shell,
    pub path: String,
    pub first: Out,
    pub write: Out,
    pub gate: Out,
    pub menu: Out,
    pub shown: Vec<crate::secret::Secret>,
}

struct Drive {
    gate: gate::Gate,
    menu: Option<menu::Menu>,
    wiz: wizard::Wiz,
    #[cfg(feature = "desktop")]
    win: Option<crate::window::house::windrive::WinDrive>,
    shown: Vec<crate::secret::Secret>,
}

static CLOCK: std::sync::Mutex<Option<(usize, String, std::time::Instant)>> = std::sync::Mutex::new(None);

pub const STEP_SPANS: u64 = 3;

fn clock_on(i: usize, what: &str) {
    *CLOCK.lock().unwrap_or_else(|e| e.into_inner()) = Some((i, what.to_string(), std::time::Instant::now()));
}

fn clock_off() {
    *CLOCK.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn watch(budget_ms: u64, then: impl Fn(String) + Send + 'static) -> Result<(), String> {
    crate::task::start_named("drive-clock", move || loop {
        std::thread::sleep(std::time::Duration::from_millis(50));
        overdue_then(budget_ms, &then);
    })
    .map(|_| ())
    .map_err(|e| format!("驱动门的钟起不来:{e}"))
}

pub fn overdue_then(budget_ms: u64, then: impl FnOnce(String)) {
    let g = CLOCK.lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(feature = "desktop")]
    let backstop = crate::window::house::windrive::SETTLE_SECS;
    #[cfg(not(feature = "desktop"))]
    let backstop = 0;
    let limit = std::time::Duration::from_millis(budget_ms.max(1).saturating_mul(STEP_SPANS)) + std::time::Duration::from_secs(backstop);
    if let Some((i, what, at)) = g.as_ref() {
        if at.elapsed() >= limit {
            let said = if *i == 0 { "开局解锁".to_string() } else { format!("第 {i} 步 {what}") };
            then(format!("{said} 过了步单预算({budget_ms} 毫秒 × {STEP_SPANS},加窗步落定上限 {backstop} 秒),没有回来;驱动门按自己的钟收场"));
        }
    }
}

pub type Own<'a> = &'a mut dyn FnMut(&mut Shell, &str, &In) -> Option<Result<String, String>>;

pub fn run(script: &[u8], r: &Run<'_>) -> Result<Driven, String> {
    run_with(script, r, &mut |_, _, _| None)
}

pub fn run_with(script: &[u8], r: &Run<'_>, own: Own<'_>) -> Result<Driven, String> {
    let out = run_steps(script, r, own);
    clock_off();
    out
}

fn run_steps(script: &[u8], r: &Run<'_>, own: Own<'_>) -> Result<Driven, String> {
    crate::notifier::stand_in_notifier();
    let doc = read(script).map_err(|e| format!("脚本不是一份读得动的 JSON:{e}"))?;
    let steps = match doc.get("steps") {
        Some(In::Arr(a)) => a.clone(),
        _ => return Err("脚本上要有一张 steps 表".to_string()),
    };
    crate::house::i18n::set(r.lang);
    clock_on(0, "unlock");
    let booted = booted(r);
    clock_off();
    let mut sh = booted?;
    crate::house::notice::log::turn(&mut sh);
    let mut d = Drive { gate: gate::Gate::default(), menu: None, wiz: wizard::Wiz::default(), #[cfg(feature = "desktop")] win: None, shown: Vec::new() };
    for (i, st) in steps.iter().enumerate() {
        let what = st.get("do").and_then(|x| x.as_str()).ok_or_else(|| format!("第 {} 步上没有 do", i + 1))?;
        clock_on(i + 1, what);
        if let Some(said) = own(&mut sh, what, st) {
            said?;
            if st.get("hold").and_then(|x| x.as_str()) != Some("true") {
                settle(&mut sh, r.budget_ms);
            }
            continue;
        }
        let act = Action::of(what).ok_or_else(|| if d.windowed() { format!("窗步认不出:{what}") } else { format!("脚本上认不出这一步:{what}") })?;
        #[cfg(feature = "desktop")]
        if let Some(w) = d.win.as_mut() {
            let say = w.step(act, st)?;
            w.shell_mut().desk.tr.push(act, eravon_literals::trace::Feature::H1, say);
            continue;
        }
        #[cfg(feature = "desktop")]
        if act == Action::Win {
            let pass = st.get("passcode").and_then(|x| x.as_str()).map(str::to_string).or_else(|| r.passcode.clone());
            let shell = std::mem::replace(&mut sh, boot_bare());
            let mut w = crate::window::house::windrive::WinDrive::start(shell, pass.as_deref())?;
            w.shell_mut().desk.tr.push(act, eravon_literals::trace::Feature::H1, "起窗".into());
            d.win = Some(w);
            continue;
        }
        let before = sh.desk.tr.taken;
        let say = d.step(&mut sh, r, act, st)?;
        if st.get("hold").and_then(|x| x.as_str()) != Some("true") {
            settle(&mut sh, r.budget_ms);
            if act.name().starts_with("set-") {
                let (data, env) = (sh.desk.data.clone(), crate::house::settings::Env { home: sh.desk.sh.seller.field.home.clone() });
                if let Some(st) = sh.desk.sh.seller.settings.as_mut() {
                    st.reload(&data, &env);
                }
            }
        }
        crate::house::notice::log::turn(&mut sh);
        let fresh = (sh.desk.tr.taken - before) as usize;
        let own = sh.desk.tr.steps.iter().rev().take(fresh).any(|x| x.what == act.name());
        if !own {
            sh.desk.tr.push(act, feature_of(&sh, act), say);
        }
    }
    clock_on(steps.len() + 1, "finish");
    #[cfg(feature = "desktop")]
    if let Some(w) = d.win.take() {
        sh = w.finish();
    }
    clock_off();
    let path = sh.desk.tr.save(r.data)?;
    let first = d.wiz.rows(&sh);
    let write = write_rows(&sh);
    let gate = d.gate.rows(&sh);
    let menu = d.menu.as_ref().map_or(Out::O(Vec::new()), menu::Menu::rows);
    Ok(Driven { shell: sh, path, first, write, gate, menu, shown: d.shown })
}

pub(crate) fn booted(r: &Run<'_>) -> Result<Shell, String> {
    eravon_vault::records::bind(r.data).map_err(|f| format!("{} · {}", f.said(), f.tail()))?;
    boot(r, false, None)
}

pub(crate) fn booted_one_on(r: &Run<'_>, chain: Option<u64>) -> Result<Shell, String> {
    eravon_vault::records::bind(r.data).map_err(|f| format!("{} · {}", f.said(), f.tail()))?;
    boot(r, true, chain)
}

fn boot(r: &Run<'_>, one_act: bool, reads_only: Option<u64>) -> Result<Shell, String> {
    let mut sh = boot_bare();
    sh.desk.one_act = one_act;
    sh.desk.reads_only = reads_only;
    sh.desk.data = r.data.to_string();
    sh.desk.session = eravon_vault::session::Session::locked(r.data);
    sh.desk.clock = Some(r.now);
    sh.desk.sh.at(std::time::Duration::from_secs(r.now).as_millis() as u64);
    sh.desk.sh.seller.field.registries = r.registries.clone();
    crate::house::orders::inject(&r.registries);
    if !r.home.is_empty() {
        sh.desk.sh.seller.field.home = seam::user_home(&r.home);
    }
    let _ = crate::action::start(&mut sh);
    if let Some(l) = sh.speaks() {
        crate::lang::set(l);
    }
    if let Some(p) = &r.passcode {
        match applied(&mut sh, Fam::Unlock { pin: crate::secret::Secret::of(p) }) {
            Applied::Unlocked => {}
            Applied::Trouble(f) => return Err(format!("开局口令没过:{} · {}", f.said(), f.tail())),
            other => return Err(format!("开局口令没过:{other:?}")),
        }
        settle(&mut sh, r.budget_ms.max(1));
    } else if sh.unlocked() {
        sh.after_unlock();
        settle(&mut sh, r.budget_ms.max(1));
    }
    Ok(sh)
}

fn boot_bare() -> Shell {
    #[cfg(feature = "desktop")]
    return crate::window::house::shell_headless();
    #[cfg(not(feature = "desktop"))]
    return Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::find(), missing: Vec::new() });
}

impl Drive {
    fn windowed(&self) -> bool {
        #[cfg(feature = "desktop")]
        return self.win.is_some();
        #[cfg(not(feature = "desktop"))]
        return false;
    }
}

pub(crate) fn settle(sh: &mut Shell, budget_ms: u64) {
    let start = std::time::Instant::now();
    let until = start + std::time::Duration::from_millis(budget_ms.max(1));
    loop {
        let landed = sh.drain_at(start.elapsed().as_secs_f64());
        crate::house::notice::log::landed(sh, &landed);
        sh.house_tick();
        sh.goods_taken();
        let busy = sh.house_busy() || crate::task::Kind::ALL.iter().any(|k| sh.tasks.in_flight(*k)) || crate::house::audits::busy();
        if !busy || std::time::Instant::now() >= until {
            return;
        }
        if sh.house_in_flight(crate::task::Kind::Sync) {
            sh.desk.sh.idle_ticks = sh.desk.sh.idle_ticks.saturating_add(1);
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

impl Drive {
    fn step(&mut self, sh: &mut Shell, r: &Run<'_>, act: Action, st: &In) -> Result<String, String> {
        if let Some(said) = wizard::step(&mut self.wiz, sh, r, act, st) {
            return said;
        }
        if let Some(said) = gate::step(&mut self.gate, sh, r, act, st) {
            return said;
        }
        if let Some(said) = menu::step(&mut self.menu, sh, act, st) {
            return said;
        }
        if let Some(said) = cli::step(&mut self.shown, sh, act, st) {
            return said;
        }
        if act == Action::DoorWait {
            return door_wait(sh, r, st);
        }
        if matches!(act, Action::Page | Action::PageMarked) {
            return page(sh, r, act, st);
        }
        match route(sh, act.name(), st)? {
            Routed::Fam(f) => fam::applied_step(sh, act, f),
            Routed::FamFace => fam::face_step(act),
            Routed::House(a) => house_said(sh, a),
        }
    }
}

pub enum Routed {
    Fam(Fam),
    FamFace,
    House(Act),
}

pub fn route(sh: &mut Shell, name: &str, st: &In) -> Result<Routed, String> {
    let act = Action::of(name).ok_or_else(|| format!("脚本上认不出这一步:{name}"))?;
    match fam::fam_of(sh, act, st) {
        Some(Ok(Some(f))) => Ok(Routed::Fam(f)),
        Some(Ok(None)) => Ok(Routed::FamFace),
        Some(Err(e)) => Err(e),
        None => act_of(act, st).map(Routed::House),
    }
}

fn page(sh: &mut Shell, r: &Run<'_>, act: Action, st: &In) -> Result<String, String> {
    use crate::house::seller::Page;
    let to = arg(st, "to")?;
    let p = Page::of(&to).ok_or_else(|| format!("认不出这一页:{to}"))?;
    let mark = if act == Action::PageMarked { Some(arg(st, "mark")?) } else { None };
    let reading = matches!(p, None | Some(Page::Alerts | Page::Orders | Page::Wallet | Page::Export));
    settle(sh, r.budget_ms);
    if let Some(m) = &mark {
        stand_mark(m, &format!("before:{to}"))?;
    }
    let before = eravon_chain::ask::asked();
    let said = house_said(sh, act_of(act, st)?);
    settle(sh, r.budget_ms);
    sh.desk.sh.draw_asked = reading.then(|| eravon_chain::ask::asked().saturating_sub(before));
    if let Some(m) = &mark {
        stand_mark(m, &format!("after:{to}"))?;
    }
    said
}

pub(crate) fn applied(sh: &mut Shell, f: Fam) -> Applied {
    if matches!(f, Fam::CancelUpdate) && !crate::cli_local::update_cancellable(sh) {
        return Applied::Update(crate::update::Did::Nothing);
    }
    let got = crate::action::apply_settled(sh, f);
    crate::house::notice::log::applied(sh, &got);
    got
}

pub(crate) fn house_said(sh: &mut Shell, a: Act) -> Result<String, String> {
    let before = sh.desk.sh.toasts.clone();
    match applied(sh, Fam::House(a)) {
        Applied::House(said) => {
            if let Err(e) = &said {
                crate::house::notice::log::refused(sh, &before, e);
            }
            said
        }
        Applied::Trouble(f) => {
            crate::house::notice::log::refused(sh, &before, f.said());
            Err(format!("{} · {}", f.said(), f.tail()))
        }
        other => Ok(crate::house::handset::applied_name(&other)),
    }
}

fn stand_mark(control: &str, name: &str) -> Result<(), String> {
    use eravon_chain::transport::Transport as _;
    let url = eravon_chain::seam::parse_url(&format!("{}/mark", control.trim_end_matches('/'))).map_err(|e| e.detail())?;
    eravon_chain::transport::Http::with_timeout(std::time::Duration::from_secs(5)).post(&url, name.as_bytes()).map(|_| ()).map_err(|e| format!("记号 {name} 打不到 {control}:{}", e.detail()))
}

fn act_of(act: Action, st: &In) -> Result<Act, String> {
    Ok(Act { step: act, args: args_of(st)? })
}

pub(crate) fn args_of(st: &In) -> Result<Vec<(String, String)>, String> {
    let mut args: Vec<(String, String)> = Vec::new();
    if let In::Obj(m) = st {
        for (k, v) in m {
            if k == "do" {
                continue;
            }
            match v {
                In::Str(s) => args.push((k.clone(), s.clone())),
                In::Int(n) => args.push((k.clone(), n.to_string())),
                In::Bool(b) => args.push((k.clone(), b.to_string())),
                In::Arr(items) => {
                    for (i, it) in items.iter().enumerate() {
                        if let Some(s) = it.as_str() {
                            args.push((format!("{k}{i}"), s.to_string()));
                        }
                    }
                }
                _ => return Err(format!("{k} 这一栏的形认不出")),
            }
        }
    }
    Ok(args)
}

fn door_wait(sh: &mut Shell, r: &Run<'_>, st: &In) -> Result<String, String> {
    let n: usize = arg(st, "n")?.parse().map_err(|_| "n 要是要接的请求数".to_string())?;
    sh.door_sync();
    if sh.door.is_none() {
        let why = match &sh.door_shut {
            Some((_, f)) => f.said().to_string(),
            None if !sh.unlocked() => "锁着".to_string(),
            None => "本实例不是这一数据根的写者".to_string(),
        };
        return Ok(format!("door-wait · 门没开:{why}"));
    }
    let start = r.door_tallied.get().min(sh.door_answered);
    let until = std::time::Instant::now() + std::time::Duration::from_millis(r.budget_ms.max(1));
    while (sh.door_answered - start < n || sh.door_doing.is_some() || sh.desk.door_local.is_some()) && !crate::house::approve::card_held(sh) && std::time::Instant::now() < until {
        settle(sh, 20);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    r.door_tallied.set(sh.door_answered);
    match crate::house::approve::awaiting(sh) {
        Some(q) => Ok(format!("door-wait · 接了 {} 件 · 待批 {} · 旗 {}", sh.door_answered - start, q.verb, crate::house::approve::awaiting_flags(sh).join(","))),
        None => Ok(format!("door-wait · 接了 {} 件", sh.door_answered - start)),
    }
}

fn write_rows(sh: &Shell) -> Out {
    let why = |w| Out::S(write_word(sh.write_cause(w)).to_string());
    let standing = Out::S(
        match sh.writer() {
            Some(eravon_store::lock::Mode::OtherMachine) if sh.mark_unread() => MARK_UNREAD,
            w => w.map(|m| m.as_str()).unwrap_or(crate::house::vocab::BLANK),
        }
        .to_string(),
    );
    let unheld = Out::S(if sh.unheld() { "write.unheld" } else { crate::house::vocab::BLANK }.to_string());
    let lead = sh.desk.sh.on.first().map_or_else(|| crate::house::coin::here(&sh.desk.data, &sh.desk.addr), |o| o.chain);
    let chains = Out::A(sh.desk.sh.on.iter().map(|o| Out::A(vec![Out::N(o.chain), why(crate::house::shell::Write::Chain(o.chain))])).collect());
    Out::O(vec![("chain", why(crate::house::shell::Write::Chain(lead))), ("byChain", chains), ("local", why(crate::house::shell::Write::Local)), ("vault", why(crate::house::shell::Write::Vault)), ("unheld", unheld), ("writer", standing)])
}

pub const MARK_UNREAD: &str = "mark-unread";

pub fn write_word(why: Option<&'static str>) -> &'static str {
    why.unwrap_or(crate::house::vocab::BLANK)
}

fn settings_asks(m: &mut [(&'static str, Out)], n: u64) {
    if let Some((_, Out::O(page))) = m.iter_mut().find(|(k, _)| *k == "settings") {
        page.push(("logAsks", Out::N(n)));
    }
}

pub fn page_rows(sh: &Shell) -> Vec<(&'static str, Out)> {
    let mut m = sh.desk.sh.rows();
    settings_asks(&mut m, sh.settings.log_asks());
    if sh.desk.sh.addrbook.is_some() {
        m.push(("addrbook", Out::O(crate::house::shown::addrbook::shown(sh))));
    }
    if sh.desk.post.list.is_some() {
        m.push(("postMotion", sh.desk.post.motion.out()));
    }
    m
}

pub fn settings_rows(sh: &Shell) -> Vec<(&'static str, Out)> {
    let mut m = Vec::new();
    m.push(("setCard", sh.desk.set_card.as_ref().map_or(Out::Null, crate::house::cards::SetCard::out)));
    m.push((
        "chainCheck",
        match &sh.desk.chain_last {
            None => Out::Null,
            Some((chain, p)) => Out::O(vec![
                ("chainId", Out::N(*chain)),
                ("contracts", eravon_cli::deskops::chain::verdicts_out(p)),
                ("guildLane", p.guild_lane.map_or(Out::Null, Out::B)),
                ("passed", Out::B(eravon_cli::deskops::chain::passed(p))),
                ("saved", match &sh.desk.chain_saved {
                    None => Out::Null,
                    Some(Ok(_)) => Out::B(true),
                    Some(Err(s)) => s.out(),
                }),
                ("testMode", Out::B(sh.settings.test_mode())),
            ]),
        },
    ));
    let keys = &sh.machine.rest_keys.0;
    let keyed = |b: &str| eravon_chain::rest::service_key(b).is_some_and(|svc| keys.iter().any(|(k, v)| k.eq_ignore_ascii_case(&svc) && !v.is_empty()));
    let lang = crate::lang::lang();
    m.push(("homeChains", Out::A(sh.settings.chains.iter().map(|c| {
        let mut row = vec![("chainId", Out::N(c.chain_id)), ("fromBlock", Out::N(c.from_block))];
        row.extend(crate::house::shown::settings::chain_says(sh, lang, c.chain_id));
        row.extend([("name", Out::S(sh.house_chain_named(c.chain_id))), ("logIndexes", Out::A(c.log_indexes.iter().map(|x| Out::S(x.clone())).collect())), ("logIndexesIdle", Out::A(c.log_indexes.iter().filter(|u| !crate::chainx::log_index_in_use(c, u)).map(|x| Out::S(x.clone())).collect())), ("nodes", Out::A(c.nodes.iter().map(|x| Out::S(x.clone())).collect())), ("rest", Out::A(c.rest.iter().map(|b| Out::O(vec![("base", Out::S(b.clone())), ("keyHere", Out::B(keyed(b)))])).collect())), ("removable", match crate::action::chain::removable(sh, c.chain_id) {
            Ok(()) => Out::B(true),
            Err(k) => Out::S(k.word().to_string()),
        }), ("standing", Out::S(c.standing.word().to_string()))]);
        row.sort_by_key(|(k, _)| *k);
        Out::O(row)
    }).collect())));
    m
}

pub fn shell_rows(sh: &Shell) -> Vec<(&'static str, Out)> {
    vec![
        ("wizard", Out::S(sh.desk.wizard_up.unwrap_or_default().to_string())),
        ("write", write_rows(sh)),
        (
            "faults",
            Out::A(sh.faults.iter().map(|f| Out::O(vec![("code", Out::S(f.which().map(|k| k.as_str().to_string()).unwrap_or_default())), ("human", Out::S(f.human().to_string())), ("raw", Out::S(f.raw()))])).collect()),
        ),
        ("flying", Out::A(crate::task::Kind::ALL.iter().filter(|k| sh.tasks.in_flight(**k)).map(|k| Out::S(k.as_str().to_string())).collect())),
        ("routeNow", Out::S(crate::house::routing::now(sh).name())),
    ]
}

pub fn rows(d: &Driven) -> Vec<(&'static str, Out)> {
    let sh = &d.shell;
    let mut m = page_rows(sh);
    if let (Some(b), Some(slot)) = (sh.desk.sh.buyer_orders.as_ref(), m.iter_mut().find(|(k, _)| *k == "buyerOrders")) {
        slot.1 = b.rows_on(sh.desk.bo_sheet);
    }
    m.push(("queue", sh.desk.sh.queue.as_ref().map_or(Out::O(Vec::new()), |p| p.rows())));
    let lang = crate::lang::lang();
    m.push(("swap", crate::house::shown::swap::view(sh, lang).map_or(Out::Null, |v| v.out(lang))));
    m.push(("swapFlows", crate::house::swap::flows_out(sh, lang)));
    m.push(("crossKey", crate::house::cross::key_out(sh, lang)));
    m.push(("walletMore", crate::house::cross::more_out(sh, lang)));
    m.push(("walletTxs", crate::house::shown::wallet::txs_sheet_out(sh, lang)));
    m.push(("crossSheet", crate::house::cross::shown_out(sh, lang)));
    m.push(("first", d.first.clone()));
    m.push(("gate", d.gate.clone()));
    m.push(("idMenu", d.menu.clone()));
    m.extend(settings_rows(sh));
    m.push(("update", Out::O(crate::cli_local::update_rows(sh))));
    m.push(("cliPasses", cli::rows(sh, &d.shown)));
    m.push(("ethWays", Out::A(crate::house::flows::home_of(sh).into_iter().filter_map(|c| crate::house::flows::eth_way_view(sh, crate::lang::lang(), c).map(|v| crate::house::flows::eth_way_out(c, &v))).collect())));
    m.push((
        "door",
        Out::O(match crate::house::approve::awaiting(sh) {
            Some(q) => vec![
                ("flags", Out::A(crate::house::approve::awaiting_flags(sh).into_iter().map(Out::S).collect())),
                ("held", Out::S(q.verb.clone())),
                ("rows", Out::A(crate::house::shown::swap::card_rows(sh, crate::lang::lang(), &q.verb, &q.args).into_iter().map(|(k, v)| Out::O(vec![("label", Out::S(k)), ("value", Out::S(v))])).collect())),
            ],
            None => Vec::new(),
        }),
    ));
    m.extend(shell_rows(sh).into_iter().filter(|(k, _)| *k != "write"));
    m.push(("write", d.write.clone()));
    m.push(("steps", Out::N(sh.desk.tr.taken)));
    m.push(("trace", sh.desk.tr.rows()));
    m.push(("tracePath", Out::S(d.path.clone())));
    m.push(("notices", sh.desk.notices.out()));
    m.sort_by(|a, b| a.0.cmp(b.0));
    m
}

fn feature_of(sh: &Shell, act: Action) -> eravon_literals::trace::Feature {
    let what = act.name();
    if gate::is_gate(act) {
        eravon_literals::trace::Feature::H2
    } else if what.starts_with("set-") {
        eravon_literals::trace::Feature::S9
    } else if what.starts_with("pe-") || what.starts_with("pd-") || what == seam::STEP_GOODS_SEARCH {
        eravon_goods::mark::FEATURE
    } else if what.starts_with(seam::FLOW_STEP_PREFIX) {
        eravon_literals::trace::Feature::P9
    } else if what.starts_with(seam::WL_STEP_PREFIX) {
        eravon_wallet::mark::FEATURE
    } else if what == seam::STEP_EX_RUN && sh.desk.sh.export.as_ref().is_some_and(|e| e.tab == crate::house::export::Tab::Statement) {
        eravon_statement::mark::FEATURE
    } else if what.starts_with(seam::EX_STEP_PREFIX) {
        eravon_export::mark::FEATURE
    } else if what.starts_with(seam::MSG_STEP_PREFIX) || what == seam::STEP_HOME_INBOX || what.starts_with("set-messages") || what.starts_with("set-inbox-") || what.starts_with("set-files-") {
        eravon_literals::trace::Feature::M1
    } else if what.starts_with(seam::BOOK_STEP_PREFIX) {
        eravon_literals::trace::Feature::H6
    } else if what == seam::STEP_TERMS_EXPORT {
        eravon_literals::trace::Feature::A3
    } else if what.starts_with(seam::PL_STEP_PREFIX) {
        crate::house::mark::FEATURE_P1
    } else if what.starts_with(seam::BO_STEP_PREFIX) {
        crate::house::mark::FEATURE_P5
    } else {
        eravon_literals::trace::Feature::H1
    }
}

pub(super) fn arg(st: &In, key: &str) -> Result<String, String> {
    st.get(key).and_then(|x| x.as_str()).map(str::to_string).ok_or_else(|| format!("这一步上要有 {key}"))
}

pub(super) fn said_of(a: &Applied) -> String {
    match a {
        Applied::Trouble(f) => format!("拒 · {} · {}", f.which().map_or(f.class().as_str(), |k| k.as_str()), f.said()),
        other => format!("{other:?}"),
    }
}

#[cfg(test)]
mod asks_tests {
    use eravon_literals::json::Out;

    fn asks(m: &[(&'static str, Out)]) -> Option<u64> {
        match m.iter().find(|(k, _)| *k == "settings") {
            Some((_, Out::O(page))) => page.iter().find_map(|(k, v)| match (k, v) {
                (&"logAsks", Out::N(n)) => Some(*n),
                _ => None,
            }),
            _ => None,
        }
    }

    #[test]
    fn the_settings_page_answers_the_cap_the_window_and_phone_read() {
        let mut m = vec![("settings", Out::O(vec![("seat", Out::S("seller".into()))])), ("page", Out::S("settings".into()))];
        super::settings_asks(&mut m, 7);
        assert_eq!(asks(&m), Some(7), "the cap in force rides on the settings page");
        let shell = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let mut m = vec![("settings", Out::O(Vec::new()))];
        super::settings_asks(&mut m, shell.settings.log_asks());
        assert_eq!(asks(&m), Some(eravon_chain::action::ASKS_DEFAULT), "none saved: the default, as the window shows it");
        let mut m = vec![("page", Out::S("home".into()))];
        super::settings_asks(&mut m, 7);
        assert!(m.len() == 1 && asks(&m).is_none(), "no settings page open, no settings row");
    }
}

#[cfg(test)]
mod write_tests {
    use crate::house::shell::{Table, Write};
    use crate::shell::Shell;
    use eravon_literals::json::Out;

    fn row(o: &Out, k: &str) -> String {
        match o {
            Out::O(m) => match m.iter().find(|(n, _)| *n == k) {
                Some((_, Out::S(s))) => s.clone(),
                _ => panic!("no {k} row"),
            },
            _ => panic!("the write block is not an object"),
        }
    }

    fn door_chain(sh: &Shell) -> String {
        let o = super::write_rows(sh);
        let lead = sh.desk.sh.on.first().map_or(1, |o| o.chain);
        for (k, w) in [("chain", Write::Chain(lead)), ("local", Write::Local), ("vault", Write::Vault)] {
            assert_eq!(row(&o, k), super::write_word(sh.write_cause(w)), "the door's {k} row is the cause the pages and the on-chain entries read");
        }
        assert_eq!(row(&o, "unheld"), if sh.unheld() { "write.unheld" } else { crate::house::vocab::BLANK });
        row(&o, "chain")
    }

    #[test]
    fn the_write_block_at_the_door_is_the_cause_every_entry_reads() {
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let mut said = vec![door_chain(&sh)];
        sh.vault = crate::shell::Vault::Read(crate::keybox::State::Open);
        said.push(door_chain(&sh));
        sh.home = Some(crate::home::Home::open(std::env::temp_dir()).expect("the temp dir is a directory"));
        said.push(door_chain(&sh));
        sh.desk.addr = "0x00000000000000000000000000000000000000a1".to_string();
        said.push(door_chain(&sh));
        sh.desk.sh.on_mut(1).sync.table = Table::Ready;
        said.push(door_chain(&sh));
        assert_eq!(said, ["write.locked", "write.unheld", "write.noKey", "write.unread", ""], "victim: a user just unlocked whose chain is not read yet, let through by an entry while an anchor reading the door sees it held");
    }

    #[test]
    fn the_door_lists_each_chains_own_cause_and_keeps_the_first_chains_row() {
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.vault = crate::shell::Vault::Read(crate::keybox::State::Open);
        sh.home = Some(crate::home::Home::open(std::env::temp_dir()).expect("the temp dir is a directory"));
        sh.desk.addr = "0x00000000000000000000000000000000000000a1".to_string();
        sh.desk.sh.on_mut(1).sync.table = Table::Unread;
        sh.desk.sh.on_mut(11_155_111).sync.table = Table::Ready;
        let o = super::write_rows(&sh);
        assert_eq!(row(&o, "chain"), "write.unread", "the chain row stays the first chain's, as the anchors read it");
        let text = String::from_utf8(eravon_literals::json::write(&o)).expect("utf8");
        assert!(text.contains(r#""byChain":[[1,"write.unread"],[11155111,""]]"#), "victim: a two-chain user whose second chain reads while the first is down, told the second is held: {text}");
    }
}

#[cfg(test)]
mod route_tests {
    use super::{route, Routed};
    use crate::house::action::Action;
    use crate::shell::Shell;
    use eravon_literals::json::In;

    fn kind(r: &Result<Routed, String>) -> &'static str {
        match r {
            Ok(Routed::Fam(_)) => "fam",
            Ok(Routed::FamFace) => "face",
            Ok(Routed::House(_)) => "house",
            Err(_) => "fam-refused",
        }
    }

    #[test]
    fn every_step_goes_where_the_drive_door_sent_it() {
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let none = In::Obj(Vec::new());
        let mut seen = std::collections::BTreeMap::<&str, usize>::new();
        for a in Action::ALL.iter().copied() {
            let fam = super::fam::fam_of(&mut sh, a, &none);
            let got = route(&mut sh, a.name(), &none);
            let want = match fam {
                Some(Ok(Some(_))) => "fam",
                Some(Ok(None)) => "face",
                Some(Err(_)) => "fam-refused",
                None => "house",
            };
            assert_eq!(kind(&got), want, "{}", a.name());
            *seen.entry(want).or_default() += 1;
        }
        assert!(matches!(route(&mut sh, "bo-open", &none), Ok(Routed::House(a)) if a.step == Action::BoOpen));
        assert!(matches!(route(&mut sh, "set-key", &none), Ok(Routed::FamFace)));
        assert!(matches!(route(&mut sh, "set-lang", &In::Obj(vec![("v".into(), In::Str("en".into()))])), Ok(Routed::Fam(crate::action::Action::SetLang { .. }))));
        assert!(route(&mut sh, "no-such-step", &none).is_err());
        assert!(seen.get("house").is_some_and(|n| *n > 150), "{seen:?}");
    }
}
