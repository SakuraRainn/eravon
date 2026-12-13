mod common;

use common::{node, Home, PIN};

const NOW: &str = "1758412900";
const ADDED: u64 = 4_242;

fn asked(n: &common::Node) -> usize {
    n.questions.lock().unwrap_or_else(|e| e.into_inner()).len()
}

#[test]
fn a_coin_on_one_chain_reads_that_chain_and_a_chain_never_added_is_refused_by_name() {
    let h = Home::new("chain-object");
    // SAFETY: this test is the only one in its process; the in-process writes below read the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(common::PIN).expect("the vault opens in this process");
    let (first, added) = (node(), node());
    let own = eravon_literals::constants::default_network().chain_id;
    let r = h.run(&["buyer-settings-endpoints", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", &own.to_string(), "--nodes", &first.url], |_| {});
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    eravon_vault::store::change_home(h.data_s(), &h.address, |s| {
        let c = eravon_seal::ground::Chain { nodes: vec![added.url.clone()], ..eravon_seal::ground::Chain::new(ADDED, eravon_seal::ground::Standing::Earlier, [7; 20], 0) };
        eravon_vault::chains::put(s, c, eravon_vault::chains::Measured::default());
    })
    .expect("a second chain is added");
    let mut g = eravon_vault::store::global_to_change(h.data_s()).expect("the machine's settings read");
    g.tokens.get_or_insert_with(eravon_vault::tokens::factory).push(eravon_store::settings::TokenRow { chain: ADDED, address: common::TOKEN.to_string(), label: "TT".into(), decimals: Some(6), source: eravon_vault::tokens::FROM_MANUAL.to_string() });
    eravon_vault::store::write_global(h.data_s(), &g).expect("the coin is listed on the added chain");

    let one = h.run(&["buyer-wallet-balance", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--token", common::TOKEN], |_| {});
    let coins_on = |c: u64| match one.out.member("chains") {
        Some(eravon::json::Value::Arr(a)) => a.iter().filter(|p| p.member("chainId").and_then(|x| x.as_int()) == Some(c)).filter_map(|p| match p.member("coins") {
            Some(eravon::json::Value::Arr(cs)) => Some(cs.iter().filter_map(|x| x.member("token").and_then(|t| t.as_str()).map(str::to_ascii_lowercase)).collect::<Vec<_>>()),
            _ => None,
        }).next(),
        _ => None,
    };
    assert_eq!(coins_on(ADDED), Some(vec![common::TOKEN.to_ascii_lowercase()]), "victim: one who asks a coin's balance in a home of two chains; it is the row of the chain that lists it: {}", one.text);
    assert_eq!(coins_on(own), Some(Vec::new()), "the chain that does not list the coin shows no coin row: {}", one.text);
    assert!(asked(&added) > 0, "the coin's own chain is asked");

    let stray = h.run(&["buyer-wallet-balance", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--token", common::TO], |_| {});
    assert!(stray.code != 0 && stray.text.contains("E_CHAIN_PICK"), "victim: one who asks a coin no chain of the home lists; refused by name, not an empty list: {}", stray.text);

    for c in ["10", "777"] {
        let off = h.run(&["buyer-wallet-balance", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", c], |_| {});
        assert!(off.text.contains("E_CHAIN_NOT_ADDED") && off.text.contains("chain-add"), "victim: one who names a chain the home never added; told to add it, not to set its nodes: {}", off.text);
    }
}
