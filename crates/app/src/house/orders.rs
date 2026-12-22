use eravon_deliver::{deliver, todo};
use eravon_dispute::{entries::Entries, evidence, refund, seat, settle, sweep, tick};
use eravon_literals::json::Out;
use eravon_orders::table::Row;
use eravon_watch::order::{self, Order, State};
use eravon_watch::send::Post;

use crate::house::seam;
use crate::house::seller::Said;


mod list;
mod bond_deliver;
use bond_deliver::*;
mod export;
pub(crate) use export::{export_plan, exported_say, open_company, set_export_dir};
mod dispute;
use dispute::*;
mod judge;
pub(crate) use judge::wipe;
pub(crate) mod answer;
pub use answer::{acts, shown_acts};
pub struct Key {
    key: Option<[u8; 32]>,
    ticket: crate::house::Ticket,
}

impl Key {
    pub fn of(session: &eravon_vault::session::Session, addr: &str) -> Key {
        Key { key: session.key_for(addr).ok(), ticket: crate::house::Ticket::standing() }
    }
    pub fn locked() -> Key {
        Key { key: None, ticket: crate::house::Ticket::standing() }
    }
    pub fn bound(mut self, t: &crate::house::Ticket) -> Key {
        self.ticket = t.clone();
        self
    }
    fn get(&self) -> Option<[u8; 32]> {
        self.key.filter(|_| self.ticket.live())
    }
    pub fn is_open(&self) -> bool {
        self.get().is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    Deliver,
    Refund,
    Evidence,
    Settle(String, String),
    Sig,
    Open,
}

impl Drop for Key {
    fn drop(&mut self) {
        if let Some(k) = self.key.as_mut() {
            for b in k.iter_mut() {
                *b = 0;
            }
            let _ = std::hint::black_box(&k);
        }
    }
}

pub(crate) struct GoodsSend<'a> {
    pub key: &'a Key,
    pub addr: &'a str,
    pub w: &'a eravon_cli::shared::Wire,
    pub live: &'a dyn Fn() -> bool,
    pub last: Option<String>,
}

impl eravon_goods::goods::Sender for GoodsSend<'_> {
    fn send(&mut self, call: &eravon_standard::call::Call) -> Result<String, (String, String)> {
        if !(self.live)() {
            return Err(eravon_goods::sign::stale());
        }
        let Some(k) = self.key.get() else {
            return Err(("E_VAULT_LOCKED".into(), crate::house::i18n::t(crate::house::i18n::Key::OrdersLockedFirst)));
        };
        let d = eravon_cli::send::deliver_key(&|| Ok(k), &eravon_cli::send::Opts::default(), self.w, self.addr, call, "0").map_err(|e| (e.name().to_string(), e.detail()))?;
        self.last = Some(d.tx_hash.clone());
        d.outcome()
    }

    fn sent(&self) -> Option<String> {
        self.last.clone()
    }
}

struct ShellPost<'a> {
    key: [u8; 32],
    addr: &'a str,
    w: &'a eravon_cli::shared::Wire,
    sent: Option<(String, eravon_watch::order::Broadcast)>,
    opts: eravon_cli::send::Opts,
    moved: Option<&'a dyn Fn()>,
    ours: Vec<(u64, String)>,
}

impl Post for ShellPost<'_> {
    fn from(&self) -> Option<String> {
        Some(self.addr.to_string())
    }
    fn post(&mut self, call: &eravon_standard::call::Call) -> Result<String, eravon_watch::Why> {
        self.post_landed(call, &mut |_, _| Ok(()))
    }
    fn resend(&mut self, call: &eravon_standard::call::Call, at: &eravon_watch::order::Broadcast) -> Result<String, eravon_watch::Why> {
        self.resend_landed(call, at, &mut |_, _| Ok(()))
    }
    fn post_landed(&mut self, call: &eravon_standard::call::Call, land: eravon_watch::send::Land<'_>) -> Result<String, eravon_watch::Why> {
        let o = self.opts.clone();
        self.send(call, &o, land)
    }
    fn resend_landed(&mut self, call: &eravon_standard::call::Call, at: &eravon_watch::order::Broadcast, land: eravon_watch::send::Land<'_>) -> Result<String, eravon_watch::Why> {
        let o = eravon_cli::send::replacement(self.w, &eravon_cli::send::pending_of(at)).map_err(|e| (e.name().to_string(), e.detail()))?;
        self.send(call, &o, land)
    }
    fn again_landed(&mut self, call: &eravon_standard::call::Call, at: &eravon_watch::order::Broadcast, land: eravon_watch::send::Land<'_>) -> Result<String, eravon_watch::Why> {
        let o = eravon_cli::send::lost_again(self.w, &self.opts, &eravon_cli::send::pending_of(at)).map_err(|e| (e.name().to_string(), e.detail()))?;
        self.send(call, &o, land)
    }
    fn broadcast(&self) -> Option<(String, eravon_watch::order::Broadcast)> {
        self.sent.clone()
    }
}

