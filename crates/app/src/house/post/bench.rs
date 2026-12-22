
#[cfg(test)]
#[path = "../../../../eravon-casepost-stand/src/stand/mod.rs"]
#[allow(dead_code)]
pub(crate) mod stand;

use super::ops::{self, CaseRef, Home};
use eravon_casepost::host::{Fact, Host, Keys, Known, Said, Set, Shelf, Store, Want};
use eravon_casepost::letter::{Case, Line, Type};
use eravon_casepost::member::{self, Members, Reading, SeatRead};
use eravon_casepost::outbox::{File, Outbox, Staged};
use eravon_casepost::post;
use eravon_dispute::seal::Pick;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;

pub(crate) const NOW: u64 = 1_765_000_000;
pub(crate) const INSTANCE: &str = "0x00000000000000000000000000000000000000aa";
pub(crate) const CASE_ID: &str = "0x7";
pub(crate) const PIN: &str = "27618394";
const BUYER: [u8; 32] = [0x51; 32];
pub(crate) const SELLER: [u8; 32] = [0x52; 32];
pub(crate) const JUDGE: [u8; 32] = [0x61; 32];

pub(crate) fn alone(name: &str, flag: &str) -> bool {
    if std::env::var(flag).is_ok() {
        return true;
    }
    let me = std::env::current_exe().expect("this test binary");
    let out = std::process::Command::new(me).args([name.to_string(), format!("--{}", "exact"), "--test-threads=1".to_string()]).env(flag, "1").output().expect("the child runs");
    assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    false
}

pub(crate) fn address(k: &[u8; 32]) -> String {
    stand::keys::address(k)
}

pub(crate) struct Chain {
    pub parties: RefCell<Vec<String>>,
    pub judge: String,
    pub committed: RefCell<Vec<(String, String)>>,
    pub phase: RefCell<u64>,
}

impl Chain {
    pub fn reading(&self) -> Reading {
        Reading { case: case(), roles: "buyer,seller".into(), parties: self.parties.borrow().clone(), seats: vec![SeatRead { judge: self.judge.clone(), state: member::SEATED }], current: vec![] }
    }

    pub fn members(&self) -> Members {
        self.reading().members().expect("the case has its members")
    }

    pub fn commit(&self, manifest: &str, by: &str) {
        self.committed.borrow_mut().push((manifest.to_ascii_lowercase(), by.to_ascii_lowercase()));
    }
}

pub(crate) fn case() -> Case {
    Case::new(1, INSTANCE, CASE_ID).expect("a case")
}

pub(crate) struct Peer {
    pub key: [u8; 32],
    pub me: String,
    pub set: Set,
    pub chain: std::rc::Rc<Chain>,
    kept: RefCell<BTreeMap<(String, String, String), (Vec<(String, String)>, BTreeMap<String, Vec<u8>>)>>,
}

fn shelf(s: Shelf) -> String {
    format!("{s:?}")
}

impl Store for Peer {
    fn fields(&self, owner: &str, s: Shelf, name: &str) -> Result<Option<Vec<(String, String)>>, Said> {
        Ok(self.kept.borrow().get(&(owner.to_string(), shelf(s), name.to_string())).map(|r| r.0.clone()))
    }

    fn part(&self, owner: &str, s: Shelf, name: &str, part: &str) -> Result<Option<Vec<u8>>, Said> {
        Ok(self.kept.borrow().get(&(owner.to_string(), shelf(s), name.to_string())).and_then(|r| r.1.get(part).cloned()))
    }

    fn put(&self, owner: &str, s: Shelf, name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), Said> {
        let mut k = self.kept.borrow_mut();
        let r = k.entry((owner.to_string(), shelf(s), name.to_string())).or_default();
        r.0 = fields.to_vec();
        for (n, b) in parts {
            r.1.insert(n.clone(), b.clone());
        }
        Ok(())
    }

    fn names(&self, owner: &str, s: Shelf) -> Result<Vec<String>, Said> {
        Ok(self.kept.borrow().keys().filter(|(o, x, _)| o == owner && *x == shelf(s)).map(|(_, _, n)| n.clone()).collect())
    }

    fn delete(&self, owner: &str, s: Shelf, name: &str) -> Result<(), Said> {
        self.kept.borrow_mut().remove(&(owner.to_string(), shelf(s), name.to_string()));
        Ok(())
    }
}

impl Keys for Peer {
    fn address(&self, owner: &str) -> Result<String, Said> {
        stand::keys::Raw(self.key).address(owner)
    }

    fn derive(&self, owner: &str, info: &str) -> Result<[u8; 32], Said> {
        stand::keys::Raw(self.key).derive(owner, info)
    }

