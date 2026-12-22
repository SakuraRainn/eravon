#[path = "../../eravon-casepost-stand/src/stand/mod.rs"]
#[allow(dead_code)]
mod stand;

use std::cell::RefCell;
use std::path::Path;

use eravon_casepost::book::{self, Me};
use eravon_casepost::member::{self, Reading, SeatRead};
use eravon_dispute::outbox::{self, Reads, Staged, Stations};
use eravon_dispute::seal::{Origins, Pick, MANIFEST_NAME, SEALED_SUFFIX};
use eravon_dispute::view::PostRead;
use eravon_dispute::Why;
use eravon_evidence as k6;
use eravon_zikaron as a4;
use stand::judge::{Desk, Kept, Unmatched};

const NOW: u64 = 1_765_000_000;
const BUYER: [u8; 32] = [0x51; 32];
const SELLER: [u8; 32] = [0x52; 32];
const JUDGES: [[u8; 32]; 3] = [[0x61; 32], [0x62; 32], [0x63; 32]];
const INSTANCE: &str = "0x00000000000000000000000000000000000000aa";
const CASE: &str = "0x7";

fn seat_party(data: &str) {
    use eravon_vault::{identity, places, register, roles::Role};
    let _ = places::set(places::Places { key_account: places::ACCOUNT.to_string(), machine_dir: Some(std::path::PathBuf::from(data)), user_home: None });
    assert!(eravon_vault::keybox::set_light_kdf(None), "the light level set once, before any derivation");
    eravon_vault::keybox::set_pin("27618394").expect("the key box opens");
    let s = eravon_vault::key::Secret::take(BUYER).expect("the party's key");
    let row = register::change(|reg| identity::add_existing(reg, &s, Role::Grantee, false, "")).expect("the party is listed");
    let old = row.home(Role::Grantee).expect("a seated home");
    register::change_listed(|reg| Ok(identity::rehome(reg, &old, std::path::Path::new(data)))).expect("the register follows");
}

fn tmp(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("eravon-delivery-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a scratch folder");
    d
}

fn put(p: &Path, b: &[u8]) {
    std::fs::create_dir_all(p.parent().expect("a parent")).expect("a folder");
    std::fs::write(p, b).expect("a file");
}

fn sheet(root: &Path, me: &str) -> (Origins, Vec<u8>) {
    let drop = root.join("drop");
    let kit = root.join("kit");
    put(&drop.join("contract.pdf"), b"%PDF contract");
    put(&drop.join("chat/day1.txt"), "第一天的聊天".as_bytes());
    put(&kit.join("records/one.json"), b"{\"r\":1}");
    let mut items = k6::listing::items_from_tree(&drop, "", "application/octet-stream").expect("the dropped half");
    items.extend(k6::listing::items_from_tree(&kit, a4::seam::kit_prefix(), "application/octet-stream").expect("the kit half"));
    items.sort_by(|a, b| a.name().as_bytes().cmp(b.name().as_bytes()));
    let ev = eravon_dispute::evidence::sheet_for(items, Origins::default(), me, INSTANCE, &format!("0x{:0>64}", "7"), 1, &format!("0x{}", "ee".repeat(20)), None).expect("a manifest");
    (Origins { kit_root: Some(kit.to_string_lossy().to_string()), drop: Some(drop.to_string_lossy().to_string()) }, ev.bytes)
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
    k6::recipients::pick(&json::read_open(text.as_bytes()).expect("an audit"))
}

fn address(k: &[u8; 32]) -> String {
    stand::keys::address(k)
}

struct Chain {
    judge: RefCell<usize>,
    reads: RefCell<usize>,
}

struct Host {
    data: String,
    raw: stand::keys::Raw,
}

impl Host {
    fn kept(&self) -> eravon_dispute::host::Kept<'_> {
        eravon_dispute::host::Kept { data: &self.data, writer: "test", now: NOW }
    }
}

