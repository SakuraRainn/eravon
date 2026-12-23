use eravon_goods::goods::{self as g1, relist, Ctx};
use eravon_terms::u256::U256;

pub const E_RELIST_GAS: &str = "E_RELIST_GAS";
pub const E_RELIST_FEES_UNSEEN: &str = "E_RELIST_FEES_UNSEEN";
pub const E_RELIST_PREV_STAGE: &str = "E_RELIST_PREV_STAGE";
pub const E_RELIST_NONE: &str = "E_RELIST_NONE";

pub const REASONS: [&str; 4] = ["candidate", "expiry", "payout", "fund"];
pub const SINCE_SWEEP: u64 = 300;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Unsigned,
    Fees,
    Ready,
    Next,
    Revoke,
    Company,
    Rekeyed,
    Changed,
    Done,
}

impl State {
    pub fn word(self) -> &'static str {
        match self {
            State::Unsigned => "unsigned",
            State::Fees => "fees",
            State::Ready => "ready",
            State::Next => "next",
            State::Revoke => "revoke",
            State::Company => "company",
            State::Rekeyed => "rekeyed",
            State::Changed => "changed",
            State::Done => "done",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub chain: u64,
    pub group: String,
    pub name: String,
    pub version: u64,
    pub reasons: Vec<String>,
    pub state: State,
    pub fees_old: Vec<eravon_goods::resolve::Fee>,
    pub fees_new: Vec<eravon_goods::resolve::Fee>,
    pub auto: bool,
    pub stage: Option<(String, u64)>,
    pub done_at: Option<u64>,
    pub fault: Option<(String, String)>,
}

impl Item {
    pub fn fees_moved(&self) -> bool {
        self.state == State::Fees
    }

    pub fn owes(&self) -> bool {
        !matches!(self.state, State::Done | State::Company | State::Rekeyed | State::Changed)
    }

    pub fn cands(&self) -> Vec<String> {
        self.reasons.iter().filter_map(|r| r.strip_prefix("candidate:")).map(str::to_string).collect()
    }

