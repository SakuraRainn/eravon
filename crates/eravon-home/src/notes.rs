use eravon_orders::status::Word;
use eravon_orders::table::{self, Table};
use eravon_store::record::Kind as K;
use eravon_store::seam::Box_;
use eravon_watch::order::State;

use crate::{Why, Wire, why};
use eravon_vault::lang::{fill1, fill2, filln, t, Key};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Deposit,
    Deliver,
    Disputed,
    Redraw,
    Arrived,
    Stale,
    Todo,
    Link,
    Relist,
    Pay,
    Deploy,
    Confirm,
    Expire,
    Owed,
    Offer,
    Unread,
    Identity,
    Claim,
    Overdue,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Deposit => "deposit",
            Kind::Deliver => "deliver",
            Kind::Disputed => "disputed",
            Kind::Redraw => "redraw",
            Kind::Arrived => "arrived",
            Kind::Stale => "stale",
            Kind::Todo => "todo",
            Kind::Link => "link",
            Kind::Relist => "relist",
            Kind::Pay => "pay",
            Kind::Deploy => "deploy",
            Kind::Confirm => "confirm",
            Kind::Expire => "expire",
            Kind::Owed => "owed",
            Kind::Offer => "offer",
            Kind::Unread => "unread",
            Kind::Identity => "identity",
            Kind::Claim => "claim",
            Kind::Overdue => "overdue",
        }
    }

    pub fn keeps(self) -> bool {
        KEEPING.contains(&self)
    }
}

const KEEPING: [Kind; 2] = [Kind::Identity, Kind::Claim];

pub const E_NOTE_KEEPS: &str = "E_NOTE_KEEPS";

