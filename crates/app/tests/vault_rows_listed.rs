#![cfg(unix)]

mod common;

use std::io::{Read, Write};
use std::process::Command;
use std::sync::{Arc, Mutex};

use common::{Home, PIN};

const NOW: &str = "1758412900";
const CHAIN: u64 = 11_155_111;
const EXTRA: &str = "0xadadadadadadadadadadadadadadadadadadadad";
const FUND: &str = "0x00000000000000000000000000000000000000f0";
const MULTICALL: &str = "0xca11bde05977b3631167028862be2a173976ca11";
const USDC: &str = "0x1c7d4b196cb0c7b01d743fbc6116a902379c7238";
const WETH: &str = "0xfff9976782d46cc05630d1f6ebab18b2324d6b14";
const BALANCE_OF: &str = "70a08231";
const ROUND: &str = "feaf968c";
const PLACES: &str = "313ce567";

type Answers = Arc<Mutex<Vec<(String, String, Vec<u8>)>>>;

fn word(n: u128) -> Vec<u8> {
    let mut w = vec![0u8; 16];
    w.extend_from_slice(&n.to_be_bytes());
    w
}

fn num(b: &[u8]) -> usize {
    b[24..32].iter().fold(0usize, |a, x| (a << 8) | usize::from(*x))
}

fn answer(book: &Answers, to: &str, data: &[u8]) -> Vec<u8> {
    let sel = data.get(..4).map(eravon::hexfmt::encode).unwrap_or_default();
    let sel = sel.trim_start_matches("0x").to_string();
    book.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(t, s, _)| t == to && *s == sel).map(|(_, _, a)| a.clone()).unwrap_or_else(|| word(0))
}

fn aggregate(book: &Answers, args: &[u8]) -> Vec<u8> {
    let at = num(&args[0..32]);
    let n = num(&args[at..at + 32]);
    let base = at + 32;
    let mut bodies = Vec::new();
    for i in 0..n {
        let e = base + num(&args[base + 32 * i..base + 32 * i + 32]);
        let to = eravon::hexfmt::encode(&args[e + 12..e + 32]).to_ascii_lowercase();
        let b = e + num(&args[e + 64..e + 96]);
        let len = num(&args[b..b + 32]);
        let back = answer(book, &to, &args[b + 32..b + 32 + len]);
        let mut body = [word(1), word(0x40), word(back.len() as u128)].concat();
        body.extend_from_slice(&back);
        body.resize(body.len().div_ceil(32) * 32, 0);
        bodies.push(body);
    }
    let mut out = [word(0x20), word(n as u128)].concat();
    let mut off = 32 * n;
    for b in &bodies {
        out.extend(word(off as u128));
        off += b.len();
    }
    for b in bodies {
        out.extend(b);
    }
    out
}

fn node(book: Answers) -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let book = book.clone();
            std::thread::spawn(move || {
                let mut s = s;
                let mut raw = Vec::new();
                let mut buf = [0u8; 8192];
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
                let req = eravon::json::parse(body.as_bytes()).unwrap_or(eravon::json::Value::Null);
                let method = req.member("method").and_then(|m| m.as_str()).unwrap_or("").to_string();
                let first = match req.member("params") {
                    Some(eravon::json::Value::Arr(p)) => p.first().cloned(),
                    _ => None,
                };
                let id = body.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("1").trim().to_string();
                let result = match method.as_str() {
                    "eth_chainId" => format!("\"0x{CHAIN:x}\""),
                    "eth_blockNumber" => "\"0x40\"".to_string(),
                    "eth_getBlockByNumber" => "{\"baseFeePerGas\":\"0x3b9aca00\",\"number\":\"0x40\",\"timestamp\":\"0x64\"}".to_string(),
                    "eth_feeHistory" => "{\"oldestBlock\":\"0x2d\",\"reward\":[[\"0x5f5e100\"]]}".to_string(),
                    "eth_estimateGas" => "\"0x5208\"".to_string(),
                    "eth_getBalance" | "eth_getTransactionCount" => "\"0x0\"".to_string(),
                    "eth_getLogs" => "[]".to_string(),
                    "eth_call" => {
                        let p = first.unwrap_or(eravon::json::Value::Null);
                        let to = p.member("to").and_then(|t| t.as_str()).unwrap_or_default().to_ascii_lowercase();
                        let data = p.member("data").or_else(|| p.member("input")).and_then(|d| d.as_str()).and_then(eravon::hexfmt::decode).unwrap_or_default();
                        let back = if to == MULTICALL && data.starts_with(&[0x82, 0xad, 0x56, 0xcb]) { aggregate(&book, &data[4..]) } else { answer(&book, &to, &data) };
                        format!("\"{}\"", eravon::hexfmt::encode(&back))
                    }
                    _ => "null".to_string(),
                };
                let out = format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}");
                let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
            });
        }
    });
    url
}

