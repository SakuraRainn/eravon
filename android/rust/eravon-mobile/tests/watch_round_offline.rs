use std::io::{Read, Write};

const DELIVERY_CLAIMED: &str = "307b525a586d4d4112d3595c71d427ffc6d15b531a3a7a8b788403759da8d6ae";

fn stand_in(instance: String, asked: std::sync::Arc<std::sync::Mutex<Vec<String>>>) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    let topic = DELIVERY_CLAIMED.to_string();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (instance, topic, asked) = (instance.clone(), topic.clone(), asked.clone());
            std::thread::spawn(move || {
                let mut s = s;
                let mut raw = Vec::new();
                let mut buf = [0u8; 4096];
                let req = loop {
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
                let one = |req: &str| -> String {
                    let id = req.split("\"id\":").nth(1).and_then(|r| r.split([',', '}']).next()).unwrap_or("1").trim().to_string();
                    let method = req.split("\"method\":\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("").to_string();
                    asked.lock().expect("log").push(method.clone());
                    let log = format!("{{\"address\":\"{instance}\",\"topics\":[\"0x{topic}\"],\"data\":\"0x{}\",\"blockNumber\":\"0x15\",\"logIndex\":\"0x0\",\"transactionIndex\":\"0x0\",\"transactionHash\":\"0x{}\",\"blockHash\":\"0x{}\",\"removed\":false}}", "00".repeat(32), "ab".repeat(32), "cd".repeat(32));
                    let result = match method.as_str() {
                        "eth_chainId" => "\"0x7a69\"".to_string(),
                        "eth_blockNumber" => "\"0x20\"".to_string(),
                        "eth_getLogs" => format!("[{log}]"),
                        "eth_getBlockByNumber" => format!("{{\"number\":\"0x20\",\"hash\":\"0x{}\",\"timestamp\":\"0x68cf3c00\",\"parentHash\":\"0x{}\"}}", "ee".repeat(32), "ef".repeat(32)),
                        _ => "null".to_string(),
                    };
                    format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}")
                };
                let body = if req.trim_start().starts_with('[') { format!("[{}]", req.trim().trim_start_matches('[').trim_end_matches(']').split("},{").map(one).collect::<Vec<_>>().join(",")) } else { one(&req) };
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
            });
        }
    });
    url
}

#[test]
fn a_round_with_the_app_shut_reads_the_node_once_and_tells_a_delivery_once() {
    use app::house::lookout::{read, write, Entry, Ev, List, Reach};
    let instance = "0x00000000000000000000000000000000000000a7".to_string();
    let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let url = stand_in(instance.clone(), asked.clone());
    let dir = std::env::temp_dir().join(format!("em-watch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join(app::house::lookout::LOGICAL);
    let key = [9u8; 32];
    let entry = Entry { chain: 31337, instance: instance.clone(), case_id: format!("0x{}", "11".repeat(32)), seller: "0x00000000000000000000000000000000000000b2".into(), from: 0x10, phase: 1, seats: 1, accepted: 1_758_412_800, name: "精品文具钢笔".into(), acts: vec![Ev::Delivered, Ev::Offer], opened_tx: "0xopen".into(), ..Entry::default() };
    let list = List { me: "0x00000000000000000000000000000000000000c1".into(), lang: app::house::i18n::Lang::Zh, all: false, reach: vec![Reach { chain: 31337, nodes: vec![url], floor: 0, pace_ms: None, logic: "0x00000000000000000000000000000000000000d1".into(), log_indexes: Vec::new(), seeded: Vec::new() }], orders: vec![entry], sent: Vec::new(), flows: Vec::new(), owed: Vec::new(), unread: Vec::new() };
    write(&path, &key, &list).expect("writes");
    let got = eravon_mobile::watch_round(path.display().to_string(), key.to_vec(), 1_758_412_800_000).expect("a round");
    assert_eq!(got.said, None, "{:?}", asked.lock().expect("log"));
    assert_eq!(got.notes.iter().map(|n| (n.title.as_str(), n.body.as_str())).collect::<Vec<_>>(), [("精品文具钢笔", "卖家已交付,请确认收货")], "victim: a buyer whose app is shut while the seller delivers and the confirmation window runs");
    assert!(got.notes[0].id.starts_with(&instance) && !got.notes[0].body.contains(&instance), "the id is the order and the happening; the words carry no order number");
    assert!(read(&path, &key).expect("reads").orders[0].from > 0x15, "the list moves past what it told");
    let unshown = eravon_mobile::watch_round(path.display().to_string(), key.to_vec(), 1_758_412_800_000).expect("a round after the system did not show it");
    assert_eq!(unshown.notes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), [got.notes[0].id.as_str()], "victim: a buyer whose notifications were off for one round and who is never told of the delivery");
    eravon_mobile::watch_posted(path.display().to_string(), key.to_vec(), vec![got.notes[0].id.clone()]).expect("the shown one is marked");
    let again = eravon_mobile::watch_round(path.display().to_string(), key.to_vec(), 1_758_412_800_000).expect("a second round");
    assert!(again.notes.is_empty(), "told once it is shown");
    assert!(eravon_mobile::watch_round(path.display().to_string(), vec![1u8; 32], 1_758_412_800_000).is_err(), "another key opens nothing");
    app::house::lookout::drop_file(&path);
    assert!(eravon_mobile::watch_round(path.display().to_string(), key.to_vec(), 1_758_412_800_000).is_err(), "switched off: no list, no round");
    let _ = std::fs::remove_dir_all(&dir);
}
