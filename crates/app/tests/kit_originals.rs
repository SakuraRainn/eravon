mod common;

use common::{Home, PHRASE, PIN, Ran};
use eravon_standard::{call, sol};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const NOW: &str = "1758412800";
const AT: u64 = 1_758_412_800;
const SALT: [u8; 32] = [0x5a; 32];
const CASE: [u8; 32] = [0xcc; 32];
const OTHER: &str = "0x00000000000000000000000000000000000000c1";
const KIT: &str = "0x16135832984a8a6d2fe03c6f4634ff516df7e58156af5b93cfb6b8cc77ad1159";

fn hex(b: &[u8]) -> String {
    eravon::hexfmt::encode(b)
}

fn instance() -> String {
    let logic = eravon_literals::constants::STANDARD_TABLE.logic;
    eravon_terms::derive::create2(eravon_literals::constants::PUBLIC_DEPLOYER, &SALT, &eravon_terms::derive::keccak(&eravon_terms::derive::initcode(logic))).to_ascii_lowercase()
}

fn word(n: u64) -> String {
    format!("{n:064x}")
}

fn addr(a: &str) -> String {
    format!("{:0>64}", a.trim_start_matches("0x").to_ascii_lowercase())
}

struct Parties {
    seller: String,
    buyer: String,
}

fn view(data: &[u8], p: &Parties) -> String {
    let is = |d: &[u8]| data.get(..4) == d.get(..4);
    if is(&call::view(sol::STATUS).expect("status")) {
        return [word(1), word(1)].into_iter().chain((2..16).map(|_| word(0))).collect();
    }
    if is(&call::view(sol::STAGE).expect("stage")) {
        return [addr(&p.seller), addr(&p.buyer), word(0), word(0), word(0), hex(&SALT)[2..].to_string()].concat();
    }
    if is(&call::seat_of(&CASE, 0).expect("seatOf")) {
        let parties = [&p.buyer, &p.seller, &p.seller, &p.buyer, &p.seller];
        let mut s = vec![word(0x20), addr(OTHER), word(0), word(0), word(0), word(1), word(AT + 1_000_000), word(1), word(0)];
        s.extend((8..15).map(|_| word(0)));
        s.push(word(16 * 32));
        s.push(word(parties.len() as u64));
        s.extend(parties.iter().map(|x| addr(x)));
        return s.concat();
    }
    if is(&call::succession_current(&[0u8; 20]).expect("current")) {
        return hex(data.get(4..36).unwrap_or(&[0; 32]))[2..].to_string();
    }
    (0..8).map(|_| word(0)).collect()
}

fn at(b: &[u8], i: usize) -> usize {
    b.get(i + 24..i + 32).map_or(0, |w| w.iter().fold(0usize, |n, x| (n << 8) | *x as usize))
}

fn many(b: &[u8], p: &Parties) -> Option<String> {
    if b.get(..4)? != [0x82, 0xad, 0x56, 0xcb] {
        return None;
    }
    let b = &b[4..];
    let arr = at(b, 0);
    let n = at(b, arr);
    let base = arr + 32;
    let (mut head, mut tail, mut off) = (word(0x20) + &word(n as u64), String::new(), 32 * n);
    for i in 0..n {
        let t = base + at(b, base + 32 * i);
        let bytes = t + at(b, t + 64);
        let len = at(b, bytes);
        let out = view(b.get(bytes + 32..bytes + 32 + len)?, p);
        let one = [word(1), word(0x40), word((out.len() / 2) as u64), out].concat();
        head.push_str(&word(off as u64));
        off += one.len() / 2;
        tail.push_str(&one);
    }
    Some(head + &tail)
}

struct Chain {
    url: String,
    sent: Arc<Mutex<Vec<Vec<u8>>>>,
    gone_on_send: Arc<Mutex<Option<PathBuf>>>,
}