pub(crate) fn ours_of(data: &str, addr: &str, chain: u64) -> Vec<(u64, String)> {
    eravon_cli::send::ours_in_flight(data, addr, chain)
}

pub(crate) fn shown_now(o: &Orders) {
    crate::task::land_part(crate::task::Done::House(Box::new(crate::house::landed::Landed::Orders(Box::new(crate::house::merge::Pass::new(None, o.clone(), false))))));
}

pub(crate) fn draw_round(data: &str, addr: &str, now: u64, key: &Key, cur: &Orders) -> Option<Said> {
    let k = key.get()?;
    let mut last = None;
    let moved = || cur.landed_now(data, addr);
    for chain in crate::house::sync::chains_of(data, addr, crate::house::sync::TRADE) {
        let Ok(w) = wire_on(data, addr, chain) else { continue };
        let mut p = ShellPost { key: k, addr, w: &w, sent: None, opts: Default::default(), ours: crate::house::orders::ours_of(data, addr, w.chain_id), moved: Some(&moved) };
        let got = eravon_watch::send::draw_round(data, crate::house::seam::WRITER, now, addr, &sw(&w), &mut p);
        let told = match got {
            Err(e) => Some(said(e)),
            Ok(v) => v.into_iter().last().map(|(_, r)| match r {
                Ok(tx) => Said::ok(format!("{} · {tx}", bond_deliver::sent_say("redraw"))),
                Err(e) => said(e),
            }),
        };
        last = told.or(last);
    }
    last
}

struct DeskTake<'a> {
    data: &'a str,
    addr: &'a str,
    key: &'a Key,
}

impl eravon_watch::limit::Senders for DeskTake<'_> {
    fn ready(&mut self) -> bool {
        self.key.get().is_some()
    }

    fn route(&self, chain: u64) -> eravon_goods::company::Route {
        eravon_watch::wire_parts(self.data, self.addr, chain)
    }

    fn on(&mut self, chain: u64, go: &mut dyn FnMut(&mut dyn eravon_goods::goods::Sender)) {
        if let Ok(w) = wire_on(self.data, self.addr, chain) {
            go(&mut GoodsSend { key: self.key, addr: self.addr, w: &w, live: &|| true, last: None });
        }
    }
}

pub(crate) fn limits_round(data: &str, addr: &str, now: u64, key: &Key) -> Vec<String> {
    eravon_watch::limit::round(data, crate::house::seam::WRITER, addr, now, &mut DeskTake { data, addr, key }).into_iter().map(|t| t.tx).collect()
}

pub(crate) fn with_revoked(said: Option<Said>, sent: &[String]) -> Option<Said> {
    if sent.is_empty() {
        return said;
    }
    let lines: Vec<String> = sent.iter().map(|tx| format!("{} · {tx}", crate::house::i18n::t(crate::house::i18n::Key::GoodsRevokedNow))).collect();
    match said {
        Some(s) if s.tone != crate::house::seller::Tone::Ok => Some(s),
        Some(s) => Some(Said::ok(&format!("{}\n{}", s.detail, lines.join("\n")))),
        None => Some(Said::ok(&lines.join("\n"))),
    }
}

