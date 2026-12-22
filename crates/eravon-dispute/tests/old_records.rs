use eravon_casepost::post;
use eravon_dispute::host::Kept;
use eravon_store::record::Kind;

const NOW: u64 = 1_765_000_000;
const KEY: [u8; 32] = [0x51; 32];
const VENUE: &str = "0x00000000000000000000000000000000000000aa";

fn s(x: &str) -> String {
    x.to_string()
}

#[test]
fn a_case_book_the_post_state_and_a_staged_package_written_by_the_last_build_read_back_through_the_component() {
    let d = std::env::temp_dir().join(format!("eravon-old-records-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a scratch folder");
    let data = d.to_string_lossy().to_string();
    {
        use eravon_vault::{identity, places, register, roles::Role};
        let _ = places::set(places::Places { key_account: places::ACCOUNT.to_string(), machine_dir: Some(d.clone()), user_home: None });
        assert!(eravon_vault::keybox::set_light_kdf(None), "the light level set once, before any derivation");
        eravon_vault::keybox::set_pin("27618394").expect("the key box opens");
        let s = eravon_vault::key::Secret::take(KEY).expect("the party's key");
        let row = register::change(|reg| identity::add_existing(reg, &s, Role::Grantee, false, "")).expect("the party is listed");
        let old = row.home(Role::Grantee).expect("a seated home");
        register::change_listed(|reg| Ok(identity::rehome(reg, &old, &d))).expect("the register follows");
    }
    let me = eravon::cryptox::address_of_privkey(&KEY).map(|a| eravon_casepost::hexs::prefixed(&a)).expect("an address");
    let me = me.as_str();
    let st = eravon_vault::store::open_write(&data, "test", NOW).expect("the store opens");
    st.init_identity(me, NOW).expect("the key is in the store");
    let book_fields = vec![(s("chain"), s("1")), (s("venue"), s(VENUE)), (s("case"), s("0x9")), (s("seat"), s("buyer")), (s("title"), s("订单 9")), (s("mute"), s("1")), (s("closed"), s("0")), (s("next"), s("3")), (s("segs"), s("1")), (s("read:group"), s("2"))];
    let book_parts = vec![
        (s("seg-0"), b"[]".to_vec()),
        (s("out"), br#"[{"id":"ab","to":[{"address":"0x00000000000000000000000000000000000000c2","seat":"judge","state":"received","why":null}]}]"#.to_vec()),
        (s("files"), br#"[{"id":"ab","state":"fetched","path":"/tmp/f.pdf"}]"#.to_vec()),
        (s("members"), br#"[{"address":"0x00000000000000000000000000000000000000c2","closed":true,"at":5}]"#.to_vec()),
    ];
    let id = post::case_record(&eravon_casepost::letter::Case::new(1, VENUE, "0x9").expect("a case"));
    st.put(me, Kind::CasePost, &id, &book_fields, &book_parts, NOW).expect("a book as the last build wrote it");
    let mine_fields = vec![(s("since"), s("100")), (s("pub:wss://r"), s("200")), (s("mark:wss://r"), s("300"))];
    let mine_parts = vec![(s("seen"), br#"["seen-one"]"#.to_vec()), (s("wait"), b"[]".to_vec()), (s("refused"), br#"["refused-one"]"#.to_vec())];
    st.put(me, Kind::CasePost, post::SELF_ID, &mine_fields, &mine_parts, NOW).expect("the post state as the last build wrote it");
    let staged_fields = vec![(s("instance"), s("0xi")), (s("chain"), s("1")), (s("case"), s("0x9")), (s("manifest"), s("m")), (s("kit"), s("k")), (s("drop"), s("")), (s("for"), s("0xj")), (s("state"), s("staged")), (s("why"), s("")), (s("judge"), s("0xj")), (s("letter"), s("")), (s("hold"), s("1")), (s("plain"), s("a.pdf\tapplication/pdf")), (s("sealedNames"), s(""))];
    let staged_parts = vec![(s("m"), b"manifest".to_vec()), (s("f0"), b"%PDF".to_vec())];
    st.put(me, Kind::EvidenceOutbox, "ob-1", &staged_fields, &staged_parts, NOW).expect("a staged package as the last build wrote it");
    drop(st);

    let kept = Kept { data: &data, writer: "test", now: NOW };
    let books = post::books(&kept, me).expect("the books read");
    assert_eq!(books.len(), 1, "victim: one whose case post vanished after the update: {books:?}");
    let b = &books[0];
    assert_eq!((b.title.as_str(), b.seat.as_str(), b.mute, b.next, b.read.clone()), ("订单 9", "buyer", true, 3, vec![(s("group"), 2)]));
    assert_eq!(b.deliveries("ab").first().map(|x| x.state.clone()), Some(s("received")), "the receipt already had");
    assert_eq!(b.files, vec![(s("ab"), s("fetched"), Some(s("/tmp/f.pdf")))]);
    assert_eq!(b.members, vec![(s("0x00000000000000000000000000000000000000c2"), true, 5)]);
    let m = post::mine_of(&kept, me);
    assert_eq!((m.since, m.published.clone(), m.marks.clone(), m.seen.clone(), m.refused.clone()), (100, vec![(s("wss://r"), 200)], vec![(s("wss://r"), 300)], vec![s("seen-one")], vec![s("refused-one")]), "the stations' marks: no letter pulled twice or missed");
    let staged = eravon_casepost::outbox::list(&kept, me).expect("the outbox reads");
    assert_eq!(staged.len(), 1, "victim: a party whose staged evidence was never sent after the update");
    let x = &staged[0];
    assert_eq!((x.instance.as_str(), x.state.as_str(), x.delivery(), x.origins.kit.as_deref(), x.plain.len(), x.manifest_bytes.as_slice()), ("0xi", "staged", true, Some("k"), 1, b"manifest".as_slice()), "a record written with the old hold mark still reads as a delivery");
    let _ = std::fs::remove_dir_all(&d);
}

struct Product([u8; 32]);

impl eravon_casepost::host::Keys for Product {
    fn address(&self, _owner: &str) -> Result<String, eravon_casepost::host::Said> {
        eravon::cryptox::address_of_privkey(&self.0).map(|a| eravon_casepost::hexs::prefixed(&a)).ok_or_else(|| (s("E_MSG_KEY"), s("no key")))
    }

    fn derive(&self, _owner: &str, info: &str) -> Result<[u8; 32], eravon_casepost::host::Said> {
        eravon_vault::session::derived(&self.0, info).ok_or_else(|| (s("E_MSG_KEY"), s("expand")))
    }

    fn sign(&self, _owner: &str, text: &str) -> Result<[u8; 65], eravon_casepost::host::Said> {
        eravon_vault::session::text_signed(&self.0, text).ok_or_else(|| (s("E_MSG_KEY"), s("sign")))
    }
}

#[test]
fn the_vaults_own_derivation_and_signature_give_the_messaging_key_and_binding_byte_for_byte_as_before() {
    let k = Product([0x11; 32]);
    let me = eravon_casepost::book::Me::of(&k, "").expect("the messaging key");
    assert_eq!(eravon_casepost::hexs::lower(&me.comm), "110f1df9bb85b74cebc6b2a3d34259192beb444f7f2c9793ef35aefa46cf44bc", "victim: a member whose messaging key changed when the identity key stayed in the vault");
    let e = eravon_casepost::book::binding(&k, "", &me, true, 100).expect("the binding");
    assert!(e.content.contains("\"sig\":\"0x0d4af7002efa8d271694d4b8c9bb845648e5fa3ca0d8d5efe7d7ee1e9814f78a6c251882131d7a299a511ccbbc50435121d613308c0627bf233074db84a661f91b\""), "an old binding still stands as written: {}", e.content);
}
