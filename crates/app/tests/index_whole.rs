mod common;

use common::{node, ok, Home, Node, Scene, PIN};

const CHAIN: u64 = 31_337;

fn logs(n: &Node) -> usize {
    n.asked("eth_getLogs")
}

fn addressless(n: &Node) -> usize {
    n.questions.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(m, q)| m == "eth_getLogs" && !q.contains("\"address\"")).count()
}

fn spans(n: &Node) -> Vec<(u64, u64)> {
    let at = |q: &str, k: &str| q.split(&format!("\"{k}\":\"0x")).nth(1).and_then(|x| x.split('"').next()).and_then(|h| u64::from_str_radix(h, 16).ok());
    n.questions.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(m, _)| m == "eth_getLogs").filter_map(|(_, q)| Some((at(q, "fromBlock")?, at(q, "toBlock")?))).collect()
}

fn wide() -> Scene {
    Scene { logs: Some("[]".into()), chain: Some(CHAIN), head: ok("\"0x493e0\""), ..Scene::default() }
}

fn instance_read(a: &Node, idx: Option<&Node>) -> eravon_chain::read::Reading {
    let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
    let mut table = eravon_chain::endpoints::Table::new(CHAIN, vec![a.url.clone()]).expect("a table");
    if let Some(i) = idx {
        table = table.with_indexes(eravon_chain::table::Indexes { nodes: vec![(CHAIN, i.url.clone())], seeded: Vec::new() });
    }
    let (_, reading) = eravon_chain::read::logs_asked(&t, &table, &eravon_chain::read::LogAsk::instance(&format!("0x{}", "11".repeat(20)), eravon_chain::read::Deployed::Known, 0, eravon_chain::seam::Upto::Latest)).expect("the read stands");
    reading
}

#[test]
fn an_index_refusing_a_wide_range_is_asked_it_once_and_a_read_with_an_address_goes_on_by_the_public_nodes_naming_it() {
    let (a, idx) = (node(), node());
    a.set(wide());
    idx.set(Scene { log_cap: Some(1_400), ..wide() });
    let _action = eravon_chain::action::open(None);
    let reading = instance_read(&a, Some(&idx));
    assert_eq!(logs(&idx), 1, "victim: a log index cut into hundreds of questions for a range it does not hold: asked the whole range once");
    assert!(logs(&a) >= 1, "the read with a contract address goes on by the public nodes");
    let left: Vec<String> = reading.left.iter().map(|(n, w)| format!("{} {w}", n.said())).collect();
    assert!(left.iter().any(|l| l.contains("LOG_INDEX") && l.contains("exceed maximum block range")), "the log index is named with its words: {left:?}");
}