pub(crate) fn period_round(data: &str, addr: &str, now: u64, key: &Key, cur: &Orders) -> Option<Said> {
    let k = key.get()?;
    let mut last = None;
    let moved = || cur.landed_now(data, addr);
    for chain in crate::house::sync::chains_of(data, addr, crate::house::sync::TRADE) {
        let Ok(w) = wire_on(data, addr, chain) else { continue };
        let mut p = ShellPost { key: k, addr, w: &w, sent: None, opts: Default::default(), ours: crate::house::orders::ours_of(data, addr, w.chain_id), moved: Some(&moved) };
        if let Ok(swept) = eravon_watch::scan::period(data, crate::house::seam::WRITER, now, addr, &sw(&w), &mut p) {
            last = swept.sent.last().map(|(_, what, tx)| Said::ok(format!("{} · {tx}", bond_deliver::sent_say(what)))).or(last);
        }
    }
    with_revoked(last, &limits_round(data, addr, now, key))
}

impl ShellPost<'_> {
    fn send(&mut self, call: &eravon_standard::call::Call, o: &eravon_cli::send::Opts, land: eravon_watch::send::Land<'_>) -> Result<String, eravon_watch::Why> {
        let (k, moved) = (self.key, self.moved);
        self.sent = None;
        let mut landed = None;
        if let Some(m) = moved {
            m();
        }
        let ours = self.ours.clone();
        let got = eravon_cli::send::deliver_key_ours(&|| Ok(k), o, self.w, self.addr, call, "0", &mut |_, tx, b| {
            land(tx, b).map_err(|(token, why)| eravon_cli::fault::Fault::Down { layer: "S4", token, why })?;
            landed = Some((tx.to_string(), b.clone()));
            if let Some(m) = moved {
                m();
            }
            Ok(())
        }, &ours);
        self.sent = landed;
        let d = got.map_err(|e| (e.name().to_string(), e.detail()))?;
        d.outcome()
    }
}

pub const ZK_OFF: &str = eravon_cli::deskops::network::ZK_OFF;

pub fn zk_linked(ident: &eravon_store::settings::Identity) -> bool {
    eravon_cli::deskops::network::zk_linked(ident)
}

fn said((n, d): eravon_watch::Why) -> Said {
    Said::bad(&n, d)
}

static INJECTED: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());

pub(crate) fn inject(registries: &[String]) {
    if let Ok(mut g) = INJECTED.write() {
        *g = registries.to_vec();
    }
}

pub(crate) fn injected() -> Vec<String> {
    INJECTED.read().map(|g| g.clone()).unwrap_or_default()
}

pub(crate) fn wire(data: &str, addr: &str) -> Result<eravon_cli::shared::Wire, Said> {
    wire_on(data, addr, crate::house::coin::here(data, addr))
}

pub(crate) fn wire_on(data: &str, addr: &str, chain_id: u64) -> Result<eravon_cli::shared::Wire, Said> {
    let (t, table) = eravon_watch::wire_parts(data, addr, chain_id).map_err(said)?;
    let logic = eravon_literals::constants::STANDARD_TABLE.logic;
    Ok(eravon_cli::shared::Wire { t, table, source: eravon_cli::home::Source::Identity, chain_id, logic: logic.to_string(), registries: injected() })
}

pub(crate) fn sw(w: &eravon_cli::shared::Wire) -> eravon_watch::Wire<'_> {
    eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries }
}

pub(crate) use eravon_cli::deskops::buyerpage::company_mode;

pub(crate) fn order_company(data: &str, addr: &str, o: &Order) -> Result<Option<String>, Said> {
    eravon_cli::deskops::orderpage::order_company(data, addr, o, &|| wire_on(data, addr, eravon_watch::poll::order_chain(data, addr, o)).ok(), route_of)
}

fn listed_seller(data: &str, addr: &str, o: &Order) -> Option<String> {
    eravon_cli::deskops::orderpage::listed_seller(data, addr, o)
}

fn route_of(addr: &str, seller: &str, company: Option<&str>, acting: &mut dyn FnMut() -> Option<String>) -> Result<Option<String>, Said> {
    eravon_cli::deskops::orderpage::route_of(addr, seller, company, acting)
}



pub(crate) fn opens() -> eravon_watch::send::Opens {
    eravon_watch::send::Opens::Own
}

fn route_local(data: &str, addr: &str, o: &Order) -> Option<Result<Option<String>, Said>> {
    let seller = listed_seller(data, addr, o)?;
    let on = company_mode(data, addr).map(|(c, _)| c);
    let local = seller.eq_ignore_ascii_case(addr) || on.as_deref().is_some_and(|c| seller.eq_ignore_ascii_case(c));
    local.then(|| route_of(addr, &seller, on.as_deref(), &mut || None))
}