impl eravon_casepost::host::Store for Host {
    fn fields(&self, owner: &str, shelf: eravon_casepost::host::Shelf, name: &str) -> Result<Option<Vec<(String, String)>>, eravon_casepost::host::Said> {
        self.kept().fields(owner, shelf, name)
    }
    fn part(&self, owner: &str, shelf: eravon_casepost::host::Shelf, name: &str, part: &str) -> Result<Option<Vec<u8>>, eravon_casepost::host::Said> {
        self.kept().part(owner, shelf, name, part)
    }
    fn put(&self, owner: &str, shelf: eravon_casepost::host::Shelf, name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), eravon_casepost::host::Said> {
        self.kept().put(owner, shelf, name, fields, parts)
    }
    fn names(&self, owner: &str, shelf: eravon_casepost::host::Shelf) -> Result<Vec<String>, eravon_casepost::host::Said> {
        self.kept().names(owner, shelf)
    }
    fn delete(&self, owner: &str, shelf: eravon_casepost::host::Shelf, name: &str) -> Result<(), eravon_casepost::host::Said> {
        self.kept().delete(owner, shelf, name)
    }
}

impl eravon_casepost::host::Keys for Host {
    fn address(&self, owner: &str) -> Result<String, eravon_casepost::host::Said> {
        self.raw.address(owner)
    }
    fn derive(&self, owner: &str, info: &str) -> Result<[u8; 32], eravon_casepost::host::Said> {
        self.raw.derive(owner, info)
    }
    fn sign(&self, owner: &str, text: &str) -> Result<[u8; 65], eravon_casepost::host::Said> {
        self.raw.sign(owner, text)
    }
}

impl eravon_casepost::host::Host for Host {
    fn set(&self) -> Option<eravon_casepost::host::Set> {
        None
    }
    fn facts(&self, _owner: &str, _case: &eravon_casepost::letter::Case, _since: u64) -> eravon_casepost::host::Known<eravon_casepost::host::Fact<eravon_casepost::member::Members>> {
        eravon_casepost::host::Known::NotYet
    }
    fn current(&self, owner: &str, _chain: u64, _since: u64) -> eravon_casepost::host::Known<eravon_casepost::host::Fact<String>> {
        eravon_casepost::host::Known::Is(eravon_casepost::host::Fact { value: owner.to_string(), block: 1, read: u64::MAX })
    }
    fn ask(&self, _owner: &str, _want: &eravon_casepost::host::Want) {}
    fn locals(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn title(&self, case: &eravon_casepost::letter::Case) -> String {
        case.venue.clone()
    }
    fn now(&self) -> u64 {
        NOW
    }
    fn stamp(&self) -> u64 {
        NOW * 1000
    }
}

impl Chain {
    fn post(&self) -> PostRead {
        PostRead { roles: "buyer,seller".into(), parties: vec![address(&BUYER), address(&SELLER), "0x00000000000000000000000000000000000000f1".into()], seats: vec![(address(&JUDGES[*self.judge.borrow()]), member::SEATED)], accepted: 1, current: vec![], phase: 3 }
    }

    fn reading(&self) -> Reading {
        let p = self.post();
        Reading { case: eravon_casepost::letter::Case::new(1, INSTANCE, CASE).expect("a case"), roles: p.roles, parties: p.parties, seats: p.seats.into_iter().map(|(judge, state)| SeatRead { judge, state }).collect(), current: vec![] }
    }
}

impl Reads for Chain {
    fn phase(&self, _s: &Staged) -> Result<u64, Why> {
        *self.reads.borrow_mut() += 1;
        Ok(3)
    }

    fn committed(&self, _s: &Staged, _mine: &[String]) -> Result<bool, Why> {
        *self.reads.borrow_mut() += 1;
        Ok(true)
    }