fn seller(tag: &str) -> Home {
    let mut h = Home::bare(tag);
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "the vault is made: {} {}", made.text, made.err);
    h.address = made.get("address").to_ascii_lowercase();
    h
}

fn drive(h: &Home, tag: &str, steps: &str) -> eravon::json::Value {
    let script = h.root.join(format!("{tag}.json"));
    std::fs::write(&script, format!("{{\"steps\":[{steps}]}}")).expect("script");
    let out = Command::new(env!("CARGO_BIN_EXE_eravon-app"))
        .args(["drive", "--data", h.data_s(), "--script", &script.display().to_string(), "--now", NOW, "--passcode", PIN, "--budget-ms", "30000"])
        .env(eravon_os::HOME_VAR, &h.home)
        .output()
        .expect("the binary runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_eq!(out.status.code(), Some(0), "{text}");
    common::answer(text.as_bytes())
}

fn last<'a>(v: &'a eravon::json::Value, k: &str) -> Option<&'a eravon::json::Value> {
    let inner = match v {
        eravon::json::Value::Obj(m) => m.iter().rev().find_map(|(_, x)| last(x, k)),
        eravon::json::Value::Arr(a) => a.iter().rev().find_map(|x| last(x, k)),
        _ => None,
    };
    inner.or_else(|| v.member(k))
}

fn shown(v: &eravon::json::Value) -> String {
    String::from_utf8_lossy(&eravon::json::canon_bytes(v)).into_owned()
}

fn lay(h: &Home, url: &str) -> Vec<String> {
    // SAFETY: this test is the only one in its process; the in-process writes below take the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    eravon_vault::store::change_home(h.data_s(), &h.address, |s| {
        let sepolia = eravon_seal::ground::Chain { nodes: vec![url.to_string()], ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_SEPOLIA) };
        eravon_vault::chains::only(s, sepolia);
    })
    .expect("one chain on a node of this machine");
    let mut g = eravon_vault::store::read_global(h.data_s()).expect("the settings read");
    let mut table = eravon_vault::tokens::factory();
    table.push(eravon_store::settings::TokenRow { chain: CHAIN, address: EXTRA.into(), label: "EXT".into(), decimals: Some(6), source: eravon_vault::tokens::FROM_CHAIN.into() });
    g.tokens = Some(table.clone());
    eravon_vault::store::write_global(h.data_s(), &g).expect("a token added on that chain");
    eravon_payways::ways::save(h.data_s(), "t", 1_758_412_800, &h.address, &eravon_payways::ways::Edit { fund: Some(FUND.into()), ..Default::default() }).expect("an outside vault");
    eravon_store::writer::let_go(h.data_s());
    table.iter().filter(|r| r.chain == CHAIN).map(|r| r.address.to_ascii_lowercase()).collect()
}

fn hold(book: &Answers, balances: &[(&str, u128)]) {
    let fresh = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as u128 - 60;
    let feed = |token: &str| eravon_literals::constants::price_feed(CHAIN, token).map(|f| f.legs[0].address.to_ascii_lowercase()).expect("a feed for that token");
    let round = |usd: u128| [word(1), word(usd * 100_000_000), word(fresh), word(fresh), word(1)].concat();
    let mut b = book.lock().unwrap_or_else(|e| e.into_inner());
    b.clear();
    for (token, usd) in [(USDC, 1u128), (WETH, 2_000)] {
        b.push((feed(token), ROUND.into(), round(usd)));
        b.push((feed(token), PLACES.into(), word(8)));
    }
    for (token, amount) in balances {
        b.push((token.to_ascii_lowercase(), BALANCE_OF.into(), word(*amount)));
    }
}

