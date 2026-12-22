use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use eravon_galeed::Value;
use eravon_literals::json::{In, Out};
use crate::chainx::audit::{Audits, Job, Key, State, Store};
use crate::chainx::Room;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Audit {
    pub label: String,
    pub entries: u64,
    pub discarded: u64,
    pub unchecked: u64,
    pub reached: Vec<(u64, u64)>,
    pub at: u64,
    pub red: Vec<(String, String, String)>,
    pub input: Vec<u8>,
}

pub const ABORTED: &str = "E_AUDIT_ABORTED";

pub type Queue = Audits<Audit, String>;
pub type Now = State<Audit, String>;

static QUEUE: Mutex<Option<Arc<Queue>>> = Mutex::new(None);
static UNKEPT: Mutex<BTreeMap<Key, String>> = Mutex::new(BTreeMap::new());
static ASKED: Mutex<BTreeSet<Key>> = Mutex::new(BTreeSet::new());
static RUNNING: AtomicBool = AtomicBool::new(false);
static WAKE: Mutex<Option<Arc<dyn Fn() + Send + Sync>>> = Mutex::new(None);
static TURN: Mutex<u64> = Mutex::new(0);
static TURNED: Condvar = Condvar::new();

fn hold<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

struct Kept;

impl Store<Audit> for Kept {
    fn load(&self, key: &Key) -> Option<Audit> {
        decode(&crate::chainx::sealed_room()?.read(&crate::chainx::audit_file(key))?)
    }

    fn save(&self, key: &Key, r: &Audit) {
        let put = match crate::chainx::sealed_room() {
            Some(room) => room.put(&crate::chainx::audit_file(key), &encode(r)).map_err(|t| crate::chainx::FailSaid::said(&t)),
            None => Err(crate::house::i18n::t(crate::house::i18n::Key::AuditUnkept)),
        };
        match put {
            Ok(()) => {
                hold(&UNKEPT).remove(key);
            }
            Err(why) => {
                hold(&UNKEPT).insert(*key, why);
            }
        }
    }
}

pub fn wake_by(f: Arc<dyn Fn() + Send + Sync>) {
    *hold(&WAKE) = Some(f);
}

fn wake() {
    *hold(&TURN) += 1;
    TURNED.notify_all();
    if let Some(f) = hold(&WAKE).clone() {
        f();
    }
}

fn turn() -> u64 {
    *hold(&TURN)
}

fn wait_past(seen: u64) {
    let mut t = hold(&TURN);
    while *t == seen {
        t = TURNED.wait(t).unwrap_or_else(|e| e.into_inner());
    }
}

fn held(now: &Now) -> bool {
    matches!(now, State::Auditing | State::Before(_) | State::Partial(_))
}

fn settle_in(q: &Queue, key: &Key, idle: &dyn Fn()) -> Now {
    loop {
        if q.run_each(wake) > 0 {
            wake();
        }
        let seen = turn();
        let now = q.state(key);
        if !held(&now) {
            return now;
        }
        if !q.waiting() {
            idle();
            wait_past(seen);
        }
    }
}

pub fn settled(key: Key, a: Ask) -> Now {
    ask(key, a);
    settle_in(&queue(), &key, &|| {})
}

pub fn queue() -> Arc<Queue> {
    hold(&QUEUE).get_or_insert_with(|| Arc::new(Audits::new(Some(Arc::new(Kept))))).clone()
}

pub fn renew() {
    *hold(&QUEUE) = Some(Arc::new(Audits::new(Some(Arc::new(Kept)))));
    hold(&ASKED).clear();
}

pub fn unkept(key: &Key) -> Option<String> {
    hold(&UNKEPT).get(key).cloned()
}

pub fn readable(basis: &Value, chains: &[u64]) -> Value {
    let ws: Vec<eravon_scan::ledger::Window> = eravon_scan::ledger::windows(basis).unwrap_or_default().into_iter().filter(|w| chains.contains(&w.chain_id)).collect();
    eravon_scan::ledger::basis_of(&ws)
}

pub fn key_of(root: &str, basis: &Value, chains: &[u64]) -> Key {
    let part = eravon_galeed::canon::canonical(&readable(basis, chains)).unwrap_or_default();
    Key::of(root.to_ascii_lowercase().as_bytes(), &part, b"")
}