    fn sign(&self, owner: &str, text: &str) -> Result<[u8; 65], Said> {
        stand::keys::Raw(self.key).sign(owner, text)
    }
}

impl Host for Peer {
    fn set(&self) -> Option<Set> {
        Some(self.set.clone())
    }

    fn facts(&self, _owner: &str, _case: &Case, _since: u64) -> Known<Fact<Members>> {
        Known::Is(Fact { value: self.chain.members(), block: 1, read: u64::MAX })
    }

    fn current(&self, owner: &str, _chain: u64, _since: u64) -> Known<Fact<String>> {
        Known::Is(Fact { value: owner.to_string(), block: 1, read: u64::MAX })
    }

    fn ask(&self, _owner: &str, _want: &Want) {}

    fn locals(&self) -> Vec<(String, String)> {
        vec![(self.me.clone(), "seller".to_string())]
    }

    fn title(&self, case: &Case) -> String {
        case.venue.clone()
    }

    fn now(&self) -> u64 {
        NOW
    }

    fn stamp(&self) -> u64 {
        NOW * 1000
    }
}

impl Peer {
    pub fn case(&self) -> post::CaseRef {
        post::CaseRef { case: case(), title: INSTANCE.into(), seat: "seller".into() }
    }

    pub fn book(&self) -> post::Book {
        post::book_of(self, &self.me, &self.case()).expect("the seller's book")
    }
}

pub(crate) struct Bench {
    pub stand: stand::Running,
    pub root: PathBuf,
    pub data: String,
    pub me: String,
    pub session: eravon_vault::session::Session,
    pub chain: std::rc::Rc<Chain>,
    pub seller: Peer,
    pub age: galeed::cryptox::AgeIdentity,
    pub refuse: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    pub picked: RefCell<Option<Result<Pick, Said>>>,
}

pub(crate) struct Here<'a> {
    pub b: &'a Bench,
    pub at: u64,
}

impl Here<'_> {
    fn home(&self) -> Home<'_> {
        Home { s: Some(&self.b.session), now: self.at, ..Home::of(&self.b.data) }
    }
}

impl Store for Here<'_> {
    fn fields(&self, owner: &str, s: Shelf, name: &str) -> Result<Option<Vec<(String, String)>>, Said> {
        self.home().fields(owner, s, name)
    }

    fn part(&self, owner: &str, s: Shelf, name: &str, part: &str) -> Result<Option<Vec<u8>>, Said> {
        self.home().part(owner, s, name, part)
    }

    fn put(&self, owner: &str, s: Shelf, name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), Said> {
        self.home().put(owner, s, name, fields, parts)
    }

    fn names(&self, owner: &str, s: Shelf) -> Result<Vec<String>, Said> {
        self.home().names(owner, s)
    }

    fn delete(&self, owner: &str, s: Shelf, name: &str) -> Result<(), Said> {
        self.home().delete(owner, s, name)
    }
}

impl Keys for Here<'_> {
    fn address(&self, owner: &str) -> Result<String, Said> {
        self.home().address(owner)
    }

    fn derive(&self, owner: &str, info: &str) -> Result<[u8; 32], Said> {
        self.home().derive(owner, info)
    }

    fn sign(&self, owner: &str, text: &str) -> Result<[u8; 65], Said> {
        self.home().sign(owner, text)
    }
}

impl Host for Here<'_> {
    fn set(&self) -> Option<Set> {
        self.home().set()
    }

    fn facts(&self, _owner: &str, _case: &Case, _since: u64) -> Known<Fact<Members>> {
        Known::Is(Fact { value: self.b.chain.members(), block: 1, read: u64::MAX })
    }

    fn current(&self, owner: &str, _chain: u64, _since: u64) -> Known<Fact<String>> {
        Known::Is(Fact { value: owner.to_string(), block: 1, read: u64::MAX })
    }

    fn ask(&self, _owner: &str, _want: &Want) {}

    fn locals(&self) -> Vec<(String, String)> {
        self.home().locals()
    }

    fn title(&self, case: &Case) -> String {
        self.home().title(case)
    }

    fn now(&self) -> u64 {
        self.at
    }

    fn stamp(&self) -> u64 {
        self.at * 1000
    }
}