impl Orders {
    pub fn complete_table(&self) -> Option<Result<Vec<Row>, Said>> {
        match (&self.table, &self.unscanned) {
            (Some(Ok(_)), Some(u)) => Some(Err(u.clone())),
            (t, _) => t.clone(),
        }
    }

    pub fn no_order(&self) -> Said {
        Said::bad("E_ORDERS_NONE", crate::house::i18n::t(if self.sel.is_some() { crate::house::i18n::Key::OrdersNoRecord } else { crate::house::i18n::Key::BoOpenFirst }))
    }

    pub fn plan(&self, data: &str, addr: &str, key: &Key, what: &Plan) -> Result<(), Said> {
        let o = self.order.as_ref().ok_or_else(|| self.no_order())?;
        if let Some(r) = self.row() {
            eravon_standard::chain::past_gate(r.past).map_err(|f| Said::bad(&f.name(), f.detail()))?;
        }
        match what {
            Plan::Refund if self.open.card.is_none() => return Err(Said::bad("E_ORDERS_CARD", crate::house::i18n::t(crate::house::i18n::Key::OrdersCardFirst))),
            Plan::Deliver => match &self.open.deliver {
                None => return Err(Said::bad("E_ORDERS_NONE", crate::house::i18n::t(crate::house::i18n::Key::OrdersDeliverFirst))),
                Some(m) if !m.key_on => return Err(m.refusal()),
                Some(m) if m.reading => return Err(Said::bad("E_DELIVER_READING", crate::house::i18n::t(crate::house::i18n::Key::OrdersItemsReading))),
                Some(_) => {}
            },
            Plan::Settle(bps, days) => {
                bps.trim().parse::<u64>().map_err(|_| Said::bad("E_DISPUTE_BPS", crate::fill!(crate::house::i18n::Key::OrdersBpsBad; bps.to_string())))?;
                settle::expiry_in(0, days).map_err(said)?;
            }
            _ => {}
        }
        match route_local(data, addr, o) {
            Some(Err(s)) => Err(s),
            Some(Ok(Some(_))) => {
                if self.export_dir.is_empty() {
                    return Err(self.open.export_why.clone().unwrap_or_else(|| Said::bad("E_ORDERS_EXPORT_DIR", crate::house::i18n::t(crate::house::i18n::Key::OrdersExportDirPick))));
                }
                company_mode(data, addr).map(|_| ()).ok_or_else(|| Said::bad("E_ORDERS_COMPANY_OFF", crate::house::i18n::t(crate::house::i18n::Key::OrdersCompanyOff)))
            }
            _ if key.get().is_none() && route_local(data, addr, o).is_some() => Err(locked()),
            _ => Ok(()),
        }
    }

    fn planned(&mut self, data: &str, addr: &str, key: &Key, what: Plan) -> bool {
        match crate::house::asked(self.plan(data, addr, key, &what)) {
            Ok(()) => true,
            Err(s) => {
                self.said = Some(s);
                false
            }
        }
    }
}

pub fn line(chain: u64, o: &Order) -> (String, Option<String>) {
    let gap = (!o.gap.is_empty()).then(|| crate::fill!(crate::house::i18n::Key::OrdersGapLine; money(chain, crate::house::i18n::current(), Some(o), &o.gap).to_string(), crate::house::i18n::library(crate::house::i18n::current(), order::GAP_NOTE)));
    (o.state.say().to_string(), gap)
}


pub fn money(chain: u64, lang: crate::house::i18n::Lang, o: Option<&Order>, amount: &str) -> String {
    money_as(chain, lang, o, amount, crate::house::coin::Form::Full)
}

pub fn money_as(chain: u64, lang: crate::house::i18n::Lang, o: Option<&Order>, amount: &str, form: crate::house::coin::Form) -> String {
    let decimals = o.and_then(eravon_watch::units::of);
    let token = o.map(|o| o.token.as_str()).unwrap_or_default();
    crate::house::coin::amount(chain, lang, amount, decimals, token, form)
}

pub fn money_tip(chain: u64, lang: crate::house::i18n::Lang, o: Option<&Order>, amount: &str) -> eravon_ui::layer::Amount {
    crate::house::coin::amount_tip(chain, lang, amount, o.and_then(eravon_watch::units::of), o.map(|o| o.token.as_str()).unwrap_or_default())
}