    pub fn has(&self, reason: &str) -> bool {
        self.reasons.iter().any(|r| r == reason || r.split_once(':').is_some_and(|(w, _)| w == reason))
    }
}

pub fn reason_word(r: &str) -> &str {
    r.split_once(':').map_or(r, |(w, _)| w)
}

pub fn tail(a: &str) -> String {
    a.rsplit(':').next().unwrap_or(a).to_ascii_lowercase()
}

#[derive(Clone, Debug, Default)]
pub struct Filter {
    pub candidate: Option<String>,
    pub reason: Option<String>,
    pub ids: Vec<String>,
}

impl Filter {
    pub fn takes(&self, i: &Item) -> bool {
        self.candidate.as_ref().is_none_or(|c| i.cands().iter().any(|x| tail(x) == tail(c)))
            && self.reason.as_ref().is_none_or(|r| i.has(r))
            && (self.ids.is_empty() || self.ids.iter().any(|x| *x == i.id || *x == i.group))
    }
}

pub fn items(data: &str, me: &str) -> Result<Vec<Item>, super::No> {
    let goods = |e: g1::Fault| super::No::new(e.name(), vec![e.detail()]);
    let rows = g1::list(data, me, "").map_err(goods)?;
    let shelf = relist::Shelf::of(data, me).map_err(goods)?;
    let mut out = Vec::new();
    for r in rows.iter().filter(|r| g1::row_on_sale(r)) {
        let Some(rec) = shelf.record(&r.id) else { continue };
        let reasons = relist::reasons_of(rec);
        if reasons.is_empty() {
            continue;
        }
        let Some(stands) = shelf.standing(&r.id) else { continue };
        let fees = |k: &str| rec.field(k).and_then(eravon_goods::resolve::fees_of_text).unwrap_or_default();
        let owed = !eravon_goods::next::rows_of_text(rec.field(relist::NEXT_OWED).unwrap_or_default()).is_empty();
        let stale = stands.has_superseded();
        let pending = |w: &str| r.pending.iter().any(|p| p == w);
        let resigning = r.pending.iter().any(|p| eravon_goods::resign::Reason::of(p).is_some() || p == g1::PRESIGN || p == g1::FEES_DUE);
        let state = if g1::of_company(rec) {
            State::Company
        } else if !stands.signed_by_me() {
            State::Rekeyed
        } else if !resigning && !stands.content_kept() {
            State::Changed
        } else if pending(g1::FEES_DUE) {
            State::Fees
        } else if pending(g1::POST) {
            State::Ready
        } else if r.pending.iter().any(|p| eravon_goods::resign::Reason::of(p).is_some() || p == g1::PRESIGN) {
            State::Unsigned
        } else if owed {
            State::Next
        } else if stale {
            State::Revoke
        } else {
            State::Done
        };
        out.push(Item {
            id: r.id.clone(),
            chain: r.chain,
            group: r.group.clone(),
            name: r.name.clone(),
            version: r.version,
            reasons,
            state,
            fees_old: fees("feesSigned"),
            fees_new: fees("feesNew"),
            auto: eravon_goods::opening::auto_relist_for(data, me, &r.id),
            stage: r.series.as_ref().map(|s| (s.id.clone(), s.stage)),
            done_at: relist::done_at(rec),
            fault: relist::fault_of(rec),
        });
    }
    Ok(out)
}

pub fn fee_line(i: &Item) -> String {
    format!("{}|{}", i.id, eravon_goods::resolve::fees_text(&i.fees_new))
}

pub fn fees_shown(items: &[&Item]) -> Vec<String> {
    let mut lines: Vec<String> = items.iter().filter(|i| i.fees_moved()).map(|i| fee_line(i)).collect();
    lines.sort();
    lines
}

pub fn fees_digest(items: &[&Item]) -> String {
    eravon_galeed::hash::hex_encode(&eravon_galeed::hash::sha256(fees_shown(items).join("\n").as_bytes()))
}

pub trait Chains {
    fn wire(&self, chain: u64) -> Result<crate::shared::Wire, (String, String)>;
    fn send(&self, chain: u64, w: &crate::shared::Wire, call: &eravon_standard::call::Call) -> Result<String, (String, String)>;
    fn ready(&self) -> Result<(), (String, String)>;
}

struct Through<'a> {
    chains: &'a dyn Chains,
    chain: u64,
    w: &'a crate::shared::Wire,
    last: Option<String>,
}

