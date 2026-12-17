use crate::book::{self, Find, Me, Session, Unwrapped};
use crate::event::Event;
use crate::hexs;
use crate::host::{said, Host, Said, Set, Shelf, Store};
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
pub const E_CHAIN_UNREAD: &str = "E_MSG_CHAIN_UNREAD";
pub const E_STORE: &str = "E_MSG_STORE";
pub const E_ARGS: &str = "E_ARGS";

pub const SEG: usize = 64;
pub const SELF_ID: &str = "post-self";
pub const SEEN_MAX: usize = 4096;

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
    pub segs: usize,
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
    })
}

fn deliveries_value(out: &[(String, Vec<Delivery>)]) -> Value {
    Value::Arr(
        out.iter()
            .map(|(id, ds)| {
                Value::Obj(vec![
                    ("id".into(), Value::s(id)),
                    ("to".into(), Value::Arr(ds.iter().map(|d| Value::Obj(vec![("address".into(), Value::s(&d.address)), ("seat".into(), Value::s(&d.seat)), ("state".into(), Value::s(&d.state)), ("why".into(), d.why.clone().map_or(Value::Null, Value::Str))])).collect())),
                ])
            })
            .collect(),
    )
}

fn deliveries_of(v: &Value) -> Option<Vec<(String, Vec<Delivery>)>> {
    v.arr()?
        .iter()
        .map(|x| {
            let to = x.member("to")?.arr()?.iter().map(|d| Some(Delivery { address: d.member("address")?.str()?.into(), seat: d.member("seat")?.str()?.into(), state: d.member("state")?.str()?.into(), why: d.member("why").and_then(Value::str).map(str::to_string) })).collect::<Option<Vec<_>>>()?;
            Some((x.member("id")?.str()?.to_string(), to))
        })
        .collect()
}

fn field<'a>(fields: &'a [(String, String)], k: &str) -> Option<&'a str> {
    fields.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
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
    let read = fields.iter().filter_map(|(k, v)| Some((k.strip_prefix("read:")?.to_string(), v.parse().ok()?))).collect();
    Ok(Some(Book { owner: owner.into(), id: id.into(), case, seat: f("seat"), title: f("title"), mute: f("mute") == "1", closed: f("closed") == "1", read, next: n("next"), entries, out, files, members, segs }))
}

pub fn fresh(owner: &str, c: &CaseRef) -> Book {
    Book { owner: owner.into(), id: case_record(&c.case), case: Some(c.case.clone()), seat: c.seat.clone(), title: c.title.clone(), next: 1, ..Book::default() }
}

impl Book {
    pub fn has(&self, id: &[u8; 32]) -> bool {
        self.entries.iter().any(|e| e.letter.id == *id)
    }

    pub fn next_at(&self, now: u64) -> u64 {
        self.entries.iter().filter(|e| e.mine).map(|e| e.letter.created_at.saturating_add(1)).max().unwrap_or(0).max(now)
    }

