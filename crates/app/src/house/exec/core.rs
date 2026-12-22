use super::need_seller;
use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::seller::{Page, Tone};
use crate::house::shell::{Mode, Seat, Toast};
use crate::shell::Shell;

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    Some(match a.step {
        Step::Page | Step::PageMarked => page(sh, a),
        Step::Seat => seat(sh, a),
        Step::Url => a.arg("u").map(|u| {
            sh.take_url(&u);
            sh.desk.sh.links.last().map(|(k, n)| format!("{k} · {n} 字节")).unwrap_or_default()
        }),
        Step::Word => a.arg("key").map(|key| {
            let (text, got) = crate::house::i18n::get_named(crate::lang::lang(), &key);
            sh.desk.sh.words.push((key.clone(), got, text.clone()));
            if !got {
                sh.desk.sh.toast(Toast { tone: Tone::Bad, head: format!("取不到界面词:{key}"), next: text.clone(), detail: None });
                sh.desk.tr.push(Step::I18nMiss, crate::house::i18n::FEATURE, format!("取不到 {key}"));
            }
            text
        }),
        Step::Mode => a.arg("to").and_then(|to| {
            let m = Mode::of(&to).ok_or_else(|| format!("认不出这一种页面模式:{to}"))?;
            sh.desk.sh.mode_to(m);
            Ok(crate::house::i18n::get_named(crate::lang::lang(), &format!("mode.{to}")).0)
        }),
        Step::Close => {
            sh.desk.sh.close_sheet();
            Ok(crate::house::i18n::t(crate::house::i18n::Key::ToastClose))
        }
        Step::Input => a.arg("at").and_then(|at| {
            let at = at.parse::<u64>().map_err(|_| "at 要是整数".to_string())?;
            sh.desk.sh.last_input = at;
            Ok(format!("输入 · {at}"))
        }),
        Step::Tick => a.arg("at").and_then(|at| {
            let at = at.parse::<u64>().map_err(|_| "at 要是整数".to_string())?;
            sh.desk.sh.at(std::time::Duration::from_secs(at).as_millis() as u64);
            if sh.idle_tick(sh.desk.sh.last_input as f64, at as f64) {
                return Ok(format!("{} · 闲置到时", crate::house::i18n::t(crate::house::i18n::Key::PinLockedTitle)));
            }
            sh.desk.clock = Some(at);
            if sh.watch_open(at) {
                return Ok(format!("详情自读 · {at}"));
            }
            if sh.unlocked() && !sh.covered() && !sh.house_in_flight(crate::task::Kind::Sync) && crate::house::refresh::due(sh.desk.sh.refresh_at, at, sh.desk.sh.refresh_every) {
                sh.refresh_for(crate::house::refresh::Cause::Period, None);
                return Ok(format!("周期到 · {at}"));
            }
            Ok(format!("未到时 · {at}"))
        }),
        Step::Refresh => Ok(refresh(sh)),
        Step::TimeAsk => time_ask(sh, a),
        Step::DoorApprove => door_answer(sh, true),
        Step::DoorDecline => door_answer(sh, false),
        Step::WebAnswer => a.arg("v").and_then(|v| crate::house::web::answer(sh, &v)),
        Step::WebPick => a.arg("n").and_then(|n| crate::house::web::pick(sh, &n)),
        Step::OrderExport | Step::BoExport => export_from(sh, a),
        Step::HomeOrder => home_order(sh, a),
        Step::HomeCand => a.arg("a").and_then(|c| {
            need_seller(sh)?;
            sh.desk.tr.push(Step::HomeCand, eravon_home::mark::FEATURE, c.clone());
            sh.go_page_now(Some(Page::Cands));
            crate::house::act::apply_said(sh, crate::house::act::Act::with(crate::house::action::Action::CandOpen, &[("a", &c)]));
            Ok(format!("首页判官行会那一行 · {c}"))
        }),
        Step::NoteHandle | Step::NoteCopy | Step::HomeRefresh => note(sh, a),
        Step::HomeActs => acts(sh, a),
        Step::OrderInfo => order_info(sh, a),
        _ => return None,
    })
}

