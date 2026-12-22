pub mod buyer;
pub mod fam;
pub mod words;

use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

use eravon_literals::json::{In, Out};

use crate::action::{Action as Fam, Applied};
use crate::house::action::Action as Step;
use crate::house::act::Act;
use crate::house::i18n::Lang;
use crate::house::run::Due;
use crate::house::seller::Page;
use crate::house::shell::Seat;
use crate::shell::Shell;
use crate::task::Kind;

pub const WAKE_BUSY_MS: u64 = 100;

pub const PAGES: [&str; 13] = ["home", "alerts", "orders", "paylink", "wallet", "export", "queue", "addrbook", "settings", "shell", "vault", "wizard", "post"];

pub type Wake = Arc<dyn Fn() + Send + Sync>;

pub type Open = Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;

pub const WALK: [crate::nav::Step; 4] = [crate::nav::Step::Pin, crate::nav::Step::Key, crate::nav::Step::Own(crate::nav::SeatStep::Network), crate::nav::Step::Backup];

pub struct Start {
    pub home: String,
    pub data: Option<String>,
    pub lang: Option<Lang>,
    pub url: Option<String>,
    pub now_ms: u64,
    pub open: Open,
}

pub struct Hand {
    pub shell: Shell,
    open: Open,
    pin: Option<Receiver<Result<(), crate::fault::Fault>>>,
    backup: Option<Stash>,
    key: Option<KeyStash>,
    deleting: Option<String>,
    seat_tried: Option<String>,
    misses: Vec<String>,
}

struct Stash {
    before: Option<crate::machine::Backed>,
    failed: Option<u64>,
    was: Option<String>,
    made: Option<String>,
    held: Option<crate::machine::Backed>,
}

struct KeyStash {
    id: String,
    before: (bool, String),
    made: Option<String>,
}

fn secs(ms: u64) -> f64 {
    ms as f64 / 1000.0
}

pub mod cells {
    pub use eravon_vault::chains::{blank_cells as blank, CELL_CHAIN as CHAIN, CELL_FROM as FROM, CELL_INDEXES as INDEXES, CELL_NAME as NAME, CELL_NODES as NODES, CELL_TOKEN as TOKEN};
}

pub fn chain_typed(cells: Vec<String>, at: usize, value: String) -> Vec<String> {
    eravon_vault::chains::typed_in(cells, at, value)
}

pub fn strangers(cells: &[String]) -> Vec<bool> {
    eravon_vault::words::strangers(cells)
}

pub fn pin_trouble(pin: &str) -> Option<&'static str> {
    let why = crate::keybox::pin_trouble(pin)?;
    Some(if why == crate::keybox::PinTrouble::Shape { "PinRules" } else { "PinTooSimple" })
}

pub fn boot(s: &Start, wake: Wake) -> Result<Hand, String> {
    crate::house::platform::set_home(&s.home)?;
    crate::house::i18n::on_phone();
    if let Some(data) = &s.data {
        crate::records::bind(data).map_err(|f| format!("{} · {}", f.said(), f.tail()))?;
    }
    let settled = crate::home::settle_machine();
    eravon_scan::evidence::keep_blocks_on_machine();
    eravon_scan::judged::keep_by(|| crate::chainx::sealed_room().map(|r| r as Arc<eravon_scan::judged::Room>));
    crate::own::update_host_taken();
    if let Some(l) = s.lang {
        crate::house::i18n::set(l);
        crate::lang::set(l);
    }
    if let Some(u) = &s.url {
        crate::house::openurl::push(u.clone());
    }
    let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
    if let Err(f) = settled {
        sh.faults.push(f);
    }
    sh.tasks.wake_with(Some(wake.clone()));
    crate::house::audits::wake_by(wake.clone());
    crate::house::openurl::on_arrival(move || wake());
    sh.door_off = true;
    sh.desk.opens = Some(s.open.clone());
    crate::action::start(&mut sh);
    if let Some(l) = sh.speaks() {
        crate::lang::set(l);
    }
    crate::when::set(crate::when::chosen(sh.settings.zone));
    sh.desk.sh.last_input = s.now_ms / 1000;
    Ok(Hand { shell: sh, open: s.open.clone(), pin: None, backup: None, key: None, deleting: None, seat_tried: None, misses: Vec::new() })
}

pub struct Turned {
    pub wake_ms: Option<u64>,
    pub changed: bool,
    pub notices: Vec<crate::house::notice::Notice>,
    pub goto: Option<String>,
    pub section: Option<String>,
    pub wizard: Option<String>,
    pub pin: Option<Out>,
    pub applied: Vec<Out>,
}

impl Turned {
    pub fn out(&self) -> Out {
        let text = |s: &Option<String>| s.as_ref().map_or(Out::Null, |x| Out::S(x.clone()));
        Out::O(vec![
            ("applied", Out::A(self.applied.clone())),
            ("changed", Out::B(self.changed)),
            ("goto", text(&self.goto)),
            ("notices", Out::A(self.notices.iter().map(crate::house::notice::Notice::out).collect())),
            ("pin", self.pin.clone().unwrap_or(Out::Null)),
            ("section", text(&self.section)),
            ("wakeMs", self.wake_ms.map_or(Out::Null, Out::N)),
            ("wizard", text(&self.wizard)),
        ])
    }
}

fn said_out(said: &Result<String, String>) -> Out {
    match said {
        Ok(s) => Out::O(vec![("ok", Out::B(true)), ("said", Out::S(s.clone()))]),
        Err(e) => Out::O(vec![("ok", Out::B(false)), ("said", Out::S(e.clone()))]),
    }
}

pub fn applied_name(a: &Applied) -> String {
    let shown = format!("{a:?}");
    shown.split(['(', ' ', '{']).next().unwrap_or_default().to_string()
}