pub fn keeps_key(key: &str) -> bool {
    KEEPING.iter().any(|k| key.starts_with(k.word()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub kind: Kind,
    pub chain: u64,
    pub key: String,
    pub subject: String,
    pub instance: String,
    pub say: String,
    pub deadline: u64,
    pub items: Vec<(String, String)>,
    pub act: bool,
    pub ring_at: Option<u64>,
    pub flow: String,
}

impl Note {
    pub fn waiting(self) -> Note {
        Note { act: false, ..self }
    }
}

pub fn listed(v: Vec<Note>) -> Vec<Note> {
    v.into_iter().filter(|n| n.act).collect()
}

pub const RELIST: &str = "relist";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Goods {
    pub id: String,
    pub name: String,
    pub why: String,
    pub expiry: u64,
}

fn key(kind: Kind, subject: &str, deadline: u64, chain: u64) -> String {
    if chain == eravon_literals::constants::NETWORK_MAINNET.chain_id || chain == 0 {
        format!("{}-{}-{deadline}", kind.word(), subject.to_ascii_lowercase())
    } else {
        format!("{}-{chain}-{}-{deadline}", kind.word(), subject.to_ascii_lowercase())
    }
}

fn stale_said(name: &str, o: &eravon_watch::order::Order) -> String {
    use eravon_watch::poll::Facts;
    let Some(f) = o.extra(eravon_watch::order::STALE_FACTS).and_then(Facts::read) else { return format!("{name} {}", o.notice) };
    let why = match &f {
        Facts::Round { answer, updated_at, max_stale, .. } => {
            let age = o.notice_at.saturating_sub(*updated_at).to_string();
            filln(Key::HomeStaleRound, &[answer, &eravon_orders::when::short(*updated_at), &age, &max_stale.to_string()])
        }
        Facts::Shape { .. } => t(Key::HomeStaleShape).to_string(),
    };
    filln(Key::HomeNoteStale, &[name, f.feed(), &why])
}

pub fn note(kind: Kind, subject: &str, instance: &str, say: String, deadline: u64) -> Note {
    note_on(0, kind, subject, instance, say, deadline)
}

pub fn note_on(chain: u64, kind: Kind, subject: &str, instance: &str, say: String, deadline: u64) -> Note {
    let ring_at = (deadline != 0).then(|| deadline.saturating_sub(LEAD));
    Note { kind, chain, key: key(kind, if instance.is_empty() { subject } else { instance }, deadline, chain), subject: subject.to_string(), instance: instance.to_string(), say, deadline, items: Vec::new(), act: true, ring_at, flow: String::new() }
}

pub fn claim_key(flow: &str, step: &str) -> String {
    if step == eravon_literals::constants::FLOW_STEP_CLAIM {
        key(Kind::Claim, flow, 0, 0)
    } else {
        format!("{}-{}-{}-0", Kind::Claim.word(), flow.to_ascii_lowercase(), step.to_ascii_lowercase())
    }
}

pub struct Due {
    pub flow: String,
    pub step: String,
    pub say: String,
}

pub fn claims(due: Vec<Due>) -> Vec<Note> {
    due.into_iter()
        .map(|d| {
            let k = claim_key(&d.flow, &d.step);
            Note { ring_at: Some(0), flow: d.flow.clone(), key: k, ..note_on(0, Kind::Claim, &d.flow, "", d.say, 0) }
        })
        .collect()
}

pub fn todos(data: &str, writer: &str, now: u64, me: &str, t: &Table) -> Vec<Why> {
    let mut failed = Vec::new();
    for r in &t.rows {
        let Some(closed) = ended_at(r) else { continue };
        let Some(o) = eravon_orders::detail::order_of(data, me, r).filter(|o| eravon_deliver::todo::stored(o).is_none()) else { continue };
        if let Err(e) = eravon_deliver::todo::on_closed(data, writer, now, me, &o, closed) {
            failed.push(e);
        }
    }
    failed
}

fn ended_at(r: &table::Row) -> Option<eravon_deliver::todo::Closed> {
    let v = r.chain.as_ref()?;
    let c = v.events.iter().rev().find(|e| e.name == "Closed")?;
    let terminal = c.args.first()?.parse::<usize>().ok().and_then(|n| eravon_literals::literals::TERMINAL_NAMES.get(n))?.to_string();
    let seller_paid = eravon_terms::u256::U256::from_dec(c.args.get(2)?)?;
    let claimed = v.events.iter().find(|e| e.name == "DeliveryClaimed").and_then(|e| e.args.first().cloned());
    Some(eravon_deliver::todo::Closed { terminal, seller_paid, claimed, terms_hash: r.terms_hash.clone() })
}

fn gather(w: &Wire<'_>, data: &str, me: &str, t: &Table, goods: &[Goods]) -> Result<Vec<Note>, Why> {
    let mut out = Vec::new();
    let note = |kind: Kind, subject: &str, instance: &str, say: String, deadline: u64| note_on(w.chain_id, kind, subject, instance, say, deadline);
    for r in &t.rows {
        let name = table::name(r);
        let word = r.status.as_ref().ok().map(|s| s.word);
        if let Err((token, detail)) = &r.status {
            out.push(unread(w.chain_id, &name, &r.instance, token, detail, filln));
        }
        let day = |t: u64| eravon_orders::when::day(t);
        match word {
            Some(Word::AwaitDelivery) => out.push(note(Kind::Deliver, &name, &r.instance, fill2(Key::HomeNoteDeliver, &name, &day(r.deadline)), r.deadline)),
            Some(Word::Disputed) => disputed(&mut out, &name, r),
            Some(Word::AwaitRedraw) => out.push(note(Kind::Redraw, &name, &r.instance, fill2(Key::HomeNoteRedraw, &name, &day(r.deadline)), r.deadline).waiting()),
            Some(w @ (Word::DeliveryOverdue | Word::ConfirmPassed | Word::JudgeOverdue)) => out.push(overdue(r.chain_id, w, &name, &r.instance, r.deadline)),
            _ => {}
        }
        if let Some(o) = eravon_orders::detail::order_of(data, me, r) {
            match o.state {
                State::Ready => out.push(note(Kind::Arrived, &name, &r.instance, fill1(Key::HomeNoteArrived, &name), 0)),
                State::PendingConsent => out.push(note(Kind::Arrived, &name, &r.instance, fill1(Key::HomeNoteArrivedConsent, &name), 0).waiting()),
                State::DepositShort => out.push(note(Kind::Deposit, &name, &r.instance, format!("{name} · {}", o.note), 0)),
                _ => {}
            }
            if !o.notice.is_empty() {
                out.push(note(Kind::Stale, &name, &r.instance, stale_said(&name, &o), 0).waiting());
            }
            if let Some(td) = eravon_deliver::todo::stored(&o) {
                let mut n = note(Kind::Todo, &name, &r.instance, fill1(Key::HomeNoteTodo, &name), 0);
                n.items = vec![("grantee".into(), td.grantee), ("work".into(), td.work), ("terms".into(), td.terms_hash)];
                out.push(n);
            }
        }
    }
    for g in goods.iter().filter(|g| g.why == RELIST) {
        out.push(note_on(0, Kind::Relist, &g.id, "", g.name.clone(), g.expiry));
    }
    for g in goods.iter().filter(|g| g.why != RELIST) {
        let say = match g.why.as_str() {
            "expiring" => fill2(Key::HomeNoteLinkExpiring, &g.name, &eravon_orders::when::day(g.expiry)),
            "post" => fill1(Key::HomeNoteLinkPost, &g.name),
            _ => fill1(Key::HomeNoteLinkResign, &g.name),
        };
        out.push(note_on(0, Kind::Link, &g.id, "", say, g.expiry));
    }
    Ok(out)
}

pub fn unread(chain: u64, name: &str, instance: &str, token: &str, detail: &str, fill: impl Fn(Key, &[&str]) -> String) -> Note {
    note_on(chain, Kind::Unread, name, instance, fill(Key::BhNoteUnread, &[name, token, detail]), 0)
}

pub fn overdue(chain: u64, w: Word, name: &str, instance: &str, deadline: u64) -> Note {
    let key = match w {
        Word::DeliveryOverdue => Key::HomeNoteDeliveryOverdue,
        Word::ConfirmPassed => Key::HomeNoteConfirmPassed,
        _ => Key::NoteJudgeOverdue,
    };
    Note { ring_at: None, ..note_on(chain, Kind::Overdue, name, instance, fill1(key, name), deadline) }
}

fn disputed(out: &mut Vec<Note>, name: &str, r: &table::Row) {
    out.push(note_on(r.chain_id, Kind::Disputed, name, &r.instance, fill2(Key::HomeNoteDisputed, name, &eravon_orders::when::day(r.deadline)), r.deadline));
}


pub fn dedupe(v: Vec<Note>) -> Vec<Note> {
    let mut out: Vec<Note> = Vec::new();
    for n in v {
        if !out.iter().any(|x| x.key == n.key) {
            out.push(n);
        }
    }
    out
}


pub fn notes(w: &Wire<'_>, data: &str, me: &str, t: &Result<Table, Why>, goods: &[Goods]) -> Result<Vec<Note>, Why> {
    crate::mark::mark(crate::mark::FEATURE);
    let none = Table { rows: Vec::new(), foreign: 0, agreement: String::new(), unscanned: None };
    let (t, unread) = match t {
        Ok(t) => (t, t.unscanned.clone()),
        Err(e) => (&none, Some(e.clone())),
    };
    let mut v = gather(w, data, me, t, goods)?;
    if let Some((token, detail)) = unread {
        v.push(chain_unread(w.chain_id, &token, &detail, filln));
    }
    Ok(dedupe(v))
}

pub fn chain_name(chain: u64) -> String {
    eravon_literals::constants::order_prefix(chain)
}

pub fn chain_unread(chain: u64, token: &str, detail: &str, fill: impl Fn(Key, &[&str]) -> String) -> Note {
    unread(chain, &chain_name(chain), "", token, detail, fill)
}

fn record_id(key: &str) -> String {
    note_id(key)
}


fn note_id(key: &str) -> String {
    let h = eravon_terms::derive::keccak(key.as_bytes());
    let mut s = String::from("note-");
    for b in &h[..16] {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

fn a5w(e: eravon_store::fault::Fault) -> Why {
    why(e.name(), e.detail())
}

pub fn marks(data: &str, me: &str) -> Result<Vec<(String, bool, bool)>, Why> {
    let s = eravon_vault::store::open_read(data).map_err(a5w)?;
    let mut out: Vec<(String, bool, bool)> = Vec::new();
    for owner in eravon_vault::store::archive_of(data, me).map_err(a5w)? {
        let rows = match s.list(&owner, Box_::Orders) {
            Ok(r) => r,
            Err(eravon_store::fault::Fault::Missing(_)) => continue,
            Err(e) => return Err(a5w(e)),
        };
        for m in rows
            .into_iter()
            .filter(|r| r.kind == K::NotificationRead)
            .filter_map(|r| Some((r.field("key")?.to_string(), r.field("handled") == Some("1"), r.field("sent") == Some("1"))))
        {
            if !out.iter().any(|x| x.0 == m.0) {
                out.push(m);
            }
        }
    }
    Ok(out)
}

fn put(data: &str, writer: &str, now: u64, me: &str, key: &str, handled: bool, sent: bool) -> Result<(), Why> {
    let s = eravon_vault::store::open_write(data, writer, now).map_err(a5w)?;
    let b = |x: bool| if x { "1".to_string() } else { "0".to_string() };
    s.put(me, K::NotificationRead, &record_id(key), &[("handled".into(), b(handled)), ("key".into(), key.to_string()), ("sent".into(), b(sent))], &[], now)
        .map(|_| ())
        .map_err(a5w)
}

pub fn handle(data: &str, writer: &str, now: u64, me: &str, key: &str) -> Result<(), Why> {
    crate::mark::mark(crate::mark::FEATURE);
    if keeps_key(key) {
        return Err(why(E_NOTE_KEEPS, "该通知在事项完成后自动消除,不能标为已处理"));
    }
    let sent = marks(data, me)?.into_iter().any(|(k, _, s)| k == key && s);
    put(data, writer, now, me, key, true, sent)
}

pub fn open<'a>(notes: &'a [Note], marks: &[(String, bool, bool)]) -> Vec<&'a Note> {
    notes.iter().filter(|n| n.kind.keeps() || !marks.iter().any(|(k, h, _)| *k == n.key && *h)).collect()
}

pub fn badge(notes: &[Note], marks: &[(String, bool, bool)]) -> u64 {
    open(notes, marks).len() as u64
}


pub fn orders_to_handle(notes: &[Note], marks: &[(String, bool, bool)]) -> u64 {
    let mut orders: Vec<(u64, &str)> = Vec::new();
    for n in notes.iter().filter(|n| !n.instance.is_empty() && !marks.iter().any(|(k, h, _)| *k == n.key && *h)) {
        if !orders.iter().any(|(c, o)| *c == n.chain && o.eq_ignore_ascii_case(&n.instance)) {
            orders.push((n.chain, &n.instance));
        }
    }
    orders.len() as u64
}

pub const LEAD: u64 = 86_400;

pub fn due<'a>(notes: &'a [Note], now: u64, marks: &[(String, bool, bool)]) -> Vec<&'a Note> {
    notes.iter().filter(|n| rings(n, now)).filter(|n| !marks.iter().any(|(k, _, s)| *k == n.key && *s)).collect()
}