#[test]
fn an_index_refusing_a_wide_range_refuses_a_read_by_event_alone_naming_its_words_and_asks_no_public_node() {
    let h = Home::new("index-whole-event");
    let (a, idx) = (node(), node());
    a.set(wide());
    idx.set(Scene { log_cap: Some(1_400), ..wide() });
    let r = h.run(&["buyer-list", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--chain", "31337", "--passcode", PIN, "--endpoint", &a.url, "--log-index", &idx.url], |_| {});
    assert_eq!((r.code, r.get("downToken")), (4, "E_CHAIN_LOG_INDEX".to_string()), "{} {}", r.text, r.err);
    assert!(r.text.contains("exceed maximum block range"), "the log index's own words are said: {}", r.text);
    let spans = spans(&idx);
    assert!(!spans.is_empty() && spans.iter().all(|(f, t)| t - f + 1 > 1_400), "the log index is asked each read's whole range, never a piece the size of its cap: {spans:?}");
    assert_eq!(addressless(&a), 0, "no public node is asked a read by event alone");
}

#[test]
fn a_thread_with_no_action_reading_by_a_table_with_no_index_still_asks_the_process_default_first() {
    let (a, idx) = (node(), node());
    a.set(wide());
    idx.set(wide());
    eravon_send::node::read_index_table_by_default(eravon_send::node::IndexTable { nodes: vec![(CHAIN, idx.url.clone())], seeded: Vec::new() });
    let a2 = a.url.clone();
    let asked = std::thread::spawn(move || {
        let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
        let table = eravon_chain::endpoints::Table::new(CHAIN, vec![a2.clone()]).expect("a table");
        eravon_chain::read::logs_asked(&t, &table, &eravon_chain::read::LogAsk::instance(&format!("0x{}", "11".repeat(20)), eravon_chain::read::Deployed::Known, 0, eravon_chain::seam::Upto::Latest)).is_ok()
    })
    .join()
    .expect("the thread ends");
    assert!(asked, "the read stands");
    assert!(logs(&idx) >= 1, "victim: a read on a thread with no action, as the sync once was, that went to the public nodes past the log index: index {} · public {}", logs(&idx), logs(&a));
    assert_eq!(logs(&a), 0, "the public node is asked no logs");
}

#[test]
fn a_home_that_emptied_its_log_index_list_asks_a_log_index_named_on_the_call() {
    let h = Home::new("index-whole-named");
    let (a, kept, named) = (node(), node(), node());
    for n in [&a, &kept, &named] {
        n.set(Scene { chain: Some(1), ..wide() });
    }
    let added = h.run(&["buyer-settings-log-index-add", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--chain", "1", "--url", &kept.url], |_| {});
    assert!(added.code == 0 && added.text.contains("\"added\":true"), "{} {}", added.text, added.err);
    let removed = h.run(&["buyer-settings-log-index-remove", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--chain", "1", "--url", &kept.url], |_| {});
    assert_eq!(removed.code, 0, "{} {}", removed.text, removed.err);
    let r = h.run(&["buyer-list", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--chain", "1", "--passcode", PIN, "--endpoint", &a.url, "--log-index", &named.url], |_| {});
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert!(logs(&named) >= 1, "victim: one who named a log index on the call over a home with none, read by the public nodes instead: {}", r.text);
    assert_eq!(logs(&kept), 0, "the log index the home removed is not asked");
    assert_eq!(logs(&a), 0, "the public node is asked no logs");
}

#[test]
fn an_order_list_asks_no_logs_of_an_order_whose_contract_is_not_there_yet() {
    let h = Home::new("index-whole-unopened");
    // SAFETY: the other tests of this binary name their home on the child they start, never in this process.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let at = |n: u8| format!("0x{}", format!("{n:02x}").repeat(20));
    let (unopened, opened) = (at(0xd1), [at(0xe1), at(0xe2)]);
    let st = eravon_vault::store::open_write(h.data_s(), "t", 1_758_412_850).expect("writable");
    for (i, a) in opened.iter().chain([&unopened]).enumerate() {
        let fields = [("instance".to_string(), a.clone()), ("caseId".to_string(), format!("0x{}", format!("{:02x}", 0x11 + i).repeat(32))), (eravon_watch::order::CHAIN.to_string(), "1".to_string())];
        st.put(&h.address, eravon_store::record::Kind::OrderFile, &format!("o-{i}"), &fields, &[], 1_758_412_850).expect("an order this buyer signed");
    }
    drop(st);
    eravon_store::writer::let_go(h.data_s());
    let (a, idx) = (node(), node());
    a.set(Scene { codes: opened.to_vec(), chain: Some(1), ..wide() });
    idx.set(Scene { unlisted: vec![unopened.clone()], chain: Some(1), ..wide() });
    let r = h.run(&["buyer-list", "--data", h.data_s(), "--writer", "t", "--now", "1758412900", "--chain", "1", "--passcode", PIN, "--endpoint", &a.url, "--log-index", &idx.url], |_| {});
    let logs_of = |n: &Node| n.questions.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(m, _)| m == "eth_getLogs").map(|(_, q)| q.to_ascii_lowercase()).collect::<Vec<_>>();
    assert!(r.text.contains(&unopened) && opened.iter().all(|o| r.text.contains(o)), "all three orders are listed: {} {}", r.text, r.err);
    assert!(opened.iter().all(|o| logs_of(&idx).iter().any(|q| q.contains(o))), "the opened ones are asked: {:?}", logs_of(&idx));
    assert!(!logs_of(&idx).iter().any(|q| opened.iter().all(|o| q.contains(o))), "each on its own while no block of theirs is known: {:?}", logs_of(&idx));
    assert_eq!(logs_of(&idx).iter().chain(&logs_of(&a)).filter(|q| q.contains(&unopened)).count(), 0, "a contract with no code has no logs");
    assert_eq!(logs(&a), 0, "victim: a buyer with one signed order not opened yet, waiting minutes at each refresh while public nodes are read from the chain's first block");
}
