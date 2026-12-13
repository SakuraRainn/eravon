mod common;

use common::{Home, PIN};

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
fn the_wallet_reads_each_chain_on_disk_and_keeps_no_copy_of_the_homes_chain() {
    let h = seller("wallet-chains");
    in_process(&h);
    let data = h.data_s().to_string();
    let mut s = eravon_vault::session::Session::locked(&data);
    s.unlock(PIN).expect("unlocked");
    let w = app::house::wallet::Wallet::open(&s, &data, &h.address, true);
    assert_eq!(w.chains(), vec![eravon_literals::constants::default_network().chain_id], "a new home's one chain");
    add(&h, eravon_literals::constants::NETWORK_OP, &[]);
    eravon_vault::store::change_home(&data, &h.address, |x| eravon_vault::chains::remove(x, 1)).expect("the first chain goes");
    let mut w = w;
    w.reload(&s, &data, &h.address);
    assert_eq!(w.chains(), vec![10], "after the home's first chain changed, every group is the chain on disk");
    let face = eravon::json::parse_tests_1_3(&eravon_literals::json::write(&w.rows())).expect("JSON");
    assert_eq!(ints(face.member("chains"), "chainId"), vec![10], "the answer's groups name the chain on disk");
    assert_eq!(w.chain_of(None).map_err(|e| e.name), Ok(10));
}
