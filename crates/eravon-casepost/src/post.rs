use crate::book::{self, Find, Me, Session, Unwrapped};
use crate::event::Event;
use crate::hexs;
use crate::host::{said, Fan, Host, InTurn, Job, Known, Said, Set, Shelf, Store, Want};
use crate::json::{self as cj, Value};
use crate::letter::{self, Case, Draft, Letter, Line, Type};
use crate::member::{self, Members};
use crate::outbox::Outbox;
use std::sync::Mutex;

pub const E_NOT_SET_UP: &str = "E_MSG_NOT_SET_UP";
pub const E_OFF: &str = "E_MSG_OFF";
pub const E_NOT_CURRENT: &str = "E_MSG_NOT_CURRENT";
pub const E_CLOSED: &str = "E_MSG_CLOSED";
pub const E_EMPTY: &str = "E_MSG_EMPTY";
pub const E_UNSENT: &str = "E_MSG_UNSENT";
pub const E_NO_FILES: &str = "E_MSG_NO_FILES";
pub const E_NO_MESSAGE: &str = "E_MSG_NO_MESSAGE";
pub const E_NOT_FILE: &str = "E_MSG_NOT_FILE";
pub const E_NOT_MINE: &str = "E_MSG_NOT_MINE";
pub const E_STATION_HAVE: &str = "E_MSG_STATION_HAVE";
pub const E_STATION_NOT_IN: &str = "E_MSG_STATION_NOT_IN";
pub const E_STATION_LAST: &str = "E_MSG_STATION_LAST";
pub const E_CHAIN_UNREAD: &str = crate::host::UNREAD;
pub const E_STORE: &str = "E_MSG_STORE";
pub const E_ARGS: &str = "E_ARGS";

pub const SENDING: &str = "sending";
pub const DELIVERED: &str = "delivered";
pub const RECEIVED: &str = "received";
pub const FAILED: &str = "failed";
pub const NONE: &str = "none";
pub const OFF: &str = "off";
pub const CLOSED: &str = "closed";
pub const CONFLICT: &str = "conflict";
pub const STOPPED: &str = "stopped";
pub const NOT_CURRENT: &str = "notCurrent";
pub const NOT_MEMBER: &str = "notMember";

pub const WHY_JUDGE_CHANGED: &str = "judgeChanged";

pub const SEG: usize = 64;
pub const SELF_ID: &str = "post-self";
pub const SEEN_MAX: usize = 4096;
pub const CARD_FRESH_MS: u64 = 10 * 60 * 1000;

static WRITE: Mutex<()> = Mutex::new(());

pub fn guard() -> std::sync::MutexGuard<'static, ()> {
    WRITE.lock().unwrap_or_else(|p| p.into_inner())
}

fn no(name: &str, detail: impl std::fmt::Display) -> Said {
    (name.to_string(), detail.to_string())
}