fn page(sh: &mut Shell, a: &Act) -> Said {
    let to = a.arg("to")?;
    let p = Page::of(&to).ok_or_else(|| format!("认不出这一页:{to}"))?;
    let seat = sh.desk.seat();
    if let Some(pg) = p {
        match pg {
            Page::PayLink if seat != Seat::Buyer => return Err("付款链接页只在买家席".to_string()),
            Page::Orders | Page::Alerts | Page::Export | Page::Queue | Page::Settings | Page::PayLink | Page::Wallet | Page::Addrbook => {}
            _ => need_seller(sh)?,
        }
        if sh.desk.addr.is_empty() && pg != Page::Settings && pg != Page::PayLink {
            let why = crate::house::shell::current_key(&sh.desk.data, seat).err().unwrap_or_default();
            return Err(format!("这一席还没有当前钥,身份目录里的页开不了:{why}"));
        }
    }
    sh.desk.lit_flow = match (p, a.opt("flow")) {
        (Some(Page::Wallet), Some(f)) if !f.trim().is_empty() => Some(f.trim().to_string()),
        (_, Some(f)) => return Err(format!("流程号只随钱包页给:{f}")),
        _ => None,
    };
    let tab = match (p, a.opt("tab")) {
        (_, None) => None,
        (Some(Page::Orders), Some("done")) if seat == Seat::Buyer => Some(true),
        (Some(Page::Orders), Some("active")) if seat == Seat::Buyer => Some(false),
        (_, Some(v)) => return Err(format!("分段只在买家席订单页,取 active 或 done:{v}")),
    };
    let section = match (p, a.opt("section")) {
        (_, None) => None,
        (Some(Page::Settings), Some(s)) => {
            let house = crate::house::settings::Section::of(s).ok_or_else(|| format!("没有这一节:{s}"))?;
            if !house.in_seat(seat) {
                return Err(format!("这一席没有这一节:{s}"));
            }
            Some((house, crate::nav::Section::ALL.into_iter().chain(crate::nav::Own::ALL.into_iter().map(crate::nav::Section::House)).find(|x| x.as_str() == s)))
        }
        (_, Some(s)) => return Err(format!("节只随设置页给:{s}")),
    };
    if !sh.go_page_now(p) {
        return Ok(crate::house::i18n::t(crate::house::i18n::Key::GoodsAskSave));
    }
    if let Some((house, shown)) = section {
        crate::house::exec::settings::to_section(sh, Some(house))?;
        sh.desk.goto_section = shown;
    }
    if let Some(done) = tab {
        let me = sh.desk.addr.clone();
        match sh.desk.sh.buyer_orders.as_mut().filter(|b| b.fresh_for(&me) && b.rows.is_some()) {
            Some(b) => b.done_tab = done,
            None => sh.desk.bo_tab_wish = Some(done),
        }
    }
    use crate::house::i18n::Key as K;
    Ok(crate::house::i18n::t(match p {
        Some(Page::Settings) => K::NavSettings,
        Some(Page::Cands) => K::NavCands,
        Some(Page::Goods) => K::NavGoods,
        Some(Page::Orders) => K::NavOrders,
        Some(Page::Alerts) => K::NavAlerts,
        Some(Page::PayLink) => K::TaskPaylink,
        Some(Page::Wallet) => K::TaskWallet,
        Some(Page::Export) => K::IdExportGroup,
        Some(Page::Queue) => K::NavQueue,
        Some(Page::Addrbook) => K::NavAddrbook,
        None => K::NavHome,
    }))
}

