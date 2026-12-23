use eravon_chain::endpoints::Table;
use eravon_chain::seam::Url;
use eravon_chain::transport::{Answer, Transport};
use eravon_recheck::report::{Item, Name, State};
use std::sync::{Arc, Mutex};

const HEAD: u64 = 26_640_000;
const PAID_AT: u64 = 26_599_000;
const REPOSTED_AT: u64 = 26_600_000;
const BOARD_RUNTIME: &str = "60808060405260043610156011575f80fd5b5f3560e01c6343a860f4146023575f80fd5b3460ed57604036600319011260ed5760243567ffffffffffffffff811160ed573660238201121560ed5780600401359167ffffffffffffffff831160ed576024820191602484369201011160ed575f8184846020943780858101838152039060025afa1560e2575f519180604051926020845281602085015260408401375f604082840101527fca08031897382908b25024f5c37159ed851efd7da524f9c97c2c18aded6a0c50600435926040813394601f80199101168101030190a4005b6040513d5f823e3d90fd5b5f80fd";
const TRANSFER_TOPIC: &str = "0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef";

#[derive(Clone)]
struct Chain {
    repost: String,
    paid: String,
    listing: Vec<u8>,
    key: String,
    hash: String,
    instance: String,
    closed: Option<u64>,
    froms: Arc<Mutex<Vec<String>>>,
}

const STRANGER: &str = "0x7777777777777777777777777777777777777777777777777777777777777777";
const NOTHING: &str = "0x8888888888888888888888888888888888888888888888888888888888888888";

fn hex_of(s: &str) -> u64 {
    u64::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(u64::MAX)
}

fn word(n: u64) -> String {
    format!("{n:064x}")
}

impl Chain {
    fn posted_log(&self) -> String {
        let mut data = word(32) + &word(self.listing.len() as u64);
        let mut body: String = self.listing.iter().map(|b| format!("{b:02x}")).collect();
        while body.len() % 64 != 0 {
            body.push('0');
        }
        data.push_str(&body);
        format!(
            r#"{{"address":"{}","topics":["0xca08031897382908b25024f5c37159ed851efd7da524f9c97c2c18aded6a0c50","0x000000000000000000000000{}","{}","{}"],"data":"0x{data}","blockNumber":"0x{REPOSTED_AT:x}","transactionHash":"{}","transactionIndex":"0x0","blockHash":"0x{}","logIndex":"0x0","removed":false}}"#,
            eravon_literals::constants::BOARD.to_ascii_lowercase(),
            "cd".repeat(20),
            self.key,
            self.hash,
            self.repost,
            "44".repeat(32)
        )
    }

