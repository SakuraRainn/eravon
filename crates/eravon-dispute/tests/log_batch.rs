use eravon_dispute::view::{events_of_many, Sought};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

const HEAD: u64 = 90_000;

struct Node {
    url: String,
    asked: Arc<Mutex<Vec<(String, String)>>>,
}

fn body_of(s: &mut std::net::TcpStream) -> Option<String> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = s.read(&mut buf).ok().filter(|n| *n > 0)?;
        raw.extend_from_slice(&buf[..n]);
        let text = String::from_utf8_lossy(&raw).to_string();
        let Some(i) = text.find("\r\n\r\n") else { continue };
        let len: usize = text[..i].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
        if raw.len() >= i + 4 + len {
            return Some(text[i + 4..].to_string());
        }
    }
}

fn one(q: &eravon::json::Value, with_code: &[String], asked: &Mutex<Vec<(String, String)>>) -> String {
    let method = q.member("method").and_then(|m| m.as_str()).unwrap_or_default().to_string();
    let id = String::from_utf8_lossy(&eravon::json::canon_bytes(q.member("id").unwrap_or(&eravon::json::Value::Int(1)))).into_owned();
    let params = String::from_utf8_lossy(&eravon::json::canon_bytes(q.member("params").unwrap_or(&eravon::json::Value::Arr(Vec::new())))).into_owned();
    asked.lock().unwrap().push((method.clone(), params.clone()));
    let result = match method.as_str() {
        "eth_blockNumber" => format!("\"0x{HEAD:x}\""),
        "eth_chainId" => "\"0x1\"".to_string(),
        "eth_getCode" => if with_code.iter().any(|a| params.contains(a.as_str())) { "\"0x6001\"" } else { "\"0x\"" }.to_string(),
        "eth_getBlockByNumber" => format!(r#"{{"hash":"0x{}","number":"0x{HEAD:x}"}}"#, "bb".repeat(32)),
        "eth_getLogs" => "[]".to_string(),
        _ => "null".to_string(),
    };
    format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#)
}

fn node(with_code: Vec<String>) -> Node {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    let asked: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
    let kept = asked.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (kept, with_code) = (kept.clone(), with_code.clone());
            std::thread::spawn(move || {
                let mut s = s;
                let Some(body) = body_of(&mut s) else { return };
                let out = match eravon::json::parse(body.as_bytes()).expect("a JSON question") {
                    eravon::json::Value::Arr(qs) => format!("[{}]", qs.iter().map(|q| one(q, &with_code, &kept)).collect::<Vec<_>>().join(",")),
                    q => one(&q, &with_code, &kept),
                };
                let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
            });
        }
    });
    Node { url, asked }
}

fn at(n: u8) -> String {
    format!("0x{}", format!("{n:02x}").repeat(20))
}

fn read(node: &Node, sought: &[Sought]) -> Vec<String> {
    let table = eravon_chain::endpoints::Table::new(1, vec![node.url.clone()]).expect("a table");
    let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
    let regs: Vec<String> = Vec::new();
    let _a = eravon_chain::action::open(None);
    let w = eravon_watch::Wire { t: &t, table: &table, chain_id: 1, logic: "0x00000000000000000000000000000000000000d1", registries: &regs };
    let got = events_of_many(&w, sought).expect("read");
    assert_eq!(got.len(), sought.len(), "one answer an order, in the order asked");
    let asked = node.asked.lock().unwrap().iter().filter(|(m, _)| m == "eth_getLogs").map(|(_, b)| b.clone()).collect();
    asked
}

#[test]
fn a_contract_with_no_code_is_left_out_of_the_batch_and_does_not_pull_its_first_block_down() {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let (unopened, old, young) = (at(0xd1), at(0xe1), at(0xe2));
    let node = node(vec![old.clone(), young.clone()]);
    let logs = read(&node, &[Sought::of(&unopened, None), Sought::of(&young, Some(80_000)), Sought::of(&old, Some(70_000))]);
    assert!(!logs.is_empty() && logs.iter().all(|q| q.contains(&old) && q.contains(&young) && !q.contains(&unopened)), "{logs:?}");
    let from = |q: &String| q.split("\"fromBlock\":\"0x").nth(1).and_then(|x| x.split('"').next()).and_then(|h| u64::from_str_radix(h, 16).ok()).expect("a first block");
    let lowest = logs.iter().map(from).min().expect("asked");
    assert!(lowest > 60_000, "victim: a buyer with one signed order not opened yet, every order's logs read from the chain's first block: {lowest}");
    let codes = node.asked.lock().unwrap().iter().filter(|(m, _)| m == "eth_getCode").count();
    assert_eq!(codes, 1, "only the one not seen on chain is asked its code");
}