impl g1::Sender for Through<'_> {
    fn send(&mut self, call: &eravon_standard::call::Call) -> Result<String, (String, String)> {
        let got = self.chains.send(self.chain, self.w, call);
        if let Ok(tx) = &got {
            self.last = Some(tx.clone());
        }
        got
    }

    fn sent(&self) -> Option<String> {
        self.last.clone()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gas {
    pub chain: u64,
    pub posts: u64,
    pub revokes: u64,
    pub next: bool,
    pub need: String,
    pub have: String,
    pub enough: bool,
    pub unread: Option<(String, String)>,
}

impl Gas {
    pub fn sends(&self) -> u64 {
        self.posts + self.revokes + u64::from(self.next)
    }
}

fn times(each: &U256, n: u64) -> U256 {
    (0..n).fold(U256::ZERO, |s, _| s.overflowing_add(each).0)
}

fn dec(s: &str) -> U256 {
    U256::from_dec(s).unwrap_or(U256::ZERO)
}

pub fn gas(data: &str, me: &str, chain: u64, on: &[&Item], ch: &dyn Chains) -> Gas {
    let todo: Vec<&&Item> = on.iter().filter(|i| i.owes() && i.chain == chain).collect();
    let posts = todo.iter().filter(|i| matches!(i.state, State::Unsigned | State::Fees | State::Ready)).count() as u64;
    let revokes = todo.iter().map(|i| match i.state {
        State::Revoke => relist::superseded(data, me, &i.id).map_or(0, |v| v.len() as u64),
        _ => relist::versions(data, me, &i.id).map_or(0, |v| v.iter().any(|x| x.posted.is_some() && !x.revoked) as u64),
    }).sum::<u64>();
    let next = todo.iter().any(|i| matches!(i.state, State::Unsigned | State::Fees | State::Ready | State::Next));
    let mut g = Gas { chain, posts, revokes, next, need: "0".into(), have: "0".into(), enough: true, unread: None };
    if g.sends() == 0 {
        return g;
    }
    let w = match ch.wire(chain) {
        Ok(w) => w,
        Err(e) => {
            g.enough = false;
            g.unread = Some(e);
            return g;
        }
    };
    let (mut post, mut revoke) = (None, None);
    for i in &todo {
        let (p, r) = relist::estimate_calls(data, me, &i.id);
        post = post.or(p);
        revoke = revoke.or(r);
    }
    let rows: Vec<eravon_goods::next::Row> = (0..posts.max(1)).map(|k| eravon_goods::next::Row { from: format!("0x{:064x}", k), to: format!("0x{:064x}", k + 1), nonce: k + 2, tx: format!("0x{:064x}", k), hash: format!("0x{:064x}", k) }).collect();
    let next_call = if next { relist::next_call(chain, me, &rows, |_| Ok(format!("0x{}", "1b".repeat(65)))).ok().map(|(c, _)| c) } else { None };
    let cost = |call: Option<eravon_standard::call::Call>| -> Result<(U256, String), (String, String)> {
        match call {
            None => Ok((U256::ZERO, String::new())),
            Some(c) => crate::send::cost(&w, me, &c, "0", &crate::send::Opts::default()).map(|x| (dec(&x.need), x.balance)).map_err(|e| (e.name().to_string(), e.detail())),
        }
    };
    let got = (|| -> Result<(U256, String), (String, String)> {
        let (p, b1) = cost(if posts > 0 { post } else { None })?;
        let (r, b2) = cost(if revokes > 0 { revoke } else { None })?;
        let (n, b3) = cost(next_call)?;
        let have = [b1, b2, b3].into_iter().find(|b| !b.is_empty()).unwrap_or_else(|| "0".into());
        Ok((times(&p, posts).overflowing_add(&times(&r, revokes)).0.overflowing_add(&n).0, have))
    })();
    match got {
        Ok((need, have)) => {
            g.enough = need.cmp_u(&dec(&have)) != std::cmp::Ordering::Greater;
            g.need = need.to_dec();
            g.have = have;
        }
        Err(e) => {
            g.enough = false;
            g.unread = Some(e);
        }
    }
    g
}

#[derive(Clone, Debug)]
pub struct Done {
    pub id: String,
    pub chain: u64,
    pub got: Result<Moved, (String, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    pub link: Option<String>,
    pub next_tx: Option<String>,
    pub revoked: Vec<String>,
    pub held: Vec<String>,
    pub done: bool,
    pub vault: Option<Option<bool>>,
}

#[derive(Clone, Debug, Default)]
pub struct Report {
    pub done: Vec<Done>,
    pub gas: Vec<Gas>,
}

impl Report {
    pub fn vaults(&self) -> Vec<(u64, Option<bool>)> {
        self.done.iter().filter_map(|d| d.got.as_ref().ok().and_then(|m| m.vault).map(|held| (d.chain, held))).collect()
    }

    pub fn all_done(&self) -> bool {
        self.done.iter().all(|d| d.got.as_ref().is_ok_and(|m| m.done)) && self.gas.iter().all(|g| g.enough)
    }
}

pub struct Run<'a> {
    pub data: &'a str,
    pub me: &'a str,
    pub make: &'a dyn Fn(u64) -> Ctx<'a>,
    pub chains: &'a dyn Chains,
    pub fees_seen: &'a [String],
    pub held: &'a dyn Fn(&str) -> bool,
}

pub fn run(r: &Run<'_>, picked: &[&Item]) -> Report {
    let mut rep = Report::default();
    let mut chains: Vec<u64> = picked.iter().filter(|i| i.owes()).map(|i| i.chain).collect();
    chains.sort_unstable();
    chains.dedup();
    for chain in chains {
        let on: Vec<&Item> = picked.iter().copied().filter(|i| i.chain == chain && i.owes()).collect();
        let gas = gas(r.data, r.me, chain, &on, r.chains);
        let mut done: Vec<Done> = if gas.enough {
            on_chain(r, chain, &on)
        } else {
            let why = gas.unread.clone().unwrap_or_else(|| (E_RELIST_GAS.into(), format!("chain {chain}: {} sends need {} and the key holds {}", gas.sends(), gas.need, gas.have)));
            on.iter().map(|i| Done { id: i.id.clone(), chain, got: Err(why.clone()) }).collect()
        };
        rep.gas.push(gas);
        let posted = |d: &Done| d.got.as_ref().is_ok_and(|m| m.link.is_some());
        if done.iter().any(posted) && let Some(fund) = eravon_goods::fund::elsewhere(r.data, r.me) {
            let held = r.chains.wire(chain).ok().and_then(|w| eravon_goods::fund::registered(&w.t, &w.table, &w.logic, r.me, &fund));
            for m in done.iter_mut().filter(|d| posted(d)).filter_map(|d| d.got.as_mut().ok()) {
                m.vault = Some(held);
            }
        }
        let c = (r.make)(chain);
        for d in &done {
            let _ = relist::keep_fault(&c, &d.id, d.got.as_ref().err());
        }
        rep.done.extend(done);
    }
    rep
}

fn said(e: g1::Fault) -> (String, String) {
    e.said()
}

fn on_chain(r: &Run<'_>, chain: u64, on: &[&Item]) -> Vec<Done> {
    let c = (r.make)(chain);
    let w = match r.chains.ready().and_then(|()| r.chains.wire(chain)) {
        Ok(w) => w,
        Err(why) => return on.iter().map(|i| Done { id: i.id.clone(), chain, got: Err(why.clone()) }).collect(),
    };
    let mut send = Through { chains: r.chains, chain, w: &w, last: None };
    if on.iter().any(|i| i.state == State::Unsigned) {
        let _ = g1::sweep(&c);
    }
    let mut order: Vec<&Item> = on.to_vec();
    order.sort_by_key(|i| i.stage.as_ref().map_or(0, |(_, s)| *s));
    let mut got: Vec<(String, Result<Moved, (String, String)>)> = Vec::new();
    let mut broke: Vec<String> = Vec::new();
    for i in &order {
        if let Some((series, stage)) = &i.stage
            && *stage > 1
            && broke.contains(series)
        {
            got.push((i.id.clone(), Err((E_RELIST_PREV_STAGE.into(), format!("an earlier stage of {} did not go on the board", i.name)))));
            continue;
        }
        let step = post_one(r, &c, i, &mut send);
        if step.is_err()
            && let Some((series, _)) = &i.stage
        {
            broke.push(series.clone());
        }
        got.push((i.id.clone(), step));
    }
    let next = relist::post_next(&c, &mut send).map_err(said);
    for (id, step) in got.iter_mut() {
        let Ok(m) = step else { continue };
        let owes = relist::owed(r.data, r.me, chain).map(|o| o.iter().any(|(x, _)| x == id)).unwrap_or(true);
        match (&next, owes) {
            (Err(e), true) => {
                *step = Err(e.clone());
                continue;
            }
            (_, true) => continue,
            (Ok(Some(tx)), _) => m.next_tx = Some(tx.clone()),
            _ => {}
        }
        for v in relist::superseded(r.data, r.me, id).unwrap_or_default() {
            if (r.held)(&v.terms_hash) {
                m.held.push(v.terms_hash.clone());
                continue;
            }
            match g1::revoke_version(&c, id, &v.tid, &mut send) {
                Ok(tx) => m.revoked.push(tx.unwrap_or_else(|| "chain".into())),
                Err(e) => {
                    *step = Err(said(e));
                    break;
                }
            }
        }
        if let Ok(m) = step {
            m.done = m.held.is_empty();
            if m.done {
                let _ = relist::mark_done(&c, id);
            }
        }
    }
    got.into_iter().map(|(id, got)| Done { id, chain, got }).collect()
}

fn post_one(r: &Run<'_>, c: &Ctx<'_>, i: &Item, send: &mut dyn g1::Sender) -> Result<Moved, (String, String)> {
    let now = g1::list(r.data, r.me, "").ok().and_then(|rows| rows.into_iter().find(|x| x.id == i.id)).ok_or_else(|| (E_RELIST_NONE.to_string(), i.id.clone()))?;
    if now.pending.iter().any(|p| p == g1::FEES_DUE) {
        let fresh = items(r.data, r.me).ok().and_then(|all| all.into_iter().find(|x| x.id == i.id));
        if !fresh.is_some_and(|x| r.fees_seen.contains(&fee_line(&x))) {
            return Err((E_RELIST_FEES_UNSEEN.into(), format!("{}: the fees to sign are not the ones shown", i.name)));
        }
        g1::confirm_fees(c, &i.id).map_err(said)?;
    }
    let now = g1::list(r.data, r.me, "").ok().and_then(|rows| rows.into_iter().find(|x| x.id == i.id)).ok_or_else(|| (E_RELIST_NONE.to_string(), i.id.clone()))?;
    let mut m = Moved::default();
    if now.pending.iter().any(|p| p == g1::POST) {
        let p = g1::post(c, &i.id, send).map_err(said)?;
        m.link = Some(p.link);
    } else if now.pending.iter().any(|p| p != g1::POST) {
        let (n, d) = (now.pending.join(","), String::new());
        return Err((if n.is_empty() { E_RELIST_NONE.to_string() } else { n }, d));
    }
    relist::after_post(c, &i.id).map_err(said)?;
    Ok(m)
}

pub fn auto_picked(items: &[Item]) -> Vec<&Item> {
    items.iter().filter(|i| i.auto && i.owes() && !i.fees_moved()).collect()
}


pub fn clear_of_orders<'a>(data: &str, me: &str, picked: Vec<&'a Item>) -> Vec<&'a Item> {
    let mut busy: std::collections::BTreeMap<u64, bool> = std::collections::BTreeMap::new();
    picked.into_iter().filter(|i| !*busy.entry(i.chain).or_insert_with(|| !crate::send::ours_in_flight(data, me, i.chain).is_empty())).collect()
}

