mod common;

use common::{Home, PHRASE, PIN, Ran};
use eravon_goods::goods::relist;
use eravon_goods::next;
use eravon_store::record::Kind;
use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

const NOW: &str = "1758412800";
const LATER: &str = "1758500000";
const FIRST_ENDS: u64 = 1_758_450_000;
const ENDS: u64 = 2_000_000_000;
const JUDGE: &str = "0x00000000000000000000000000000000000000b1";
const THIEF: [u8; 32] = [0x22; 32];
const START: u64 = 0x100;
const BOARD_RUNTIME: &str = "60808060405260043610156011575f80fd5b5f3560e01c6343a860f4146023575f80fd5b3460ed57604036600319011260ed5760243567ffffffffffffffff811160ed573660238201121560ed5780600401359167ffffffffffffffff831160ed576024820191602484369201011160ed575f8184846020943780858101838152039060025afa1560e2575f519180604051926020845281602085015260408401375f604082840101527fca08031897382908b25024f5c37159ed851efd7da524f9c97c2c18aded6a0c50600435926040813394601f80199101168101030190a4005b6040513d5f823e3d90fd5b5f80fd";

#[derive(Clone)]
struct Post {
    tx: String,
    block: u64,
    poster: String,
    key: [u8; 32],
    doc: Vec<u8>,
}

#[derive(Default)]
struct Board {
    posts: Vec<Post>,
    sent: Vec<String>,
    seller: String,
}

fn hex(b: &[u8]) -> String {
    eravon::hexfmt::encode(b)
}

fn log(p: &Post) -> String {
    let mut body: String = hex(&p.doc)[2..].to_string();
    while body.len() % 64 != 0 {
        body.push('0');
    }
    format!(
        "{{\"address\":\"{}\",\"blockHash\":\"0x{:064x}\",\"blockNumber\":\"0x{:x}\",\"data\":\"0x{:064x}{:064x}{body}\",\"logIndex\":\"0x0\",\"removed\":false,\"topics\":[\"{}\",\"0x{:0>64}\",\"{}\",\"{}\"],\"transactionHash\":\"{}\",\"transactionIndex\":\"0x0\"}}",
        eravon_literals::constants::BOARD.to_ascii_lowercase(),
        p.block,
        p.block,
        0x20,
        p.doc.len(),
        hex(&eravon_standard::sol::POSTED.topic0()),
        p.poster.trim_start_matches("0x"),
        hex(&p.key),
        hex(&eravon_galeed::hash::sha256(&p.doc)),
        p.tx,
    )
}

impl Board {
    fn head(&self) -> u64 {
        START + 0x40 + self.posts.iter().map(|p| p.block - START).max().unwrap_or(0) + self.sent.len() as u64
    }

    fn put(&mut self, poster: &str, key: [u8; 32], doc: Vec<u8>) -> String {
        let n = self.sent.len() as u8 + self.posts.len() as u8 + 1;
        let (tx, block) = (format!("0x{}", format!("{n:02x}").repeat(32)), self.head() + 1);
        self.posts.push(Post { tx: tx.clone(), block, poster: poster.into(), key, doc });
        tx
    }

    fn mined(&mut self, raw: &[u8]) -> String {
        let tx = hex(&eravon::cryptox::keccak256(raw));
        let block = self.head() + 1;
        self.sent.push(tx.clone());
        let selector = eravon_standard::call::post(eravon_literals::constants::BOARD, &[0; 32], b"x").expect("a post").data[..4].to_vec();
        if let Some(i) = raw.windows(4).position(|w| w == selector) {
            let d = &raw[i + 4..];
            let len = u64::from_be_bytes(d[88..96].try_into().expect("a length")) as usize;
            self.posts.push(Post { tx: tx.clone(), block, poster: self.seller.clone(), key: d[..32].try_into().expect("a key"), doc: d[96..96 + len].to_vec() });
        }
        tx
    }

