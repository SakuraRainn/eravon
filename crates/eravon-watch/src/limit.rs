use eravon_goods::goods::limit::{self, Limit};

use crate::order::{self, Order, State};
use crate::send::{PENDING_DEPLOY, PENDING_INIT};
use crate::{Why, why};

pub const LIMIT_FULL: &str = "E_ORDERS_LIMIT_FULL";
pub const LIMIT_FULL_SAYS: &str = "该商品的下单次数已满";
pub const E_LIMIT_LEFT: &str = "E_GOODS_ORDERS_LEFT";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    pub opened: u64,
    pub flying: u64,
}

impl Tally {
    pub fn taken(&self) -> u64 {
        self.opened + self.flying
    }
}

pub fn terms_of(data: &str, me: &str, o: &Order) -> Option<String> {
    let b = order::part(data, me, &o.id, &order::part_receipt()).ok()?;
    eravon_link::receipt::receipt(&b).ok().map(|r| limit::bare(&r.terms_hash))
}

fn flying(o: &Order) -> bool {
    o.state.open() && o.pending().is_some_and(|(what, _)| what == PENDING_DEPLOY || what == PENDING_INIT)
}

pub fn tally_of(rows: &[(Order, Option<String>)], docs: &[String]) -> Tally {
    let mut t = Tally::default();
    for (o, doc) in rows {
        if !doc.as_ref().is_some_and(|h| docs.contains(h)) {
            continue;
        }
        if o.state == State::Deployed {
            t.opened += 1;
        } else if flying(o) {
            t.flying += 1;
        }
    }
    t
}

pub fn tally(data: &str, me: &str, l: &Limit) -> Tally {
    let rows: Vec<(Order, Option<String>)> = order::all(data, me).unwrap_or_default().into_iter().filter(|o| o.state == State::Deployed || flying(o)).map(|o| {
        let doc = terms_of(data, me, &o);
        (o, doc)
    }).collect();
    tally_of(&rows, &l.ever)
}

pub fn holds(o: &Order) -> bool {
    flying(o) || matches!(o.state, State::Ready | State::PendingConsent | State::PriceStale | State::DepositShort | State::Blocked | State::AwaitPrev)
}

pub fn held_on(data: &str, me: &str, terms_hash: &str) -> bool {
    let want = limit::bare(terms_hash);
    order::all(data, me).unwrap_or_default().iter().filter(|o| holds(o)).any(|o| terms_of(data, me, o).is_some_and(|h| h == want))
}

pub fn in_turn(all: &mut [Order]) {
    all.sort_by(|a, b| (a.open_by, &a.id).cmp(&(b.open_by, &b.id)));
}

pub fn due_of(t: Tally, cap: u64, revocable: bool) -> bool {
    t.flying == 0 && t.opened >= cap && revocable
}

fn sold(data: &str, me: &str, id: Option<&str>) -> Option<Limit> {
    id.and_then(|i| limit::item(data, me, i).ok().flatten()).filter(Limit::published)
}

pub fn full(data: &str, me: &str, terms_hash: &str) -> bool {
    limit::of_terms(data, me, terms_hash).is_some_and(|l| tally(data, me, &l).taken() >= l.cap)
}