impl Chain {
    fn sent(&self) -> usize {
        self.sent.lock().unwrap_or_else(|e| e.into_inner()).len()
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

fn chain(p: Parties) -> Chain {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://{}", l.local_addr().expect("addr"));
    let sent: Arc<Mutex<Vec<Vec<u8>>>> = Arc::default();
    let gone_on_send: Arc<Mutex<Option<PathBuf>>> = Arc::default();
    let (raws, p, gone) = (sent.clone(), Arc::new(p), gone_on_send.clone());
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (raws, p, gone) = (raws.clone(), p.clone(), gone.clone());
            std::thread::spawn(move || {
                let mut s = s;
                let Some(body) = body_of(&mut s) else { return };
                let req = eravon::json::parse(body.as_bytes()).unwrap_or(eravon::json::Value::Null);
                let method = req.member("method").and_then(|m| m.as_str()).unwrap_or("").to_string();
                let params: Vec<eravon::json::Value> = req.member("params").and_then(|x| x.as_arr()).cloned().unwrap_or_default();
                let id = body.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("1").trim().to_string();
                let first = params.first().and_then(|x| x.as_str()).unwrap_or_default().to_ascii_lowercase();
                let block = format!("{{\"baseFeePerGas\":\"0x3b9aca00\",\"hash\":\"0x{}\",\"number\":\"0x40\",\"parentHash\":\"0x{}\",\"timestamp\":\"0x{AT:x}\"}}", "ab".repeat(32), "aa".repeat(32));
                let result = match method.as_str() {
                    "eth_chainId" => "\"0x1\"".to_string(),
                    "eth_blockNumber" => "\"0x40\"".to_string(),
                    "eth_getBlockByNumber" | "eth_getBlockByHash" => block,
                    "eth_feeHistory" => "{\"oldestBlock\":\"0x2d\",\"reward\":[[\"0x5f5e100\"]]}".to_string(),
                    "eth_getCode" if first == instance() => format!("\"{}\"", hex(&eravon_terms::derive::runtime(eravon_literals::constants::STANDARD_TABLE.logic))),
                    "eth_getCode" => "\"0x\"".to_string(),
                    "eth_getLogs" => format!(
                        "[{{\"address\":\"{}\",\"blockHash\":\"0x{}\",\"blockNumber\":\"0x30\",\"data\":\"0x{}\",\"logIndex\":\"0x0\",\"removed\":false,\"topics\":[\"{}\",\"{}\",\"0x{}\",\"0x{}\"],\"transactionHash\":\"0x{}\",\"transactionIndex\":\"0x0\"}}]",
                        instance(),
                        "ab".repeat(32),
                        [addr(OTHER), word(1000), word(0)].concat(),
                        hex(&sol::OPENED.topic0()),
                        hex(&CASE),
                        addr(&p.seller),
                        addr(&p.buyer),
                        "11".repeat(32)
                    ),
                    "eth_call" => {
                        let data = params.first().and_then(|x| x.member("data").or_else(|| x.member("input"))).and_then(|v| v.as_str()).and_then(eravon::hexfmt::decode).unwrap_or_default();
                        format!("\"0x{}\"", many(&data, &p).unwrap_or_else(|| view(&data, &p)))
                    }
                    "eth_getBalance" => "\"0xde0b6b3a7640000\"".to_string(),
                    "eth_getTransactionCount" => "\"0x0\"".to_string(),
                    "eth_estimateGas" => "\"0x5208\"".to_string(),
                    "eth_sendRawTransaction" => {
                        let bytes = eravon::hexfmt::decode(&first).unwrap_or_default();
                        let h = hex(&eravon::cryptox::keccak256(&bytes));
                        raws.lock().unwrap_or_else(|e| e.into_inner()).push(bytes);
                        if let Some(at) = gone.lock().unwrap_or_else(|e| e.into_inner()).take() {
                            std::fs::remove_dir_all(at).expect("taken away");
                        }
                        format!("\"{h}\"")
                    }
                    "eth_getTransactionReceipt" => format!("{{\"blockHash\":\"0x{}\",\"blockNumber\":\"0x40\",\"gasUsed\":\"0x5208\",\"logs\":[],\"status\":\"0x1\",\"transactionHash\":\"{first}\",\"transactionIndex\":\"0x0\"}}", "ab".repeat(32)),
                    _ => "null".to_string(),
                };
                let body = format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{result}}}");
                let _ = s.write_all(format!("HTTP/1.1 200 X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes());
            });
        }
    });
    Chain { url, sent, gone_on_send }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for e in std::fs::read_dir(from).expect("the fixture").flatten() {
        let (a, b) = (e.path(), to.join(e.file_name()));
        if a.is_dir() { copy(&a, &b) } else { std::fs::copy(&a, &b).map(|_| ()).expect("copied") }
    }
}

struct Bench {
    h: Home,
    seat: &'static str,
    chain: Chain,
    kit: PathBuf,
    machine: String,
    drop: PathBuf,
}