    fn logs(&self, asked: &str) -> String {
        let topics: Vec<Vec<String>> = eravon::json::parse(asked.as_bytes())
            .ok()
            .and_then(|r| r.member("params").and_then(|p| p.as_arr()).and_then(|p| p.first()).and_then(|f| f.member("topics")).and_then(|t| t.as_arr()).cloned())
            .unwrap_or_default()
            .iter()
            .map(|t| match t {
                eravon::json::Value::Str(s) => vec![s.clone()],
                eravon::json::Value::Arr(a) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
                _ => Vec::new(),
            })
            .collect();
        let of = |p: &Post| [hex(&eravon_standard::sol::POSTED.topic0()), format!("0x{:0>64}", p.poster.trim_start_matches("0x")), hex(&p.key), hex(&eravon_galeed::hash::sha256(&p.doc))];
        let hit = |p: &&Post| topics.iter().zip(of(p)).all(|(want, got)| want.is_empty() || want.iter().any(|w| w.eq_ignore_ascii_case(&got)));
        format!("[{}]", self.posts.iter().filter(hit).map(log).collect::<Vec<_>>().join(","))
    }
}

fn view(data: &[u8]) -> String {
    let current = eravon_standard::call::succession_current(&[0u8; 20]).expect("current");
    if data.get(..4) == current.get(..4) {
        return hex(data.get(4..36).unwrap_or(&[0; 32]))[2..].to_string();
    }
    "0".repeat(64 * 8)
}

fn at(b: &[u8], i: usize) -> usize {
    b.get(i + 24..i + 32).map_or(0, |w| w.iter().fold(0usize, |n, x| (n << 8) | *x as usize))
}

fn many(b: &[u8]) -> Option<String> {
    if b.get(..4)? != [0x82, 0xad, 0x56, 0xcb] {
        return None;
    }
    let b = &b[4..];
    let arr = at(b, 0);
    let n = at(b, arr);
    let base = arr + 32;
    let (mut head, mut tail, mut off) = (format!("{:064x}{n:064x}", 0x20), String::new(), 32 * n);
    for i in 0..n {
        let t = base + at(b, base + 32 * i);
        let bytes = t + at(b, t + 64);
        let out = view(b.get(bytes + 32..bytes + 32 + at(b, bytes))?);
        let one = format!("{:064x}{:064x}{:064x}{out}", 1, 0x40, out.len() / 2);
        head.push_str(&format!("{off:064x}"));
        off += one.len() / 2;
        tail.push_str(&one);
    }
    Some(head + &tail)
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

fn answer(body: &str, board: &Mutex<Board>) -> String {
    let req = eravon::json::parse(body.as_bytes()).unwrap_or(eravon::json::Value::Null);
    let method = req.member("method").and_then(|m| m.as_str()).unwrap_or("").to_string();
    let params: Vec<eravon::json::Value> = req.member("params").and_then(|x| x.as_arr()).cloned().unwrap_or_default();
    let id = body.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("1").trim().to_string();
    let first = params.first().and_then(|x| x.as_str()).unwrap_or_default().to_ascii_lowercase();
    let mut b = board.lock().unwrap_or_else(|e| e.into_inner());
    let head = b.head();
    let result = match method.as_str() {
        "eth_chainId" => "\"0x1\"".to_string(),
        "eth_blockNumber" => format!("\"0x{head:x}\""),
        "eth_getBlockByNumber" | "eth_getBlockByHash" => format!("{{\"baseFeePerGas\":\"0x3b9aca00\",\"hash\":\"0x{head:064x}\",\"number\":\"0x{head:x}\",\"parentHash\":\"0x{:064x}\",\"timestamp\":\"0x68cf4980\"}}", head - 1),
        "eth_feeHistory" => "{\"oldestBlock\":\"0x2d\",\"reward\":[[\"0x5f5e100\"]]}".to_string(),
        "eth_getCode" if first.eq_ignore_ascii_case(eravon_literals::constants::BOARD) => format!("\"0x{BOARD_RUNTIME}\""),
        "eth_getCode" => "\"0x\"".to_string(),
        "eth_getLogs" => b.logs(body),
        "eth_call" => {
            let data = params.first().and_then(|x| x.member("data").or_else(|| x.member("input"))).and_then(|v| v.as_str()).and_then(eravon::hexfmt::decode).unwrap_or_default();
            format!("\"0x{}\"", many(&data).unwrap_or_else(|| view(&data)))
        }
        "eth_getBalance" => "\"0xde0b6b3a7640000\"".to_string(),
        "eth_getTransactionCount" => format!("\"0x{:x}\"", b.sent.len()),
        "eth_estimateGas" => "\"0x186a0\"".to_string(),
        "eth_sendRawTransaction" => format!("\"{}\"", b.mined(&eravon::hexfmt::decode(&first).unwrap_or_default())),
        "eth_getTransactionReceipt" => {
            let found = b.posts.iter().find(|p| p.tx == first).cloned();
            if found.is_none() && !b.sent.contains(&first) {
                "null".to_string()
            } else {
                let block = found.as_ref().map_or(head, |p| p.block);
                format!("{{\"blockHash\":\"0x{block:064x}\",\"blockNumber\":\"0x{block:x}\",\"contractAddress\":null,\"effectiveGasPrice\":\"0x3b9aca00\",\"gasUsed\":\"0x5208\",\"logs\":[{}],\"status\":\"0x1\",\"transactionHash\":\"{first}\",\"transactionIndex\":\"0x0\"}}", found.as_ref().map(log).unwrap_or_default())
            }
        }
        _ => "null".to_string(),
    };
    format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}")
}

