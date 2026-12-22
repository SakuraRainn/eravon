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

fn on(n: &Node, chain: u64) {
    n.set(Scene { chain: Some(chain), call: Some(format!("{:064x}", 0)), logs: Some("[]".into()), ..Scene::default() });
}

fn drive(h: &Home, steps: &str) {
    let script = h.root.join("scan.json");
    std::fs::write(&script, format!("{{\"steps\":[{steps}]}}")).expect("script");
    let out = Command::new(env!("CARGO_BIN_EXE_eravon-app"))
        .args(["drive", "--data", h.data_s(), "--script", &script.display().to_string(), "--now", NOW, "--passcode", PIN, "--budget-ms", "30000"])
        .env(eravon_os::HOME_VAR, &h.home)
        .output()
        .expect("the binary runs");
    assert_eq!(out.status.code(), Some(0), "{}", String::from_utf8_lossy(&out.stdout));
}

#[test]
fn the_order_scan_looks_for_new_orders_on_every_chain_of_the_home() {
    let h = seller("scan-chains");
    let (n1, n2) = (common::node(), common::node());
    on(&n1, 1);
    on(&n2, 11_155_111);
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
    let opened = eravon_standard::order::hex_of(&eravon_standard::sol::OPENED.topic0());
    on(&n1, 1);
    on(&n2, 11_155_111);
    drive(&h, r#"{"do":"page","to":"orders"},{"do":"order-scan"}"#);
    let looked = |n: &Node| n.questions.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(m, p)| m == "eth_getLogs" && p.contains(&opened));
    assert!(looked(&n1) && looked(&n2), "victim: a seller whose new order on the second chain is never taken in; the scan asked chain 1: {}, chain 11155111: {}", looked(&n1), looked(&n2));
}
