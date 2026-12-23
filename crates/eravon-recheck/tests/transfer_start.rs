use eravon_chain::endpoints::Table;
use eravon_chain::seam::Url;
use eravon_chain::transport::{Answer, Transport};
use std::sync::{Arc, Mutex};

const HEAD: u64 = 26_640_000;
const POSTED_AT: u64 = 26_600_000;
const PAID_AT: u64 = 26_599_000;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Before {
    Empty,
    Code,
    Funded,
    Unread,
}

#[derive(Clone)]
struct Chain {
    before: Before,
    paid_tx: String,
    more: Vec<(u64, u64, String)>,
    froms: Arc<Mutex<Vec<String>>>,
    tos: Arc<Mutex<Vec<u64>>>,
}

fn row(block: u64, value: u64, tx: &str) -> String {
    format!(
        r#"{{"address":"0x0bd6a91e7c1cd1a2b6540872af19a6a4f3b06792","topics":["0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef","0x000000000000000000000000{}","0x000000000000000000000000622b076b538fe6532d966c47a744c05f4a6d0cf3"],"data":"0x{value:064x}","blockNumber":"0x{block:x}","transactionHash":"{tx}","transactionIndex":"0x0","blockHash":"0x{}","logIndex":"0x0","removed":false}}"#,
        "a7".repeat(20),
        "33".repeat(32)
    )
}

fn hex_of(s: &str) -> u64 {
    u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(u64::MAX)
}