fn chain() -> (String, Arc<Mutex<Board>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    let board: Arc<Mutex<Board>> = Arc::default();
    let held = board.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let board = held.clone();
            std::thread::spawn(move || {
                let mut s = s;
                let Some(body) = body_of(&mut s) else { return };
                let out = answer(&body, &board);
                let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{out}", out.len()).as_bytes());
            });
        }
    });
    (url, board)
}

struct Shop {
    h: Home,
    url: String,
    board: Arc<Mutex<Board>>,
}

struct Signed {
    terms: Vec<u8>,
    terms_hash: String,
    listing: Vec<u8>,
    sigs: Vec<String>,
}

impl Shop {
    fn run(&self, verb: &str, extra: &[&str]) -> Ran {
        let mut a = vec![verb, "--data", self.h.data_s(), "--now", NOW, "--writer", "t", "--passcode", PIN, "--address", &self.h.address];
        a.extend_from_slice(extra);
        self.h.run(&a, |_| {})
    }

    fn on_chain(&self, verb: &str, extra: &[&str]) -> Ran {
        let mut a = vec!["--endpoint", self.url.as_str(), "--log-index", self.url.as_str(), "--send", "true", "--wait", "1"];
        a.extend_from_slice(extra);
        self.run(verb, &a)
    }

    fn version(&self, nonce: u64, payout: &str, expiry: u64, sign: bool) -> Signed {
        let ladder = vec![("\u{9a73}\u{56de}".to_string(), 0), ("\u{5168}\u{989d}\u{9000}\u{6b3e}".to_string(), 10_000)];
        let judges = vec![eravon_goods::resolve::JudgeEl { judge: JUDGE.into(), amanah_hash: format!("0x{}", "11".repeat(32)), quote: "0x0102".into(), source: None }];
        let g = eravon_goods::terms::generate(&eravon_goods::terms::Parts {
            chain_id: 1,
            name: "\u{6d77}\u{62a5}",
            description: "\u{4e00}\u{5f20} A2 \u{6d77}\u{62a5}",
            delivery_note: "PNG \u{4e00}\u{4efd}",
            goods_private: false,
            delivery_private: false,
            seller_key: &self.h.address,
            seller_payout: payout,
            seller_fund: &self.h.address,
            token: "0x00000000000000000000000000000000000000a4",
            amount: "1000",
            t1_secs: 86_400,
            t2_secs: 3_600,
            open_window: 7_200,
            buyer_may_open: false,
            ladder: &ladder,
            judges: &judges,
            guilds: &[],
            nonce,
            expiry,
            series: None,
        });
        let doc = String::from_utf8(g.bytes).expect("utf-8");
        let at = |n: &str| self.h.root.join(format!("{n}-{nonce}")).display().to_string();
        let (block, terms, listing) = (at("block"), at("terms"), at("listing"));
        std::fs::write(&block, doc.lines().nth(1).expect("the block line")).expect("a block file");
        let t = self.run("seller-terms-build", &["--block", &block, "--out", &terms]);
        assert_eq!(t.code, 0, "the terms are built: {}", t.text);
        let bytes = std::fs::read(&terms).expect("the terms");
        let sigs = if sign { eravon_goods::sign::sign_all(&self.signer(), &bytes).expect("signed") } else { vec![String::new()] };
        let l = self.run("seller-product-link", &["--terms", &terms, "--judge-sig", &sigs[0], "--out", &listing]);
        assert_eq!(l.code, 0, "the listing is built: {}", l.text);
        Signed { terms_hash: hex(&eravon_terms::doc::terms_hash(&bytes)), terms: bytes, listing: std::fs::read(&listing).expect("the listing"), sigs }
    }