pub fn applied_out(a: &Applied) -> Out {
    let mut m = vec![("applied", Out::S(applied_name(a)))];
    match a {
        Applied::Started(k) | Applied::Refused(k) => m.push(("kind", Out::S(k.as_str().to_string()))),
        Applied::Trouble(f) => m.push(("fault", fault_out(f))),
        Applied::House(said) => m.push(("house", said_out(said))),
        _ => {}
    }
    m.push(("ok", Out::B(!matches!(a, Applied::Trouble(_) | Applied::Refused(_) | Applied::House(Err(_))))));
    Out::O(m)
}

fn fault_out(f: &crate::fault::Fault) -> Out {
    Out::O(vec![
        ("code", Out::S(f.which().map(|k| k.as_str().to_string()).unwrap_or_default())),
        ("detail", Out::S(f.shown())),
        ("human", Out::S(crate::house::i18n::fault_human(f))),
        ("next", Out::S(crate::house::i18n::fault_next(f))),
        ("tail", Out::S(f.tail().to_string())),
    ])
}

fn due_of(seat: Seat, page: Option<Page>) -> Option<Due> {
    match (seat, page) {
        (Seat::Buyer, None | Some(Page::Alerts)) => Some(Due::BHome),
        (Seat::Buyer, Some(Page::Orders)) => Some(Due::Bo),
        (_, Some(Page::Wallet)) => Some(Due::Wallet),
        (_, Some(Page::Export)) => Some(Due::Export),
        _ => None,
    }
}

fn page_due(page: &str) -> Option<Due> {
    match page {
        "home" | "alerts" => Some(Due::BHome),
        "orders" => Some(Due::Bo),
        "wallet" => Some(Due::Wallet),
        "export" => Some(Due::Export),
        _ => None,
    }
}

impl Hand {
    pub fn touch(&mut self, now_ms: u64) -> bool {
        let now = now_ms / 1000;
        let locked = self.shell.idle_tick(self.shell.desk.sh.last_input as f64, now as f64);
        self.shell.desk.sh.last_input = now;
        locked
    }

    fn reload_settings(&mut self) {
        let sh = &mut self.shell;
        let (data, env) = (sh.desk.data.clone(), crate::house::settings::Env { home: sh.desk.sh.seller.field.home.clone() });
        if let Some(st) = sh.desk.sh.seller.settings.as_mut() {
            st.reload(&data, &env);
        }
    }

    fn told(&mut self, a: &Applied) {
        let deleting = if matches!(a, Applied::IdentityDeleted { .. }) { self.deleting.take() } else { None };
        crate::house::notice::log::applied_named(&mut self.shell, a, deleting);
    }

    fn deleting_of(&self, f: &Fam) -> Option<String> {
        match f {
            Fam::DeleteIdentity { id, .. } => {
                let reg = self.shell.identities.as_ref()?;
                Some(reg.find(id).map(crate::house::notice::applied::id_name).unwrap_or_else(|| crate::lang::t(crate::lang::Key::Unnamed).to_string()))
            }
            _ => None,
        }
    }

    fn family(&mut self, f: Fam) -> Applied {
        if let Some(name) = self.deleting_of(&f) {
            self.deleting = Some(name);
        }
        let exporting = matches!(f, Fam::ExportBackup { .. });
        let keying = matches!(f, Fam::BackupKey { .. });
        let (before, failed) = (self.shell.machine.backup.clone(), self.shell.machine.backup_failed);
        let row_before = self.shell.identities.as_ref().and_then(|r| r.now()).map(|(r, _)| (r.id.clone(), (r.backed_file, r.backup_at.clone())));
        let got = crate::action::apply(&mut self.shell, f);
        if exporting && matches!(got, Applied::Started(_)) {
            self.backup = Some(Stash { before, failed, was: self.shell.backup_made.as_ref().map(|(p, _)| p.clone()), made: None, held: None });
        }
        if keying && matches!(got, Applied::Started(_)) {
            self.key = row_before.map(|(id, before)| KeyStash { id, before, made: None });
        }
        self.told(&got);
        self.reload_settings();
        got
    }

    fn house(&mut self, a: Act) -> Result<String, String> {
        let before = self.shell.desk.sh.toasts.clone();
        let said = match crate::action::apply(&mut self.shell, Fam::House(a)) {
            Applied::House(said) => said,
            Applied::Trouble(f) => Err(format!("{} · {}", f.said(), f.tail())),
            other => Ok(applied_name(&other)),
        };
        if let Err(e) = &said
            && let Some(t) = crate::house::notice::step_fallback(&before, &self.shell.desk.sh.toasts, e)
        {
            self.shell.desk.sh.toast(t);
        }
        said
    }

    fn seat_arg_ok(a: Step, args: &In) -> bool {
        match a {
            Step::Seat | Step::Role => args.get("to").and_then(In::as_str) == Some(Seat::Buyer.name()),
            _ => true,
        }
    }

    pub fn act(&mut self, name: &str, args: &In) -> Result<String, String> {
        let a = Step::of(name).ok_or_else(|| format!("not a step: {name}"))?;
        if buyer::step(a) != buyer::Side::Buyer || !Self::seat_arg_ok(a, args) {
            return Err(buyer::refused(name));
        }
        let said = match crate::house::drive::route(&mut self.shell, name, args)? {
            crate::house::drive::Routed::Fam(f) => {
                if buyer::fam(&f) != buyer::Side::Buyer {
                    return Err(buyer::refused(f.name()));
                }
                let got = self.family(f);
                match &got {
                    Applied::Trouble(f) => Err(format!("{} · {}", f.said(), f.tail())),
                    other => Ok(applied_name(other)),
                }
            }
            crate::house::drive::Routed::FamFace => Ok(String::new()),
            crate::house::drive::Routed::House(act) => self.house(act),
        };
        if a == Step::Network && said.is_ok() {
            self.role_after_network();
        }
        if a == Step::UrlOpen && said.is_ok() {
            let k = args.get("k").and_then(In::as_str).unwrap_or_default().to_string();
            let open = self.open.clone();
            self.shell.desk.sh.open_asked(&k, &*open);
        }
        said
    }

