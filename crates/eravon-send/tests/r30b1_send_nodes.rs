use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use eravon::json::Value;
use eravon_send::node::{Endpoint, NodeAddr};

const CHAIN: u64 = 31337;

type Answer = Arc<dyn Fn(&str, &Value) -> String + Send + Sync>;

fn node(answer: Answer) -> (String, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let kept = asked.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (answer, kept) = (answer.clone(), kept.clone());
            std::thread::spawn(move || {
                let mut s = s;
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let body = loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                    let text = String::from_utf8_lossy(&raw).to_string();
                    if let Some(i) = text.find("\r\n\r\n") {
                        let len: usize = text[..i].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                        if raw.len() >= i + 4 + len {
                            break text[i + 4..].to_string();
                        }
                    }
                };
                let req = eravon::json::parse(body.as_bytes()).unwrap_or(Value::Null);
                let method = req.member("method").and_then(|m| m.as_str()).unwrap_or("").to_string();
                let params = req.member("params").cloned().unwrap_or(Value::Null);
                kept.lock().expect("kept").push(method.clone());
                let id = body.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("1").trim().to_string();
                let result = answer(&method, &params);
                let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}");
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
            });
        }
    });
    (url, asked)
}

fn chain_node(chain: u64, tip: u64) -> (String, Arc<Mutex<Vec<String>>>) {
    node(Arc::new(move |method, params| match method {
        "eth_chainId" => format!("\"0x{chain:x}\""),
        "eth_blockNumber" => "\"0x40\"".into(),
        "eth_getBlockByNumber" => match params.as_arr().and_then(|a| a.first()).and_then(|v| v.as_str()) {
            Some("0x30") => "{\"baseFeePerGas\":\"0x3b9aca00\",\"number\":\"0x30\",\"timestamp\":\"0x50\"}".into(),
            _ => "{\"baseFeePerGas\":\"0x3b9aca00\",\"number\":\"0x40\",\"timestamp\":\"0x64\"}".into(),
        },
        "eth_feeHistory" => format!("{{\"oldestBlock\":\"0x2d\",\"gasUsedRatio\":[0.5],\"reward\":[[\"0x{tip:x}\"],[\"0x{tip:x}\"],[\"0x{tip:x}\"]]}}"),
        "eth_estimateGas" => "\"0xc350\"".into(),
        "eth_getCode" => "\"0x\"".into(),
        "eth_getLogs" => "[]".into(),
        _ => "null".into(),
    }))
}

fn eps(urls: &[&str]) -> Vec<Endpoint> {
    urls.iter().map(|u| Endpoint::at(CHAIN, NodeAddr::new(*u))).collect()
}

fn quiet() {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
}

#[test]
fn two_nodes_whose_fee_histories_differ_give_the_lower_number() {
    quiet();
    let (low, _) = chain_node(CHAIN, 30_000_000);
    let (high, _) = chain_node(CHAIN, 700_000_000);
    let r = eravon_send::node::fee_reading(&eps(&[&high, &low]), CHAIN);
    assert!(r.fees.from_chain, "{r:?}");
    assert_eq!(r.fees.priority, 30_000_000, "the lower median of the two, not the ceiling: {r:?}");
    let (nulls, _) = node(Arc::new(|method, _| match method {
        "eth_chainId" => format!("\"0x{CHAIN:x}\""),
        "eth_blockNumber" => "\"0x40\"".into(),
        "eth_getBlockByNumber" => "{\"baseFeePerGas\":\"0x3b9aca00\",\"number\":\"0x40\",\"timestamp\":\"0x64\"}".into(),
        _ => "null".into(),
    }));
    let one = eravon_send::node::fee_reading(&eps(&[&nulls, &high]), CHAIN);
    assert_eq!(one.fees.priority, eravon_chain::send::PRIORITY_FEE.min(700_000_000), "a node keeping no fee history gives no number: {one:?}");
}

fn receipt_node(l1: Option<&'static str>, late_ms: u64) -> String {
    node(Arc::new(move |method, _| match method {
        "eth_chainId" => format!("\"0x{CHAIN:x}\""),
        "eth_blockNumber" => "\"0x40\"".into(),
        "eth_getTransactionReceipt" => {
            std::thread::sleep(std::time::Duration::from_millis(late_ms));
            match l1 {
                Some(f) => format!("{{\"blockNumber\":\"0x30\",\"cumulativeGasUsed\":\"0x5208\",\"gasUsed\":\"0x5208\",\"l1Fee\":\"{f}\",\"status\":\"0x1\"}}"),
                None => "{\"blockNumber\":\"0x30\",\"cumulativeGasUsed\":\"0x5208\",\"gasUsed\":\"0x5208\",\"status\":\"0x1\"}".into(),
            }
        }
        _ => "null".into(),
    }))
    .0
}