fn bench(tag: &str, seat: &'static str) -> Bench {
    let mut h = Home::bare(tag);
    let made = h.run(&[&format!("{seat}-vault-init"), "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "the vault is made: {} {}", made.text, made.err);
    h.address = made.get("address");
    let (machine, kit, drop) = (h.root.join("zk"), h.root.join("package"), h.root.join("drop"));
    copy(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../eravon-zikaron/tests/fixtures/zikaron-0.1.4-kit"), &kit);
    std::fs::create_dir_all(machine.join("kits")).expect("the machine folder");
    let row = format!("{{\"form\":\"zikaron.kits-index/1\",\"kits\":[{{\"contents\":[],\"created\":1790000000,\"id\":\"{KIT}\",\"note_md\":\"n\",\"path\":\"{}\",\"root\":\"0x{}\"}}]}}", kit.display().to_string().replace('\\', "\\\\"), "48".repeat(32));
    std::fs::write(machine.join("kits/index.json"), row).expect("the index");
    std::fs::create_dir_all(&drop).expect("the folder");
    std::fs::write(drop.join("a.txt"), b"delivered").expect("the file");
    let me = h.address.clone();
    let p = if seat == "seller" { Parties { seller: me, buyer: OTHER.into() } } else { Parties { seller: OTHER.into(), buyer: me } };
    Bench { chain: chain(p), machine: machine.display().to_string(), h, seat, kit, drop }
}

impl Bench {
    fn run(&self, verb: &str, extra: &[&str]) -> Ran {
        let (v, i, c, z) = (format!("{}-{verb}", self.seat), instance(), hex(&CASE), self.h.root.display().to_string());
        let mut a = vec![
            v.as_str(), "--data", self.h.data_s(), "--now", NOW, "--writer", "t", "--passcode", PIN, "--address", &self.h.address, "--chain", "1", "--endpoint", &self.chain.url,
            "--instance", &i, "--case", &c, "--home", &z, "--send", "true", "--wait", "1",
        ];
        if !extra.contains(&"--machine") {
            a.extend(["--machine", self.machine.as_str()]);
        }
        a.extend_from_slice(extra);
        self.h.run(&a, |_| {})
    }

    fn dir(&self) -> String {
        self.drop.display().to_string()
    }
}

fn state(r: &Ran) -> String {
    r.out.member("outbox").and_then(|o| o.member("state")).and_then(|s| s.as_str()).unwrap_or_default().to_string()
}

fn stands(b: &Bench, r: &Ran, held: &str, sent: usize) {
    assert_eq!(r.code, 0, "{}: {} {}", b.seat, r.text, r.err);
    assert_eq!((r.out.member("ok"), state(r).as_str()), (Some(&eravon::json::Value::Bool(true)), held), "victim: one whose evidence is on chain, told it failed, with no original kept for the judge: {}", r.text);
    assert!(r.out.member("outbox").is_some_and(|o| o.member("refused").is_none()), "{}", r.text);
    assert_eq!(b.chain.sent(), sent, "sent once: {}", r.text);
}

#[test]
fn a_delivery_with_a_record_package_keeps_each_original_from_where_it_was_listed() {
    let b = bench("kit-claim", "seller");
    let r = b.run("claim", &["--manifest-dir", &b.dir(), "--kit", KIT]);
    stands(&b, &r, "held", 1);
}

#[test]
fn a_delivery_of_a_record_package_alone_keeps_its_originals() {
    let b = bench("kit-claim-alone", "seller");
    let r = b.run("claim", &["--kit", KIT]);
    stands(&b, &r, "held", 1);
}

#[test]
fn a_commit_with_a_record_package_keeps_its_originals_for_either_seat() {
    for seat in ["seller", "buyer"] {
        let b = bench(&format!("kit-commit-{seat}"), seat);
        stands(&b, &b.run("commit", &["--manifest-dir", &b.dir(), "--kit", KIT]), "staged", 1);
        stands(&b, &b.run("commit", &["--kit", KIT]), "staged", 2);
    }
}

#[test]
fn without_a_record_package_a_delivery_and_a_commit_go_as_before() {
    let b = bench("no-kit-seller", "seller");
    stands(&b, &b.run("claim", &["--manifest-dir", &b.dir()]), "held", 1);
    stands(&b, &b.run("commit", &["--manifest-dir", &b.dir()]), "staged", 2);
    let r = b.run("claim", &["--note", "no files"]);
    assert_eq!((r.code, r.out.member("outbox")), (0, None), "a delivery of a note alone has nothing to keep: {}", r.text);
    let b = bench("no-kit-buyer", "buyer");
    stands(&b, &b.run("commit", &["--manifest-dir", &b.dir()]), "staged", 1);
}

#[test]
fn a_record_package_that_cannot_be_found_is_refused_by_name_and_nothing_is_sent() {
    for (seat, verb) in [("seller", "claim"), ("seller", "commit"), ("buyer", "commit")] {
        let b = bench(&format!("kit-lost-{seat}-{verb}"), seat);
        let gone = b.h.root.join("nowhere").display().to_string();
        let unlisted = format!("0x{}", "de".repeat(32));
        for (extra, name) in [(vec!["--manifest-dir", &b.dir(), "--kit", &unlisted], "E_ZK_NO_SUCH_KIT"), (vec!["--manifest-dir", &b.dir(), "--kit", KIT, "--machine", &gone], "E_ZK_NOT_CONNECTED")] {
            let r = b.run(verb, &extra);
            println!("LOST {seat}-{verb} {}", r.text);
            assert_eq!((r.code, r.get("downToken").as_str(), b.chain.sent()), (1, name, 0), "victim: one whose evidence goes on chain without the package it names: {}", r.text);
        }
        std::fs::remove_dir_all(&b.kit).expect("the package is taken away");
        let r = b.run(verb, &["--manifest-dir", &b.dir(), "--kit", KIT]);
        assert!(r.code == 1 && !r.get("downToken").is_empty() && b.chain.sent() == 0, "{}", r.text);
    }
}

#[test]
fn originals_taken_away_while_the_send_is_waited_for_are_kept_all_the_same() {
    for (seat, verb, held) in [("seller", "claim", "held"), ("seller", "commit", "staged"), ("buyer", "commit", "staged")] {
        let b = bench(&format!("kit-late-{seat}-{verb}"), seat);
        *b.chain.gone_on_send.lock().unwrap_or_else(|e| e.into_inner()) = Some(b.kit.clone());
        let r = b.run(verb, &["--manifest-dir", &b.dir(), "--kit", KIT]);
        assert!(!b.kit.exists(), "the package went away as the send was made");
        stands(&b, &r, held, 1);
    }
}

#[test]
fn a_commit_whose_original_changed_since_it_was_listed_never_reaches_the_sender() {
    use eravon_cli::shared::{evidence_commit, wire, Flags, Lodge, Via};
    use eravon_store::vault::Seat;
    for (seat, name) in [(Seat::Seller, "seller"), (Seat::Buyer, "buyer")] {
        let b = bench(&format!("kit-changed-{name}"), name);
        if seat == Seat::Seller {
            app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(b.h.data.clone()), user_home: None });
            app::keybox::unlock(PIN).expect("the vault opens in this process");
        }
        let (i, case) = (instance(), hex(&CASE));
        let f = Flags::named(&[("instance", &i), ("case", &case), ("chain", "1"), ("address", &b.h.address), ("endpoint", &b.chain.url)]);
        let mut c = eravon_cli::home::session_ctx(b.h.data_s().to_string(), AT, "t".into(), seat, eravon_vault::session::Session::locked(b.h.data_s()));
        c.settle_chain(Some(1), false, None);
        let w = wire(&f, &c, None).expect("the stub is the wire");
        let listed = || {
            let (items, origins) = eravon_dispute::evidence::items(&b.h.root.display().to_string(), Some(&b.machine), Some(KIT), Some(&b.dir())).expect("listed");
            eravon_dispute::evidence::sheet_for(items, origins, &b.h.address, &i, &case, 1, &w.logic, None).expect("a manifest")
        };
        let asked = |ev: &eravon_dispute::evidence::Evidence| {
            let mut posts = 0;
            let mut send = |_: &eravon_standard::call::Call| {
                posts += 1;
                Err(("E_TEST_STOP".to_string(), String::new()))
            };
            let got = evidence_commit(&c, &f, &w, &Lodge { who: &b.h.address, instance: &i, case_id: CASE, ev, messages: 0 }, Via::Given(&mut send));
            let e = got.err().expect("refused").detail();
            (posts, e)
        };
        let ev = listed();
        let (posts, said) = asked(&ev);
        assert!(posts == 1 && said.contains("E_TEST_STOP"), "{name}: with every original there the sender is asked: {posts} {said}");
        std::fs::write(b.kit.join("files/b.txt"), b"another").expect("changed");
        let (posts, said) = asked(&ev);
        assert!(posts == 0 && said.contains("E_EVIDENCE_CHANGED"), "victim: a {name} whose evidence is on chain while its original can no longer be shown: {posts} {said}");
        let ev = listed();
        std::fs::remove_file(b.drop.join("a.txt")).expect("removed");
        let (posts, said) = asked(&ev);
        assert!(posts == 0 && said.contains("E_EVIDENCE_CHANGED"), "{name}: {posts} {said}");
    }
}
