use eravon_dispute::view::Ev as Log;
use eravon_literals::json::{In, Out};

use crate::house::i18n::{Key, Lang};

pub const LOGICAL: &str = "watch.json";
pub const NAME_UNITS: usize = 24;
const V: u64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ev {
    Opened,
    Accepted,
    Redrawn,
    NoTaker,
    Delivered,
    SellerRefunded,
    NotDelivered,
    NotOpened,
    Released,
    Offer,
    Settled,
    Ruled,
    Lapsed,
    Resigned,
}

impl Ev {
    pub const ALL: [Ev; 14] = [Ev::Opened, Ev::Accepted, Ev::Redrawn, Ev::NoTaker, Ev::Delivered, Ev::SellerRefunded, Ev::NotDelivered, Ev::NotOpened, Ev::Released, Ev::Offer, Ev::Settled, Ev::Ruled, Ev::Lapsed, Ev::Resigned];

    pub const fn word(self) -> &'static str {
        match self {
            Ev::Opened => "opened",
            Ev::Accepted => "accepted",
            Ev::Redrawn => "redrawn",
            Ev::NoTaker => "noTaker",
            Ev::Delivered => "delivered",
            Ev::SellerRefunded => "sellerRefunded",
            Ev::NotDelivered => "notDelivered",
            Ev::NotOpened => "notOpened",
            Ev::Released => "released",
            Ev::Offer => "offer",
            Ev::Settled => "settled",
            Ev::Ruled => "ruled",
            Ev::Lapsed => "lapsed",
            Ev::Resigned => "resigned",
        }
    }

    pub const fn key(self) -> Key {
        match self {
            Ev::Opened => Key::PhoneEvOpened,
            Ev::Accepted => Key::PhoneEvAccepted,
            Ev::Redrawn => Key::PhoneEvRedrawn,
            Ev::NoTaker => Key::PhoneEvNoTaker,
            Ev::Delivered => Key::PhoneEvDelivered,
            Ev::SellerRefunded => Key::OrdersEndSellerRefund,
            Ev::NotDelivered => Key::PhoneEvNotDelivered,
            Ev::NotOpened => Key::PhoneEvNotOpened,
            Ev::Released => Key::PhoneEvReleased,
            Ev::Offer => Key::PhoneEvOffer,
            Ev::Settled => Key::OrdersWordSettled,
            Ev::Ruled => Key::PhoneEvRuled,
            Ev::Lapsed => Key::PhoneEvLapsed,
            Ev::Resigned => Key::PhoneEvResigned,
        }
    }

    pub fn of(w: &str) -> Option<Ev> {
        Ev::ALL.into_iter().find(|e| e.word() == w)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub chain: u64,
    pub instance: String,
    pub case_id: String,
    pub seller: String,
    pub from: u64,
    pub phase: u64,
    pub guild: bool,
    pub seats: u64,
    pub accepted: u64,
    pub offers: Vec<String>,
    pub name: String,
    pub acts: Vec<Ev>,
    pub resigned2: bool,
    pub confirmed: bool,
    pub opened_tx: String,
    pub ended: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Now {
    pub logs: Vec<Log>,
    pub phase: Option<u64>,
    pub seat: Option<(u64, u64)>,
    pub offers: Vec<(String, u64)>,
}

#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub entry: Entry,
    pub now: Now,
    pub live: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reach {
    pub chain: u64,
    pub nodes: Vec<String>,
    pub floor: u64,
    pub pace_ms: Option<u64>,
    pub logic: String,
    pub log_indexes: Vec<String>,
    pub seeded: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List {
    pub me: String,
    pub lang: Lang,
    pub all: bool,
    pub reach: Vec<Reach>,
    pub orders: Vec<Entry>,
    pub sent: Vec<String>,
    pub flows: Vec<FlowWatch>,
    pub owed: Vec<Notice>,
    pub unread: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FlowWatch {
    pub id: String,
    pub at: u64,
    pub title: String,
    pub rung: bool,
    pub say: Option<String>,
}

pub fn flows_merged(new: Vec<FlowWatch>, old: &[FlowWatch], rung_here: &[String]) -> Vec<FlowWatch> {
    new.into_iter().map(|mut f| {
        f.rung = f.rung || old.iter().any(|o| o.id == f.id && o.rung) || rung_here.iter().any(|k| *k == f.id);
        f
    }).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub id: String,
    pub ev: Option<Ev>,
    pub title: String,
    pub body: String,
}

pub fn tail_cut(s: &str) -> String {
    let unit = |c: char| if c.is_ascii() { 1 } else { 2 };
    if s.chars().map(unit).sum::<usize>() <= NAME_UNITS {
        return s.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for c in s.chars() {
        if used + unit(c) > NAME_UNITS {
            break;
        }
        used += unit(c);
        out.push(c);
    }
    out.push('…');
    out
}

fn arg(l: &Log, i: usize) -> Option<u64> {
    l.args.get(i).and_then(|a| a.parse().ok())
}

fn terminal(l: &Log) -> bool {
    matches!(l.name.as_str(), "Refunded" | "Settled" | "Ruled" | "Lapsed" | "Resigned")
}

fn judges() -> bool {
    true
}


pub fn seed(e: Entry, now: &Now) -> Entry {
    step(&e, now, &[], 0).1
}

pub fn step(e: &Entry, now: &Now, sent: &[String], at: u64) -> (Vec<(Ev, String)>, Entry) {
    let mut n = e.clone();
    let mut out: Vec<(Ev, String)> = Vec::new();
    let mine = |tx: &str| sent.iter().any(|s| s.eq_ignore_ascii_case(tx));
    let logs: Vec<&Log> = now.logs.iter().filter(|l| l.block >= e.from).collect();
    for l in &logs {
        let id = format!("{}:{}", l.tx, l.log_index);
        let ev = match l.name.as_str() {
            "Opened" => {
                n.opened_tx = l.tx.clone();
                n.phase = n.phase.max(1);
                Some(Ev::Opened)
            }
            "PanelFrozen" => {
                n.guild = true;
                None
            }
            "DrawArmed" => (!n.opened_tx.is_empty() && !n.opened_tx.eq_ignore_ascii_case(&l.tx)).then_some(Ev::Redrawn),
            "Refunded" => match arg(l, 0) {
                Some(0) => Some(Ev::NotDelivered),
                Some(1) => Some(Ev::NoTaker),
                Some(2) => Some(Ev::NotOpened),
                Some(3) => Some(Ev::SellerRefunded),
                _ => None,
            },
            "Resigned" => match arg(l, 1) {
                Some(0) if !n.guild => {
                    n.ended = true;
                    Some(Ev::NoTaker)
                }
                Some(3) => {
                    n.ended = true;
                    Some(Ev::NoTaker)
                }
                Some(1) => Some(Ev::Resigned),
                Some(2) => {
                    n.resigned2 = true;
                    Some(Ev::Resigned)
                }
                _ => None,
            },
            "DeliveryClaimed" => {
                n.phase = n.phase.max(2);
                Some(Ev::Delivered)
            }
            "Confirmed" => {
                n.confirmed = true;
                None
            }
            "Disputed" => {
                n.phase = 3;
                None
            }
            "Settled" => Some(Ev::Settled),
            "Ruled" => Some(Ev::Ruled),
            "Lapsed" => (!n.resigned2).then_some(Ev::Lapsed),
            "Closed" => (!n.confirmed && !logs.iter().any(|x| x.tx.eq_ignore_ascii_case(&l.tx) && terminal(x))).then_some(Ev::Released),
            _ => None,
        };
        if matches!(l.name.as_str(), "Closed" | "Refunded" | "Settled" | "Ruled" | "Lapsed") {
            n.ended = true;
        }
        if let Some(ev) = ev.filter(|_| judges() && !mine(&l.tx)) {
            out.push((ev, id));
        }
        n.from = n.from.max(l.block.saturating_add(1));
    }
    if let Some(p) = now.phase {
        n.phase = p;
    }
    if let Some((seats, accepted)) = now.seat {
        if accepted != 0 && (e.accepted == 0 || seats != e.seats) && judges() {
            out.push((Ev::Accepted, format!("seat{seats}")));
        }
        n.seats = seats;
        n.accepted = accepted;
    }
    for (tx, expiry) in &now.offers {
        if n.offers.iter().any(|x| x.eq_ignore_ascii_case(tx)) {
            continue;
        }
        if *expiry > at && judges() {
            out.push((Ev::Offer, tx.clone()));
        }
        n.offers.push(tx.clone());
    }
    (out, n)
}

pub fn told(e: &Entry, evs: &[(Ev, String)], lang: Lang, all: bool) -> Vec<Notice> {
    evs.iter()
        .filter(|(ev, _)| all || e.acts.contains(ev))
        .map(|(ev, id)| Notice { id: notice_id(&e.instance, *ev, id), ev: Some(*ev), title: e.name.clone(), body: crate::house::i18n::get(lang, ev.key()).0 })
        .collect()
}

fn notice_id(instance: &str, ev: Ev, at: &str) -> String {
    format!("{}:{}:{at}", instance.to_ascii_lowercase(), ev.word())
}

pub fn about(id: &str) -> Option<(Ev, String)> {
    let mut parts = id.splitn(3, ':');
    let (instance, ev, at) = (parts.next()?, Ev::of(parts.next()?)?, parts.next()?);
    (notice_id(instance, ev, at) == id && instance.len() == 42 && instance.starts_with("0x")).then(|| (ev, instance.to_string()))
}

pub fn set(sh: &mut crate::shell::Shell, path: &str, key: Option<&[u8]>) -> Result<(), String> {
    let key = match key {
        Some(k) => Some(<[u8; 32]>::try_from(k).map_err(|_| format!("the watch key is 32 bytes, not {}", k.len()))?),
        None => None,
    };
    sh.watch_set(std::path::Path::new(path), key)
}

pub fn advance(base: Option<&[Entry]>, seen: &[Seen], sent: &[String], at: u64, lang: Lang, all: bool) -> (Vec<Entry>, Vec<Notice>) {
    let mut entries = Vec::new();
    let mut notices = Vec::new();
    for s in seen {
        let prev = base.and_then(|b| b.iter().find(|e| e.chain == s.entry.chain && e.instance.eq_ignore_ascii_case(&s.entry.instance)));
        match prev {
            Some(p) => {
                let p = Entry { name: s.entry.name.clone(), acts: s.entry.acts.clone(), case_id: s.entry.case_id.clone(), seller: s.entry.seller.clone(), guild: p.guild || s.entry.guild, ..p.clone() };
                let (evs, n) = step(&p, &s.now, sent, at);
                notices.extend(told(&n, &evs, lang, all));
                if s.live && !n.ended {
                    entries.push(n);
                }
            }
            None if s.live => entries.push(seed(s.entry.clone(), &s.now)),
            None => {}
        }
    }
    (entries, notices)
}

fn lang_word(l: Lang) -> &'static str {
    match l {
        Lang::Zh => "zh",
        Lang::En => "en",
    }
}

fn s(v: &str) -> Out {
    Out::S(v.to_string())
}

impl List {
    pub fn out(&self) -> Out {
        let mut m = vec![
            ("all", Out::B(self.all)),
            ("lang", s(lang_word(self.lang))),
            ("me", s(&self.me)),
            (
                "orders",
                Out::A(
                    self.orders
                        .iter()
                        .map(|e| {
                            Out::O(vec![
                                ("accepted", Out::N(e.accepted)),
                                ("acts", Out::A(e.acts.iter().map(|a| s(a.word())).collect())),
                                ("case", s(&e.case_id)),
                                ("chain", Out::N(e.chain)),
                                ("confirmed", Out::B(e.confirmed)),
                                ("from", Out::N(e.from)),
                                ("guild", Out::B(e.guild)),
                                ("instance", s(&e.instance)),
                                ("name", s(&e.name)),
                                ("offers", Out::A(e.offers.iter().map(|o| s(o)).collect())),
                                ("openedTx", s(&e.opened_tx)),
                                ("phase", Out::N(e.phase)),
                                ("resigned2", Out::B(e.resigned2)),
                                ("seats", Out::N(e.seats)),
                                ("seller", s(&e.seller)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "reach",
                Out::A(
                    self.reach
                        .iter()
                        .map(|r| Out::O(vec![("chain", Out::N(r.chain)), ("floor", Out::N(r.floor)), ("logic", s(&r.logic)), ("logIndexes", Out::A(r.log_indexes.iter().map(|n| s(n)).collect())), ("logIndexesSeeded", Out::A(r.seeded.iter().map(|n| s(n)).collect())), ("nodes", Out::A(r.nodes.iter().map(|n| s(n)).collect())), ("paceMs", r.pace_ms.map_or(Out::Null, Out::N))]))
                        .collect(),
                ),
            ),
            ("sent", Out::A(self.sent.iter().map(|x| s(x)).collect())),
            ("v", Out::N(V)),
        ];
        if !self.owed.is_empty() {
            m.push(("owed", Out::A(self.owed.iter().map(|n| Out::O(vec![("body", s(&n.body)), ("id", s(&n.id)), ("title", s(&n.title))])).collect())));
        }
        if !self.unread.is_empty() {
            m.push(("unread", Out::A(self.unread.iter().map(|x| s(x)).collect())));
        }
        m.sort_by(|a, b| a.0.cmp(b.0));
        if !self.flows.is_empty() {
            m.push(("flows", Out::A(self.flows.iter().map(|f| {
                let mut w = vec![("at", Out::N(f.at)), ("id", s(&f.id)), ("rung", Out::B(f.rung))];
                if let Some(x) = &f.say {
                    w.push(("say", s(x)));
                }
                w.push(("title", s(&f.title)));
                Out::O(w)
            }).collect())));
            m.sort_by(|a, b| a.0.cmp(b.0));
        }
        Out::O(m)
    }

    pub fn bytes(&self) -> Vec<u8> {
        eravon_literals::json::write(&self.out())
    }

    pub fn read(b: &[u8]) -> Result<List, String> {
        let v = eravon_literals::json::read(b).map_err(str::to_string)?;
        let num = |x: &In, k: &str| -> Result<u64, String> {
            match x.get(k) {
                Some(In::Int(n)) if *n >= 0 => Ok(*n as u64),
                other => Err(format!("{k}: {other:?}")),
            }
        };
        let text = |x: &In, k: &str| -> Result<String, String> { x.get(k).and_then(In::as_str).map(str::to_string).ok_or_else(|| format!("{k}")) };
        let flag = |x: &In, k: &str| matches!(x.get(k), Some(In::Bool(true)));
        let texts = |x: &In, k: &str| -> Vec<String> { x.get(k).and_then(In::as_arr).unwrap_or_default().iter().filter_map(|y| y.as_str().map(str::to_string)).collect() };
        if num(&v, "v")? != V {
            return Err("v".to_string());
        }
        let lang = crate::house::i18n::lang_of(&text(&v, "lang")?).ok_or_else(|| "lang".to_string())?;
        let mut orders = Vec::new();
        for e in v.get("orders").and_then(In::as_arr).unwrap_or_default() {
            orders.push(Entry {
                chain: num(e, "chain")?,
                instance: text(e, "instance")?,
                case_id: text(e, "case")?,
                seller: text(e, "seller")?,
                from: num(e, "from")?,
                phase: num(e, "phase")?,
                guild: flag(e, "guild"),
                seats: num(e, "seats")?,
                accepted: num(e, "accepted")?,
                offers: texts(e, "offers"),
                name: text(e, "name")?,
                acts: texts(e, "acts").iter().filter_map(|a| Ev::of(a)).collect(),
                resigned2: flag(e, "resigned2"),
                confirmed: flag(e, "confirmed"),
                opened_tx: text(e, "openedTx")?,
                ended: false,
            });
        }
        let mut reach = Vec::new();
        for r in v.get("reach").and_then(In::as_arr).unwrap_or_default() {
            reach.push(Reach { chain: num(r, "chain")?, nodes: texts(r, "nodes"), floor: num(r, "floor")?, pace_ms: num(r, "paceMs").ok(), logic: text(r, "logic")?, log_indexes: texts(r, "logIndexes"), seeded: texts(r, "logIndexesSeeded") });
        }
        let mut flows = Vec::new();
        for f in v.get("flows").and_then(In::as_arr).unwrap_or_default() {
            if let (Ok(id), Ok(at), Ok(title)) = (text(f, "id"), num(f, "at"), text(f, "title")) {
                flows.push(FlowWatch { id, at, title, rung: flag(f, "rung"), say: f.get("say").and_then(In::as_str).map(str::to_string) });
            }
        }
        let owed = v.get("owed").and_then(In::as_arr).unwrap_or_default().iter().filter_map(|n| Some(Notice { id: text(n, "id").ok()?, ev: None, title: text(n, "title").ok()?, body: text(n, "body").ok()? })).collect();
        Ok(List { me: text(&v, "me")?, lang, all: flag(&v, "all"), reach, orders, sent: texts(&v, "sent"), flows, owed, unread: texts(&v, "unread") })
    }
}

fn ident() -> eravon_seal::envelope::Ident {
    eravon_seal::envelope::Ident { owner: eravon_seal::envelope::Owner::Machine, doc: eravon_seal::envelope::Doc::Reading, logical: LOGICAL.to_string() }
}

pub fn seal(key: &[u8; 32], list: &List) -> Result<Vec<u8>, String> {
    let mut nonce = [0u8; eravon_seal::envelope::NONCE];
    eravon_os::fill_random(&mut nonce).map_err(|e| e.to_string())?;
    eravon_seal::envelope::envelope(key, &ident(), &nonce, &list.bytes()).map_err(|e| format!("{e:?}"))
}

pub fn open(key: &[u8; 32], bytes: &[u8]) -> Result<List, String> {
    let ex = eravon_seal::envelope::Expect { owner: Some(eravon_seal::envelope::Owner::Machine), doc: eravon_seal::envelope::Doc::Reading, rel: Some(LOGICAL.to_string()) };
    let plain = eravon_seal::envelope::unseal(key, &ex, bytes, LOGICAL, None).map_err(|e| format!("{e:?}"))?;
    List::read(&plain)
}

pub fn write(path: &std::path::Path, key: &[u8; 32], list: &List) -> Result<(), String> {
    let sealed = seal(key, list)?;
    let tmp = path.with_extension("next");
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    std::fs::write(&tmp, sealed).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn read(path: &std::path::Path, key: &[u8; 32]) -> Result<List, String> {
    open(key, &std::fs::read(path).map_err(|e| e.to_string())?)
}

pub fn drop_file(path: &std::path::Path) {
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(path.with_extension("next"));
}

fn chain_now_of(r: &Reach) -> Result<(eravon_chain::transport::Auto, eravon_chain::endpoints::Table), String> {
    let facts = eravon_literals::constants::Facts { floor: r.floor, pace_ms: r.pace_ms, block_ms: r.pace_ms.or(eravon_literals::constants::Facts::known(r.chain).block_ms) };
    let indexes = eravon_chain::table::Indexes { nodes: r.log_indexes.iter().map(|u| (r.chain, u.clone())).collect(), seeded: r.seeded.iter().map(|u| (r.chain, u.clone())).collect() };
    let table = eravon_chain::endpoints::Table::new(r.chain, r.nodes.clone()).map_err(|e| format!("{} · {}", e.name(), e.detail()))?.with_facts(facts).with_indexes(indexes);
    let t = eravon_chain::transport::Auto::web_roots().map_err(|e| format!("{} · {}", e.name(), e.detail()))?;
    Ok((t, table))
}

fn read_now(r: &Reach, orders: &[&Entry], at: u64) -> Result<Vec<Now>, String> {
    let (t, table) = chain_now_of(r)?;
    let regs: Vec<String> = Vec::new();
    let w = eravon_watch::Wire { t: &t, table: &table, chain_id: r.chain, logic: &r.logic, registries: &regs };
    let asks: Vec<eravon_dispute::view::Sought> = orders.iter().map(|e| eravon_dispute::view::Sought { instance: e.instance.clone(), from: e.from, deployed: if e.phase >= 1 { eravon_chain::read::Deployed::Known } else { eravon_chain::read::Deployed::Look } }).collect();
    let logs = eravon_dispute::view::events_of_many(&w, &asks).map_err(|(n, d)| format!("{n} · {d}"))?;
    let mut out = Vec::new();
    for (e, logs) in orders.iter().zip(logs) {
        let mut now = Now { logs, ..Now::default() };
        let opened = e.phase >= 1 || now.logs.iter().any(|l| l.name == "Opened");
        let disputed = e.phase == 3 || now.logs.iter().any(|l| l.name == "Disputed");
        let ended = now.logs.iter().any(|l| l.name == "Closed" || terminal(l));
        if opened && !ended && (e.accepted == 0 || now.logs.iter().any(|l| l.name == "DrawArmed")) {
            let (st, _) = eravon_standard::chain::status_and_fee(&t, &table, &e.instance).map_err(|f| format!("{} · {}", f.name(), f.detail()))?;
            let seats = st.value.get(eravon_standard::chain::status_col::SEATS).map(|v| v.small()).transpose().map_err(|f| format!("{} · {}", f.name(), f.detail()))?.unwrap_or(0);
            if seats > 0 {
                let case = eravon_standard::order::b32_of("案号", &e.case_id).map_err(|f| format!("{} · {}", f.name(), f.detail()))?;
                let seat = eravon_standard::chain::seat_of(&t, &table, &e.instance, &case, seats - 1).map_err(|f| format!("{} · {}", f.name(), f.detail()))?;
                let accepted = seat.value.get(eravon_standard::chain::seat_col::ACCEPTED).map(|v| v.small()).transpose().map_err(|f| format!("{} · {}", f.name(), f.detail()))?.unwrap_or(0);
                now.seat = Some((seats, accepted));
            }
        }
        if disputed && !ended && !e.seller.is_empty() {
            let case = eravon_standard::order::b32_of("案号", &e.case_id).map_err(|f| format!("{} · {}", f.name(), f.detail()))?;
            let posts = eravon_scan::board::settles_by_case(&t, &table, &case, r.chain, &e.instance, &e.seller, e.from.saturating_sub(eravon_literals::constants::scan_backoff(r.chain))).map_err(|f| format!("{} · {}", f.name(), f.detail()))?;
            now.offers = posts.into_iter().map(|(p, st)| (p.tx, st.expiry)).collect();
        }
        let _ = at;
        out.push(now);
    }
    Ok(out)
}

pub fn round(list: &List, at: u64) -> (Vec<Notice>, List, Vec<String>) {
    let mut next = list.clone();
    let mut notices = Vec::new();
    let mut said = Vec::new();
    for r in &list.reach {
        let idx: Vec<usize> = list.orders.iter().enumerate().filter(|(_, e)| e.chain == r.chain).map(|(i, _)| i).collect();
        if idx.is_empty() {
            continue;
        }
        let orders: Vec<&Entry> = idx.iter().map(|i| &list.orders[*i]).collect();
        let _action = eravon_chain::action::open(None);
        match read_now(r, &orders, at) {
            Ok(nows) => {
                for (i, now) in idx.iter().zip(nows) {
                    let (evs, n) = step(&list.orders[*i], &now, &list.sent, at);
                    notices.extend(told(&n, &evs, list.lang, list.all));
                    next.orders[*i] = n;
                }
            }
            Err(e) => said.push(format!("{}: {e}", r.chain)),
        }
    }
    next.orders.retain(|e| !e.ended);
    for f in next.flows.iter_mut().filter(|f| !f.rung && f.at <= at && judges()) {
        f.rung = true;
        notices.push(Notice { id: f.id.clone(), ev: None, title: f.title.clone(), body: f.say.clone().unwrap_or_else(|| crate::house::i18n::get(list.lang, Key::NoteClaimSoon).0) });
    }
    let mut owed = list.owed.clone();
    for n in notices {
        if !owed.iter().any(|o| o.id == n.id) {
            owed.push(n);
        }
    }
    next.owed = owed.clone();
    if !said.is_empty() {
        next.unread = said.clone();
    }
    (owed, next, said)
}

pub fn posted(list: &List, ids: &[String]) -> List {
    List { owed: list.owed.iter().filter(|n| !ids.contains(&n.id)).cloned().collect(), ..list.clone() }
}

pub fn left_behind(list: &List) -> Vec<Notice> {
    let mut out = list.owed.clone();
    if !list.unread.is_empty() {
        out.push(Notice { id: UNREAD_ID.to_string(), ev: None, title: crate::house::i18n::get(list.lang, Key::PhoneWatchUnread).0, body: crate::house::i18n::get(list.lang, Key::PhoneWatchUnreadNext).0 });
    }
    out
}

pub const UNREAD_ID: &str = "watch-unread";

impl crate::shell::Shell {
    pub(crate) fn lookout_landed(&mut self) {
        let Some(h) = self.desk.sh.buyer_home.as_ref() else { return };
        if h.reach.is_empty() {
            return;
        }
        let (me, all, at, lang) = (h.me.to_ascii_lowercase(), h.notify_all, crate::house::desk::wall_now(), crate::lang::lang());
        let (watched, reach, sent) = (h.watched.clone(), h.reach.clone(), h.sent.clone());
        let rung: Vec<String> = h.marks.iter().filter(|(_, _, sent)| *sent).map(|(k, _, _)| k.clone()).collect();
        let flows_now = h.flows_watch.clone();
        let file = self.desk.watch_at.as_ref().and_then(|(p, k)| read(p, k).ok()).filter(|l| l.me.eq_ignore_ascii_case(&me));
        let held = self.desk.lookout.take().filter(|(m, _)| *m == me).map(|(_, v)| v);
        let base = file.as_ref().map(|l| l.orders.clone()).or(held);
        let hashes: Vec<String> = sent.iter().map(|(_, h)| h.clone()).collect();
        let (mut entries, told) = advance(base.as_deref(), &watched, &hashes, at, lang, all);
        let read_on: Vec<u64> = reach.iter().map(|r| r.chain).collect();
        if let Some(b) = &base {
            entries.extend(b.iter().filter(|e| !read_on.contains(&e.chain)).cloned());
        }
        if crate::house::i18n::is_phone() {
            self.desk.queue_told(&me, &told);
        }
        if let Some((path, key)) = self.desk.watch_at.clone() {
            let mut reach = reach;
            reach.extend(file.iter().flat_map(|l| l.reach.iter()).filter(|r| !read_on.contains(&r.chain)).cloned());
            let sent = sent.iter().filter(|(i, _)| entries.iter().any(|e| e.instance.eq_ignore_ascii_case(i))).map(|(_, h)| h.clone()).collect();
            let flows = flows_merged(flows_now, file.as_ref().map_or(&[][..], |l| &l.flows[..]), &rung);
            let (owed, unread) = file.as_ref().map(|l| (l.owed.clone(), l.unread.clone())).unwrap_or_default();
            let list = List { me: me.clone(), lang, all, reach, orders: entries.clone(), sent, flows, owed, unread };
            if let Err(e) = write(&path, &key, &list) {
                self.desk.tr.push(crate::house::action::Action::Refresh, crate::house::mark::FEATURE, format!("守望单写不成:{e}"));
            }
        }
        self.desk.lookout = Some((me, entries));
    }

    pub(crate) fn watch_set(&mut self, path: &std::path::Path, key: Option<[u8; 32]>) -> Result<(), String> {
        match key {
            Some(k) => {
                match read(path, &k) {
                    Ok(l) => {
                        let behind = left_behind(&l);
                        if !behind.is_empty() {
                            self.desk.queue_told(&l.me, &behind);
                            write(path, &k, &List { owed: Vec::new(), unread: Vec::new(), ..l })?;
                        }
                    }
                    Err(_) => {
                        let me = crate::house::shell::current_key(&self.desk.data, crate::house::shell::Seat::Buyer).unwrap_or_default().to_ascii_lowercase();
                        let all = eravon_vault::store::read_global(&self.desk.data).is_ok_and(|g| g.notify_all);
                        let orders = self.desk.lookout.as_ref().filter(|(m, _)| *m == me).map(|(_, v)| v.clone()).unwrap_or_default();
                        let reach = self.desk.sh.buyer_home.as_ref().filter(|h| h.me.eq_ignore_ascii_case(&me)).map(|h| h.reach.clone()).unwrap_or_default();
                        let list = List { me, lang: crate::lang::lang(), all, reach, orders, sent: Vec::new(), flows: Vec::new(), owed: Vec::new(), unread: Vec::new() };
                        write(path, &k, &list)?;
                    }
                }
                self.desk.watch_at = Some((path.to_path_buf(), k));
                self.lookout_landed();
                self.spawn_bhome();
            }
            None => {
                self.desk.watch_at = None;
                drop_file(path);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_notice_id_reads_back_as_its_happening_and_order() {
        let e = entry();
        let n = told(&e, &[(Ev::Delivered, "0xd:0".to_string())], Lang::Zh, true);
        assert_eq!(about(&n[0].id), Some((Ev::Delivered, e.instance.to_ascii_lowercase())), "victim: a journey that reads which order a phone round told of and reads another");
        assert_eq!(about("flow-7"), None, "a flow's notice names no order");
    }

    fn log(name: &str, block: u64, tx: &str, args: &[&str]) -> Log {
        Log { name: name.to_string(), block, log_index: 0, tx: tx.to_string(), args: args.iter().map(|a| a.to_string()).collect() }
    }

    fn entry() -> Entry {
        Entry { chain: 1, instance: "0x00000000000000000000000000000000000000a7".into(), case_id: format!("0x{}", "11".repeat(32)), seller: "0x00000000000000000000000000000000000000b2".into(), from: 10, phase: 1, name: "精品文具钢笔".into(), acts: vec![Ev::Delivered, Ev::Offer], opened_tx: "0xopen".into(), ..Entry::default() }
    }

    fn evs(e: &Entry, now: Now) -> Vec<Ev> {
        step(e, &now, &["0xmine".to_string()], 100).0.into_iter().map(|(ev, _)| ev).collect()
    }

    #[test]
    fn each_of_the_fourteen_happenings_is_told_from_the_state_before_and_after() {
        let logs = |v: Vec<Log>| Now { logs: v, ..Now::default() };
        let fresh = Entry { phase: 0, opened_tx: String::new(), ..entry() };
        let cases: Vec<(Entry, Now, Vec<Ev>)> = vec![
            (fresh.clone(), logs(vec![log("Opened", 11, "0xseller", &[])]), vec![Ev::Opened]),
            (entry(), Now { seat: Some((1, 1_758_412_800)), ..Now::default() }, vec![Ev::Accepted]),
            (entry(), logs(vec![log("DrawArmed", 12, "0xredraw", &["1", "2"])]), vec![Ev::Redrawn]),
            (entry(), logs(vec![log("Refunded", 12, "0xr", &["1"])]), vec![Ev::NoTaker]),
            (entry(), logs(vec![log("Resigned", 12, "0xr", &["0", "0"])]), vec![Ev::NoTaker]),
            (entry(), logs(vec![log("Resigned", 12, "0xr", &["0", "3"])]), vec![Ev::NoTaker]),
            (entry(), logs(vec![log("DeliveryClaimed", 12, "0xd", &[])]), vec![Ev::Delivered]),
            (entry(), logs(vec![log("Refunded", 12, "0xr", &["3"]), log("Closed", 12, "0xr", &[])]), vec![Ev::SellerRefunded]),
            (entry(), logs(vec![log("Refunded", 12, "0xr", &["0"])]), vec![Ev::NotDelivered]),
            (fresh.clone(), logs(vec![log("Refunded", 12, "0xr", &["2"])]), vec![Ev::NotOpened]),
            (Entry { phase: 2, ..entry() }, logs(vec![log("Closed", 12, "0xadvance", &[])]), vec![Ev::Released]),
            (Entry { phase: 3, ..entry() }, Now { offers: vec![("0xpost".into(), 200)], ..Now::default() }, vec![Ev::Offer]),
            (Entry { phase: 3, ..entry() }, logs(vec![log("Settled", 12, "0xs", &[]), log("Closed", 12, "0xs", &[])]), vec![Ev::Settled]),
            (Entry { phase: 3, ..entry() }, logs(vec![log("Ruled", 12, "0xr", &[]), log("Closed", 12, "0xr", &[])]), vec![Ev::Ruled]),
            (Entry { phase: 3, ..entry() }, logs(vec![log("Lapsed", 12, "0xl", &[]), log("Closed", 12, "0xl", &[])]), vec![Ev::Lapsed]),
            (entry(), logs(vec![log("Resigned", 12, "0xr", &["0", "1"])]), vec![Ev::Resigned]),
            (Entry { phase: 3, ..entry() }, logs(vec![log("Resigned", 12, "0xr", &["0", "2"]), log("Lapsed", 13, "0xl", &[])]), vec![Ev::Resigned]),
        ];
        let mut covered: Vec<Ev> = Vec::new();
        for (e, now, want) in cases {
            let got = evs(&e, now.clone());
            assert_eq!(got, want, "victim: a buyer told the wrong thing, or nothing, while the app is shut: {now:?}");
            covered.extend(got);
        }
        for ev in Ev::ALL {
            assert!(covered.contains(&ev), "{ev:?} is told by some form");
        }
    }

    #[test]
    fn what_the_buyer_sent_and_what_was_already_told_are_not_told() {
        let e = Entry { phase: 0, opened_tx: String::new(), ..entry() };
        assert!(evs(&e, Now { logs: vec![log("Opened", 11, "0xMINE", &[])], ..Now::default() }).is_empty(), "victim: a buyer notified of the case they opened themselves");
        assert!(evs(&Entry { phase: 3, ..entry() }, Now { logs: vec![log("Settled", 12, "0xmine", &[])], ..Now::default() }).is_empty());
        assert!(evs(&entry(), Now { logs: vec![log("Confirmed", 12, "0xc", &[]), log("Closed", 12, "0xc", &[])], ..Now::default() }).is_empty(), "the buyer's own confirmation releases nothing to tell");
        assert!(evs(&entry(), Now { logs: vec![log("DeliveryClaimed", 9, "0xd", &[])], ..Now::default() }).is_empty(), "a block before the one last seen was told already");
        let (_, n) = step(&entry(), &Now { logs: vec![log("DeliveryClaimed", 12, "0xd", &[])], ..Now::default() }, &[], 100);
        assert!(step(&n, &Now { logs: vec![log("DeliveryClaimed", 12, "0xd", &[])], ..Now::default() }, &[], 100).0.is_empty(), "each happening once");
        let (_, n) = step(&Entry { phase: 3, ..entry() }, &Now { offers: vec![("0xpost".into(), 200)], ..Now::default() }, &[], 100);
        assert!(step(&n, &Now { offers: vec![("0xpost".into(), 200)], ..Now::default() }, &[], 100).0.is_empty());
        assert!(evs(&Entry { phase: 3, ..entry() }, Now { offers: vec![("0xold".into(), 50)], ..Now::default() }).is_empty(), "an offer already past its expiry");
    }

    #[test]
    fn whatever_follows_from_a_transaction_the_buyer_sent_is_not_told_and_the_same_from_another_is() {
        let forms: Vec<(Entry, Vec<Log>)> = vec![
            (Entry { phase: 0, opened_tx: String::new(), ..entry() }, vec![log("Refunded", 12, "TX", &["2"])]),
            (entry(), vec![log("Refunded", 12, "TX", &["0"]), log("Closed", 12, "TX", &[])]),
            (entry(), vec![log("Refunded", 12, "TX", &["1"]), log("Closed", 12, "TX", &[])]),
            (Entry { phase: 2, ..entry() }, vec![log("Disputed", 12, "TX", &[]), log("Lapsed", 12, "TX", &[]), log("Closed", 12, "TX", &[])]),
            (Entry { phase: 2, ..entry() }, vec![log("Closed", 12, "TX", &[])]),
            (Entry { phase: 3, ..entry() }, vec![log("Settled", 12, "TX", &[]), log("Closed", 12, "TX", &[])]),
        ];
        for (e, logs) in forms {
            let mine = step(&e, &Now { logs: logs.iter().map(|l| Log { tx: "0xmine".into(), ..l.clone() }).collect(), ..Now::default() }, &["0xMINE".to_string()], 100);
            assert!(mine.0.is_empty(), "victim: a buyer told by their phone what they just did themselves: {logs:?}");
            assert!(mine.1.ended || mine.1.phase == 3 || mine.1.from > 12, "the list still moves on");
            let theirs = step(&e, &Now { logs: logs.iter().map(|l| Log { tx: "0xother".into(), ..l.clone() }).collect(), ..Now::default() }, &["0xmine".to_string()], 100);
            assert!(!theirs.0.is_empty(), "the same happening sent by someone else is told: {logs:?}");
        }
    }

    #[test]
    fn only_what_needs_the_buyer_is_told_unless_all_is_asked() {
        let e = entry();
        let all: Vec<(Ev, String)> = Ev::ALL.iter().map(|ev| (*ev, "x".to_string())).collect();
        let act: Vec<Ev> = told(&e, &all, Lang::Zh, false).into_iter().filter_map(|n| n.ev).collect();
        assert_eq!(act, vec![Ev::Delivered, Ev::Offer], "victim: a buyer who asked only for what needs them");
        assert_eq!(told(&e, &all, Lang::Zh, true).len(), 14);
        let n = &told(&e, &[(Ev::Delivered, "0xd:0".to_string())], Lang::Zh, false)[0];
        assert_eq!((n.title.as_str(), n.body.as_str()), ("精品文具钢笔", "卖家已交付,请确认收货"));
        assert!(!n.body.contains(&e.instance) && !n.title.contains("0x"), "no order number on the notice");
        assert_eq!(told(&e, &[(Ev::Delivered, "0xd:0".to_string())], Lang::En, false)[0].body, "The seller delivered; please confirm receipt", "the language written into the list");
        let other = told(&Entry { instance: "0x00000000000000000000000000000000000000a8".into(), ..entry() }, &[(Ev::Delivered, "0xd:0".to_string())], Lang::Zh, false);
        assert_ne!(other[0].id, n.id, "two orders' same happening are two notices, not one overwritten");
    }

    #[test]
    fn an_order_ending_is_told_once_and_leaves_the_list_and_one_new_to_the_list_is_told_nothing_old() {
        let base = vec![Entry { phase: 3, ..entry() }];
        let ended = Seen { entry: entry(), now: Now { logs: vec![log("Ruled", 12, "0xr", &[]), log("Closed", 12, "0xr", &[])], ..Now::default() }, live: false };
        let (kept, told) = advance(Some(&base), &[ended], &[], 100, Lang::Zh, true);
        assert_eq!(told.iter().filter_map(|n| n.ev).collect::<Vec<_>>(), [Ev::Ruled], "victim: a buyer told nothing of the ruling because the order ended while the app was open");
        assert!(kept.is_empty(), "an ended order is read no more");
        let old = Entry { instance: "0x00000000000000000000000000000000000000a9".into(), ..entry() };
        let fresh = Seen { entry: old, now: Now { logs: vec![log("DeliveryClaimed", 12, "0xd", &[])], ..Now::default() }, live: true };
        let (kept, told) = advance(Some(&[]), &[fresh], &[], 100, Lang::Zh, true);
        assert!(told.is_empty() && kept.len() == 1 && kept[0].from > 12, "victim: a buyer switching the watch on and flooded with every order's past");
    }

    #[test]
    fn a_product_name_is_cut_at_the_tail_at_twelve_wide_or_twenty_four_narrow() {
        assert_eq!(tail_cut("精品文具钢笔"), "精品文具钢笔");
        assert_eq!(tail_cut("一二三四五六七八九十十一"), "一二三四五六七八九十十一", "exactly twelve stays");
        assert_eq!(tail_cut("一二三四五六七八九十十一十二"), "一二三四五六七八九十十一…");
        assert_eq!(tail_cut("abcdefghijklmnopqrstuvwx"), "abcdefghijklmnopqrstuvwx");
        assert_eq!(tail_cut("abcdefghijklmnopqrstuvwxyz"), "abcdefghijklmnopqrstuvwx…");
        let private = crate::house::i18n::get(Lang::Zh, Key::PlGoodsPrivate).0;
        assert_eq!(tail_cut(&private), private);
    }

    #[test]
    fn the_list_is_sealed_reads_back_and_opens_under_no_other_key() {
        let list = List { me: "0x00000000000000000000000000000000000000c1".into(), lang: Lang::En, all: true, reach: vec![Reach { chain: 11155111, nodes: vec!["https://a.example".into()], floor: 7, pace_ms: Some(12_000), logic: "0x00000000000000000000000000000000000000d1".into(), log_indexes: vec!["https://logs.example/sepolia".into()], seeded: Vec::new() }], orders: vec![entry()], sent: vec!["0xmine".into()], flows: Vec::new(), owed: Vec::new(), unread: Vec::new() };
        let key = [7u8; 32];
        let sealed = seal(&key, &list).expect("seals");
        assert!(!sealed.windows(6).any(|w| w == "钢笔".as_bytes()) && !String::from_utf8_lossy(&sealed).contains("0x000000000000000000000000000000000000a7"), "victim: anyone copying the phone's files reads which orders and goods are the buyer's");
        assert_eq!(open(&key, &sealed).expect("opens"), list);
        assert!(open(&[8u8; 32], &sealed).is_err());
        let dir = std::env::temp_dir().join(format!("ev-watch-{}", std::process::id()));
        let path = dir.join(LOGICAL);
        write(&path, &key, &list).expect("writes");
        assert_eq!(read(&path, &key).expect("reads"), list);
        drop_file(&path);
        assert!(!path.exists() && !path.with_extension("next").exists(), "switched off: nothing left on disk");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_in_flight_array_is_read_wide_and_old_lists_read_as_empty() {
        let base = List { me: "0x00000000000000000000000000000000000000c1".into(), lang: Lang::Zh, all: false, reach: Vec::new(), orders: Vec::new(), sent: Vec::new(), flows: Vec::new(), owed: Vec::new(), unread: Vec::new() };
        let old = base.bytes();
        assert!(!String::from_utf8_lossy(&old).contains("flows"), "a list with nothing in flight keeps the old form");
        assert_eq!(List::read(&old).expect("an old list reads").flows, Vec::new(), "victim: a phone updated over an old list that refuses it");
        let one = FlowWatch { id: "claim-f1-0".into(), at: 100, title: "Ada \u{b7} USDC".into(), rung: false, say: None };
        let mut new = String::from_utf8(List { flows: vec![one.clone()], ..base.clone() }.bytes()).expect("text");
        new = new.replace(r#""flows":["#, r#""flows":[{"id":7},"#);
        let read = List::read(new.as_bytes()).expect("a list with one bad item still reads");
        assert_eq!(read.flows, vec![one.clone()], "the bad item is dropped, the good one kept");
        let older = eravon_literals::json::read(new.as_bytes()).expect("json");
        assert!(older.get("orders").is_some() && older.get("v").is_some(), "an older app reads its own members and passes over the array");
        let (told, next, _) = round(&List { flows: vec![one.clone()], ..base.clone() }, 99);
        assert!(told.is_empty() && !next.flows[0].rung, "not before the expected time");
        let (told, next, _) = round(&next, 100);
        assert_eq!(told.len(), 1, "rings once at the expected time");
        assert_eq!(told[0].id, "claim-f1-0", "with the same id the foreground uses, so the system shows one");
        let (again, _, _) = round(&sent_all(&next, &told), 200);
        assert!(again.is_empty(), "victim: a person rung every fifteen minutes for one claim");
        let merged = flows_merged(vec![one.clone()], &next.flows, &[]);
        assert!(merged[0].rung, "the foreground rewrite keeps the rung mark from the old list");
        let merged = flows_merged(vec![one], &[], &["claim-f1-0".to_string()]);
        assert!(merged[0].rung, "and marks what the foreground already rang");
    }

    #[test]
    fn an_old_list_that_already_rang_a_crossing_rings_it_no_more_and_each_step_of_one_flow_rings_once() {
        let base = List { me: "0x00000000000000000000000000000000000000c1".into(), lang: Lang::Zh, all: false, reach: Vec::new(), orders: Vec::new(), sent: Vec::new(), flows: Vec::new(), owed: Vec::new(), unread: Vec::new() };
        let old = r#"{"all":false,"flows":[{"at":100,"id":"claim-f1-0","rung":true,"title":"USDC"}],"lang":"zh","me":"0x00000000000000000000000000000000000000c1","orders":[],"reach":[],"sent":[],"v":V}"#.replace("\"v\":V", &format!("\"v\":{V}"));
        let read = List::read(old.as_bytes()).expect("a list written before steps had their own ids reads");
        let kept = flows_merged(vec![FlowWatch { id: eravon_home::notes::claim_key("f1", eravon_literals::constants::FLOW_STEP_CLAIM), at: 100, title: "USDC".into(), rung: false, say: None }], &read.flows, &[]);
        let (told, _, _) = round(&List { flows: kept, ..base.clone() }, 500);
        assert!(told.is_empty(), "victim: one with a crossing in flight during the update, told the same thing a second time");
        let prove = FlowWatch { id: eravon_home::notes::claim_key("w1", eravon_literals::ethbridge::STEP_PROVE), at: 100, title: "ETH".into(), rung: false, say: Some("可证明".into()) };
        let finalize = FlowWatch { id: eravon_home::notes::claim_key("w1", eravon_literals::ethbridge::STEP_FINALIZE), at: 900, title: "ETH".into(), rung: false, say: Some("可领取".into()) };
        assert_ne!(prove.id, finalize.id);
        let list = List { flows: vec![prove, finalize], ..base };
        let (first, next, _) = round(&list, 100);
        assert_eq!((first.len(), first[0].body.as_str()), (1, "可证明"), "the step that is due rings with its own words");
        let (none, next, _) = round(&sent_all(&next, &first), 500);
        assert!(none.is_empty());
        let (second, next, _) = round(&next, 900);
        assert_eq!((second.len(), second[0].body.as_str()), (1, "可领取"), "victim: one waiting for the claim step whose proof already rang");
        let (again, _, _) = round(&sent_all(&next, &second), 2000);
        assert!(again.is_empty());
    }

    fn sent_all(l: &List, told: &[Notice]) -> List {
        posted(l, &told.iter().map(|n| n.id.clone()).collect::<Vec<_>>())
    }

    #[test]
    fn a_notice_the_system_did_not_show_is_owed_until_it_is_shown_and_an_unread_chain_is_kept_for_the_app() {
        let base = List { me: "0x00000000000000000000000000000000000000c1".into(), lang: Lang::Zh, all: false, reach: vec![Reach { chain: 31337, nodes: vec!["http://127.0.0.1:9".into()], floor: 0, pace_ms: None, logic: "0x00000000000000000000000000000000000000d1".into(), log_indexes: Vec::new(), seeded: Vec::new() }], orders: vec![Entry { chain: 31337, ..entry() }], sent: Vec::new(), flows: vec![FlowWatch { id: "claim-f1-0".into(), at: 100, title: "USDC".into(), rung: false, say: None }], owed: Vec::new(), unread: Vec::new() };
        let (told, next, said) = round(&base, 100);
        assert_eq!(told.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["claim-f1-0"]);
        assert!(!said.is_empty() && next.unread == said, "a chain that does not answer is kept in the list for the app to say");
        let back = List::read(&next.bytes()).expect("the list reads back");
        assert_eq!((back.owed.len(), back.unread.clone()), (1, said.clone()), "what was not shown and what was not read survive the write");
        let (again, next, _) = round(&back, 200);
        assert_eq!(again.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["claim-f1-0"], "victim: a buyer whose reminder the system blocked once and who is never told again");
        let shown = posted(&next, &["claim-f1-0".to_string()]);
        let (none, _, _) = round(&List { reach: Vec::new(), ..shown.clone() }, 300);
        assert!(none.is_empty(), "shown once, told no more");
        let behind = left_behind(&shown);
        assert_eq!(behind.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), [UNREAD_ID], "the app says once that the background could not read the chain");
        assert!(left_behind(&List { unread: Vec::new(), ..shown }).is_empty());
    }
}