fn receipt_read(given: &[(Option<&'static str>, u64)], form: &str) -> Value {
    let eps: Vec<Endpoint> = given.iter().map(|(f, late)| Endpoint::at(CHAIN, NodeAddr::new(&receipt_node(*f, *late)))).collect();
    eravon_send::node::ask(&eps, "eth_getTransactionReceipt", &Value::Arr(vec![Value::Str(format!("0x{}", "ab".repeat(32)))])).unwrap_or_else(|t| panic!("{form}: the receipt reads: {t:?}")).value
}

#[test]
fn a_receipts_data_fee_is_kept_only_when_more_than_one_place_gives_it_alike_and_never_unreads_the_receipt() {
    let (one, other) = (Some("0x35418268"), Some("0x35418269"));
    let mut forms: Vec<(String, Vec<(Option<&'static str>, u64)>, Option<&str>)> = vec![
        ("no place gives it".into(), vec![(None, 0), (None, 0)], None),
        ("two places give it alike".into(), vec![(one, 0), (one, 0)], one),
        ("one place gives it, one gives none".into(), vec![(one, 0), (None, 0)], None),
        ("the places giving it differ".into(), vec![(one, 0), (other, 0)], None),
        ("two differ, one gives none".into(), vec![(one, 0), (None, 0), (other, 0)], None),
        ("two give none first, one gives it after".into(), vec![(None, 0), (None, 100), (one, 400)], None),
    ];
    for order in [[0u64, 200, 400], [0, 400, 200], [200, 0, 400], [200, 400, 0], [400, 0, 200], [400, 200, 0]] {
        forms.push((format!("two give it alike, one gives none, answering after {order:?} ms"), vec![(one, order[0]), (one, order[1]), (None, order[2])], one));
    }
    for (form, given, kept) in forms {
        let v = receipt_read(&given, &form);
        assert_eq!((v.member("blockNumber").and_then(|x| x.as_str()), v.member("status").and_then(|x| x.as_str())), (Some("0x30"), Some("0x1")), "{form}: the facts every receipt has");
        assert_eq!(v.member("l1Fee").and_then(|x| x.as_str()), kept, "{form}");
        assert_eq!(v.member("cumulativeGasUsed"), None, "{form}: a member not read is not carried");
    }
}

fn lagging_node(refusals: usize) -> (String, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let kept = asked.clone();
    let left = Arc::new(std::sync::atomic::AtomicUsize::new(refusals));
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (kept, left) = (kept.clone(), left.clone());
            std::thread::spawn(move || {
                let mut s = s;
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let body = loop {
                    match s.read(&mut buf) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&buf[..n]),
                    }
                    let text = String::from_utf8_lossy(&raw).to_string();
                    if let Some(i) = text.find("\r\n\r\n") {
                        let len: usize = text[..i].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                        if raw.len() >= i + 4 + len {
                            break text[i + 4..].to_string();
                        }
                    }
                };
                let req = eravon::json::parse(body.as_bytes()).unwrap_or(Value::Null);
                let method = req.member("method").and_then(|m| m.as_str()).unwrap_or("").to_string();
                kept.lock().expect("kept").push(method.clone());
                let id = body.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("1").trim().to_string();
                let tail = match method.as_str() {
                    "eth_chainId" => format!("\"result\":\"0x{CHAIN:x}\""),
                    "eth_blockNumber" => "\"result\":\"0x40\"".to_string(),
                    "eth_getBalance" if left.load(std::sync::atomic::Ordering::SeqCst) > 0 => {
                        left.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                        "\"error\":{\"code\":-32000,\"message\":\"header not found\"}".to_string()
                    }
                    "eth_getBalance" => "\"result\":\"0x3e8\"".to_string(),
                    _ => "\"result\":null".to_string(),
                };
                let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},{tail}}}");
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
            });
        }
    });
    (url, asked)
}

#[test]
fn a_node_saying_the_pinned_block_is_not_there_yet_is_waited_for_as_a_node_behind() {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let read = |refusals: usize| {
        let (a, _) = lagging_node(0);
        let (b, b_asked) = lagging_node(refusals);
        let eps: Vec<Endpoint> = [&a, &b].iter().map(|u| Endpoint::at(CHAIN, NodeAddr::new(u.as_str()))).collect();
        let got = eravon_send::node::balance(&eps, CHAIN, &[0x22; 20]).expect("a balance");
        let asked = b_asked.lock().expect("b").iter().filter(|m| *m == "eth_getBalance").count();
        (got.1, asked)
    };
    let (r, _) = read(3);
    assert!(r.sources == 2 && !r.single_source && r.unanswered.is_empty(), "a node a block behind is waited for and read; victim: one behind a gateway whose backend lags a block, read single-source: {r:?}");
    let (r, asked) = read(1000);
    assert!(r.sources == 1 && r.single_source && r.unanswered.len() == 1, "still saying so after the wait: not counted, named: {r:?}");
    assert!(asked > 2, "asked again on the same block through the wait: {asked}");
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let dead = format!("http://{}", l.local_addr().expect("addr"));
    let accepts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counted = accepts.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            drop(s);
        }
    });
    let (a, _) = lagging_node(0);
    let eps: Vec<Endpoint> = [&a, &dead].iter().map(|u| Endpoint::at(CHAIN, NodeAddr::new(u.as_str()))).collect();
    let before = accepts.load(std::sync::atomic::Ordering::SeqCst);
    let _ = eravon_send::node::balance(&eps, CHAIN, &[0x22; 20]);
    assert!(accepts.load(std::sync::atomic::Ordering::SeqCst) - before <= 2, "a transport failure is not waited for");
}
