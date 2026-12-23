use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize};
use std::sync::Arc;

use crate::house::shell::Seat;
use crate::task::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Duty {
    Backstop,
    Sweep,
}

impl Duty {
    pub fn step(self) -> crate::house::action::Action {
        match self {
            Duty::Backstop => crate::house::action::Action::OrderScan,
            Duty::Sweep => crate::house::action::Action::Unlock,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    Page,
    Sheet(&'static str),
    Ask,
}

impl Site {
    pub fn name(self) -> &'static str {
        match self {
            Site::Page => "page",
            Site::Sheet(s) => s,
            Site::Ask => "ask",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Watch {
    pub instance: String,
    pub word: String,
    pub at: u64,
    pub asked: bool,
    pub said: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flying {
    pub site: Site,
    pub act: bool,
    pub shown: bool,
    pub word: crate::house::i18n::Key,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Entry {
    #[default]
    Network,
    Wallet,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BridgeKey {
    pub from: u64,
    pub to: u64,
    pub coin: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BridgeForm {
    pub from: u64,
    pub to: u64,
    pub amount: String,
    pub fill: bool,
    pub token: Option<String>,
    pub entry: Entry,
}

impl BridgeForm {
    pub fn key(&self) -> BridgeKey {
        BridgeKey { from: self.from, to: self.to, coin: self.token.clone() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwapForm {
    pub chain: u64,
    pub pay: Option<String>,
    pub get: Option<String>,
    pub amount: String,
    pub slippage: u32,
    pub minutes: u32,
    pub gasless: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WlForm {
    pub on: Option<(u64, Option<String>)>,
    pub amount: String,
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remind {
    pub owner: String,
    pub key: String,
    pub say: String,
    pub title: Option<String>,
}

pub struct DoorLocal {
    pub answer: std::sync::mpsc::Sender<eravon_cli::door::Reply>,
    pub asked: eravon_cli::deskport::Asked,
    pub waits: Waits,
}

pub enum Waits {
    Turn { kind: Kind, also: Vec<Kind>, step: crate::house::act::Act, until: std::time::Instant, first: bool },
    Own { kind: Option<Kind>, got: std::sync::mpsc::Receiver<eravon_cli::fault::R<eravon_literals::json::Out>>, again: Option<crate::house::act::Act> },
    Landing { kind: Kind, since: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HomedOther {
    pub seat: &'static str,
    pub address: String,
    pub moved: bool,
    pub skipped: Option<String>,
    pub failed: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Homed {
    pub chain: u64,
    pub moved: bool,
    pub others: Vec<HomedOther>,
}

pub struct Desk {
    pub door_held: std::collections::VecDeque<crate::house::approve::Held>,
    pub door_cleared: bool,
    pub door_told: Vec<crate::house::approve::Told>,
    pub door_lines: std::collections::VecDeque<crate::house::shell::Toast>,
    pub sh: crate::house::shell::Shell,
    pub clock: Option<u64>,
    pub tr: crate::house::steps::Trace,
    pub data: String,
    pub addr: String,
    pub addr_seat: Option<Seat>,
    pub session: eravon_vault::session::Session,
    pub first: Option<crate::house::first::First>,
    pub ready: crate::house::first::Ready,
    pub wizard_due: bool,
    pub net_due: bool,
    pub wizard_up: Option<&'static str>,
    pub owed: Vec<Duty>,
    pub swept_at: u64,
    pub period_at: Option<u64>,
    pub chased: Vec<(u64, eravon_chain::recall::Want)>,
    pub sweep_flying: bool,
    pub relist_owed: bool,
    pub pending_export: Option<String>,
    pub wl_form: WlForm,
    pub wl_again: String,
    pub wl_from: Option<(String, String)>,
    pub wl_all_fill: bool,
    pub bridge_form: Option<BridgeForm>,
    pub bridge_sends: bool,
    pub lit_flow: Option<String>,
    pub swap_form: Option<SwapForm>,
    pub vault_fund: Option<String>,
    pub vault_adjust: Option<(u64, String, String)>,
    pub wl_receive: bool,
    pub bo_kit: Option<String>,
    pub bo_first: String,
    pub bo_note: String,
    pub wiz_role: Option<Seat>,
    pub wiz_chain: Option<eravon_vault::chains::Ground>,
    pub wiz_chain_done: bool,
    pub wiz_test: bool,
    pub chain_check: Option<crate::chainpages::Judged<eravon_standard::present::Verdict>>,
    pub wallet_check: Option<(Vec<String>, eravon_cli::deskops::chain::WalletCheck)>,
    pub chain_saved: Option<Result<u64, crate::house::seller::Said>>,
    pub reading: std::sync::Arc<std::sync::Mutex<Vec<(String, u64)>>>,
    pub chain_last: Option<(u64, eravon_standard::present::Presence)>,
    pub door_local: Option<DoorLocal>,
    pub slip: Option<crate::house::slip::Slip>,
    pub nodes_touched: Vec<u64>,
    pub new_chain: Option<u64>,
    pub new_test: Option<bool>,
    pub new_landing: Option<eravon_vault::onboard::Landing>,
    pub chain_homed: Option<Homed>,
    pub wiz_custom: bool,
    pub pending_url: VecDeque<String>,
    pub web: Option<crate::house::web::Card>,
    pub opens: Option<crate::house::handset::Open>,
    pub pay_cancel: Option<Arc<AtomicBool>>,
    pub pay_step: Arc<AtomicU8>,
    pub pay_order: Arc<std::sync::atomic::AtomicU64>,
    pub pay_halt: Arc<std::sync::atomic::AtomicBool>,
    pub pay_seen: Arc<std::sync::Mutex<Option<(u64, String, eravon_cli::deskops::paypage::Opened)>>>,
    pub chain_at: Arc<AtomicUsize>,
    pub remind: Vec<Remind>,
    pub reminding: Vec<Remind>,
    pub reminded: Vec<(String, String)>,
    pub remind_told: Option<Vec<(String, String)>>,
    pub queue_query: String,
    pub book_q: String,
    pub book_form: Option<crate::house::addrbook::Form>,
    pub book_bad: Option<(String, String, String)>,
    pub book_wrote: Option<(String, String)>,
    pub link_paid: Option<Result<eravon_literals::json::Out, eravon_cli::fault::Fault>>,
    pub complaint: Option<crate::house::complaint::Form>,
    pub add_form: Option<(eravon_cands::table::Side, String, String)>,
    pub info: Option<(&'static str, Vec<(String, String, bool)>)>,
    pub goods_bar: Option<bool>,
    pub goods_publish: bool,
    pub goods_import: Option<&'static str>,
    pub settle_form: Option<(String, Option<usize>, String)>,
    pub pl_payout: Option<String>,
    pub pay_payout: Option<(String, String)>,
    pub bo_input: String,
    pub bo_sheet: Option<&'static str>,
    pub bo_tab_wish: Option<bool>,
    pub notices: crate::house::notice::log::Notices,
    pub rename: Option<String>,
    pub confirm_remove: bool,
    pub goods_after_leave: Option<crate::house::seller::Leave>,
    pub goods_search: Option<String>,
    pub set_card: Option<crate::house::cards::SetCard>,
    pub consent: Option<Consent>,
    pub rows_gen: u64,
    pub refresh_cause: Option<(crate::house::refresh::Cause, Option<String>)>,
    pub probes: Vec<Arc<eravon_chain::recall::Recall>>,
    pub missed_at: Option<u64>,
    pub refresh_again: Option<(crate::house::refresh::Cause, Option<String>)>,
    pub reshow_owed: Vec<Kind>,
    pub reshow_open: bool,
    pub trip: Option<crate::house::refresh::Trip>,
    pub trip_more: crate::house::refresh::More,
    pub waits_turned: Vec<(crate::task::Kind, u64)>,
    pub trip_me: String,
    pub trip_tail: bool,
    pub sync_asked: bool,
    pub sync_said_at: Option<u64>,
    pub catch_up_due: bool,
    pub one_act: bool,
    pub reads_only: Option<u64>,
    pub post_listener: Option<crate::house::post::listen::Listener>,
    pub post: crate::house::post::page::Page,
    pub quiet: bool,
    pub lookout: Option<(String, Vec<crate::house::lookout::Entry>)>,
    pub watch_at: Option<(std::path::PathBuf, [u8; 32])>,
    pub bo_sweep_due: bool,
    pub act_open: Option<(String, u64, String)>,
    pub acts: Option<crate::house::home::Find>,
    pub wl_txs: Option<crate::house::home::Find>,
    pub pl_confirm: bool,
    pub pl_seek: bool,
    pub bo_opening: Option<String>,
    pub order_wish: Option<(crate::house::shell::Seat, String, u64)>,
    pub bo_opening_tab: crate::house::buyer_orders::Tab,
    pub bo_opening_chain: Option<u64>,
    pub bo_open_kind: Option<crate::task::Kind>,
    pub bo_open_owed: bool,
    pub bo_receipt_owed: Option<String>,
    pub focused: bool,
    pub watch_read: bool,
    pub cand_names: (u64, String, Vec<(String, String)>),
    pub watch: Option<Watch>,
    pub pl_paid_seen: u64,
    pub act_company: bool,
    pub goods_confirm: Option<&'static str>,
    pub sync_done_at: Option<u64>,
    pub close_asked: bool,
    pub goto: Option<Option<crate::house::seller::Page>>,
    pub goto_landed: Option<crate::house::seller::Page>,
    pub role_landed: Option<String>,
    pub goto_section: Option<crate::nav::Section>,
    pub flying: Vec<(Kind, Flying)>,
    pub retry: Vec<(Kind, crate::house::act::Act)>,
    pub retry_next: Option<(Kind, crate::house::act::Act)>,
    pub not_started: Option<String>,
    pub acting: Option<crate::house::action::Action>,
    pub busy_on: Option<Kind>,
}

impl Default for Desk {
    fn default() -> Self {
        let mut desk = Desk {
            door_held: std::collections::VecDeque::new(),
            door_cleared: false,
            door_told: Vec::new(),
            door_lines: std::collections::VecDeque::new(),
            sh: crate::house::shell::Shell::default(),
            tr: crate::house::steps::Trace::default(),
            data: String::new(),
            addr: String::new(),
            addr_seat: None,
            session: eravon_vault::session::Session::locked(""),
            first: None,
            ready: crate::house::first::Ready::default(),
            wizard_due: false,
            net_due: false,
            wizard_up: None,
            owed: Vec::new(),
            swept_at: 0,
            period_at: None,
            chased: Vec::new(),
            sweep_flying: false,
            relist_owed: false,
            pending_export: None,
            wl_form: WlForm::default(),
            wl_again: String::new(),
            wl_from: None,
            wl_all_fill: false,
            bridge_form: None,
            bridge_sends: false,
            lit_flow: None,
            swap_form: None,
            vault_fund: None,
            vault_adjust: None,
            wl_receive: false,
            bo_kit: None,
            bo_first: String::new(),
            bo_note: String::new(),
            wiz_role: None,
            wiz_chain: None,
            wiz_chain_done: false,
            wiz_test: false,
            chain_check: None,
            wallet_check: None,
            chain_saved: None,
            reading: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            chain_last: None,
            door_local: None,
            slip: None,
            nodes_touched: Vec::new(),
            new_chain: None,
            new_test: None,
            new_landing: None,
            chain_homed: None,
            wiz_custom: false,
            pending_url: VecDeque::new(),
            web: None,
            opens: None,
            pay_cancel: None,
            pay_step: Arc::new(AtomicU8::new(0)),
            pay_order: Arc::new(std::sync::atomic::AtomicU64::new(0)),
            pay_halt: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            pay_seen: Arc::new(std::sync::Mutex::new(None)),
            chain_at: Arc::new(AtomicUsize::new(0)),
            remind: Vec::new(),
            reminding: Vec::new(),
            reminded: Vec::new(),
            remind_told: None,
            queue_query: String::new(),
            book_q: String::new(),
            book_form: None,
            book_bad: None,
            book_wrote: None,
            link_paid: None,
            complaint: None,
            add_form: None,
            info: None,
            goods_bar: None,
            goods_publish: false,
            goods_import: None,
            settle_form: None,
            pl_payout: None,
            pay_payout: None,
            bo_input: String::new(),
            bo_sheet: None,
            bo_tab_wish: None,
            notices: Default::default(),
            rename: None,
            confirm_remove: false,
            goods_after_leave: None,
            goods_search: None,
            set_card: None,
            consent: None,
            rows_gen: 0,
            refresh_cause: None,
            probes: Vec::new(),
            missed_at: None,
            refresh_again: None,
            reshow_owed: Vec::new(),
            reshow_open: false,
            trip: None,
            trip_more: Default::default(),
            waits_turned: Vec::new(),
            trip_me: String::new(),
            trip_tail: false,
            sync_asked: false,
            sync_said_at: None,
            catch_up_due: false,
            one_act: false,
            reads_only: None,
            post_listener: None,
            post: crate::house::post::page::Page::default(),
            quiet: false,
            lookout: None,
            watch_at: None,
            bo_sweep_due: false,
            act_open: None,
            acts: None,
            wl_txs: None,
            pl_confirm: false,
            pl_seek: false,
            bo_opening: None,
            order_wish: None,
            bo_opening_tab: crate::house::buyer_orders::Tab::Overview,
            bo_opening_chain: None,
            bo_open_kind: None,
            bo_open_owed: false,
            bo_receipt_owed: None,
            focused: true,
            watch_read: false,
            cand_names: (u64::MAX, String::new(), Vec::new()),
            watch: None,
            pl_paid_seen: 0,
            act_company: false,
            goods_confirm: None,
            sync_done_at: None,
            clock: None,
            close_asked: false,
            goto: None,
            goto_landed: None,
            role_landed: None,
            goto_section: None,
            flying: Vec::new(),
            retry: Vec::new(),
            retry_next: None,
            not_started: None,
            acting: None,
            busy_on: None,
        };
        desk.sh.seller.field.home = crate::house::seam::user_home("");
        desk
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalletSheet {
    Swap,
    Cross,
}

impl Desk {
    pub fn wallet_sheet(&self) -> Option<WalletSheet> {
        if self.swap_form.is_some() {
            Some(WalletSheet::Swap)
        } else if self.bridge_form.as_ref().is_some_and(|f| f.entry == Entry::Wallet) {
            Some(WalletSheet::Cross)
        } else {
            None
        }
    }

    pub(crate) fn open_swap(&mut self, f: SwapForm) {
        self.bridge_form = self.bridge_form.take().filter(|b| b.entry != Entry::Wallet);
        self.swap_form = Some(f);
    }

    pub(crate) fn open_cross(&mut self, f: BridgeForm) {
        if f.entry == Entry::Wallet {
            self.swap_form = None;
        }
        self.bridge_form = Some(f);
    }

    pub(crate) fn drop_typed(&mut self) {
        self.wl_form = WlForm::default();
        if let Some(f) = self.swap_form.as_mut() {
            f.amount.clear();
        }
        if let Some(f) = self.bridge_form.as_mut() {
            f.amount.clear();
            f.fill = false;
        }
        self.wl_again.clear();
        self.wl_from = None;
        self.book_q.clear();
        self.book_form = None;
        self.book_bad = None;
    }
}

impl Desk {
    pub fn seat(&self) -> Seat {
        self.sh.seat()
    }

    pub fn flying(&self, k: Kind) -> Option<Flying> {
        self.flying.iter().find(|(x, _)| *x == k).map(|(_, f)| *f)
    }

    pub fn flush(&mut self) {
        if !self.data.is_empty() {
            let _ = self.tr.save(&self.data);
        }
    }

    pub fn shown(&mut self) -> Vec<Arc<eravon_chain::recall::Recall>> {
        crate::house::sync::chains_of(&self.data, &self.addr, crate::house::sync::ALL).into_iter().map(|chain| self.shown_on(chain)).collect()
    }

    pub fn shown_on(&mut self, chain: u64) -> Arc<eravon_chain::recall::Recall> {
        let r = crate::house::refresh::shown_on(&self.sh, &self.addr, chain);
        self.probes.push(r.clone());
        if self.probes.len() > 16 {
            self.probes.remove(0);
        }
        r
    }

    pub fn misses(&self) -> Vec<(u64, eravon_chain::recall::Want)> {
        let mut out: Vec<(u64, eravon_chain::recall::Want)> = Vec::new();
        for (chain, w) in self.probes.iter().flat_map(|r| r.wants().into_iter().map(|w| (r.store().chain, w))) {
            if !self.chased.contains(&(chain, w.clone())) && !out.iter().any(|(c, x)| *c == chain && *x == w) {
                out.push((chain, w));
            }
        }
        out
    }

    pub fn now_on(&self, chain: u64) -> u64 {
        if let Some(c) = self.clock {
            return c;
        }
        let wall = wall_now();
        self.sh.book_on(chain).filter(|b| b.key.eq_ignore_ascii_case(&self.addr)).and_then(|b| b.chain_now(wall)).unwrap_or(wall)
    }

    pub fn pace_now(&self) -> u64 {
        self.clock.unwrap_or_else(wall_now)
    }

    pub fn now(&self) -> u64 {
        if let Some(c) = self.clock {
            return c;
        }
        let wall = wall_now();
        self.sh.book().filter(|b| b.key.eq_ignore_ascii_case(&self.addr)).and_then(|b| b.chain_now(wall)).unwrap_or(wall)
    }

    pub fn seat_reads(&self) -> bool {
        !self.addr.is_empty()
    }


    pub fn slot_toast(&mut self, slot: &'static str, read: bool, t: crate::house::shell::Toast) {
        if read {
            self.sh.toast_read(slot, t);
        } else {
            self.sh.toast(t);
        }
    }

    pub fn slot_ok(&mut self, slot: &'static str, read: bool) {
        if read {
            self.sh.read_ok(slot);
        }
    }

    pub fn busy_said(&mut self) {
        let detail = self.busy_on.map(|k| crate::house::sync::task_word(crate::lang::lang(), k));
        self.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Bad, head: crate::house::i18n::t(crate::house::i18n::Key::ErrBusy), next: String::new(), detail });
    }

    pub fn retry_on(&mut self, kind: Kind, a: crate::house::act::Act) {
        self.retry_next = Some((kind, a));
    }

    pub fn launched(&mut self, kind: Kind) {
        self.retry.retain(|(k, _)| *k != kind);
        if let Some((k, a)) = self.retry_next.take() {
            if k == kind || kind.act_page() == Some(k) {
                self.retry.push((kind, a));
            }
        }
    }

    pub fn queue_remind(&mut self, owner: &str, system: &[eravon_home::notes::Note]) {
        for n in system {
            let out = |r: &Remind| r.owner == owner && r.key == n.key;
            if !self.remind.iter().chain(&self.reminding).any(out) && !self.reminded.iter().any(|(o, k)| o == owner && *k == n.key) {
                self.remind.push(Remind { owner: owner.to_string(), key: n.key.clone(), say: crate::house::i18n::library(crate::lang::lang(), &n.say), title: None });
            }
        }
    }

    pub fn queue_told(&mut self, owner: &str, told: &[crate::house::lookout::Notice]) {
        for n in told {
            let out = |r: &Remind| r.owner == owner && r.key == n.id;
            if !self.remind.iter().chain(&self.reminding).any(out) && !self.reminded.iter().any(|(o, k)| o == owner && *k == n.id) {
                self.remind.push(Remind { owner: owner.to_string(), key: n.id.clone(), say: n.body.clone(), title: Some(n.title.clone()) });
            }
        }
    }

    pub fn take_remind(&mut self) -> Vec<Remind> {
        self.reminding = std::mem::take(&mut self.remind);
        self.reminding.clone()
    }

    pub fn remind_unsent(&mut self) {
        let back = std::mem::take(&mut self.reminding);
        self.remind.splice(0..0, back);
    }

    pub fn remind_landed(&mut self, sent: &[(Remind, Option<String>)]) {
        self.reminding.clear();
        self.reminded.extend(sent.iter().filter(|(_, e)| e.is_none()).map(|(r, _)| (r.owner.clone(), r.key.clone())));
    }

    pub fn remind_tell(&mut self, mut unsent: Vec<(String, String)>) -> bool {
        unsent.sort();
        unsent.dedup();
        if unsent.is_empty() {
            self.remind_told = None;
            return false;
        }
        if self.remind_told.as_ref() == Some(&unsent) {
            return false;
        }
        self.remind_told = Some(unsent);
        true
    }
}

pub fn wall_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Default)]
pub struct Consent {
    pub identity: String,
    pub role: Option<usize>,
    pub pin: crate::secret::Secret,
    pub text: Option<String>,
    pub trouble: Option<crate::fault::Fault>,
}

#[cfg(test)]
mod remind_tests {
    use super::Remind;

    fn note(key: &str) -> eravon_home::notes::Note {
        eravon_home::notes::Note { kind: eravon_home::notes::Kind::Deliver, chain: 1, key: key.to_string(), subject: String::new(), instance: String::new(), say: key.to_string(), deadline: 1, items: Vec::new(), act: true, ring_at: Some(0), flow: String::new() }
    }

    fn keys(v: &[Remind]) -> Vec<String> {
        v.iter().map(|r| r.key.clone()).collect()
    }

    #[test]
    fn a_deadline_read_again_while_its_notice_is_out_or_after_it_went_is_not_sent_twice() {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let d = &mut sh.desk;
        d.queue_remind("0xa1", &[note("due")]);
        let out = d.take_remind();
        assert_eq!(keys(&out), ["due"]);
        d.queue_remind("0xa1", &[note("due")]);
        assert!(d.remind.is_empty(), "victim: a seller or buyer shown the same deadline twice when a home read started before the send was recorded lands while it is out");
        d.remind_landed(&[(out[0].clone(), None)]);
        d.queue_remind("0xa1", &[note("due")]);
        assert!(d.remind.is_empty(), "a read started before the sent mark was written lands after the send");
        d.queue_remind("0xb2", &[note("due")]);
        assert_eq!(keys(&d.remind), ["due"], "the same deadline of another owner is its own notice");
    }

    #[test]
    fn a_notice_that_did_not_go_out_is_queued_again_by_the_next_read() {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let d = &mut sh.desk;
        d.queue_remind("0xa1", &[note("due")]);
        let out = d.take_remind();
        d.remind_landed(&[(out[0].clone(), Some("no notifier".to_string()))]);
        d.queue_remind("0xa1", &[note("due")]);
        assert_eq!(keys(&d.remind), ["due"], "victim: a seller whose notice failed and never comes again");
        let _ = d.take_remind();
        d.remind_unsent();
        assert_eq!(keys(&d.remind), ["due"], "a send that never started gives its notices back");
        let _ = d.take_remind();
        sh.house_failed(crate::task::Kind::Remind, &crate::fault::Fault::known(crate::fault::Known::DialogUnavailable, String::new()));
        sh.desk.queue_remind("0xa1", &[note("due")]);
        assert_eq!(keys(&sh.desk.remind), ["due"], "a send task that failed frees its notices for the next read");
    }
}

#[cfg(test)]
mod remind_told_tests {
    fn k(o: &str, key: &str) -> (String, String) {
        (o.to_string(), key.to_string())
    }

    #[test]
    fn a_batch_of_reminders_that_did_not_go_out_is_told_once_until_it_changes() {
        let mut d = super::Desk::default();
        assert!(d.remind_tell(vec![k("0xa", "n1"), k("0xa", "n2")]), "the first failure is told");
        assert!(!d.remind_tell(vec![k("0xa", "n2"), k("0xa", "n1")]), "the same batch failing again a minute later is not told again");
        assert!(d.remind_tell(vec![k("0xa", "n1"), k("0xa", "n2"), k("0xa", "n3")]), "a new reminder in the failed batch is a change");
        assert!(!d.remind_tell(Vec::new()), "a batch that went out says nothing");
        assert!(d.remind_tell(vec![k("0xa", "n1"), k("0xa", "n2"), k("0xa", "n3")]), "after one went out, the next failure is told again");
    }
}