#[test]
fn a_contract_not_seen_yet_but_already_there_is_asked_on_its_own_and_none_there_asks_nothing() {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let (fresh, old, unopened) = (at(0xd2), at(0xe3), at(0xd3));
    let there = node(vec![fresh.clone()]);
    let logs = read(&there, &[Sought::of(&fresh, None), Sought::of(&old, Some(70_000))]);
    assert!(logs.iter().any(|q| q.contains(&fresh)) && logs.iter().any(|q| q.contains(&old)), "victim: a buyer whose order was opened a moment ago and reads as not opened: {logs:?}");
    assert!(logs.iter().all(|q| q.contains(&fresh) != q.contains(&old)), "an order whose first block is not known pulls no other down: {logs:?}");
    let none = node(Vec::new());
    assert_eq!(read(&none, &[Sought::of(&unopened, None), Sought::of(&fresh, Some(0))]), Vec::<String>::new());
}

fn case_node(code: Option<&'static str>, log: Option<String>) -> Node {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    let asked: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
    let kept = asked.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (kept, log) = (kept.clone(), log.clone());
            std::thread::spawn(move || {
                let mut s = s;
                let Some(body) = body_of(&mut s) else { return };
                let answer = |q: &eravon::json::Value| {
                    let method = q.member("method").and_then(|m| m.as_str()).unwrap_or_default();
                    match (method, code) {
                        ("eth_getCode", Some(c)) => {
                            let _ = one(q, &[], &kept);
                            let id = String::from_utf8_lossy(&eravon::json::canon_bytes(q.member("id").unwrap_or(&eravon::json::Value::Int(1)))).into_owned();
                            format!(r#"{{"id":{id},"jsonrpc":"2.0","result":"{c}"}}"#)
                        }
                        ("eth_getCode", None) => {
                            let id = String::from_utf8_lossy(&eravon::json::canon_bytes(q.member("id").unwrap_or(&eravon::json::Value::Int(1)))).into_owned();
                            format!(r#"{{"error":{{"code":-32603,"message":"internal error"}},"id":{id},"jsonrpc":"2.0"}}"#)
                        }
                        ("eth_getLogs", _) => one(q, &[], &kept).replace("\"result\":[]", &format!("\"result\":[{}]", log.clone().unwrap_or_default())),
                        _ => one(q, &[], &kept),
                    }
                };
                let out = match eravon::json::parse(body.as_bytes()).expect("a JSON question") {
                    eravon::json::Value::Arr(qs) => format!("[{}]", qs.iter().map(answer).collect::<Vec<_>>().join(",")),
                    q => answer(&q),
                };
                let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
            });
        }
    });
    Node { url, asked }
}

const CODE: &str = "0x6001";
const NONE: &str = "0x";