    pub fn bo_hit(&mut self, tag: &str, input: &str, note: &str, kit: Option<&str>, first: &str) -> Result<String, String> {
        if tag != "export" && !crate::house::buyer_orders::SHEETS.contains(&tag) && !crate::house::buyer_orders::HITS.contains(&tag) {
            return Err(format!("not an order action: {tag}"));
        }
        let d = &mut self.shell.desk;
        d.bo_input = input.to_string();
        d.bo_note = note.to_string();
        d.bo_kit = kit.map(str::to_string);
        d.bo_first = first.to_string();
        let a = crate::house::buyer_orders::hit_act(d, tag).ok_or_else(|| format!("not an order action: {tag}"))?;
        if buyer::step(a.step) != buyer::Side::Buyer {
            return Err(buyer::refused(a.step.name()));
        }
        self.house(a)
    }

    pub fn pl_payout_typed(&mut self, typed: &str) {
        let pl = self.shell.desk.sh.paylink.as_ref().map(|p| p.payout.clone()).unwrap_or_default();
        self.shell.desk.pl_payout = (typed != pl).then(|| typed.to_string());
    }

    fn role_after_network(&mut self) {
        let _ = self.house(Act::with(Step::Role, &[("to", Seat::Buyer.name())]));
    }

    pub fn wiz_chain_landed(&mut self, cells: &[String]) -> bool {
        if !self.shell.wiz_chain_landed(cells) {
            return false;
        }
        self.role_after_network();
        true
    }

    pub fn wizard_up(&mut self, at: Option<&str>) -> Result<(), String> {
        self.shell.desk.wizard_up = match at {
            None => None,
            Some(n) => Some(crate::steps::Step::ALL.iter().find(|s| s.name() == n).map(|s| s.name()).ok_or_else(|| format!("not a wizard step: {n}"))?),
        };
        Ok(())
    }

    pub fn aside_plan(&self) -> Out {
        match crate::home::aside_plan() {
            Ok(p) => Out::O(vec![("keeps", p.kept.map_or(Out::Null, |k| Out::S(k.display().to_string()))), ("moves", Out::S(p.machine.display().to_string())), ("ok", Out::B(true))]),
            Err(f) => Out::O(vec![("fault", fault_out(&f)), ("ok", Out::B(false))]),
        }
    }

