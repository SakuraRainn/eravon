#![cfg(unix)]

mod common;

use common::{Home, PHRASE, PIN};

const NOW: &str = "1758412800";
const OP_USDC: &str = "0x0b2c639c533813f4aa9d7837caf62653d097ff85";

fn missing(r: &common::Ran) -> Vec<String> {
    match r.out.member("missing") {
        Some(eravon::json::Value::Arr(a)) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        _ => panic!("the answer lists what is missing: {} {}", r.text, r.err),
    }
}

#[test]
fn a_new_id_on_a_chain_other_than_the_first_keeps_that_chains_token() {
    let mut h = Home::bare("goods-other");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address").to_ascii_lowercase();
    // SAFETY: this test binary holds one test; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("the vault opens in this process");
    eravon_vault::store::change_home(h.data_s(), &h.address, |home| {
        let c = eravon_seal::ground::Chain { nodes: vec!["http://127.0.0.1:9".to_string()], ..eravon_seal::ground::Chain::new(10, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) };
        eravon_vault::chains::put(home, c, eravon_vault::chains::Measured::default());
    })
    .expect("a second chain");
    drop(s);
    eravon_store::writer::let_go(h.data_s());
    let draft = h.root.join("draft.json");
    std::fs::write(&draft, format!(r#"{{"cands":[],"deliveryNote":"","description":"一件","ladder":[{{"name":"驳回","pct":"0"}},{{"name":"全额","pct":"100"}}],"name":"第二条链的货","price":"1","t1":"7","t2":"3","token":"{OP_USDC}","v":"eravon.goods.draft/1"}}"#)).expect("a draft");
    let draft = draft.to_str().expect("utf-8").to_string();
    let new = |id: &str| h.run(&["seller-product-new", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", "10", "--id", id, "--draft-file", &draft], |_| {});
    let r = new("p-other-1");
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(r.out.member("chainId").and_then(|x| x.as_int()), Some(10), "{}", r.text);
    assert!(!missing(&r).contains(&"token".to_string()), "victim: a seller who names a new item on the second chain with that chain's coin; the coin is kept: {}", r.text);
    let again = new("p-other-1");
    assert_eq!(again.code, 0, "{} {}", again.text, again.err);
    assert!(!missing(&again).contains(&"token".to_string()) && again.out.member("chainId").and_then(|x| x.as_int()) == Some(10), "the item that now exists answers its own chain: {}", again.text);
}