fn opening(instance: &str) -> String {
    let word = |a: &str| format!("0x{}{}", "0".repeat(24), a.trim_start_matches("0x"));
    let topics = [eravon_standard::order::hex_of(&eravon_standard::sol::OPENED.topic0()), format!("0x{}", "cc".repeat(32)), word(&at(0xa1)), word(&at(0xb2))];
    format!(r#"{{"address":"{instance}","blockHash":"0x{}","blockNumber":"0x{:x}","data":"0x{}","logIndex":"0x0","removed":false,"topics":[{}],"transactionHash":"0x{}","transactionIndex":"0x0"}}"#, "bb".repeat(32), HEAD - 5, "0".repeat(64 * 6), topics.map(|t| format!("\"{t}\"")).join(","), "11".repeat(32))
}

type Opened = Result<(String, String, String, u64), (String, String)>;

fn opened(nodes: &[&Node], instance: &str, more: impl FnOnce(&eravon_watch::Wire<'_>)) -> Opened {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let table = eravon_chain::endpoints::Table::new(1, nodes.iter().map(|n| n.url.clone()).collect()).expect("a table");
    let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
    let regs: Vec<String> = Vec::new();
    let _a = eravon_chain::action::open(None);
    let w = eravon_watch::Wire { t: &t, table: &table, chain_id: 1, logic: "0x00000000000000000000000000000000000000d1", registries: &regs };
    let got = eravon_dispute::settle::opened(&w, instance);
    more(&w);
    got
}

fn count(n: &Node, m: &str) -> usize {
    n.asked.lock().unwrap().iter().filter(|(x, _)| x == m).count()
}

#[test]
fn an_order_whose_contract_is_not_there_reads_as_not_opened_and_no_logs_are_asked() {
    let (n, at) = (case_node(Some(NONE), None), at(0xd4));
    let got = opened(&[&n], &at, |_| ());
    assert_eq!(got.map_err(|e| e.0), Err("E_DISPUTE_NOT_OPEN".to_string()));
    assert_eq!(count(&n, "eth_getLogs"), 0, "victim: a buyer acting on an order signed and not opened, waiting while public nodes are read from the chain's first block");
}

#[test]
fn an_opened_order_is_read_from_its_logs_as_before_and_its_code_is_asked_once_an_action() {
    let at = at(0xd5);
    let n = case_node(Some(CODE), Some(opening(&at)));
    let got = opened(&[&n], &at, |w| assert_eq!(eravon_dispute::view::events(w, &at, 0).expect("read").len(), 1));
    let (case, _, _, block) = got.expect("the opening is read");
    assert_eq!((case, block), (format!("0x{}", "cc".repeat(32)), HEAD - 5));
    assert_eq!(count(&n, "eth_getCode"), 1);
}

#[test]
fn an_order_one_node_does_not_have_yet_is_never_told_as_not_opened() {
    let at = at(0xd6);
    let (has, not_yet) = (case_node(Some(CODE), Some(opening(&at))), case_node(Some(NONE), None));
    let got = opened(&[&has, &not_yet], &at, |_| ());
    assert_ne!(got.map_err(|e| e.0), Err("E_DISPUTE_NOT_OPEN".to_string()), "victim: a buyer whose order was opened a moment ago, told it is not open by the node that lags");
    let (silent, lags) = (case_node(None, Some(opening(&at))), case_node(Some(NONE), Some(opening(&at))));
    let got = opened(&[&silent, &lags], &at, |_| ());
    assert_ne!(got.map_err(|e| e.0), Err("E_DISPUTE_NOT_OPEN".to_string()), "one node's word that there is no code settles nothing where two are kept");
    assert!(count(&lags, "eth_getLogs") + count(&silent, "eth_getLogs") > 0, "the logs are asked then");
}

#[test]
fn an_order_one_node_says_is_not_there_is_asked_apart_and_never_pulls_the_opened_ones_first_block_down() {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let (unopened, old, young) = (at(0xd8), at(0xe4), at(0xe5));
    let (says_none, silent) = (case_node(Some(NONE), None), case_node(None, None));
    let table = eravon_chain::endpoints::Table::new(1, vec![says_none.url.clone(), silent.url.clone()]).expect("a table");
    let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
    let regs: Vec<String> = Vec::new();
    let _a = eravon_chain::action::open(None);
    let w = eravon_watch::Wire { t: &t, table: &table, chain_id: 1, logic: "0x00000000000000000000000000000000000000d1", registries: &regs };
    events_of_many(&w, &[Sought::of(&unopened, None), Sought::of(&young, Some(80_000)), Sought::of(&old, Some(70_000))]).expect("read");
    let asked: Vec<String> = [&says_none, &silent].iter().flat_map(|n| n.asked.lock().unwrap().iter().filter(|(m, _)| m == "eth_getLogs").map(|(_, b)| b.clone()).collect::<Vec<_>>()).collect();
    let from = |q: &String| q.split("\"fromBlock\":\"0x").nth(1).and_then(|x| x.split('"').next()).and_then(|h| u64::from_str_radix(h, 16).ok()).expect("a first block");
    let (apart, opened): (Vec<&String>, Vec<&String>) = asked.iter().partition(|q| q.contains(&unopened));
    assert!(!opened.is_empty() && opened.iter().all(|q| q.contains(&old) && q.contains(&young) && from(q) > 60_000), "victim: a buyer with one signed order not opened yet and one node that does not answer, every order's logs read from the chain's first block: {asked:?}");
    assert!(!apart.is_empty() && apart.iter().all(|q| !q.contains(&old) && !q.contains(&young)), "one node's word settles nothing: its logs are asked, alone: {asked:?}");
}

struct Orders {
    untouched: Vec<String>,
    ended: Vec<String>,
}

fn orders_node(orders: &'static Orders, knows: Option<Vec<String>>) -> Node {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    let asked: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
    let kept = asked.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (kept, knows) = (kept.clone(), knows.clone());
            std::thread::spawn(move || {
                let mut s = s;
                let Some(body) = body_of(&mut s) else { return };
                let answer = |q: &eravon::json::Value| {
                    let method = q.member("method").and_then(|m| m.as_str()).unwrap_or_default();
                    let text = String::from_utf8_lossy(&eravon::json::canon_bytes(q)).into_owned();
                    let id = String::from_utf8_lossy(&eravon::json::canon_bytes(q.member("id").unwrap_or(&eravon::json::Value::Int(1)))).into_owned();
                    let all = one(q, &[], &kept);
                    let strangers: Vec<String> = knows.iter().flat_map(|k| (1..=0xffu8).map(at).filter(|a| text.contains(a.as_str()) && !k.contains(a)).collect::<Vec<_>>()).collect();
                    match method {
                        "eth_getCode" => format!(r#"{{"id":{id},"jsonrpc":"2.0","result":"0x6001"}}"#),
                        "eth_call" if orders.untouched.iter().any(|a| text.contains(a.as_str())) => format!(r#"{{"id":{id},"jsonrpc":"2.0","result":"0x{}"}}"#, "0".repeat(64 * 6)),
                        "eth_call" if orders.ended.iter().any(|a| text.contains(a.as_str())) => format!(r#"{{"id":{id},"jsonrpc":"2.0","result":"0x{}{}"}}"#, "ab".repeat(32), "0".repeat(64 * 5)),
                        "eth_getLogs" if !strangers.is_empty() => format!(r#"{{"error":{{"code":-32005,"data":{{"addresses":["{}"]}},"message":"addresses not indexed"}},"id":{id},"jsonrpc":"2.0"}}"#, strangers.join("\",\"")),
                        _ => all,
                    }
                };
                let out = match eravon::json::parse(body.as_bytes()).expect("a JSON question") {
                    eravon::json::Value::Arr(qs) => format!("[{}]", qs.iter().map(answer).collect::<Vec<_>>().join(",")),
                    q => answer(&q),
                };
                let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
            });
        }
    });
    Node { url, asked }
}

fn logs_of(n: &Node) -> Vec<String> {
    n.asked.lock().unwrap().iter().filter(|(m, _)| m == "eth_getLogs").map(|(_, b)| b.clone()).collect()
}

fn read_indexed(publics: &[&Node], index: &Node, sought: &[Sought], more: impl FnOnce(&eravon_watch::Wire<'_>)) {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let table = eravon_chain::endpoints::Table::new(1, publics.iter().map(|n| n.url.clone()).collect()).expect("a table").with_indexes(eravon_chain::table::Indexes { nodes: vec![(1, index.url.clone())], seeded: Vec::new() });
    let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
    let regs: Vec<String> = Vec::new();
    let _a = eravon_chain::action::open(None);
    let w = eravon_watch::Wire { t: &t, table: &table, chain_id: 1, logic: "0x00000000000000000000000000000000000000d1", registries: &regs };
    assert_eq!(events_of_many(&w, sought).expect("read").len(), sought.len());
    more(&w);
}

fn first_block(q: &str) -> u64 {
    q.split("\"fromBlock\":\"0x").nth(1).and_then(|x| x.split('"').next()).and_then(|h| u64::from_str_radix(h, 16).ok()).expect("a first block")
}

#[test]
fn orders_paid_and_not_opened_expired_or_cancelled_beside_opened_ones_ask_the_public_nodes_for_no_logs() {
    static ORDERS: std::sync::OnceLock<Orders> = std::sync::OnceLock::new();
    let (paid, expired, cancelled, old, older) = (at(0x51), at(0x52), at(0x53), at(0x61), at(0x62));
    let orders: &'static Orders = ORDERS.get_or_init(|| Orders { untouched: vec![at(0x51)], ended: vec![at(0x52), at(0x53)] });
    let (a, b) = (orders_node(orders, None), orders_node(orders, None));
    let index = orders_node(orders, Some(vec![expired.clone(), cancelled.clone(), old.clone(), older.clone()]));
    read_indexed(&[&a, &b], &index, &[Sought::of(&paid, None), Sought::of(&expired, None), Sought::of(&cancelled, Some(75_000)), Sought::of(&old, Some(80_000)), Sought::of(&older, Some(70_000))], |w| {
        assert!(eravon_dispute::view::events(w, &paid, 0).expect("read").is_empty());
        assert_eq!(eravon_dispute::settle::opened(w, &paid).map_err(|e| e.0), Err("E_DISPUTE_NOT_OPEN".to_string()), "its own page asks no more than the list does");
    });
    assert_eq!((logs_of(&a), logs_of(&b)), (Vec::new(), Vec::new()), "victim: a buyer who paid and waits for the seller to open, four minutes a refresh while the public nodes are read from the chain's first block");
    let asked = logs_of(&index);
    assert!(asked.iter().all(|q| !q.contains(&paid)), "nothing has happened in it: no logs are asked of anyone: {asked:?}");
    assert!([&expired, &cancelled, &old, &older].iter().all(|x| asked.iter().any(|q| q.contains(x.as_str()))), "{asked:?}");
    assert!(asked.iter().filter(|q| q.contains(&expired)).all(|q| ![&cancelled, &old, &older].iter().any(|x| q.contains(x.as_str()))), "the one whose first block is not known is asked alone: {asked:?}");
    assert!(asked.iter().filter(|q| !q.contains(&expired)).all(|q| first_block(q) > 60_000), "every other from its own block: {asked:?}");
}

#[test]
fn an_order_opened_a_moment_ago_the_index_does_not_know_yet_leaves_the_older_ones_to_the_index() {
    static ORDERS: std::sync::OnceLock<Orders> = std::sync::OnceLock::new();
    let (new, old) = (at(0x71), at(0x72));
    let orders: &'static Orders = ORDERS.get_or_init(|| Orders { untouched: Vec::new(), ended: Vec::new() });
    let node = orders_node(orders, None);
    let index = orders_node(orders, Some(vec![old.clone()]));
    read_indexed(&[&node], &index, &[Sought::of(&old, Some(20_000)), Sought::of(&new, Some(HEAD - 2))], |_| ());
    let publics = logs_of(&node);
    assert!(!publics.is_empty() && publics.iter().all(|q| q.contains(&new) && !q.contains(&old) && first_block(q) > HEAD - 5_000), "victim: a buyer whose every order is read from the public nodes the seconds after one of them opens: {publics:?}");
    assert!(logs_of(&index).iter().any(|q| q.contains(&old) && !q.contains(&new)));
}

#[test]
fn one_nodes_word_that_nothing_happened_in_a_contract_settles_nothing_where_two_are_kept() {
    static ORDERS: std::sync::OnceLock<Orders> = std::sync::OnceLock::new();
    let at_ = at(0x81);
    let orders: &'static Orders = ORDERS.get_or_init(|| Orders { untouched: vec![at(0x81)], ended: Vec::new() });
    let (lags, silent) = (orders_node(orders, None), case_node(None, Some(opening(&at_))));
    let table = eravon_chain::endpoints::Table::new(1, vec![lags.url.clone(), silent.url.clone()]).expect("a table");
    let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
    let regs: Vec<String> = Vec::new();
    let _a = eravon_chain::action::open(None);
    let w = eravon_watch::Wire { t: &t, table: &table, chain_id: 1, logic: "0x00000000000000000000000000000000000000d1", registries: &regs };
    let got = eravon_dispute::settle::opened(&w, &at_);
    assert_ne!(got.map_err(|e| e.0), Err("E_DISPUTE_NOT_OPEN".to_string()), "victim: a buyer whose order opened a moment ago, told it is not open by the one node that lags");
}