impl Outbox for Here<'_> {
    fn phase(&self, _owner: &str, _s: &Staged) -> Known<u64> {
        Known::Is(*self.b.chain.phase.borrow())
    }

    fn committed(&self, _owner: &str, s: &Staged, mine: &[String]) -> Known<bool> {
        Known::Is(self.b.chain.committed.borrow().iter().any(|(m, by)| m.eq_ignore_ascii_case(&s.manifest) && mine.iter().any(|x| x.eq_ignore_ascii_case(by))))
    }

    fn reading(&self, _owner: &str, _s: &Staged) -> Known<(Members, String)> {
        Known::Is((self.b.chain.members(), self.b.chain.judge.clone()))
    }

    fn originals(&self, s: &Staged) -> Option<Vec<File>> {
        eravon_dispute::seal::originals(&eravon_dispute::outbox::origins_of(&s.origins), &s.manifest_bytes).ok()
    }

    fn seal(&self, _owner: &str, s: &Staged, files: &[File], _judge: &str) -> eravon_dispute::outbox::Sealed {
        eravon_dispute::seal::seal_for(&s.manifest_bytes, files, self.b.picked.borrow().clone().unwrap_or_else(|| Ok(self.b.pick())))
    }

    fn mine(&self, _owner: &str) -> Vec<String> {
        vec![self.b.me.clone()]
    }
}

