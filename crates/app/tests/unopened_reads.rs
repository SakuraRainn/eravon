mod common;

use common::{Home, PHRASE, PIN, Ran};
use eravon_galeed as k1;
use k1::Value;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const NOW: &str = "1758412800";

struct Stub {
    url: String,
    deployed: Arc<AtomicBool>,
    calls: Arc<Mutex<Vec<(String, String)>>>,
}

impl Stub {
    fn asked_of(&self, to: &str) -> usize {
        self.calls.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(m, t)| m == "eth_call" && t.eq_ignore_ascii_case(to)).count()
    }
    fn sent(&self) -> usize {
        self.calls.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(m, _)| m == "eth_sendRawTransaction").count()
    }
    fn clear(&self) {
        self.calls.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

fn body_of(s: &mut std::net::TcpStream) -> Option<String> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        match s.read(&mut buf) {
            Ok(0) | Err(_) => return None,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
        }
        let text = String::from_utf8_lossy(&raw).to_string();
        if let Some(i) = text.find("\r\n\r\n") {
            let len: usize = text[..i].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
            if raw.len() >= i + 4 + len {
                return Some(text[i + 4..].to_string());
            }
        }
    }
}

fn word_at(b: &[u8], at: usize) -> usize {
    b.get(at + 24..at + 32).map_or(0, |w| w.iter().fold(0usize, |n, x| (n << 8) | *x as usize))
}

fn answer(to: &str, inst: &str, deployed: bool) -> String {
    match (to == inst, deployed) {
        (true, true) => format!("{:064x}{}", 1, "0".repeat(64 * 15)),
        (true, false) => String::new(),
        _ => format!("{:064x}", 0),
    }
}

fn aggregate3(data: &str, inst: &str, deployed: bool) -> Option<(String, Vec<String>)> {
    let b = eravon::hexfmt::decode(data)?;
    if b.get(..4)? != [0x82, 0xad, 0x56, 0xcb] {
        return None;
    }
    let b = &b[4..];
    let arr = word_at(b, 0);
    let n = word_at(b, arr);
    let base = arr + 32;
    let targets: Vec<String> = (0..n)
        .map(|i| {
            let at = base + word_at(b, base + 32 * i);
            format!("0x{}", b.get(at + 12..at + 32).map(|x| x.iter().map(|c| format!("{c:02x}")).collect::<String>()).unwrap_or_default())
        })
        .collect();
    let outs: Vec<String> = targets.iter().map(|t| answer(t, inst, deployed)).collect();
    let mut head = format!("{:064x}{n:064x}", 0x20);
    let mut tails = String::new();
    let mut off = 32 * n;
    for o in &outs {
        head.push_str(&format!("{off:064x}"));
        let len = o.len() / 2;
        let t = format!("{:064x}{:064x}{len:064x}{o}", 1, 0x40);
        off += t.len() / 2;
        tails.push_str(&t);
    }
    Some((format!("{head}{tails}"), targets))
}

fn stub(instance: &str) -> Stub {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    let deployed: Arc<AtomicBool> = Arc::default();
    let calls: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
    let (d, c, inst) = (deployed.clone(), calls.clone(), instance.to_ascii_lowercase());
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (d, c, inst) = (d.clone(), c.clone(), inst.clone());
            std::thread::spawn(move || {
                let mut s = s;
                let Some(body) = body_of(&mut s) else { return };
                let req = eravon::json::parse(body.as_bytes()).unwrap_or(eravon::json::Value::Null);
                let method = req.member("method").and_then(|m| m.as_str()).unwrap_or("").to_string();
                let params: Vec<eravon::json::Value> = match req.member("params") {
                    Some(eravon::json::Value::Arr(p)) => p.clone(),
                    _ => Vec::new(),
                };
                let id = body.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("1").trim().to_string();
                let to = params.first().and_then(|p| p.member("to")).and_then(|v| v.as_str()).or_else(|| params.first().and_then(|p| p.as_str())).unwrap_or("").to_ascii_lowercase();
                c.lock().unwrap_or_else(|e| e.into_inner()).push((method.clone(), to.clone()));
                let here = to == inst && d.load(Ordering::SeqCst);
                let result = match method.as_str() {
                    "eth_chainId" => "\"0x1\"".to_string(),
                    "eth_blockNumber" => "\"0x40\"".to_string(),
                    "eth_getBlockByNumber" => "{\"baseFeePerGas\":\"0x3b9aca00\",\"number\":\"0x40\",\"timestamp\":\"0x64\"}".to_string(),
                    "eth_feeHistory" => "{\"oldestBlock\":\"0x2d\",\"reward\":[[\"0x5f5e100\"]]}".to_string(),
                    "eth_getCode" if here => format!("\"{}\"", eravon::hexfmt::encode(&eravon_terms::derive::runtime(eravon_literals::constants::STANDARD_TABLE.logic))),
                    "eth_getCode" => "\"0x\"".to_string(),
                    "eth_getLogs" => "[]".to_string(),
                    "eth_call" => {
                        let data = params.first().and_then(|p| p.member("data").or_else(|| p.member("input"))).and_then(|v| v.as_str()).unwrap_or("");
                        let deployed = d.load(Ordering::SeqCst);
                        match aggregate3(data, &inst, deployed) {
                            Some((out, targets)) => {
                                c.lock().unwrap_or_else(|e| e.into_inner()).extend(targets.into_iter().map(|t| (method.clone(), t)));
                                format!("\"0x{out}\"")
                            }
                            None => format!("\"0x{}\"", answer(&to, &inst, deployed)),
                        }
                    }
                    "eth_getBalance" => "\"0xde0b6b3a7640000\"".to_string(),
                    "eth_getTransactionCount" => "\"0x0\"".to_string(),
                    "eth_estimateGas" => "\"0x5208\"".to_string(),
                    _ => "null".to_string(),
                };
                let body = if method == "eth_sendRawTransaction" {
                    format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":-32000,\"message\":\"refused by the stub\"}}}}")
                } else {
                    format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}")
                };
                let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
            });
        }
    });
    Stub { url, deployed, calls }
}

