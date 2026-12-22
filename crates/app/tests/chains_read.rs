mod common;

use std::process::Command;

use common::{Home, Node, PIN, Scene};

const NOW: &str = "1758412900";

fn seller(tag: &str) -> Home {
    let mut h = Home::bare(tag);
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "the vault is made: {} {}", made.text, made.err);
    h.address = made.get("address");
    h
}

fn on(n: &Node, chain: u64, me: &str, wei: &str, word: u64) {
    n.set(Scene { chain: Some(chain), natives: vec![(me.to_ascii_lowercase(), format!("\"{wei}\""))], call: Some(format!("{word:064x}")), logs: Some("[]".into()), ..Scene::default() });
}

fn drive(h: &Home, steps: &str) -> eravon::json::Value {
    let script = h.root.join("read.json");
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

fn find<'a>(v: &'a eravon::json::Value, k: &str) -> Option<&'a eravon::json::Value> {
    if let Some(x) = v.member(k) {
        return Some(x);
    }
    match v {
        eravon::json::Value::Obj(m) => m.iter().find_map(|(_, x)| find(x, k)),
        eravon::json::Value::Arr(a) => a.iter().find_map(|x| find(x, k)),
        _ => None,
    }
}

fn per_chain(v: Option<&eravon::json::Value>, k: &str) -> Vec<(u64, String)> {
    match v {
        Some(eravon::json::Value::Arr(a)) => a
            .iter()
            .map(|x| {
                let got = x.member(k).map(|w| w.as_str().map_or_else(|| String::from_utf8_lossy(&eravon::json::canon_bytes(w)).into_owned(), str::to_string)).unwrap_or_default();
                (x.member("chainId").and_then(|c| c.as_int()).unwrap_or(0), got)
            })
            .collect(),
        _ => Vec::new(),
    }
}

#[test]
fn each_chain_of_the_home_is_read_from_its_own_node_on_every_page_that_reads_several() {
    let h = seller("chains-read");
    let (n1, n2) = (common::node(), common::node());
    on(&n1, 1, &h.address, "0xde0b6b3a7640000", 7);
    on(&n2, 11_155_111, &h.address, "0x1bc16d674ec80000", 9);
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
    let b = drive(&h, r#"{"do":"page","to":"wallet"},{"do":"refresh"},{"do":"page","to":"wallet"}"#);
    let wallet = find(&b, "wallet").expect("the wallet page answers");
    assert_eq!(per_chain(wallet.member("chains"), "native"), vec![(1, "7".to_string()), (11_155_111, "9".to_string())], "victim: a seller shown the first chain's balance on the second chain: {}", String::from_utf8_lossy(&eravon::json::canon_bytes(wallet)));
    let coins: Vec<(u64, String)> = match wallet.member("chains") {
        Some(eravon::json::Value::Arr(a)) => a.iter().map(|x| (x.member("chainId").and_then(|c| c.as_int()).unwrap_or(0), String::from_utf8_lossy(&eravon::json::canon_bytes(x.member("coins").unwrap_or(&eravon::json::Value::Null))).into_owned())).collect(),
        _ => Vec::new(),
    };
    assert!(coins.len() == 2 && coins[0].1.contains("\"7\"") && coins[1].1.contains("\"9\"") && !coins[1].1.contains("\"7\""), "each chain's coins are that chain's answer to the same call: {coins:?}");
    let s = drive(&h, r#"{"do":"page","to":"settings"},{"do":"set-gas"}"#);
    let gas = per_chain(find(&s, "gasChains"), "wei");
    assert_eq!(gas, vec![(1, "1000000000000000000".to_string()), (11_155_111, "2000000000000000000".to_string())], "the identity card's gas lines are each chain's own");
}