pub fn state(key: &Key) -> Now {
    let q = queue();
    let now = q.state(key);
    if now == State::Unaudited && eravon_seal::keybox::local_key().is_ok() && hold(&ASKED).insert(*key) && q.recall(*key) {
        spawn();
    }
    now
}

pub struct Ask {
    pub data: String,
    pub me: String,
    pub registries: Vec<String>,
    pub now: u64,
    pub root: String,
    pub basis: Value,
    pub chain: Option<u64>,
}

pub fn ask(key: Key, a: Ask) -> bool {
    let q = queue();
    let part = q.clone();
    let work = move || -> Result<Audit, String> {
        guarded(|| {
            whole(&a, &|chain, block| {
                part.part(&key, Audit { reached: vec![(chain, block)], ..Audit::default() });
            })
        })
    };
    let asked = q.ask(key, Job { keeper: crate::kinds::Kind::keeper(), work: Box::new(work) });
    if asked {
        hold(&ASKED).insert(key);
    }
    asked
}

pub fn busy() -> bool {
    RUNNING.load(Ordering::SeqCst) || queue().waiting()
}

pub fn guarded(work: impl FnOnce() -> Result<Audit, String>) -> Result<Audit, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|_| Err(ABORTED.to_string()))
}

fn spawn() {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let started = crate::house::refresh::start_carrying("audits", || {
        loop {
            queue().run_each(wake);
            RUNNING.store(false, Ordering::SeqCst);
            if !queue().waiting() || RUNNING.swap(true, Ordering::SeqCst) {
                break;
            }
        }
        wake();
    });
    if started.is_err() {
        RUNNING.store(false, Ordering::SeqCst);
    }
}

pub fn start(key: Key, a: Ask) -> bool {
    let asked = ask(key, a);
    spawn();
    asked
}

fn whole(a: &Ask, progress: &dyn Fn(u64, u64)) -> Result<Audit, String> {
    let w = match a.chain {
        Some(c) => eravon_cands::wire::Wire::of_chain(&a.data, &a.me, c, &a.registries, a.now),
        None => eravon_cands::wire::Wire::of(&a.data, &a.me, &a.registries, a.now),
    }
    .map_err(|e| format!("{}:{}", e.name(), e.detail()))?;
    let l = read_whole(&w, a, progress)?;
    Ok(of_ledger(&l, a.now))
}

fn read_whole(w: &eravon_cands::wire::Wire, a: &Ask, progress: &dyn Fn(u64, u64)) -> Result<eravon_scan::ledger::Ledger, String> {
    eravon_cands::judge::whole(w, &a.root, &a.basis, Some(progress))
}