    pub fn gate_card(&self, recover: bool, reseal: bool) -> &'static str {
        let sh = &self.shell;
        crate::house::gatecard::Card::of(&sh.vault, recover, reseal, sh.vault_recoverable, sh.primary.as_ref().map(|(_, k)| *k)).name()
    }

    pub fn open_wallet(&mut self, uri: &str) {
        let open = self.open.clone();
        self.shell.desk.sh.open_wallet(uri, &crate::house::platform::opens, &*open);
    }

    pub fn backup_stored(&mut self, stored: bool) -> Result<(), String> {
        let Some(stash) = self.backup.take() else { return Err("no backup is waiting to be stored".to_string()) };
        let Some(made) = stash.made.clone() else {
            self.backup = Some(stash);
            return Err("the backup has not landed yet".to_string());
        };
        if stored {
            let held = stash.held;
            self.shell.machine = crate::machine::update(|m| {
                if held.is_some() {
                    m.backup = held;
                    m.backup_failed = None;
                }
            })
            .map_err(|f| format!("{} · {}", f.said(), f.tail()))?;
            self.shell.desk.flush();
            return Ok(());
        }
        let _ = std::fs::remove_file(&made);
        self.shell.backup_made = None;
        self.shell.desk.notices.push(crate::house::notice::Notice::bad(crate::lang::t(crate::lang::Key::BackupNotStored).to_string()));
        self.shell.desk.flush();
        Ok(())
    }

    fn backup_landed(&mut self) {
        let Some(stash) = self.backup.as_mut() else { return };
        if stash.made.is_some() || self.shell.tasks.in_flight(Kind::Backup) || self.shell.tasks.in_flight(Kind::Vault) {
            return;
        }
        let now = self.shell.backup_made.as_ref().map(|(p, _)| p.clone());
        if now.is_none() || now == stash.was {
            self.backup = None;
            return;
        }
        let (before, failed, made) = (stash.before.clone(), stash.failed, now.clone().unwrap_or_default());
        let mut held = None;
        match crate::machine::update(|m| {
            if m.backup.as_ref().is_some_and(|b| b.path == made) {
                held = m.backup.take();
                m.backup = before;
                m.backup_failed = failed;
            }
        }) {
            Ok(m) => {
                self.shell.machine = m;
                stash.made = now;
                stash.held = held;
            }
            Err(f) => {
                self.backup = None;
                self.shell.trouble(f);
            }
        }
    }

    fn key_landed(&mut self) {
        let Some(stash) = self.key.as_ref() else { return };
        if stash.made.is_some() || self.shell.tasks.in_flight(Kind::Keystore) || self.shell.tasks.in_flight(Kind::Keep) {
            return;
        }
        let row = self.shell.identities.as_ref().and_then(|r| r.find(&stash.id)).map(|r| (r.backed_file, r.backup_at.clone()));
        let Some(now) = row.filter(|now| *now != stash.before) else { return };
        let (id, before) = (stash.id.clone(), stash.before.clone());
        match crate::register::change(|reg| {
            if let Some(r) = reg.rows.iter_mut().find(|r| r.id == id) {
                r.backed_file = before.0;
                r.backup_at = before.1.clone();
            }
            Ok(())
        }) {
            Ok(()) => {
                self.shell.seat_identities(crate::register::view().ok());
                if let Some(k) = self.key.as_mut() {
                    k.made = Some(now.1);
                }
            }
            Err(f) => {
                self.key = None;
                self.shell.trouble(f);
            }
        }
    }

    pub fn key_waiting(&self) -> Option<&str> {
        self.key.as_ref().and_then(|k| k.made.as_deref())
    }

    pub fn key_stored(&mut self, stored: bool) -> Result<(), String> {
        let Some(k) = self.key.take() else { return Err("no key file is waiting to be stored".to_string()) };
        let Some(made) = k.made.clone() else {
            self.key = Some(k);
            return Err("the key file has not landed yet".to_string());
        };
        if stored {
            crate::register::change(|reg| crate::identity::mark(reg, &k.id, false, true, Some(&made))).map_err(|f| format!("{} · {}", f.said(), f.tail()))?;
            self.shell.seat_identities(crate::register::view().ok());
        } else {
            self.shell.desk.notices.push(crate::house::notice::Notice::bad(crate::lang::t(crate::lang::Key::BackupNotStored).to_string()));
        }
        let _ = std::fs::remove_file(&made);
        self.shell.desk.flush();
        Ok(())
    }

    pub fn close_card(&mut self) {
        self.shell.desk.set_card = None;
        self.shell.desk.flush();
    }

    pub fn backup_waiting(&self) -> Option<&str> {
        self.backup.as_ref().and_then(|s| s.made.as_deref())
    }

    pub fn act_out(&mut self, name: &str, args: &In) -> Out {
        said_out(&self.act(name, args))
    }

    pub fn act_taken(&mut self, name: &str, args: &In) -> Result<Out, String> {
        let taken = Step::of(name).is_some_and(|a| buyer::step(a) == buyer::Side::Buyer && Self::seat_arg_ok(a, args));
        if !taken {
            return Err(crate::house::i18n::t(crate::house::i18n::Key::StepNotTaken));
        }
        Ok(self.act_out(name, args))
    }

    pub fn family_in(&mut self, st: &In) -> Result<Applied, String> {
        let f = fam::of(st)?;
        if buyer::fam(&f) != buyer::Side::Buyer || matches!(&f, Fam::House(a) if !Self::seat_arg_ok(a.step, &args_in(&a.args))) {
            return Err(buyer::refused(match &f {
                Fam::House(a) => a.step.name(),
                other => other.name(),
            }));
        }
        Ok(self.family(f))
    }

    pub fn family_out(&mut self, st: &In) -> Out {
        match self.family_in(st) {
            Ok(a) => applied_out(&a),
            Err(e) => Out::O(vec![("applied", Out::S(String::new())), ("ok", Out::B(false)), ("said", Out::S(e))]),
        }
    }

    pub fn watch(&mut self, path: &str, key: Option<&[u8]>) -> Result<(), String> {
        crate::house::lookout::set(&mut self.shell, path, key)
    }

    pub fn check_pin(&mut self, pin: crate::secret::Secret) -> Result<(), String> {
        if self.pin.is_some() || self.shell.tasks.in_flight(Kind::Vault) {
            return Err("a passcode check or another keybox task is already running".to_string());
        }
        let (tx, rx) = std::sync::mpsc::channel();
        crate::task::start_named("check-pin", move || {
            let _ = tx.send(crate::keybox::check_pin(pin.expose()));
        })
        .map_err(|e| e.to_string())?;
        self.pin = Some(rx);
        Ok(())
    }

    fn pin_landed(&mut self) -> Option<Out> {
        let got = match self.pin.as_ref()?.try_recv() {
            Ok(got) => got,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err(crate::fault::Fault::known(crate::fault::Known::OutcomeLost, "check-pin".to_string())),
        };
        self.pin = None;
        let sh = &mut self.shell;
        sh.reread_vault();
        if !sh.unlocked() {
            sh.after_lock();
        }
        let left = crate::keybox::tries_left().ok();
        let mut m = vec![("ok", Out::B(got.is_ok())), ("left", left.map_or(Out::Null, Out::N)), ("vault", Out::S(sh.vault.as_str().to_string()))];
        if let Err(f) = got {
            m.push(("fault", fault_out(&f)));
            sh.trouble(f);
        }
        Some(Out::O(m))
    }

    fn ensure(&mut self, due: Due) {
        if let Some(a) = self.shell.ensure(due) {
            let _ = self.house(a);
        }
    }

    fn ensure_here(&mut self) {
        let sh = &self.shell;
        if !sh.unlocked() || sh.desk.data.is_empty() {
            return;
        }
        let page = sh.desk.sh.seller.page();
        if page == Some(Page::Settings) {
            if self.shell.desk.sh.seller.settings.is_none() {
                self.shell.open_settings();
            }
            return;
        }
        if let Some(d) = due_of(sh.desk.seat(), page) {
            self.ensure(d);
        }
    }

    fn seat_fall(&mut self) {
        let sh = &self.shell;
        if !sh.unlocked() || !sh.identity_listed() || sh.tasks.in_flight(Kind::Seat) || sh.desk.data.is_empty() {
            return;
        }
        let seller = sh.settings.role == crate::roles::Role::Author || sh.desk.seat() == Seat::Seller;
        if !seller {
            self.seat_tried = None;
            return;
        }
        let at = sh.identities.as_ref().and_then(|r| r.now()).map(|(row, role)| format!("{}·{}", row.id, role.as_str())).unwrap_or_default();
        if self.seat_tried.as_deref() == Some(at.as_str()) {
            return;
        }
        self.seat_tried = Some(at);
        let _ = self.house(Act::with(Step::Seat, &[("to", Seat::Buyer.name())]));
    }

    fn wake_ms(&self, now: f64) -> Option<u64> {
        let sh = &self.shell;
        let busy = sh.tasks.polled() || sh.house_busy() || Kind::ALL.iter().any(|k| sh.tasks.in_flight(*k)) || crate::house::audits::busy() || self.pin.is_some();
        let mut due: Vec<u64> = Vec::new();
        if busy {
            due.push(WAKE_BUSY_MS);
        }
        if let Some(d) = sh.house_wake_in() {
            due.push(d.as_millis() as u64);
        }
        if sh.unlocked() && sh.machine.auto_lock {
            let left = sh.desk.sh.last_input as f64 + sh.machine.auto_lock_secs as f64 - now;
            due.push((left.max(0.5) * 1000.0) as u64);
        }
        if let Some(t) = sh.desk.sh.toasts.first() {
            let life = if t.tone == crate::house::seller::Tone::Bad { eravon_ui::metrics::TOAST_BAD_LIFE_SECONDS } else { eravon_ui::metrics::TOAST_LIFE_SECONDS };
            let ends = sh.desk.sh.toast_at.saturating_add((life * 1000.0) as u64);
            due.push(ends.saturating_sub(sh.desk.sh.clock).max(1));
        }
        due.into_iter().min()
    }

    fn mark(&self) -> (u64, Option<(String, String, u64)>, &'static str, Vec<Kind>, Seat, bool, Option<usize>) {
        let sh = &self.shell;
        let due = sh.desk.sh.paylink.as_ref().and_then(|p| p.opened.as_ref()).map(|o| o.as_ref().map_or(0, |o| o.steps.iter().filter(|(_, s)| matches!(s, eravon_cli::deskops::paypage::State::Due)).count()));
        (sh.desk.rows_gen, crate::house::notice::toast_key(&sh.desk.sh), sh.vault.as_str(), sh.tasks.flying(), sh.desk.seat(), sh.desk.sh.back_out.is_some(), due)
    }

    pub fn turn(&mut self, now_ms: u64) -> Turned {
        let now = secs(now_ms);
        let before = self.mark();
        let landed = self.shell.drain_at(now);
        crate::update_phone::keep_line(&mut self.shell);
        crate::house::notice::log::landed(&mut self.shell, &landed);
        let mut said: Vec<Applied> = Vec::new();
        for k in Kind::ALL.into_iter().filter(|k| crate::landing::goes_back(*k, crate::landing::Back::Said)) {
            said.extend(self.shell.said.remove(&k));
        }
        said.extend(self.shell.vault_said.take());
        for a in &said {
            self.told(a);
        }
        if !said.is_empty() {
            self.reload_settings();
        }
        let pin = self.pin_landed();
        if said.iter().any(|a| matches!(a, Applied::Trouble(_) | Applied::Refused(_))) && self.key.as_ref().is_some_and(|k| k.made.is_none()) && !self.shell.tasks.in_flight(Kind::Keystore) {
            self.key = None;
        }
        self.backup_landed();
        self.key_landed();
        let locked = self.shell.idle_tick(self.shell.desk.sh.last_input as f64, now);
        if self.shell.desk.wizard_up.is_none() && !self.shell.vault.gate_up() && self.shell.identity_listed()
            && let Some(n) = crate::house::notice::moved()
        {
            self.shell.desk.notices.push(n);
        }
        self.ensure_here();
        self.shell.house_tick();
        let open = self.open.clone();
        let backed = self.shell.desk.sh.open_back(&*open);
        self.shell.desk.sh.at(now_ms);
        crate::house::notice::log::turn(&mut self.shell);
        let goto = self.shell.desk.goto.take().map(|p| p.map_or(crate::house::seam::PAGE_HOME, Page::name).to_string());
        let section = self.shell.desk.goto_section.take().map(|s| s.as_str().to_string());
        let wizard = std::mem::take(&mut self.shell.desk.wizard_due).then(|| format!("{:?}", crate::steps::Progress::of(&self.shell).first_open().unwrap_or(crate::nav::Step::Pin)));
        self.seat_fall();
        let changed = !landed.is_empty() || !said.is_empty() || pin.is_some() || locked || backed || goto.is_some() || section.is_some() || wizard.is_some() || self.mark() != before;
        let applied = said.iter().map(applied_out).collect();
        Turned { wake_ms: self.wake_ms(now), changed, notices: self.shell.desk.notices.drain(), goto, section, wizard, pin, applied }
    }

    pub fn word(&mut self, lang: Lang, name: &str) -> (String, bool) {
        let (text, got) = words::word(lang, name);
        if !got {
            self.misses.push(name.to_string());
            self.shell.desk.tr.push(Step::I18nMiss, crate::house::i18n::FEATURE, format!("取不到 {name}"));
        }
        (text, got)
    }

    pub fn misses(&self) -> &[String] {
        &self.misses
    }

    pub fn shown_words(&self) -> Vec<String> {
        let sh = &self.shell;
        let held = sh.words.clone().or_else(|| sh.new_words.as_ref().map(crate::identity::Fresh::words)).unwrap_or_default();
        let rotating = held.is_empty() && matches!(sh.desk.set_card, Some(crate::house::cards::SetCard::Rotate { .. }));
        let phrase = sh.desk.sh.seller.settings.as_ref().and_then(|st| st.rotate.as_ref()).and_then(|r| r.as_ref().ok()).filter(|_| rotating);
        let shown = phrase.map_or(&held[..], |v| &v.phrase[..]);
        shown.iter().map(|s| s.expose().to_string()).collect()
    }

    pub fn snapshot(&mut self, page: &str) -> Result<Out, String> {
        if !PAGES.contains(&page) {
            return Err(format!("not a page: {page}"));
        }
        if self.shell.unlocked() && !self.shell.desk.data.is_empty() {
            if let Some(d) = page_due(page) {
                self.ensure(d);
            }
            if page == "wizard" && self.shell.take_measure_due() {
                let _ = self.family(Fam::Measure);
            }
            if page == "settings" {
                if self.shell.desk.sh.seller.settings.is_none() {
                    self.shell.open_settings();
                }
                if self.shell.desk.sh.seller.settings.as_ref().and_then(|s| s.section) == Some(crate::house::settings::Section::Identity) {
                    self.ensure(Due::Gas);
                }
            }
        }
        let sh = &self.shell;
        let keys: &[&str] = match page {
            "home" | "alerts" => &["buyerHome"],
            "orders" => &["buyerOrders"],
            "paylink" => &["paylink"],
            "wallet" => &["wallet"],
            "export" => &["export"],
            "addrbook" => &["addrbook"],
            "settings" => &["settings"],
            "queue" => &[],
            "vault" => return Ok(bare(vault_out(sh))),
            "wizard" => return Ok(bare(wizard_out(sh))),
            _ => &["backOut", "book", "chains", "drawAsked", "links", "mode", "rail", "refresh", "seat", "sheetOpen", "sync", "toastBumps", "toasts", "urlOpen"],
        };
        let mut m: Vec<(&'static str, Out)> = crate::house::drive::page_rows(sh).into_iter().filter(|(k, _)| keys.contains(k)).collect();
        match page {
            "queue" => m.push(("queue", sh.desk.sh.queue.as_ref().map_or(Out::O(Vec::new()), |p| p.rows()))),
            "settings" => m.extend(crate::house::drive::settings_rows(sh)),
            "shell" => m.extend(crate::house::drive::shell_rows(sh)),
            _ => {}
        }
        m.push(("shown", bare(shown_out(sh, page))));
        m.sort_by(|a, b| a.0.cmp(b.0));
        Ok(Out::O(m))
    }

    pub fn close(&mut self) -> bool {
        let writing: Vec<Kind> = self.shell.tasks.flying().into_iter().filter(|k| k.writes_local()).collect();
        if !self.shell.desk.sh.quit(crate::lang::lang(), &writing) {
            return false;
        }
        let _ = crate::action::apply(&mut self.shell, Fam::Quit);
        crate::keybox::lock();
        true
    }
}

