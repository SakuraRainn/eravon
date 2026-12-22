use eravon_link as k3;
use eravon_literals::json::Out;
use eravon_terms as k2;

use crate::house::seller::Said;


pub mod by_link;
mod import;
mod company;
mod verify;
pub use verify::{deposit_gap, land_link, open_plan, verify, verify_listing, NOT_LISTING};
pub(crate) use verify::paid_view;
use verify::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Pay,
    Import,
}

impl Tab {
    pub const fn name(self) -> &'static str {
        match self {
            Tab::Pay => crate::house::seam::PL_TAB_PAY,
            Tab::Import => crate::house::seam::PL_TAB_IMPORT,
        }
    }

    pub fn of(s: &str) -> Option<Tab> {
        match s {
            crate::house::seam::PL_TAB_PAY => Some(Tab::Pay),
            crate::house::seam::PL_TAB_IMPORT => Some(Tab::Import),
            _ => None,
        }
    }
}

pub use eravon_cli::deskops::paypage::{Cand, Opened, State};

pub fn cand_why(c: &Cand, lang: crate::house::i18n::Lang) -> String {
    if c.refusal.is_empty() {
        crate::house::i18n::library(lang, &c.note)
    } else {
        crate::house::refusal::line(lang, &c.refusal, &c.note)
    }
}

pub trait Why {
    fn why(&self, lang: crate::house::i18n::Lang) -> String;
}