fn obj(members: &[(&str, Value)]) -> Value {
    let mut m: Vec<(String, Value)> = members.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect();
    m.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    Value::Obj(m)
}

fn text(s: &str) -> Value {
    Value::Str(s.to_string())
}

fn seller_home(tag: &str) -> Home {
    let mut h = Home::bare(tag);
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "the vault is made: {} {}", made.text, made.err);
    h.address = made.get("address");
    h
}

fn block(h: &Home) -> String {
    let ladder = vec![("驳回".to_string(), 0), ("全额退款".to_string(), 10_000)];
    let judges = vec![eravon_goods::resolve::JudgeEl { judge: "0x00000000000000000000000000000000000000b1".into(), amanah_hash: format!("0x{}", "11".repeat(32)), quote: "0x0102".into(), source: None }];
    let g = eravon_goods::terms::generate(&eravon_goods::terms::Parts {
        chain_id: 1,
        name: "海报",
        description: "一张 A2 海报",
        delivery_note: "PNG 一份",
        goods_private: false,
        delivery_private: false,
        seller_key: &h.address,
        seller_payout: &h.address,
        seller_fund: &h.address,
        token: "0x00000000000000000000000000000000000000a4",
        amount: "1000",
        t1_secs: 86_400,
        t2_secs: 3_600,
        open_window: 7_200,
        buyer_may_open: false,
        ladder: &ladder,
        judges: &judges,
        guilds: &[],
        nonce: 1,
        expiry: 2_000_000_000,
        series: None,
    });
    let doc = String::from_utf8(g.bytes).expect("utf-8");
    let p = h.root.join("block.json");
    std::fs::write(&p, doc.lines().nth(1).expect("the block line")).expect("a block file");
    p.display().to_string()
}

fn run(h: &Home, verb: &str, extra: &[&str]) -> Ran {
    let mut a = vec![verb, "--data", h.data_s(), "--now", NOW, "--writer", "t", "--passcode", PIN, "--address", &h.address];
    a.extend_from_slice(extra);
    h.run(&a, |_| {})
}

fn pasted(tag: &str) -> (Home, String, String) {
    let h = seller_home(tag);
    let terms = h.root.join("terms.md").display().to_string();
    let listing = h.root.join("listing.json").display().to_string();
    let b = block(&h);
    let t = run(&h, "seller-terms-build", &["--block", &b, "--out", &terms]);
    assert_eq!(t.code, 0, "the terms are built: {}", t.text);
    let l = run(&h, "seller-product-link", &["--terms", &terms, "--judge-sig", "", "--out", &listing]);
    assert_eq!(l.code, 0, "the listing is built: {}", l.text);
    let read = eravon_link::listing::listing(&std::fs::read(&listing).expect("the listing")).expect("the listing reads");
    let buyer = "0x00000000000000000000000000000000000000c1";
    let r = k1::canon::canonical(&obj(&[
        ("v", text("eravon.receipt/1")),
        ("termsHash", text(&read.terms_hash)),
        ("candidate", Value::Int(0)),
        ("buyerKey", text(buyer)),
        ("buyerPayout", text(buyer)),
        ("openBy", Value::Int(1_758_412_800 + 3_600)),
        ("prev", text(&format!("0x{}", "0".repeat(40)))),
        ("sig", text("")),
    ]))
    .expect("canonical receipt");
    let rp = h.root.join("receipt.json");
    std::fs::write(&rp, r).expect("a receipt file");
    let p = run(&h, "seller-receipt-paste", &["--receipt", rp.to_str().expect("utf-8"), "--id", "o1", "--listing", &listing, "--terms", &terms]);
    assert_eq!(p.code, 0, "the receipt is pasted: {}", p.text);
    let instance = p.get("instance");
    assert!(!instance.is_empty(), "the order names its instance: {}", p.text);
    (h, instance, p.get("caseId"))
}