pub fn bare(o: Out) -> Out {
    match o {
        Out::O(m) => Out::O(m.into_iter().filter_map(|(k, v)| match bare(v) {
            Out::Null => None,
            v => Some((k, v)),
        }).collect()),
        Out::A(a) => Out::A(a.into_iter().map(bare).collect()),
        other => other,
    }
}

fn args_in(args: &[(String, String)]) -> In {
    In::Obj(args.iter().map(|(k, v)| (k.clone(), In::Str(v.clone()))).collect())
}

fn vault_out(sh: &Shell) -> Out {
    let addr = |a: Option<crate::key::Address>| a.map_or(Out::Null, |x| Out::S(x.hex()));
    let now = sh.identities.as_ref().and_then(|r| r.now()).map(|(row, _)| row.id.clone());
    let ids = sh.identities.as_ref().map_or(Vec::new(), |r| {
        r.rows
            .iter()
            .map(|row| {
                Out::O(vec![
                    ("buyer", addr(row.address(crate::roles::Role::Grantee))),
                    ("current", Out::B(now.as_deref() == Some(row.id.as_str()))),
                    ("id", Out::S(row.id.clone())),
                    ("label", Out::S(row.label.clone())),
                    ("name", Out::S(crate::house::notice::applied::id_name(row))),
                    ("primary", Out::B(sh.primary.as_ref().is_some_and(|(p, _)| p.eq_ignore_ascii_case(&row.id)))),
                    ("seller", addr(row.address(crate::roles::Role::Author))),
                ])
            })
            .collect()
    });
    let progress = crate::steps::Progress::of(sh);
    let summary = |p: &Option<(String, crate::backup::Summary)>| {
        p.as_ref().map_or(Out::Null, |(path, s)| Out::O(vec![("created", Out::N(s.created)), ("identities", Out::N(s.identities as u64)), ("path", Out::S(path.clone())), ("records", Out::N(s.records as u64))]))
    };
    Out::O(vec![
        ("anchor", addr(sh.anchor)),
        ("autoLock", Out::B(sh.machine.auto_lock)),
        ("autoLockSecs", Out::N(sh.machine.auto_lock_secs)),
        ("backupMade", summary(&sh.backup_made)),
        ("backupPeek", summary(&sh.backup_peek)),
        ("damaged", match &sh.vault {
            crate::shell::Vault::Damaged(f) => fault_out(f),
            _ => Out::Null,
        }),
        ("firstOpen", progress.first_open().map_or(Out::Null, |s| Out::S(s.name().to_string()))),
        ("fresh", sh.new_words.as_ref().map_or(Out::Null, |f| Out::O(vec![("picks", Out::A(f.picks.iter().map(|i| Out::N(*i as u64)).collect()))]))),
        ("identities", Out::A(ids)),
        ("importWays", Out::A(crate::house::seam::IMPORT_WAYS.iter().map(|w| Out::S(w.name().to_string())).collect())),
        ("lang", Out::S(crate::lang::lang().as_str().to_string())),
        ("look", Out::S(sh.machine.appearance.clone().unwrap_or_default())),
        ("primaryKind", sh.primary.as_ref().map_or(Out::Null, |(_, k)| Out::S(k.as_str().to_string()))),
        ("recoverable", Out::B(sh.vault_recoverable)),
        ("rekeying", Out::B(sh.rekeying)),
        ("role", Out::S(sh.settings.role.as_str().to_string())),
        ("triesLeft", crate::keybox::tries_left().ok().map_or(Out::Null, Out::N)),
        ("unlocked", Out::B(sh.unlocked())),
        ("vault", Out::S(sh.vault.as_str().to_string())),
        ("wordsShown", Out::B(sh.words.is_some())),
    ])
}