pub fn money_pair(chain: u64, lang: crate::house::i18n::Lang, o: Option<&Order>, have: &str, need: &str) -> String {
    crate::house::coin::have_need(chain, lang, have, need, o.and_then(eravon_watch::units::of), o.map(|o| o.token.as_str()).unwrap_or_default())
}

#[derive(Clone, Debug, Default)]
pub struct DeliverModal {
    pub path: String,
    pub items: Option<Result<deliver::Items, Said>>,
    pub reading: bool,
    pub note: String,
    pub method: String,
    pub sheet: Option<Result<(String, Vec<(String, u64)>), Said>>,
    pub key_on: bool,
    pub key_note: String,
    pub key_off: Option<Said>,
}

impl DeliverModal {
    pub fn refusal(&self) -> Said {
        self.key_off.clone().unwrap_or_else(|| Said::bad("E_DELIVER_PHASE", self.key_note.clone()))
    }
}

#[derive(Clone, Debug, Default)]
pub struct Orders {
    pub company: bool,
    pub paste: String,
    pub pending_ask: Option<crate::house::action::Action>,
    pub order: Option<Order>,
    pub scan: Option<Result<String, Said>>,
    pub said: Option<Said>,
    pub copied: Option<String>,
    pub me: String,
    pub table: Option<Result<Vec<Row>, Said>>,
    pub unscanned: Option<Said>,
    pub follow: crate::house::refresh::Follow,
    pub foreign: u64,
    pub done_tab: bool,
    pub search: Search,
    pub sel: Option<String>,
    pub sel_chain: Option<u64>,
    pub paste_open: bool,
    pub export_dir: String,
    pub ticket: crate::house::Ticket,
    pub open: Open,
    pub pasted: Option<Pasted>,
    pub pasted_all: Vec<Pasted>,
}

#[derive(Clone, Debug)]
pub struct Pasted {
    pub order: Order,
    pub chain: u64,
    pub sent: Option<String>,
    pub opens: bool,
}

#[derive(Clone, Debug, Default)]
pub struct PasteAsk {
    pub text: String,
    pub docs: Option<(String, String)>,
    pub id: Option<String>,
    pub opts: eravon_cli::send::Opts,
}

#[derive(Clone, Debug, Default)]
pub struct Open {
    pub instance: String,
    pub deliver: Option<DeliverModal>,
    pub todo: Option<todo::Todo>,
    pub card: Option<CardView>,
    pub evidence: Option<EvidenceModal>,
    pub settle: Option<SettleModal>,
    pub offer: Option<(u64, u64)>,
    pub sig_settle: String,
    pub sig_confirm: String,
    pub face: Option<Result<FaceView, Said>>,
    pub entries: Option<Result<Entries, Said>>,
    pub opened: Option<String>,
    pub tab: Tab,
    pub detail: Option<DetailView>,
    pub judge: Option<Result<crate::house::judge_card::Card, Said>>,
    pub judge_open: bool,
    pub history: crate::house::history::Hist,
    pub inner: Option<Inner>,
    pub papers: Option<crate::house::case::Papers>,
    pub bench: Option<Result<crate::house::case::Bench, Said>>,
    pub complaint: Option<crate::house::complaint::Complaint>,
    pub sealable: Option<crate::house::judge_card::Sealable>,
    pub seal_next: Option<crate::house::judge_card::Sealable>,
    pub sealed: Option<Result<eravon_dispute::seal::Sealed, Said>>,
    pub terms_open: bool,
    pub saved: Option<Vec<String>>,
    pub exported: Option<Result<String, Said>>,
    pub originals: Vec<String>,
    pub co: Option<String>,
    pub co_err: Option<Said>,
    pub ask: Option<crate::house::ask::TimeAsk>,
    pub export_why: Option<Said>,
}

#[derive(Clone, Debug)]
pub struct CardView {
    pub amount: String,
    pub accepted: bool,
    pub judge_fee: String,
    pub to_buyer: String,
    pub bond_back: String,
    pub lf_back: String,
}

