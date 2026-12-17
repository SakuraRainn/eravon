use crate::book::{self, Find, Me, Session};
use crate::host::{said, Host, Keys, Said, Set, Shelf, Store};
use crate::letter::{Case, Draft, Line, Type};
use crate::member::Members;

pub const STAGED: &str = "staged";
pub const WAITING: &str = "waiting";
pub const ON: &str = "on";
pub const DELIVERED: &str = "delivered";
pub const RECEIVED: &str = "received";
pub const HELD: &str = "held";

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
pub const WHY_FILES_DOWN: &str = "filesDown";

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
    pub hold: bool,
    pub at: u64,
    pub messages: u64,
}

impl Staged {
    pub fn is_sealed(&self) -> bool {
        !self.sealed.is_empty()
    }
}

pub trait Outbox {
    fn phase(&self, owner: &str, s: &Staged) -> Result<u64, Said>;
    fn committed(&self, owner: &str, s: &Staged, mine: &[String]) -> Result<bool, Said>;
    fn reading(&self, owner: &str, s: &Staged) -> Result<Option<(Members, String)>, Said>;
    fn originals(&self, s: &Staged) -> Option<Vec<File>>;
    fn seal(&self, owner: &str, s: &Staged, files: &[File], judge: &str) -> Option<Vec<(String, Vec<u8>)>>;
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
pub fn stage(st: &dyn Store, me: &str, instance: &str, chain: u64, case_id: &str, manifest_bytes: &[u8], origins: &Origins, files: &[File], sealed: Option<Vec<(String, Vec<u8>)>>, hold: bool, at: u64) -> Result<Staged, Said> {
    let manifest = format!("0x{}", crate::hexs::lower(&crate::file::sha256(manifest_bytes)));
    let (sealed, plain, why_now) = match sealed {
        Some(p) => (p, Vec::new(), String::new()),
        None => (Vec::new(), files.to_vec(), WHY_NO_RECEIVE_KEY.to_string()),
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
        state: if hold { HELD.into() } else { STAGED.into() },
        why: why_now,
        judge: String::new(),
        letter: String::new(),
        hold,
        at,
        messages: 0,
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
        ("hold".into(), if s.hold { "1" } else { "0" }.into()),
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
            hold: f("hold") == "1",
            at: f("at").parse().unwrap_or(0),
            messages: f("messages").parse().unwrap_or(0),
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
}

pub fn sealed_for_judge(s: &mut Staged, judge: &str, originals: &dyn Fn(&Staged) -> Option<Vec<File>>, seal: &dyn Fn(&[File], &str) -> Option<Vec<(String, Vec<u8>)>>) -> Result<(), &'static str> {
    if s.is_sealed() && (s.sealed_for.is_empty() || s.sealed_for.eq_ignore_ascii_case(judge)) {
        s.sealed_for = judge.to_ascii_lowercase();
        return Ok(());
    }
    let files = if s.plain.is_empty() {
        match originals(s) {
            Some(f) => f,
            None => {
                s.sealed.clear();
                return Err(WHY_RESELECT);
            }
        }
    } else {
        s.plain.clone()
    };
    match seal(&files, judge) {
        Some(parts) => {
            s.sealed = parts;
            s.sealed_for = judge.to_ascii_lowercase();
            s.plain.clear();
            Ok(())
        }
        None => {
            s.plain = files;
            s.sealed.clear();
            s.sealed_for.clear();
            Err(WHY_NO_RECEIVE_KEY)
        }
    }
}

pub fn tick(st: &dyn Store, keys: &dyn Keys, ob: &dyn Outbox, at: &Stations, me: &str, s: &mut Staged, now: u64) -> Result<(), Said> {
    let phase = ob.phase(me, s)?;
    if s.hold {
        if matches!(phase, 4..=9) {
            return st.delete(me, Shelf::Outbox, &s.id);
        }
        if phase != 3 {
            return Ok(());
        }
    } else if !matches!(s.state.as_str(), DELIVERED | RECEIVED) && !ob.committed(me, s, &ob.mine(me))? {
        s.state = WAITING.into();
        return save(st, me, s);
    }
    let Some((members, judge)) = ob.reading(me, s)? else { return Ok(()) };
    let judge = judge.to_ascii_lowercase();
    if judge.is_empty() {
        stop(s, WHY_NO_JUDGE);
        return save(st, me, s);
    }
    if matches!(s.state.as_str(), DELIVERED | RECEIVED) && s.judge.eq_ignore_ascii_case(&judge) {
        return Ok(());
    }
    let before = s.clone();
    if let Err(w) = sealed_for_judge(s, &judge, &|x| ob.originals(x), &|files, j| ob.seal(me, &before, files, j)) {
        stop(s, w);
        return save(st, me, s);
    }
    let mine_party = members.parties.iter().find(|p| p.address.eq_ignore_ascii_case(me)).map(|p| p.stands_for.clone());
    let Some(party) = mine_party else {
        stop(s, WHY_NOT_MEMBER);
        return save(st, me, s);
    };
    let me_key = Me::of(keys, me)?;
    let mut dir = Session::new(&at.directory, now);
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
                    _ => WHY_FILES_DOWN,
                };
                stop(s, w);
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
        s.state = DELIVERED.into();
        s.why.clear();
        s.judge = judge;
        s.letter = letter.id_hex();
    } else {
        stop(s, WHY_RELAY_DOWN);
    }
    save(st, me, s)
}

pub fn tick_all(h: &dyn Host, ob: &dyn Outbox, me: &str, set: &Set) {
    let Ok(staged) = list(h, me) else { return };
    let at = stations(set.inbox.clone(), set.files.clone());
    let now = h.now();
    for mut s in staged.into_iter().filter(|s| s.state != RECEIVED) {
        let _ = tick(h, h, ob, &at, me, &mut s, now);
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