fn step_done(sh: &Shell, pr: &crate::steps::Progress, s: crate::nav::Step) -> bool {
    match s {
        crate::nav::Step::Own(crate::nav::SeatStep::Network) => sh.desk.ready.seat,
        other => pr.done(other),
    }
}

fn wizard_out(sh: &Shell) -> Out {
    let pr = crate::steps::Progress::of(sh);
    let at = WALK.iter().find(|s| !step_done(sh, &pr, **s)).map_or(Out::Null, |s| Out::S(s.name().to_string()));
    let d = &sh.desk;
    let held = sh.home.as_ref().map(|_| crate::house::coin::home(&sh.settings));
    let network = Out::O(vec![
        ("busy", Out::B(sh.house_in_flight(Kind::First))),
        ("checkSaid", d.chain_check.as_ref().and_then(|j| crate::action::chain::said_of(&j.each)).map_or(Out::Null, |(_, w)| Out::S(w))),
        ("chainDone", Out::B(d.wiz_chain_done)),
        ("checking", Out::B(sh.tasks.in_flight(Kind::ChainCheck))),
        ("custom", Out::B(d.wiz_custom)),
        ("fixed", crate::house::shown::pay::fixed_out(crate::lang::lang())),
        ("held", held.map_or(Out::Null, Out::N)),
        ("heldTest", Out::B(sh.home.is_some() && sh.settings.test_mode())),
        ("picked", match d.wiz_chain {
            Some(eravon_vault::chains::Ground::On(c)) => Out::N(c),
            Some(eravon_vault::chains::Ground::Factory) => Out::A(eravon_vault::chains::factory_ids(d.wiz_test).into_iter().map(Out::N).collect()),
            None => Out::Null,
        }),
        ("said", Out::S(d.first.as_ref().map(|f| f.line(crate::lang::lang())).unwrap_or_default())),
        ("test", Out::B(d.wiz_test)),
    ]);
    Out::O(vec![
        ("anchor", sh.anchor.map_or(Out::Null, |a| Out::S(a.hex()))),
        ("at", at),
        ("backup", sh.machine.backup.as_ref().map_or(Out::Null, |b| Out::S(b.path.clone()))),
        ("carries", sh.backup_carries().map_or(Out::Null, |(ids, items, records)| Out::A(vec![Out::N(ids as u64), Out::N(items as u64), Out::N(records as u64)]))),
        ("network", network),
        ("pendingUrls", Out::N((d.pending_url.len() + crate::house::openurl::waiting()) as u64)),
        ("steps", Out::A(WALK.iter().map(|s| Out::O(vec![("done", Out::B(step_done(sh, &pr, *s))), ("name", Out::S(s.name().to_string()))])).collect())),
        ("up", Out::S(d.wizard_up.unwrap_or_default().to_string())),
    ])
}