fn seat(sh: &mut Shell, a: &Act) -> Said {
    let to = a.arg("to")?;
    let s = Seat::of(&to).ok_or_else(|| format!("认不出这一席:{to}"))?;
    if !switch_seat(sh, s)? {
        return Ok(crate::house::i18n::t(crate::house::i18n::Key::GoodsAskSave));
    }
    Ok(crate::house::i18n::get_named(crate::lang::lang(), &format!("seat.{to}")).0)
}

fn held_elsewhere(role: crate::roles::Role) -> Option<crate::fault::Fault> {
    let (row, _) = crate::register::now_row_listed().ok().flatten()?;
    let at = row.home(role).filter(|p| p.is_dir())?;
    let home = crate::home::Home::open(at).ok()?;
    let lock = crate::lock::take(&home).ok()?;
    (lock.mode() == crate::lock::Mode::Reader).then(|| crate::fault::Fault::known(crate::fault::Known::ReadOnly, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::Tail006, &[&lock.holder().to_string()]))))
}

pub(crate) fn switch_seat(sh: &mut Shell, s: Seat) -> Result<bool, String> {
    if s != sh.desk.seat() {
        if let Some(f) = held_elsewhere(eravon_vault::vault::role_of(s.store())) {
            return Err(format!("{} · {}", f.said(), f.tail()));
        }
        if !sh.desk.sh.go(crate::house::seller::Leave::Seat(s)) {
            return Ok(false);
        }
        if let crate::action::Applied::Trouble(f) = crate::action::apply_settled(sh, crate::action::Action::SwitchRole { to: eravon_vault::vault::role_of(s.store()) }) {
            return Err(format!("{} · {}", f.said(), f.tail()));
        }
    }
    Ok(true)
}

pub(super) fn refresh(sh: &mut Shell) -> String {
    sh.desk.sh.read_forget();
    sh.desk.catch_up_due = true;
    sh.refresh_for(crate::house::refresh::Cause::Key, None);
    if sh.desk.seat() == Seat::Buyer {
        sh.desk.bo_sweep_due = true;
        if sh.desk.sh.seller.page() == Some(Page::PayLink) {
            sh.quietly(|sh| sh.spawn_paylink_reread());
        }
    }
    if sh.house_in_flight(crate::task::Kind::Sync) {
        sh.desk.sync_asked = true;
    } else if std::mem::take(&mut sh.desk.catch_up_due) {
        sh.orders_catch_up();
    }
    sh.desk.sh.sync().table.name().to_string()
}

fn door_answer(sh: &mut Shell, go: bool) -> Said {
    let Some(verb) = crate::house::approve::awaiting(sh).map(|q| q.verb.clone()) else {
        return Ok("门 · 没有待批的请求".to_string());
    };
    if go {
        crate::house::approve::approve(sh);
        Ok(format!("门 · 同意 {verb}"))
    } else {
        crate::house::approve::decline(sh);
        sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Note, head: crate::house::i18n::t(crate::house::i18n::Key::DoorDeclined), next: String::new(), detail: None });
        Ok(format!("门 · 拒绝 {verb}"))
    }
}

fn time_ask(sh: &mut Shell, a: &Act) -> Said {
    let go = match a.arg("v")?.as_str() {
        "go" => true,
        "cancel" => false,
        other => return Err(format!("那一问只有 go 与 cancel 两键,给的是 {other}")),
    };
    let word = if go { "go" } else { "cancel" };
    let now = sh.desk.now();
    let d = &sh.desk.sh;
    let (g, o, b, p) = (d.seller.goods.as_ref().is_some_and(|x| x.ask.is_some()), d.seller.orders.as_ref().is_some_and(|x| x.open.ask.is_some()), d.buyer_orders.as_ref().is_some_and(|x| x.ask.is_some()), d.paylink.as_ref().is_some_and(|x| x.ask.is_some()));
    if g {
        let done = crate::house::i18n::t(crate::house::i18n::Key::OrdersProposalAt);
        sh.spawn_goods(move |gd, data, addr, _field, _signer| gd.ask_answer(data, addr, go, &done));
    } else if o {
        let (data, addr) = (sh.desk.data.clone(), sh.desk.addr.clone());
        sh.spawn_orders(Site::Page, true, move |mut x, _t| {
            x.ask_answer(&data, &addr, now, go);
            x
        });
    } else if b {
        sh.spawn_bo_at(Site::Page, true, move |_s, data, me, mut x| {
            x.ask_answer(data, me, now, go);
            x
        });
    } else if p {
        let (registries, data) = (sh.desk.sh.seller.field.registries.clone(), sh.desk.data.clone());
        sh.spawn_pl_act(Site::Ask, move |pl, _s, buyer, _t| pl.ask_answer(&data, buyer, &registries, now, go));
    } else {
        return Ok("那一问 · 没有待答的".to_string());
    }
    sh.desk.tr.push(Step::TimeAsk, eravon_dispute::mark::FEATURE, word.into());
    Ok(format!("那一问 · {word}"))
}

