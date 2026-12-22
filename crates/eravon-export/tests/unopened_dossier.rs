use eravon_chain::endpoints::Table;
use eravon_chain::seam::Url;
use eravon_chain::transport::{Answer, Transport};
use std::sync::{Arc, Mutex};

const HEAD: u64 = 26_640_000;
const POSTED_AT: u64 = 26_600_000;
const BOARD_RUNTIME: &str = "60808060405260043610156011575f80fd5b5f3560e01c6343a860f4146023575f80fd5b3460ed57604036600319011260ed5760243567ffffffffffffffff811160ed573660238201121560ed5780600401359167ffffffffffffffff831160ed576024820191602484369201011160ed575f8184846020943780858101838152039060025afa1560e2575f519180604051926020845281602085015260408401375f604082840101527fca08031897382908b25024f5c37159ed851efd7da524f9c97c2c18aded6a0c50600435926040813394601f80199101168101030190a4005b6040513d5f823e3d90fd5b5f80fd";

#[derive(Clone)]
struct Chain {
    post: String,
    log: String,
    asked: Arc<Mutex<Vec<(String, String)>>>,
}

fn hex(b: &[u8]) -> String {
    eravon_galeed::hash::hex_encode(b)
}

impl Transport for Chain {
    fn post(&self, _url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        let b = String::from_utf8_lossy(body).to_string();
        let id = b.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("0").to_string();
        let method = b.split("\"method\":\"").nth(1).and_then(|r| r.split('"').next()).unwrap_or("").to_string();
        let low = b.to_ascii_lowercase();
        self.asked.lock().unwrap().push((method.clone(), low.split("\"params\":").nth(1).unwrap_or_default().to_string()));
        let result = match method.as_str() {
            "eth_chainId" => "\"0x1\"".to_string(),
            "eth_blockNumber" => format!("\"0x{HEAD:x}\""),
            "eth_getBlockByNumber" | "eth_getBlockByHash" => format!(r#"{{"number":"0x{HEAD:x}","timestamp":"0x6a000000","hash":"0x{}","parentHash":"0x{}","baseFeePerGas":"0x1"}}"#, "11".repeat(32), "22".repeat(32)),
            "eth_getCode" if low.contains(&eravon_literals::constants::BOARD.to_ascii_lowercase()) => format!("\"0x{BOARD_RUNTIME}\""),
            "eth_getCode" => "\"0x\"".to_string(),
            "eth_call" => format!("\"0x{}\"", "0".repeat(64)),
            "eth_getLogs" => "[]".to_string(),
            "eth_getTransactionReceipt" if low.contains(&self.post) => format!(r#"{{"status":"0x1","blockNumber":"0x{POSTED_AT:x}","logs":[{}]}}"#, self.log),
            _ => "null".to_string(),
        };
        Ok(Answer { status: 200, location: None, body: format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#).into_bytes() })
    }
}

#[test]
fn a_dossier_of_an_order_signed_and_not_opened_is_exported_without_asking_its_logs() {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/dossier-corpus/dossiers/d002_ok_open");
    let (listing, receipt) = (std::fs::read(dir.join("listing.json")).expect("a listing"), std::fs::read(dir.join("receipt.json")).expect("a receipt"));
    let l = eravon_link::listing::listing(&listing).expect("it reads");
    let (post, hash) = (format!("0x{}", "ab".repeat(32)), hex(&eravon_galeed::hash::sha256(&listing)));
    let mut body = hex(&listing)[2..].to_string();
    while body.len() % 64 != 0 {
        body.push('0');
    }
    let log = format!(
        r#"{{"address":"{}","topics":["{}","0x{}{}","{}","{hash}"],"data":"0x{:064x}{:064x}{body}","blockNumber":"0x{POSTED_AT:x}","blockHash":"0x{}","transactionHash":"{post}","transactionIndex":"0x0","logIndex":"0x0","removed":false}}"#,
        eravon_literals::constants::BOARD.to_ascii_lowercase(),
        hex(&eravon_standard::sol::POSTED.topic0()),
        "0".repeat(24),
        "cd".repeat(20),
        l.terms_hash.to_ascii_lowercase(),
        0x20,
        listing.len(),
        "44".repeat(32)
    );
    let t = Chain { post: post.clone(), log, asked: Arc::default() };
    let table = Table::new(1, vec!["http://127.0.0.1:1".into()]).expect("a node table");
    let _a = eravon_chain::action::open(None);
    let docs = eravon_export::docs::Docs { posted: Some((post, hash)), listing, receipt: Some(receipt), at: None, attachments: Vec::new() };
    let made = eravon_export::assemble::assemble(&t, &table, &docs, &Default::default()).expect("assembled");
    let dest = std::env::temp_dir().join(format!("eravon-unopened-dossier-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dest);
    std::fs::create_dir_all(&dest).expect("a folder");
    let done = eravon_export::export::export(&t, &table, &made, &dest.display().to_string(), "d", &eravon_export::export::opts_for(&[])).expect("exported");
    assert!(done.report.is_ok(), "{:?}", done.report.err());
    let asked = t.asked.lock().unwrap().clone();
    let about = |m: &str| asked.iter().filter(|(x, p)| x == m && p.contains(&format!("\"{}\"", made.instance))).map(|(_, p)| p.clone()).collect::<Vec<_>>();
    assert!(asked.iter().any(|(m, _)| m == "eth_getLogs"), "the other logs of the dossier are asked");
    assert_eq!(about("eth_getLogs"), Vec::<String>::new(), "victim: a buyer exporting an order signed and not opened yet, waiting while public nodes are read from the chain's first block");
    let codes = about("eth_getCode");
    let at_head = codes.iter().filter(|p| p.contains(&format!("\"0x{HEAD:x}\""))).count();
    assert_eq!(at_head, 1, "its code is asked once: {codes:?}");
    let _ = std::fs::remove_dir_all(&dest);
}
