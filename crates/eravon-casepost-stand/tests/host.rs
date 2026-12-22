#[path = "../src/stand/mod.rs"]
#[allow(dead_code)]
mod stand;

use eravon_casepost::host::{Fact, Host, Keys, Known, Said, Set, Shelf, Store, Want};
use eravon_casepost::letter::Case;
use eravon_casepost::member::{self, Members, Reading, SeatRead};
use eravon_casepost::post;
use std::cell::RefCell;
use std::collections::BTreeMap;

const NOW: u64 = 1_765_000_000;
const BUYER: [u8; 32] = [0x71; 32];
const SELLER: [u8; 32] = [0x72; 32];
const JUDGE: [u8; 32] = [0x73; 32];

type Rec = (Vec<(String, String)>, BTreeMap<String, Vec<u8>>);

struct Mem {
    keys: stand::keys::Raw,
    me: String,
    set: Set,
    reading: Reading,
    kept: RefCell<BTreeMap<(String, String, String), Rec>>,
}

fn shelf(s: Shelf) -> String {
    format!("{s:?}")
}

impl Store for Mem {
    fn fields(&self, owner: &str, s: Shelf, name: &str) -> Result<Option<Vec<(String, String)>>, Said> {
        Ok(self.kept.borrow().get(&(owner.to_string(), shelf(s), name.to_string())).map(|r| r.0.clone()))
    }

    fn part(&self, owner: &str, s: Shelf, name: &str, part: &str) -> Result<Option<Vec<u8>>, Said> {
        Ok(self.kept.borrow().get(&(owner.to_string(), shelf(s), name.to_string())).and_then(|r| r.1.get(part).cloned()))
    }

    fn put(&self, owner: &str, s: Shelf, name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), Said> {
        let mut k = self.kept.borrow_mut();
        let r = k.entry((owner.to_string(), shelf(s), name.to_string())).or_insert_with(|| (Vec::new(), BTreeMap::new()));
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

impl Keys for Mem {
    fn address(&self, owner: &str) -> Result<String, Said> {
        self.keys.address(owner)
    }

    fn derive(&self, owner: &str, info: &str) -> Result<[u8; 32], Said> {
        self.keys.derive(owner, info)
    }

    fn sign(&self, owner: &str, text: &str) -> Result<[u8; 65], Said> {
        self.keys.sign(owner, text)
    }
}

impl Host for Mem {
    fn set(&self) -> Option<Set> {
        Some(self.set.clone())
    }

    fn facts(&self, _owner: &str, case: &Case, _since: u64) -> Known<Fact<Members>> {
        let r = Reading { case: case.clone(), ..self.reading.clone() };
        match r.members() {
            Ok(m) => Known::Is(Fact { value: m, block: 1, read: u64::MAX }),
            Err(e) => Known::No(eravon_casepost::host::said(e)),
        }
    }

    fn current(&self, owner: &str, _chain: u64, _since: u64) -> Known<Fact<String>> {
        Known::Is(Fact { value: owner.to_string(), block: 1, read: u64::MAX })
    }

    fn ask(&self, _owner: &str, _want: &Want) {}

    fn stamp(&self) -> u64 {
        NOW * 1000
    }

    fn locals(&self) -> Vec<(String, String)> {
        vec![(self.me.clone(), "party".to_string())]
    }

    fn title(&self, case: &Case) -> String {
        case.venue.clone()
    }

    fn now(&self) -> u64 {
        NOW
    }
}

#[test]
fn two_members_of_a_case_exchange_a_letter_with_a_file_through_a_host_that_only_answers_its_ports() {
    let st = stand::start(&stand::Knobs::default()).expect("the local stand listens");
    eravon_casepost::table::set_stations(Some(eravon_casepost::table::Stations { directory: vec![st.relay.clone()], inbox: vec![st.relay.clone()], files: vec![st.files.clone()] }));
    let a = stand::keys::address;
    let case = Case::new(31337, "0x00000000000000000000000000000000000000aa", "0x9").expect("a case");
    let reading = Reading { case: case.clone(), roles: "buyer,seller".into(), parties: vec![a(&BUYER), a(&SELLER)], seats: vec![SeatRead { judge: a(&JUDGE), state: member::SEATED }], current: vec![] };
    let set = Set { on: true, inbox: vec![st.relay.clone()], files: vec![st.files.clone()] };
    let host = |k: [u8; 32]| Mem { keys: stand::keys::Raw(k), me: a(&k), set: set.clone(), reading: reading.clone(), kept: RefCell::new(BTreeMap::new()) };
    let (buyer, seller) = (host(BUYER), host(SELLER));
    for h in [&buyer, &seller] {
        let published = post::publish(h, &h.me, &h.set, true);
        assert!(!published.is_empty() && published.iter().all(|(_, ok)| *ok), "each side publishes its binding and its two lists: {published:?}");
    }
    let c = post::CaseRef { case: case.clone(), title: case.venue.clone(), seat: "party".into() };
    let sent = post::send(&buyer, &buyer.me, &c, "all", "合同在附件里", Some(("合同.pdf".into(), b"%PDF the contract".to_vec()))).expect("the buyer sends a letter with a file");
    let seller_row = sent.to.iter().find(|d| d.address == seller.me).expect("the seller is one of the recipients");
    assert_eq!(seller_row.state, "delivered", "{:?}", sent.to);

    let pulled = post::pull_all(&seller, None).expect("the seller pulls");
    assert_eq!(pulled.kept, 1, "victim: a seller whose host answers every port and still never sees the buyer's letter");
    let got = post::book_of(&seller, &seller.me, &c).expect("the seller's book");
    let entry = got.entries.iter().find(|e| e.letter.id_hex() == sent.id).expect("the letter is in the seller's book").clone();
    let (stored, file) = post::fetch_file(&seller, &seller.me, &c, &sent.id).expect("the seller fetches the file");
    assert_eq!(file.plain, b"%PDF the contract", "the file comes back with both hashes right");
    assert_eq!(post::fetched(&seller, &seller.me, &c, &stored, &file, "/tmp/合同.pdf").expect("the receipt goes out"), "sent");
    assert!(!entry.mine);

    post::pull_all(&buyer, None).expect("the buyer pulls");
    let mine = post::book_of(&buyer, &buyer.me, &c).expect("the buyer's book");
    let to_seller = mine.deliveries(&sent.id).into_iter().find(|d| d.address == seller.me).expect("the seller's row");
    assert_eq!(to_seller.state, "received", "victim: a buyer who cannot tell the seller has the contract in hand");
    eravon_casepost::table::set_stations(None);
}

#[test]
fn the_case_post_component_names_no_store_session_or_vault_of_this_product() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../eravon-casepost");
    let mut files = vec![root.join("Cargo.toml")];
    for e in std::fs::read_dir(root.join("src")).expect("the component's sources").flatten() {
        files.push(e.path());
    }
    for f in files {
        let text = std::fs::read_to_string(&f).expect("a source reads");
        for w in ["eravon-store", "eravon_store", "eravon-vault", "eravon_vault", "eravon-dispute", "eravon_dispute", "eravon-cli", "eravon_cli"] {
            assert!(!text.contains(w), "{} names {w}: the component reaches the product only through its host's ports", f.display());
        }
    }
}