    fn closed_log(&self, at: u64) -> String {
        let ev = eravon_standard::sol::INSTANCE_EVENTS.iter().find(|e| e.name == "Closed").expect("the standard's event");
        let topic: String = ev.topic0().iter().map(|b| format!("{b:02x}")).collect();
        format!(r#"[{{"address":"{}","topics":["0x{topic}"],"data":"0x{}","blockNumber":"0x{at:x}","transactionHash":"0x{}","transactionIndex":"0x0","blockHash":"0x{}","logIndex":"0x0","removed":false}}]"#, self.instance, word(0).repeat(5), "c1".repeat(32), "55".repeat(32))
    }

    fn payment_log(&self) -> String {
        self.transfer_log(PAID_AT, 1_000_000_000, &self.paid)
    }

    fn transfer_log(&self, at: u64, value: u64, tx: &str) -> String {
        format!(
            r#"{{"address":"0x0bd6a91e7c1cd1a2b6540872af19a6a4f3b06792","topics":["{TRANSFER_TOPIC}","0x000000000000000000000000{}","0x000000000000000000000000{}"],"data":"0x{}","blockNumber":"0x{at:x}","transactionHash":"{tx}","transactionIndex":"0x0","blockHash":"0x{}","logIndex":"0x0","removed":false}}"#,
            "a7".repeat(20),
            self.instance.trim_start_matches("0x"),
            word(value),
            "33".repeat(32)
        )
    }
}

impl Transport for Chain {
    fn post(&self, _url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        let b = String::from_utf8_lossy(body).to_string();
        let id = b.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("0").to_string();
        let method = b.split("\"method\":\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("").to_string();
        let before_repost = b.contains(&format!("\"0x{:x}\"", REPOSTED_AT - 1));
        let board = b.to_ascii_lowercase().contains(&eravon_literals::constants::BOARD.to_ascii_lowercase());
        let block = format!(r#"{{"number":"0x{HEAD:x}","timestamp":"0x6a000000","hash":"0x{}","parentHash":"0x{}","baseFeePerGas":"0x1"}}"#, "11".repeat(32), "22".repeat(32));
        let result = match method.as_str() {
            "eth_chainId" => "\"0x1\"".to_string(),
            "eth_blockNumber" => format!("\"0x{HEAD:x}\""),
            "eth_getBlockByNumber" | "eth_getBlockByHash" => block,
            "eth_getCode" if board => format!("\"0x{BOARD_RUNTIME}\""),
            "eth_getCode" if before_repost => "\"0x6080\"".to_string(),
            "eth_getCode" => "\"0x\"".to_string(),
            "eth_call" => format!("\"0x{}\"", "0".repeat(64)),
            "eth_getLogs" if b.contains(TRANSFER_TOPIC) => {
                let from = b.split("\"fromBlock\":\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("").to_string();
                let to = b.split("\"toBlock\":\"").nth(1).and_then(|r| r.split('"').next()).map(hex_of).unwrap_or(u64::MAX);
                self.froms.lock().unwrap().push(from.clone());
                let late = self.closed.map(|c| (c + 1, self.transfer_log(c + 1, 7, STRANGER)));
                let nothing = (PAID_AT + 1, self.transfer_log(PAID_AT + 1, 0, NOTHING));
                let rows: Vec<String> = [(PAID_AT, self.payment_log()), nothing].into_iter().chain(late).filter(|(at, _)| (hex_of(&from)..=to).contains(at)).map(|(_, l)| l).collect();
                format!("[{}]", rows.join(","))
            }
            "eth_getLogs" if b.to_ascii_lowercase().contains(&self.instance) && self.closed.is_some() => self.closed_log(self.closed.unwrap_or_default()),
            "eth_getLogs" => "[]".to_string(),
            "eth_getTransactionReceipt" if b.contains(&self.repost) => format!(r#"{{"status":"0x1","blockNumber":"0x{REPOSTED_AT:x}","logs":[{}]}}"#, self.posted_log()),
            "eth_getTransactionReceipt" => r#"{"status":"0x1","blockNumber":"0x3","logs":[]}"#.to_string(),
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

fn whole_run(keep_payment_row: bool) -> (Vec<Item>, Vec<String>, String) {
    whole_run_of(keep_payment_row, None)
}

fn whole_run_of(keep_payment_row: bool, closed: Option<u64>) -> (Vec<Item>, Vec<String>, String) {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let mut c = case();
    let paid = c.rows.iter().find(|r| r.kind == "fund").map(|r| r.tx.clone()).expect("the fixture has a payment row");
    let repost = format!("0x{}", "ab".repeat(32));
    c.posted.tx = repost.clone();
    if let Some(r) = c.rows.iter_mut().find(|r| r.kind == "post") {
        r.tx = repost.clone();
        r.block = REPOSTED_AT;
    }
    if !keep_payment_row {
        c.rows.retain(|r| r.kind != "fund");
    }
    let froms = Arc::new(Mutex::new(Vec::new()));
    let t = Chain { repost, paid: paid.clone(), listing: c.listing_bytes.clone(), key: c.listing.terms_hash.to_ascii_lowercase(), hash: c.posted.hash.to_ascii_lowercase(), instance: c.instance.to_ascii_lowercase(), closed, froms: froms.clone() };
    let table = Table::new(1, vec!["http://127.0.0.1:1".into()]).expect("a node table");
    let items = eravon_recheck::check::run(&t, &table, &c, &eravon_recheck::check::Opts::default()).expect("the re-check runs to its end");
    let froms = froms.lock().unwrap().clone();
    (items, froms, paid.to_ascii_lowercase())
}

fn item(items: &[Item], n: Name) -> &Item {
    items.iter().find(|i| i.item == n).expect("the item is there")
}

#[test]
fn a_repost_after_the_payment_keeps_the_payment_owed_and_its_row_missing_reads_incomplete() {
    let floor = eravon_recheck::check::deploy_floor(1);
    assert!(floor < PAID_AT, "the mainnet floor lies under the payment");
    let (items, froms, paid) = whole_run(true);
    assert_eq!(item(&items, Name::Posted).state, State::Pass, "the post the dossier names is the repost: {}", item(&items, Name::Posted).read);
    assert!(!froms.is_empty() && froms.iter().all(|f| hex_of(f) == floor), "the Transfer read starts at the deploy floor, never 0 and never the repost's block: {froms:?}");
    let complete = item(&items, Name::Complete);
    assert_eq!(complete.state, State::Pass, "with the payment row kept: {}", complete.read);
    assert!(complete.read.contains(&floor.to_string()), "the item names where the read started: {}", complete.read);

    let (items, _, _) = whole_run(false);
    let complete = item(&items, Name::Complete);
    assert_eq!(complete.state, State::Mismatch, "victim: a buyer or judge whose dossier, exported after a stranger reposted the listing, drops the payment row and the re-check still reads complete: {}", complete.read);
    assert!(complete.read.to_ascii_lowercase().contains(&paid), "the payment is named as owed and missing: {}", complete.read);
}

#[test]
fn what_a_stranger_sends_a_closed_case_is_not_missing_from_its_dossier() {
    let (items, _, paid) = whole_run_of(false, Some(REPOSTED_AT + 50));
    let complete = item(&items, Name::Complete);
    let said = complete.read.to_ascii_lowercase();
    assert!(said.contains(&paid), "the payment is still owed: {said}");
    assert!(!said.contains(STRANGER) && !said.contains(NOTHING), "victim: a party whose dossier of a closed case is told to lack a stranger's transfer: {said}");
    assert!(said.contains(&(REPOSTED_AT + 50).to_string()) && !said.contains("链头"), "it says where the read ended: {said}");
}