pub fn held_by_orders<'a>(data: &'a str, me: &'a str) -> impl Fn(&str) -> bool + 'a {
    move |h: &str| eravon_watch::limit::held_on(data, me, h)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Moves {
    pub reason: String,
    pub auto: Vec<String>,
    pub manual: Vec<String>,
}

impl Moves {
    pub fn out(&self) -> eravon_literals::json::Out {
        use eravon_literals::json::Out;
        let ids = |v: &[String]| Out::A(v.iter().map(|x| Out::S(x.clone())).collect());
        Out::O(vec![("auto", ids(&self.auto)), ("manual", ids(&self.manual)), ("products", Out::N((self.auto.len() + self.manual.len()) as u64)), ("reason", Out::S(self.reason.clone()))])
    }
}

pub fn moved_by(data: &str, me: &str, reason: eravon_goods::resign::Reason, now: u64) -> Moves {
    let mut m = Moves { reason: reason.word().to_string(), ..Moves::default() };
    let Ok(rows) = g1::list(data, me, "") else { return m };
    for r in rows.iter().filter(|r| g1::row_on_sale(r)) {
        let Ok(Some(bytes)) = g1::terms_of(data, me, &r.id) else { continue };
        if !eravon_goods::resign::due(data, me, &bytes, now, None).contains(&reason) {
            continue;
        }
        if eravon_goods::opening::auto_relist_for(data, me, &r.id) {
            m.auto.push(r.id.clone());
        } else {
            m.manual.push(r.id.clone());
        }
    }
    m
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub reason: String,
    pub cand: Option<String>,
    pub waiting: usize,
    pub done: usize,
    pub at: u64,
}

pub fn lines(items: &[Item]) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    for i in items {
        let mut keys: Vec<(String, Option<String>)> = Vec::new();
        for r in &i.reasons {
            let k = match r.split_once(':') {
                Some((w, a)) => (w.to_string(), Some(tail(a))),
                None => (r.clone(), None),
            };
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        for (reason, cand) in keys {
            let slot = match out.iter_mut().position(|l| l.reason == reason && l.cand == cand) {
                Some(p) => &mut out[p],
                None => {
                    out.push(Line { reason, cand, waiting: 0, done: 0, at: 0 });
                    out.last_mut().expect("just pushed")
                }
            };
            if i.state == State::Done {
                slot.done += 1;
                slot.at = slot.at.max(i.done_at.unwrap_or(0));
            } else {
                slot.waiting += 1;
            }
        }
    }
    out.sort_by(|a, b| REASONS.iter().position(|r| *r == a.reason).cmp(&REASONS.iter().position(|r| *r == b.reason)).then(a.cand.cmp(&b.cand)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, reasons: &[&str], state: State) -> Item {
        Item { id: id.into(), chain: 10, group: id.into(), name: id.into(), version: 2, reasons: reasons.iter().map(|x| x.to_string()).collect(), state, fees_old: Vec::new(), fees_new: Vec::new(), auto: true, stage: None, done_at: (state == State::Done).then_some(7), fault: None }
    }
    #[test]
    fn only_the_fees_a_page_showed_are_the_ones_seen_and_a_product_changed_in_content_is_never_owed() {
        let shown = fees_shown(&[&item("b", &["candidate"], State::Fees), &item("a", &["candidate"], State::Ready), &item("c", &["fund"], State::Fees)]);
        assert_eq!(shown, vec!["b|".to_string(), "c|".to_string()], "victim: a seller whose one press signed fees the page never showed: only fees shown count as seen");
        assert!(!shown.contains(&fee_line(&item("d", &["candidate"], State::Fees))), "a product whose fees came in after the page was read is not among the seen");
        assert!(!item("e", &["payout"], State::Changed).owes(), "victim: a seller whose edited product was posted for him: a product whose content changed is not relisted");
        assert!(auto_picked(&[item("e", &["payout"], State::Changed)]).is_empty());
        assert!(!item("k", &["candidate"], State::Rekeyed).owes() && auto_picked(&[item("k", &["candidate"], State::Rekeyed)]).is_empty(), "victim: a seller whose key changed: a product signed by the former key is published again by hand, not relisted");
    }


    #[test]
    fn one_line_per_reason_and_per_candidate_with_the_products_it_names() {
        let all = vec![
            item("a", &["candidate:0xj1", "expiry"], State::Ready),
            item("b", &["candidate:galeed:guild:10:0xJ1"], State::Done),
            item("c", &["payout"], State::Fees),
            item("d", &["candidate:0xj2"], State::Ready),
        ];
        let l = lines(&all);
        let at = |reason: &str, cand: Option<&str>| l.iter().find(|x| x.reason == reason && x.cand.as_deref() == cand).map(|x| (x.waiting, x.done));
        assert_eq!(at("candidate", Some("0xj1")), Some((1, 1)), "victim: a seller shown one line per product instead of one per judge");
        assert_eq!(at("candidate", Some("0xj2")), Some((1, 0)));
        assert_eq!(at("expiry", None), Some((1, 0)));
        assert_eq!(at("payout", None), Some((1, 0)));
        assert_eq!(l.first().map(|x| x.reason.as_str()), Some("candidate"));
    }

    #[test]
    fn an_update_goes_by_itself_only_where_the_seller_saw_the_fees_and_left_the_switch_on() {
        let mut off = item("off", &["expiry"], State::Ready);
        off.auto = false;
        let all = vec![item("on", &["expiry"], State::Ready), off, item("fees", &["candidate:0xj"], State::Fees), item("co", &["payout"], State::Company), item("done", &["fund"], State::Done)];
        let picked: Vec<&str> = auto_picked(&all).iter().map(|i| i.id.as_str()).collect();
        assert_eq!(picked, vec!["on"], "victim: a seller whose wallet pays for fees never shown, or for a product set to wait");
        let f = Filter { candidate: Some("0xJ".into()), ..Filter::default() };
        assert!(f.takes(&all[2]) && !f.takes(&all[0]));
        assert!(Filter { reason: Some("expiry".into()), ..Filter::default() }.takes(&all[0]));
        assert_ne!(fees_digest(&[&all[2]]), fees_digest(&[&all[0]]), "the digest names the fees to be signed");
    }
}