impl Why for Cand {
    fn why(&self, lang: crate::house::i18n::Lang) -> String {
        cand_why(self, lang)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Import {
    pub file: Option<(String, Vec<u8>)>,
    pub said: Option<Said>,
    pub done: Option<eravon_import::import::Done>,
    pub at: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaidView {
    pub buyer_key: String,
    pub bumped: bool,
    pub instance: String,
    pub case_id: String,
    pub id: String,
    pub stop: &'static str,
    pub pay_tx: String,
    pub open_tx: String,
    pub short_address: String,
    pub gap: String,
    pub decimals: Option<u64>,
    pub stale: Option<Said>,
    pub chain: u64,
    pub receipt: String,
    pub funded: bool,
}

impl PaidView {
    pub fn settled(&self) -> bool {
        matches!(self.stop, "opened" | "awaitSeller")
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Back {
    pub url: String,
    pub shown: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackSlot {
    pub link: String,
    pub to: Result<Back, Said>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Went {
    Going,
    Failed,
    Done,
}

impl Went {
    pub const fn word(self) -> &'static str {
        match self {
            Went::Going => "going",
            Went::Failed => "failed",
            Went::Done => "done",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackSent {
    pub url: String,
    pub shown: String,
    pub went: Went,
}

#[derive(Clone, Debug, Default)]
pub struct PayLink {
    pub ticket: crate::house::Ticket,
    pub owner: String,
    pub history: crate::house::history::Hist,
    pub tab: Tab,
    pub link: String,
    pub wants_open: bool,
    pub opened: Option<Result<Opened, Said>>,
    pub opened_for: String,
    pub pick: Option<usize>,
    pub payout: String,
    pub payout_said: Option<Said>,
    pub payout_tried: String,
    pub import: Import,
    pub key_for: Option<Result<eravon_cli::buyer::Pick, Said>>,
    pub paid: Option<Result<PaidView, Said>>,
    pub form: Option<eravon_pay::company::Form>,
    pub export_dir: String,
    pub company: Option<Result<CoView, Said>>,
    pub company_on: bool,
    pub co_open: Option<Result<String, Said>>,
    pub ask: Option<crate::house::ask::TimeAsk>,
    pub export_why: Option<Said>,
    pub held: Vec<(&'static str, String)>,
    pub inner: Option<PlInner>,
    pub checked: Option<Result<String, Said>>,
    pub chain: Option<u64>,
    pub back: Option<BackSlot>,
    pub back_sent: Option<BackSent>,
    pub landed_for: String,
    pub taken: Option<(String, eravon_pay::pay::Taken)>,
    pub again: Option<String>,
    pub held_said: Option<Said>,
    pub paid_gen: u64,
    pub page: u64,
    pub count: u64,
    pub count_bad: bool,
    pub batch: Option<Batch>,
    pub old_held: Option<(String, bool)>,
    pub answer: Option<Result<Out, eravon_cli::fault::Fault>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlInner {
    Doc(bool),
    Lapse(String),
    History(String),
}

impl PlInner {
    pub fn word(&self) -> &'static str {
        match self {
            PlInner::Doc(true) => "goodsText",
            PlInner::Doc(false) => "deliveryText",
            PlInner::Lapse(_) => "lapse",
            PlInner::History(_) => "history",
        }
    }
}

impl PayLink {
    pub fn segment(&self, goods: bool) -> Option<crate::house::case::Segment> {
        let o = self.verified().as_ref()?.as_ref().ok()?;
        let doc = eravon_terms::doc::terms(o.terms_text.as_ref()?.as_bytes()).ok()?;
        let name = if goods { "goods" } else { "delivery" };
        crate::house::case::segment_of(&doc, goods, self.held.iter().find(|(s, _)| *s == name).map(|(_, t)| t))
    }

    pub fn cand_label(&self, addr: &str) -> String {
        match &self.verified() {
            Some(Ok(o)) => o.cands.iter().find(|c| c.address.eq_ignore_ascii_case(addr)).map(Cand::label).unwrap_or_else(|| eravon_orders::table::short(addr)),
            _ => eravon_orders::table::short(addr),
        }
    }

    pub fn lapses(&self) -> Vec<(String, bool, Result<eravon_cands::lapse::Clocks, String>)> {
        let Some(Ok(o)) = &self.verified() else { return Vec::new() };
        o.cands
            .iter()
            .map(|c| {
                let ck = match o.quotes.get(c.n) {
                    Some(Some(q)) => eravon_cands::lapse::clocks(q),
                    _ => Err(crate::house::i18n::t(crate::house::i18n::Key::SetNotRead)),
                };
                (c.address.clone(), c.kind == "guild", ck)
            })
            .collect()
    }

    pub fn takes_drop(&self) -> bool {
        takes_drop(self.inner.as_ref(), self.segment(false).map(|s| s.text.is_some()))
    }

    pub fn lapse_open(&mut self, who: &str) -> Result<(), String> {
        match self.lapses().into_iter().find(|(a, _, _)| a.eq_ignore_ascii_case(who)) {
            Some((a, _, Ok(_))) => {
                self.inner = Some(PlInner::Lapse(a));
                Ok(())
            }
            Some((_, _, Err(e))) => Err(e),
            None => Err(format!("这条链接的候选里没有 {who}")),
        }
    }

    pub fn check_image(&mut self, bytes: &[u8]) {
        let text = self.segment(true).and_then(|s| s.text);
        self.checked = Some(crate::house::seller::goods::image_check(text.as_deref(), bytes));
    }
}

fn same_hash(a: &str, b: &str) -> bool {
    a.trim_start_matches("0x").eq_ignore_ascii_case(b.trim_start_matches("0x"))
}

fn hold_text(held: &mut Vec<(&'static str, String)>, segments: &[(&'static str, String)], path: &str) -> Result<&'static str, Said> {
    let text = std::fs::read_to_string(path).map_err(|e| Said::bad("E_PL_SEGMENT_READ", crate::fill!(crate::house::i18n::Key::GateFileUnreadable; e.to_string())))?;
    let h = eravon_goods::terms::segment_hash(&text);
    let seg = segments.iter().find(|(_, want)| same_hash(want, &h)).map(|(s, _)| *s).ok_or_else(|| Said::bad("E_PL_SEGMENT_HASH", crate::house::i18n::t(crate::house::i18n::Key::PlSegBad)))?;
    held.retain(|(s, _)| *s != seg);
    held.push((seg, text));
    Ok(seg)
}

fn takes_drop(inner: Option<&PlInner>, delivery_held: Option<bool>) -> bool {
    match inner {
        Some(PlInner::Doc(true)) => true,
        Some(PlInner::Doc(false)) => delivery_held == Some(false),
        _ => false,
    }
}

#[cfg(test)]
mod drops {
    use super::{takes_drop, PlInner};

    #[test]
    fn the_pay_tab_takes_a_drop_only_on_a_text_page_that_checks_it() {
        assert!(!takes_drop(None, Some(false)), "the pay tab itself: the whole window takes the order file");
        assert!(takes_drop(Some(&PlInner::Doc(true)), None));
        assert!(takes_drop(Some(&PlInner::Doc(false)), Some(false)), "delivery text not held: dropped in to check it");
        assert!(!takes_drop(Some(&PlInner::Doc(false)), Some(true)), "delivery text held: nothing to check");
        assert!(!takes_drop(Some(&PlInner::Doc(false)), None), "no delivery text at all");
        assert!(!takes_drop(Some(&PlInner::Lapse("0x01".into())), Some(false)), "a resignation page");
    }
}

#[cfg(test)]
mod cand_why {
    use super::{Cand, Why};
    use crate::house::i18n::Lang;

    pub(super) fn hidden(refusal: &str, note: &str) -> Cand {
        Cand {
            n: 0,
            kind: "judge",
            address: String::new(),
            amanah: String::new(),
            ruling_window: 0,
            premium: String::new(),
            lf: String::new(),
            deposit: String::new(),
            priced_at_open: false,
            priced_why: (String::new(), String::new()),
            by_call: false,
            choosable: false,
            refusal: refusal.into(),
            note: note.into(),
            joined: false,
            covenant: None,
            name: String::new(),
            unadded: Vec::new(),
        }
    }

    #[test]
    fn the_one_candidate_that_can_be_chosen_is_chosen_for_the_buyer_and_no_other_choice_is_made_or_undone() {
        let page = |open: &[bool]| {
            let mut o = super::reread_tests::opened();
            o.cands = open.iter().enumerate().map(|(i, ok)| Cand { n: i, choosable: *ok, ..hidden("", "") }).collect();
            super::PayLink { link: "eravon://a".into(), opened_for: "eravon://a".into(), opened: Some(Ok(o)), ..Default::default() }
        };
        let mut one = page(&[false, true]);
        one.pick_alone();
        assert_eq!(one.pick, Some(1), "victim: a buyer made to pick the only judge there is before the pay key shows");
        let mut two = page(&[true, true]);
        two.pick_alone();
        assert_eq!(two.pick, None, "two that can be chosen: the buyer chooses");
        let mut none = page(&[false, false]);
        none.pick_alone();
        assert_eq!(none.pick, None, "none that can be chosen: nothing is chosen");
        let mut kept = page(&[true, false]);
        kept.pick = Some(1);
        kept.pick_alone();
        assert_eq!(kept.pick, Some(1), "a choice the page already holds is not changed");
    }

    #[test]
    fn a_hidden_candidates_reason_is_said_in_the_pages_language() {
        let made = "判官资料现在供的是 0x01,不是本单的 0x02";
        let mut c = hidden("E_ACT_JUDGE_AMANAH", made);
        for lang in [Lang::En, Lang::Zh] {
            assert_eq!(c.why(lang), crate::house::refusal::what(lang, "E_ACT_JUDGE_AMANAH").expect("in the table"), "{lang:?}");
        }
        assert!(!c.why(Lang::En).chars().any(|x| ('\u{4e00}'..='\u{9fff}').contains(&x)), "{}", c.why(Lang::En));
        assert!(!c.why(Lang::Zh).contains("0x") && !c.why(Lang::Zh).contains("E_"), "{}", c.why(Lang::Zh));
        assert_eq!(c.note_said(), made, "a gate's own note is written alone");
        c.joined = true;
        assert_eq!(c.note_said(), format!("E_ACT_JUDGE_AMANAH · {made}"), "a chain check's note is written after its name");
        let party = hidden("E_P3_JUDGE_PARTY", crate::house::seam::PL_PARTY);
        assert_eq!(party.why(Lang::En), crate::house::i18n::library(Lang::En, crate::house::seam::PL_PARTY));
        let unnamed = hidden("", "以调用同意而未放行");
        assert_eq!(unnamed.why(Lang::En), crate::house::i18n::library(Lang::En, "以调用同意而未放行"));
    }
}

#[cfg(test)]
mod held_texts {
    #[test]
    fn a_dropped_text_is_held_only_for_the_segment_its_hash_names() {
        let dir = std::env::temp_dir().join(format!("eravon-seg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("临时目录");
        let put = |n: &str, b: &[u8]| {
            let p = dir.join(n);
            std::fs::write(&p, b).expect("写");
            p.display().to_string()
        };
        let goods = "一张 A2 海报,私密说明";
        let delivery = "PNG 原图一份";
        let segs = [("goods", format!("0x{}", eravon_goods::terms::segment_hash(goods).trim_start_matches("0x").to_ascii_uppercase())), ("delivery", eravon_goods::terms::segment_hash(delivery))];
        let mut held = Vec::new();
        assert_eq!(super::hold_text(&mut held, &segs, &put("g.md", goods.as_bytes())), Ok("goods"));
        assert_eq!(super::hold_text(&mut held, &segs, &put("d.md", delivery.as_bytes())), Ok("delivery"));
        assert_eq!(super::hold_text(&mut held, &segs, &put("g2.md", goods.as_bytes())), Ok("goods"));
        assert_eq!(held.len(), 2, "one text per segment");
        assert_eq!(super::hold_text(&mut held, &segs, &put("x.md", "别的正文".as_bytes())).map_err(|e| e.name), Err("E_PL_SEGMENT_HASH".to_string()));
        assert_eq!(super::hold_text(&mut held, &segs, &put("bin", &[0xff, 0xfe, 0x00])).map_err(|e| e.name), Err("E_PL_SEGMENT_READ".to_string()));
        assert_eq!(super::hold_text(&mut held, &segs, &dir.join("missing").display().to_string()).map_err(|e| e.name), Err("E_PL_SEGMENT_READ".to_string()));
        assert_eq!(super::hold_text(&mut held, &segs, &put("empty", b"")).map_err(|e| e.name), Err("E_PL_SEGMENT_HASH".to_string()));
        assert_eq!(held.len(), 2, "refusals hold nothing");
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoView {
    pub path: String,
    pub order_file: String,
    pub form: &'static str,
    pub instance: String,
    pub case_id: String,
    pub id: String,
    pub receipt: String,
    pub face: Vec<String>,
    pub time_short: bool,
}

fn held_of(o: &Opened, c: &eravon_pay::check::Chain) -> Result<Option<eravon_pay::pay::Taken>, Said> {
    let Ok(p) = k3::listing::listing(&o.listing) else { return Ok(None) };
    let held = eravon_pay::pay::held(c, &p).map_err(|f| Said::bad(f.name(), f.detail()))?;
    Ok(held.filter(|t| o.cands.iter().any(|x| x.n == t.candidate && x.choosable)))
}

pub fn link_chain(text: &str) -> Option<u64> {
    let (b, _) = k3::transport::decode_link(text.trim().as_bytes()).ok()?;
    k3::link::link(&b).ok().map(|l| l.chain_id)
}

pub fn link_open(data: &str, buyer: &str, chain: u64) -> Result<(), Said> {
    let Some(home) = eravon_vault::store::home_settings(data, buyer).ok().flatten() else { return Ok(()) };
    let name = crate::house::coin::chain_name(chain, None);
    if eravon_vault::chains::is_wallet(&home, chain) {
        return Err(Said::bad(eravon_cli::deskops::chain::E_WALLET_CHAIN, format!("{name}(链 {chain})")));
    }
    eravon_vault::chains::open_on(&home, chain).map_err(|x| match x {
        eravon_vault::chains::Closed::NotAdded(_) => Said::bad(eravon_cli::deskops::chain::E_CHAIN_NOT_ADDED, crate::fill!(crate::house::i18n::Key::PlChainNotAdded; name.clone(), chain.to_string())),
        eravon_vault::chains::Closed::TestMode(_) => Said::bad(eravon_cli::deskops::chain::E_TEST_MODE_FIXED, crate::fill!(crate::house::i18n::Key::PlChainTestMode; name.clone(), chain.to_string())),
    })
}

static PAID_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

static PAGE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl PayLink {
    pub fn open(home: &str, data: &str, owner: &str) -> PayLink {
        let mut p = PayLink { owner: owner.to_string(), page: PAGE.fetch_add(1, std::sync::atomic::Ordering::Relaxed), ..PayLink::default() };
        match crate::house::seam::downloads(home, data) {
            Ok(d) => p.import.at = d,
            Err(s) => p.export_why = Some(s),
        }
        p
    }

    pub fn again(&self) -> Option<&eravon_pay::pay::Taken> {
        let i = self.again.as_ref()?;
        let (l, t) = self.taken.as_ref()?;
        (self.paid.is_none() && *l == self.opened_for && t.signed.instance == *i && self.pick == Some(t.candidate) && t.payout.eq_ignore_ascii_case(&self.payout)).then_some(t)
    }

    pub fn again_number(&self) -> Option<String> {
        let t = self.again()?;
        let chain = self.verified().as_ref()?.as_ref().ok()?.chain_id;
        Some(eravon_literals::constants::order_number(chain, &t.signed.instance))
    }

    pub fn fresh(&mut self) {
        self.again = None;
        self.taken = None;
        self.held_said = None;
    }

    pub fn gap_now(&self, o: &Opened, now: u64) -> Option<String> {
        let n = if self.one_only(now).is_some() { self.count_now().min(1) } else { self.count_now() };
        gap_of(o, n)
    }

    pub fn count_now(&self) -> u64 {
        self.open_batch().map_or_else(|| self.count.clamp(1, eravon_literals::literals::COUNT_MAX), Batch::left)
    }

    fn open_batch(&self) -> Option<&Batch> {
        self.batch.as_ref().filter(|b| b.open())
    }

    pub fn opens_only(&self) -> bool {
        self.count_now() == 0 && self.unfinished()
    }

    pub fn one_only(&self, now: u64) -> Option<&'static str> {
        if self.company_on {
            return Some(ONE_COMPANY);
        }
        let Some(Ok(o)) = self.verified() else { return None };
        let p = k3::listing::listing(&o.listing).ok()?;
        if p.terms.series.is_some() {
            return Some(ONE_SERIES);
        }
        let open = p.order.open_window;
        (p.order.expiry <= now.saturating_add(open)).then_some(ONE_PINNED)
    }

    pub fn set_count(&mut self, n: u64, now: u64) -> Result<u64, &'static str> {
        if self.one_only(now).is_some() && n != 1 {
            return Err(eravon_cli::deskops::launch::E_COUNT_FORM);
        }
        if !(1..=eravon_literals::literals::COUNT_MAX).contains(&n) {
            return Err(eravon_cli::deskops::launch::E_COUNT_FORM);
        }
        self.count = n;
        self.batch.take_if(|b| !b.open());
        if let Some(b) = self.batch.as_mut() {
            b.n = b.placed() + n;
            b.short = None;
        }
        Ok(n)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn afford_now(&self, s: &eravon_vault::session::Session, buyer: &str, registries: &[String], now: u64, n: u64, stop: &dyn Fn() -> bool, at: &dyn Fn(u8)) -> Result<(eravon_pay::pay::Afford, u64, String), Said> {
        let Some(Ok(o)) = self.verified() else { return Err(Said::bad("E_APP_SCRIPT", crate::house::seam::PL_KEY_UNOPENED)) };
        let pick = self.pick.ok_or_else(|| Said::bad("E_APP_SCRIPT", crate::house::seam::PL_KEY_NO_PICK))?;
        let p = k3::listing::listing(&o.listing).map_err(|e| Said::bad(e.token.name(), crate::house::i18n::t(crate::house::i18n::Key::PlLinkBroken)))?;
        let c = eravon_pay::check::Chain::of(s.data(), buyer, o.chain_id, registries, now).map_err(|f| Said::bad(&f.token, f.detail))?;
        eravon_pay::pay::afford(&eravon_pay::pay::PayIn { c: &c, s, link: &o.link, listing: &o.listing, p: &p, candidate: pick, payout: &self.payout, writer: crate::house::seam::WRITER, attachments: &[], stop, at, taken: None, back: None }, n)
            .map(|a| (a, o.chain_id, p.token.clone()))
            .map_err(|f| Said::bad(&f.token, f.detail))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn pay_batch(&mut self, s: &eravon_vault::session::Session, buyer: &str, registries: &[String], now: u64, stop: &dyn Fn() -> bool, at: &dyn Fn(u8), order_at: &dyn Fn(u64), halted: &dyn Fn() -> bool) {
        self.pay_page(now, &mut |pl, n| pl.afford_now(s, buyer, registries, now, n, stop, at), &mut |pl, at_now| pl.pay(s, buyer, registries, at_now, stop, at), order_at, halted);
    }

    fn unfinished(&self) -> bool {
        let Some((_, t)) = self.taken.as_ref().filter(|(l, _)| !l.is_empty() && *l == self.opened_for) else { return false };
        let same = self.pick == Some(t.candidate) && t.payout.eq_ignore_ascii_case(&self.payout);
        same && self.open_batch().is_some_and(|b| b.rows.iter().any(|r| r.instance.eq_ignore_ascii_case(&t.signed.instance) && !r.settled()))
    }

    fn entered(&mut self) -> bool {
        let Some(b) = self.batch.as_mut() else { return false };
        b.stopped = b.take(&self.paid);
        b.stopped.is_none() && self.paid.is_some()
    }

    fn pay_page(&mut self, now: u64, afford: &mut dyn FnMut(&Self, u64) -> Result<(eravon_pay::pay::Afford, u64, String), Said>, one: &mut dyn FnMut(&mut Self, u64), order_at: &dyn Fn(u64), halted: &dyn Fn() -> bool) {
        let open = self.open_batch().is_some();
        let want = self.count_now();
        let n = batch_n(if self.one_only(now).is_some() { want.min(1) } else { want });
        if self.company_on || (!open && n <= 1) {
            self.batch.take_if(|b| !b.open());
            one(self, now);
            return;
        }
        let first = self.unfinished();
        if !open {
            self.batch = Some(Batch { n, ..Batch::default() });
        } else if let Some(b) = self.batch.as_mut() {
            (b.short, b.stopping) = (None, false);
        }
        if first {
            order_at(0);
            one(self, now);
            if !self.entered() {
                return;
            }
        }
        if n > 0 {
            let (stopped, short) = match afford(self, n) {
                Ok((a, chain, token)) => (None, (a.covers() < n).then(|| short_of(&a, n, chain, &token))),
                Err(e) => (Some(e), None),
            };
            if stopped.is_some() || short.is_some() {
                self.paid = stopped.clone().map(Err);
                self.paid_gen = PAID_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let keep = short.is_some() || open;
                self.batch = self.batch.take().filter(|_| keep).map(|b| Batch { stopped, short, ..b });
                return;
            }
        }
        for k in 0..n {
            if (k > 0 || first) && halted() {
                if let Some(b) = self.batch.as_mut() {
                    b.stopped = Some(Said { tone: crate::house::seller::Tone::Note, name: "stopped".into(), detail: crate::house::i18n::t(crate::house::i18n::Key::PlBatchStopped) });
                }
                return;
            }
            order_at(k);
            if k > 0 || self.taken.as_ref().is_some_and(|(_, t)| self.batch.as_ref().is_some_and(|b| b.has(&t.signed.instance))) {
                self.taken = None;
                self.again = None;
            }
            one(self, now.saturating_add(k).saturating_add(u64::from(first)));
            if !self.entered() {
                return;
            }
        }
        if first || n > 0 {
            self.taken = None;
        }
    }

    pub fn verified(&self) -> &Option<Result<Opened, Said>> {
        static NONE: Option<Result<Opened, Said>> = None;
        if self.opened_for == self.link.trim() { &self.opened } else { &NONE }
    }

    pub fn open_link(&mut self, text: &str, buyer: &str, data: &str, registries: &[String], now: u64) {
        self.open_landing(text, buyer, data, registries, now, &|_| {});
    }

    pub fn open_landing(&mut self, text: &str, buyer: &str, data: &str, registries: &[String], now: u64, land: &dyn Fn(&Opened)) {
        let s = eravon_cli::deskops::launch::split(text.trim());
        let again = reopens(&s, &self.link);
        self.count = match s.count {
            Some(Ok(n)) => n,
            _ if again => self.count,
            _ => 1,
        };
        self.count_bad = matches!(s.count, Some(Err(_)));
        self.batch = None;
        let kept = self.back.take().filter(|b| again && b.link == s.link);
        self.back = match s.back {
            Some(r) => Some(BackSlot { link: s.link.clone(), to: r.and_then(|u| back_to(&u)).map_err(back_refused) }),
            None => kept,
        };
        self.back_sent = None;
        self.landed_for.clear();
        self.taken = None;
        self.again = None;
        self.held_said = None;
        self.history = None;
        self.link = s.link;
        self.wants_open = false;
        self.pick = None;
        self.paid = None;
        self.inner = None;
        self.checked = None;
        self.key_for = None;
        self.form = None;
        self.company = None;
        self.co_open = None;
        self.payout = buyer.to_ascii_lowercase();
        self.payout_said = None;
        self.payout_tried.clear();
        self.chain = link_chain(&self.link);
        let chain = self.chain_for(buyer, data, registries, now);
        self.opened = Some(verify(&self.link, buyer, chain.as_ref(), land));
        self.opened_for = self.link.clone();
        self.old_held = match (&self.opened, chain.as_ref()) {
            (Some(Ok(o)), Ok(c)) => o.followed.as_ref().and_then(|f| k3::listing::listing(&f.from_listing).ok()).and_then(|p| eravon_pay::pay::unsettled(c, &p).ok().flatten()).map(|(t, full)| (eravon_literals::constants::order_number(o.chain_id, &t.signed.instance), full)),
            _ => None,
        };
        if let (Some(Ok(o)), Ok(c)) = (&self.opened, chain.as_ref()) {
            match held_of(o, c) {
                Ok(Some(t)) => {
                    self.pick = Some(t.candidate);
                    self.payout = t.payout.clone();
                    self.again = Some(t.signed.instance.clone());
                    self.taken = Some((self.opened_for.clone(), t));
                }
                Ok(None) => {}
                Err(s) => self.held_said = Some(s),
            }
        }
        self.pick_alone();
        if matches!(&self.opened, Some(Err(e)) if e.name == NOT_LISTING) {
            self.back = None;
        }
        let segs = match &self.verified() {
            Some(Ok(o)) => o.segments.clone(),
            _ => Vec::new(),
        };
        self.held.retain(|(s, t)| segs.iter().any(|(x, h)| x == s && same_hash(h, &eravon_goods::terms::segment_hash(t))));
    }

    fn chain_for(&self, buyer: &str, data: &str, registries: &[String], now: u64) -> Result<eravon_pay::check::Chain, eravon_pay::fault::Fault> {
        match (buyer.is_empty(), self.chain) {
            (true, _) => Err(eravon_pay::fault::Fault::new("E_P3_NO_KEY", crate::house::i18n::t(crate::house::i18n::Key::PlNoKey))),
            (false, Some(on)) => match link_open(data, buyer, on) {
                Ok(()) => eravon_pay::check::Chain::of(data, buyer, on, registries, now),
                Err(s) => Err(eravon_pay::fault::Fault::new(s.name, s.detail)),
            },
            (false, None) => Err(eravon_pay::fault::Fault::new("E_P3_NOT_LINK", crate::house::i18n::t(crate::house::i18n::Key::PlNotPayLink))),
        }
    }

    pub fn reread(&mut self, buyer: &str, data: &str, registries: &[String], now: u64) {
        if !matches!(self.verified(), Some(Ok(_))) {
            return;
        }
        let chain = self.chain_for(buyer, data, registries, now);
        if let Some(Ok(o)) = self.opened.as_mut() {
            reread_balance(o, chain.as_ref());
        }
    }

    pub fn attach(&mut self, path: &str) -> Result<&'static str, Said> {
        let Some(Ok(o)) = &self.verified() else { return Err(Said::bad("E_APP_SCRIPT", crate::house::seam::PL_KEY_UNOPENED)) };
        let segments = o.segments.clone();
        hold_text(&mut self.held, &segments, path)
    }

    pub fn pick_alone(&mut self) {
        if self.pick.is_some() {
            return;
        }
        let Some(Ok(o)) = self.verified() else { return };
        let mut open = o.cands.iter().filter(|c| c.choosable);
        if let (Some(c), None) = (open.next(), open.next()) {
            self.pick = Some(c.n);
        }
    }

    pub fn choose(&mut self, n: usize) -> Result<(), String> {
        let Some(Ok(o)) = &self.verified() else { return Err(crate::house::seam::PL_KEY_UNOPENED.into()) };
        match o.cands.iter().find(|c| c.n == n) {
            Some(c) if c.choosable => {
                self.pick = Some(n);
                Ok(())
            }
            Some(c) => Err(crate::fill!(crate::house::i18n::Key::PlCandBlocked; c.note.to_string())),
            None => Err(crate::fill!(crate::house::i18n::Key::PlNoCand; n.to_string())),
        }
    }

    pub fn set_payout(&mut self, v: &str) {
        match eravon_vault::payout::accept(v.trim()) {
            Ok(a) => {
                self.payout = a;
                self.payout_said = None;
                self.payout_tried.clear();
            }
            Err(e) => {
                self.payout_said = Some(crate::house::said_of(&e));
                self.payout_tried = v.to_string();
            }
        }
    }

    pub fn payout_gap(&self) -> Option<&'static str> {
        if self.payout_said.is_some() && !self.payout_tried.trim().is_empty() {
            Some(crate::house::seam::PL_KEY_PAYOUT_BAD)
        } else if self.payout.is_empty() || self.payout_said.is_some() {
            Some(crate::house::seam::PL_KEY_NO_PAYOUT)
        } else {
            None
        }
    }

    pub fn pay_key(&self) -> Result<(), &'static str> {
        let Some(Ok(o)) = &self.verified() else { return Err(crate::house::seam::PL_KEY_UNOPENED) };
        match checks_of(&o.steps) {
            Checks::Pass => {}
            Checks::Fail => return Err(crate::house::seam::PL_KEY_FAILED),
            Checks::Due => return Err(crate::house::seam::PL_KEY_DUE),
        }
        let Some(n) = self.pick else { return Err(crate::house::seam::PL_KEY_NO_PICK) };
        if !o.cands.iter().any(|c| c.n == n && c.choosable) {
            return Err(crate::house::seam::PL_KEY_NO_PICK);
        }
        if let Some(why) = self.payout_gap() {
            return Err(why);
        }
        if !self.landed_for.is_empty() && self.landed_for == self.link.trim() {
            return Err(crate::house::seam::PL_KEY_PAID);
        }
        if self.held_said.is_some() {
            return Err(crate::house::seam::PL_KEY_HELD_UNREAD);
        }
        Ok(())
    }

    pub fn back_due(&mut self) -> Option<String> {
        if let Some(b) = self.batch.clone().filter(|b| b.n > 1) {
            if !b.done() {
                return None;
            }
            self.landed_for = self.opened_for.clone();
            let opened_for = self.opened_for.clone();
            let BackSlot { to: Ok(to), .. } = self.back.take_if(|x| x.to.is_ok() && x.link == opened_for)? else { return None };
            let url = back_batch(&to.url, &b);
            self.back_sent = Some(BackSent { url: url.clone().unwrap_or_default(), shown: to.shown, went: if url.is_some() { Went::Going } else { Went::Failed } });
            return url;
        }
        let Some(Ok(p)) = &self.paid else { return None };
        if p.funded {
            self.landed_for = self.opened_for.clone();
        }
        if !backs(p) {
            if p.funded {
                self.back.take_if(|b| b.to.is_ok());
            }
            return None;
        }
        let opened_for = self.opened_for.clone();
        let BackSlot { to: Ok(b), .. } = self.back.take_if(|b| b.to.is_ok() && b.link == opened_for)? else { return None };
        let url = back_url(&b.url, p);
        self.back_sent = Some(BackSent { url: url.clone(), shown: b.shown, went: Went::Going });
        Some(url)
    }

    pub fn back_again(&mut self) -> Option<String> {
        let b = self.back_sent.as_mut().filter(|b| !b.url.is_empty())?;
        b.went = Went::Going;
        Some(b.url.clone())
    }

    pub fn back_key(&self) -> Option<(&str, bool)> {
        self.back_sent.as_ref().filter(|b| !b.url.is_empty()).map(|b| (b.shown.as_str(), b.went == Went::Going))
    }

    pub fn back_went(&mut self, opened: bool) -> Option<String> {
        let b = self.back_sent.as_mut().filter(|b| b.went == Went::Going)?;
        b.went = if opened { Went::Done } else { Went::Failed };
        Some(b.shown.clone())
    }

    pub fn pay(&mut self, s: &eravon_vault::session::Session, buyer: &str, registries: &[String], now: u64, stop: &dyn Fn() -> bool, at: &dyn Fn(u8)) {
        if crate::house::orders::company_mode(s.data(), buyer).is_some() != self.company_on {
            let changed = Said::bad("E_STORE_STALE", crate::house::i18n::t(crate::house::i18n::Key::ErrESTORESTALE));
            self.paid = None;
            self.company = None;
            self.co_open = None;
            if self.company_on {
                self.company = Some(Err(changed));
            } else {
                self.paid = Some(Err(changed));
                self.paid_gen = PAID_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            }
            return;
        }
        if self.company_on {
            self.paid = None;
            self.co_open = None;
            self.company_export(s.data(), buyer, registries, now);
            return;
        }
        self.company = None;
        self.co_open = None;
        let again = self.taken.as_ref().filter(|(l, _)| *l == self.opened_for).map(|(_, t)| t.clone());
        let mut took = again.clone();
        self.paid = Some((|| {
            self.pay_key().map_err(|w| Said::bad("E_APP_SCRIPT", w))?;
            let Some(Ok(o)) = &self.verified() else { return Err(Said::bad("E_APP_SCRIPT", crate::house::seam::PL_KEY_UNOPENED)) };
            let n = self.pick.ok_or_else(|| Said::bad("E_APP_SCRIPT", crate::house::seam::PL_KEY_NO_PICK))?;
            let p = k3::listing::listing(&o.listing).map_err(|e| Said::bad(e.token.name(), crate::house::i18n::t(crate::house::i18n::Key::PlLinkBroken)))?;
            let c = eravon_pay::check::Chain::of(s.data(), buyer, o.chain_id, registries, now).map_err(|f| Said::bad(&f.token, f.detail))?;
            let attachments: Vec<String> = self.held.iter().map(|(_, t)| t.clone()).collect();
            let back = self.back.as_ref().filter(|b| b.link == self.opened_for).and_then(|b| b.to.as_ref().ok()).map(|b| b.url.clone());
            let r = eravon_pay::pay::pay(&eravon_pay::pay::PayIn {
                c: &c,
                s,
                link: &o.link,
                listing: &o.listing,
                p: &p,
                candidate: n,
                payout: &self.payout,
                writer: crate::house::seam::WRITER,
                attachments: &attachments,
                stop,
                at,
                taken: again.as_ref(),
                back: back.as_deref(),
            }, &mut took)
            .map_err(|f| Said::bad(&f.token, f.detail))?;
            let mut v = paid_view(r);
            v.chain = o.chain_id;
            v.receipt = receipt_kept(s.data(), &c.buyer, &v.id);
            Ok(v)
        })());
        self.taken = took.map(|t| (self.opened_for.clone(), t));
        self.paid_gen = PAID_GEN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn form_of(&self) -> Option<eravon_pay::company::Form> {
        if self.form.is_some() {
            return self.form;
        }
        let Some(Ok(o)) = &self.verified() else { return None };
        let n = self.pick?;
        let q = o.quotes.get(n).cloned().flatten()?;
        let p = eravon_link::listing::listing(&o.listing).ok()?;
        Some(eravon_pay::company::default_form(&q, &p, n))
    }

    pub fn pay_plan(&self) -> Result<(), Said> {
        self.pay_key().map_err(|w| Said::bad("E_APP_SCRIPT", w))?;
        if self.company_on {
            self.form_of().ok_or_else(|| Said::bad("E_APP_SCRIPT", crate::house::seam::PL_KEY_NO_PICK))?;
            if self.export_dir.is_empty() {
                return Err(self.export_why.clone().unwrap_or_else(|| Said::bad("E_P3_EXPORT_DIR", crate::house::i18n::t(crate::house::i18n::Key::OrdersExportDirPick))));
            }
        }
        Ok(())
    }

    pub fn rows(&self) -> Out {
        let mut m: Vec<(&'static str, Out)> = vec![("link", Out::S(self.link.clone())), ("tab", Out::S(self.tab.name().into()))];
        match &self.verified() {
            Some(Ok(o)) => m.push(("opened", opened_rows(o))),
            Some(Err(s)) => m.push(("opened", s.out())),
            None => {}
        }
        if let Some(n) = self.pick {
            m.push(("pick", Out::N(n as u64)));
        }
        m.push(("payout", Out::S(self.payout.clone())));
        if let Some(s) = &self.payout_said {
            m.push(("payoutSaid", s.out()));
        }
        match &self.key_for {
            Some(Ok(p)) => m.push((
                "keyFor",
                Out::O(vec![
                    ("address", Out::S(p.address.clone())),
                    ("bumped", Out::B(p.bumped)),
                    ("instance", Out::S(p.instance.clone())),
                    ("openBy", Out::N(p.open_by)),
                    ("stuck", Out::B(p.stuck)),
                ]),
            )),
            Some(Err(s)) => m.push(("keyFor", s.out())),
            None => {}
        }
        if let Some(t) = self.again() {
            m.push(("again", Out::O(vec![("instance", Out::S(t.signed.instance.clone())), ("openBy", Out::N(t.open_by))])));
        }
        let key = self.pay_key();
        m.push(("payKey", Out::O(vec![("enabled", Out::B(key.is_ok())), ("why", Out::S(key.err().unwrap_or_default().into()))])));
        if let Some(h) = crate::house::history::out(&self.history) {
            m.push(("history", h));
        }
        match &self.paid {
            Some(Ok(p)) => m.push(("paid", paid_rows(p))),
            Some(Err(s)) => m.push(("paid", s.out())),
            None => {}
        }
        if let Some(b) = &self.back {
            m.push((
                "back",
                match &b.to {
                    Ok(x) => Out::O(vec![("shown", Out::S(x.shown.clone())), ("url", Out::S(x.url.clone()))]),
                    Err(s) => s.out(),
                },
            ));
        }
        if self.count > 1 || self.count_bad {
            m.push(("count", Out::N(self.count_now())));
            m.push(("countBad", Out::B(self.count_bad)));
        }
        if let Some(b) = self.batch.as_ref().filter(|b| b.n > 1) {
            let rows: Vec<Out> = b.rows.iter().map(paid_rows).collect();
            let mut v = vec![("done", Out::B(b.done())), ("n", Out::N(b.n)), ("placed", Out::N(b.placed())), ("rows", Out::A(rows))];
            if let Some(r) = b.receipts() {
                v.push(("receipts", Out::S(r)));
            }
            if let Some(x) = &b.short {
                v.push(("short", Out::O(vec![("covers", Out::N(x.covers)), ("fee", Out::B(x.fee)), ("gap", Out::S(x.gap.clone())), ("need", Out::S(x.need.clone()))])));
            }
            if let Some(x) = &b.stopped {
                v.push(("stopped", x.out()));
            }
            v.sort_by(|a, b| a.0.cmp(b.0));
            m.push(("batch", Out::O(v)));
        }
        if let Some(b) = &self.back_sent {
            m.push(("backSent", Out::O(vec![("shown", Out::S(b.shown.clone())), ("state", Out::S(b.went.word().into())), ("url", Out::S(b.url.clone()))])));
        }
        if let Some(f) = self.form_of() {
            m.push(("form", Out::S(f.name().into())));
        }
        match &self.company {
            Some(Ok(v)) => m.push((
                "company",
                Out::O(vec![
                    ("caseId", Out::S(v.case_id.clone())),
                    ("face", Out::A(v.face.iter().map(|x| Out::S(x.clone())).collect())),
                    ("form", Out::S(v.form.into())),
                    ("id", Out::S(v.id.clone())),
                    ("instance", Out::S(v.instance.clone())),
                    ("orderFile", Out::S(v.order_file.clone())),
                    ("path", Out::S(v.path.clone())),
                    ("receipt", Out::S(v.receipt.clone())),
                ]),
            )),
            Some(Err(s)) => m.push(("company", s.out())),
            None => {}
        }
        if let Some(x) = crate::house::ask::out(&self.ask) {
            m.push(("timeAsk", x));
        }
        match &self.co_open {
            Some(Ok(tx)) => m.push(("companyOpen", Out::S(tx.clone()))),
            Some(Err(s)) => m.push(("companyOpen", s.out())),
            None => {}
        }
        if self.verified().as_ref().is_some_and(|o| o.is_ok()) {
            let seg = |goods: bool| match self.segment(goods) {
                None => Out::S(String::new()),
                Some(s) => {
                    let mut v = vec![("hash", Out::S(s.hash.clone())), ("held", Out::B(s.text.is_some())), ("onBoard", Out::B(s.on_board))];
                    if let (true, Some(t)) = (goods, &s.text) {
                        v.push(("goodsRefs", crate::house::case::refs_out(&eravon_goods::refs::read(t))));
                    }
                    Out::O(v)
                }
            };
            m.push(("described", Out::O(vec![("delivery", seg(false)), ("goods", seg(true))])));
            let lapses = self
                .lapses()
                .into_iter()
                .map(|(a, guild, ck)| {
                    let mut v = vec![("a", Out::S(a)), ("guild", Out::B(guild))];
                    match ck {
                        Ok(c) => v.push(("lapse", crate::house::case::lapse_out(&c, guild))),
                        Err(e) => v.push(("refused", Out::S(e))),
                    }
                    Out::O(v)
                })
                .collect();
            m.push(("lapses", Out::A(lapses)));
        }
        if let Some(x) = &self.inner {
            m.push(("inner", Out::S(x.word().into())));
            if let PlInner::Lapse(a) | PlInner::History(a) = x {
                m.push(("innerWho", Out::S(a.clone())));
            }
        }
        match &self.checked {
            Some(Ok(n)) => m.push(("checked", Out::S(n.clone()))),
            Some(Err(s)) => m.push(("checked", s.out())),
            None => {}
        }
        let i = &self.import;
        let mut im: Vec<(&'static str, Out)> = vec![
            ("file", Out::S(i.file.as_ref().map(|x| x.0.clone()).unwrap_or_default())),
            ("pickFrom", Out::S(i.at.clone())),
        ];
        if let Some(d) = &i.done {
            im.push(("done", done_rows(d)));
        }
        if let Some(s) = &i.said {
            im.push(("said", s.out()));
        }
        im.sort_by(|a, b| a.0.cmp(b.0));
        m.push(("import", Out::O(im)));
        m.sort_by(|a, b| a.0.cmp(b.0));
        Out::O(m)
    }
}

pub const BACK_LANDS: [&str; 4] = ["opened", "awaitSeller", "awaitStage", "openMissed"];

fn backs(p: &PaidView) -> bool {
    BACK_LANDS.contains(&p.stop)
}


fn back_to(url: &str) -> Result<Back, &'static str> {
    crate::house::platform::back_ok(url).map(|shown| Back { url: url.to_string(), shown })
}

fn back_refused(name: &'static str) -> Said {
    Said::bad(name, crate::house::i18n::t(crate::house::i18n::Key::PlBackRefused))
}

pub(crate) fn gap_of(o: &Opened, n: u64) -> Option<String> {
    match n {
        0 => None,
        1 => o.gap.clone(),
        _ => gap_times(&o.amount, o.balance.as_deref()?, n),
    }
}

pub(crate) fn gap_times(amount: &str, balance: &str, n: u64) -> Option<String> {
    let need = eravon_pay::pay::times(&k2::u256::U256::from_dec(amount)?, n);
    let have = k2::u256::U256::from_dec(balance)?;
    eravon_cli::deskops::paypage::gap(&need, &have).map(|g| g.to_dec())
}

pub(crate) fn reopens(s: &eravon_cli::deskops::launch::Split, was: &str) -> bool {
    s.back.is_none() && s.count.is_none() && was.trim() == s.link
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Batch {
    pub n: u64,
    pub rows: Vec<PaidView>,
    pub stopped: Option<Said>,
    pub short: Option<Short>,
    pub stopping: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Short {
    pub fee: bool,
    pub need: String,
    pub gap: String,
    pub covers: u64,
}

pub const BACK_SEND_MAX: usize = 2000;
pub const ONE_COMPANY: &str = "company";
pub const ONE_SERIES: &str = "series";
pub const ONE_PINNED: &str = "pinned";

fn short_of(a: &eravon_pay::pay::Afford, n: u64, chain: u64, token: &str) -> Short {
    let lang = crate::lang::lang();
    let fee = a.by_fee < a.by_token;
    let (need, have, decimals, coin) = if fee { (eravon_pay::pay::times(&a.fee_each, n), a.native, Some(u64::from(eravon_literals::constants::NATIVE_DECIMALS)), String::new()) } else { (eravon_pay::pay::times(&a.each, n), a.have, a.decimals, token.to_string()) };
    let gap = need.overflowing_sub(&have).0;
    let say = |v: &k2::u256::U256| if fee { eravon_literals::units::pair(&v.to_dec(), decimals.and_then(|d| u8::try_from(d).ok()), None, crate::house::coin::words(lang)).0 } else { crate::house::coin::pair(chain, lang, &v.to_dec(), decimals, &coin).0 };
    Short { fee, need: say(&need), gap: say(&gap), covers: a.covers() }
}

impl Batch {
    pub fn placed(&self) -> u64 {
        self.rows.iter().enumerate().filter(|(i, r)| !self.rows[..*i].iter().any(|x| x.instance.eq_ignore_ascii_case(&r.instance))).count() as u64
    }

    pub fn left(&self) -> u64 {
        self.n.saturating_sub(self.placed())
    }

    pub fn done(&self) -> bool {
        self.left() == 0 && self.stopped.is_none() && self.short.is_none() && self.rows.iter().all(PaidView::settled)
    }

    pub fn open(&self) -> bool {
        !self.rows.is_empty() && !self.done()
    }

    fn has(&self, instance: &str) -> bool {
        self.rows.iter().any(|r| r.instance.eq_ignore_ascii_case(instance))
    }

    fn put(&mut self, v: PaidView) {
        match self.rows.iter_mut().find(|r| r.instance.eq_ignore_ascii_case(&v.instance)) {
            Some(r) => {
                let tx = std::mem::take(&mut r.pay_tx);
                *r = v;
                if r.pay_tx.is_empty() {
                    r.pay_tx = tx;
                }
            }
            None => self.rows.push(v),
        }
    }

    fn take(&mut self, paid: &Option<Result<PaidView, Said>>) -> Option<Said> {
        match paid.as_ref()? {
            Ok(v) => {
                if v.funded {
                    self.put(v.clone());
                }
                (!v.funded || !v.settled()).then(|| v.stale.clone().unwrap_or_else(|| Said::bad(v.stop, String::new())))
            }
            Err(e) => Some(e.clone()),
        }
    }

    pub fn receipts(&self) -> Option<String> {
        let raw: Vec<Vec<u8>> = self.rows.iter().filter(|r| r.stop != "opened" && !r.receipt.is_empty()).filter_map(|r| eravon_link::transport::decode_receipt(r.receipt.as_bytes()).ok().map(|(b, _)| b)).collect();
        if raw.is_empty() {
            return None;
        }
        eravon_cli::deskops::batch::encode(&raw)
    }
}

fn batch_n(n: u64) -> u64 {
    n
}


fn batch_receipt(b: &Batch) -> String {
    b.receipts().unwrap_or_default()
}


fn fits_back(url: &str) -> bool {
    url.len() <= BACK_SEND_MAX
}


pub fn back_batch(to: &str, b: &Batch) -> Option<String> {
    use eravon_literals::literals as lit;
    let last = b.rows.last()?;
    let mut p = last.clone();
    p.receipt = batch_receipt(b);
    let one = back_url(to, &p);
    let orders: Vec<String> = b.rows.iter().map(|r| r.instance.to_ascii_lowercase()).collect();
    let extra = format!("{}={}&{}={}", lit::BACK_COUNT, b.placed(), lit::BACK_ORDERS, orders.join(","));
    let out = match one.split_once('#') {
        Some((head, frag)) => format!("{head}&{extra}#{frag}"),
        None => format!("{one}&{extra}"),
    };
    fits_back(&out).then_some(out)
}

pub fn back_url(to: &str, p: &PaidView) -> String {
    use eravon_literals::literals as lit;
    let (base, frag) = match to.split_once('#') {
        Some((b, f)) => (b, Some(f)),
        None => (to, None),
    };
    let mut q = vec![(lit::BACK_STATUS, if p.stop == "opened" { lit::BACK_OPENED.to_string() } else { lit::BACK_PAID.to_string() })];
    if !p.receipt.is_empty() {
        q.push((lit::BACK_RECEIPT, p.receipt.clone()));
    }
    q.push((lit::BACK_CHAIN, p.chain.to_string()));
    q.push((lit::BACK_ORDER, p.instance.clone()));
    if p.stop == "opened" && !p.open_tx.is_empty() {
        q.push((lit::BACK_OPEN_TX, p.open_tx.clone()));
    }
    let joined: Vec<String> = q.into_iter().map(|(k, v)| format!("{k}={v}")).collect();
    let sep = match base.find('?') {
        None => "?",
        Some(_) if base.ends_with('?') || base.ends_with('&') => "",
        Some(_) => "&",
    };
    let mut out = format!("{base}{sep}{}", joined.join("&"));
    if let Some(f) = frag {
        out.push('#');
        out.push_str(f);
    }
    out
}

fn receipt_kept(data: &str, owner: &str, id: &str) -> String {
    if id.is_empty() {
        return String::new();
    }
    let pack = eravon_vault::store::open_read(data).ok().and_then(|st| st.part(owner, eravon_store::seam::Box_::Packs, id, "pack.json").ok());
    eravon_cli::deskops::buyerpage::receipt_of(pack.as_deref()).unwrap_or_default()
}

pub fn after_pay(pl: &PayLink) -> Option<(String, crate::house::i18n::Key)> {
    if pl.back.is_some() || pl.back_sent.is_some() || pl.batch.as_ref().is_some_and(|b| b.n > 1) {
        return None;
    }
    let Some(Ok(p)) = &pl.paid else { return None };
    match p.stop {
        "opened" | "awaitSeller" | "awaitStage" => Some((p.instance.clone(), crate::house::i18n::Key::PlPaidToast)),
        "openMissed" => Some((p.instance.clone(), crate::house::i18n::Key::PlPaidUnopenedToast)),
        _ => None,
    }
}

pub fn receipt_pops(v: &PaidView, called: bool) -> bool {
    !called && !v.receipt.is_empty() && matches!(v.stop, "awaitSeller" | "openMissed")
}


pub fn receipt_land(desk: &mut crate::house::desk::Desk) {
    let Some(i) = desk.bo_receipt_owed.clone() else { return };
    let open = desk.sh.buyer_orders.as_ref().and_then(|b| b.open.as_ref()).is_some_and(|o| o.instance.eq_ignore_ascii_case(&i));
    if open {
        desk.bo_sheet = Some("receipt");
        desk.bo_receipt_owed = None;
    } else if desk.bo_opening.is_none() {
        desk.bo_receipt_owed = None;
    }
}

pub fn stays(was: Option<crate::house::seller::Page>, live: Option<&PayLink>, owner: &str) -> bool {
    was == Some(crate::house::seller::Page::PayLink) && live.is_some_and(|p| p.owner.eq_ignore_ascii_case(owner))
}

pub fn away(from: Option<&PayLink>, live: Option<&PayLink>) -> bool {
    gone(from.map(|f| f.page), live)
}

pub fn gone(page: Option<u64>, live: Option<&PayLink>) -> bool {
    match (page, live) {
        (Some(f), Some(l)) => f != l.page,
        (Some(_), None) => true,
        (None, _) => false,
    }
}

pub fn back_land(sh: &mut crate::house::shell::Shell) {
    if let Some(u) = sh.paylink.as_mut().and_then(PayLink::back_due) {
        sh.back_out = Some(u);
    }
}

pub fn back_hold(sh: &mut crate::house::shell::Shell, got: &PayLink) {
    let Some(Ok(p)) = &got.paid else { return };
    if !p.funded {
        return;
    }
    if let Some(x) = sh.paylink.as_mut().filter(|x| x.opened_for == got.opened_for) {
        x.landed_for = got.opened_for.clone();
        x.back.take_if(|b| b.to.is_ok());
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Checks {
    Pass,
    Due,
    Fail,
}

impl Checks {
    pub fn word(self) -> &'static str {
        match self {
            Checks::Pass => "pass",
            Checks::Due => "due",
            Checks::Fail => "fail",
        }
    }
}

pub fn checks_of(steps: &[(&'static str, State)]) -> Checks {
    if steps.iter().any(|(_, s)| matches!(s, State::Fail(..))) {
        Checks::Fail
    } else if steps.is_empty() || steps.iter().any(|(_, s)| matches!(s, State::Due)) {
        Checks::Due
    } else {
        Checks::Pass
    }
}

pub fn checks_pass(steps: &[(&'static str, State)]) -> bool {
    checks_of(steps) == Checks::Pass
}

#[cfg(test)]
mod checks_tests {
    use super::{checks_pass, State};

    #[test]
    fn the_checks_read_as_all_passed_or_not_passed() {
        assert!(checks_pass(&[("a", State::Pass), ("b", State::Pass)]));
        assert!(!checks_pass(&[("a", State::Pass), ("b", State::Fail("E_X".into(), "x".into()))]));
        assert!(!checks_pass(&[]), "victim: a buyer shown the pay key before a single check has landed");
        assert!(!checks_pass(&[("a", State::Pass), ("b", State::Due)]), "victim: a buyer paying while a check is still on its way");
    }
}

#[cfg(test)]
mod refused_refund {
    #[test]
    fn what_was_refused_is_kept_as_typed_until_an_address_is_taken() {
        let mut pl = super::PayLink::default();
        let good = "0x00000000000000000000000000000000000000aa";
        pl.set_payout(good);
        assert!(pl.payout_said.is_none() && pl.payout_tried.is_empty());
        pl.set_payout(" 0x12 ");
        assert!(pl.payout_said.is_some());
        assert_eq!(pl.payout_tried, " 0x12 ", "as typed, so the cell that holds it is known");
        assert_eq!(pl.payout, good, "the accepted address stays");
        pl.set_payout("");
        assert!(pl.payout_said.is_some());
        assert_eq!(pl.payout_tried, "", "an empty try is remembered as empty");
        pl.set_payout(good);
        assert!(pl.payout_said.is_none() && pl.payout_tried.is_empty(), "taking an address clears the refusal");
    }

    #[test]
    fn an_empty_refund_cell_is_told_apart_from_a_wrong_one() {
        use crate::house::seam::{PL_KEY_NO_PAYOUT, PL_KEY_PAYOUT_BAD};
        let mut pl = super::PayLink::default();
        assert_eq!(pl.payout_gap(), Some(PL_KEY_NO_PAYOUT), "victim: a buyer told a cell they never filled is invalid");
        pl.set_payout("0x12");
        assert_eq!(pl.payout_gap(), Some(PL_KEY_PAYOUT_BAD), "a first try that is wrong is wrong, not unfilled");
        pl.set_payout("0x00000000000000000000000000000000000000aa");
        assert_eq!(pl.payout_gap(), None);
        pl.set_payout(" 0x12 ");
        assert_eq!(pl.payout_gap(), Some(PL_KEY_PAYOUT_BAD), "victim: a buyer who typed a wrong address told to fill one in");
        pl.set_payout("  ");
        assert_eq!(pl.payout_gap(), Some(PL_KEY_NO_PAYOUT), "a cell emptied again is unfilled, not invalid");
    }
}

crate::house::merge::lands!(PayLink {
    whole: [owner, page],
    data: [ticket, opened, opened_for, key_for, paid, form, company, company_on, co_open, ask, export_why, held, checked, payout_said, import, chain, back, taken, again, held_said, paid_gen, batch, old_held],
    page: [tab, link, wants_open, pick, payout, payout_tried, export_dir, inner, history, back_sent, landed_for, count, count_bad, answer],
    keyed(|_: &PayLink| ()): [],
    nested: [],
    said: [],
});

#[cfg(test)]
mod verified_tests {
    #[test]
    fn a_check_stands_only_for_the_link_it_checked() {
        let mut p = super::PayLink { link: "eravon://a".into(), opened: Some(Err(super::Said::bad("E_X", "x"))), opened_for: "eravon://a".into(), ..Default::default() };
        assert!(p.verified().is_some());
        p.link = "eravon://b".into();
        assert!(p.verified().is_none(), "another link in the cell: no check result");
        assert_eq!(p.pay_key(), Err(crate::house::seam::PL_KEY_UNOPENED), "and nothing to pay");
        p.link = " eravon://a ".into();
        assert!(p.verified().is_some(), "the same link typed with spaces");
    }
}

#[cfg(test)]
mod reread_tests {
    use super::*;

    pub(super) fn opened() -> Opened {
        Opened {
            steps: vec![(eravon_cli::deskops::paypage::PL_STEP_PAYLOAD, State::Pass)],
            title: "t".into(),
            amount: "1".into(),
            token: String::new(),
            seller_key: String::new(),
            t1: 0,
            t2: 0,
            rungs: Vec::new(),
            terms_text: None,
            expiry: 0,
            cands: Vec::new(),
            quotes: Vec::new(),
            chain_id: 1,
            logic: String::new(),
            open_window: 0,
            link: Vec::new(),
            listing: Vec::new(),
            source: String::new(),
            balance: Some("5".into()),
            decimals: Some(6),
            gap: Some("3".into()),
            segments: Vec::new(),
            deposit_short: Vec::new(),
            stage_waits: false,
            series_held: None,
            followed: None,
            seeking: false,
            unfollowed: None,
        }
    }

    #[test]
    fn a_reread_touches_only_the_balance_and_says_when_it_could_not_read() {
        let mut p = PayLink { link: "eravon://a".into(), opened_for: "eravon://a".into(), opened: Some(Ok(opened())), pick: Some(1), payout: "0x00000000000000000000000000000000000000aa".into(), chain: Some(1), ..PayLink::default() };
        p.reread("", "", &[], 0);
        let Some(Ok(o)) = &p.opened else { panic!("the order stays opened") };
        assert_eq!((o.balance.as_deref(), o.gap.as_deref()), (None, None), "victim: a buyer shown an old balance as if it were read now");
        assert!(o.steps.iter().any(|(s, st)| *s == eravon_cli::deskops::paypage::PL_STEP_BALANCE && matches!(st, State::Fail(..))), "the balance that could not be read is named");
        assert_eq!((p.pick, p.payout.as_str()), (Some(1), "0x00000000000000000000000000000000000000aa"), "victim: a buyer whose chosen judge and refund address are wiped by pulling down");
        p.reread("", "", &[], 0);
        let Some(Ok(o)) = &p.opened else { panic!() };
        assert_eq!(o.steps.iter().filter(|(s, _)| *s == eravon_cli::deskops::paypage::PL_STEP_BALANCE).count(), 1, "a second pull leaves one balance line");
    }

    #[test]
    fn the_pay_key_waits_for_every_check_and_a_landing_for_another_page_is_dropped() {
        let cand = eravon_cli::deskops::paypage::Cand { n: 1, kind: "judge", address: String::new(), amanah: String::new(), ruling_window: 0, premium: "1".into(), lf: String::new(), deposit: String::new(), priced_at_open: false, priced_why: (String::new(), String::new()), by_call: false, choosable: true, refusal: String::new(), note: String::new(), joined: false, covenant: None, name: String::new(), unadded: Vec::new() };
        let with = |st: State| Opened { steps: vec![(eravon_cli::deskops::paypage::PL_STEP_PAYLOAD, State::Pass), (eravon_cli::deskops::paypage::PL_STEP_BOOK, st)], cands: vec![cand.clone()], gap: None, ..opened() };
        let page = |o: Opened| PayLink { link: "eravon://a".into(), opened_for: "eravon://a".into(), opened: Some(Ok(o)), pick: Some(1), payout: "0x00000000000000000000000000000000000000aa".into(), chain: Some(1), page: 7, ..PayLink::default() };
        assert_eq!(page(with(State::Due)).pay_key(), Err(crate::house::seam::PL_KEY_DUE), "victim: a buyer paying while the seller's standing is still being read, or told to open a link already open");
        assert_eq!(page(with(State::Fail("E_X".into(), "x".into()))).pay_key(), Err(crate::house::seam::PL_KEY_FAILED));
        assert_eq!(page(with(State::Pass)).pay_key(), Ok(()));
        let mut unread = page(with(State::Pass));
        unread.held_said = Some(Said::bad("E_STORE_READ", "0xab · pack.json"));
        assert_eq!(unread.pay_key(), Err(crate::house::seam::PL_KEY_HELD_UNREAD), "victim: a buyer whose partly paid order for this link could not be read and is led to sign another");
        assert!(super::super::shown::pay::pay_why(&unread, crate::lang::Lang::Zh).starts_with(&crate::house::i18n::get(crate::lang::Lang::Zh, crate::house::i18n::Key::PlHeldUnread).0));
        unread.fresh();
        assert_eq!(unread.pay_key(), Ok(()), "placing a new order clears it");
        let live = page(with(State::Due));
        assert!(!gone(Some(7), Some(&live)) && gone(Some(6), Some(&live)) && gone(Some(7), None), "victim: a buyer shown checks read for the link opened before this one");
    }
}

#[cfg(test)]
mod back_tests {
    use super::*;

    fn paid(stop: &'static str, funded: bool) -> PaidView {
        PaidView {
            buyer_key: "0xb0".into(),
            bumped: false,
            instance: "0x00000000000000000000000000000000000000a1".into(),
            case_id: "0xc0".into(),
            id: "c0".into(),
            stop,
            pay_tx: "0xp1".into(),
            open_tx: if stop == "opened" { "0xo1".into() } else { String::new() },
            short_address: String::new(),
            gap: String::new(),
            decimals: None,
            stale: None,
            chain: 31337,
            receipt: "eravon-receipt:AAAA".into(),
            funded,
        }
    }

    fn signed_receipt(i: u64) -> String {
        let t = format!(
            r#"{{"buyerKey":"0x{}","buyerPayout":"0x{}","candidate":0,"openBy":{},"prev":"0x0000000000000000000000000000000000000000","sig":"0x{}","termsHash":"0x{}","v":"eravon.receipt/1"}}"#,
            format!("{:040x}", 0xb000 + i),
            "c3".repeat(20),
            1_800_000_000 + i,
            format!("{:02x}", i + 1).repeat(65),
            "11".repeat(32)
        );
        eravon_link::transport::encode_receipt(t.as_bytes())
    }

    fn batch_of(n: u64, opened: u64) -> Batch {
        let rows = (0..n)
            .map(|i| PaidView { instance: format!("0x{:040x}", 0xa000 + i), receipt: if i < opened { String::new() } else { signed_receipt(i) }, ..paid(if i < opened { "opened" } else { "awaitSeller" }, true) })
            .collect();
        Batch { n, rows, stopped: None, short: None, stopping: false }
    }

    #[test]
    fn a_batch_of_orders_returns_once_with_every_order_and_one_shared_receipt_or_not_at_all_when_too_long() {
        let to = "https://shop.example/paid?o=7#done";
        let all_opened = batch_of(3, 3);
        let url = back_batch(to, &all_opened).expect("orders the buyer opened carry only their addresses");
        assert!(url.contains("eravon_count=3") && url.contains("eravon_orders=0x") && url.ends_with("#done"), "{url}");
        assert!(!url.contains("eravon_receipt="), "nothing for the seller to paste: {url}");
        let two = batch_of(2, 0);
        let url = back_batch(to, &two).expect("two orders fit");
        let receipt = url.split("eravon_receipt=").nth(1).and_then(|x| x.split('&').next()).expect("a batch receipt");
        let back = eravon_cli::deskops::batch::singles(receipt).expect("the seller reads it back");
        assert_eq!(back, two.rows.iter().map(|r| r.receipt.clone()).collect::<Vec<_>>(), "victim: a seller who opens orders other than the ones signed");
        let ten = batch_of(10, 0);
        let text = ten.receipts().expect("ten receipts");
        let one_by_one: usize = ten.rows.iter().map(|r| r.receipt.len()).sum();
        println!("batch receipt for 10 orders: {} bytes; one by one: {one_by_one}", text.len());
        assert!(text.len() > BACK_SEND_MAX, "ten seller-open orders do not fit a return address the system can open: {}", text.len());
        assert_eq!(back_batch(to, &ten), None, "victim: a buyer whose return page opens with receipts cut short");
        assert_eq!(eravon_cli::deskops::batch::singles(&text).expect("copy all reads back").len(), 10);
    }

    #[test]
    fn one_order_returns_byte_for_byte_as_before_and_no_count_is_added() {
        let mut pl = page(Some(Ok(paid("awaitSeller", true))));
        pl.count = 1;
        let before = back_url("https://shop.example/paid?o=7", &paid("awaitSeller", true));
        assert_eq!(pl.back_due(), Some(before.clone()));
        assert!(!before.contains("eravon_count") && !before.contains("eravon_orders"), "{before}");
    }

    fn page(p: Option<Result<PaidView, Said>>) -> PayLink {
        let link = "eravon://open?e=AAAA".to_string();
        PayLink {
            link: link.clone(),
            opened_for: link.clone(),
            paid: p,
            back: Some(BackSlot { link, to: Ok(Back { url: "https://shop.example/paid?o=7".into(), shown: "shop.example".into() }) }),
            ..PayLink::default()
        }
    }

    #[test]
    fn money_landing_at_the_budget_address_returns_once_and_greys_the_key() {
        for stop in BACK_LANDS {
            let mut pl = page(Some(Ok(paid(stop, true))));
            let u = pl.back_due().unwrap_or_else(|| panic!("{stop} returns"));
            assert!(u.starts_with("https://shop.example/paid?o=7&eravon_status="), "{stop}: {u}");
            assert!(u.contains("&eravon_receipt=eravon-receipt:AAAA&eravon_chain=31337&eravon_order=0x00000000000000000000000000000000000000a1"), "{u}");
            assert_eq!(u.contains("eravon_open_tx=0xo1"), stop == "opened", "{stop}: {u}");
            assert_eq!(u.contains("eravon_status=opened"), stop == "opened", "{stop}: {u}");
            assert_eq!(pl.back, None, "{stop}: the slot is spent");
            assert_eq!(pl.landed_for, pl.link, "{stop}: the key goes grey");
            assert_eq!(pl.back_sent.as_ref().map(|b| (b.shown.as_str(), b.went)), Some(("shop.example", Went::Going)));
            assert_eq!(pl.back_due(), None, "{stop}: at most once");
        }
    }

    #[test]
    fn money_that_did_not_move_returns_nowhere_and_keeps_the_address_for_the_next_try() {
        for stop in ["short", "depositShort", "stale", "revoked"] {
            let mut pl = page(Some(Ok(paid(stop, false))));
            assert_eq!(pl.back_due(), None, "{stop}");
            assert!(pl.back.is_some() && pl.landed_for.is_empty() && pl.back_sent.is_none(), "{stop}");
        }
        let mut pl = page(Some(Ok(paid("locked", false))));
        assert_eq!(pl.back_due(), None);
        assert!(pl.back.is_some() && pl.landed_for.is_empty(), "locked before the transfer");
        let mut pl = page(Some(Err(Said::bad("E_V_DOWN", "x"))));
        assert_eq!(pl.back_due(), None);
        assert!(pl.back.is_some() && pl.landed_for.is_empty(), "a refusal before any money moved");
        let mut pl = page(None);
        assert_eq!(pl.back_due(), None, "company mode: nothing paid here");
        assert!(pl.back.is_some());
    }

    #[test]
    fn money_that_landed_without_a_return_clears_the_address_and_greys_the_key() {
        for stop in ["locked", "unsure"] {
            let mut pl = page(Some(Ok(paid(stop, true))));
            assert_eq!(pl.back_due(), None, "{stop}");
            assert_eq!((pl.back.clone(), pl.landed_for.clone()), (None, pl.link.clone()), "{stop}");
        }
        let mut refused = page(Some(Ok(paid("opened", true))));
        refused.back.as_mut().expect("slot").to = Err(Said::bad(crate::house::platform::E_BACK_SCHEME, "x"));
        assert_eq!(refused.back_due(), None, "a refused address never returns");
        assert!(refused.back.as_ref().is_some_and(|b| b.to.is_err()), "and its note stays on the page");
        let mut other = page(Some(Ok(paid("opened", true))));
        other.back.as_mut().expect("slot").link = "eravon://open?e=BBBB".into();
        assert_eq!(other.back_due(), None, "an address that came with another link");
        let mut none = page(Some(Ok(paid("opened", true))));
        none.back = None;
        assert_eq!(none.back_due(), None);
        assert_eq!(none.landed_for, none.link, "no address: the key still goes grey");
    }

    #[test]
    fn the_return_key_stays_on_the_result_after_the_system_opened_it() {
        let mut pl = page(Some(Ok(paid("awaitSeller", true))));
        assert_eq!(pl.back_key(), None, "no return due yet");
        let u = pl.back_due().expect("due");
        assert_eq!(pl.back_key(), Some(("shop.example", true)), "on the way: the going line and the key");
        assert_eq!(pl.back_went(false).as_deref(), Some("shop.example"));
        assert_eq!(pl.back_sent.as_ref().map(|b| b.went), Some(Went::Failed));
        assert_eq!(pl.back_key(), Some(("shop.example", false)), "not opened: the key stays, no going line");
        assert_eq!(pl.back_went(false), None, "a result with nothing going");
        assert_eq!(pl.back_again(), Some(u.clone()), "the key sends the same address again");
        assert_eq!(pl.back_went(true).as_deref(), Some("shop.example"));
        assert_eq!(pl.back_key(), Some(("shop.example", false)), "opened: the key still stays on the result");
        assert_eq!(pl.back_again(), Some(u), "and sends the same address again");
    }

    #[test]
    fn the_return_address_keeps_its_own_query_and_fragment() {
        let p = paid("awaitSeller", true);
        assert_eq!(back_url("com.example.shop://paid", &p), "com.example.shop://paid?eravon_status=paid&eravon_receipt=eravon-receipt:AAAA&eravon_chain=31337&eravon_order=0x00000000000000000000000000000000000000a1");
        assert!(back_url("https://shop.example/paid?", &p).starts_with("https://shop.example/paid?eravon_status=paid&"));
        assert!(back_url("https://shop.example/paid?o=1&", &p).starts_with("https://shop.example/paid?o=1&eravon_status=paid&"));
        let f = back_url("https://shop.example/p?o=1#top", &p);
        assert!(f.starts_with("https://shop.example/p?o=1&eravon_status=paid&") && f.ends_with("#top"), "{f}");
        let bare = PaidView { receipt: String::new(), ..p };
        assert!(!back_url("https://shop.example/", &bare).contains("eravon_receipt"), "a receipt not read is left out");
    }

    #[test]
    fn a_call_form_sets_the_address_by_its_link_and_a_new_link_drops_it() {
        let ok = eravon_terms::form::b64url_encode(b"https://shop.example/paid?o=7");
        let call = |e: &str, b: &str| format!("{}{e}{}{b}", eravon_literals::literals::PREFIX_LAUNCH, eravon_literals::literals::LAUNCH_BACK);
        let mut pl = PayLink::default();
        pl.open_link(&call("AAAA", &ok), "", "", &[], 0);
        assert_eq!(pl.link, "eravon://open?e=AAAA", "the payment link inside");
        assert_eq!(pl.back.as_ref().map(|b| b.to.clone()), Some(Ok(Back { url: "https://shop.example/paid?o=7".into(), shown: "shop.example".into() })));
        pl.open_link("eravon://open?e=AAAA", "", "", &[], 0);
        assert!(pl.back.as_ref().is_some_and(|b| b.to.is_ok()), "the same link opened again keeps the address");
        pl.open_link("eravon://open?e=BBBB", "", "", &[], 0);
        assert_eq!(pl.back, None, "another link drops it");
        pl.open_link(&call("AAAA", &eravon_terms::form::b64url_encode(b"http://shop.example/")), "", "", &[], 0);
        assert_eq!(pl.back.as_ref().map(|b| b.to.clone().map_err(|s| s.name)), Some(Err(crate::house::platform::E_BACK_SCHEME.to_string())));
        pl.open_link(&call("AAAA", "%%"), "", "", &[], 0);
        assert_eq!(pl.back.as_ref().map(|b| b.to.clone().map_err(|s| s.name)), Some(Err(eravon_cli::deskops::launch::E_BACK_B64.to_string())));
        pl.landed_for = pl.link.clone();
        pl.open_link("eravon://open?e=AAAA", "", "", &[], 0);
        assert!(pl.landed_for.is_empty(), "opening again is a new payment page");
    }

    #[test]
    fn an_open_made_behind_the_page_lands_its_return_address() {
        let ok = eravon_terms::form::b64url_encode(b"com.example.shop://paid");
        let text = format!("{}AAAA{}{ok}", eravon_literals::literals::PREFIX_LAUNCH, eravon_literals::literals::LAUNCH_BACK);
        let mut slot = Some(PayLink { link: text.clone(), wants_open: true, ..PayLink::default() });
        let from = slot.clone();
        let mut got = from.clone().expect("page");
        got.open_link(&text, "", "", &[], 0);
        crate::house::merge::land(&mut slot, crate::house::merge::Pass::new(from, got, false));
        let live = slot.expect("page");
        assert_eq!(live.link, "eravon://open?e=AAAA");
        assert_eq!(live.back.map(|b| b.to.map(|x| x.shown)), Some(Ok("com.example.shop".to_string())));
    }
}

#[cfg(test)]
mod taken_tests {
    pub(super) fn taken() -> eravon_pay::pay::Taken {
        let signed = eravon_cli::buyer::Signed { instance: "0x00000000000000000000000000000000000000b1".into(), case_id: format!("0x{}", "ab".repeat(32)), order_digest: String::new(), sig: String::new(), receipt: Vec::new(), pack: Vec::new() };
        eravon_pay::pay::Taken { candidate: 0, payout: String::new(), buyer_key: String::new(), bumped: false, open_by: 10, prev: String::new(), signed, sent: String::new() }
    }

    #[test]
    fn a_press_that_fails_keeps_the_order_the_page_signed_and_opening_the_link_again_lets_it_go() {
        let root = std::env::temp_dir().join(format!("ev-pl-taken-{}", std::process::id()));
        let data = root.display().to_string();
        let mut pl = super::PayLink { link: "eravon://a".into(), opened_for: "eravon://a".into(), ..Default::default() };
        pl.taken = Some(("eravon://a".into(), taken()));
        let s = eravon_vault::session::Session::locked(&data);
        let before = pl.paid_gen;
        pl.pay(&s, "0x00000000000000000000000000000000000000c1", &[], 0, &|| false, &|_| {});
        assert!(matches!(pl.paid, Some(Err(_))), "the press is refused on this bare page");
        assert!(pl.taken.as_ref().is_some_and(|(l, t)| l == "eravon://a" && t.signed.instance == taken().signed.instance), "victim: a buyer whose second press after a failure signs a second order");
        assert_ne!(pl.paid_gen, before, "every press that lands is a new result to bring into view");
        let mut other = super::PayLink { link: "eravon://c".into(), opened_for: "eravon://c".into(), ..Default::default() };
        other.pay(&s, "0x00000000000000000000000000000000000000c1", &[], 0, &|| false, &|_| {});
        assert_ne!(other.paid_gen, pl.paid_gen, "victim: a phone buyer whose result on a page opened afresh by a link carries the number of a result already closed, and is not shown");
        pl.open_link("eravon://b", "", &data, &[], 0);
        assert!(pl.taken.is_none(), "opening a link again is a new order");
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod each_order_once_tests {
    use super::*;

    #[derive(Default)]
    struct Till {
        transfers: Vec<String>,
        opened: Vec<String>,
        misses: usize,
        halt_after: Option<usize>,
        spared: usize,
    }

    fn at(n: usize) -> String {
        format!("0x{n:040x}")
    }

    fn page() -> PayLink {
        PayLink { link: "eravon://a".into(), opened_for: "eravon://a".into(), pick: Some(0), payout: "0x00000000000000000000000000000000000000aa".into(), ..PayLink::default() }
    }

    fn press(pl: &mut PayLink, n: u64, now: u64, till: &std::cell::RefCell<Till>) {
        assert_eq!(pl.set_count(n, now), Ok(n));
        pay(pl, now, till);
    }

    fn pay(pl: &mut PayLink, now: u64, till: &std::cell::RefCell<Till>) {
        let much = eravon_terms::u256::U256::from_u64(1);
        let mut afford = |_: &PayLink, n: u64| Ok((eravon_pay::pay::Afford { each: much, have: much, decimals: Some(6), fee_each: much, native: much, by_token: n, by_fee: n }, 1, String::new()));
        let mut one = |pl: &mut PayLink, now: u64| {
            let mut t = till.borrow_mut();
            let held = pl.taken.as_ref().map(|(_, t)| t.signed.instance.clone());
            let i = held.unwrap_or_else(|| at(t.transfers.len() + 1));
            if !t.transfers.contains(&i) {
                t.transfers.push(i.clone());
            }
            let missed = !t.opened.contains(&i) && t.misses > 0 && t.transfers.len() > t.spared;
            if missed {
                t.misses -= 1;
            } else if !t.opened.contains(&i) {
                t.opened.push(i.clone());
            }
            let signed = eravon_cli::buyer::Signed { instance: i.clone(), case_id: String::new(), order_digest: String::new(), sig: String::new(), receipt: Vec::new(), pack: Vec::new() };
            pl.taken = Some((pl.opened_for.clone(), eravon_pay::pay::Taken { candidate: 0, payout: pl.payout.clone(), buyer_key: String::new(), bumped: false, open_by: now + 100, prev: String::new(), signed, sent: String::new() }));
            pl.paid = Some(Ok(PaidView { buyer_key: String::new(), bumped: false, instance: i, case_id: String::new(), id: String::new(), stop: if missed { "openMissed" } else { "opened" }, pay_tx: "0x1".into(), open_tx: String::new(), short_address: String::new(), gap: String::new(), decimals: None, stale: missed.then(|| Said::bad("E_V_REVERTED", "the opening rolled back")), chain: 1, receipt: String::new(), funded: true }));
        };
        pl.pay_page(now, &mut afford, &mut one, &|_| {}, &|| {
            let t = till.borrow();
            t.halt_after.is_some_and(|k| t.transfers.len() >= k)
        });
    }

    fn placed(pl: &PayLink) -> Vec<String> {
        pl.batch.as_ref().map(|b| b.rows.iter().map(|r| r.instance.clone()).collect()).unwrap_or_default()
    }

    fn left(pl: &PayLink) -> u64 {
        pl.batch.as_ref().map_or(0, |b| b.n - b.rows.len() as u64)
    }

    #[test]
    fn an_order_whose_opening_failed_is_finished_and_the_next_one_is_then_really_paid() {
        let till = std::cell::RefCell::new(Till { misses: 1, ..Till::default() });
        let mut pl = page();
        press(&mut pl, 2, 10, &till);
        assert_eq!((placed(&pl), left(&pl), pl.batch.as_ref().is_some_and(Batch::done)), (vec![at(1)], 1, false), "paid, not opened: one of two");
        press(&mut pl, 1, 20, &till);
        assert_eq!(till.borrow().transfers, vec![at(1), at(2)], "victim: a buyer of two told both are paid while the second never was");
        assert_eq!((placed(&pl), pl.batch.as_ref().map(Batch::done)), (vec![at(1), at(2)], Some(true)), "two orders, each once");
        assert!(pl.batch.as_ref().is_some_and(|b| b.rows.iter().all(|r| r.stop == "opened" && !r.pay_tx.is_empty())), "the first row now says it opened and keeps its transfer");
        let url = back_batch("https://shop.example/r", pl.batch.as_ref().expect("a batch")).expect("a return address");
        assert!(url.contains(&format!("={},{}", at(1), at(2))) && url.matches(&at(1)).count() == 1, "victim: a shop told of one order twice: {url}");
    }

    #[test]
    fn an_order_that_fails_to_open_again_stays_one_row_and_the_batch_is_not_done() {
        let till = std::cell::RefCell::new(Till { misses: 2, ..Till::default() });
        let mut pl = page();
        press(&mut pl, 2, 10, &till);
        press(&mut pl, 1, 20, &till);
        assert_eq!((placed(&pl), left(&pl), pl.batch.as_ref().is_some_and(Batch::done)), (vec![at(1)], 1, false), "victim: a buyer told all is paid with one order still to place");
        assert_eq!(till.borrow().transfers, vec![at(1)]);
        press(&mut pl, 1, 30, &till);
        assert_eq!((placed(&pl), pl.batch.as_ref().map(Batch::done)), (vec![at(1), at(2)], Some(true)));
    }

    #[test]
    fn a_batch_the_person_stopped_goes_on_with_the_orders_still_to_place() {
        let till = std::cell::RefCell::new(Till { halt_after: Some(1), ..Till::default() });
        let mut pl = page();
        press(&mut pl, 3, 10, &till);
        assert_eq!((placed(&pl), left(&pl)), (vec![at(1)], 2), "stopped after the first");
        till.borrow_mut().halt_after = None;
        press(&mut pl, 2, 20, &till);
        assert_eq!(till.borrow().transfers, vec![at(1), at(2), at(3)], "victim: a buyer of three who paused and ended with two");
        assert_eq!((placed(&pl), pl.batch.as_ref().map(Batch::done)), (vec![at(1), at(2), at(3)], Some(true)));
    }

    fn called(pl: &mut PayLink) {
        pl.back = Some(BackSlot { link: "eravon://a".into(), to: Ok(Back { url: "https://shop.example/r".into(), shown: "shop.example".into() }) });
    }

    #[test]
    fn the_last_order_whose_opening_failed_is_only_opened_and_nothing_more_is_paid() {
        let till = std::cell::RefCell::new(Till { misses: 1, spared: 1, ..Till::default() });
        let mut pl = page();
        called(&mut pl);
        press(&mut pl, 2, 10, &till);
        assert_eq!((placed(&pl), left(&pl), pl.batch.as_ref().is_some_and(Batch::done), pl.back_due()), (vec![at(1), at(2)], 0, false, None), "both paid, the last not opened");
        pay(&mut pl, 20, &till);
        assert_eq!(till.borrow().transfers, vec![at(1), at(2)], "victim: a buyer of two who presses Pay to finish the last one and pays for a third");
        assert_eq!((placed(&pl), pl.batch.as_ref().map(Batch::done)), (vec![at(1), at(2)], Some(true)), "two orders, two rows, now all paid");
        let url = pl.back_due().expect("the shop is told once all is done");
        assert!(url.contains(&format!("={},{}", at(1), at(2))), "{url}");
    }

    #[test]
    fn changing_the_number_twice_after_a_stop_keeps_what_was_paid_and_places_as_many_as_it_says() {
        let till = std::cell::RefCell::new(Till { halt_after: Some(1), ..Till::default() });
        let mut pl = page();
        press(&mut pl, 4, 10, &till);
        assert_eq!(placed(&pl), vec![at(1)], "stopped after the first of four");
        till.borrow_mut().halt_after = None;
        for _ in 0..2 {
            let n = pl.count_now() - 1;
            assert_eq!(pl.set_count(n, 20), Ok(n));
        }
        let more = pl.count_now();
        pay(&mut pl, 20, &till);
        let paid = till.borrow().transfers.clone();
        assert_eq!((paid.len() as u64, placed(&pl)), (1 + more, paid.clone()), "victim: a buyer told all is paid with one order fewer than the page said, and the first one gone from the result");
        assert_eq!(pl.batch.as_ref().map(Batch::done), Some(true));
    }

    #[test]
    fn pressing_pay_on_a_stopped_batch_places_only_the_orders_still_to_place() {
        let till = std::cell::RefCell::new(Till { halt_after: Some(2), ..Till::default() });
        let mut pl = page();
        press(&mut pl, 3, 10, &till);
        assert_eq!((placed(&pl), left(&pl)), (vec![at(1), at(2)], 1), "two of three");
        till.borrow_mut().halt_after = None;
        pay(&mut pl, 20, &till);
        assert_eq!(till.borrow().transfers, vec![at(1), at(2), at(3)], "victim: a buyer of three who pays for more");
        assert_eq!((placed(&pl), pl.batch.as_ref().map(Batch::done)), (vec![at(1), at(2), at(3)], Some(true)));
    }

    #[test]
    fn a_batch_with_nothing_in_its_way_places_each_order_once() {
        let till = std::cell::RefCell::new(Till::default());
        let mut pl = page();
        press(&mut pl, 3, 10, &till);
        assert_eq!((placed(&pl), left(&pl), pl.batch.as_ref().map(Batch::done)), (vec![at(1), at(2), at(3)], 0, Some(true)));
        assert!(pl.taken.is_none() && pl.batch.as_ref().is_some_and(|b| b.stopped.is_none()));
    }
}

#[cfg(test)]
mod still_to_place_tests {
    use super::*;

    fn row(instance: &str, stop: &'static str) -> PaidView {
        PaidView { buyer_key: String::new(), bumped: false, instance: instance.into(), case_id: String::new(), id: String::new(), stop, pay_tx: String::new(), open_tx: String::new(), short_address: String::new(), gap: String::new(), decimals: None, stale: None, chain: 1, receipt: String::new(), funded: true }
    }

    #[test]
    fn what_is_left_counts_orders_and_not_rows_and_the_page_says_the_same_number() {
        let b = Batch { n: 3, rows: vec![row("0xa", "opened"), row("0xA", "opened"), row("0xb", "opened")], stopped: Some(Said::bad("E_X", "x")), short: None, stopping: false };
        assert_eq!((b.placed(), b.left(), b.done()), (2, 1, false), "victim: a buyer told one order counts twice");
        let mut pl = PayLink { batch: Some(b), count: 3, ..PayLink::default() };
        assert_eq!(pl.count_now(), 1, "the number on the page is how many more are placed");
        assert_eq!(pl.set_count(4, 0), Ok(4));
        assert_eq!((pl.count_now(), pl.batch.as_ref().map(|b| (b.n, b.rows.len()))), (4, Some((6, 3))), "four more, and what was paid stays");
        assert_eq!((pl.set_count(0, 0).is_err(), pl.count_now()), (true, 4), "none more is not a number to set");
    }

    #[test]
    fn a_batch_with_only_an_opening_left_says_so_on_its_key_and_asks_for_no_money() {
        let signed = eravon_cli::buyer::Signed { instance: "0xb".into(), case_id: String::new(), order_digest: String::new(), sig: String::new(), receipt: Vec::new(), pack: Vec::new() };
        let taken = eravon_pay::pay::Taken { candidate: 0, payout: String::new(), buyer_key: String::new(), bumped: false, open_by: 9, prev: String::new(), signed, sent: String::new() };
        let mut pl = PayLink { link: "eravon://a".into(), opened_for: "eravon://a".into(), pick: Some(0), taken: Some(("eravon://a".into(), taken)), ..PayLink::default() };
        assert!(crate::house::shown::pay::pay_word(&pl) == crate::house::i18n::Key::PlTabPay);
        pl.batch = Some(Batch { n: 2, rows: vec![row("0xa", "opened"), row("0xb", "openMissed")], stopped: Some(Said::bad("E_X", "x")), short: None, stopping: false });
        assert_eq!(pl.count_now(), 0);
        assert!(crate::house::shown::pay::pay_word(&pl) == crate::house::i18n::Key::BoActOpenCase, "victim: a buyer who reads Pay on a key that only opens the last order, and presses it for another");
    }
}

#[cfg(test)]
mod again_tests {
    #[test]
    fn an_unpaid_order_found_on_opening_is_offered_only_while_the_page_still_points_at_it() {
        let mut t = super::taken_tests::taken();
        t.payout = "0x00000000000000000000000000000000000000c1".into();
        let i = t.signed.instance.clone();
        let on = super::Opened { chain_id: 10, ..super::reread_tests::opened() };
        let mut pl = super::PayLink { link: "eravon://a".into(), opened_for: "eravon://a".into(), opened: Some(Ok(on)), pick: Some(0), payout: t.payout.to_ascii_uppercase().replace("0X", "0x"), again: Some(i.clone()), taken: Some(("eravon://a".into(), t)), ..Default::default() };
        assert_eq!(pl.again().map(|x| x.signed.instance.clone()), Some(i.clone()), "victim: a buyer who comes back to the link to pay the order already signed and is led to sign a second one");
        assert_eq!(pl.again_number(), Some(eravon_literals::constants::order_number(10, &i)), "victim: a buyer who cannot match the unpaid order the page names with the number on the orders page");
        assert!(String::from_utf8_lossy(&eravon_literals::json::write(&pl.rows())).contains(&format!("\"again\":{{\"instance\":\"{i}\"")));
        pl.pick = Some(1);
        assert!(pl.again().is_none(), "another judge is a new order");
        pl.pick = Some(0);
        pl.payout = "0x00000000000000000000000000000000000000c2".into();
        assert!(pl.again().is_none(), "another refund address is a new order");
        pl.payout = "0x00000000000000000000000000000000000000c1".into();
        pl.fresh();
        assert!(pl.again().is_none() && pl.taken.is_none(), "victim: a buyer who chose to place a new order and pays the old one instead");
    }
}

#[cfg(test)]
mod onward_tests {
    use super::{after_pay, BackSlot, PaidView, PayLink};
    use crate::house::i18n::Key;

    fn paid(stop: &'static str) -> PayLink {
        let v = PaidView { buyer_key: String::new(), bumped: false, instance: "0x00000000000000000000000000000000000000b1".into(), case_id: String::new(), id: String::new(), stop, pay_tx: String::new(), open_tx: String::new(), short_address: String::new(), gap: String::new(), decimals: None, stale: None, chain: 1, receipt: String::new(), funded: true };
        PayLink { paid: Some(Ok(v)), ..Default::default() }
    }

    #[test]
    fn a_plain_payment_that_landed_goes_to_its_order_and_a_called_one_stays_on_its_result() {
        for stop in ["opened", "awaitSeller", "awaitStage"] {
            assert_eq!(after_pay(&paid(stop)).map(|(_, k)| k), Some(Key::PlPaidToast), "victim: a buyer left on the payment page after paying ({stop})");
        }
        assert_eq!(after_pay(&paid("openMissed")).map(|(_, k)| k), Some(Key::PlPaidUnopenedToast), "paid, case not opened yet");
        for stop in ["short", "locked", "unsure", "depositShort", "stale", "revoked"] {
            assert_eq!(after_pay(&paid(stop)), None, "no money landed: stays on the payment page ({stop})");
        }
        let mut called = paid("opened");
        called.back = Some(BackSlot { link: String::new(), to: Err(crate::house::seller::Said::bad("E_BACK_SCHEME", "x")) });
        assert_eq!(after_pay(&called), None, "a call from another app stays on its result card");
    }

    fn view(stop: &'static str, receipt: &str) -> PaidView {
        let Some(Ok(mut v)) = paid(stop).paid else { unreachable!() };
        v.receipt = receipt.into();
        v
    }

    #[test]
    fn a_payment_stopped_short_of_its_case_with_a_receipt_pops_the_receipt_and_nothing_else_does() {
        for stop in ["awaitSeller", "openMissed"] {
            assert!(super::receipt_pops(&view(stop, "eravon-receipt:AA"), false), "victim: a buyer who paid and never learnt the seller needs the receipt to open the case ({stop})");
            assert!(!super::receipt_pops(&view(stop, ""), false), "no receipt kept: no sheet to pop ({stop})");
            assert!(!super::receipt_pops(&view(stop, "eravon-receipt:AA"), true), "a call from another app goes back to it ({stop})");
        }
        for stop in ["opened", "awaitStage", "short", "locked", "stale"] {
            assert!(!super::receipt_pops(&view(stop, "eravon-receipt:AA"), false), "the case opened or nothing was paid ({stop})");
        }
    }
}

#[cfg(test)]
mod batch_more_tests {
    use super::*;

    fn row(stop: &'static str) -> PaidView {
        PaidView { buyer_key: String::new(), bumped: false, instance: "0xi".into(), case_id: String::new(), id: "c".into(), stop, pay_tx: "0x1".into(), open_tx: String::new(), short_address: String::new(), gap: String::new(), decimals: None, stale: None, chain: 10, receipt: String::new(), funded: true }
    }

    #[test]
    fn a_batch_stopped_halfway_is_not_landed_and_goes_on_from_the_orders_already_placed() {
        let mut p = PayLink { link: "eravon://a".into(), opened_for: "eravon://a".into(), ..Default::default() };
        p.batch = Some(Batch { n: 3, rows: vec![row("awaitSeller")], stopped: Some(Said::bad("E_X", "x")), short: None, stopping: false });
        assert_eq!(p.back_due(), None);
        assert!(p.landed_for.is_empty(), "victim: a buyer whose \"place 2 more\" was refused as already paid");
        assert_eq!(p.set_count(2, 0), Ok(2));
        assert_eq!(p.batch.as_ref().map(|b| (b.rows.len(), b.n)), Some((1, 3)), "the orders placed before the stop stay in the result");
        p.batch = Some(Batch { n: 3, rows: ["0xa", "0xb", "0xc"].iter().map(|i| PaidView { instance: i.to_string(), ..row("opened") }).collect(), stopped: None, short: None, stopping: false });
        assert_eq!(p.set_count(1, 0), Ok(1));
        assert!(p.batch.is_none(), "a finished batch is not gone on with");
    }

    #[test]
    fn opening_the_same_plain_link_again_keeps_the_quantity_and_the_return_page_together() {
        let plain = eravon_cli::deskops::launch::split("eravon://open?e=AA");
        assert!(reopens(&plain, "eravon://open?e=AA"));
        assert!(!reopens(&plain, "eravon://open?e=BB"));
        let called = eravon_cli::deskops::launch::split("eravon://launch?e=AA&n=3");
        assert!(!reopens(&called, "eravon://open?e=AA"), "a call form sets both again");
    }

    #[test]
    fn the_shortfall_on_the_page_counts_every_order() {
        assert_eq!(gap_times("12500000", "0", 3).as_deref(), Some("37500000"), "victim: a buyer who topped up for one order of three");
        assert_eq!(gap_times("12500000", "40000000", 3), None);
    }
}
