use std::sync::Mutex;

use eravon_chain::endpoints::Table;
use eravon_chain::seam::{Upto, Url};
use eravon_chain::transport::{Answer, Transport};
use eravon_literals::constants as k7;
use eravon_literals::json::In;

#[derive(Clone)]
struct Tally {
    chain: u64,
    head: u64,
    asked: std::sync::Arc<Mutex<Vec<(String, u64)>>>,
}

impl Tally {
    fn answer_one(&self, _url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        let req = eravon_literals::json::read(body).expect("问是 JSON");
        let method = req.get("method").and_then(In::as_str).unwrap_or_default().to_string();
        let id = match req.get("id") {
            Some(In::Int(n)) => n.to_string(),
            Some(In::Str(s)) => format!("\"{s}\""),
            _ => "1".into(),
        };
        let result = match method.as_str() {
            "eth_chainId" => format!("\"0x{:x}\"", self.chain),
            "eth_blockNumber" => format!("\"0x{:x}\"", self.head),
            "eth_getCode" | "eth_call" => "\"0x\"".into(),
            "eth_getLogs" => {
                let q = &req.get("params").and_then(In::as_arr).expect("params")[0];
                let from = u64::from_str_radix(q.get("fromBlock").and_then(In::as_str).expect("fromBlock").trim_start_matches("0x"), 16).expect("块号");
                let filter = format!("{:?}{:?}", q.get("address"), q.get("topics"));
                self.asked.lock().unwrap().push((filter, from));
                "[]".into()
            }
            _ => "null".into(),
        };
        Ok(Answer { status: 200, location: None, body: format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#).into_bytes() })
    }
}

impl Transport for Tally {
    fn post(&self, url: &Url, body: &[u8]) -> eravon_chain::fault::R<Answer> {
        eravon_chain::ask::each_question(body, |b| self.answer_one(url, b))
    }
}

fn word(b: u8) -> String {
    format!("0x{}", format!("{b:02x}").repeat(20))
}

#[test]
fn every_record_read_starts_at_the_network_floor() {
    for (n, net) in k7::PRESETS.iter().filter(|n| n.kind.trades()).enumerate() {
        let (chain, floor) = (net.chain_id, net.records_first_block);
        assert!(floor > 0, "链 {chain}:记录下界是家族合约的部署块,不是第 0 块");
        assert_eq!(k7::Facts::known(chain).floor, floor);
        let t = Tally { chain, head: floor + 100_000, asked: std::sync::Arc::new(Mutex::new(Vec::new())) };
        let table = Table::new(chain, (1..=2).map(|i| format!("http://127.0.{}.{i}:1", 7 + n)).collect()).expect("端点表");
        let logic = k7::STANDARD_TABLE.logic;
        eravon_scan::records::for_listing(&t, &table, chain, &[7u8; 32]).expect("付款前核的记录集");
        eravon_scan::records::for_record(&t, &table, chain, logic, &word(0xa1)).expect("一把钥的记录集");
        eravon_chain::read::logs_asked(&t, &table, &eravon_chain::read::LogAsk::instance(&word(0xc1), eravon_chain::read::Deployed::Known, 0, Upto::Latest)).expect("实例的日志");
        let _ = eravon_scan::scan::by_keys(&t, &table, logic, eravon_scan::scan::Side::Seller, &[word(0xb1)], 0, Upto::Latest, &[]);
        let mut first: Vec<(String, u64)> = Vec::new();
        for (f, from) in t.asked.lock().unwrap().iter() {
            if !first.iter().any(|(g, _)| g == f) {
                first.push((f.clone(), *from));
            }
        }
        assert!(first.len() > 8, "八种读与订单扫描各问到(换钥簿按根取接任、按钥取声明,各一问):{first:#?}");
        assert!(first.iter().all(|(_, from)| *from == floor && *from > 0), "受害者:日志索引节点不答早于其起点的按事件问的主网用户;链 {chain} 每种读自 {floor} 起、不自第 0 块:{first:#?}");

        t.asked.lock().unwrap().clear();
        let class = eravon_scan::ledger::Emitter::Class(k7::STANDARD_TABLE.proxy_code_hash.to_ascii_lowercase());
        let w = eravon_scan::ledger::Window::to_head(chain, table.facts.floor, t.head, vec![class.clone()], vec![word(0xd1)]);
        let declared = if chain == k7::NETWORK_MAINNET.chain_id { 0 } else { floor };
        assert_eq!((w.from, w.to), (declared, t.head), "链 {chain}:基底声明的起块,主网照法文写 0(GALEED 文书法 §9.2 覆盖),其余照下界");
        assert_eq!(eravon_scan::ledger::Window::to_head(chain, table.facts.floor, 5, vec![class], vec![word(0xd1)]).from, if floor > 5 || declared == 0 { 0 } else { floor }, "链头低于下界即不抬");
        let registry_from = k7::network_of(chain).and_then(|n| n.registries.get().copied()).and_then(|rs| rs.iter().map(|r| r.from_block).min()).expect("这一网的登记簿");
        let ledger_from = floor.max(registry_from);
        let tall = Tally { chain, head: t.head.max(ledger_from + 1_000), asked: t.asked.clone() };
        let w = eravon_scan::ledger::Window { to: tall.head, ..w };
        let ev = eravon_scan::evidence::OnChain { t: &tall, table: &table };
        eravon_scan::ledger::read(&tall, &table, &ev, chain, &word(0xd1), &eravon_scan::ledger::basis_of(&[w]), tall.head).expect("判官账本读得成");
        let asked = t.asked.lock().unwrap().clone();
        assert!(!asked.is_empty() && asked.iter().all(|(_, from)| *from == ledger_from), "链 {chain} 读者自拼的账本窗自记录下界与登记簿起始块里高的那一个 {ledger_from} 起:{asked:#?}");
        assert!(ledger_from >= floor && ledger_from > 0, "链 {chain}:账本窗不早于记录下界");

        use eravon_chain::recall::{self, Recall, Store, Want};
        let mut store = Store::fresh(chain);
        store.head = t.head;
        let rec = Recall::over(std::sync::Arc::new(store.clone()));
        let topic = format!("0x{}", "ab".repeat(32));
        recall::within(&rec, || {
            let _ = eravon_chain::read::logs_asked_whole(&t, &table, &eravon_chain::read::LogAsk { topics: vec![vec![topic.clone()]], ..eravon_chain::read::LogAsk::instance(&word(0xe1), eravon_chain::read::Deployed::Known, 5, Upto::Latest) });
            let _ = eravon_chain::read::logs_asked(&t, &table, &eravon_chain::read::LogAsk::instance(&word(0xe2), eravon_chain::read::Deployed::Known, 0, Upto::Latest));
        });
        let wanted = rec.take_wanted();
        let froms: Vec<u64> = wanted.iter().map(|w| if let Want::Logs(_, f) = w { *f } else { u64::MAX }).collect();
        assert_eq!(froms, vec![5, floor], "链 {chain}:文书的窗照所问,§6.1 的读自下界");
        t.asked.lock().unwrap().clear();
        for w in &wanted {
            store.fetch(&t, &table, w).expect("刷新取得");
        }
        let mut read: Vec<u64> = t.asked.lock().unwrap().iter().map(|(_, f)| *f).collect();
        read.dedup();
        assert_eq!(read, vec![5, floor], "链 {chain}:照所要的起点读(两家各一问)");
        let lo: Vec<u64> = store.tracks.iter().map(|x| x.lo).collect();
        assert_eq!(lo, vec![5, floor], "链 {chain}:记的范围就是读的范围");
    }
}
