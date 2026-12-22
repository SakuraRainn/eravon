use crate::book::{self, Find, Me, Session};
use crate::host::{said, Host, Keys, Known, Said, Set, Shelf, Store};
use crate::letter::{Case, Draft, Line, Type};
use crate::member::Members;

pub const STAGED: &str = "staged";
pub const WAITING: &str = "waiting";
pub const ON: &str = "on";
pub const DELIVERED: &str = "delivered";
pub const RECEIVED: &str = "received";
pub const HELD: &str = "held";
pub const ENDED: &str = "ended";

pub const FROM_EVIDENCE: &str = "evidence";
pub const FROM_DELIVERY: &str = "delivery";

pub const WHY_NO_JUDGE: &str = "noJudge";
pub const WHY_NO_RECEIVE_KEY: &str = "noReceiveKey";
pub const WHY_RESELECT: &str = "reselect";
pub const WHY_NOT_MEMBER: &str = "notMember";
pub const WHY_JUDGE_CLOSED: &str = "judgeClosed";
pub const WHY_JUDGE_NOT_SET_UP: &str = "judgeNotSetUp";
pub const WHY_CONFLICT: &str = "conflict";
pub const WHY_RELAY_DOWN: &str = "relayDown";
pub const WHY_FILES_MEDIA: &str = "filesMedia";
pub const WHY_TOO_LARGE: &str = "tooLarge";
pub const WHY_FILES_TOO_LARGE: &str = "filesTooLarge";
pub const WHY_FILES_DOWN: &str = "filesDown";
pub const WHY_CASE_ENDED: &str = "caseEnded";
pub const WHY_JUDGE_NO_DOCUMENT: &str = "judgeNoDocument";
pub const WHY_JUDGE_LEDGER_UNREAD: &str = "judgeLedgerUnread";
pub const WHY_JUDGE_LEDGER_HOLES: &str = "judgeLedgerHoles";
pub const WHY_JUDGE_KEY_UNUSABLE: &str = "judgeKeyUnusable";

pub const JUDGE_WHYS: [&str; 5] = [WHY_JUDGE_NO_DOCUMENT, WHY_JUDGE_LEDGER_UNREAD, WHY_JUDGE_LEDGER_HOLES, WHY_JUDGE_KEY_UNUSABLE, WHY_NO_RECEIVE_KEY];