pub fn due(data: &str, me: &str, l: &Limit) -> bool {
    due_of(tally(data, me, l), l.cap, !l.revocable().is_empty())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub chain: u64,
    pub id: String,
    pub version: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taken {
    pub chain: u64,
    pub id: String,
    pub tx: String,
}

pub trait Senders {
    fn ready(&mut self) -> bool;
    fn route(&self, chain: u64) -> eravon_goods::company::Route;
    fn on(&mut self, chain: u64, go: &mut dyn FnMut(&mut dyn eravon_goods::goods::Sender));
}

pub fn plan(all: &[Limit], due: &dyn Fn(&Limit) -> bool) -> Vec<Step> {
    let mut out = Vec::new();
    for l in all.iter().filter(|l| due(l)) {
        for p in l.revocable() {
            if !p.revoked {
                out.push(Step { chain: p.chain, id: p.id.clone(), version: None });
            }
            out.extend(p.stale.iter().map(|t| Step { chain: p.chain, id: p.id.clone(), version: Some(t.clone()) }));
        }
    }
    out
}

pub fn round(data: &str, writer: &str, me: &str, now: u64, s: &mut dyn Senders) -> Vec<Taken> {
    round_all(data, writer, me, now, s).0
}

pub fn round_all(data: &str, writer: &str, me: &str, now: u64, s: &mut dyn Senders) -> (Vec<Taken>, Vec<Missed>) {
    let Ok(all) = limit::groups(data, me) else { return (Vec::new(), Vec::new()) };
    take_all(data, writer, me, now, &plan(&all, &|l| due(data, me, l)), s)
}

pub fn take(data: &str, writer: &str, me: &str, now: u64, steps: &[Step], s: &mut dyn Senders) -> Vec<Taken> {
    take_all(data, writer, me, now, steps, s).0
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Missed {
    pub chain: u64,
    pub id: String,
    pub name: String,
    pub detail: String,
}

pub fn take_all(data: &str, writer: &str, me: &str, now: u64, steps: &[Step], s: &mut dyn Senders) -> (Vec<Taken>, Vec<Missed>) {
    let mut missed = Vec::new();
    if steps.is_empty() || !s.ready() {
        return (Vec::new(), missed);
    }
    let signer = eravon_goods::sign::Signer::locked();
    let mut chains: Vec<u64> = steps.iter().map(|x| x.chain).collect();
    chains.sort_unstable();
    chains.dedup();
    let mut out = Vec::new();
    for chain in chains {
        let c = eravon_goods::goods::Ctx { data, writer, now, me, registries: &[], signer: &signer, route: s.route(chain), chain, mark: None };
        s.on(chain, &mut |snd| {
            for st in steps.iter().filter(|x| x.chain == chain) {
                let got = match &st.version {
                    None => eravon_goods::goods::revoke(&c, &st.id, snd).map(Some),
                    Some(t) => eravon_goods::goods::revoke_version(&c, &st.id, t, snd),
                };
                match got {
                    Ok(Some(tx)) => out.push(Taken { chain, id: st.id.clone(), tx }),
                    Ok(None) => {}
                    Err(e) => {
                        let (name, detail) = e.said();
                        missed.push(Missed { chain, id: st.id.clone(), name, detail });
                    }
                }
            }
        });
    }
    (out, missed)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    Cap(u64),
    Left(u64),
    Revoked,
}

impl Left {
    pub fn n(self) -> u64 {
        match self {
            Left::Cap(n) | Left::Left(n) => n,
            Left::Revoked => 0,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Left::Cap(_) => "cap",
            Left::Left(_) => "left",
            Left::Revoked => "revoked",
        }
    }
}

pub fn shown_of(cap: u64, sold: Option<(u64, bool)>) -> Left {
    match sold {
        Some((_, true)) => Left::Revoked,
        Some((taken, false)) => Left::Left(cap.saturating_sub(taken)),
        None => Left::Cap(cap),
    }
}

pub fn editing_of(cap: u64, taken: Option<u64>) -> Left {
    shown_of(cap, taken.map(|t| (t, false)))
}

pub fn publish_of(cap: u64, taken: Option<u64>) -> Result<(), Why> {
    match taken {
        Some(t) if cap <= t => Err(why(E_LIMIT_LEFT, "剩余下单次数是 0")),
        _ => Ok(()),
    }
}

fn taken_of(data: &str, me: &str, id: Option<&str>) -> Option<(u64, bool)> {
    sold(data, me, id).map(|l| (tally(data, me, &l).taken(), l.revoked()))
}

pub fn shown(data: &str, me: &str, id: Option<&str>, d: &eravon_goods::draft::Draft) -> Option<Left> {
    eravon_goods::opening::cap_of(d)?;
    Some(shown_of(d.cap(), taken_of(data, me, id)))
}

pub fn left_of(data: &str, me: &str, id: &str) -> Option<Left> {
    eravon_goods::goods::load(data, me, id).ok().and_then(|d| shown(data, me, Some(id), &d))
}

pub fn editing(data: &str, me: &str, id: Option<&str>, d: &eravon_goods::draft::Draft) -> Option<Left> {
    eravon_goods::opening::cap_of(d)?;
    Some(editing_of(d.cap(), taken_of(data, me, id).map(|(t, _)| t)))
}

pub fn cap_after(taken: Option<u64>, entered: &str) -> Result<u64, Why> {
    let Some(n) = eravon_goods::draft::orders_count(entered) else {
        return Err(why(E_LIMIT_LEFT, "下单次数要是正整数"));
    };
    match taken {
        None => Ok(n),
        Some(t) => t.checked_add(n).filter(|c| *c <= eravon_goods::draft::MAX_ORDERS_TOP).ok_or_else(|| why(E_LIMIT_LEFT, "剩余下单次数太大")),
    }
}

pub fn set(data: &str, writer: &str, me: &str, now: u64, id: Option<&str>, entered: &str) -> Result<u64, Why> {
    let cap = cap_after(taken_of(data, me, id).map(|(t, _)| t), entered)?;
    if let Some(i) = id.filter(|i| eravon_goods::goods::on_disk(data, me, i)) {
        limit::set_cap(data, writer, me, now, i, cap).map_err(|e| why(e.name(), e.detail()))?;
    }
    Ok(cap)
}

pub fn page_of(on: bool, revoked: bool) -> Result<(), Why> {
    if !on {
        return Err(why(E_LIMIT_LEFT, "这件商品没开「商品限制下单次数」"));
    }
    if revoked {
        return Err(why(E_LIMIT_LEFT, "这件商品已下架"));
    }
    Ok(())
}

pub fn set_on_page(data: &str, writer: &str, me: &str, now: u64, id: &str, entered: &str) -> Result<u64, Why> {
    let d = eravon_goods::goods::load(data, me, id).map_err(|e| why(e.name(), e.detail()))?;
    page_of(eravon_goods::opening::cap_of(&d).is_some(), sold(data, me, Some(id)).is_some_and(|l| l.revoked()))?;
    set(data, writer, me, now, Some(id), entered)
}

pub fn turned_on(data: &str, writer: &str, me: &str, now: u64, id: Option<&str>) -> Result<Option<u64>, Why> {
    match sold(data, me, id) {
        Some(l) if !l.on() => set(data, writer, me, now, id, "1").map(Some),
        _ => Ok(None),
    }
}

pub fn publishable(data: &str, me: &str, id: Option<&str>, d: &eravon_goods::draft::Draft) -> Result<(), Why> {
    if eravon_goods::opening::cap_of(d).is_none() {
        return Ok(());
    }
    publish_of(d.cap(), taken_of(data, me, id).map(|(t, _)| t))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::order::Broadcast;

    fn order(id: &str, state: State, open_by: u64) -> Order {
        Order {
            id: id.into(),
            case_id: String::new(),
            instance: String::new(),
            buyer_key: String::new(),
            buyer_payout: String::new(),
            verdict: String::new(),
            token: String::new(),
            need: String::new(),
            open_by,
            candidate: 0,
            expiry: 0,
            state,
            balance: String::new(),
            gap: String::new(),
            note: String::new(),
            notice: String::new(),
            notice_at: 0,
            deploy_tx: String::new(),
            expire_tx: String::new(),
            source: String::new(),
            opened: 0,
            extra: Vec::new(),
        }
    }

    fn sent(mut o: Order, what: &str) -> Order {
        o.set_pending(what, "0xab", &Broadcast { nonce: 1, max_fee: "3".into(), priority_fee: "1".into(), gas_limit: 21_000 });
        o
    }

    #[test]
    fn only_an_order_paid_and_not_yet_opened_holds_an_old_version_up() {
        assert!(!holds(&order("a", State::Awaiting, 9)), "victim: a seller whose old payout address keeps taking money while an unpaid order sits on the old version");
        assert!(!holds(&order("b", State::Short, 9)), "an order short of the amount cannot open and holds nothing");
        for s in [State::Ready, State::PendingConsent, State::PriceStale, State::DepositShort, State::Blocked, State::AwaitPrev] {
            assert!(holds(&order("c", s, 9)), "{s:?}: paid and waiting to open: the old version stays until it opens");
        }
        assert!(holds(&sent(order("d", State::Ready, 9), PENDING_DEPLOY)), "an open in flight holds");
        assert!(!holds(&order("e", State::Deployed, 9)) && !holds(&order("f", State::Expired, 9)));
    }

    fn on(o: Order, doc: &str) -> (Order, Option<String>) {
        (o, Some(doc.to_string()))
    }

    #[test]
    fn opened_and_opening_orders_of_every_document_of_the_item_are_what_count() {
        let docs = vec!["aa".to_string(), "bb".to_string()];
        let rows = vec![
            on(order("o1", State::Deployed, 1), "aa"),
            on(order("o2", State::Deployed, 2), "bb"),
            on(sent(order("o3", State::Ready, 3), PENDING_INIT), "aa"),
            on(sent(order("o4", State::Ready, 4), PENDING_DEPLOY), "bb"),
            on(sent(order("o5", State::Revoked, 5), PENDING_DEPLOY), "aa"),
            on(order("o6", State::Ready, 6), "aa"),
            on(order("o7", State::Deployed, 7), "cc"),
            (order("o8", State::Deployed, 8), None),
        ];
        let t = tally_of(&rows, &docs);
        assert_eq!(t, Tally { opened: 2, flying: 2 }, "victim: a seller of a two-chain item opened past the cap because each chain counted alone");
        assert_eq!(t.taken(), 4);
        assert_eq!(tally_of(&rows, &["aa".to_string()]), Tally { opened: 1, flying: 1 }, "an expiry deploy on a revoked order is no open; a document not of this item does not count");
    }

    #[test]
    fn the_take_down_waits_for_opens_in_flight_and_for_the_cap_to_be_met() {
        assert!(!due_of(Tally { opened: 0, flying: 0 }, 1, true), "cap 1, nothing opened yet");
        assert!(!due_of(Tally { opened: 0, flying: 1 }, 1, true), "victim: a buyer whose open is still in flight when the document is revoked, refunded instead of opened");
        assert!(due_of(Tally { opened: 1, flying: 0 }, 1, true), "cap 1: the first open landed");
        assert!(!due_of(Tally { opened: 1, flying: 1 }, 2, true));
        assert!(due_of(Tally { opened: 2, flying: 0 }, 2, true), "cap 2: two landed");
        assert!(due_of(Tally { opened: 3, flying: 0 }, 2, true), "the cap lowered below what is opened: taken down on the next round");
        assert!(!due_of(Tally { opened: 2, flying: 0 }, 3, true), "the cap raised before the take-down was sent: no take-down");
        assert!(!due_of(Tally { opened: 2, flying: 0 }, 2, false), "every chain already revoked: nothing to send");
    }

    #[test]
    fn orders_are_opened_in_the_order_they_came() {
        let mut all = vec![order("b", State::Ready, 20), order("c", State::Ready, 10), order("a", State::Ready, 20)];
        in_turn(&mut all);
        let ids: Vec<&str> = all.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(ids, ["c", "a", "b"], "victim: a buyer who paid first left unopened while a later one took the last order");
    }

    #[test]
    fn a_new_number_left_sets_the_cap_to_what_is_taken_plus_it_and_refuses_what_is_no_count() {
        assert_eq!(cap_after(None, "1"), Ok(1), "an unpublished item: the cell is the cap");
        assert_eq!(cap_after(Some(3), "2"), Ok(5), "victim: a seller who typed 2 left and saw 2 more taken than meant");
        assert_eq!(cap_after(Some(3), "10"), Ok(13), "raised above the first cap");
        assert_eq!(cap_after(Some(0), "1"), Ok(1));
        for bad in ["0", "", " ", "abc", "-1", "1.5", "9223372036854775808"] {
            assert_eq!(cap_after(Some(1), bad).map_err(|e| e.0), Err(E_LIMIT_LEFT.to_string()), "{bad:?}");
            assert_eq!(cap_after(None, bad).map_err(|e| e.0), Err(E_LIMIT_LEFT.to_string()), "{bad:?}");
        }
        assert_eq!(cap_after(Some(1), "9223372036854775807").map_err(|e| e.0), Err(E_LIMIT_LEFT.to_string()), "over the top once the taken are added");
        assert_eq!(cap_after(None, "9223372036854775807"), Ok(9_223_372_036_854_775_807));
    }

    fn item_docs() -> Vec<String> {
        vec!["v1".to_string(), "v2".to_string()]
    }

    #[test]
    fn a_new_version_keeps_what_is_opened_and_what_is_left() {
        let rows = vec![on(order("o1", State::Deployed, 1), "v1")];
        let t = tally_of(&rows, &item_docs()).taken();
        assert_eq!(t, 1, "victim: a seller whose item sold past the cap after a reworded new version reset the count");
        assert_eq!(editing_of(3, Some(t)), Left::Left(2), "the left before the new version");
        assert_eq!(shown_of(3, Some((t, false))), Left::Left(2), "the cap is untouched by publishing, so the left is the same on the new version");
    }

    #[test]
    fn orders_on_a_link_of_an_older_version_count_and_meet_the_cap() {
        let rows = vec![on(order("o1", State::Deployed, 1), "v1"), on(sent(order("o2", State::Ready, 2), PENDING_DEPLOY), "v1"), on(order("o3", State::Deployed, 3), "v2")];
        let t = tally_of(&rows, &item_docs());
        assert_eq!(t, Tally { opened: 2, flying: 1 }, "victim: a buyer let into a case on an old link after the cap was reached");
        assert!(t.taken() >= 2, "cap 2 is full: the next order on any version is not opened");
        assert!(due_of(Tally { opened: 2, flying: 0 }, 2, true), "two landed across versions: taken down");
        assert_eq!(shown_of(2, Some((t.taken(), false))), Left::Left(0));
    }

    #[test]
    fn a_taken_down_item_takes_a_new_number_left_and_publishes_with_it() {
        let taken = 2;
        assert_eq!(shown_of(2, Some((taken, true))), Left::Revoked, "the product page keeps 0 while the take-down stands");
        let cap = cap_after(Some(taken), "5").expect("a new number left");
        assert_eq!(cap, 7);
        assert_eq!(editing_of(cap, Some(taken)), Left::Left(5), "victim: a seller who typed 5 for a new run and saw it eaten by the orders already opened");
        assert_eq!(publish_of(cap, Some(taken)), Ok(()));
    }

    #[test]
    fn a_taken_down_item_with_nothing_left_is_refused_publishing_by_name() {
        let taken = 2;
        assert_eq!(editing_of(2, Some(taken)), Left::Left(0), "the cell shows 0 and is marked");
        assert_eq!(eravon_goods::draft::orders_count("0"), None, "0 is no count: the cell is red");
        assert_eq!(publish_of(2, Some(taken)).map_err(|e| e.0), Err(E_LIMIT_LEFT.to_string()), "victim: a seller whose new version is taken down the moment it is out");
        assert_eq!(publish_of(1, None), Ok(()), "an item never published has nothing opened");
    }

    #[test]
    fn turning_the_limit_on_for_an_item_already_sold_leaves_one() {
        let cap = cap_after(Some(3), "1").expect("one left");
        assert_eq!(editing_of(cap, Some(3)), Left::Left(1), "victim: a seller who turns the limit on and sees 0 because the old orders count");
        assert_eq!(editing_of(1, None), Left::Cap(1), "an item never published shows the cap");
    }

    #[test]
    fn the_left_shown_is_one_number_whatever_its_state() {
        assert_eq!((Left::Cap(1).n(), Left::Left(3).n(), Left::Revoked.n()), (1, 3, 0));
        assert_eq!((Left::Cap(1).word(), Left::Left(3).word(), Left::Revoked.word()), ("cap", "left", "revoked"), "victim: a script reading ordersLeft from the command line and the door alike; one word per state");
    }

    fn piece(id: &str, chain: u64, revoked: bool, company: bool, stale: &[&str]) -> eravon_goods::goods::limit::Piece {
        eravon_goods::goods::limit::Piece { id: id.into(), chain, published: true, revoked, company, stale: stale.iter().map(|s| s.to_string()).collect() }
    }

    fn full(pieces: Vec<eravon_goods::goods::limit::Piece>) -> Limit {
        Limit { group: "g1".into(), cap: 1, pieces, ever: Vec::new() }
    }

    fn step(chain: u64, id: &str, version: Option<&str>) -> Step {
        Step { chain, id: id.into(), version: version.map(str::to_string) }
    }

    #[test]
    fn a_full_item_is_taken_down_on_every_chain_and_every_version_not_yet_marked() {
        let all = [full(vec![piece("p1", 1, false, false, &["terms-p1-v1"]), piece("p2", 2, true, false, &["terms-p2-v1"]), piece("p3", 3, true, false, &[])])];
        assert_eq!(
            plan(&all, &|_| true),
            [step(1, "p1", None), step(1, "p1", Some("terms-p1-v1")), step(2, "p2", Some("terms-p2-v1"))],
            "victim: a buyer paying on a link of an older version, or on the other chain, after the item filled from the command line"
        );
        assert_eq!(plan(&all, &|_| false), Vec::<Step>::new(), "not full: nothing is sent");
    }

    #[test]
    fn a_take_down_that_did_not_land_is_sent_again_on_the_next_round_and_only_it() {
        let before = [full(vec![piece("p1", 1, false, false, &["terms-p1-v1", "terms-p1-v2"])])];
        assert_eq!(plan(&before, &|_| true).len(), 3);
        let after = [full(vec![piece("p1", 1, true, false, &["terms-p1-v1"])])];
        assert_eq!(plan(&after, &|_| true), [step(1, "p1", Some("terms-p1-v1"))], "victim: a seller whose one failed take-down was never sent again, or whose landed ones were sent twice");
    }

    #[test]
    fn a_company_item_is_not_taken_down_by_itself() {
        let all = [full(vec![piece("c1", 1, false, true, &["terms-c1-v1"])])];
        assert_eq!(plan(&all, &|_| true), Vec::<Step>::new(), "victim: a company whose product was revoked without its members' signatures");
    }

    struct Counted {
        ready: bool,
        asked: Vec<u64>,
    }

    impl Senders for Counted {
        fn ready(&mut self) -> bool {
            self.ready
        }

        fn route(&self, _chain: u64) -> eravon_goods::company::Route {
            Err(("E_TEST".into(), String::new()))
        }

        fn on(&mut self, chain: u64, _go: &mut dyn FnMut(&mut dyn eravon_goods::goods::Sender)) {
            self.asked.push(chain);
        }
    }

    #[test]
    fn nothing_is_sent_while_the_key_cannot_be_used() {
        let steps = [step(2, "p2", None), step(1, "p1", None), step(1, "p1", Some("terms-p1-v1"))];
        let mut locked = Counted { ready: false, asked: Vec::new() };
        assert_eq!(take("", "t", "0x1", 0, &steps, &mut locked), Vec::<Taken>::new(), "victim: a seller whose locked home or unasked --send took products down");
        assert_eq!(locked.asked, Vec::<u64>::new());
        let mut open = Counted { ready: true, asked: Vec::new() };
        let _ = take("", "t", "0x1", 0, &steps, &mut open);
        assert_eq!(open.asked, [1, 2], "each chain is reached once in a round");
        let mut idle = Counted { ready: true, asked: Vec::new() };
        assert_eq!(take("", "t", "0x1", 0, &[], &mut idle), Vec::<Taken>::new());
        assert_eq!(idle.asked, Vec::<u64>::new(), "nothing due: the key is not even asked for");
    }

    #[test]
    fn a_new_number_left_is_refused_by_name_where_it_could_not_take_effect() {
        assert_eq!(page_of(true, false), Ok(()));
        assert_eq!(page_of(false, false).map_err(|e| e.0), Err(E_LIMIT_LEFT.to_string()), "victim: a seller told the number was set on a product with the limit off, where it counts nothing");
        assert_eq!(page_of(true, true).map_err(|e| e.0), Err(E_LIMIT_LEFT.to_string()), "a product taken down takes a new number only with a new version");
    }
}