fn export_from(sh: &mut Shell, a: &Act) -> Said {
    let instance = if a.step == Step::OrderExport {
        need_seller(sh)?;
        sh.desk.sh.seller.orders.as_ref().and_then(|o| o.sel.clone()).ok_or_else(|| "先打开一单".to_string())?
    } else {
        if sh.desk.seat() != Seat::Buyer {
            return Err("买家订单详情只在买家席".to_string());
        }
        sh.desk.sh.buyer_orders.as_ref().and_then(|b| b.open.as_ref().map(|o| o.instance.clone())).ok_or_else(|| "先打开一单".to_string())?
    };
    sh.desk.tr.push(a.step, eravon_export::mark::FEATURE, instance.clone());
    sh.desk.pending_export = Some(instance.clone());
    if !sh.go_page_now(Some(Page::Export)) {
        return Ok(crate::house::i18n::t(crate::house::i18n::Key::GoodsAskSave));
    }
    Ok(format!("{} · {instance}", a.step.name()))
}

pub(crate) fn buyer_order(sh: &mut Shell, instance: &str) -> Result<(), String> {
    buyer_order_at(sh, instance, crate::house::buyer_orders::Tab::Overview)
}

pub(crate) fn buyer_order_on(sh: &mut Shell, instance: &str, chain: u64, tab: crate::house::buyer_orders::Tab) -> Result<(), String> {
    buyer_order_with(sh, instance, tab, Some(chain))
}

pub(crate) fn buyer_order_at(sh: &mut Shell, instance: &str, tab: crate::house::buyer_orders::Tab) -> Result<(), String> {
    buyer_order_with(sh, instance, tab, None)
}

fn buyer_order_with(sh: &mut Shell, instance: &str, tab: crate::house::buyer_orders::Tab, chain: Option<u64>) -> Result<(), String> {
    if !sh.desk.sh.go(crate::house::seller::Leave::Page(Some(Page::Orders))) {
        return Err(crate::house::i18n::t(crate::house::i18n::Key::GoodsAskSave));
    }
    sh.desk.goto = Some(Some(Page::Orders));
    sh.desk.bo_opening = Some(instance.to_string());
    sh.desk.bo_opening_tab = tab;
    sh.desk.bo_opening_chain = chain;
    bo_open_read(sh);
    Ok(())
}

pub(crate) fn bo_open_read(sh: &mut Shell) -> bool {
    let Some(v) = sh.desk.bo_opening.clone() else { return false };
    let (tab, chain) = (sh.desk.bo_opening_tab, sh.desk.bo_opening_chain);
    let kind = sh.kind_for(crate::task::Kind::Bo, crate::house::flow::Ask::Asked);
    let go = sh.spawn_bo_at(Site::Page, crate::house::flow::Ask::Asked, move |s, data, me, _| {
        let mut b = crate::house::buyer_orders::BOrders::load(s, data, me);
        match chain {
            Some(c) => b.open_row_on(data, me, &v, c, tab),
            None => b.open_row(data, me, &v, tab),
        }
        b
    });
    sh.desk.bo_open_owed = !go;
    if go {
        sh.desk.bo_open_kind = Some(kind);
    } else {
        sh.desk.not_started = None;
    }
    go
}

