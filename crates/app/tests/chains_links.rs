mod common;

use common::{Home, PIN};

const NOW: &str = "1758412900";

fn link_on(chain: u64) -> String {
    let body = format!(r#"{{"chainId":{chain},"hash":"0x{}","tx":"0x{}","v":"{}"}}"#, "11".repeat(32), "22".repeat(32), eravon_literals::literals::DOC_LINK);
    eravon_link::transport::encode_link(body.as_bytes())
}

#[test]
fn a_link_stands_on_its_own_chain_and_a_chain_not_added_or_named_otherwise_is_refused_by_name() {
    let mut h = Home::bare("links-chains");
    let made = h.run(&["buyer-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "the vault is made: {} {}", made.text, made.err);
    h.address = made.get("address");
    let n = common::node();
    n.set(common::Scene { logs: Some("[]".into()), ..common::Scene::default() });
    let r = h.run(&["buyer-list", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--endpoint", &n.url, "--chain", "31337"], |_| {});
    assert_eq!((r.code, r.out.member("chainId").and_then(|c| c.as_int())), (0, Some(31_337)), "buyer-list answers the chain it read: {} {}", r.text, r.err);
    let r = h.run(&["buyer-wallet-balance", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--endpoint", &n.url, "--chain", "31337"], |_| {});
    assert!(r.code != 0 && format!("{}{}", r.text, r.err).contains("--endpoint"), "the balance reads the home's own nodes; a node given inline is refused by name: {} {}", r.text, r.err);
    let open = |link: &str, chain: Option<&str>| {
        let mut a = vec!["buyer-open", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--link", link];
        if let Some(c) = chain {
            a.extend(["--chain", c]);
        }
        h.run(&a, |_| {})
    };
    let op = link_on(10);
    let not_added = open(&op, None);
    assert_eq!(not_added.get("downToken"), "E_CHAIN_NOT_ADDED", "victim: a buyer handed a link on a chain this home never added: {}", not_added.text);
    assert!(not_added.text.contains("10"), "the refusal names the link's chain: {}", not_added.text);
    // SAFETY: this test is the only one in its process; the in-process write below takes the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let op_chain = eravon_seal::ground::Chain { nodes: vec!["http://127.0.0.1:9".to_string()], ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_OP) };
    eravon_vault::store::change_home(h.data_s(), &h.address, |s| eravon_vault::chains::put(s, op_chain, eravon_vault::chains::Measured::default())).expect("a chain is added");
    eravon_store::writer::let_go(h.data_s());
    let named_otherwise = open(&op, Some("1"));
    assert_eq!(named_otherwise.get("downToken"), "E_CHAIN_PICK", "a --chain other than the link's is refused by name: {}", named_otherwise.text);
    for chain in [None, Some("10")] {
        let stands = open(&op, chain);
        assert!(["E_CHAIN_NOT_ADDED", "E_CHAIN_PICK", "E_LINK_OTHER_CHAIN"].iter().all(|x| !stands.text.contains(x)), "with the chain added the link stands on it: {}", stands.text);
    }
}