fn read(h: &Home, tag: &str, setup: Option<&str>) -> (Vec<String>, String) {
    let set = setup.map(|t| format!(r#",{{"do":"wl-vault-setup","chain":"{CHAIN}","token":"{t}","amount":"5"}}"#)).unwrap_or_default();
    let b = drive(h, tag, &format!(r#"{{"do":"page","to":"wallet"}}{set}"#));
    let wallet = last(&b, "wallet").expect("the wallet page answers");
    if setup.is_some() {
        let formed = wallet.member("vaultSet").and_then(|s| s.member("formed")).and_then(|f| f.member("calls")).and_then(|c| c.as_int());
        assert!(formed.is_some_and(|c| c > 0), "victim: a seller setting the allowance for a token held in the vault; the calls are formed: {}", shown(wallet));
    }
    let rows: Vec<String> = match wallet.member("vault").and_then(|v| v.member("rows")) {
        Some(eravon::json::Value::Arr(a)) => a.iter().filter_map(|r| r.member("token").and_then(|t| t.as_str()).map(str::to_ascii_lowercase)).collect(),
        _ => Vec::new(),
    };
    (rows, shown(wallet))
}

#[test]
fn the_vault_table_lists_only_the_tokens_the_vault_holds_the_largest_worth_first() {
    let h = seller("vault-rows");
    let book: Answers = Arc::default();
    let url = node(book.clone());
    let listed = lay(&h, &url);
    let at = |t: &str| listed.iter().position(|x| x == t);
    assert!(at(USDC) < at(WETH) && at(WETH).is_some() && at(EXTRA).is_some(), "the chain lists both priced tokens, the smaller holding first, and the one added: {listed:?}");
    let other = listed.iter().find(|t| ![USDC, WETH, EXTRA].contains(&t.as_str())).cloned().expect("a listed token held at zero");
    hold(&book, &[(USDC, 5_000_000), (WETH, 10_000_000_000_000_000)]);
    let want = vec![WETH.to_string(), USDC.to_string()];
    let mut bad = Vec::new();
    let (rows, said) = read(&h, "none", Some(USDC));
    if rows != want {
        bad.push(format!("victim: a seller opening the wallet with no goods; only the two held tokens, $20 of WETH before $5 of USDC, the listed ones at zero left out: {rows:?}: {said}"));
    }
    let path = h.root.join("draft.json");
    std::fs::write(&path, format!(r#"{{"cands":[],"deliveryNote":"","description":"一件","ladder":[{{"name":"驳回","pct":"0"}},{{"name":"全额","pct":"100"}}],"name":"草稿","price":"1","t1":"7","t2":"3","token":"{other}","v":"eravon.goods.draft/1"}}"#)).expect("a draft");
    let saved = h.run(&["seller-product-save", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--draft-file", path.to_str().expect("utf-8")], |_| {});
    assert_eq!(saved.code, 0, "{} {}", saved.text, saved.err);
    let id = saved.get("id");
    let (rows, said) = read(&h, "draft", Some(WETH));
    if rows != want {
        bad.push(format!("victim: a seller with only a draft; the same two rows: {rows:?}: {said}"));
    }
    {
        let s = eravon_vault::store::open_write(h.data_s(), "t", 1_758_412_900).expect("writable");
        let part = s.part(&h.address, eravon_store::seam::Box_::Products, &id, eravon_goods::goods::PART_DRAFT).expect("the draft part");
        s.put(&h.address, eravon_store::record::Kind::Product, &id, &[("draft".to_string(), "false".to_string()), ("version".to_string(), "1".to_string())], &[(eravon_goods::goods::PART_DRAFT.to_string(), part)], 1_758_412_900).expect("the goods published");
    }
    eravon_store::writer::let_go(h.data_s());
    let goods = eravon_goods::goods::list(h.data_s(), &h.address, "").expect("the goods read");
    assert!(goods.iter().any(|g| g.id == id && !g.draft && g.token.eq_ignore_ascii_case(&other)), "the goods settle in the token held at zero and are published");
    let (rows, said) = read(&h, "published", None);
    if rows != want {
        bad.push(format!("victim: a seller whose published goods settle in a token the vault holds none of; that token has no row: {rows:?}: {said}"));
    }
    hold(&book, &[]);
    let (rows, said) = read(&h, "empty", None);
    if !rows.is_empty() {
        bad.push(format!("victim: a seller whose vault holds nothing; no rows: {rows:?}: {said}"));
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
