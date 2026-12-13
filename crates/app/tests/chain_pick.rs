mod common;

use common::{node, Home, PIN};

const NOW: &str = "1758412900";
const ADDED: u64 = 4_242;

fn asked(n: &common::Node) -> usize {
    n.questions.lock().unwrap_or_else(|e| e.into_inner()).len()
}

#[test]
fn a_home_of_two_chains_without_a_chain_named_lists_each_refuses_a_send_and_takes_an_orders_chain() {
    let h = Home::new("chain-pick");
    // SAFETY: this test is the only one in its process; the in-process write below reads the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(common::PIN).expect("the vault opens in this process");
    let (first, added) = (node(), node());
    let own = eravon_literals::constants::default_network().chain_id;
    let r = h.run(&["buyer-settings-endpoints", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", &own.to_string(), "--nodes", &first.url], |_| {});
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    let one = h.run(&["buyer-wallet-balance", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN], |_| {});
    assert!(matches!(one.out.member("chains"), Some(eravon::json::Value::Arr(_))), "a home answers one part per chain, as the window does: {}", one.text);
    eravon_vault::store::change_home(h.data_s(), &h.address, |s| {
        let c = eravon_seal::ground::Chain { nodes: vec![added.url.clone()], ..eravon_seal::ground::Chain::new(ADDED, eravon_seal::ground::Standing::Earlier, [7; 20], 0) };
        eravon_vault::chains::put(s, c, eravon_vault::chains::Measured::default());
    })
    .expect("a second chain is added");

    let list = h.run(&["buyer-wallet-balance", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN], |_| {});
    let parts = match list.out.member("chains") {
        Some(eravon::json::Value::Arr(a)) => a.iter().filter_map(|p| p.member("chainId").and_then(|c| c.as_int())).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    assert_eq!(parts, vec![own, ADDED], "a list answers one part per chain, each with its chain: {}", list.text);
    assert!(asked(&first) > 0 && asked(&added) > 0, "each part is read by its own chain's nodes");
    if !matches!(list.out.member("ok"), Some(eravon::json::Value::Bool(true))) {
        assert_eq!((list.get("reason"), list.code), ("E_UNCHECKED".to_string(), 4), "a chain not read leaves the whole unchecked: {}", list.text);
    }

    let before = (asked(&first), asked(&added));
    let send = h.run(&["buyer-wallet-send", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--to", common::TO, "--token", common::TOKEN, "--amount", "1", "--send", "true"], |_| {});
    assert_eq!(send.code, 1, "{} {}", send.text, send.err);
    assert!(send.text.contains("E_CHAIN_PICK") && send.text.contains(&own.to_string()) && send.text.contains(&ADDED.to_string()), "victim: a script that would send on a chain it did not mean; the refusal names the home's chains: {}", send.text);
    assert_eq!((asked(&first), asked(&added)), before, "a refused send reaches no node");

    let order = h.run(&["buyer-show", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--instance", "0x00000000000000000000000000000000000000d1"], |_| {});
    assert!(!order.text.contains("E_CHAIN_PICK"), "an order this machine has no record of takes the home's first chain, not a refusal for a chain: {}", order.text);
}
