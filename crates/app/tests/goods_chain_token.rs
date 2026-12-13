#![cfg(unix)]

mod common;

use common::{Home, PHRASE, PIN};

const NOW: &str = "1758412800";
const OWN: u64 = 99_991;
const OWN_COIN: &str = "0xe2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2e2";

fn piece(r: &common::Ran, chain: u64) -> eravon::json::Value {
    match r.out.member("chains") {
        Some(eravon::json::Value::Arr(a)) => a.iter().find(|x| x.member("chainId").and_then(|c| c.as_int()) == Some(chain)).cloned().unwrap_or_else(|| panic!("a piece on chain {chain}: {}", r.text)),
        _ => panic!("the answer lists each chain's piece: {} {}", r.text, r.err),
    }
}

fn missing(v: &eravon::json::Value) -> Vec<String> {
    match v.member("missing") {
        Some(eravon::json::Value::Arr(a)) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn a_group_on_a_chain_of_the_sellers_own_takes_the_coin_set_for_that_piece_and_keeps_it() {
    let mut h = Home::bare("goods-coin");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address").to_ascii_lowercase();
    // SAFETY: this test binary holds one test; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("the vault opens in this process");
    eravon_vault::store::change_home(h.data_s(), &h.address, |home| {
        let c = eravon_seal::ground::Chain { nodes: vec!["http://127.0.0.1:9".to_string()], ..eravon_seal::ground::Chain::new(OWN, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) };
        eravon_vault::chains::put(home, c, eravon_vault::chains::Measured::default());
    })
    .expect("a chain of the seller's own");
    let mut g = eravon_vault::store::read_global(h.data_s()).expect("the settings read");
    let mut table = eravon_vault::tokens::factory();
    table.push(eravon_store::settings::TokenRow { chain: OWN, address: OWN_COIN.into(), label: eravon_literals::units::short(OWN_COIN), decimals: Some(18), source: eravon_vault::tokens::FROM_CHAIN.into() });
    g.tokens = Some(table);
    eravon_vault::store::write_global(h.data_s(), &g).expect("the coin is listed on that chain");
    drop(s);
    eravon_store::writer::let_go(h.data_s());
    let usdc = eravon_vault::tokens::factory().into_iter().find(|r| r.chain == 1 && r.label == "USDC").map(|r| r.address).expect("USDC on chain 1");
    let draft = h.root.join("draft.json");
    std::fs::write(&draft, format!(r#"{{"cands":[],"deliveryNote":"","description":"一件","ladder":[{{"name":"驳回","pct":"0"}},{{"name":"全额","pct":"100"}}],"name":"两条链的货","price":"1","t1":"7","t2":"3","token":"{usdc}","v":"eravon.goods.draft/1"}}"#)).expect("a draft");
    let draft = draft.to_str().expect("utf-8").to_string();
    let save = |more: &[&str]| {
        let mut v = vec!["seller-product-save", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN];
        v.extend_from_slice(more);
        h.run(&v, |_| {})
    };

    let first = save(&["--draft-file", &draft, "--every-chain", "true"]);
    assert_eq!(first.code, 0, "{} {}", first.text, first.err);
    let id = first.get("id");
    assert!(missing(&piece(&first, OWN)).contains(&"token".to_string()), "the lead's coin has no row of its symbol on that chain: that piece lacks a coin: {}", first.text);
    assert!(!missing(&piece(&first, 1)).contains(&"token".to_string()), "{}", first.text);

    let wrong = save(&["--id", &id, "--chain-token", &format!("{OWN}=0x9999999999999999999999999999999999999999")]);
    assert_eq!((wrong.code, wrong.get("downToken")), (1, eravon_goods::goods::E_GOODS_TOKEN_NOT_ON_CHAIN.to_string()), "a coin not listed on that chain is refused by name: {} {}", wrong.text, wrong.err);
    let bad = save(&["--id", &id, "--chain-token", "OWN"]);
    assert_eq!((bad.code, bad.get("reason")), (1, "E_V_ARG".to_string()), "a cell without chain=coin is refused as an argument: {} {}", bad.text, bad.err);

    let set = save(&["--id", &id, "--chain-token", &format!("{OWN}={OWN_COIN}")]);
    assert_eq!(set.code, 0, "victim: a seller on a chain of their own sets the coin of that piece: {} {}", set.text, set.err);
    assert!(!missing(&piece(&set, OWN)).contains(&"token".to_string()), "that piece has its coin: {}", set.text);
    assert_eq!(set.get("group"), id, "the two pieces are one group: {}", set.text);
    let coin_on = |chain: u64| {
        let r = h.run(&["seller-product-live", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--id", &id, "--chain", &chain.to_string()], |_| {});
        assert_eq!(r.code, 0, "{} {}", r.text, r.err);
        r.get("token")
    };
    assert_eq!((coin_on(1), coin_on(OWN)), (usdc.clone(), OWN_COIN.to_string()), "each piece carries its own chain's coin");

    let again = save(&["--id", &id, "--title", "改个名"]);
    assert_eq!(again.code, 0, "{} {}", again.text, again.err);
    assert!(!missing(&piece(&again, OWN)).contains(&"token".to_string()), "saved again: the coin set for that piece stays: {}", again.text);
    assert_eq!(coin_on(OWN), OWN_COIN, "the piece's coin is not folded away");
}