    fn read(&self, _s: &Staged) -> Result<Option<PostRead>, Why> {
        *self.reads.borrow_mut() += 1;
        Ok(Some(self.post()))
    }
}

fn publish(me: &[u8; 32], relay: &str, files: &str) {
    let m = Me::of(&stand::keys::Raw(*me), "").expect("a member");
    let mut s = book::Session::new(&[relay.to_string()], NOW);
    for e in book::statements(&stand::keys::Raw(*me), "", &m, true, &[relay.to_string()], &[files.to_string()], NOW).expect("statements") {
        for (_, r) in s.publish_all(&e, Some(&m.comm)) {
            r.expect("the stand takes it");
        }
    }
    s.close();
}

fn evidence_of(d: &Desk, r: &Reading, letter: &str) -> Kept {
    d.pull(r).expect("the judge pulls").into_iter().find(|k| k.letter.event.id_hex() == letter).expect("the evidence letter reached the judge")
}

fn opener(age: &galeed::cryptox::AgeIdentity) -> impl Fn(&[(String, Vec<u8>)]) -> Option<Vec<u8>> + '_ {
    move |parts: &[(String, Vec<u8>)]| parts.iter().find(|(n, _)| *n == format!("{MANIFEST_NAME}{SEALED_SUFFIX}")).and_then(|(_, b)| galeed_evidence::decrypt(age, b))
}