fn on_stub(h: &Home, seat: &str, s: &Stub) {
    let r = run(h, &format!("{seat}-settings-endpoints"), &["--chain", "1", "--nodes", &s.url]);
    assert_eq!(r.code, 0, "the stub is the home's node: {}", r.text);
}

static ONE: Mutex<()> = Mutex::new(());

fn in_process(h: &Home) {
    // SAFETY: the tests of this file hold ONE for their whole run, so no other thread reads the environment while it is set.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
}

fn kept(h: &Home, change: impl FnOnce(&mut eravon_watch::order::Order)) {
    let mut o = eravon_watch::order::load(h.data_s(), &h.address, "o1").expect("the pasted order");
    change(&mut o);
    eravon_watch::order::save(h.data_s(), "t", 1_758_412_801, &h.address, &o, &[]).expect("the order is kept");
    eravon_store::writer::let_go(h.data_s());
}

fn member<'a>(v: &'a eravon::json::Value, path: &[&str]) -> Option<&'a eravon::json::Value> {
    path.iter().try_fold(v, |at, k| at.member(k))
}

fn says(v: &eravon::json::Value, path: &[&str]) -> String {
    member(v, path).and_then(|x| x.as_str()).unwrap_or("").to_string()
}

#[test]
fn an_order_whose_instance_has_no_code_yet_is_shown_from_its_row_with_the_deploy_in_flight_and_from_the_chain_once_deployed() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (h, instance, _) = pasted("unopened-show");
    in_process(&h);
    let s = stub(&instance);
    on_stub(&h, "seller", &s);
    kept(&h, |o| o.state = eravon_watch::order::State::Ready);
    let listed = run(&h, "seller-order-list", &[]);
    assert_eq!(listed.code, 0, "{}", listed.text);
    let row = match listed.out.member("rows") {
        Some(eravon::json::Value::Arr(r)) => r.first().cloned().expect("the pasted order is listed"),
        _ => panic!("rows: {}", listed.text),
    };
    let show = run(&h, "seller-order-show", &["--instance", &instance]);
    assert_eq!(show.code, 0, "victim: the seller cannot read an order whose deploy has not landed: {}", show.text);
    assert!(!show.text.contains("E_A1_ABI"), "{}", show.text);
    assert_eq!((show.out.member("status"), show.out.member("agreement")), (Some(&eravon::json::Value::Null), Some(&eravon::json::Value::Null)), "{}", show.text);
    for k in ["state", "say"] {
        assert_eq!(says(&show.out, &["order", k]), says(&row, &[k]), "the row's {k} is the list's: {}", show.text);
    }
    assert!(!says(&show.out, &["order", "state"]).is_empty(), "{}", show.text);
    assert_eq!(s.asked_of(&instance), 0, "the instance is not asked for a state it cannot have");
    assert!(show.out.member("pending").is_none(), "nothing in flight yet: {}", show.text);
    let tx = format!("0x{}", "4d".repeat(32));
    kept(&h, |o| o.set_pending(eravon_watch::send::PENDING_DEPLOY, &tx, &eravon_watch::order::Broadcast { nonce: 90, max_fee: "1".into(), priority_fee: "1".into(), gas_limit: 426_587 }));
    let sent = run(&h, "seller-order-show", &["--instance", &instance]);
    assert_eq!(sent.code, 0, "{}", sent.text);
    assert_eq!((says(&sent.out, &["pending", "tx"]), says(&sent.out, &["pending", "what"])), (tx.clone(), "deploy".to_string()), "victim: a seller who cannot see the deploy sent and not yet mined sends it again: {}", sent.text);
    assert_eq!(member(&sent.out, &["pending", "nonce"]).and_then(|v| v.as_int()), Some(90), "{}", sent.text);
    s.deployed.store(true, Ordering::SeqCst);
    s.clear();
    kept(&h, |o| {
        o.clear_pending();
        o.state = eravon_watch::order::State::Deployed;
    });
    let landed = run(&h, "seller-order-show", &["--instance", &instance]);
    assert_eq!(landed.code, 0, "{}", landed.text);
    assert_eq!(says(&landed.out, &["status", "phase"]), "1", "once deployed the state is the chain's: {}", landed.text);
    assert!(matches!(landed.out.member("agreement"), Some(eravon::json::Value::Str(a)) if !a.is_empty()), "{}", landed.text);
    assert!(s.asked_of(&instance) > 0, "the deployed instance is asked");
    assert!(landed.out.member("pending").is_none(), "{}", landed.text);
}