    fn signer(&self) -> eravon_goods::sign::Signer {
        let mut s = eravon_vault::session::Session::locked(self.h.data_s());
        s.unlock(PIN).expect("the vault opens");
        eravon_goods::sign::Signer::of(Some(&s), &self.h.address)
    }

    fn keep(&self, id: &str, version: u64, v: &Signed, expiry: u64) {
        let fees = format!("{JUDGE}|0x0102|0x00000000000000000000000000000000000000a4|6|1000|1|1|1|");
        app::keybox::unlock(PIN).expect("the vault opens in this process");
        let s = eravon_vault::store::open_write(self.h.data_s(), "t", 1_758_412_800 + version).expect("writable");
        let (me, now, tid) = (&self.h.address, 1_758_412_800 + version, format!("terms-{id}-v{version}"));
        let f = |k: &str, v: &str| (k.to_string(), v.to_string());
        s.put(me, Kind::TermsDocument, &tid, &[f("termsHash", &v.terms_hash)], &[(eravon_goods::goods::PART_TERMS.into(), v.terms.clone())], now).expect("the terms");
        s.put(me, Kind::OfferSignature, &format!("sig-{id}-v{version}"), &[f("c0", &v.sigs[0])], &[], now).expect("the signature");
        s.put(me, Kind::Payload, &eravon_goods::goods::listing_id(id, version), &[f("decimals", "6"), f("expiry", &expiry.to_string()), f("version", &version.to_string())], &[(eravon_goods::goods::PART_LISTING.into(), v.listing.clone())], now).expect("the listing");
        let mut fields = vec![f("title", "p"), f("draft", "false"), f("version", &version.to_string()), f("listed", "true"), f("chainId", "1"), f("termsHash", &v.terms_hash), f("termsId", &tid), f("feesShown", &fees), f("feesSigned", &fees), f("pending", "post")];
        if version > 1 {
            fields.push(f(relist::RELIST, "payout"));
        }
        s.put(me, Kind::Product, id, &fields, &[(eravon_goods::goods::PART_DRAFT.into(), eravon_goods::draft::Draft::default().seal())], now).expect("the product");
        drop(s);
        eravon_store::writer::let_go(self.h.data_s());
    }

    fn next_posts(&self) -> Vec<Post> {
        let k = next::key(&self.h.address);
        self.board.lock().unwrap().posts.iter().filter(|p| p.key == k).cloned().collect()
    }
}

fn shop() -> Shop {
    let mut h = Home::bare("successor-seller");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address").to_ascii_lowercase();
    let (url, board) = chain();
    board.lock().unwrap().seller = h.address.clone();
    // SAFETY: this file has one test, so no other thread reads the environment while it is set.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    Shop { h, url, board }
}

fn opened(buyer: &Home, s: &Shop, link: &str) -> Ran {
    buyer.run(&["buyer-open", "--data", buyer.data_s(), "--writer", "t", "--now", LATER, "--passcode", PIN, "--chain", "1", "--endpoint", &s.url, "--log-index", &s.url, "--link", link], |_| {})
}