    pub fn push(&mut self, line: Line, letter: Event, keys: Vec<[u8; 32]>, from: &str, mine: bool, now: u64) -> u64 {
        let seq = self.next.max(1);
        self.next = seq + 1;
        self.entries.push(Stored { seq, got_at: now, line, letter, keys, from: from.to_ascii_lowercase(), mine });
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

pub fn books(st: &dyn Store, owner: &str) -> Result<Vec<Book>, Said> {
    let mut out = Vec::new();
    for id in st.names(owner, Shelf::Post)?.into_iter().filter(|n| n != SELF_ID) {
        if let Some(b) = load(st, owner, &id)? {
            out.push(b);
        }
    }
    Ok(out)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mine {
    pub since: u64,
    pub marks: Vec<(String, u64)>,
    pub published: Vec<(String, u64)>,
    pub seen: Vec<String>,
    pub wait: Vec<Event>,
    pub refused: Vec<String>,
}

pub fn mine_of(st: &dyn Store, owner: &str) -> Mine {
    let Ok(Some(fields)) = st.fields(owner, Shelf::Post, SELF_ID) else { return Mine::default() };
    let part = |n: &str| st.part(owner, Shelf::Post, SELF_ID, n).ok().flatten().and_then(|b| cj::parse(&b));
    Mine {
        since: field(&fields, "since").and_then(|v| v.parse().ok()).unwrap_or(0),
        published: fields.iter().filter_map(|(k, v)| Some((k.strip_prefix("pub:")?.to_string(), v.parse().ok()?))).collect(),
        marks: fields.iter().filter_map(|(k, v)| Some((k.strip_prefix("mark:")?.to_string(), v.parse().ok()?))).collect(),
        seen: part("seen").and_then(|v| v.str_list()).unwrap_or_default(),
        wait: part("wait").and_then(|v| v.arr().map(|a| a.iter().filter_map(Event::of).collect())).unwrap_or_default(),
        refused: part("refused").and_then(|v| v.str_list()).unwrap_or_default(),
    }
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
}

pub fn save_mine(st: &dyn Store, owner: &str, m: &Mine) -> Result<(), Said> {
    let mut fields = vec![("since".to_string(), m.since.to_string())];
    fields.extend(m.published.iter().map(|(r, t)| (format!("pub:{r}"), t.to_string())));
    fields.extend(m.marks.iter().map(|(r, t)| (format!("mark:{r}"), t.to_string())));
    let seen: Vec<Value> = m.seen.iter().rev().take(SEEN_MAX).rev().map(|s| Value::s(s)).collect();
    let parts = vec![
        ("seen".to_string(), cj::wire(&Value::Arr(seen)).into_bytes()),
        ("wait".to_string(), cj::wire(&Value::Arr(m.wait.iter().map(Event::value).collect())).into_bytes()),
        ("refused".to_string(), cj::wire(&Value::Arr(m.refused.iter().map(|s| Value::s(s)).collect())).into_bytes()),
    ];
    st.put(owner, Shelf::Post, SELF_ID, &fields, &parts)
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


pub fn stands(h: &dyn Host, owner: &str, chain: u64) -> Result<(), Said> {
    let now = h.current(owner, chain)?;
    if now.eq_ignore_ascii_case(owner) {
        return Ok(());
    }
    Err(no(E_NOT_CURRENT, format!("{owner} was handed over to {now} on chain {chain}")))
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
            let mine = m.parties.iter().find(|p| p.address.eq_ignore_ascii_case(me)).map(|p| p.stands_for.clone());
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

fn targets_of(inbox: &[String]) -> Vec<String> {
    if inbox.is_empty() { directory() } else { book::targets(&directory(), inbox) }
}

fn recipients(dir: &mut Session, m: &Members, line: &Line, me: &str, book: &Book) -> (Vec<([u8; 32], Vec<String>)>, Vec<Delivery>) {
    let mut send = Vec::new();
    let mut rows = Vec::new();
    for x in m.on(line) {
        if x.address.eq_ignore_ascii_case(me) {
            continue;
        }
        let seat = role_word(m, &x.address);
        let row = |state: &str, why: Option<&str>| Delivery { address: x.address.clone(), seat: seat.clone(), state: state.into(), why: why.map(str::to_string) };
        if closed_out(book, &x.address) {
            rows.push(row("closed", None));
            continue;
        }
        match dir.find(&x.address) {
            Find::Open { key, inbox, .. } => {
                send.push((key, targets_of(&inbox)));
                rows.push(row("sending", None));
            }
            Find::Off { .. } => rows.push(row("off", None)),
            Find::NotSetUp => rows.push(row("none", None)),
            Find::Unreachable => rows.push(row("failed", Some("relayDown"))),
            Find::Conflict => rows.push(row("conflict", None)),
        }
    }
    (send, rows)
}

fn closed_out(book: &Book, address: &str) -> bool {
    book.member_closed(address)
}


pub fn why_word(name: &str) -> String {
    match name {
        crate::refuse::FILES_MEDIA => "filesMedia",
        crate::refuse::TOO_LARGE => "tooLarge",
        crate::refuse::FILES_REFUSED => "filesRefused",
        crate::refuse::AUTH_REFUSED => "authRefused",
        crate::refuse::RELAY_REFUSED => "relayRefused",
        _ => "relayDown",
    }
    .to_string()
}

pub fn send(h: &dyn Host, owner: &str, c: &CaseRef, line_word: &str, text: &str, file: Option<(String, Vec<u8>)>) -> Result<Out, Said> {
    let now = h.now();
    let set = need_on(h)?;
    if file.is_none() && text.trim().is_empty() {
        return Err(no(E_EMPTY, "the message is empty"));
    }
    if text.len() > crate::TEXT_MAX {
        return Err(no(crate::refuse::TOO_LONG, format!("{} bytes; send a longer text as a file", text.len())));
    }
    if file.is_some() && set.files.is_empty() {
        return Err(no(E_NO_FILES, "no file server is set"));
    }
    let id = case_record(&c.case);
    let mut book = load(h, owner, &id)?.unwrap_or_else(|| fresh(owner, c));
    if book.closed {
        return Err(no(E_CLOSED, "receiving is closed for this order"));
    }
    stands(h, owner, c.case.chain)?;
    let m = h.members(owner, &c.case)?;
    let line = line_of(line_word, &m, owner)?;
    m.sendable(&line, owner).map_err(said)?;
    let me = Me::of(h, owner)?;
    let mut d = Draft::new(&c.case, &line, if file.is_some() { Type::File } else { Type::Note });
    d.content = text.to_string();
    let mut keys = Vec::new();
    if let Some((name, bytes)) = &file {
        let (blob, k) = book::put_file(name, bytes, &set.files, &me.comm, now).map_err(said)?;
        d.blobs = vec![blob];
        keys.push(k);
    }
    let mut dir = Session::new(&directory(), now);
    let (targets, mut rows) = recipients(&mut dir, &m, &line, owner, &book);
    dir.close();
    d.to = targets.iter().map(|(k, _)| *k).chain(std::iter::once(me.key)).collect();
    let letter = d.sign(&me.comm, book.next_at(now)).map_err(said)?;
    let seq = book.push(line.clone(), letter.clone(), keys.clone(), owner, true, now);
    book.set_deliveries(&letter.id_hex(), rows.clone());
    book.save(h)?;
    let mine = book::targets(&directory(), &set.inbox);
    for (k, relays) in &targets {
        let sent = book::deliver(&letter, &keys, k, relays, &me.comm, now);
        let (state, why) = match &sent {
            Ok(s) if s.delivered() => ("delivered", None),
            Ok(s) => ("failed", Some(why_word(s.why().map(|r| r.name).unwrap_or(crate::refuse::RELAY_DOWN)))),
            Err(r) => ("failed", Some(why_word(r.name))),
        };
        if let Some(r) = rows.iter_mut().find(|r| r.state == "sending") {
            r.state = state.into();
            r.why = why;
        }
    }
    let own = book::deliver(&letter, &keys, &me.key, &mine, &me.comm, now).is_ok_and(|s| s.delivered());
    let _g = guard();
    let mut book = load(h, owner, &id)?.unwrap_or(book);
    book.set_deliveries(&letter.id_hex(), rows.clone());
    book.save(h)?;
    if !own && !rows.iter().any(|r| r.state == "delivered") {
        return Err(no(E_UNSENT, format!("no relay took message {}; resend it with message-resend", letter.id_hex())));
    }
    Ok(Out { id: letter.id_hex(), seq, to: rows })
}

pub fn publish(h: &dyn Host, owner: &str, set: &Set, force: bool) -> Vec<(String, bool)> {
    let now = h.now();
    let Ok(m) = Me::of(h, owner) else { return Vec::new() };
    let Ok(evs) = book::statements(h, owner, &m, set.on, &set.inbox, &set.files, now) else { return Vec::new() };
    let targets = book::targets(&directory(), &set.inbox);
    let mut self_rec = mine_of(h, owner);
    if set.on && self_rec.since == 0 {
        self_rec.since = self_rec.published.iter().map(|(_, t)| *t).min().unwrap_or(now);
    }
    let due: Vec<String> = targets.iter().filter(|t| force || book::due(self_rec.published.iter().find(|(r, _)| r == *t).map(|(_, x)| *x), now)).cloned().collect();
    if due.is_empty() {
        return Vec::new();
    }
    let mut sess = Session::new(&due, now);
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
    for (u, ok) in &out {
        if *ok {
            self_rec.published.retain(|(r, _)| r != u);
            self_rec.published.push((u.clone(), now));
        }
    }
    let _g = guard();
    let _ = save_mine(h, owner, &self_rec);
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
    let mut self_rec = mine_of(h, owner);
    let marks = Mine { marks: self_rec.marks.clone(), since: self_rec.since, ..Default::default() };
    let got = book::pull(&[me.comm], &relays, &|u| marks.mark_of(u), now);
    let mut wraps = got.wraps.clone();
    wraps.extend(std::mem::take(&mut self_rec.wait));
    let mut opened: Vec<(Event, Vec<[u8; 32]>, Letter)> = Vec::new();
    for w in &wraps {
        let wid = w.id_hex();
        if self_rec.seen.contains(&wid) {
            continue;
        }
        match book::unwrap(w, &[me.comm]) {
            Unwrapped::Letter { opened: o, letter, .. } => opened.push((w.clone(), o.keys, *letter)),
            Unwrapped::Drop("keys") => {}
            Unwrapped::Drop(_) => self_rec.seen.push(wid),
        }
    }
    opened.sort_by_key(|(_, _, l)| l.event.created_at);
    let senders: Vec<[u8; 32]> = {
        let mut v: Vec<[u8; 32]> = opened.iter().map(|(_, _, l)| l.event.pubkey).collect();
        v.sort();
        v.dedup();
        v
    };
    let mut dir = Session::new(&directory(), now);
    let (who, answered) = dir.senders(&senders);
    dir.close();
    let mut kept = 0;
    let mut readings: Vec<(Case, Result<Members, Said>)> = Vec::new();
    let mut replies: Vec<(CaseRef, Line, Type)> = Vec::new();
    let _g = guard();
    for (w, keys, l) in opened {
        let wid = w.id_hex();
        let addrs = who.get(&l.event.pubkey).cloned().unwrap_or_default();
        let sender = match addrs.as_slice() {
            [a] => a.clone(),
            [] if answered == 0 => {
                self_rec.wait.push(w);
                continue;
            }
            _ => {
                self_rec.seen.push(wid);
                continue;
            }
        };
        let cref = CaseRef { case: l.case.clone(), title: h.title(&l.case), seat: seat.to_string() };
        if !readings.iter().any(|(c, _)| *c == l.case) {
            readings.push((l.case.clone(), h.members(owner, &cref.case)));
        }
        let m = match readings.iter().find(|(c, _)| *c == l.case).map(|(_, m)| m) {
            Some(Ok(m)) => m.clone(),
            Some(Err((n, _))) if n == E_CHAIN_UNREAD => {
                self_rec.wait.push(w);
                continue;
            }
            _ => {
                self_rec.seen.push(wid);
                continue;
            }
        };
        if member::judge(&l, &sender, owner, &m).is_err() {
            self_rec.seen.push(wid);
            continue;
        }
        let rid = case_record(&l.case);
        let mut b = load(h, owner, &rid)?.unwrap_or_else(|| fresh(owner, &cref));
        self_rec.seen.push(wid);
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
        b.push(l.line.clone(), l.event.clone(), keys, &sender, sender.eq_ignore_ascii_case(owner), now);
        b.save(h)?;
        kept += 1;
    }
    self_rec.answered(&got.answered, now);
    save_mine(h, owner, &self_rec)?;
    drop(_g);
    for (c, line, kind) in replies {
        let _ = simple(h, owner, me, set, &c, &line, kind, None);
    }
    Ok(Pulled { kept, reached: got.reached, down: got.down.iter().map(|(u, r)| format!("{u} · {}", r.name)).collect(), closing: got.closing })
}

fn receipt_landed(b: &mut Book, l: &Letter, sender: &str) {
    if let Some(e) = l.replies {
        let id = hexs::lower(&e);
        let mut ds = b.deliveries(&id);
        if let Some(d) = ds.iter_mut().find(|d| d.address.eq_ignore_ascii_case(sender)) {
            d.state = "received".into();
            d.why = None;
        }
        b.set_deliveries(&id, ds);
    }
}


#[allow(clippy::too_many_arguments)]
pub fn simple(h: &dyn Host, owner: &str, me: &Me, set: &Set, c: &CaseRef, line: &Line, kind: Type, replying: Option<(&Stored, Vec<[u8; 32]>)>) -> Result<String, Said> {
    let now = h.now();
    let m = h.members(owner, &c.case)?;
    let mut d = Draft::new(&c.case, line, kind);
    let mut targets: Vec<([u8; 32], Vec<String>)> = Vec::new();
    let mut dir = Session::new(&directory(), now);
    let only = replying.as_ref().map(|(s, _)| s.from.clone());
    for x in m.on(line) {
        if x.address.eq_ignore_ascii_case(owner) || only.as_ref().is_some_and(|o| !o.eq_ignore_ascii_case(&x.address)) {
            continue;
        }
        if let Find::Open { key, inbox, .. } = dir.find(&x.address) {
            targets.push((key, targets_of(&inbox)));
        }
    }
    dir.close();
    if let Some((s, got)) = replying {
        d.replies = Some(s.letter.id);
        d.got = got;
        if let Some(l) = letter::read(&s.letter) {
            d.manifest = l.manifest;
        }
    }
    d.to = targets.iter().map(|(k, _)| *k).chain(std::iter::once(me.key)).collect();
    let letter = d.sign(&me.comm, now).map_err(said)?;
    for (k, relays) in &targets {
        let _ = book::deliver(&letter, &[], k, relays, &me.comm, now);
    }
    let _ = book::deliver(&letter, &[], &me.key, &book::targets(&directory(), &set.inbox), &me.comm, now);
    Ok(letter.id_hex())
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

pub fn receiving(h: &dyn Host, owner: &str, c: &CaseRef, on: bool) -> Result<Book, Said> {
    let set = need_on(h)?;
    let b = change(h, owner, c, |b| {
        b.closed = !on;
        Ok(())
    })?;
    let me = Me::of(h, owner)?;
    simple(h, owner, &me, &set, c, &Line::Group, if on { Type::Opened } else { Type::Closed }, None)?;
    Ok(b)
}

pub struct Fetched {
    pub blob: crate::letter::Blob,
    pub plain: Vec<u8>,
}

pub fn fetch_file(h: &dyn Host, owner: &str, c: &CaseRef, id: &str) -> Result<(Stored, Fetched), Said> {
    need_on(h)?;
    let b = book_of(h, owner, c)?;
    let e = b.entries.iter().find(|e| e.letter.id_hex() == id).cloned().ok_or_else(|| no(E_NO_MESSAGE, id))?;
    let l = letter::read(&e.letter).ok_or_else(|| no(E_NO_MESSAGE, id))?;
    let (blob, key) = match (l.blobs.first(), e.keys.first()) {
        (Some(bl), Some(k)) if l.kind == Type::File => (bl.clone(), *k),
        _ => return Err(no(E_NOT_FILE, id)),
    };
    let me = Me::of(h, owner)?;
    let now = h.now();
    let mut d = Session::new(&directory(), now);
    let also = match d.find(&e.from) {
        Find::Open { files, .. } => files,
        _ => Vec::new(),
    };
    d.close();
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

pub fn resend(h: &dyn Host, owner: &str, c: &CaseRef, id: &str, only: Option<&str>) -> Result<Out, Said> {
    need_on(h)?;
    let now = h.now();
    let b = book_of(h, owner, c)?;
    let e = b.entries.iter().find(|e| e.letter.id_hex() == id).cloned().ok_or_else(|| no(E_NO_MESSAGE, id))?;
    if !e.mine {
        return Err(no(E_NOT_MINE, id));
    }
    stands(h, owner, c.case.chain)?;
    let m = h.members(owner, &c.case)?;
    let me = Me::of(h, owner)?;
    let mut rows = b.deliveries(id);
    let mut dir = Session::new(&directory(), now);
    for r in rows.iter_mut().filter(|r| !matches!(r.state.as_str(), "delivered" | "received") && only.is_none_or(|o| r.address.eq_ignore_ascii_case(o))) {
        if !m.holds(&e.line, &r.address) {
            r.state = "stopped".into();
            r.why = Some("judgeChanged".into());
            continue;
        }
        match dir.find(&r.address) {
            Find::Open { key, inbox, .. } if e.letter.tag("p").iter().any(|t| t.get(1).is_some_and(|k| *k == hexs::lower(&key))) => {
                let ok = book::deliver(&e.letter, &e.keys, &key, &targets_of(&inbox), &me.comm, now).is_ok_and(|s| s.delivered());
                r.state = if ok { "delivered".into() } else { "failed".into() };
                r.why = (!ok).then(|| "relayDown".into());
            }
            Find::Open { .. } => {
                r.state = "stopped".into();
                r.why = Some("keyChanged".into());
            }
            Find::Off { .. } => r.state = "off".into(),
            Find::NotSetUp => r.state = "none".into(),
            Find::Unreachable => {
                r.state = "failed".into();
                r.why = Some("relayDown".into());
            }
            Find::Conflict => r.state = "conflict".into(),
        }
    }
    dir.close();
    let b = change(h, owner, c, |b| {
        b.set_deliveries(id, rows.clone());
        Ok(())
    })?;
    Ok(Out { id: id.to_string(), seq: b.entries.iter().find(|e| e.letter.id_hex() == id).map_or(0, |e| e.seq), to: rows })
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
    let mut dir = Session::new(&directory(), now);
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
    fn two_letters_sent_in_one_second_carry_increasing_times_so_readers_keep_their_order() {
        let ev = |at: u64| crate::event::Event { id: [at as u8; 32], pubkey: [1; 32], created_at: at, kind: 1, tags: Vec::new(), content: String::new(), sig: [0; 64] };
        let mut b = Book::default();
        assert_eq!(b.next_at(100), 100);
        b.push(crate::letter::Line::Group, ev(100), Vec::new(), "0xa", true, 100);
        assert_eq!(b.next_at(100), 101, "victim: a reader who sees the second of two letters sent in one second above the first");
        b.push(crate::letter::Line::Group, ev(500), Vec::new(), "0xb", false, 100);
        assert_eq!(b.next_at(100), 101, "only this seat's own letters set the floor");
        assert_eq!(b.next_at(200), 200);
    }
}
