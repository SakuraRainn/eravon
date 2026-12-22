mod common;

use common::{node, ok, Home, Scene, PIN};
use std::time::{Duration, Instant};

#[test]
fn an_order_list_reads_its_chains_side_by_side_and_asks_the_log_index_which_chain_it_is_once() {
    let h = Home::new("list-beside");
    let (n1, n2, idx) = (node(), node(), node());
    let slow = Duration::from_secs(3);
    let scene = |chain: u64| Scene { chain: Some(chain), call: Some(format!("{:064x}", 0)), logs: Some("[]".into()), head: ok("\"0x493e0\""), slow: vec![("eth_getBlockByNumber", slow)], ..Scene::default() };
    n1.set(scene(1));
    n2.set(scene(11_155_111));
    idx.set(Scene { slow: Vec::new(), ..scene(1) });
    // SAFETY: this test is the only one in its process; the in-process write below takes the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    eravon_vault::store::change_home(h.data_s(), &h.address, |s| {
        let main = eravon_seal::ground::Chain { nodes: vec![n1.url.clone()], log_indexes: vec![idx.url.clone()], ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_MAINNET) };
        eravon_vault::chains::only(s, main);
        let sepolia = eravon_seal::ground::Chain { nodes: vec![n2.url.clone()], log_indexes: Vec::new(), ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_SEPOLIA) };
        eravon_vault::chains::put(s, sepolia, eravon_vault::chains::Measured::default());
    })
    .expect("two chains");
    let st = eravon_vault::store::open_write(h.data_s(), "t", 1_758_412_850).expect("writable");
    for (i, chain) in [1u64, 1, 1, 11_155_111].into_iter().enumerate() {
        let a = format!("0x{}", format!("{:02x}", 0xe1 + i).repeat(20));
        let fields = [("instance".to_string(), a), ("caseId".to_string(), format!("0x{}", format!("{:02x}", 0x11 + i).repeat(32))), (eravon_watch::order::CHAIN.to_string(), chain.to_string())];
        st.put(&h.address, eravon_store::record::Kind::OrderFile, &format!("o-{i}"), &fields, &[], 1_758_412_850).expect("an order");
    }
    drop(st);
    eravon_store::writer::let_go(h.data_s());
    let run = |chain: Option<&str>| {
        let mut args = vec!["buyer-list", "--data", h.data_s(), "--writer", "t", "--now", "1758412900", "--passcode", PIN];
        args.extend(chain.map(|c| ["--chain", c]).into_iter().flatten());
        let began = Instant::now();
        let r = h.run(&args, |_| {});
        assert_eq!(r.code, 0, "{} {}", r.text, r.err);
        (began.elapsed(), r)
    };
    let _ = run(None);
    let (one, _) = run(Some("1"));
    let (logs, chains) = (idx.asked("eth_getLogs"), idx.asked("eth_chainId"));
    let (both, r) = run(None);
    assert!(r.text.contains("\"chainId\":1,") || r.text.contains("\"chainId\":1}"), "{}", r.text);
    assert!(r.text.find("\"chainId\":11155111").is_some(), "both chains are listed: {}", r.text);
    assert!(both < one + slow, "victim: a buyer on three chains waiting for them one after another: one chain {one:?}, both {both:?}");
    let (logs, chains) = (idx.asked("eth_getLogs") - logs, idx.asked("eth_chainId") - chains);
    assert!(logs >= 1 && chains == 1, "the index is asked which chain it is once a run, not before each of its {logs} log reads: {chains}");
}