pub type File = (String, String, Vec<u8>);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Origins {
    pub kit: Option<String>,
    pub drop: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Staged {
    pub id: String,
    pub instance: String,
    pub chain: u64,
    pub case_id: String,
    pub manifest: String,
    pub manifest_bytes: Vec<u8>,
    pub origins: Origins,
    pub plain: Vec<File>,
    pub sealed: Vec<(String, Vec<u8>)>,
    pub sealed_for: String,
    pub state: String,
    pub why: String,
    pub judge: String,
    pub letter: String,
    pub from: String,
    pub at: u64,
    pub messages: u64,
    pub why_name: String,
    pub was_judge: String,
}

impl Staged {
    pub fn is_sealed(&self) -> bool {
        !self.sealed.is_empty()
    }

    pub fn delivery(&self) -> bool {
        self.from == FROM_DELIVERY
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sealed {
    Parts(Vec<(String, Vec<u8>)>),
    NotYet,
    No { why: &'static str, name: String },
}

pub trait Outbox {
    fn phase(&self, owner: &str, s: &Staged) -> Known<u64>;
    fn committed(&self, owner: &str, s: &Staged, mine: &[String]) -> Known<bool>;
    fn reading(&self, owner: &str, s: &Staged) -> Known<(Members, String)>;
    fn originals(&self, s: &Staged) -> Option<Vec<File>>;
    fn seal(&self, owner: &str, s: &Staged, files: &[File], judge: &str) -> Sealed;
    fn mine(&self, owner: &str) -> Vec<String>;
}

pub struct Stations {
    pub directory: Vec<String>,
    pub inbox: Vec<String>,
    pub files: Vec<String>,
}

pub fn stations(inbox: Vec<String>, files: Vec<String>) -> Stations {
    Stations { directory: crate::table::stations().directory, inbox, files }
}

pub fn record_id(instance: &str, manifest: &str) -> String {
    let h = crate::file::sha256(format!("{}|{}", instance.to_ascii_lowercase(), manifest.to_ascii_lowercase()).as_bytes());
    format!("outbox-{}", crate::hexs::lower(&h[..16]))
}

#[allow(clippy::too_many_arguments)]
pub fn stage(st: &dyn Store, me: &str, instance: &str, chain: u64, case_id: &str, manifest_bytes: &[u8], origins: &Origins, files: &[File], sealed: Option<Vec<(String, Vec<u8>)>>, from: &str, at: u64) -> Result<Staged, Said> {
    let manifest = format!("0x{}", crate::hexs::lower(&crate::file::sha256(manifest_bytes)));
    let (sealed, plain) = match sealed {
        Some(p) => (p, Vec::new()),
        None => (Vec::new(), files.to_vec()),
    };
    let s = Staged {
        id: record_id(instance, &manifest),
        instance: instance.to_ascii_lowercase(),
        chain,
        case_id: case_id.to_string(),
        manifest,
        manifest_bytes: manifest_bytes.to_vec(),
        origins: origins.clone(),
        plain,
        sealed,
        sealed_for: String::new(),
        state: if from == FROM_DELIVERY { HELD.into() } else { STAGED.into() },
        why: String::new(),
        judge: String::new(),
        letter: String::new(),
        from: from.to_string(),
        at,
        messages: 0,
        why_name: String::new(),
        was_judge: String::new(),
    };
    save(st, me, &s)?;
    Ok(s)
}

const FIELD_PLAIN: &str = "plain";
const FIELD_SEALED: &str = "sealedNames";

pub fn save(st: &dyn Store, me: &str, s: &Staged) -> Result<(), Said> {
    let fields: Vec<(String, String)> = vec![
        ("instance".into(), s.instance.clone()),
        ("chain".into(), s.chain.to_string()),
        ("case".into(), s.case_id.clone()),
        ("manifest".into(), s.manifest.clone()),
        ("kit".into(), s.origins.kit.clone().unwrap_or_default()),
        ("drop".into(), s.origins.drop.clone().unwrap_or_default()),
        ("for".into(), s.sealed_for.clone()),
        ("state".into(), s.state.clone()),
        ("why".into(), s.why.clone()),
        ("judge".into(), s.judge.clone()),
        ("letter".into(), s.letter.clone()),
        ("hold".into(), if s.delivery() { "1" } else { "0" }.into()),
        ("from".into(), s.from.clone()),
        ("whyName".into(), s.why_name.clone()),
        ("was".into(), s.was_judge.clone()),
        ("at".into(), s.at.to_string()),
        ("messages".into(), s.messages.to_string()),
        (FIELD_PLAIN.into(), s.plain.iter().map(|(n, m, _)| format!("{n}\t{m}")).collect::<Vec<_>>().join("\n")),
        (FIELD_SEALED.into(), s.sealed.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>().join("\n")),
    ];
    let mut parts: Vec<(String, Vec<u8>)> = vec![("m".into(), s.manifest_bytes.clone())];
    parts.extend(s.plain.iter().enumerate().map(|(i, (_, _, b))| (format!("f{i}"), b.clone())));
    parts.extend(s.sealed.iter().enumerate().map(|(i, (_, b))| (format!("s{i}"), b.clone())));
    st.put(me, Shelf::Outbox, &s.id, &fields, &parts)
}

pub fn list(st: &dyn Store, me: &str) -> Result<Vec<Staged>, Said> {
    let mut out = Vec::new();
    for id in st.names(me, Shelf::Outbox)? {
        let Some(fields) = st.fields(me, Shelf::Outbox, &id)? else { continue };
        let f = |k: &str| fields.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
        let part = |n: &str| st.part(me, Shelf::Outbox, &id, n).ok().flatten();
        let lines = |k: &str| f(k).split('\n').filter(|x| !x.is_empty()).map(str::to_string).collect::<Vec<_>>();
        let plain = lines(FIELD_PLAIN)
            .iter()
            .enumerate()
            .filter_map(|(i, l)| {
                let (n, m) = l.split_once('\t').unwrap_or((l.as_str(), ""));
                Some((n.to_string(), m.to_string(), part(&format!("f{i}"))?))
            })
            .collect();
        let sealed = lines(FIELD_SEALED).iter().enumerate().filter_map(|(i, n)| Some((n.clone(), part(&format!("s{i}"))?))).collect();
        let opt = |k: &str| Some(f(k)).filter(|x| !x.is_empty());
        out.push(Staged {
            id: id.clone(),
            instance: f("instance"),
            chain: f("chain").parse().unwrap_or(0),
            case_id: f("case"),
            manifest: f("manifest"),
            manifest_bytes: part("m").unwrap_or_default(),
            origins: Origins { kit: opt("kit"), drop: opt("drop") },
            plain,
            sealed,
            sealed_for: f("for"),
            state: f("state"),
            why: f("why"),
            judge: f("judge"),
            letter: f("letter"),
            from: match f("from") {
                x if !x.is_empty() => x,
                _ if f("hold") == "1" => FROM_DELIVERY.to_string(),
                _ => FROM_EVIDENCE.to_string(),
            },
            at: f("at").parse().unwrap_or(0),
            messages: f("messages").parse().unwrap_or(0),
            why_name: f("whyName"),
            was_judge: f("was"),
        });
    }
    Ok(out)
}

pub fn count(st: &dyn Store, me: &str, id: &str, messages: u64) -> Result<(), Said> {
    let Some(mut s) = list(st, me)?.into_iter().find(|s| s.id == id) else { return Ok(()) };
    s.messages = messages;
    save(st, me, &s)
}

pub fn of_letter(st: &dyn Store, me: &str, letter: &str) -> Option<Staged> {
    list(st, me).ok()?.into_iter().find(|s| !s.letter.is_empty() && s.letter.eq_ignore_ascii_case(letter))
}

fn stop(s: &mut Staged, why_now: &str) {
    s.state = ON.into();
    s.why = why_now.into();
    s.why_name.clear();
}

fn stop_named(s: &mut Staged, why_now: &str, name: &str) {
    stop(s, why_now);
    s.why_name = name.to_string();
}

pub fn sealed_for_judge(s: &mut Staged, judge: &str, originals: &dyn Fn(&Staged) -> Option<Vec<File>>, seal: &dyn Fn(&[File], &str) -> Sealed) -> Result<bool, (&'static str, String)> {
    if s.is_sealed() && (s.sealed_for.is_empty() || s.sealed_for.eq_ignore_ascii_case(judge)) {
        s.sealed_for = judge.to_ascii_lowercase();
        return Ok(true);
    }
    let files = if s.plain.is_empty() {
        match originals(s) {
            Some(f) => f,
            None => {
                s.sealed.clear();
                return Err((WHY_RESELECT, String::new()));
            }
        }
    } else {
        s.plain.clone()
    };
    match seal(&files, judge) {
        Sealed::Parts(parts) => {
            s.sealed = parts;
            s.sealed_for = judge.to_ascii_lowercase();
            s.plain.clear();
            Ok(true)
        }
        Sealed::NotYet => {
            s.plain = files;
            Ok(false)
        }
        Sealed::No { why, name } => {
            s.plain = files;
            s.sealed.clear();
            s.sealed_for.clear();
            Err((why, name))
        }
    }
}

fn unread(st: &dyn Store, me: &str, s: &mut Staged, e: Said) -> Result<(), Said> {
    s.why_name = e.0;
    save(st, me, s)
}

pub fn tick(st: &dyn Store, keys: &dyn Keys, ob: &dyn Outbox, at: &Stations, me: &str, s: &mut Staged, now: u64) -> Result<(), Said> {
    let phase = match ob.phase(me, s) {
        Known::Is(p) => p,
        Known::NotYet => return Ok(()),
        Known::No(e) => return unread(st, me, s, e),
    };
    if s.delivery() {
        if matches!(phase, 4..=9) {
            if matches!(s.state.as_str(), DELIVERED | RECEIVED | ENDED) {
                return Ok(());
            }
            s.state = ENDED.into();
            s.why = WHY_CASE_ENDED.into();
            s.why_name.clear();
            s.plain.clear();
            s.sealed.clear();
            return save(st, me, s);
        }
        if phase != 3 {
            if s.state == HELD && s.why.is_empty() && s.why_name.is_empty() {
                return Ok(());
            }
            s.state = HELD.into();
            s.why.clear();
            s.why_name.clear();
            return save(st, me, s);
        }
    } else if !matches!(s.state.as_str(), DELIVERED | RECEIVED) {
        match ob.committed(me, s, &ob.mine(me)) {
            Known::Is(true) => {}
            Known::Is(false) => {
                s.state = WAITING.into();
                s.why_name.clear();
                return save(st, me, s);
            }
            Known::NotYet => return Ok(()),
            Known::No(e) => return unread(st, me, s, e),
        }
    }
    let (members, judge) = match ob.reading(me, s) {
        Known::Is(x) => x,
        Known::NotYet => return Ok(()),
        Known::No(e) => return unread(st, me, s, e),
    };
    let judge = judge.to_ascii_lowercase();
    if judge.is_empty() {
        stop(s, WHY_NO_JUDGE);
        return save(st, me, s);
    }
    if matches!(s.state.as_str(), DELIVERED | RECEIVED) && s.judge.eq_ignore_ascii_case(&judge) {
        return Ok(());
    }
    let before = s.clone();
    match sealed_for_judge(s, &judge, &|x| ob.originals(x), &|files, j| ob.seal(me, &before, files, j)) {
        Ok(true) => {}
        Ok(false) => return Ok(()),
        Err((w, name)) => {
            stop_named(s, w, &name);
            return save(st, me, s);
        }
    }
    let mine_party = members.parties.iter().find(|p| p.address.eq_ignore_ascii_case(me)).map(|p| p.stands_for.clone());
    let Some(party) = mine_party else {
        stop(s, WHY_NOT_MEMBER);
        return save(st, me, s);
    };
    let me_key = Me::of(keys, me)?;
    let mut dir = Session::directory(&at.directory, now);
    let found = dir.find(&judge);
    dir.close();
    let (key, inbox) = match found {
        Find::Open { key, inbox, .. } => (key, inbox),
        other => {
            let w = match other {
                Find::Off { .. } => WHY_JUDGE_CLOSED,
                Find::NotSetUp => WHY_JUDGE_NOT_SET_UP,
                Find::Conflict => WHY_CONFLICT,
                _ => WHY_RELAY_DOWN,
            };
            stop(s, w);
            return save(st, me, s);
        }
    };
    let case = Case::new(s.chain, &s.instance, &s.case_id).ok_or_else(|| (crate::post::E_STORE.to_string(), format!("{} has no case", s.instance)))?;
    let mut d = Draft::new(&case, &Line::Party(party), Type::Evidence);
    d.manifest = Some(s.manifest.clone());
    let mut fkeys = Vec::new();
    for (name, bytes) in &s.sealed {
        match book::put_file(name, bytes, &at.files, &me_key.comm, now) {
            Ok((b, k)) => {
                d.blobs.push(b);
                fkeys.push(k);
            }
            Err(r) => {
                let w = match r.name {
                    crate::refuse::FILES_MEDIA => WHY_FILES_MEDIA,
                    crate::refuse::TOO_LARGE => WHY_TOO_LARGE,
                    crate::refuse::FILES_TOO_LARGE => WHY_FILES_TOO_LARGE,
                    _ => WHY_FILES_DOWN,
                };
                stop_named(s, w, r.name);
                return save(st, me, s);
            }
        }
    }
    d.to = vec![key, me_key.key];
    let letter = d.sign(&me_key.comm, now).map_err(said)?;
    let relays = if inbox.is_empty() { at.directory.clone() } else { book::targets(&at.directory, &inbox) };
    let sent = book::deliver(&letter, &fkeys, &key, &relays, &me_key.comm, now).map_err(said)?;
    let _ = book::deliver(&letter, &fkeys, &me_key.key, &book::targets(&at.directory, &at.inbox), &me_key.comm, now);
    if sent.delivered() {
        if !s.judge.is_empty() && !s.judge.eq_ignore_ascii_case(&judge) {
            s.was_judge = std::mem::take(&mut s.judge);
        }
        s.state = DELIVERED.into();
        s.why.clear();
        s.why_name.clear();
        s.judge = judge;
        s.letter = letter.id_hex();
    } else {
        stop_named(s, WHY_RELAY_DOWN, sent.why().map_or(crate::refuse::RELAY_DOWN, |r| r.name));
    }
    save(st, me, s)
}

pub fn tick_all(h: &dyn Host, ob: &dyn Outbox, me: &str, set: &Set) {
    let Ok(staged) = list(h, me) else { return };
    let at = stations(set.inbox.clone(), set.files.clone());
    let now = h.now();
    for mut s in staged.into_iter().filter(|s| s.state != ENDED) {
        if crate::halt::on() {
            return;
        }
        if let Err(e) = tick(h, h, ob, &at, me, &mut s, now) {
            s.why_name = e.0;
            let _ = save(h, me, &s);
        }
    }
}

pub fn received(st: &dyn Store, me: &str, manifest: &str, letter: &str) -> Result<bool, Said> {
    let mut hit = false;
    for mut s in list(st, me)?.into_iter().filter(|s| s.manifest.eq_ignore_ascii_case(manifest) && s.state == DELIVERED && !s.letter.is_empty() && s.letter.eq_ignore_ascii_case(letter)) {
        s.state = RECEIVED.into();
        s.sealed.clear();
        s.plain.clear();
        save(st, me, &s)?;
        hit = true;
    }
    Ok(hit)
}