#[derive(Clone, Debug)]
pub struct EvidenceModal {
    pub home: String,
    pub manual: String,
    pub kits: Result<Vec<(String, String, u64)>, Said>,
    pub kit: Option<String>,
    pub path: String,
    pub items: Option<Result<evidence::Items, Said>>,
    pub reading: bool,
    pub note: String,
    pub sheet: Option<Result<(String, Vec<(String, u64)>), Said>>,
}

#[derive(Clone, Debug, Default)]
pub struct SettleModal {
    pub bps: String,
    pub days: String,
    pub offer: Option<Result<OfferView, Said>>,
}

#[derive(Clone, Debug)]
pub struct OfferView {
    pub digest: String,
    pub preview: Result<String, Said>,
}

#[derive(Clone, Debug)]
pub struct FaceView {
    pub word: &'static str,
    pub say: String,
    pub phase: u64,
    pub refundable: bool,
    pub disputed: bool,
    pub redraw: Option<Said>,
    pub sweep: Option<Said>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inner {
    Judge(u8),
    Docs(u8),
    Lapse,
    History,
}

impl Inner {
    pub fn word(self) -> &'static str {
        match self {
            Inner::Judge(_) => "caseJudge",
            Inner::Docs(_) => "caseDocs",
            Inner::Lapse => "lapse",
            Inner::History => "history",
        }
    }

    pub fn over(self) -> Option<Inner> {
        match self {
            Inner::Lapse => Some(Inner::Judge(2)),
            Inner::Judge(_) | Inner::Docs(_) | Inner::History => None,
        }
    }

    pub fn depth_of(word: &str) -> usize {
        match word {
            w if w == Inner::Lapse.word() => 2,
            _ => 1,
        }
    }

    pub fn tab(self) -> u8 {
        match self {
            Inner::Judge(t) | Inner::Docs(t) => t,
            Inner::Lapse | Inner::History => 0,
        }
    }