fn rings(n: &Note, now: u64) -> bool {
    n.ring_at.is_some_and(|r| now >= r) && (n.deadline == 0 || now <= n.deadline)
}

pub fn sent(data: &str, writer: &str, now: u64, me: &str, keys: &[String]) -> Result<(), Why> {
    if keys.is_empty() {
        return Ok(());
    }
    let m = marks(data, me)?;
    for k in keys {
        let handled = m.iter().any(|(x, h, _)| x == k && *h);
        put(data, writer, now, me, k, handled, true)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_notes_asking_this_seat_to_act_are_listed_and_counted() {
        let i = format!("0x{}", "aa".repeat(20));
        let all = vec![
            note(Kind::Deliver, "1", &i, String::new(), 10),
            note(Kind::Arrived, "2", &i, String::new(), 0).waiting(),
            note(Kind::Redraw, "3", &i, String::new(), 10).waiting(),
            note(Kind::Stale, "4", &i, String::new(), 0).waiting(),
            note(Kind::Unread, "5", &i, String::new(), 0),
        ];
        let shown = listed(all);
        assert_eq!(shown.iter().map(|n| n.kind).collect::<Vec<_>>(), vec![Kind::Deliver, Kind::Unread], "victim: a seat shown notices for what the other side or the judge must do");
        assert_eq!(badge(&shown, &[]), 2, "the count is what is listed");
    }

    fn seller_row(status: Result<eravon_orders::status::Status, Why>) -> table::Row {
        table::Row {
            chain_id: 31_337,
            instance: format!("0x{}", "ab".repeat(20)),
            case_id: String::new(),
            record: String::new(),
            number: "R-7".into(),
            buyer: String::new(),
            party: String::new(),
            label: String::new(),
            product: String::new(),
            amount: String::new(),
            token: String::new(),
            status,
            deadline: 1_790_000_000,
            placed: 0,
            block: None,
            chain: None,
            local: None,
            handed: false,
            note: String::new(),
            seen: Default::default(),
            terms_hash: String::new(),
            decimals: None,
            past: false,
            logic: String::new(),
            series: None,
        }
    }

    #[test]
    fn a_sellers_order_whose_state_cannot_be_read_is_a_note_and_never_vanishes() {
        let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
        let nodes = eravon_chain::endpoints::Table::new(31_337, vec!["http://127.0.0.1:9".into()]).expect("a table");
        let w = Wire { t: &t, table: &nodes, chain_id: 31_337, logic: "", registries: &[] };
        let table = |status| Table { rows: vec![seller_row(status)], foreign: 0, agreement: String::new(), unscanned: None };
        let unread = gather(&w, "", "", &table(Err(why("E_CHAIN_TRANSPORT", "down"))), &[]).expect("notes");
        assert_eq!(unread.iter().map(|n| n.kind).collect::<Vec<_>>(), vec![Kind::Unread], "victim: a seller with an order to deliver shown no task while its state was not read");
        assert!(unread[0].act && unread[0].say.contains("R-7") && unread[0].say.contains("E_CHAIN_TRANSPORT") && unread[0].instance == format!("0x{}", "ab".repeat(20)), "{:?}", unread[0]);
        let (zh, en) = eravon_vault::lang::both(Key::BhNoteUnread);
        let either = [zh, en].map(|t| t.replace("{0}", "R-7").replace("{1}", "E_CHAIN_TRANSPORT").replace("{2}", "down"));
        assert!(either.contains(&unread[0].say), "the buyer's own words, in whichever language the page speaks: {}", unread[0].say);
        let read = gather(&w, "", "", &table(Ok(eravon_orders::status::Status::of(Word::AwaitDelivery))), &[]).expect("notes");
        assert_eq!(read.iter().map(|n| n.kind).collect::<Vec<_>>(), vec![Kind::Deliver], "read again: the unread note is gone and the task is there");
    }

    #[test]
    fn a_paid_out_order_reminds_the_seller_to_register_the_grant_without_being_opened() {
        use eravon_dispute::view::{CaseView, Ev};
        use eravon_terms::u256::U256;
        let now = 1_790_000_000;
        let data = eravon_vault::testing::fresh();
        let mut v = eravon_vault::vault::create("48261537", eravon_store::vault::Seat::Seller, "主钥", None, now).expect("a vault");
        v.write(&data).expect("on disk");
        let mut session = eravon_vault::session::Session::locked(&data);
        session.unlock("48261537").expect("opens");
        let me = v.address.clone();
        let st = eravon_vault::store::open_write(&data, "t", now).expect("writable");
        st.init(&eravon_store::settings::Global::default()).expect("the machine settings");
        st.init_identity(&me, now).expect("the identity");
        drop(st);
        let n = |x: u64| U256::from_dec(&x.to_string()).expect("a number");
        let ev = |name: &str, args: &[&str]| Ev { name: name.into(), block: 5, log_index: 1, tx: "0xb".into(), args: args.iter().map(|a| a.to_string()).collect() };
        let work = format!("0x{}", "77".repeat(32));
        let terms = format!("0x{}", "88".repeat(32));
        let row = |k: usize, terminal: &str, paid: &str| {
            let instance = format!("0x{}", format!("{:02x}", 0xa0 + k).repeat(20));
            let o = eravon_watch::order::Order {
                id: format!("o{k}"), case_id: format!("0x{}", "11".repeat(32)), instance: instance.clone(), buyer_key: format!("0x{}", "33".repeat(20)),
                buyer_payout: String::new(), verdict: String::new(), token: String::new(), need: String::new(), open_by: 0, candidate: 0, expiry: 0,
                state: State::Deployed, balance: String::new(), gap: String::new(), note: String::new(), notice: String::new(), notice_at: 0,
                deploy_tx: String::new(), expire_tx: String::new(), source: String::new(), opened: 0, extra: Vec::new(),
            };
            eravon_watch::order::save(&data, "t", now, &me, &o, &[]).expect("the order is kept");
            let events = vec![ev("DeliveryClaimed", &[&work]), ev("Closed", &[terminal, "0", paid, "0", "0"])];
            let chain = CaseView {
                phase: 5, seats: 1, premium: n(0), deposit: n(0), lf_held: n(0), pending_redraw: false, redraw_deadline: 0, judge: String::new(), accepted: 7, window_end: 0, seat_state: None,
                amount: n(100), token: String::new(), buyer_payout: String::new(), seller_fund: String::new(), seller_payout: String::new(), lf: n(0), events, past: false, logic: String::new(),
            };
            table::Row { instance, record: o.id, chain: Some(chain), terms_hash: terms.clone(), ..seller_row(Ok(eravon_orders::status::Status::of(Word::Completed))) }
        };
        let rows = vec![row(1, "1", "100"), row(2, "3", "60"), row(3, "3", "0"), row(4, "0", "100")];
        let t = Table { rows, foreign: 0, agreement: String::new(), unscanned: None };
        let net = eravon_chain::transport::Auto::web_roots().expect("a transport");
        let nodes = eravon_chain::endpoints::Table::new(31_337, vec!["http://127.0.0.1:9".into()]).expect("a table");
        let w = Wire { t: &net, table: &nodes, chain_id: 31_337, logic: "", registries: &[] };
        let due = |t: &Table| {
            let mut v: Vec<(String, Vec<(String, String)>)> = gather(&w, &data, &me, t, &[]).expect("notes").into_iter().filter(|n| n.kind == Kind::Todo).map(|n| (n.instance, n.items)).collect();
            v.sort();
            v
        };
        assert!(due(&t).is_empty());
        assert!(todos(&data, "t", now, &me, &t).is_empty(), "each is kept");
        let shown = due(&t);
        assert_eq!(shown.iter().map(|x| x.0.clone()).collect::<Vec<_>>(), vec![t.rows[0].instance.clone(), t.rows[1].instance.clone()], "victim: a seller paid out or ruled for, never told to register the grant; nothing for a share of nothing or a refund");
        assert!(shown[0].1.iter().any(|(k, x)| k == "work" && *x == work) && shown[0].1.iter().any(|(k, x)| k == "terms" && *x == terms), "{:?}", shown[0]);
        let kept = |k: usize| eravon_watch::order::load(&data, &me, &format!("o{k}")).expect("reads").extra("todoAt").map(str::to_string);
        assert!(todos(&data, "t", now + 99, &me, &t).is_empty());
        assert_eq!((kept(1), kept(3)), (Some(now.to_string()), None), "written once and not again");
    }

    #[test]
    fn a_chain_not_read_is_named_as_its_orders_name_it() {
        for chain in [1, 10, 8453, 11_155_111, 31_337] {
            let order = eravon_literals::constants::order_number(chain, &format!("0x{}", "ab".repeat(20)));
            let unread = chain_unread(chain, "E_CHAIN_TRANSPORT", "down", |_, a| a.join("|"));
            let named = unread.say.split('|').next().unwrap_or_default().to_string();
            assert!(order.starts_with(&format!("{named} \u{b7} ")), "victim: one who sees {named} beside {order} on the same page and cannot tell they are one chain");
        }
    }

    #[test]
    fn an_overdue_note_is_its_own_kind_and_rings_nothing() {
        let i = format!("0x{}", "aa".repeat(20));
        let late = overdue(1, Word::DeliveryOverdue, "1", &i, 10);
        let deliver = note_on(1, Kind::Deliver, "1", &i, String::new(), 10);
        assert_ne!(late.key, deliver.key, "victim: a seller who once marked the delivery note handled and never sees the overdue one");
        assert!(late.act && late.ring_at.is_none() && !rings(&late, 11), "the list says it; no system reminder past the deadline");
        for w in [Word::DeliveryOverdue, Word::ConfirmPassed, Word::JudgeOverdue] {
            assert!(overdue(1, w, "lamp", &i, 10).say.contains("lamp"), "{w:?}");
        }
    }

    #[test]
    fn record_ids_fit_the_store_name_gate() {
        let long = key(Kind::Disputed, &format!("0x{}", "ab".repeat(20)), u64::MAX, u64::MAX);
        let goods = key(Kind::Link, &"g".repeat(200), 1_790_919_534, 0);
        for k in [long, goods] {
            let id = record_id(&k);
            assert!(eravon_store::seam::name_ok(&id), "{id}");
            assert_eq!(id.len(), 37);
        }
        assert_ne!(record_id("a"), record_id("b"));
    }

    #[test]
    fn to_handle_counts_orders_with_an_unhandled_alert() {
        let (a, b) = (format!("0x{}", "aa".repeat(20)), format!("0x{}", "bb".repeat(20)));
        let notes = vec![
            note(Kind::Deliver, "1", &a, String::new(), 10),
            note(Kind::Deposit, "1", &a, String::new(), 20),
            note(Kind::Disputed, "2", &b, String::new(), 30),
            note(Kind::Link, "g", "", String::new(), 0),
        ];
        assert_eq!(orders_to_handle(&notes, &[]), 2, "two orders; a goods alert is no order");
        let handled = vec![(notes[2].key.clone(), true, false)];
        assert_eq!(orders_to_handle(&notes, &handled), 1, "a handled alert is not to handle");
        assert_eq!(orders_to_handle(&notes[3..], &[]), 0, "a goods alert alone is nothing to handle");
    }

    #[test]
    fn a_stale_feeds_alert_is_said_in_the_language_spoken() {
        let feed = format!("0x{}", "ab".repeat(20));
        let mut o = eravon_watch::order::Order {
            id: "1".into(),
            case_id: String::new(),
            instance: String::new(),
            buyer_key: String::new(),
            buyer_payout: String::new(),
            verdict: String::new(),
            token: String::new(),
            need: String::new(),
            open_by: 0,
            candidate: 0,
            expiry: 0,
            state: State::PriceStale,
            balance: String::new(),
            gap: String::new(),
            note: String::new(),
            notice: format!("价源 {feed} 陈旧:旧了;恢复后再发"),
            notice_at: 1_700_003_700,
            deploy_tx: String::new(),
            expire_tx: String::new(),
            source: "paste".into(),
            opened: 0,
            extra: Vec::new(),
        };
        assert_eq!(stale_said("单 1", &o), format!("单 1 {}", o.notice), "no facts: as written");
        let round = eravon_watch::poll::Facts::Round { feed: feed.clone(), answer: "100".into(), updated_at: 1_700_000_000, max_stale: 3600 };
        for (facts, want) in [(round.line(), "3700"), (eravon_watch::poll::Facts::Shape { feed: feed.clone() }.line(), "not a valid price round")] {
            o.set_extra(eravon_watch::order::STALE_FACTS, &facts);
            eravon_vault::lang::set(eravon_vault::lang::Lang::En);
            let en = stale_said("Order 1", &o);
            eravon_vault::lang::set(eravon_vault::lang::Lang::Zh);
            let zh = stale_said("单 1", &o);
            assert!(en.contains(&feed) && en.contains(want) && !en.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)), "{en}");
            assert!(zh.contains(&feed) && zh.contains("已过期"), "{zh}");
        }
    }

    #[test]
    fn a_note_on_another_chain_carries_its_chain_and_handling_one_leaves_the_other() {
        let a = format!("0x{}", "aa".repeat(20));
        let main = note_on(1, Kind::Deliver, "1", &a, String::new(), 10);
        assert_eq!(main.key, note(Kind::Deliver, "1", &a, String::new(), 10).key, "a mainnet key reads as it always did");
        let op = note_on(10, Kind::Deliver, "1", &a, String::new(), 10);
        assert_ne!(main.key, op.key);
        let both = dedupe(vec![main.clone(), op.clone(), op.clone()]);
        assert_eq!(both.len(), 2, "one note a chain");
        let handled = vec![(main.key.clone(), true, false)];
        assert_eq!((orders_to_handle(&both, &handled), badge(&both, &handled)), (1, 1), "victim: a seller who handles one chain's alert and loses the other chain's");
    }
}