pub fn case_record(c: &Case) -> String {
    let h = crate::file::sha256(format!("{}|{}|{}", c.chain, c.venue, c.case_id).as_bytes());
    format!("post-{}", hexs::lower(&h[..16]))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseRef {
    pub case: Case,
    pub title: String,
    pub seat: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivery {
    pub address: String,
    pub seat: String,
    pub state: String,
    pub why: Option<String>,
    pub stands_for: String,
}

impl Delivery {
    pub fn done(&self) -> bool {
        matches!(self.state.as_str(), DELIVERED | RECEIVED)
    }

    pub fn same_seat(&self, other: &Delivery) -> bool {
        match (self.stands_for.is_empty(), other.stands_for.is_empty()) {
            (false, false) => self.stands_for.eq_ignore_ascii_case(&other.stands_for),
            _ => self.address.eq_ignore_ascii_case(&other.address),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stored {
    pub seq: u64,
    pub got_at: u64,
    pub line: Line,
    pub letter: Event,
    pub keys: Vec<[u8; 32]>,
    pub from: String,
    pub mine: bool,
    pub stamp: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    pub owner: String,
    pub id: String,
    pub case: Option<Case>,
    pub seat: String,
    pub title: String,
    pub mute: bool,
    pub closed: bool,
    pub read: Vec<(String, u64)>,
    pub next: u64,
    pub entries: Vec<Stored>,
    pub out: Vec<(String, Vec<Delivery>)>,
    pub files: Vec<(String, String, Option<String>)>,
    pub members: Vec<(String, bool, u64)>,
    pub queued: Vec<String>,
    pub segs: usize,
    pub sealed: Vec<(String, Vec<u8>)>,
}

fn stored_value(s: &Stored) -> Value {
    Value::Obj(vec![
        ("seq".into(), Value::n(s.seq)),
        ("got".into(), Value::n(s.got_at)),
        ("line".into(), Value::Str(s.line.word())),
        ("letter".into(), s.letter.value()),
        ("keys".into(), Value::Arr(s.keys.iter().map(|k| Value::Str(hexs::lower(k))).collect())),
        ("from".into(), Value::s(&s.from)),
        ("mine".into(), Value::Bool(s.mine)),
        ("ms".into(), Value::n(s.stamp)),
    ])
}

fn stored_of(v: &Value) -> Option<Stored> {
    Some(Stored {
        seq: v.member("seq")?.u64()?,
        got_at: v.member("got")?.u64()?,
        line: Line::of(v.member("line")?.str()?)?,
        letter: Event::of(v.member("letter")?)?,
        keys: v.member("keys")?.arr()?.iter().map(|k| hexs::fixed::<32>(k.str()?)).collect::<Option<Vec<_>>>()?,
        from: v.member("from")?.str()?.to_string(),
        mine: v.member("mine")?.bool()?,
        stamp: v.member("ms").and_then(Value::u64).unwrap_or(0),
    })
}

fn delivery_value(d: &Delivery) -> Value {
    Value::Obj(vec![
        ("address".into(), Value::s(&d.address)),
        ("seat".into(), Value::s(&d.seat)),
        ("state".into(), Value::s(&d.state)),
        ("why".into(), d.why.clone().map_or(Value::Null, Value::Str)),
        ("for".into(), Value::s(&d.stands_for)),
    ])
}

fn delivery_of(d: &Value) -> Option<Delivery> {
    Some(Delivery {
        address: d.member("address")?.str()?.into(),
        seat: d.member("seat")?.str()?.into(),
        state: d.member("state")?.str()?.into(),
        why: d.member("why").and_then(Value::str).map(str::to_string),
        stands_for: d.member("for").and_then(Value::str).unwrap_or_default().to_string(),
    })
}

fn deliveries_value(out: &[(String, Vec<Delivery>)]) -> Value {
    Value::Arr(out.iter().map(|(id, ds)| Value::Obj(vec![("id".into(), Value::s(id)), ("to".into(), Value::Arr(ds.iter().map(delivery_value).collect()))])).collect())
}

fn deliveries_of(v: &Value) -> Option<Vec<(String, Vec<Delivery>)>> {
    v.arr()?.iter().map(|x| Some((x.member("id")?.str()?.to_string(), x.member("to")?.arr()?.iter().map(delivery_of).collect::<Option<Vec<_>>>()?))).collect()
}

fn field<'a>(fields: &'a [(String, String)], k: &str) -> Option<&'a str> {
    fields.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
}

fn sealed_part(id: &str) -> String {
    format!("ct-{}", id.get(..32).unwrap_or(id))
}

pub fn load(st: &dyn Store, owner: &str, id: &str) -> Result<Option<Book>, Said> {
    let Some(fields) = st.fields(owner, Shelf::Post, id)? else { return Ok(None) };
    let f = |k: &str| field(&fields, k).unwrap_or_default().to_string();
    let n = |k: &str| field(&fields, k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let case = Case::new(n("chain"), &f("venue"), &f("case"));
    let segs = n("segs") as usize;
    let mut entries = Vec::new();
    for i in 0..segs {
        let bytes = st.part(owner, Shelf::Post, id, &format!("seg-{i}"))?.ok_or_else(|| no(E_STORE, format!("segment {i} of {id} is missing")))?;
        let v = cj::parse(&bytes).ok_or_else(|| no(E_STORE, format!("segment {i} of {id} does not read")))?;
        for x in v.arr().unwrap_or_default() {
            entries.push(stored_of(x).ok_or_else(|| no(E_STORE, format!("an entry of {id} does not read")))?);
        }
    }
    let part = |name: &str| st.part(owner, Shelf::Post, id, name).ok().flatten().and_then(|b| cj::parse(&b));
    let out = part("out").and_then(|v| deliveries_of(&v)).unwrap_or_default();
    let files = part("files").and_then(|v| v.arr().map(|a| a.iter().filter_map(|x| Some((x.member("id")?.str()?.to_string(), x.member("state")?.str()?.to_string(), x.member("path").and_then(Value::str).map(str::to_string)))).collect())).unwrap_or_default();
    let members = part("members").and_then(|v| v.arr().map(|a| a.iter().filter_map(|x| Some((x.member("address")?.str()?.to_string(), x.member("closed")?.bool()?, x.member("at")?.u64()?))).collect())).unwrap_or_default();
    let queued = part("queued").and_then(|v| v.str_list()).unwrap_or_default();
    let read = fields.iter().filter_map(|(k, v)| Some((k.strip_prefix("read:")?.to_string(), v.parse().ok()?))).collect();
    Ok(Some(Book { owner: owner.into(), id: id.into(), case, seat: f("seat"), title: f("title"), mute: f("mute") == "1", closed: f("closed") == "1", read, next: n("next"), entries, out, files, members, queued, segs, sealed: Vec::new() }))
}

pub fn fresh(owner: &str, c: &CaseRef) -> Book {
    Book { owner: owner.into(), id: case_record(&c.case), case: Some(c.case.clone()), seat: c.seat.clone(), title: c.title.clone(), next: 1, ..Book::default() }
}

impl Book {
    pub fn has(&self, id: &[u8; 32]) -> bool {
        self.entries.iter().any(|e| e.letter.id == *id)
    }

    pub fn entry(&self, id: &str) -> Option<&Stored> {
        self.entries.iter().find(|e| e.letter.id_hex() == id)
    }

    pub fn next_at(&self, now: u64) -> u64 {
        self.entries.iter().filter(|e| e.mine).map(|e| e.letter.created_at.saturating_add(1)).max().unwrap_or(0).max(now)
    }

    pub fn push(&mut self, line: Line, letter: Event, keys: Vec<[u8; 32]>, from: &str, mine: bool, now: u64, stamp: u64) -> u64 {
        let seq = self.next.max(1);
        self.next = seq + 1;
        self.entries.push(Stored { seq, got_at: now, line, letter, keys, from: from.to_ascii_lowercase(), mine, stamp });
        seq
    }

    pub fn read_of(&self, line: &Line) -> u64 {
        self.read.iter().find(|(l, _)| *l == line.word()).map_or(0, |(_, n)| *n)
    }

    pub fn set_read(&mut self, line: &Line, through: u64) {
        let w = line.word();
        match self.read.iter_mut().find(|(l, _)| *l == w) {
            Some(x) => x.1 = x.1.max(through),
            None => self.read.push((w, through)),
        }
    }

    pub fn deliveries(&self, id: &str) -> Vec<Delivery> {
        self.out.iter().find(|(i, _)| i == id).map(|(_, d)| d.clone()).unwrap_or_default()
    }

    pub fn set_deliveries(&mut self, id: &str, d: Vec<Delivery>) {
        match self.out.iter_mut().find(|(i, _)| i == id) {
            Some(x) => x.1 = d,
            None => self.out.push((id.to_string(), d)),
        }
    }

    pub fn land(&mut self, id: &str, row: Delivery) {
        let mut ds = self.deliveries(id);
        match ds.iter_mut().find(|d| d.same_seat(&row)) {
            Some(d) if d.state == RECEIVED && row.state == DELIVERED => {}
            Some(d) => *d = row,
            None => ds.push(row),
        }
        self.set_deliveries(id, ds);
    }

    pub fn sending(&self, id: &str) -> bool {
        self.queued.iter().any(|q| q == id) || self.deliveries(id).iter().any(|d| d.state == SENDING)
    }

    pub fn file_state(&self, id: &str) -> (String, Option<String>) {
        self.files.iter().find(|(i, _, _)| i == id).map(|(_, s, p)| (s.clone(), p.clone())).unwrap_or_else(|| ("new".into(), None))
    }

    pub fn set_file(&mut self, id: &str, state: &str, path: Option<String>) {
        self.files.retain(|(i, _, _)| i != id);
        self.files.push((id.to_string(), state.to_string(), path));
    }

    pub fn member_closed(&self, address: &str) -> bool {
        self.members.iter().find(|(a, _, _)| a.eq_ignore_ascii_case(address)).is_some_and(|(_, c, _)| *c)
    }

    pub fn set_member(&mut self, address: &str, closed: bool, at: u64) {
        let a = address.to_ascii_lowercase();
        match self.members.iter_mut().find(|(x, _, _)| *x == a) {
            Some(m) if m.2 > at => {}
            Some(m) => {
                m.1 = closed;
                m.2 = at;
            }
            None => self.members.push((a, closed, at)),
        }
    }

    pub fn save(&mut self, st: &dyn Store) -> Result<(), Said> {
        let c = self.case.clone().ok_or_else(|| no(E_STORE, "a record without its case"))?;
        let segs = self.entries.len().div_ceil(SEG).max(1);
        let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
        let from = self.segs.saturating_sub(1);
        for i in from..segs {
            let chunk: Vec<Value> = self.entries.iter().skip(i * SEG).take(SEG).map(stored_value).collect();
            parts.push((format!("seg-{i}"), cj::wire(&Value::Arr(chunk)).into_bytes()));
        }
        parts.push(("out".into(), cj::wire(&deliveries_value(&self.out)).into_bytes()));
        parts.push(("files".into(), cj::wire(&Value::Arr(self.files.iter().map(|(i, s, p)| Value::Obj(vec![("id".into(), Value::s(i)), ("state".into(), Value::s(s)), ("path".into(), p.clone().map_or(Value::Null, Value::Str))])).collect())).into_bytes()));
        parts.push(("members".into(), cj::wire(&Value::Arr(self.members.iter().map(|(a, c, t)| Value::Obj(vec![("address".into(), Value::s(a)), ("closed".into(), Value::Bool(*c)), ("at".into(), Value::n(*t))])).collect())).into_bytes()));
        parts.push(("queued".into(), cj::wire(&Value::Arr(self.queued.iter().map(|q| Value::s(q)).collect())).into_bytes()));
        parts.extend(std::mem::take(&mut self.sealed).into_iter().map(|(id, b)| (sealed_part(&id), b)));
        let mut fields = vec![
            ("chain".to_string(), c.chain.to_string()),
            ("venue".to_string(), c.venue.clone()),
            ("case".to_string(), c.case_id.clone()),
            ("seat".to_string(), self.seat.clone()),
            ("title".to_string(), self.title.clone()),
            ("mute".to_string(), if self.mute { "1" } else { "0" }.to_string()),
            ("closed".to_string(), if self.closed { "1" } else { "0" }.to_string()),
            ("next".to_string(), self.next.to_string()),
            ("segs".to_string(), segs.to_string()),
        ];
        fields.extend(self.read.iter().map(|(l, n)| (format!("read:{l}"), n.to_string())));
        st.put(&self.owner, Shelf::Post, &self.id, &fields, &parts)?;
        self.segs = segs;
        Ok(())
    }
}

pub fn is_book(name: &str) -> bool {
    name.starts_with("post-") && name != SELF_ID
}

pub fn books(st: &dyn Store, owner: &str) -> Result<Vec<Book>, Said> {
    let mut out = Vec::new();
    for id in st.names(owner, Shelf::Post)?.into_iter().filter(|n| is_book(n)) {
        if let Some(b) = load(st, owner, &id)? {
            out.push(b);
        }
    }
    Ok(out)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub address: String,
    pub key: [u8; 32],
    pub inbox: Vec<String>,
    pub files: Vec<String>,
    pub at: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mine {
    pub since: u64,
    pub marks: Vec<(String, u64)>,
    pub published: Vec<(String, u64)>,
    pub seen: Vec<String>,
    pub wait: Vec<(Event, u64)>,
    pub refused: Vec<String>,
    pub cards: Vec<Card>,
}

fn card_value(c: &Card) -> Value {
    let list = |v: &[String]| Value::Arr(v.iter().map(|u| Value::s(u)).collect());
    Value::Obj(vec![("address".into(), Value::s(&c.address)), ("key".into(), Value::Str(hexs::lower(&c.key))), ("inbox".into(), list(&c.inbox)), ("files".into(), list(&c.files)), ("at".into(), Value::n(c.at))])
}

fn card_of(v: &Value) -> Option<Card> {
    Some(Card {
        address: v.member("address")?.str()?.to_string(),
        key: hexs::fixed::<32>(v.member("key")?.str()?)?,
        inbox: v.member("inbox")?.str_list()?,
        files: v.member("files")?.str_list()?,
        at: v.member("at")?.u64()?,
    })
}

fn waited_of(v: &Value) -> Option<(Event, u64)> {
    match v.member("ev") {
        Some(e) => Some((Event::of(e)?, v.member("ms").and_then(Value::u64).unwrap_or(0))),
        None => Some((Event::of(v)?, 0)),
    }
}

pub fn mine_of(st: &dyn Store, owner: &str) -> Mine {
    let Ok(Some(fields)) = st.fields(owner, Shelf::Post, SELF_ID) else { return Mine::default() };
    let part = |n: &str| st.part(owner, Shelf::Post, SELF_ID, n).ok().flatten().and_then(|b| cj::parse(&b));
    Mine {
        since: field(&fields, "since").and_then(|v| v.parse().ok()).unwrap_or(0),
        published: fields.iter().filter_map(|(k, v)| Some((k.strip_prefix("pub:")?.to_string(), v.parse().ok()?))).collect(),
        marks: fields.iter().filter_map(|(k, v)| Some((k.strip_prefix("mark:")?.to_string(), v.parse().ok()?))).collect(),
        seen: part("seen").and_then(|v| v.str_list()).unwrap_or_default(),
        wait: part("wait").and_then(|v| v.arr().map(|a| a.iter().filter_map(waited_of).collect())).unwrap_or_default(),
        refused: part("refused").and_then(|v| v.str_list()).unwrap_or_default(),
        cards: part("cards").and_then(|v| v.arr().map(|a| a.iter().filter_map(card_of).collect())).unwrap_or_default(),
    }
}

fn told_key(owner: &str, url: &str) -> String {
    format!("{} {url}", owner.to_ascii_lowercase())
}

impl Mine {
    pub fn mark_of(&self, url: &str) -> u64 {
        self.marks.iter().find(|(u, _)| u == url).map_or(self.since, |(_, t)| *t)
    }

    pub fn answered(&mut self, urls: &[String], now: u64) {
        for u in urls {
            match self.marks.iter_mut().find(|(x, _)| x == u) {
                Some(m) => m.1 = now,
                None => self.marks.push((u.clone(), now)),
            }
        }
    }

    pub fn told_at(&self, owner: &str, url: &str) -> Option<u64> {
        let k = told_key(owner, url);
        self.published.iter().find(|(r, _)| *r == k).map(|(_, t)| *t)
    }

    pub fn told(&mut self, owner: &str, url: &str, now: u64) {
        let k = told_key(owner, url);
        self.published.retain(|(r, _)| *r != k && r != url);
        self.published.push((k, now));
    }

    pub fn card(&self, address: &str, stamp: u64) -> Option<&Card> {
        self.cards.iter().find(|c| c.address.eq_ignore_ascii_case(address) && stamp.saturating_sub(c.at) <= CARD_FRESH_MS)
    }

    pub fn keep_card(&mut self, c: Card) {
        self.cards.retain(|x| !x.address.eq_ignore_ascii_case(&c.address));
        self.cards.push(c);
    }
}

pub fn save_mine(st: &dyn Store, owner: &str, m: &Mine) -> Result<(), Said> {
    let mut fields = vec![("since".to_string(), m.since.to_string())];
    fields.extend(m.published.iter().map(|(r, t)| (format!("pub:{r}"), t.to_string())));
    fields.extend(m.marks.iter().map(|(r, t)| (format!("mark:{r}"), t.to_string())));
    let seen: Vec<Value> = m.seen.iter().rev().take(SEEN_MAX).rev().map(|s| Value::s(s)).collect();
    let parts = vec![
        ("seen".to_string(), cj::wire(&Value::Arr(seen)).into_bytes()),
        ("wait".to_string(), cj::wire(&Value::Arr(m.wait.iter().map(|(e, ms)| Value::Obj(vec![("ev".into(), e.value()), ("ms".into(), Value::n(*ms))])).collect())).into_bytes()),
        ("refused".to_string(), cj::wire(&Value::Arr(m.refused.iter().map(|s| Value::s(s)).collect())).into_bytes()),
        ("cards".to_string(), cj::wire(&Value::Arr(m.cards.iter().map(card_value).collect())).into_bytes()),
    ];
    st.put(owner, Shelf::Post, SELF_ID, &fields, &parts)
}

fn change_mine(st: &dyn Store, owner: &str, f: impl FnOnce(&mut Mine)) -> Result<(), Said> {
    let _g = guard();
    let mut m = mine_of(st, owner);
    f(&mut m);
    save_mine(st, owner, &m)
}

pub fn directory() -> Vec<String> {
    crate::table::stations().directory
}

pub fn defaults() -> Set {
    let s = crate::table::stations();
    Set { on: true, inbox: s.inbox, files: s.files }
}


pub fn need_on(h: &dyn Host) -> Result<Set, Said> {
    match h.set() {
        None => Err(no(E_NOT_SET_UP, "case messages are not set up on this machine")),
        Some(p) if !p.on => Err(no(E_OFF, "receiving case messages is turned off")),
        Some(p) => Ok(p),
    }
}

pub enum Stand {
    Yes,
    HandedOver(String),
    NotYet,
    Unread(Said),
}


pub fn stands(h: &dyn Host, owner: &str, chain: u64, since: u64) -> Stand {
    match h.current(owner, chain, since) {
        Known::Is(f) if f.value.eq_ignore_ascii_case(owner) => Stand::Yes,
        Known::Is(f) => Stand::HandedOver(f.value),
        Known::NotYet => {
            h.ask(owner, &Want::Current(chain));
            Stand::NotYet
        }
        Known::No(s) => Stand::Unread(s),
    }
}

pub fn role_word(m: &Members, address: &str) -> String {
    match m.roles_of(address).first() {
        Some(member::Role::Party(0)) => "buyer".into(),
        Some(member::Role::Party(_)) => "seller".into(),
        Some(member::Role::Judge) => "judge".into(),
        None => String::new(),
    }
}

pub fn line_of(word: &str, m: &Members, me: &str) -> Result<Line, Said> {
    match word {
        "all" | "group" => Ok(Line::Group),
        "judge" => {
            let mine = m.parties.iter().find(|p| p.address.eq_ignore_ascii_case(me) || p.stands_for.eq_ignore_ascii_case(me)).map(|p| p.stands_for.clone());
            mine.map(Line::Party).ok_or_else(|| no(E_ARGS, "--line judge is a party's line; a judge picks the party's address"))
        }
        w => Line::of(&w.to_ascii_lowercase()).filter(|l| m.lines().contains(l)).ok_or_else(|| no(E_ARGS, format!("--line takes all, judge or a party's address: {w}"))),
    }
}

pub struct Out {
    pub id: String,
    pub seq: u64,
    pub to: Vec<Delivery>,
}

impl Out {
    pub fn handed_over(&self) -> bool {
        !self.to.is_empty() && self.to.iter().all(|d| d.state == NOT_CURRENT)
    }

    pub fn reached(&self) -> bool {
        self.to.iter().any(Delivery::done)
    }
}

pub enum Sent {
    Done(Out),
    Pending(Out),
}

impl Sent {
    pub fn out(self) -> Out {
        match self {
            Sent::Done(o) | Sent::Pending(o) => o,
        }
    }
}

fn targets_of(inbox: &[String]) -> Vec<String> {
    if inbox.is_empty() { directory() } else { book::targets(&directory(), inbox) }
}

fn closed_out(book: &Book, address: &str) -> bool {
    book.member_closed(address)
}


pub fn why_word(name: &str) -> String {
    match name {
        crate::refuse::FILES_MEDIA => "filesMedia",
        crate::refuse::TOO_LARGE => "tooLarge",
        crate::refuse::FILES_TOO_LARGE => "filesTooLarge",
        crate::refuse::FILES_REFUSED => "filesRefused",
        crate::refuse::FILES_DOWN => "filesDown",
        crate::refuse::AUTH_REFUSED => "authRefused",
        crate::refuse::RELAY_REFUSED => "relayRefused",
        _ => "relayDown",
    }
    .to_string()
}

fn row(m: &Members, x: &member::Member, state: &str) -> Delivery {
    Delivery { address: x.address.clone(), seat: role_word(m, &x.address), state: state.into(), why: None, stands_for: x.stands_for.clone() }
}

fn rows_on(m: &Members, line: &Line, owner: &str, book: &Book) -> Vec<Delivery> {
    m.on(line).into_iter().filter(|x| !x.address.eq_ignore_ascii_case(owner)).map(|x| row(m, x, if closed_out(book, &x.address) { CLOSED } else { SENDING })).collect()
}

pub enum Landing {
    Row { id: String, row: Delivery, card: Option<Card> },
    Own { id: String, ok: bool },
}

struct Reach {
    letter: Event,
    keys: Vec<[u8; 32]>,
    comm: [u8; 32],
    now: u64,
    dir: Vec<String>,
}

impl Drop for Reach {
    fn drop(&mut self) {
        self.comm.iter_mut().for_each(|b| *b = 0);
    }
}

fn reach_one(r: &Reach, id: &str, mut d: Delivery, stamp: u64) -> Landing {
    let mut s = Session::directory(&r.dir, r.now);
    let f = s.find(&d.address);
    s.close();
    let c = match f {
        Find::Open { key, inbox, files } => Card { address: d.address.clone(), key, inbox, files, at: stamp },
        Find::Off { key } => {
            d.state = OFF.into();
            d.why = None;
            let c = Card { address: d.address.clone(), key, inbox: Vec::new(), files: Vec::new(), at: stamp };
            return Landing::Row { id: id.to_string(), row: d, card: Some(c) };
        }
        Find::NotSetUp => {
            d.state = NONE.into();
            d.why = None;
            return Landing::Row { id: id.to_string(), row: d, card: None };
        }
        Find::Unreachable => {
            d.state = FAILED.into();
            d.why = Some("relayDown".into());
            return Landing::Row { id: id.to_string(), row: d, card: None };
        }
        Find::Conflict => {
            d.state = CONFLICT.into();
            d.why = None;
            return Landing::Row { id: id.to_string(), row: d, card: None };
        }
    };
    let sent = book::deliver(&r.letter, &r.keys, &c.key, &targets_of(&c.inbox), &r.comm, r.now);
    let (state, why) = match &sent {
        Ok(s) if s.delivered() => (DELIVERED, None),
        Ok(s) => (FAILED, Some(why_word(s.why().map(|x| x.name).unwrap_or(crate::refuse::RELAY_DOWN)))),
        Err(x) => (FAILED, Some(why_word(x.name))),
    };
    d.state = state.into();
    d.why = why;
    Landing::Row { id: id.to_string(), row: d, card: Some(c) }
}

fn jobs_for(r: &std::sync::Arc<Reach>, id: &str, rows: Vec<Delivery>, own: Option<Vec<String>>, stamp: u64) -> Vec<Job> {
    let mut jobs: Vec<Job> = Vec::new();
    for d in rows {
        let (r, id) = (r.clone(), id.to_string());
        jobs.push(Box::new(move || reach_one(&r, &id, d, stamp)));
    }
    if let Some(mine) = own {
        let (r, id) = (r.clone(), id.to_string());
        jobs.push(Box::new(move || {
            let me = crate::event::xonly(&r.comm).ok();
            let ok = me.is_some_and(|k| book::deliver(&r.letter, &r.keys, &k, &mine, &r.comm, r.now).is_ok_and(|s| s.delivered()));
            Landing::Own { id, ok }
        }));
    }
    jobs
}

fn land(h: &dyn Host, owner: &str, c: &CaseRef, l: Landing) {
    match l {
        Landing::Row { id, row, card } => {
            {
                let _g = guard();
                if let Ok(mut b) = load(h, owner, &case_record(&c.case)).map(|b| b.unwrap_or_else(|| fresh(owner, c))) {
                    b.land(&id, row);
                    let _ = b.save(h);
                }
            }
            if let Some(card) = card {
                let _ = change_mine(h, owner, |m| m.keep_card(card));
            }
        }
        Landing::Own { .. } => {}
    }
}

fn settle_rows(h: &dyn Host, owner: &str, c: &CaseRef, id: &str, f: impl FnOnce(&mut Book)) -> Result<Book, Said> {
    let _g = guard();
    let mut b = load(h, owner, &case_record(&c.case))?.unwrap_or_else(|| fresh(owner, c));
    f(&mut b);
    b.save(h)?;
    let _ = id;
    Ok(b)
}

fn out_of(b: &Book, id: &str) -> Out {
    Out { id: id.to_string(), seq: b.entry(id).map_or(0, |e| e.seq), to: b.deliveries(id) }
}

fn file_of(name: &str, plain: &[u8], servers: &[String]) -> Result<(letter::Blob, [u8; 32], Vec<u8>), Said> {
    let name = crate::file::name_for(name).map_err(said)?;
    let s = crate::file::seal(plain).map_err(said)?;
    let urls = book::planned_urls(&s.x, servers);
    if urls.is_empty() {
        return Err(no(E_NO_FILES, "no file server address can be reached"));
    }
    let blob = letter::Blob { name, x: s.x, ox: s.ox, bytes: s.ct.len() as u64, key_hash: crate::file::sha256(&s.key), nonce: s.nonce, urls };
    Ok((blob, s.key, s.ct))
}

pub struct Entry {
    pub kind: Type,
    pub line: String,
    pub text: String,
    pub file: Option<(String, Vec<u8>)>,
    pub replies: Option<(Event, Vec<[u8; 32]>, Option<String>)>,
    pub only: Option<String>,
}

impl Entry {
    pub fn note(line: &str, text: &str, file: Option<(String, Vec<u8>)>) -> Entry {
        Entry { kind: if file.is_some() { Type::File } else { Type::Note }, line: line.to_string(), text: text.to_string(), file, replies: None, only: None }
    }
}

fn facts_now(h: &dyn Host, owner: &str, case: &Case, since: u64) -> Result<Option<Members>, Said> {
    match h.facts(owner, case, since) {
        Known::Is(f) => Ok(Some(f.value)),
        Known::NotYet => {
            h.ask(owner, &Want::Case(case.clone()));
            Ok(None)
        }
        Known::No(s) => Err(s),
    }
}

pub fn enter(h: &dyn Host, owner: &str, c: &CaseRef, e: Entry) -> Result<Out, Said> {
    let now = h.now();
    let stamp = h.stamp();
    let set = need_on(h)?;
    if e.kind == Type::Note && e.text.trim().is_empty() {
        return Err(no(E_EMPTY, "the message is empty"));
    }
    if e.text.len() > crate::TEXT_MAX {
        return Err(no(crate::refuse::TOO_LONG, format!("{} bytes; send a longer text as a file", e.text.len())));
    }
    if e.file.is_some() && set.files.is_empty() {
        return Err(no(E_NO_FILES, "no file server is set"));
    }
    let m = facts_now(h, owner, &c.case, 0)?.ok_or_else(|| no(E_CHAIN_UNREAD, format!("the members of order {} are not read yet on this machine", c.case.venue)))?;
    let line = line_of(&e.line, &m, owner)?;
    if matches!(line, Line::Party(_)) && m.judges.is_empty() {
        return Err(said(crate::Refusal::new(crate::refuse::LINE_ALONE, "no judge has a seat yet; the judge line has only one member")));
    }
    let me = Me::of(h, owner)?;
    let mut d = Draft::new(&c.case, &line, e.kind);
    d.content = e.text.clone();
    let mut keys = Vec::new();
    let mut sealed = None;
    if let Some((name, bytes)) = &e.file {
        let (blob, k, ct) = file_of(name, bytes, &set.files)?;
        d.blobs = vec![blob];
        keys.push(k);
        sealed = Some(ct);
    }
    if let Some((s, got, manifest)) = &e.replies {
        d.replies = Some(s.id);
        d.got = got.clone();
        d.manifest = manifest.clone();
    }
    let _g = guard();
    let mut b = load(h, owner, &case_record(&c.case))?.unwrap_or_else(|| fresh(owner, c));
    if b.closed && !matches!(e.kind, Type::Closed | Type::Opened) {
        return Err(no(E_CLOSED, "receiving is closed for this order"));
    }
    let cards = mine_of(h, owner);
    let mut rows = rows_on(&m, &line, owner, &b);
    if let Some(o) = &e.only {
        rows.retain(|r| r.address.eq_ignore_ascii_case(o));
    }
    d.to = rows.iter().filter(|r| r.state == SENDING).filter_map(|r| cards.card(&r.address, stamp).map(|c| c.key)).chain(std::iter::once(me.key)).collect();
    let letter = d.sign(&me.comm, b.next_at(now)).map_err(said)?;
    if crate::wrap::inner(&letter, &keys).len() > crate::TEXT_MAX {
        return Err(no(crate::refuse::TOO_LONG, "the message passes the bound of one message; send it as a file"));
    }
    let id = letter.id_hex();
    let seq = b.push(line, letter, keys, owner, true, now, stamp);
    b.set_deliveries(&id, rows.clone());
    b.queued.push(id.clone());
    if let Some(ct) = sealed {
        b.sealed.push((id.clone(), ct));
    }
    kept(h, &mut b)?;
    Ok(Out { id, seq, to: rows })
}

fn kept(h: &dyn Host, b: &mut Book) -> Result<(), Said> {
    b.save(h)
}


fn mark_rows(h: &dyn Host, owner: &str, c: &CaseRef, id: &str, state: &str, why: Option<&str>) -> Result<Book, Said> {
    settle_rows(h, owner, c, id, |b| {
        let mut ds = b.deliveries(id);
        for d in ds.iter_mut().filter(|d| !d.done()) {
            d.state = state.into();
            d.why = why.map(str::to_string);
        }
        if ds.is_empty() {
            ds.push(Delivery { address: String::new(), seat: String::new(), state: state.into(), why: why.map(str::to_string), stands_for: String::new() });
        }
        b.set_deliveries(id, ds);
        b.queued.retain(|q| q != id);
    })
}

fn upload_first(h: &dyn Host, owner: &str, c: &CaseRef, id: &str, set: &Set, me: &Me) -> Result<Option<Book>, Said> {
    let record = case_record(&c.case);
    let Some(ct) = h.part(owner, Shelf::Post, &record, &sealed_part(id))?.filter(|ct| !ct.is_empty()) else { return Ok(None) };
    let _moving = crate::moving::under(id.to_string());
    if let Err(r) = book::put_sealed(&ct, &set.files, &me.comm, h.now()) {
        let w = why_word(r.name);
        return mark_rows(h, owner, c, id, FAILED, Some(&w)).map(Some);
    }
    let _g = guard();
    if let Some(mut b) = load(h, owner, &record)? {
        b.sealed.push((id.to_string(), Vec::new()));
        b.save(h)?;
    }
    Ok(None)
}

#[allow(clippy::too_many_arguments)]
fn reach_rows(h: &dyn Host, owner: &str, c: &CaseRef, id: &str, e: &Stored, m: &Members, me: &Me, pick: &dyn Fn(&Delivery) -> bool, own: Option<Vec<String>>, fan: &dyn Fan) -> Result<Book, Said> {
    let b = book_of(h, owner, c)?;
    let rows = b.deliveries(id);
    let mut todo: Vec<Delivery> = Vec::new();
    let mut settled: Vec<Delivery> = Vec::new();
    for r in rows.iter().filter(|r| pick(r)) {
        match seat_member(m, r) {
            Some(x) if closed_out(&b, &x.address) => {
                let mut d = row(m, x, CLOSED);
                d.seat = r.seat.clone();
                settled.push(d);
            }
            Some(x) => {
                let mut d = row(m, x, SENDING);
                d.seat = r.seat.clone();
                todo.push(d);
            }
            None => {
                let mut d = r.clone();
                d.state = STOPPED.into();
                d.why = Some(WHY_JUDGE_CHANGED.into());
                settled.push(d);
            }
        }
    }
    let replaced: Vec<Delivery> = rows.iter().filter(|r| pick(r)).cloned().collect();
    settle_rows(h, owner, c, id, |b| {
        let mut ds: Vec<Delivery> = b.deliveries(id).into_iter().filter(|d| !replaced.iter().any(|r| r == d)).collect();
        ds.extend(settled.iter().cloned());
        ds.extend(todo.iter().cloned());
        b.set_deliveries(id, ds);
    })?;
    let stamp = h.stamp();
    let reach = std::sync::Arc::new(Reach { letter: e.letter.clone(), keys: e.keys.clone(), comm: me.comm, now: h.now(), dir: directory() });
    fan.all(jobs_for(&reach, id, todo, own, stamp), &mut |l| land(h, owner, c, l));
    settle_rows(h, owner, c, id, |b| b.queued.retain(|q| q != id))
}

pub fn deliver(h: &dyn Host, owner: &str, c: &CaseRef, id: &str, fan: &dyn Fan) -> Result<Sent, Said> {
    let set = need_on(h)?;
    let b = book_of(h, owner, c)?;
    let e = b.entry(id).cloned().ok_or_else(|| no(E_NO_MESSAGE, id))?;
    if !e.mine {
        return Err(no(E_NOT_MINE, id));
    }
    let signer = if e.from.is_empty() { owner } else { e.from.as_str() };
    match stands(h, signer, c.case.chain, e.stamp) {
        Stand::Yes => {}
        Stand::NotYet => return Ok(Sent::Pending(out_of(&b, id))),
        Stand::Unread(s) => return Err(s),
        Stand::HandedOver(_) => return mark_rows(h, owner, c, id, NOT_CURRENT, None).map(|b| Sent::Done(out_of(&b, id))),
    }
    let Some(m) = facts_now(h, owner, &c.case, e.stamp)? else { return Ok(Sent::Pending(out_of(&b, id))) };
    if m.sendable(&e.line, owner).is_err() {
        return mark_rows(h, owner, c, id, FAILED, Some(NOT_MEMBER)).map(|b| Sent::Done(out_of(&b, id)));
    }
    let me = Me::of(h, owner)?;
    if let Some(b) = upload_first(h, owner, c, id, &set, &me)? {
        return Ok(Sent::Done(out_of(&b, id)));
    }
    let own = Some(book::targets(&directory(), &set.inbox));
    let b = reach_rows(h, owner, c, id, &e, &m, &me, &|r: &Delivery| r.state == SENDING, own, fan)?;
    Ok(Sent::Done(out_of(&b, id)))
}

pub fn send(h: &dyn Host, owner: &str, c: &CaseRef, line_word: &str, text: &str, file: Option<(String, Vec<u8>)>) -> Result<Out, Said> {
    let entered = enter(h, owner, c, Entry::note(line_word, text, file))?;
    match deliver(h, owner, c, &entered.id, &InTurn)? {
        Sent::Done(o) => {
            if o.handed_over() {
                return Err(no(E_NOT_CURRENT, format!("{owner} is no longer this seat's key on chain {}; message {} was not sent", c.case.chain, o.id)));
            }
            Ok(o)
        }
        Sent::Pending(o) => Ok(o),
    }
}


pub fn resume(h: &dyn Host, owner: &str, fan: &dyn Fan) -> usize {
    let Ok(all) = books(h, owner) else { return 0 };
    let mut n = 0;
    for b in all {
        let Some(case) = b.case.clone() else { continue };
        let c = CaseRef { case, title: b.title.clone(), seat: b.seat.clone() };
        let ids: Vec<String> = b.entries.iter().filter(|e| e.mine && b.sending(&e.letter.id_hex())).map(|e| e.letter.id_hex()).collect();
        for id in ids {
            if crate::halt::on() {
                return n;
            }
            if matches!(deliver(h, owner, &c, &id, fan), Ok(Sent::Done(_))) {
                n += 1;
            }
        }
    }
    n
}

pub fn publish(h: &dyn Host, owner: &str, set: &Set, force: bool) -> Vec<(String, bool)> {
    let now = h.now();
    let targets = book::targets(&directory(), &set.inbox);
    let self_rec = mine_of(h, owner);
    let due: Vec<String> = targets.iter().filter(|t| force || book::due(self_rec.told_at(owner, t), now)).cloned().collect();
    if due.is_empty() {
        return Vec::new();
    }
    let Ok(m) = Me::of(h, owner) else { return Vec::new() };
    let Ok(evs) = book::statements(h, owner, &m, set.on, &set.inbox, &set.files, now) else { return Vec::new() };
    let mut sess = Session::directory(&due, now);
    let mut out: Vec<(String, bool)> = due.iter().map(|u| (u.clone(), true)).collect();
    for e in &evs {
        for (url, r) in sess.publish_all(e, Some(&m.comm)) {
            if !matches!(r, Ok(crate::relay::Put::Taken))
                && let Some(x) = out.iter_mut().find(|(u, _)| *u == url)
            {
                x.1 = false;
            }
        }
    }
    sess.close();
    let _ = change_mine(h, owner, |self_rec| {
        if set.on && self_rec.since == 0 {
            self_rec.since = self_rec.published.iter().map(|(_, t)| *t).min().unwrap_or(now);
        }
        for (u, ok) in &out {
            if *ok {
                self_rec.told(owner, u, now);
            }
        }
    });
    out
}

pub fn publish_every(h: &dyn Host, set: &Set, force: bool) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut owners: Vec<String> = h.locals().into_iter().map(|(o, _)| o).collect();
    owners.sort();
    owners.dedup();
    for owner in owners {
        for (u, ok) in publish(h, &owner, set, force) {
            match out.iter_mut().find(|(x, _)| *x == u) {
                Some(x) => x.1 &= ok,
                None => out.push((u, ok)),
            }
        }
    }
    out
}

pub struct Pulled {
    pub kept: usize,
    pub reached: usize,
    pub down: Vec<String>,
    pub closing: bool,
}

pub fn pull_all(h: &dyn Host, ob: Option<&dyn Outbox>) -> Result<Pulled, Said> {
    let mut total = Pulled { kept: 0, reached: 0, down: Vec::new(), closing: false };
    let Some(set) = h.set() else { return Ok(total) };
    for (owner, seat) in h.locals() {
        if !set.on || crate::halt::on() {
            break;
        }
        let Ok(me) = Me::of(h, &owner) else { continue };
        let _ = publish(h, &owner, &set, false);
        let p = pull_one(h, &owner, &seat, &me, &set)?;
        resume(h, &owner, &InTurn);
        if let Some(ob) = ob {
            crate::outbox::tick_all(h, ob, &owner, &set);
        }
        total.kept += p.kept;
        total.reached = total.reached.max(p.reached);
        total.down.extend(p.down);
        total.closing |= p.closing;
        if total.closing {
            break;
        }
    }
    Ok(total)
}

pub fn pull_one(h: &dyn Host, owner: &str, seat: &str, me: &Me, set: &Set) -> Result<Pulled, Said> {
    let now = h.now();
    let relays = book::targets(&directory(), &set.inbox);
    let marks = mine_of(h, owner);
    let got = book::pull(&[me.comm], &relays, &|u| marks.mark_of(u), now);
    let arrived = h.stamp();
    let kept = take(h, owner, seat, me, set, got.wraps.iter().cloned().map(|w| (w, arrived)).collect())?;
    change_mine(h, owner, |m| m.answered(&got.answered, now))?;
    Ok(Pulled { kept, reached: got.reached, down: got.down.iter().map(|(u, r)| format!("{u} · {}", r.name)).collect(), closing: got.closing })
}

pub fn caught_up(h: &dyn Host, url: &str) {
    let now = h.now();
    for (owner, _) in h.locals() {
        let _ = change_mine(h, &owner, |m| m.answered(&[url.to_string()], now));
    }
}

pub fn take_pushed(h: &dyn Host, wraps: Vec<Event>) -> Result<usize, Said> {
    let Some(set) = h.set() else { return Ok(0) };
    let arrived = h.stamp();
    let mut kept = 0;
    for (owner, seat) in h.locals() {
        let Ok(me) = Me::of(h, &owner) else { continue };
        let mine: Vec<(Event, u64)> = wraps.iter().filter(|w| w.tag("p").iter().any(|t| t.get(1).is_some_and(|k| *k == hexs::lower(&me.key)))).cloned().map(|w| (w, arrived)).collect();
        if mine.is_empty() {
            continue;
        }
        kept += take(h, &owner, &seat, &me, &set, mine)?;
    }
    Ok(kept)
}

pub fn rejudge(h: &dyn Host) -> usize {
    let Some(set) = h.set() else { return 0 };
    let mut kept = 0;
    for (owner, seat) in h.locals() {
        let Ok(me) = Me::of(h, &owner) else { continue };
        if mine_of(h, &owner).wait.is_empty() {
            continue;
        }
        kept += take(h, &owner, &seat, &me, &set, Vec::new()).unwrap_or(0);
    }
    kept
}

struct Opened {
    wrap: Event,
    keys: Vec<[u8; 32]>,
    letter: Letter,
    arrived: u64,
}

pub fn take(h: &dyn Host, owner: &str, seat: &str, me: &Me, set: &Set, wraps: Vec<(Event, u64)>) -> Result<usize, Said> {
    let now = h.now();
    let Mine { wait: waited, seen, .. } = mine_of(h, owner);
    let taken: Vec<[u8; 32]> = waited.iter().map(|(w, _)| w.id).collect();
    let mut all = wraps;
    all.extend(waited);
    let mut opened: Vec<Opened> = Vec::new();
    let mut dropped: Vec<String> = Vec::new();
    for (w, arrived) in all {
        let wid = w.id_hex();
        if seen.contains(&wid) || opened.iter().any(|o| o.wrap.id == w.id) {
            continue;
        }
        match book::unwrap(&w, &[me.comm]) {
            Unwrapped::Letter { opened: o, letter, .. } => opened.push(Opened { wrap: w, keys: o.keys, letter: *letter, arrived }),
            Unwrapped::Drop("keys") => {}
            Unwrapped::Drop(_) => dropped.push(wid),
        }
    }
    opened.sort_by_key(|o| o.letter.event.created_at);
    let senders: Vec<[u8; 32]> = {
        let mut v: Vec<[u8; 32]> = opened.iter().map(|o| o.letter.event.pubkey).collect();
        v.sort();
        v.dedup();
        v
    };
    let (who, answered) = if senders.is_empty() {
        (std::collections::BTreeMap::new(), 0)
    } else {
        let mut dir = Session::directory(&directory(), now);
        let x = dir.senders(&senders);
        dir.close();
        x
    };
    let mut kept = 0;
    let mut replies: Vec<(CaseRef, Line, Type)> = Vec::new();
    let mut waits: Vec<(Event, u64)> = Vec::new();
    {
        let _g = guard();
        for o in opened {
            let wid = o.wrap.id_hex();
            let addrs = who.get(&o.letter.event.pubkey).cloned().unwrap_or_default();
            let sender = match addrs.as_slice() {
                [a] => a.clone(),
                [] if answered == 0 => {
                    waits.push((o.wrap, o.arrived));
                    continue;
                }
                _ => {
                    dropped.push(wid);
                    continue;
                }
            };
            let l = o.letter;
            let cref = CaseRef { case: l.case.clone(), title: h.title(&l.case), seat: seat.to_string() };
            let m = match h.facts(owner, &cref.case, o.arrived) {
                Known::Is(f) => f.value,
                Known::NotYet => {
                    h.ask(owner, &Want::Case(cref.case.clone()));
                    waits.push((o.wrap, o.arrived));
                    continue;
                }
                Known::No(s) if !crate::host::settled(&s) => {
                    h.ask(owner, &Want::Case(cref.case.clone()));
                    waits.push((o.wrap, o.arrived));
                    continue;
                }
                Known::No(_) => {
                    dropped.push(wid);
                    continue;
                }
            };
            if member::judge(&l, &sender, owner, &m).is_err() {
                dropped.push(wid);
                continue;
            }
            let rid = case_record(&l.case);
            let mut b = load(h, owner, &rid)?.unwrap_or_else(|| fresh(owner, &cref));
            dropped.push(wid);
            if matches!(l.kind, Type::Closed | Type::Opened) {
                b.set_member(&sender, l.kind == Type::Closed, l.event.created_at);
            }
            if b.closed && !matches!(l.kind, Type::Closed | Type::Opened) {
                if !sender.eq_ignore_ascii_case(owner) {
                    replies.push((cref, Line::Group, Type::Closed));
                }
                b.save(h)?;
                continue;
            }
            if l.kind == Type::Receipt {
                if let (Some(m), Some(e)) = (&l.manifest, l.replies) {
                    let _ = crate::outbox::received(h, owner, m, &hexs::lower(&e));
                }
                receipt_landed(&mut b, &l, &sender);
            }
            if b.has(&l.event.id) {
                b.save(h)?;
                continue;
            }
            b.push(l.line.clone(), l.event.clone(), o.keys, &sender, sender.eq_ignore_ascii_case(owner), now, o.arrived);
            b.save(h)?;
            kept += 1;
        }
        let mut m = mine_of(h, owner);
        m.wait.retain(|(w, _)| !taken.contains(&w.id));
        m.seen.extend(dropped);
        for (w, at) in waits {
            if !m.wait.iter().any(|(x, _)| x.id == w.id) {
                m.wait.push((w, at));
            }
        }
        save_mine(h, owner, &m)?;
    }
    for (c, line, kind) in replies {
        let _ = simple(h, owner, me, set, &c, &line, kind, None);
    }
    Ok(kept)
}

fn receipt_landed(b: &mut Book, l: &Letter, sender: &str) {
    if let Some(e) = l.replies {
        let id = hexs::lower(&e);
        let mut ds = b.deliveries(&id);
        if let Some(d) = ds.iter_mut().find(|d| d.address.eq_ignore_ascii_case(sender)) {
            d.state = RECEIVED.into();
            d.why = None;
        }
        b.set_deliveries(&id, ds);
    }
}


#[allow(clippy::too_many_arguments)]
pub fn simple(h: &dyn Host, owner: &str, _me: &Me, _set: &Set, c: &CaseRef, line: &Line, kind: Type, replying: Option<(&Stored, Vec<[u8; 32]>)>) -> Result<String, Said> {
    let mut e = Entry { kind, line: line_word_of(line), text: String::new(), file: None, replies: None, only: None };
    if let Some((s, got)) = replying {
        e.replies = Some((s.letter.clone(), got, letter::read(&s.letter).and_then(|l| l.manifest)));
        e.only = Some(s.from.clone());
    }
    let entered = enter(h, owner, c, e)?;
    match deliver(h, owner, c, &entered.id, &InTurn)? {
        Sent::Done(o) if o.to.is_empty() || o.reached() => Ok(o.id),
        Sent::Done(o) => Err(no(E_UNSENT, format!("no relay took message {}", o.id))),
        Sent::Pending(o) => Ok(o.id),
    }
}

fn line_word_of(line: &Line) -> String {
    match line {
        Line::Group => "group".into(),
        Line::Party(a) => a.clone(),
    }
}

pub fn book_of(h: &dyn Host, owner: &str, c: &CaseRef) -> Result<Book, Said> {
    Ok(load(h, owner, &case_record(&c.case))?.unwrap_or_else(|| fresh(owner, c)))
}

fn change(h: &dyn Host, owner: &str, c: &CaseRef, f: impl FnOnce(&mut Book) -> Result<(), Said>) -> Result<Book, Said> {
    let _g = guard();
    let mut b = load(h, owner, &case_record(&c.case))?.unwrap_or_else(|| fresh(owner, c));
    f(&mut b)?;
    b.save(h)?;
    Ok(b)
}

pub fn mark_read(h: &dyn Host, owner: &str, c: &CaseRef, line: &Line, through: Option<u64>) -> Result<Book, Said> {
    change(h, owner, c, |b| {
        let top = b.entries.iter().filter(|e| e.line == *line).map(|e| e.seq).max().unwrap_or(0);
        let to = through.unwrap_or(top);
        if to > top {
            return Err(no(E_NO_MESSAGE, format!("no message {to} on this line")));
        }
        b.set_read(line, to);
        Ok(())
    })
}

pub fn mute(h: &dyn Host, owner: &str, c: &CaseRef, on: bool) -> Result<Book, Said> {
    change(h, owner, c, |b| {
        b.mute = on;
        Ok(())
    })
}

pub struct Switched {
    pub book: Book,
    pub told: Sent,
}

pub fn receiving(h: &dyn Host, owner: &str, c: &CaseRef, on: bool) -> Result<Switched, Said> {
    need_on(h)?;
    Me::of(h, owner)?;
    match stands(h, owner, c.case.chain, h.stamp()) {
        Stand::Yes => {}
        Stand::HandedOver(_) => return Err(no(E_NOT_CURRENT, format!("{owner} is no longer this seat's key on chain {}; receiving was left as it was", c.case.chain))),
        Stand::NotYet => return Err(no(E_CHAIN_UNREAD, format!("this seat's key on chain {} is being read; receiving was left as it was, try again", c.case.chain))),
        Stand::Unread(s) => return Err(s),
    }
    let book = change(h, owner, c, |b| {
        b.closed = !on;
        Ok(())
    })?;
    let e = Entry { kind: if on { Type::Opened } else { Type::Closed }, line: line_word_of(&Line::Group), text: String::new(), file: None, replies: None, only: None };
    let entered = enter(h, owner, c, e)?;
    let told = deliver(h, owner, c, &entered.id, &InTurn)?;
    Ok(Switched { book, told })
}

pub struct Fetched {
    pub blob: crate::letter::Blob,
    pub plain: Vec<u8>,
}

pub fn fetch_file(h: &dyn Host, owner: &str, c: &CaseRef, id: &str) -> Result<(Stored, Fetched), Said> {
    need_on(h)?;
    let b = book_of(h, owner, c)?;
    let e = b.entry(id).cloned().ok_or_else(|| no(E_NO_MESSAGE, id))?;
    let l = letter::read(&e.letter).ok_or_else(|| no(E_NO_MESSAGE, id))?;
    let (blob, key) = match (l.blobs.first(), e.keys.first()) {
        (Some(bl), Some(k)) if l.kind == Type::File => (bl.clone(), *k),
        _ => return Err(no(E_NOT_FILE, id)),
    };
    let me = Me::of(h, owner)?;
    let now = h.now();
    let also = match mine_of(h, owner).card(&e.from, h.stamp()) {
        Some(c) => c.files.clone(),
        None => {
            let mut d = Session::directory(&directory(), now);
            let f = match d.find(&e.from) {
                Find::Open { files, .. } => files,
                _ => Vec::new(),
            };
            d.close();
            f
        }
    };
    match book::get_file(&blob, &key, &also, &me.comm, now) {
        Ok(plain) => Ok((e, Fetched { blob, plain })),
        Err(r) => {
            let state = if r.name == crate::refuse::FILE_HASH { "bad" } else { "gone" };
            change(h, owner, c, |b| {
                b.set_file(id, state, None);
                Ok(())
            })?;
            Err(said(r))
        }
    }
}

pub fn fetched(h: &dyn Host, owner: &str, c: &CaseRef, e: &Stored, f: &Fetched, shown: &str) -> Result<String, Said> {
    let id = e.letter.id_hex();
    change(h, owner, c, |b| {
        b.set_file(&id, "fetched", Some(shown.to_string()));
        Ok(())
    })?;
    if e.mine {
        return Ok("none".to_string());
    }
    let set = need_on(h)?;
    let me = Me::of(h, owner)?;
    Ok(match simple(h, owner, &me, &set, c, &e.line, Type::Receipt, Some((e, vec![f.blob.ox]))) {
        Ok(_) => "sent".into(),
        Err((n, d)) => format!("failed: {n}: {d}"),
    })
}

fn seat_member<'a>(m: &'a Members, r: &Delivery) -> Option<&'a member::Member> {
    match r.seat.as_str() {
        "judge" => {
            let was = if r.stands_for.is_empty() { &r.address } else { &r.stands_for };
            m.judges.iter().find(|j| j.stands_for.eq_ignore_ascii_case(was) || j.address.eq_ignore_ascii_case(was))
        }
        _ if !r.stands_for.is_empty() => m.parties.iter().find(|p| p.stands_for.eq_ignore_ascii_case(&r.stands_for)),
        "buyer" => m.parties.iter().find(|p| p.role == member::Role::Party(0)),
        "seller" => m.parties.iter().find(|p| p.role == member::Role::Party(1)),
        _ => m.parties.iter().chain(m.judges.iter()).find(|x| x.address.eq_ignore_ascii_case(&r.address) || x.stands_for.eq_ignore_ascii_case(&r.address)),
    }
}

pub fn resend(h: &dyn Host, owner: &str, c: &CaseRef, id: &str, only: Option<&str>, fan: &dyn Fan) -> Result<Sent, Said> {
    need_on(h)?;
    {
        let _g = guard();
        let mut b = book_of(h, owner, c)?;
        let e = b.entry(id).cloned().ok_or_else(|| no(E_NO_MESSAGE, format!("message {id} is not in this machine's book; it cannot be sent again from here")))?;
        if !e.mine {
            return Err(no(E_NOT_MINE, id));
        }
        if let Some(o) = only
            && !b.deliveries(id).iter().any(|r| r.address.eq_ignore_ascii_case(o) || r.stands_for.eq_ignore_ascii_case(o))
        {
            return Err(no(E_ARGS, format!("--to {o} is not one of the recipients of message {id}")));
        }
        let pick = |r: &Delivery| !r.done() && only.is_none_or(|o| r.address.eq_ignore_ascii_case(o) || r.stands_for.eq_ignore_ascii_case(o));
        if resealed(&mut b, id, &pick) {
            b.save(h)?;
        }
    }
    deliver(h, owner, c, id, fan)
}

fn resealed(b: &mut Book, id: &str, pick: &dyn Fn(&Delivery) -> bool) -> bool {
    let mut rows = b.deliveries(id);
    let mut any = false;
    for r in rows.iter_mut().filter(|r| pick(r)) {
        r.state = SENDING.into();
        r.why = None;
        any = true;
    }
    if any {
        b.set_deliveries(id, rows);
        if !b.queued.iter().any(|q| q == id) {
            b.queued.push(id.to_string());
        }
    }
    any
}


pub fn station(list: &mut Vec<String>, url: &str, add: bool, relay: bool) -> Result<(), Said> {
    let norm = if relay { crate::file::relay_url(url) } else { crate::file::files_url(url) }.map_err(said)?;
    match (add, list.contains(&norm)) {
        (true, true) => Err(no(E_STATION_HAVE, norm)),
        (true, false) => {
            list.push(norm);
            Ok(())
        }
        (false, false) => Err(no(E_STATION_NOT_IN, norm)),
        (false, true) if relay && list.len() == 1 => Err(no(E_STATION_LAST, norm)),
        (false, true) => {
            list.retain(|u| *u != norm);
            Ok(())
        }
    }
}

pub fn bindings_of(pubkeys: &[[u8; 32]], now: u64) -> Vec<Event> {
    let mut dir = Session::directory(&directory(), now);
    let mut out = Vec::new();
    let mut seen: Vec<[u8; 32]> = Vec::new();
    for k in pubkeys {
        if seen.contains(k) {
            continue;
        }
        seen.push(*k);
        let f = crate::relay::filter(&[crate::KIND_BINDING], &[hexs::lower(k)], &[], None);
        let (evs, _) = dir.query_all(&f, &[]);
        if let Some(b) = evs.into_iter().filter(|e| crate::key::read(e).is_some()).max_by_key(|e| e.created_at) {
            out.push(b);
        }
    }
    dir.close();
    out
}

pub fn live_filter(keys: &[[u8; 32]], since: u64) -> Value {
    let pks: Vec<String> = keys.iter().filter_map(|k| crate::event::xonly(k).ok()).map(|k| hexs::lower(&k)).collect();
    crate::relay::filter(&[crate::KIND_WRAP], &[], &[("p", pks)], Some(since.saturating_sub(crate::BACKDATE_MAX)))
}

#[cfg(test)]
mod tests {
    use super::{Book, Mine};

    #[test]
    fn a_station_mark_moves_only_when_that_station_answered() {
        let mut m = Mine { since: 100, ..Default::default() };
        m.answered(&["wss://a".into()], 500);
        assert_eq!((m.mark_of("wss://a"), m.mark_of("wss://b")), (500, 100), "victim: a member whose letters to a silent relay fall out of the window");
        m.answered(&["wss://b".into()], 900);
        assert_eq!((m.mark_of("wss://a"), m.mark_of("wss://b")), (500, 900));
    }

    #[test]
    fn a_relay_told_of_one_key_is_still_owed_another_and_one_written_before_is_told_once_more() {
        let mut m = Mine { published: vec![("wss://a".into(), 100)], ..Default::default() };
        assert_eq!(m.told_at("0xK1", "wss://a"), None, "a line naming no key is told once more");
        m.told("0xK1", "wss://a", 500);
        assert_eq!((m.told_at("0xk1", "wss://a"), m.told_at("0xK2", "wss://a"), m.told_at("0xK1", "wss://b")), (Some(500), None, None), "victim: a key in office after a rotation whose binding no relay is ever given");
        m.told("0xK2", "wss://a", 900);
        assert_eq!((m.told_at("0xK1", "wss://a"), m.told_at("0xK2", "wss://a"), m.published.len()), (Some(500), Some(900), 2));
    }

    #[test]
    fn two_letters_sent_in_one_second_carry_increasing_times_so_readers_keep_their_order() {
        let ev = |at: u64| crate::event::Event { id: [at as u8; 32], pubkey: [1; 32], created_at: at, kind: 1, tags: Vec::new(), content: String::new(), sig: [0; 64] };
        let mut b = Book::default();
        assert_eq!(b.next_at(100), 100);
        b.push(crate::letter::Line::Group, ev(100), Vec::new(), "0xa", true, 100, 0);
        assert_eq!(b.next_at(100), 101, "victim: a reader who sees the second of two letters sent in one second above the first");
        b.push(crate::letter::Line::Group, ev(500), Vec::new(), "0xb", false, 100, 0);
        assert_eq!(b.next_at(100), 101, "only this seat's own letters set the floor");
        assert_eq!(b.next_at(200), 200);
    }
}
