mod common;

use common::{node, Home, PIN};

const NOW: &str = "1758412900";

fn seller(tag: &str) -> Home {
    let mut h = Home::bare(tag);
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "the vault is made: {} {}", made.text, made.err);
    h.address = made.get("address");
    h
}

fn in_process(h: &Home) {
    // SAFETY: each test here is the only one in its process; the in-process reads below take the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
}

fn add(h: &Home, n: eravon_literals::constants::Network, nodes: &[String]) {
    eravon_vault::store::change_home(h.data_s(), &h.address, |s| {
        let c = eravon_seal::ground::Chain { nodes: nodes.to_vec(), ..eravon_vault::chains::factory(&n) };
        eravon_vault::chains::put(s, c, eravon_vault::chains::Measured::default());
    })
    .expect("a chain is added");
    eravon_store::writer::let_go(h.data_s());
}

#[test]
fn an_order_held_on_two_chains_must_be_named_and_records_without_a_chain_take_the_first_chain_before_a_second_lands() {
    let h = seller("order-chains");
    in_process(&h);
    let (first, second) = (node(), node());
    let own = eravon_literals::constants::default_network().chain_id;
    let r = h.run(&["seller-settings-endpoints", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", &own.to_string(), "--nodes", &first.url], |_| {});
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    let instance = "0x00000000000000000000000000000000000000d1";
    let order = |id: &str, chain: Option<u64>| {
        let mut o = eravon_watch::order::Order {
            id: id.into(),
            case_id: format!("0x{}", "ab".repeat(32)),
            instance: instance.into(),
            buyer_key: common::TO.into(),
            buyer_payout: String::new(),
            verdict: String::new(),
            token: String::new(),
            need: String::new(),
            open_by: 0,
            candidate: 0,
            expiry: 0,
            state: eravon_watch::order::State::Deployed,
            balance: String::new(),
            gap: String::new(),
            note: String::new(),
            notice: String::new(),
            notice_at: 0,
            deploy_tx: String::new(),
            expire_tx: String::new(),
            source: "scan".into(),
            opened: 0,
            extra: Vec::new(),
        };
        if let Some(c) = chain {
            o.set_chain(c);
        }
        eravon_watch::order::save(h.data_s(), "t", 1_758_412_850, &h.address, &o, &[]).expect("the record is kept");
        eravon_store::writer::let_go(h.data_s());
    };
    order("old", None);
    let mut s = eravon_goods::draft::Draft::default();
    s.name = "旧草稿".into();
    let st = eravon_vault::store::open_write(h.data_s(), "t", 1_758_412_850).expect("writable");
    st.put(&h.address, eravon_store::record::Kind::Product, "p-old", &[("draft".to_string(), "true".into())], &[(eravon_goods::goods::PART_DRAFT.to_string(), s.seal())], 1_758_412_850).expect("an old draft without a chain");
    drop(st);
    eravon_store::writer::let_go(h.data_s());
    let stamped = eravon_cli::deskops::chain::stamp_first(h.data_s(), "t", 1_758_412_860, &h.address).expect("stamps");
    eravon_store::writer::let_go(h.data_s());
    assert_eq!(stamped, 2, "the old record and the old draft take the one chain the home stands on");
    assert_eq!(eravon_watch::order::load(h.data_s(), &h.address, "old").expect("still there").chain(), Some(own), "victim: an old order read on another chain once the first one changes");
    assert_eq!(eravon_goods::goods::chain_of(&eravon_vault::store::open_read(h.data_s()).expect("readable"), &h.address, &eravon_goods::goods::record(h.data_s(), &h.address, "p-old").expect("the draft")), Some(own));
    add(&h, eravon_literals::constants::NETWORK_OP, &[second.url.clone()]);
    assert_eq!(eravon_cli::deskops::chain::stamp_first(h.data_s(), "t", 1_758_412_870, &h.address).expect("nothing to do"), 0, "a home of two chains stamps nothing");
    order("twin", Some(10));
    let asked = |n: &common::Node| n.questions.lock().unwrap_or_else(|e| e.into_inner()).len();
    let before = (asked(&first), asked(&second));
    let show = h.run(&["seller-order-show", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--instance", instance], |_| {});
    assert!(show.text.contains("E_CHAIN_PICK") && show.text.contains(&own.to_string()) && show.text.contains("10"), "an order on two chains is named by --chain; the refusal lists both: {}", show.text);
    assert_eq!((asked(&first), asked(&second)), before, "the refusal asks no node");
    assert_ne!(eravon_watch::order::record_id(h.data_s(), &h.address, &format!("0x{}", "cd".repeat(32)), 10), "", "a fresh case takes its own name");
}