pub fn of_ledger(l: &eravon_scan::ledger::Ledger, at: u64) -> Audit {
    let mut reached: Vec<(u64, u64)> = Vec::new();
    for w in eravon_scan::ledger::windows(&l.basis).unwrap_or_default() {
        match reached.iter_mut().find(|(c, _)| *c == w.chain_id) {
            Some(r) => r.1 = r.1.max(w.to),
            None => reached.push((w.chain_id, w.to)),
        }
    }
    let mut red: Vec<(String, String, String)> = Vec::new();
    for r in l.records.iter().filter(|r| r.verdict != eravon_galeed::audit::Verdict::Counted) {
        red.push((r.tx.clone(), String::new(), format!("这一条锚没算数({})", r.verdict.as_str())));
    }
    for n in &l.not_anchors {
        red.push((n.tx.clone(), "(不是锚)".to_string(), format!("核不认这条为锚:{}", n.reason)));
    }
    for d in &l.discarded {
        red.push((d.tx.clone(), "(已丢弃)".to_string(), format!("{}:{}", d.entry_id, eravon_scan::ledger::DISCARDED_SAYS)));
    }
    for n in &l.unchecked {
        red.push((n.tx.clone(), String::new(), n.reason.clone()));
    }
    Audit {
        label: l.label(),
        entries: l.entries.len() as u64,
        discarded: l.discarded.len() as u64,
        unchecked: l.unchecked.len() as u64,
        reached,
        at,
        red,
        input: l.audit_input().unwrap_or_default(),
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    (s.len() % 2 == 0).then_some(())?;
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

fn encode(r: &Audit) -> Vec<u8> {
    let s = |x: &str| Out::S(x.to_string());
    eravon_literals::json::write(&Out::O(vec![
        ("at", Out::N(r.at)),
        ("discarded", Out::N(r.discarded)),
        ("entries", Out::N(r.entries)),
        ("input", s(&hex(&r.input))),
        ("label", s(&r.label)),
        ("reached", Out::A(r.reached.iter().map(|(c, b)| Out::A(vec![Out::N(*c), Out::N(*b)])).collect())),
        ("red", Out::A(r.red.iter().map(|(t, l, w)| Out::A(vec![s(t), s(l), s(w)])).collect())),
        ("unchecked", Out::N(r.unchecked)),
    ]))
}

fn decode(b: &[u8]) -> Option<Audit> {
    let v = eravon_literals::json::read(b).ok()?;
    let n = |k: &str| match v.get(k) {
        Some(In::Int(x)) => u64::try_from(*x).ok(),
        _ => None,
    };
    let int = |x: &In| match x {
        In::Int(i) => u64::try_from(*i).ok(),
        _ => None,
    };
    let text = |x: &In| x.as_str().map(str::to_string);
    Some(Audit {
        label: v.get("label")?.as_str()?.to_string(),
        entries: n("entries")?,
        discarded: n("discarded")?,
        unchecked: n("unchecked")?,
        reached: v.get("reached")?.as_arr()?.iter().map(|p| Some((int(p.as_arr()?.first()?)?, int(p.as_arr()?.get(1)?)?))).collect::<Option<_>>()?,
        at: n("at")?,
        red: v.get("red")?.as_arr()?.iter().map(|p| Some((text(p.as_arr()?.first()?)?, text(p.as_arr()?.get(1)?)?, text(p.as_arr()?.get(2)?)?))).collect::<Option<_>>()?,
        input: unhex(v.get("input")?.as_str()?)?,
    })
}

pub fn pick(r: &Audit) -> eravon_dispute::seal::Pick {
    eravon_dispute::seal::pick_of_input(&r.input)
}

pub fn out(now: &Now, key: &Key) -> Out {
    let s = |x: &str| Out::S(x.to_string());
    let reached = |r: &Audit| Out::A(r.reached.iter().map(|(c, b)| Out::O(vec![("block", Out::N(*b)), ("chainId", Out::N(*c))])).collect());
    let mut m: Vec<(&'static str, Out)> = vec![("key", s(&key.hex()))];
    match now {
        State::Unaudited | State::Before(_) => m.push(("state", s("unaudited"))),
        State::Auditing => m.push(("state", s("auditing"))),
        State::Partial(r) => {
            m.push(("reached", reached(r)));
            m.push(("state", s("auditing")));
        }
        State::Done(r) => {
            m.push(("at", Out::N(r.at)));
            m.push(("discarded", Out::N(r.discarded)));
            m.push(("entries", Out::N(r.entries)));
            m.push(("label", s(&r.label)));
            m.push(("reached", reached(r)));
            m.push(("state", s("audited")));
            m.push(("unchecked", Out::N(r.unchecked)));
            if let Some(u) = unkept(key) {
                m.push(("unkept", s(&u)));
            }
        }
        State::Failed(f) => {
            m.push(("state", s("failed")));
            m.push(("why", s(f)));
        }
    }
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn members(o: &Out) -> Vec<(&'static str, String)> {
        match o {
            Out::O(m) => m.iter().map(|(k, v)| (*k, String::from_utf8_lossy(&eravon_literals::json::write(v)).into_owned())).collect(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn an_audit_under_way_answers_how_far_and_a_failed_one_answers_why_and_neither_answers_counts() {
        let k = Key::of(b"answer", b"", b"");
        let counts = ["at", "discarded", "entries", "label", "unchecked"];
        let p = members(&out(&State::Partial(Audit { reached: vec![(1, 90), (10, 7)], ..Audit::default() }), &k));
        let names: Vec<&str> = p.iter().map(|(n, _)| *n).collect();
        assert!(p.contains(&("state", "\"auditing\"".to_string())), "{p:?}");
        assert!(p.iter().any(|(n, v)| *n == "reached" && v.contains("90") && v.contains("\"chainId\":10")), "victim: a seller not told how far the audit has read: {p:?}");
        assert!(counts.iter().all(|c| !names.contains(c)), "an audit under way answers no result: {names:?}");
        let f = members(&out(&State::Failed(format!("{ABORTED}:a reader stopped short")), &k));
        let names: Vec<&str> = f.iter().map(|(n, _)| *n).collect();
        assert!(f.contains(&("state", "\"failed\"".to_string())), "{f:?}");
        assert!(f.iter().any(|(n, v)| *n == "why" && v.contains(ABORTED)), "victim: a seller told an audit failed without why: {f:?}");
        assert!(counts.iter().chain(["reached"].iter()).all(|c| !names.contains(c)), "a failed audit answers no result: {names:?}");
    }

    #[test]
    fn a_result_reads_back_as_it_was_kept() {
        let r = Audit { label: "GAPS".into(), entries: 3, discarded: 1, unchecked: 2, reached: vec![(1, 90), (10, 7)], at: 1_790_000_000, red: vec![("0xaa".into(), "(不是锚)".into(), "x".into())], input: vec![1, 2, 255] };
        assert_eq!(decode(&encode(&r)), Some(r));
        assert_eq!(decode(b"{}"), None);
    }

    #[test]
    fn one_judges_audit_stopping_short_does_not_stop_the_ones_after_it() {
        let q: Queue = Audits::new(None);
        let (k1, k2) = (Key::of(b"a", b"", b""), Key::of(b"b", b"", b""));
        let job = |boom: bool| Job { keeper: None, work: Box::new(move || guarded(|| if boom { panic!("a reader stopped short") } else { Ok(Audit { label: "COMPLETE".into(), ..Audit::default() }) })) };
        assert!(q.ask(k1, job(true)) && q.ask(k2, job(false)));
        q.run();
        assert_eq!(q.state(&k1), State::Failed(ABORTED.to_string()));
        assert!(matches!(q.state(&k2), State::Done(r) if r.label == "COMPLETE"));
    }

    #[test]
    fn a_seal_asking_for_a_result_the_background_is_still_reading_waits_for_that_result() {
        let q = Queue::new(None);
        let k = Key::of(b"held by the background", b"", b"");
        let (started, on) = std::sync::mpsc::channel::<()>();
        let (release, go) = std::sync::mpsc::channel::<()>();
        assert!(q.ask(k, Job { keeper: None, work: Box::new(move || {
            started.send(()).ok();
            go.recv().ok();
            Ok(Audit { label: "COMPLETE".into(), ..Audit::default() })
        }) }));
        let got = std::thread::scope(|s| {
            s.spawn(|| {
                q.run_each(wake);
                wake();
            });
            on.recv().unwrap();
            assert!(!q.ask(k, Job { keeper: None, work: Box::new(|| Ok(Audit::default())) }), "the seal's own ask finds the background holding the key");
            settle_in(&q, &k, &|| {
                release.send(()).ok();
            })
        });
        assert!(matches!(&got, State::Done(r) if r.label == "COMPLETE"), "victim: a party sealing evidence told the result was not kept while the background was still reading it: {got:?}");
    }

    #[test]
    fn locking_puts_a_fresh_queue_in_place_and_nothing_is_queued_again_by_itself() {
        let k = Key::of(b"locked", b"", b"");
        assert!(queue().ask(k, Job { keeper: None, work: Box::new(|| Ok(Audit::default())) }));
        hold(&ASKED).insert(k);
        renew();
        assert_eq!(queue().state(&k), State::Unaudited, "the old queue's ask is gone");
        assert!(!queue().waiting(), "unlocking queues nothing");
        assert!(!hold(&ASKED).contains(&k), "the next open asks for the kept result again");
    }

    #[test]
    fn the_key_follows_the_part_of_the_basis_the_home_reads_and_not_the_head() {
        let b = |to: u64| eravon_scan::ledger::basis_of(&[
            eravon_scan::ledger::Window { chain_id: 1, from: 0, to, registries: vec![eravon_scan::ledger::Emitter::Address(format!("0x{}", "aa".repeat(20)))], senders: vec![format!("0x{}", "bb".repeat(20))] },
            eravon_scan::ledger::Window { chain_id: 10, from: 0, to, registries: vec![eravon_scan::ledger::Emitter::Address(format!("0x{}", "aa".repeat(20)))], senders: vec![format!("0x{}", "bb".repeat(20))] },
        ]);
        let root = format!("0x{}", "bb".repeat(20));
        assert_eq!(key_of(&root, &b(100), &[1]), key_of(&root.to_ascii_uppercase().replace("0X", "0x"), &b(100), &[1]));
        assert_ne!(key_of(&root, &b(100), &[1]), key_of(&root, &b(100), &[1, 10]), "a chain the home added since is another key");
        assert_ne!(key_of(&root, &b(100), &[1]), key_of(&root, &b(200), &[1]), "the declared basis is the judge's own words");
    }
}