fn led_to(r: &Ran) -> String {
    r.out.member("followed").and_then(|f| f.member("to")).and_then(|t| t.member("termsHash")).and_then(|x| x.as_str()).unwrap_or_default().to_string()
}

#[test]
fn a_link_to_a_version_that_ended_leads_to_the_one_the_seller_published_after_it_by_the_record_sent_to_the_board_and_read_back_from_it() {
    let s = shop();
    let me = s.h.address.clone();
    let (v1, v2) = (s.version(1, &me, FIRST_ENDS, true), s.version(2, "0x00000000000000000000000000000000000000d4", ENDS, true));
    s.keep("p1", 1, &v1, FIRST_ENDS);
    let post = s.on_chain("seller-product-post", &["--id", "p1"]);
    assert_eq!(post.code, 0, "the first version goes on the board: {} {}", post.text, post.err);
    let old = post.get("link");
    assert!(!old.is_empty(), "{}", post.text);
    s.keep("p1", 2, &v2, ENDS);
    let up = s.on_chain("seller-product-refresh", &[]);
    let sent = s.next_posts();
    assert_eq!(sent.len(), 1, "the update sends one successor record: {} {}", up.text, up.err);
    let record = next::read(&sent[0].doc).expect("the record on the board reads");
    assert!(record.signed_by(&me) && record.rows.len() == 1 && record.rows[0].from.eq_ignore_ascii_case(&v1.terms_hash) && record.rows[0].to.eq_ignore_ascii_case(&v2.terms_hash), "{record:?}");

    let buyer = Home::new("successor-buyer");
    let r = opened(&buyer, &s, &old);
    assert_eq!((r.code, led_to(&r)), (0, v2.terms_hash.clone()), "victim: a buyer holding the link of a version that ended, left at a dead page: {} {}", r.text, r.err);

    let forged = s.version(9, "0x00000000000000000000000000000000000000ee", ENDS, false);
    {
        let mut b = s.board.lock().unwrap();
        let tx = b.put(JUDGE, eravon_terms::doc::terms_hash(&forged.terms), forged.listing.clone());
        let row = next::Row { from: v1.terms_hash.clone(), to: forged.terms_hash.clone(), nonce: 9, tx, hash: hex(&eravon_galeed::hash::sha256(&forged.listing)) };
        let doc = next::doc(1, eravon_literals::constants::BOARD, &[row], |d| Ok(eravon_terms::sig::sign_secp256k1(&THIEF, d).expect("signs").0)).expect("a record");
        b.put(&me, next::key(&me), doc);
    }
    let r = opened(&buyer, &s, &old);
    assert_eq!(led_to(&r), v2.terms_hash, "victim: a buyer led to a listing the seller never published, by a record poured into the seller's topic: {}", r.text);

    let v3 = s.version(3, "0x00000000000000000000000000000000000000d5", ENDS, true);
    {
        let mut b = s.board.lock().unwrap();
        let tx = b.put(&me, eravon_terms::doc::terms_hash(&v3.terms), v3.listing.clone());
        let row = next::Row { from: v1.terms_hash.clone(), to: v3.terms_hash.clone(), nonce: 3, tx, hash: hex(&eravon_galeed::hash::sha256(&v3.listing)) };
        let signer = s.signer();
        let (_, doc) = relist::next_call(1, &me, &[row], |d| eravon_goods::sign::sign_next(&signer, d)).expect("the seller's own record");
        b.put(&me, next::key(&me), doc);
    }
    let r = opened(&buyer, &s, &old);
    assert_eq!(led_to(&r), v3.terms_hash, "the seller's later record leads on: {}", r.text);
    s.board.lock().unwrap().put(JUDGE, next::key(&me), sent[0].doc.clone());
    let r = opened(&buyer, &s, &old);
    assert_eq!(led_to(&r), v3.terms_hash, "victim: a buyer led back to an older version by someone posting the seller's older record again: {}", r.text);
}