fn scan(h: &Home, seat: &str, instance: &str, case: &str, verbs: &[(&str, Vec<&str>)]) -> Vec<(String, Ran)> {
    verbs
        .iter()
        .map(|(verb, extra)| {
            let mut a: Vec<&str> = vec!["--instance", instance];
            a.extend(extra.iter().map(|x| if *x == "CASE" { case } else { *x }));
            let r = run(h, &format!("{seat}-{verb}"), &a);
            println!("SCAN {seat}-{verb} | {} | {}{}", r.code, r.text.chars().take(300).collect::<String>(), r.err.chars().take(200).collect::<String>());
            (format!("{seat}-{verb}"), r)
        })
        .collect()
}

fn no_abi(all: &[(String, Ran)]) {
    let bad: Vec<String> = all.iter().filter(|(_, r)| r.text.contains("E_A1_ABI") || (r.code != 0 && r.get("reason").is_empty() && !r.err.starts_with("E_"))).map(|(v, r)| format!("{v}: {}", r.text)).collect();
    assert!(bad.is_empty(), "victim: a verb reads the empty answer of an instance without code as a broken word, or refuses without a name: {bad:#?}");
}

fn token_of(all: &[(String, Ran)], verb: &str) -> String {
    all.iter().find(|(v, _)| v == verb).map(|(_, r)| r.get("downToken")).unwrap_or_default()
}

#[test]
fn every_verb_read_by_instance_answers_an_instance_without_code_by_its_row_or_by_name() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let (h, instance, case) = pasted("unopened-scan");
    let s = stub(&instance);
    on_stub(&h, "seller", &s);
    let out = h.root.join("out").display().to_string();
    let token = "0x00000000000000000000000000000000000000a4";
    let expiry_word = format!("0x{:064x}", 2_000_000_000u64);
    let both: Vec<(&str, Vec<&str>)> = vec![
        ("message-lines", vec![]),
        ("message-list", vec![]),
        ("message-read", vec!["--line", "all", "--through", "0"]),
        ("message-send", vec!["--text", "你好"]),
        ("message-mute", vec!["--on", "true"]),
        ("message-receiving", vec!["--on", "false"]),
        ("order-label", vec!["--label", "x"]),
        ("book-add", vec!["--label", "y"]),
        ("export", vec!["--out", &out, "--tab", "dossier"]),
        ("seal", vec!["--out", &out]),
        ("complaint-open", vec![]),
        ("complaint-write", vec!["--text", "x", "--out", &out]),
        ("commit", vec!["--case", "CASE", "--manifest", "CASE"]),
        ("sweep", vec!["--who", "seller", "--token", token]),
        ("advance", vec!["--case", "CASE", "--seat", "0"]),
        ("redraw", vec![]),
    ];
    let mut seller: Vec<(&str, Vec<&str>)> = vec![
        ("order-show", vec![]),
        ("deliver-save", vec!["--out", &out]),
        ("dossier-export", vec!["--out", &out]),
        ("statement-export", vec!["--out", &out]),
        ("pending-void", vec![]),
        ("pending-bump", vec![]),
        ("claim", vec!["--case", "CASE"]),
        ("refund", vec![]),
        ("settle-offer", vec!["--buyer-bps", "5000", "--expiry", "2000000000"]),
        ("settle", vec!["--buyer-bps", "5000", "--expiry", "2000000000", "--expiry-word", &expiry_word, "--sig-buyer", "0x00", "--sig-seller", "0x00"]),
        ("confirm-bysig", vec!["--sig", "0x00"]),
    ];
    seller.extend(both.iter().cloned());
    let mut said = scan(&h, "seller", &instance, &case, &seller);
    let b = Home::new("unopened-buyer");
    on_stub(&b, "buyer", &s);
    let mut buyer: Vec<(&str, Vec<&str>)> = vec![
        ("show", vec![]),
        ("offers", vec![]),
        ("confirm", vec![]),
        ("dispute", vec![]),
    ];
    buyer.extend(both.iter().cloned());
    said.extend(scan(&b, "buyer", &instance, &case, &buyer));
    no_abi(&said);
    for verb in ["seller-redraw", "seller-claim", "buyer-redraw", "buyer-show"] {
        assert_eq!(token_of(&said, verb), "E_A1_CODEHASH", "{verb}: an instance without code is named as one");
    }
    assert_eq!(s.sent(), 0, "nothing is sent");
}