#[test]
fn a_new_judge_gets_evidence_sealed_to_them_and_a_mismatch_is_never_receipted() {
    let st = stand::start(&stand::Knobs::default()).expect("the local stand listens");
    for k in [BUYER, SELLER, JUDGES[0], JUDGES[1], JUDGES[2]] {
        publish(&k, &st.relay, &st.files);
    }
    let me = address(&BUYER);
    let root = tmp("judge");
    let data = root.join("data").to_string_lossy().to_string();
    let (origins, manifest) = sheet(&root, &me);
    let files = eravon_dispute::seal::originals(&origins, &manifest).expect("the originals read back");
    let ages = [galeed::cryptox::AgeIdentity::generate(), galeed::cryptox::AgeIdentity::generate(), galeed::cryptox::AgeIdentity::generate()];
    let picks: Vec<(String, String)> = (0..3).map(|i| (address(&JUDGES[i]), ages[i].recipient())).collect();
    let pick = |j: &str| -> Result<Pick, Why> { picks.iter().find(|(a, _)| a.eq_ignore_ascii_case(j)).map(|(_, r)| one(r)).ok_or_else(|| ("E_EVIDENCE_NO_RECIPIENT".to_string(), j.to_string())) };
    let at = Stations { directory: vec![st.relay.clone()], inbox: vec![st.relay.clone()], files: vec![st.files.clone()] };
    eravon_casepost::table::set_stations(Some(eravon_casepost::table::Stations { directory: vec![st.relay.clone()], inbox: vec![st.relay.clone()], files: vec![st.files.clone()] }));
    let chain = Chain { judge: RefCell::new(0), reads: RefCell::new(0) };
    let desk = |i: usize| Desk { identity: JUDGES[i], directory: vec![st.relay.clone()], inbox: vec![st.relay.clone()], files: vec![st.files.clone()], now: NOW };
    seat_party(&data);
    eravon_vault::store::open_write(&data, "test", NOW).expect("the store opens").init_identity(&me, NOW).expect("the party is in the store");
    let mut s = outbox::stage(&data, "test", NOW, &me, INSTANCE, 1, CASE, &manifest, &origins, &files, Some(&[pick(&picks[0].0).expect("a pick")]), outbox::FROM_EVIDENCE).expect("staged");
    outbox::tick_one(&data, "test", NOW, &me, &stand::keys::Raw(BUYER), &chain, &at, &mut s, std::slice::from_ref(&me), &pick).expect("the first tick");
    assert_eq!((s.state.as_str(), s.judge.as_str()), (outbox::DELIVERED, picks[0].0.as_str()), "victim: a party whose committed evidence never reaches the seated judge: {}", s.why);
    let first = evidence_of(&desk(0), &chain.reading(), &s.letter);
    let committed = s.manifest.clone();
    let on_chain = |m: &str| m.eq_ignore_ascii_case(&committed);
    assert_eq!(desk(0).judged(&first, &opener(&ages[0]), &on_chain), Ok(()), "the seated judge opens the manifest and finds the three digests alike");

    *chain.judge.borrow_mut() = 1;
    outbox::tick_one(&data, "test", NOW, &me, &stand::keys::Raw(BUYER), &chain, &at, &mut s, std::slice::from_ref(&me), &pick).expect("the tick after the judge changed");
    assert_eq!((s.state.as_str(), s.judge.as_str()), (outbox::DELIVERED, picks[1].0.as_str()), "victim: a judge seated after a change who never gets the evidence: {}", s.why);
    let second = evidence_of(&desk(1), &chain.reading(), &s.letter);
    assert_eq!(desk(1).judged(&second, &opener(&ages[1]), &on_chain), Ok(()), "victim: a judge seated after a change who gets a copy sealed to the one before and cannot open it");
    assert_eq!(desk(1).judged(&second, &opener(&ages[0]), &on_chain), Err(Unmatched::Manifest), "the first judge's key does not open the copy sealed to the second");
    assert_eq!(desk(1).judged(&second, &opener(&ages[1]), &|_| false), Err(Unmatched::Chain), "a manifest the chain does not hold is not receipted");
    let reads = *chain.reads.borrow();
    assert!(reads > 0, "the delivery only reads the chain; it has no way to write to it");

    let mut odd = s.clone();
    odd.manifest = format!("0x{}", "ab".repeat(32));
    odd.state = outbox::STAGED.into();
    odd.id = "outbox-odd".into();
    outbox::tick_one(&data, "test", NOW, &me, &stand::keys::Raw(BUYER), &chain, &at, &mut odd, std::slice::from_ref(&me), &pick).expect("the odd tick");
    let wrong = evidence_of(&desk(1), &chain.reading(), &odd.letter);
    assert_eq!(desk(1).judged(&wrong, &opener(&ages[1]), &|m| m.eq_ignore_ascii_case(&odd.manifest)), Err(Unmatched::Manifest), "victim: a party told the judge holds evidence whose manifest is not the one the chain committed");

    let host = Host { data: data.clone(), raw: stand::keys::Raw(BUYER) };
    let set = eravon_casepost::host::Set { on: true, inbox: vec![st.relay.clone()], files: vec![st.files.clone()] };
    let mine = [me.clone()];
    let ob = outbox::Chain { w: &chain, mine: &mine, pick: &pick };
    outbox::received(&data, "test", NOW, &me, &s.manifest, &s.letter).expect("the receipt lands");
    let had = outbox::list(&data, &me).expect("the outbox").into_iter().find(|x| x.id == s.id).expect("the record");
    assert!(had.state == outbox::RECEIVED && had.sealed.is_empty() && had.plain.is_empty(), "a receipted record drops its parts");
    *chain.judge.borrow_mut() = 2;
    eravon_casepost::outbox::tick_all(&host, &ob, &me, &set);
    let again = outbox::list(&data, &me).expect("the outbox").into_iter().find(|x| x.id == s.id).expect("the record");
    assert_eq!((again.state.as_str(), again.judge.as_str(), again.was_judge.as_str()), (outbox::DELIVERED, picks[2].0.as_str(), picks[1].0.as_str()), "victim: a new judge who gets nothing because the judge before had already receipted: {}", again.why);
    let third = evidence_of(&desk(2), &chain.reading(), &again.letter);
    assert_eq!(desk(2).judged(&third, &opener(&ages[2]), &on_chain), Ok(()), "the copy is sealed to the new judge, read again from the originals");
    outbox::received(&data, "test", NOW, &me, &again.manifest, &again.letter).expect("the receipt lands");
    std::fs::remove_dir_all(root.join("drop")).expect("the originals moved away");
    *chain.judge.borrow_mut() = 0;
    eravon_casepost::outbox::tick_all(&host, &ob, &me, &set);
    let gone = outbox::list(&data, &me).expect("the outbox").into_iter().find(|x| x.id == s.id).expect("the record");
    assert_eq!((gone.state.as_str(), gone.why.as_str()), (outbox::ON, outbox::WHY_RESELECT), "victim: a party whose new judge would get nothing while the record still said received");
    eravon_casepost::table::set_stations(None);
    let _ = std::fs::remove_dir_all(&root);
}