impl Transport for Chain {
    fn post(&self, _url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        let b = String::from_utf8_lossy(body).to_string();
        let id = b.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("0").to_string();
        let method = b.split("\"method\":\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("").to_string();
        let refuse = || Ok(Answer { status: 200, location: None, body: format!(r#"{{"id":{id},"jsonrpc":"2.0","error":{{"code":-32000,"message":"missing trie node"}}}}"#).into_bytes() });
        let at_before = b.contains(&format!("\"0x{:x}\"", POSTED_AT - 1));
        let result = match method.as_str() {
            "eth_chainId" => "\"0x1\"".to_string(),
            "eth_blockNumber" => format!("\"0x{HEAD:x}\""),
            "eth_getBlockByNumber" => format!(r#"{{"number":"0x{HEAD:x}","timestamp":"0x6a000000","hash":"0x{}","parentHash":"0x{}","baseFeePerGas":"0x1"}}"#, "11".repeat(32), "22".repeat(32)),
            "eth_getCode" | "eth_call" if at_before && self.before == Before::Unread => return refuse(),
            "eth_getCode" if at_before && self.before == Before::Code => "\"0x6080\"".to_string(),
            "eth_getCode" => "\"0x\"".to_string(),
            "eth_call" if at_before && self.before == Before::Funded => format!("\"0x{:064x}\"", 1_000_000_000u64),
            "eth_call" => format!("\"0x{}\"", "0".repeat(64)),
            "eth_getLogs" => {
                let from = b.split("\"fromBlock\":\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("").to_string();
                let to = b.split("\"toBlock\":\"").nth(1).and_then(|r| r.split('"').next()).map(hex_of).unwrap_or(u64::MAX);
                self.froms.lock().unwrap().push(from.clone());
                self.tos.lock().unwrap().push(to);
                let paid = [(PAID_AT, 1_000_000_000, self.paid_tx.clone())];
                let rows: Vec<String> = paid.iter().chain(&self.more).filter(|(at, _, _)| (hex_of(&from)..=to).contains(at)).map(|(at, v, tx)| row(*at, *v, tx)).collect();
                format!("[{}]", rows.join(","))
            }
            _ => "null".to_string(),
        };
        Ok(Answer { status: 200, location: None, body: format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#).into_bytes() })
    }
}

fn case() -> eravon_recheck::dossier::Case {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/dossier-corpus/dossiers/d002_ok_open");
    match eravon_recheck::dossier::open(&dir).expect("the fixture reads") {
        eravon_recheck::dossier::Opened::Whole(c) => *c,
        eravon_recheck::dossier::Opened::Refused(_) => panic!("the fixture is a whole dossier"),
    }
}

struct Read {
    start: eravon_recheck::check::Start,
    txs: Result<Vec<String>, String>,
    froms: Vec<String>,
    tos: Vec<u64>,
}

fn read(before: Before, post: Option<u64>) -> Read {
    read_with(before, post, None, Vec::new())
}

fn read_with(before: Before, post: Option<u64>, closed: Option<u64>, more: Vec<(u64, u64, String)>) -> Read {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let froms = Arc::new(Mutex::new(Vec::new()));
    let tos = Arc::new(Mutex::new(Vec::new()));
    let t = Chain { before, paid_tx: format!("0x{}", "9a".repeat(32)), more, froms: froms.clone(), tos: tos.clone() };
    let table = Table::new(1, vec!["http://127.0.0.1:1".into()]).expect("a node table");
    let c = case();
    let (start, got) = eravon_recheck::check::transfers(&t, &table, &c, post, closed).expect("the read starts");
    let froms = froms.lock().unwrap().clone();
    let tos = tos.lock().unwrap().clone();
    Read { start, txs: got.map_err(|e| e.detail()), froms, tos }
}

fn floor() -> u64 {
    eravon_recheck::check::deploy_floor(1)
}

fn never_from_zero(r: &Read) {
    assert!(!r.froms.is_empty(), "the Transfer read was asked");
    assert!(r.froms.iter().all(|f| hex_of(f) != 0), "victim: a node asked for logs from block 0 refuses or pages a whole chain: {:?}", r.froms);
}

#[test]
fn an_empty_instance_the_block_before_the_post_reads_transfers_from_the_post() {
    let r = read(Before::Empty, Some(POSTED_AT));
    never_from_zero(&r);
    assert_eq!(r.start.block, POSTED_AT, "{}", r.start.said);
    assert!(r.froms.iter().all(|f| hex_of(f) >= POSTED_AT), "victim: one reading a mainnet dossier whose read spans the chain's age: {:?}", r.froms);
    assert!(r.start.said.contains(&(POSTED_AT - 1).to_string()), "the item names the block that proved it: {}", r.start.said);
}

#[test]
fn a_post_after_money_arrived_reads_from_the_deploy_floor_and_keeps_the_payment() {
    for before in [Before::Code, Before::Funded] {
        let r = read(before, Some(POSTED_AT));
        never_from_zero(&r);
        assert_eq!(r.start.block, floor(), "neither 0 nor the repost's block: {}", r.start.said);
        assert!(floor() < PAID_AT && floor() > 1, "the mainnet floor is the product's first deployment");
        let txs = r.txs.expect("the read is answered");
        assert!(txs.contains(&format!("0x{}", "9a".repeat(32))), "victim: a buyer whose dossier, exported after a stranger reposted the listing, drops the payment row and still reads complete");
    }
}

#[test]
fn an_unread_block_before_the_post_reads_from_the_deploy_floor() {
    let r = read(Before::Unread, Some(POSTED_AT));
    never_from_zero(&r);
    assert_eq!(r.start.block, floor(), "{}", r.start.said);
    assert!(r.start.said.contains("未读成"), "{}", r.start.said);
}

#[test]
fn no_post_read_starts_at_the_deploy_floor() {
    let r = read(Before::Empty, None);
    never_from_zero(&r);
    assert_eq!(r.start.block, floor());
}

#[test]
fn a_transfer_of_nothing_and_one_after_the_case_closed_are_no_rows_owed() {
    let tx = |b: &str| format!("0x{}", b.repeat(32));
    let closed = PAID_AT + 100;
    let more = || vec![(PAID_AT + 1, 0, tx("01")), (closed, 5, tx("02")), (closed + 1, 5, tx("03")), (closed + 1, 0, tx("04"))];
    let r = read_with(Before::Funded, Some(POSTED_AT), Some(closed), more());
    assert_eq!(r.txs.expect("read"), vec![tx("9a"), tx("02")], "victim: a party whose dossier of a closed case reads incomplete once a stranger sends its instance nothing, or anything");
    assert!(!r.tos.is_empty() && r.tos.iter().all(|t| *t <= closed), "nothing past the closing block is asked for: {:?}", r.tos);
    let r = read_with(Before::Funded, Some(POSTED_AT), None, more());
    assert_eq!(r.txs.expect("read"), vec![tx("9a"), tx("02"), tx("03")], "a case still open owes every payment up to the head, a stranger's too");
}