fn one(recipient: &str) -> Pick {
    use galeed::json::{self, Value};
    let mut k = [0u8; 32];
    k[31] = 1;
    let key = galeed::cryptox::Privkey::from_bytes(&k).expect("a key");
    let judge = galeed::hexform::encode(&key.address());
    let entry = |seq: u64, prev: Option<&str>, kind: &str, body: &str| {
        let mut six = vec![
            ("body".to_string(), json::read(body.as_bytes()).expect("a body")),
            ("entryType".to_string(), Value::Str(kind.into())),
            ("judge".to_string(), Value::Str(judge.clone())),
            ("prev".to_string(), prev.map_or(Value::Null, |p| Value::Str(p.into()))),
            ("seq".to_string(), Value::Int(seq)),
            ("spec".to_string(), Value::Str(galeed::LAW.into())),
        ];
        let signed = galeed::sign::sign_as(&key, &json::canonical(&Value::Obj(six.clone())).expect("canonical"), galeed::literals::SEAT_JUDGE, galeed::LAW).expect("signed");
        six.push(("sig".to_string(), Value::Str(galeed::hexform::encode(&signed.sig))));
        json::canonical(&Value::Obj(six)).expect("canonical")
    };
    let id = |b: &[u8]| galeed::hexform::encode(&galeed::cryptox::sha256(b));
    let g = entry(0, None, "genesis", r#"{"statement_md":""}"#);
    let b1 = entry(1, Some(&id(&g)), "keybinding", &format!(r#"{{"effective":1,"recipient":"{recipient}"}}"#));
    let rec = |n: u64, b: &[u8]| format!(r#"{{"chainId":1,"blockNumber":{n},"blockTimestamp":{n},"tx":"0x{n:064x}","sender":"{judge}","hash":"{}","verdict":"counted","entry":"{}"}}"#, id(b), galeed::hexform::encode(b));
    let text = format!(r#"{{"root":"{judge}","anchors":[{},{}],"basis":{{"chains":[{{"chainId":1,"fromBlock":0,"toBlock":100,"registries":[],"senders":["{judge}"]}}]}}}}"#, rec(1, &g), rec(2, &b1));
    eravon_evidence::recipients::pick(&json::read_open(text.as_bytes()).expect("an audit"))
}

impl Bench {
    pub fn new(tag: &str) -> Bench {
        let knobs = stand::Knobs::default();
        let refuse = knobs.refuse_to.clone();
        let stand = stand::start(&knobs).expect("the local relay and file station listen");
        eravon_casepost::table::set_stations(Some(eravon_casepost::table::Stations { directory: vec![stand.relay.clone()], inbox: vec![stand.relay.clone()], files: vec![stand.files.clone()] }));
        let root = std::env::temp_dir().join(format!("eravon-post-bench-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let data = root.join("data").display().to_string();
        std::fs::create_dir_all(&data).expect("the data root");
        let me = {
            use eravon_vault::{identity, places, register, roles::Role};
            let _ = places::set(places::Places { key_account: places::ACCOUNT.to_string(), machine_dir: Some(PathBuf::from(&data)), user_home: None });
            assert!(eravon_vault::keybox::set_light_kdf(None), "the light level set once");
            eravon_vault::keybox::set_pin(PIN).expect("the key box opens");
            let s = eravon_vault::key::Secret::take(BUYER).expect("the buyer's key");
            let row = register::change(|reg| identity::add_existing(reg, &s, Role::Grantee, false, "")).expect("the buyer is listed");
            let old = row.home(Role::Grantee).expect("a seated home");
            register::change_listed(|reg| Ok(identity::rehome(reg, &old, std::path::Path::new(&data)))).expect("the register follows");
            row.address(Role::Grantee).expect("a seated key").hex().to_ascii_lowercase()
        };
        assert_eq!(me, address(&BUYER));
        eravon_vault::store::open_write(&data, crate::house::seam::WRITER, NOW).expect("the store opens").init_identity(&me, NOW).expect("the buyer is in the store");
        let mut session = eravon_vault::session::Session::locked(&data);
        session.unlock(PIN).expect("the home unlocks");
        let (relay, files) = (stand.relay.clone(), stand.files.clone());
        ops::write_set(&data, NOW, |p| {
            p.on = true;
            p.inbox = vec![relay.clone()];
            p.files = vec![files.clone()];
            Ok(())
        })
        .expect("messages are set up here");
        let chain = std::rc::Rc::new(Chain { parties: RefCell::new(vec![address(&BUYER), address(&SELLER)]), judge: address(&JUDGE), committed: RefCell::new(Vec::new()), phase: RefCell::new(3) });
        let set = Set { on: true, inbox: vec![stand.relay.clone()], files: vec![stand.files.clone()] };
        let seller = Peer { key: SELLER, me: address(&SELLER), set, chain: chain.clone(), kept: RefCell::new(BTreeMap::new()) };
        let b = Bench { stand, root, data, me, session, chain, seller, age: galeed::cryptox::AgeIdentity::generate(), refuse, picked: RefCell::new(None) };
        let published = post::publish(&b.here(), &b.me, &b.here().set().expect("set up here"), true);
        assert!(!published.is_empty() && published.iter().all(|(_, ok)| *ok), "this home publishes its binding: {published:?}");
        let published = post::publish(&b.seller, &b.seller.me, &b.seller.set, true);
        assert!(!published.is_empty() && published.iter().all(|(_, ok)| *ok), "the other party publishes its binding: {published:?}");
        b
    }

    pub fn here(&self) -> Here<'_> {
        Here { b: self, at: NOW }
    }

    pub fn here_at(&self, at: u64) -> Here<'_> {
        Here { b: self, at }
    }

    pub fn evidence_rows(&self) -> Vec<(String, String)> {
        let book = self.book_here();
        let outbox = eravon_dispute::outbox::list(&self.data, &self.me).unwrap_or_default();
        let members = self.chain.members();
        let shown = super::rows::Shown { me: &self.me, book: &book, members: Some(&members), labels: &[], live: false, pulled_at: None, outbox: &outbox, judges: &[] };
        let line = line_of("judge", &members, &self.me);
        let list = shown.list(&line, 0, 200, false, None);
        super::rows::list(&list, "messages").iter().filter(|m| super::rows::text(m, "kind") == "evidence").map(|m| (super::rows::text(m, "id"), super::rows::text(super::rows::get(m, "evidence").unwrap_or(&eravon_literals::json::Out::Null), "state"))).collect()
    }

    pub fn case(&self) -> CaseRef {
        CaseRef { case: case(), title: INSTANCE.into(), seat: eravon_store::vault::Seat::Buyer }
    }

    pub fn judge(&self) -> stand::judge::Desk {
        stand::judge::Desk { identity: JUDGE, directory: vec![self.stand.relay.clone()], inbox: vec![self.stand.relay.clone()], files: vec![self.stand.files.clone()], now: NOW }
    }

    pub fn pick(&self) -> Pick {
        one(&self.age.recipient())
    }

    pub fn refusing(&self, keys: &[String]) {
        *self.refuse.lock().unwrap_or_else(|p| p.into_inner()) = keys.to_vec();
    }

    pub fn seller_key(&self) -> String {
        eravon_casepost::hexs::lower(&eravon_casepost::book::Me::of(&self.seller, &self.seller.me).expect("the seller's messaging key").key)
    }

    pub fn pull_here(&self) -> post::Pulled {
        let h = self.here();
        post::pull_all(&h, Some(&h)).expect("this home pulls")
    }

    pub fn pull_seller(&self) -> post::Pulled {
        post::pull_all(&self.seller, None).expect("the other party pulls")
    }

    pub fn book_here(&self) -> post::Book {
        ops::book_of(&self.data, &self.me, &self.case()).expect("this home's book")
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        eravon_casepost::table::set_stations(None);
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

pub(crate) fn kinds(b: &post::Book) -> Vec<Type> {
    b.entries.iter().filter_map(|e| eravon_casepost::letter::read(&e.letter).map(|l| l.kind)).collect()
}

pub(crate) fn line_of(word: &str, m: &Members, me: &str) -> Line {
    post::line_of(word, m, me).expect("a line")
}