fn titled(sh: &Shell, o: Out) -> Out {
    let Out::O(mut top) = o else { return o };
    for (k, v) in top.iter_mut() {
        if *k != "conversations" {
            continue;
        }
        if let Out::A(rows) = v {
            for r in rows.iter_mut() {
                if let Out::O(f) = r {
                    let inst = f.iter().find(|(k, _)| *k == "instance").and_then(|(_, v)| if let Out::S(s) = v { Some(s.clone()) } else { None }).unwrap_or_default();
                    if let Some(g) = crate::house::post::page::goods_of(sh, &inst) {
                        for (k, v) in f.iter_mut() {
                            if *k == "title" {
                                *v = Out::S(g.clone());
                            }
                        }
                    }
                    let ended = crate::house::post::page::ended_here(sh, &inst);
                    for (k, v) in f.iter_mut() {
                        if *k == "active" {
                            *v = Out::B(!ended);
                        }
                    }
                }
            }
        }
    }
    Out::O(top)
}

pub fn face_of(sh: &Shell) -> (&'static str, bool) {
    use crate::nav::{Detail, Place, Route, View};
    let route = match crate::house::routing::now(sh) {
        Route::House(Detail::Inner(u, _)) => Route::House(*u),
        r => r,
    };
    match route {
        Route::Root(Place::View(View::Alerts, _)) => ("alerts", true),
        Route::House(Detail::BuyerOrder(_)) if sh.desk.sh.buyer_orders.as_ref().and_then(|b| b.open.as_ref()).is_some_and(|o| o.tab == crate::house::buyer_orders::Tab::Messages) => ("chat", true),
        Route::Root(Place::Home) | Route::Root(Place::Page(_)) if sh.desk.post.inbox_open => ("messages", true),
        Route::Root(Place::View(View::Orders, _)) if sh.bo_waiting() => ("order", true),
        Route::Root(Place::View(View::Orders, _)) => ("orders", false),
        Route::House(Detail::BuyerOrder(_)) => ("order", true),
        Route::Root(Place::View(View::PayLink, _)) | Route::House(Detail::PayLink) => ("paylink", true),
        Route::Root(Place::Settings(_)) | Route::Root(Place::SettingsHome) | Route::Section(_) => ("settings", false),
        Route::Root(Place::View(View::Wallet, _)) => ("wallet", true),
        Route::Root(Place::View(View::Export, _)) => ("export", true),
        Route::Root(Place::View(View::Queue, _)) => ("queue", true),
        Route::Root(Place::View(View::Addrbook, _)) => ("addrbook", true),
        _ => ("home", false),
    }
}

