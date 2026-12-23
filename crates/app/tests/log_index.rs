mod common;

use common::{node, ok, Home, Node, Scene, PIN};

fn logs_asked(n: &Node) -> usize {
    n.asked("eth_getLogs")
}

fn addressless_logs_asked(n: &Node) -> usize {
    n.questions.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(m, q)| m == "eth_getLogs" && !q.contains("\"address\"")).count()
}

fn list(h: &Home, chain: &str, publics: &[&Node], index: Option<&Node>) -> common::Ran {
    let mut args: Vec<String> = ["buyer-list", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--chain", chain, "--passcode", PIN].iter().map(|s| s.to_string()).collect();
    for n in publics {
        args.extend(["--endpoint".to_string(), n.url.clone()]);
    }
    if let Some(i) = index {
        args.extend(["--log-index".to_string(), i.url.clone()]);
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    h.run(&refs, |_| {})
}

fn on(chain: u64) -> Scene {
    Scene { logs: Some("[]".into()), chain: Some(chain), ..Scene::default() }
}

#[test]
fn a_log_index_node_given_is_asked_the_logs_and_the_public_nodes_are_not() {
    let h = Home::new("log-index-given");
    let (a, b, idx) = (node(), node(), node());
    for n in [&a, &b, &idx] {
        n.set(on(31_337));
    }
    let r = list(&h, "31337", &[&a, &b], Some(&idx));
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert!(logs_asked(&idx) >= 1, "victim: one who gave a log index node and whose wide reads still went to the public nodes: {}", r.text);
    assert_eq!((logs_asked(&a), logs_asked(&b)), (0, 0), "the public nodes are asked no logs while the log index node serves");
    assert_eq!(r.get("agreement"), "agreed", "logs read from one source are no single-source reading; victim: one whose script re-checks every read flagged single: {}", r.text);
}

#[test]
fn a_read_by_event_alone_whose_log_index_node_fails_is_refused_naming_it_and_asks_no_public_node_for_logs() {
    let h = Home::new("log-index-fails");
    let (a, idx) = (node(), node());
    a.set(on(31_337));
    idx.set(Scene { fail: vec!["eth_getLogs"], ..on(31_337) });
    let r = list(&h, "31337", &[&a], Some(&idx));
    assert_eq!((r.code, r.get("downToken")), (4, "E_CHAIN_LOG_INDEX".to_string()), "named as the log index not read, not as a node answering malformed; victim: one told a public node answered wrongly while the log index node failed: {} {}", r.text, r.err);
    assert!(!r.text.contains("日志表"), "{}", r.text);
    let place = idx.url.trim_start_matches("http://");
    assert!(r.text.contains(place) && r.text.contains("LOG_INDEX"), "the log index node and what it said are named: {}", r.text);
    let (what, next) = (eravon_glue::book::LOG_INDEX_WORDS, eravon_glue::book::LOG_INDEX_NEXT_WORDS);
    assert!([what.0, what.1].iter().any(|w| r.err.contains(w)) && [next.0, next.1].iter().any(|w| r.err.contains(w)), "stderr says what happened and what to do: {}", r.err);
    assert!(logs_asked(&idx) >= 1, "the log index node was asked");
    assert_eq!(addressless_logs_asked(&a), 0, "a read by event alone on a chain with a log index is not asked of the public nodes");
}

#[test]
fn a_read_with_a_contract_address_whose_log_index_node_fails_falls_back_to_the_public_nodes() {
    let (a, b, idx) = (node(), node(), node());
    a.set(on(31_337));
    b.set(on(31_337));
    idx.set(Scene { fail: vec!["eth_getLogs"], ..on(31_337) });
    let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
    let table = eravon_chain::endpoints::Table::new(31_337, vec![a.url.clone(), b.url.clone()]).expect("a table").with_indexes(eravon_chain::table::Indexes { nodes: vec![(31_337, idx.url.clone())], seeded: Vec::new() });
    let _action = eravon_chain::action::open(None);
    let (_, reading) = eravon_chain::read::logs_asked(&t, &table, &eravon_chain::read::LogAsk::instance(&format!("0x{}", "11".repeat(20)), eravon_chain::read::Deployed::Known, 0, eravon_chain::seam::Upto::Latest)).expect("the read stands");
    assert!(logs_asked(&idx) >= 1, "the log index node is asked first");
    assert!(logs_asked(&a) >= 1 && logs_asked(&b) >= 1, "victim: one reading an order instance whose log index node is down: a read with a contract address falls back to the public nodes");
    let left: Vec<String> = reading.left.iter().map(|(n, w)| format!("{} {w}", n.said())).collect();
    assert!(left.iter().any(|l| l.contains("LOG_INDEX")), "the log index node that failed is named in left: {left:?}");
}

#[test]
fn a_log_index_node_kept_in_the_home_is_used_by_a_verb_of_that_home() {
    let h = Home::new("log-index-home");
    let (a, idx) = (node(), node());
    a.set(on(1));
    idx.set(on(1));
    let added = h.run(&["buyer-settings-log-index-add", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--chain", "1", "--url", &idx.url], |_| {});
    assert!(added.code == 0 && added.text.contains("\"added\":true"), "{} {}", added.text, added.err);
    let listed = h.run(&["buyer-chain-list", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN], |_| {});
    assert!(listed.text.contains(&format!("\"logIndexes\":[\"{}\"]", idx.url)), "the one added is listed; a home on no preset node takes no preset log index node: {}", listed.text);
    let r = list(&h, "1", &[&a], None);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert!(logs_asked(&idx) >= 1, "victim: one who added a log index node to the home and whose verbs never asked it: {}", r.text);
    assert_eq!(logs_asked(&a), 0, "the public node is asked no logs");
    let removed = h.run(&["buyer-settings-log-index-remove", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--chain", "1", "--url", &idx.url], |_| {});
    assert_eq!(removed.code, 0, "{} {}", removed.text, removed.err);
    let before = logs_asked(&idx);
    let r = list(&h, "1", &[&a], None);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(logs_asked(&idx), before, "removed: asked no more");
    assert!(logs_asked(&a) >= 1, "the public node reads the logs again");
}

#[test]
fn the_preset_log_index_node_is_not_asked_when_the_read_goes_to_inline_nodes_on_its_chain() {
    let h = Home::new("log-index-inline");
    let a = node();
    a.set(on(1));
    let r = list(&h, "1", &[&a], None);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert!(logs_asked(&a) >= 1, "victim: one on a fork at chain id 1 whose own logs would come from the real chain: {}", r.text);
    assert!(!r.text.contains("logs.galeed.xyz") && !r.err.contains("logs.galeed.xyz"), "the preset log index node is never named, never asked: {} {}", r.text, r.err);
}

const TX: &str = "0xabababababababababababababababababababababababababababababababab";

fn index_log() -> String {
    format!(r#"{{"address":"0x{}","blockHash":"0x{}","blockNumber":"0x10","data":"0x","logIndex":"0x0","topics":["0x{}"],"transactionHash":"{TX}","transactionIndex":"0x0"}}"#, "11".repeat(20), "cd".repeat(32), "ef".repeat(32))
}

fn receipt(holds: bool) -> String {
    let logs = if holds { index_log() } else { String::new() };
    format!(r#"{{"blockHash":"0x{}","blockNumber":"0x10","logs":[{logs}],"status":"0x1","transactionHash":"{TX}","transactionIndex":"0x0"}}"#, "cd".repeat(32))
}

fn publics(a: &Node, b: &Node, idx: &Node, (in_a, in_b): (Option<bool>, Option<bool>)) {
    let sealed = format!(r#""hash":"0x{}","transactions":["{TX}"],"#, "cd".repeat(32));
    let at = |r: Option<bool>| Scene { receipt: r.map(receipt), block: Some(sealed.clone()), logs: Some(format!("[{}]", index_log())), ..on(31_337) };
    a.set(at(in_a));
    b.set(at(in_b));
    idx.set(Scene { logs: Some(format!("[{}]", index_log())), ..on(31_337) });
}

fn receipts_asked(n: &Node) -> usize {
    n.asked("eth_getTransactionReceipt")
}

#[test]
fn a_log_the_index_gives_counts_on_each_public_node_whose_receipt_holds_it() {
    let h = Home::new("log-index-vouched");
    let (a, b, idx) = (node(), node(), node());
    publics(&a, &b, &idx, (Some(true), Some(true)));
    let file = h.root.join("asks.jsonl");
    let args: Vec<String> = ["buyer-list", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--chain", "31337", "--passcode", PIN, "--endpoint", &a.url, "--endpoint", &b.url, "--log-index", &idx.url].iter().map(|s| s.to_string()).collect();
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = h.run(&refs, |c| {
        c.env(eravon::asks::VAR, &file);
    });
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(r.get("agreement"), "agreed", "victim: one whose script re-reads every reading not agreed, though both public nodes hold the log the index gave: {}", r.text);
    assert!(receipts_asked(&a) >= 1 && receipts_asked(&b) >= 1, "each public node is asked for the receipt of the log's transaction");
    assert_eq!((logs_asked(&a), logs_asked(&b)), (0, 0), "the public nodes are asked no logs");
    let all = std::fs::read_to_string(&file).unwrap_or_default();
    let rows: Vec<eravon::json::Value> = all.lines().filter_map(|l| eravon::json::parse(l.as_bytes()).ok()).collect();
    let cell = |r: &eravon::json::Value, k: &str| r.member(k).and_then(eravon::json::Value::as_str).unwrap_or_default().to_string();
    let digest = |n: &Node| eravon::asks::node_digest(&format!("{}/", n.url));
    let logs: Vec<&eravon::json::Value> = rows.iter().filter(|r| cell(r, "method") == "eth_getLogs").collect();
    assert!(!logs.is_empty() && logs.iter().all(|r| cell(r, "lane") == "index" && cell(r, "node") == digest(&idx)), "victim: a campaign telling the log index's questions from the public nodes' by the lane: {all}");
    let asks_receipt = |r: &eravon::json::Value| cell(r, "method") == "eth_getTransactionReceipt" || r.member("methods").and_then(eravon::json::Value::as_arr).is_some_and(|ms| ms.iter().any(|x| x.as_str() == Some("eth_getTransactionReceipt")));
    let vouched: Vec<&eravon::json::Value> = rows.iter().filter(|r| asks_receipt(r)).collect();
    assert!(!vouched.is_empty(), "{all}");
    for v in vouched {
        assert!(cell(v, "lane") == "node" && [digest(&a), digest(&b)].contains(&cell(v, "node")), "a receipt asked of a public node goes by the node lane: {all}");
    }
}

fn instance_read(a: &Node, b: &Node, idx: &Node) -> eravon_chain::read::Reading {
    let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
    let table = eravon_chain::endpoints::Table::new(31_337, vec![a.url.clone(), b.url.clone()]).expect("a table").with_indexes(eravon_chain::table::Indexes { nodes: vec![(31_337, idx.url.clone())], seeded: Vec::new() });
    let _action = eravon_chain::action::open(None);
    eravon_chain::read::logs_asked(&t, &table, &eravon_chain::read::LogAsk::instance(&format!("0x{}", "11".repeat(20)), eravon_chain::read::Deployed::Known, 0, eravon_chain::seam::Upto::Latest)).expect("the read stands").1
}

#[test]
fn a_public_node_whose_receipt_lacks_the_log_reads_the_range_itself_only_on_a_read_with_a_contract_address() {
    let h = Home::new("log-index-one-lacks");
    let (a, b, idx) = (node(), node(), node());
    for lacks in [Some(false), None] {
        publics(&a, &b, &idx, (Some(true), lacks));
        let r = list(&h, "31337", &[&a, &b], Some(&idx));
        assert_eq!((addressless_logs_asked(&a), addressless_logs_asked(&b)), (0, 0), "a read by event alone is not asked of a public node, even the one whose receipt lacks the log; victim: one whose order list goes to the public nodes in wide reads where a log index serves the chain: {}", r.text);
    }
    publics(&a, &b, &idx, (Some(true), Some(false)));
    let before = logs_asked(&b);
    let reading = instance_read(&a, &b, &idx);
    assert!(logs_asked(&b) > before, "victim: one shown a log as checked by a public node that does not hold it: on a read with a contract address that node reads the logs itself");
    let left: Vec<String> = reading.left.iter().map(|(n, w)| format!("{} {w}", n.said())).collect();
    assert!(left.iter().any(|l| l.contains(&TX[2..]) || l.contains(TX)), "victim: a script reading which node could not vouch for a log: the reading names the transaction: {left:?}");
}

#[test]
fn when_no_public_node_holds_the_log_the_index_gave_a_read_by_event_alone_is_refused_and_one_with_an_address_is_read_by_each_node() {
    let h = Home::new("log-index-none-hold");
    let (a, b, idx) = (node(), node(), node());
    publics(&a, &b, &idx, (Some(false), None));
    let r = list(&h, "31337", &[&a, &b], Some(&idx));
    assert_eq!((r.code, r.get("downToken")), (4, "E_CHAIN_LOG_INDEX".to_string()), "{} {}", r.text, r.err);
    assert!(r.text.contains("LOG_NOT_IN_RECEIPT"), "named as the log index whose logs did not hold: {}", r.text);
    assert_eq!((addressless_logs_asked(&a), addressless_logs_asked(&b)), (0, 0), "no public node is asked the logs by event alone");
    publics(&a, &b, &idx, (Some(false), Some(false)));
    let reading = instance_read(&a, &b, &idx);
    assert!(logs_asked(&a) >= 1 && logs_asked(&b) >= 1, "victim: one whose read of an order instance stops because the log index gave a log no node holds: each node reads the logs itself");
    assert!(matches!(reading.agreement, eravon_chain::read::Agreement::Agreed), "the two nodes' own reads are compared");
    publics(&a, &b, &idx, (Some(true), None));
    let before = (logs_asked(&a), logs_asked(&b));
    let reading = instance_read(&a, &b, &idx);
    assert_eq!((logs_asked(&a), logs_asked(&b)), before, "a node with no receipt of it is no evidence against the log index: no node reads the range itself");
    let left: Vec<String> = reading.left.iter().map(|(n, w)| format!("{} {w}", n.said())).collect();
    assert!(matches!(reading.agreement, eravon_chain::read::Agreement::Single) && left.iter().any(|l| l.contains("not-kept ") && l.contains(TX)), "victim: a buyer who cannot choose a judge for one node that keeps no old receipts: one node's word, and the other is named: {left:?}");
}

#[test]
fn a_watch_round_on_a_chain_given_a_log_index_asks_it_the_logs() {
    use app::house::lookout::{round, Entry, List, Reach};
    let (a, idx) = (node(), node());
    let instance = "0x00000000000000000000000000000000000000a7";
    a.set(Scene { codes: vec![instance.into()], ..on(31_337) });
    idx.set(on(31_337));
    let entry = Entry { chain: 31_337, instance: instance.into(), case_id: format!("0x{}", "11".repeat(32)), seller: "0x00000000000000000000000000000000000000b2".into(), from: 0x10, ..Entry::default() };
    let reach = Reach { chain: 31_337, nodes: vec![a.url.clone()], floor: 0, pace_ms: None, logic: "0x00000000000000000000000000000000000000d1".into(), log_indexes: vec![idx.url.clone()], seeded: Vec::new() };
    let list = List { me: "0x00000000000000000000000000000000000000c1".into(), lang: app::house::i18n::Lang::Zh, all: false, reach: vec![reach], orders: vec![entry], sent: Vec::new(), flows: Vec::new(), owed: Vec::new(), unread: Vec::new() };
    let (_, _, said) = round(&list, 1_758_412_800_000);
    assert!(said.is_empty(), "{said:?}");
    assert!(logs_asked(&idx) >= 1, "victim: a buyer watching an order on the phone whose log index is never asked");
    assert_eq!(logs_asked(&a), 0, "the public node is asked no logs while the log index serves");
    a.set(on(31_337));
    idx.set(on(31_337));
    let (_, _, said) = round(&list, 1_758_412_800_000);
    assert!(said.is_empty(), "{said:?}");
    assert_eq!((logs_asked(&idx), logs_asked(&a)), (0, 0), "victim: a buyer watching an order not opened yet, every other order's round held up by it: no logs asked of a contract with no code");
}

fn heads_asked(n: &Node) -> usize {
    n.asked("eth_blockNumber")
}

#[test]
fn a_read_by_event_alone_whose_log_index_node_is_a_block_behind_asks_it_again_and_reads_once_it_catches_up() {
    let h = Home::new("log-index-catches-up");
    let (a, idx) = (node(), node());
    a.set(on(31_337));
    for run in 0..20 {
        idx.set(Scene { heads: vec![ok("\"0x3f\"")], ..on(31_337) });
        let before = heads_asked(&idx);
        let r = list(&h, "31337", &[&a], Some(&idx));
        assert_eq!(r.code, 0, "victim: a buyer listing orders right after a payment, refused while the log index node was one block behind and then caught up (run {run}): {} {}", r.text, r.err);
        assert!(heads_asked(&idx) - before >= 2, "the log index node is asked its head again while the read waits (run {run}): {}", heads_asked(&idx) - before);
    }
}

#[test]
fn a_log_index_node_that_never_catches_up_is_named_with_the_last_head_it_gave() {
    let h = Home::new("log-index-stays-behind");
    let (a, idx) = (node(), node());
    a.set(on(31_337));
    idx.set(Scene { head: ok("\"0x3f\""), ..on(31_337) });
    let r = list(&h, "31337", &[&a], Some(&idx));
    assert_eq!((r.code, r.get("downToken")), (4, "E_CHAIN_LOG_INDEX".to_string()), "{} {}", r.text, r.err);
    assert!(r.text.contains("BEHIND 63"), "the head the log index node last gave is named: {}", r.text);
    assert!(heads_asked(&idx) >= 2, "it was asked again while the read waited");
}