fn home_order(sh: &mut Shell, a: &Act) -> Said {
    let i = a.arg("i")?;
    let to_messages = a.opt("tab") == Some("messages");
    if let Some(l) = a.opt("line").filter(|l| !l.is_empty()) {
        sh.desk.post.line = l.to_string();
        sh.desk.post.instance.clear();
    }
    if sh.desk.addr.is_empty() {
        return Err("这一席还没有当前钥,身份目录里的页开不了".to_string());
    }
    if sh.desk.seat() == Seat::Buyer {
        sh.desk.tr.push(Step::HomeOrder, crate::house::mark::FEATURE_P8, i.clone());
        let tab = if to_messages { crate::house::buyer_orders::Tab::Messages } else { crate::house::buyer_orders::Tab::Overview };
        return match buyer_order_at(sh, &i, tab) {
            Ok(()) => Ok(format!("首页订单那一行 · {i}")),
            Err(e) if e == crate::house::i18n::t(crate::house::i18n::Key::GoodsAskSave) => Ok(e),
            Err(e) => Err(e),
        };
    }
    sh.desk.tr.push(Step::HomeOrder, eravon_home::mark::FEATURE, i.clone());
    sh.go_page_now(Some(Page::Orders));
    let go = sh.orders_open_row_at(i.clone(), to_messages);
    sh.started(go)?;
    Ok(format!("首页订单那一行 · {i}"))
}

fn acts(sh: &mut Shell, a: &Act) -> Said {
    let now = sh.desk.now();
    match a.opt("open") {
        Some("true") => sh.desk.acts = Some(crate::house::home::Find::week(now)),
        Some("false") => sh.desk.acts = None,
        _ => {
            let f = sh.desk.acts.as_mut().ok_or_else(|| "先打开更多动态".to_string())?;
            *f = crate::house::home::Find { q: a.opt("q").unwrap_or_default().to_string(), from: a.opt("from").unwrap_or_default().to_string(), to: a.opt("to").unwrap_or_default().to_string() };
        }
    }
    let say = sh.desk.acts.as_ref().map_or_else(|| "更多动态 · 收起".to_string(), |f| format!("{} · {} · {}", f.q, f.from, f.to));
    sh.desk.tr.push(Step::HomeActs, eravon_home::mark::FEATURE, say.clone());
    Ok(say)
}

fn note(sh: &mut Shell, a: &Act) -> Said {
    let (data, addr, now) = (sh.desk.data.clone(), sh.desk.addr.clone(), sh.desk.now());
    if sh.desk.seat() == Seat::Buyer {
        if a.step == Step::HomeRefresh {
            sh.spawn_bhome();
            return Ok("首页 · 重读".to_string());
        }
        let h = sh.desk.sh.buyer_home.as_mut().ok_or_else(|| "先打开首页或通知页".to_string())?;
        return match a.step {
            Step::NoteHandle => {
                let key = a.arg("key")?;
                let r = h.handle(&data, now, &key);
                sh.desk.tr.push(Step::NoteHandle, crate::house::mark::FEATURE_P8, key.clone());
                match r {
                    Ok(()) => Ok(format!("已处理 · {key}")),
                    Err(e) => {
                        sh.desk.sh.toast(Toast { tone: Tone::Bad, head: e.detail.clone(), next: String::new(), detail: Some(e.name.clone()) });
                        Err(format!("{}:{}", e.name, e.detail))
                    }
                }
            }
            _ => {
                let (key, item) = (a.arg("key")?, a.arg("item")?);
                h.copied = Some(h.item(&key, &item).ok_or_else(|| format!("通知 {key} 里没有 {item} 这一项"))?);
                Ok(format!("复制 · {item}"))
            }
        };
    }
    need_seller(sh)?;
    if a.step == Step::HomeRefresh {
        sh.spawn_home();
        return Ok("首页 · 重读".to_string());
    }
    let h = sh.desk.sh.seller.home.as_mut().ok_or_else(|| "先打开首页或通知页".to_string())?;
    match a.step {
        Step::NoteHandle => {
            let key = a.arg("key")?;
            let r = h.handle(&data, &addr, now, &key);
            sh.desk.tr.push(Step::NoteHandle, eravon_home::mark::FEATURE, key.clone());
            match r {
                Ok(()) => Ok(format!("已处理 · {key}")),
                Err(e) => {
                    sh.desk.sh.toast(Toast { tone: Tone::Bad, head: e.detail.clone(), next: String::new(), detail: Some(e.name.clone()) });
                    Err(format!("{}:{}", e.name, e.detail))
                }
            }
        }
        _ => {
            let (key, item) = (a.arg("key")?, a.arg("item")?);
            h.copied = Some(h.item(&key, &item).ok_or_else(|| format!("通知 {key} 里没有 {item} 这一项"))?);
            Ok(format!("复制 · {item}"))
        }
    }
}

