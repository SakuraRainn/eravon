mod common;

use std::io::{Read, Write};

use eravon_literals::json::{read, In};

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

const NOW: &str = "1758412800";

fn drive(d: &std::path::Path, steps: &str, passcode: Option<&str>) -> In {
    let script = d.join("script.json");
    std::fs::write(&script, format!("{{\"steps\":[{steps}]}}")).expect("script");
    let data = d.join("data").display().to_string();
    let script = script.display().to_string();
    let mut args = vec!["drive", "--data", data.as_str(), "--script", script.as_str(), "--lang", "zh", "--budget-ms", "30000", "--now", NOW];
    if let Some(p) = passcode {
        args.extend(["--passcode", p]);
    }
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-mobile-drive")).args(&args).env(eravon_os::HOME_VAR, d.join("home")).output().expect("the drive host runs");
    assert!(out.status.success(), "{} {}", String::from_utf8_lossy(&out.stderr), String::from_utf8_lossy(&out.stdout));
    read(&out.stdout).expect("the drive answer is JSON")
}

fn rounds(v: &In) -> Vec<In> {
    match v.get("watch").and_then(|w| w.get("rounds")) {
        Some(In::Arr(a)) => a.clone(),
        other => panic!("the answer carries watch.rounds: {other:?}"),
    }
}

fn count(r: &In) -> i64 {
    match r.get("count") {
        Some(In::Int(n)) => *n,
        other => panic!("a count: {other:?}"),
    }
}

fn notes(r: &In) -> Vec<(String, String, String)> {
    match r.get("notes") {
        Some(In::Arr(a)) => a.iter().map(|n| (common::text(n, "kind").to_string(), common::text(n, "instance").to_string(), common::text(n, "id").to_string())).collect(),
        other => panic!("notes: {other:?}"),
    }
}

fn listed(d: &std::path::Path, instance: &str, url: String) -> (String, String) {
    use app::house::lookout::{write, Entry, Ev, List, Reach};
    let path = d.join("out").join(app::house::lookout::LOGICAL);
    let entry = Entry { chain: 31337, instance: instance.to_string(), case_id: format!("0x{}", "11".repeat(32)), seller: "0x00000000000000000000000000000000000000b2".into(), from: 0x10, phase: 1, seats: 1, accepted: 1_758_412_800, name: "精品文具钢笔".into(), acts: vec![Ev::Delivered, Ev::Offer], opened_tx: "0xopen".into(), ..Entry::default() };
    let list = List { me: "0x00000000000000000000000000000000000000c1".into(), lang: app::house::i18n::Lang::Zh, all: false, reach: vec![Reach { chain: 31337, nodes: vec![url], floor: 0, pace_ms: None, logic: "0x00000000000000000000000000000000000000d1".into(), log_indexes: Vec::new(), seeded: Vec::new() }], orders: vec![entry], sent: Vec::new(), flows: Vec::new(), owed: Vec::new(), unread: Vec::new() };
    write(&path, &[9u8; 32], &list).expect("writes");
    (path.display().to_string(), format!("0x{}", "09".repeat(32)))
}

#[test]
fn a_watch_round_on_the_phone_drive_tells_a_delivery_once_and_then_nothing() {
    let d = common::root("drive-watch-round");
    let instance = "0x00000000000000000000000000000000000000a7";
    let (path, key) = listed(&d, instance, stand_in(instance.to_string(), Default::default()));
    let step = format!(r#"{{"do":"watch-round","path":"{path}","key":"{key}"}}"#);
    let v = drive(&d, &format!("{step},{step}"), None);
    let r = rounds(&v);
    assert_eq!(r.len(), 2, "{v:?}");
    assert_eq!(count(&r[0]), 1, "victim: a buyer with the app shut whose seller delivered, and no journey turns red when no notice comes: {v:?}");
    let told = notes(&r[0]);
    assert_eq!((told[0].0.as_str(), told[0].1.as_str()), ("delivered", instance), "the round names the happening and the order: {v:?}");
    assert_eq!(count(&r[1]), 0, "told once it is shown: {v:?}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_round_whose_notice_the_system_blocked_tells_it_again() {
    let d = common::root("drive-watch-blocked");
    let instance = "0x00000000000000000000000000000000000000a7";
    let (path, key) = listed(&d, instance, stand_in(instance.to_string(), Default::default()));
    let v = drive(&d, &format!(r#"{{"do":"watch-round","path":"{path}","key":"{key}","post":"blocked"}},{{"do":"watch-round","path":"{path}","key":"{key}"}}"#), None);
    let r = rounds(&v);
    assert_eq!((count(&r[0]), count(&r[1])), (1, 1), "victim: a buyer whose notifications were off for one round and who is never told of the delivery: {v:?}");
    assert_eq!(notes(&r[0])[0].2, notes(&r[1])[0].2, "the same notice, once more: {v:?}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn watch_set_writes_the_buyers_list_and_without_a_key_drops_it() {
    let d = common::root("drive-watch-set");
    let heard = std::sync::Arc::new(common::Heard::default());
    let e = common::start(&d, &heard);
    common::set_up(&e);
    drop(e);
    let path = d.join("out").join(app::house::lookout::LOGICAL);
    let key = [7u8; 32];
    let hex = format!("0x{}", "07".repeat(32));
    let v = drive(&d, &format!(r#"{{"do":"watch-set","path":"{}","key":"{hex}"}}"#, path.display()), Some(common::PIN));
    assert!(matches!(v.get("watch").and_then(|w| w.get("on")), Some(In::Bool(true))), "{v:?}");
    let list = app::house::lookout::read(&path, &key).expect("victim: a phone buyer whose watch was switched on and whose list was never written, so no round reads anything");
    assert!(list.me.starts_with("0x") && list.me.len() == 42, "the list is the buyer's: {}", list.me);
    let off = drive(&d, &format!(r#"{{"do":"watch-set","path":"{}"}}"#, path.display()), Some(common::PIN));
    assert!(matches!(off.get("watch").and_then(|w| w.get("on")), Some(In::Bool(false))), "{off:?}");
    assert!(!path.exists(), "switched off: the list is gone");
    let _ = std::fs::remove_dir_all(&d);
}
