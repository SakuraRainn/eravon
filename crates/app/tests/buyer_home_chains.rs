mod common;

use std::process::Command;

use common::{Home, Node, PIN, Scene};

const NOW: &str = "1758412900";

const STEPS: &str = r#"{"do":"page","to":"home"},{"do":"refresh"},{"do":"page","to":"home"}"#;

fn buyer(tag: &str) -> Home {
    let mut h = Home::bare(tag);
    let made = h.run(&["buyer-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "the vault is made: {} {}", made.text, made.err);
    h.address = made.get("address");
    h
}

fn on(n: &Node, chain: u64, word: u64) {
    n.set(Scene { chain: Some(chain), call: Some(format!("{word:064x}")), logs: Some("[]".into()), ..Scene::default() });
}

fn drive(h: &Home, steps: &str) -> eravon::json::Value {
    let script = h.root.join("home.json");
    std::fs::write(&script, format!("{{\"steps\":[{steps}]}}")).expect("script");
    let out = Command::new(env!("CARGO_BIN_EXE_eravon-app"))
        .args(["drive", "--data", h.data_s(), "--script", &script.display().to_string(), "--now", NOW, "--passcode", PIN, "--budget-ms", "30000"])
        .env(eravon_os::HOME_VAR, &h.home)
        .output()
        .expect("the binary runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_eq!(out.status.code(), Some(0), "{text}");
    common::answer(text.as_bytes())
}

fn last<'a>(v: &'a eravon::json::Value, k: &str) -> Option<&'a eravon::json::Value> {
    let inner = match v {
        eravon::json::Value::Obj(m) => m.iter().rev().find_map(|(_, x)| last(x, k)),
        eravon::json::Value::Arr(a) => a.iter().rev().find_map(|x| last(x, k)),
        _ => None,
    };
    inner.or_else(|| v.member(k))
}

fn text(v: &eravon::json::Value) -> String {
    String::from_utf8_lossy(&eravon::json::canon_bytes(v)).into_owned()
}

fn natives(home: &eravon::json::Value) -> Vec<(u64, String)> {
    match home.member("chains") {
        Some(eravon::json::Value::Arr(a)) => a
            .iter()
            .map(|x| (x.member("chainId").and_then(|c| c.as_int()).unwrap_or(0), x.member("balance").and_then(|b| b.member("native")).and_then(|n| n.as_str()).unwrap_or_default().to_string()))
            .collect(),
        _ => Vec::new(),
    }
}

#[test]
fn a_buyer_on_two_chains_sees_counts_activity_and_notes_on_the_home_and_keeps_one_chain_when_the_other_is_down() {
    let h = buyer("bhome-chains");
    let (n1, n2) = (common::node(), common::node());
    // SAFETY: this test is the only one in its process; the in-process write below takes the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    eravon_vault::store::change_home(h.data_s(), &h.address, |s| {
        let main = eravon_seal::ground::Chain { nodes: vec![n1.url.clone()], ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_MAINNET) };
        eravon_vault::chains::only(s, main);
        let sepolia = eravon_seal::ground::Chain { nodes: vec![n2.url.clone()], ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_SEPOLIA) };
        eravon_vault::chains::put(s, sepolia, eravon_vault::chains::Measured::default());
    })
    .expect("two chains");
    eravon_store::writer::let_go(h.data_s());
    on(&n1, 1, 7);
    on(&n2, 11_155_111, 9);

    let b = drive(&h, STEPS);
    let home = last(&b, "buyerHome").expect("the buyer home answers");
    let all = text(home);
    assert!(home.member("active").and_then(|x| x.as_int()).is_some(), "victim: a buyer on two chains whose home shows no count of orders in hand: {all}");
    assert!(home.member("done").and_then(|x| x.as_int()).is_some(), "victim: a buyer on two chains whose home shows no count of finished orders: {all}");
    assert!(matches!(home.member("activity"), Some(eravon::json::Value::Arr(_))), "victim: a buyer on two chains whose home shows no activity: {all}");
    assert!(matches!(home.member("notes"), Some(eravon::json::Value::Arr(_))), "victim: a buyer on two chains whose home shows no to-dos: {all}");
    assert_eq!(natives(home), vec![(1, "7".to_string()), (11_155_111, "9".to_string())], "victim: a buyer on two chains shown only one chain's balance: {all}");

    n2.set(Scene { chain: Some(11_155_111), fail: vec!["eth_chainId", "eth_blockNumber", "eth_getBlockByNumber", "eth_getLogs", "eth_getBalance", "eth_call", "eth_getCode", "eth_getTransactionCount"], ..Scene::default() });
    let b = drive(&h, STEPS);
    let home = last(&b, "buyerHome").expect("the buyer home answers");
    let all = text(home);
    assert!(home.member("active").and_then(|x| x.as_int()).is_some(), "victim: a buyer whose second chain's node is down loses the first chain's count too: {all}");
    assert!(matches!(home.member("activity"), Some(eravon::json::Value::Arr(_))), "victim: a buyer whose second chain's node is down loses the first chain's activity too: {all}");
    let first = natives(home).into_iter().find(|(c, _)| *c == 1).map(|(_, n)| n);
    assert_eq!(first.as_deref(), Some("7"), "the first chain's balance still shows: {all}");
}