fn order_info(sh: &mut Shell, a: &Act) -> Said {
    let o = sh.desk.sh.seller.orders.as_ref().ok_or_else(|| "先打开订单那一面".to_string())?;
    let d = o.open.detail.as_ref().ok_or_else(|| "请先打开该订单".to_string())?;
    let n: usize = a.arg("n")?.parse().map_err(|_| "n 要是整数".to_string())?;
    use crate::house::i18n::Key as K;
    let t = crate::house::i18n::t;
    match a.arg("tab")?.as_str() {
        "record" => {
            let rows = d.record.as_ref().map_err(|s| format!("{} · {}", s.name, s.detail))?;
            let m = rows.get(n).ok_or_else(|| format!("记录页签没有第 {n} 行"))?;
            Ok(format!("{} · {} · {}", t(K::SendTx), m.say, m.tx))
        }
        "delivery" => {
            let files = d.delivery.files.as_ref().map_err(|(name, why)| format!("{name} · {why}"))?;
            let f = files.get(n).ok_or_else(|| format!("交付文件表没有第 {n} 行"))?;
            Ok(format!("{} · {} · {} · {}", t(K::OrdersFileSheet), f.0, f.1, f.2))
        }
        other => Err(format!("页单只开记录与交付两张表:{other}")),
    }
}

#[cfg(test)]
mod idle_tests {
    use crate::house::act::Act;
    use crate::house::action::Action as Step;

    fn open(secs: u64) -> crate::shell::Shell {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.vault = crate::shell::Vault::Read(crate::keybox::State::Open);
        sh.machine.auto_lock = true;
        sh.machine.auto_lock_secs = secs;
        sh.desk.sh.last_input = 0;
        sh
    }

    fn tick(sh: &mut crate::shell::Shell, at: u64) -> String {
        crate::house::exec::run(sh, &Act::with(Step::Tick, &[("at", &at.to_string())])).expect("a tick answers")
    }

    #[test]
    fn the_drive_tick_locks_only_where_the_window_and_phone_would() {
        let mut sh = open(900);
        assert_eq!(tick(&mut sh, 899), "未到时 · 899", "not due yet");
        let mut sh = open(900);
        sh.rekeying = true;
        assert_eq!(tick(&mut sh, 900), "未到时 · 900", "a key change under way is not locked under it");
        assert!(sh.unlocked());
        let mut sh = open(900);
        sh.lock_pending = true;
        assert_eq!(tick(&mut sh, 900), "未到时 · 900", "a lock already waiting is not asked twice");
        assert!(sh.unlocked());
        let mut sh = open(900);
        sh.machine.auto_lock = false;
        assert_eq!(tick(&mut sh, 5_000), "未到时 · 5000", "idle locking off");
        assert!(sh.unlocked());
    }
}