    pub fn of(page: &str, tab: &str) -> Result<Inner, String> {
        let t: u8 = if tab.is_empty() { 0 } else { tab.parse().map_err(|_| format!("tab 要一个页签序号,给的是 {tab}"))? };
        match (page, t) {
            ("judge", 0..=2) => Ok(Inner::Judge(t)),
            ("docs", 0..=3) => Ok(Inner::Docs(t)),
            _ => Err(format!("{page} 没有第 {t} 页签")),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Overview,
    Delivery,
    Dispute,
    Record,
    Fee,
    Messages,
}

impl Tab {
    pub const ALL: [Tab; 6] = [Tab::Overview, Tab::Delivery, Tab::Dispute, Tab::Record, Tab::Fee, Tab::Messages];
    pub fn word(self) -> &'static str {
        match self {
            Tab::Overview => "overview",
            Tab::Delivery => "delivery",
            Tab::Dispute => "dispute",
            Tab::Record => "record",
            Tab::Fee => "fee",
            Tab::Messages => "messages",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Tab::Overview => "orders.tabOverview",
            Tab::Delivery => "orders.tabDelivery",
            Tab::Dispute => "orders.tabDispute",
            Tab::Record => "orders.tabRecord",
            Tab::Fee => "orders.tabFee",
            Tab::Messages => "orders.tabMessages",
        }
    }
    pub fn of(w: &str) -> Option<Tab> {
        Tab::ALL.into_iter().find(|t| t.word() == w)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Search {
    pub on: bool,
    pub q: String,
    pub from: String,
    pub to: String,
}

pub use eravon_cli::deskops::orderpage::Detail as DetailView;

pub(crate) fn advance_of(w: &eravon_watch::Wire<'_>, r: &Row) -> Option<Result<eravon_watch::pool::Due, Said>> {
    let v = r.chain.as_ref().filter(|v| v.phase != 0)?;
    Some(eravon_standard::order::b32_of("案号", &r.case_id).map_err(|f| Said::bad(&f.name(), f.detail())).and_then(|id| eravon_watch::pool::advance_due(w, &r.instance, &id, v.seats.saturating_sub(1)).map_err(said)))
}

pub(crate) fn chosen_of(data: &str, addr: &str, r: &Row, o: Option<&Order>) -> Option<String> {
    if r.chain.as_ref().is_some_and(|v| v.phase != 0) {
        return None;
    }
    let o = o?;
    let listing = order::part(data, addr, &o.id, &order::part_listing()).ok().and_then(|b| eravon_link::listing::listing(&b).ok())?;
    eravon_orders::detail::chosen(&listing, o.candidate)
}




#[cfg(test)]
mod seller_routes {
    #[test]
    fn an_order_takes_the_company_path_when_the_company_acts_for_its_seller_key() {
        let (me, co, old, other) = (
            "0x00000000000000000000000000000000000000d1",
            "0x00000000000000000000000000000000000000c0",
            "0x00000000000000000000000000000000000000a1",
            "0x00000000000000000000000000000000000000e1",
        );
        let asked = std::cell::Cell::new(false);
        assert_eq!(super::route_of(me, me, Some(co), &mut || { asked.set(true); None }).map_err(|s| s.name), Ok(None), "本席钥走持钥路");
        assert!(!asked.get(), "本席钥不问簿");
        assert_eq!(super::route_of(me, old, Some(co), &mut || Some(co.to_string())).map_err(|s| s.name), Ok(Some(co.to_string())), "记录换到本公司走公司路");
        assert_eq!(super::route_of(me, co, Some(co), &mut || None).map_err(|s| s.name), Ok(Some(co.to_string())), "簿读不成照原钥");
        assert_eq!(super::route_of(me, co, Some(co), &mut || Some(other.to_string())).map_err(|s| s.name), Err("E_ORDERS_SELLER_KEY".to_string()), "公司记录已交给别家");
        assert_eq!(super::route_of(me, old, Some(co), &mut || Some(other.to_string())).map_err(|s| s.name), Err("E_ORDERS_SELLER_KEY".to_string()));
        assert_eq!(super::route_of(me, old, None, &mut || Some(co.to_string())).map_err(|s| s.name), Err("E_ORDERS_SELLER_KEY".to_string()), "公司模式关着");
    }

    #[test]
    fn an_order_of_a_former_key_takes_the_key_path_once_this_key_acts_for_it() {
        let (me, co, old) = ("0x00000000000000000000000000000000000000d1", "0x00000000000000000000000000000000000000c0", "0x00000000000000000000000000000000000000a1");
        assert_eq!(super::route_of(me, old, None, &mut || Some(me.to_string())).map_err(|s| s.name), Ok(None), "换钥后旧钥的单走持钥路");
        assert_eq!(super::route_of(me, old, Some(co), &mut || Some(me.to_ascii_uppercase().replace("0X", "0x"))).map_err(|s| s.name), Ok(None), "公司模式开着、大小写不同照认");
        assert_eq!(super::route_of(me, old, None, &mut || None).map_err(|s| s.name), Err("E_ORDERS_SELLER_KEY".to_string()), "簿读不成不猜");
    }
}

crate::house::merge::lands!(Orders {
    whole: [me],
    data: [company, scan, copied, table, unscanned, follow, foreign, export_dir, ticket],
    page: [paste, pending_ask, done_tab, search, sel, sel_chain, paste_open],
    keyed(|m: &Orders| m.sel.clone()): [order],
    nested: [open],
    said: [said, pasted, pasted_all],
});

impl crate::house::merge::Lands for Open {
    fn land(live: &mut Self, from: &Self, got: Self, read: bool) {
        use crate::house::merge::same;
        if !same(&from.instance, &got.instance) {
            if !read && same(&live.instance, &from.instance) {
                *live = got;
            }
            return;
        }
        if !same(&live.instance, &from.instance) {
            return;
        }
        if !read && !same(&from.deliver, &got.deliver) && same(&live.deliver, &from.deliver) {
            live.deliver = got.deliver;
        }
        if !read && !same(&from.card, &got.card) && same(&live.card, &from.card) {
            live.card = got.card;
        }
        if !read && !same(&from.evidence, &got.evidence) && same(&live.evidence, &from.evidence) {
            live.evidence = got.evidence;
        }
        if !read && !same(&from.settle, &got.settle) && same(&live.settle, &from.settle) {
            live.settle = got.settle;
        }
        if !read && !same(&from.sig_settle, &got.sig_settle) && same(&live.sig_settle, &from.sig_settle) {
            live.sig_settle = got.sig_settle;
        }
        if !read && !same(&from.sig_confirm, &got.sig_confirm) && same(&live.sig_confirm, &from.sig_confirm) {
            live.sig_confirm = got.sig_confirm;
        }
        if !read && !same(&from.tab, &got.tab) && same(&live.tab, &from.tab) {
            live.tab = got.tab;
        }
        if !read && !same(&from.judge_open, &got.judge_open) && same(&live.judge_open, &from.judge_open) {
            live.judge_open = got.judge_open;
        }
        if !read && !same(&from.inner, &got.inner) && same(&live.inner, &from.inner) {
            live.inner = got.inner;
        }
        if !read && !same(&from.terms_open, &got.terms_open) && same(&live.terms_open, &from.terms_open) {
            live.terms_open = got.terms_open;
        }
        if !same(&from.todo, &got.todo) {
            live.todo = got.todo;
        }
        if !same(&from.offer, &got.offer) {
            live.offer = got.offer;
        }
        if !same(&from.face, &got.face) {
            live.face = got.face;
        }
        if !same(&from.entries, &got.entries) {
            live.entries = got.entries;
        }
        if !same(&from.opened, &got.opened) {
            live.opened = got.opened;
        }
        if !same(&from.detail, &got.detail) {
            live.detail = got.detail;
        }
        if !same(&from.judge, &got.judge) {
            live.judge = got.judge;
        }
        if !same(&from.history, &got.history) {
            live.history = got.history;
        }
        if !same(&from.papers, &got.papers) {
            live.papers = got.papers;
        }
        if !same(&from.bench, &got.bench) {
            live.bench = got.bench;
        }
        if !same(&from.complaint, &got.complaint) {
            live.complaint = got.complaint;
        }
        if !same(&from.sealable, &got.sealable) {
            live.sealable = got.sealable;
        }
        if !same(&from.seal_next, &got.seal_next) {
            live.seal_next = got.seal_next;
        }
        if !same(&from.sealed, &got.sealed) {
            live.sealed = got.sealed;
        }
        if !same(&from.saved, &got.saved) {
            live.saved = got.saved;
        }
        if !same(&from.exported, &got.exported) {
            live.exported = got.exported;
        }
        if !same(&from.originals, &got.originals) {
            live.originals = got.originals;
        }
        if !same(&from.co, &got.co) {
            live.co = got.co;
        }
        if !same(&from.co_err, &got.co_err) {
            live.co_err = got.co_err;
        }
        if !same(&from.ask, &got.ask) {
            live.ask = got.ask;
        }
        if !same(&from.export_why, &got.export_why) {
            live.export_why = got.export_why;
        }
    }

    fn fresh(live: &mut Self, got: Self, read: bool) {
        if !read {
            *live = got;
            return;
        }
        if !crate::house::merge::same(&live.instance, &got.instance) {
            return;
        }
        live.todo = got.todo;
        live.offer = got.offer;
        live.face = got.face;
        live.entries = got.entries;
        live.opened = got.opened;
        live.detail = got.detail;
        live.judge = got.judge;
        live.history = got.history;
        live.papers = got.papers;
        live.bench = got.bench;
        live.complaint = got.complaint;
        live.sealable = got.sealable;
        live.seal_next = got.seal_next;
        live.sealed = got.sealed;
        live.saved = got.saved;
        live.exported = got.exported;
        live.originals = got.originals;
        live.co = got.co;
        live.co_err = got.co_err;
        live.ask = got.ask;
        live.export_why = got.export_why;
    }
}

#[cfg(test)]
mod limit_tests {
    use crate::house::seller::{Said, Tone};

    #[test]
    fn a_take_down_is_said_only_when_one_was_sent_and_never_over_a_refusal() {
        assert_eq!(super::with_revoked(None, &[]), None, "the period round stays quiet when nothing was sent");
        let one = super::with_revoked(None, &["0xaa".to_string()]).expect("said");
        assert_eq!(one.tone, Tone::Ok);
        assert!(one.detail.ends_with(" · 0xaa"), "{}", one.detail);
        let after = super::with_revoked(Some(Said::ok("init · 0xbb")), &["0xaa".to_string()]).expect("said");
        assert!(after.detail.starts_with("init · 0xbb\n") && after.detail.ends_with(" · 0xaa"), "victim: a seller who saw the last open and not the take-down it set off; {}", after.detail);
        let bad = Said::bad("E_X", "no");
        assert_eq!(super::with_revoked(Some(bad.clone()), &["0xaa".to_string()]), Some(bad), "a refusal is not covered over");
    }
}