pub(crate) fn shown_out(sh: &Shell, page: &str) -> Out {
    let lang = crate::lang::lang();
    let mut m: Vec<(&'static str, Out)> = vec![("title", Out::S(crate::house::shown::order::title(&sh.desk.sh, &crate::house::routing::now(sh), lang)))];
    match page {
        "home" | "alerts" => m.extend(crate::house::shown::home::shown(sh)),
        "orders" => {
            m.extend(crate::house::shown::bo::shown(sh));
            let open = crate::house::post::page::open_order(sh);
            let case = !open.is_empty() && crate::house::post::case_ref(&sh.desk.data, &sh.desk.addr, sh.desk.seat().store(), &open).is_ok();
            m.push(("chat", Out::O(vec![("case", Out::B(case)), ("muted", Out::B(crate::house::post::page::muted_here(&sh.desk.post, &open))), ("unread", Out::N(crate::house::post::page::unread_here(&sh.desk.post, &open) as u64))])));
        }
        "paylink" => m.extend(crate::house::shown::pay::shown(sh)),
        "wallet" => m.extend(crate::house::shown::wallet::shown(sh)),
        "queue" => m.extend(crate::house::shown::queue::shown(sh)),
        "addrbook" => m.extend(crate::house::shown::addrbook::shown(sh)),
        "export" => m.extend(crate::house::shown::export::shown(sh)),
        "settings" => {
            m.extend(crate::house::shown::settings::shown(sh));
            m.push(("postSaid", match &sh.desk.post.said {
                Some(Err(e)) => {
                    let (name, detail) = e.split_once(": ").unwrap_or((e.as_str(), ""));
                    Out::S(crate::house::refusal::line(lang, name, detail))
                }
                _ => Out::S(String::new()),
            }));
            m.push(("post", match &sh.desk.post.status {
                Some(Ok(o)) => o.clone(),
                Some(Err(e)) => {
                    let (name, detail) = e.split_once(": ").unwrap_or((e.as_str(), ""));
                    Out::O(vec![("refused", Out::S(e.clone())), ("said", Out::S(crate::house::refusal::line(lang, name, detail)))])
                }
                None => Out::Null,
            }));
        }
        "post" => {
            let p = &sh.desk.post;
            let ans = |x: &Option<Result<Out, String>>| match x {
                Some(Ok(o)) => o.clone(),
                Some(Err(e)) => {
                    let (name, detail) = e.split_once(": ").unwrap_or((e.as_str(), ""));
                    Out::O(vec![("refused", Out::S(e.clone())), ("said", Out::S(crate::house::refusal::line(lang, name, detail)))])
                }
                None => Out::Null,
            };
            m.push(("instance", Out::S(p.instance.clone())));
            m.push(("open", Out::S(crate::house::post::page::open_order(sh))));
            m.push(("line", Out::S(if p.line.is_empty() { "all".into() } else { p.line.clone() })));
            m.push(("lines", ans(&p.lines)));
            m.push(("list", ans(&crate::house::post::page::listed(p))));
            m.push(("status", ans(&p.status)));
            let inbox = p.inbox.clone().map(|r| r.map(|(_, o)| titled(sh, o)));
            m.push(("inbox", ans(&inbox)));
            m.push(("unsent", p.unsent.as_ref().map_or(Out::Null, |u| Out::S(u.text.clone()))));
            m.push(("unsentSaid", Out::S(p.unsent_said.clone())));
            m.push(("fetching", p.fetching.as_ref().map_or(Out::Null, |f| Out::S(f.clone()))));
            m.push(("moving", Out::A(eravon_casepost::moving::all().into_iter().map(|(k, v)| Out::O(vec![("done", Out::N(v.done)), ("id", Out::S(k)), ("percent", v.percent().map_or(Out::Null, |n| Out::N(u64::from(n)))), ("total", v.total.map_or(Out::Null, Out::N))])).collect())));
            m.push(("quote", ans(&p.quote)));
            m.push(("resending", p.resending.as_ref().map_or(Out::Null, |(id, to)| Out::O(vec![("message", Out::S(id.clone())), ("to", Out::S(to.clone()))]))));
            m.push(("settingUp", Out::B(p.setting_up)));
            m.push(("lock", p.lock.map_or(Out::Null, |(a, b)| Out::A(vec![Out::N(a), Out::N(b)]))));
            m.push(("busy", Out::B(sh.house_in_flight(crate::task::Kind::Post))));
            m.push(("motion", p.motion.out()));
            m.push(("fileMax", Out::N(eravon_casepost::FILE_MAX)));
            m.push(("picking", Out::B(p.picking)));
            m.push(("picked", Out::A(p.picked.iter().map(|x| Out::S(x.clone())).collect())));
        }
        "shell" => {
            let (face, back) = face_of(sh);
            m.push(("back", Out::B(back)));
            m.push(("face", Out::S(face.to_string())));
            m.push(("badge", Out::N(crate::house::shown::home::fresh(sh).filter(|h| !h.stopped).map_or(0, |h| h.badge))));
            m.push(("doing", Out::S(sh.doing_line(lang))));
            m.push(("web", crate::house::web::out(sh)));
            m.push(("messages", Out::N(crate::house::post::page::new_count(&sh.desk.post))));
        }
        _ => {}
    }
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

#[cfg(test)]
mod face_tests {
    #[test]
    fn an_order_being_opened_shows_its_detail_and_not_the_list() {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        assert!(sh.desk.sh.go(crate::house::seller::Leave::Page(Some(crate::house::seller::Page::Orders))));
        assert_eq!(super::face_of(&sh), ("orders", false));
        sh.desk.bo_opening = Some("0x00000000000000000000000000000000000000ab".into());
        assert_eq!(super::face_of(&sh), ("orders", false), "a wish with no read behind it is no wait: the phone does not spin on it");
        sh.desk.bo_open_owed = true;
        assert_eq!(super::face_of(&sh), ("order", true), "victim: a buyer who just paid sees the order list spin before the order they paid");
    }

    #[test]
    fn the_conversation_list_never_covers_another_page_the_person_went_to() {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.desk.post.inbox_open = true;
        assert_eq!(super::face_of(&sh).0, "messages", "the list opened from home is shown on home");
        assert!(sh.desk.sh.go(crate::house::seller::Leave::Page(Some(crate::house::seller::Page::Settings))));
        assert_eq!(super::face_of(&sh).0, "settings", "victim: one who presses 前往设置 from a conversation and lands back on the conversation list");
        assert!(sh.desk.sh.go(crate::house::seller::Leave::Page(Some(crate::house::seller::Page::Alerts))));
        assert_eq!(super::face_of(&sh).0, "alerts");
    }
}
