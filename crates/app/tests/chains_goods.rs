mod common;

use common::{Home, PIN};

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

fn ints(v: Option<&eravon::json::Value>, k: &str) -> Vec<u64> {
    match v {
        Some(eravon::json::Value::Arr(a)) => a.iter().filter_map(|x| x.member(k).and_then(|c| c.as_int())).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn a_product_on_two_chains_is_one_group_its_list_adds_columns_and_a_chain_must_be_named_for_one_piece() {
    let h = seller("goods-chains");
    in_process(&h);
    add(&h, eravon_literals::constants::NETWORK_OP, &[]);
    let both = h.run(&["seller-product-save", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--title", "两条链的货", "--publish-chain", "1", "--every-chain", "true"], |_| {});
    assert_eq!((both.code, both.get("reason")), (1, "E_V_ARG".to_string()), "a chain set and the every-chain switch together are refused as arguments: {}", both.text);
    let saved = h.run(&["seller-product-save", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--title", "两条链的货", "--publish-chain", "1", "--publish-chain", "10"], |_| {});
    assert_eq!(saved.code, 0, "{} {}", saved.text, saved.err);
    let id = saved.get("id");
    assert_eq!(ints(saved.out.member("chains"), "chainId"), vec![1, 10], "each chain answers its own piece: {}", saved.text);
    assert_eq!(saved.get("group"), id, "the group is the first piece's id");
    let list = h.run(&["seller-product-list", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN], |_| {});
    assert_eq!(list.code, 0, "{}", list.text);
    let mut chains = ints(list.out.member("products"), "chainId");
    chains.sort_unstable();
    assert_eq!(chains, vec![1, 10], "a piece a row, each with its chain: {}", list.text);
    match list.out.member("groups") {
        Some(eravon::json::Value::Arr(g)) => {
            assert_eq!(g.len(), 1, "the two pieces are one group: {}", list.text);
            assert_eq!(ints(g[0].member("chains"), "chainId"), vec![1, 10]);
        }
        _ => panic!("the list answers its groups: {}", list.text),
    }
    let only = h.run(&["seller-product-list", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", "10"], |_| {});
    assert_eq!(ints(only.out.member("products"), "chainId"), vec![10], "--chain keeps that chain's pieces: {}", only.text);
    let qr = h.run(&["seller-product-qr", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--id", &id, "--out", &h.root.join("q.png").display().to_string()], |_| {});
    assert_eq!((qr.code, qr.get("reason")), (1, "E_V_ARG".to_string()), "a group of two pieces needs --chain for one piece's link: {}", qr.text);
    assert!(qr.text.contains('1') && qr.text.contains("10"), "the refusal lists the chains: {}", qr.text);
    let show = h.run(&["seller-product-show", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--id", &id], |_| {});
    assert_eq!(ints(show.out.member("group").and_then(|g| g.member("pieces")), "chainId"), vec![1, 10], "show adds the group's pieces: {}", show.text);
    assert_eq!(show.out.member("product").and_then(|p| p.member("chainId")).and_then(|c| c.as_int()), Some(1));
    let gone = h.run(&["seller-product-delete", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--id", &id], |_| {});
    assert_eq!(gone.code, 0, "a group of drafts only is deleted whole: {}", gone.text);
    let empty = h.run(&["seller-product-list", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN], |_| {});
    assert_eq!(empty.out.member("count").and_then(|c| c.as_int()), Some(0), "{}", empty.text);
}

