use eravon_cli::shared::Wire;
use eravon_literals::json::{In, Out};
use eravon_standard as a1;
use eravon_store::record::Kind as K;
use eravon_terms::u256::U256;

use crate::fault::{Fault, R};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pay,
    Open,
    Fee,
    Approve,
    Dispute,
    Confirm,
    Commit,
    Advance,
    Settle,
    Expire,
    Sweep,
    Send,
    Cancel,
    Deposit,
    Wrap,
    Unwrap,
    Swap,
    Revoke,
    Gasless,
    Withdraw,
    Prove,
    Finalize,
}

impl Kind {
    pub const ALL: [Kind; 22] = [
        Kind::Pay,
        Kind::Open,
        Kind::Fee,
        Kind::Approve,
        Kind::Dispute,
        Kind::Confirm,
        Kind::Commit,
        Kind::Advance,
        Kind::Settle,
        Kind::Expire,
        Kind::Sweep,
        Kind::Send,
        Kind::Cancel,
        Kind::Deposit,
        Kind::Wrap,
        Kind::Unwrap,
        Kind::Swap,
        Kind::Revoke,
        Kind::Gasless,
        Kind::Withdraw,
        Kind::Prove,
        Kind::Finalize,
    ];

    pub const fn word(self) -> &'static str {
        match self {
            Kind::Pay => "pay",
            Kind::Open => "open",
            Kind::Fee => "fee",
            Kind::Approve => "approve",
            Kind::Dispute => "dispute",
            Kind::Confirm => "confirm",
            Kind::Commit => "commit",
            Kind::Advance => "advance",
            Kind::Settle => "settle",
            Kind::Expire => "expire",
            Kind::Sweep => "sweep",
            Kind::Send => "send",
            Kind::Cancel => "cancel",
            Kind::Deposit => "deposit",
            Kind::Wrap => "wrap",
            Kind::Unwrap => "unwrap",
            Kind::Swap => "swap",
            Kind::Revoke => "revoke",
            Kind::Gasless => "gasless",
            Kind::Withdraw => "withdraw",
            Kind::Prove => "prove",
            Kind::Finalize => "finalize",
        }
    }

    pub fn of(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.word() == s)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub kind: Kind,
    pub order: String,
    pub token: String,
    pub amount: String,
}

impl Tag {
    pub fn of(kind: Kind, order: &str) -> Tag {
        Tag { kind, order: order.to_ascii_lowercase(), token: String::new(), amount: String::new() }
    }

    pub fn moving(kind: Kind, order: &str, token: &str, amount: &str) -> Tag {
        Tag { kind, order: order.to_ascii_lowercase(), token: token.to_ascii_lowercase(), amount: amount.to_string() }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Keep<'a> {
    pub data: &'a str,
    pub writer: &'a str,
    pub owner: &'a str,
}

pub use eravon_cli::deskops::receipts::{fee_total, Tx};
use eravon_cli::deskops::receipts::CHAIN_ID;

pub fn record_id(hash: &str) -> String {
    let h: String = hash.trim_start_matches("0x").to_ascii_lowercase().chars().filter(|c| c.is_ascii_hexdigit()).take(60).collect();
    format!("tx-{h}")
}

pub fn post(
    k: &Keep<'_>,
    w: &Wire,
    from: &str,
    key_of: &dyn Fn() -> eravon_cli::fault::R<[u8; 32]>,
    o: &eravon_cli::send::Opts,
    call: &a1::call::Call,
    value: &str,
    tag: &Tag,
) -> R<String> {
    crate::mark::mark(crate::mark::FEATURE);
    eravon_store::mirror::need_writable(k.data)?;
    let d = eravon_cli::send::deliver_key(key_of, o, w, from, call, value)?;
    let kept = keep(k, w, from, &call.to, &d.tx_hash, tag);
    match (d.outcome(), kept) {
        (Ok(tx), Ok(())) => Ok(tx),
        (Ok(tx), Err(e)) => Err(Fault::new("E_P7_KEEP", format!("{tx} 已上链,本机交易回执没记下:{}:{}", e.token, e.detail))),
        (Err((n, why)), _) => Err(Fault::new(n, why)),
    }
}

struct Facts {
    block: u64,
    status: u64,
    gas_used: u64,
    price: U256,
    at: u64,
    index: Option<u64>,
    l1_fee: Option<U256>,
}

static OP_FAMILY: std::sync::Mutex<Vec<(u64, bool)>> = std::sync::Mutex::new(Vec::new());

pub fn op_family_known(chain: u64) -> Option<bool> {
    OP_FAMILY.lock().ok()?.iter().find(|(c, _)| *c == chain).map(|(_, b)| *b)
}

pub fn op_family(w: &Wire) -> Option<bool> {
    if let Some(b) = op_family_known(w.chain_id) {
        return Some(b);
    }
    let at = a1::order::hex_of(&eravon_chain::send::DATA_FEE_ORACLE);
    let b = a1::chain::has_code(&w.t, &w.table, &at).ok()?;
    if let Ok(mut g) = OP_FAMILY.lock() {
        g.push((w.chain_id, b));
    }
    Some(b)
}

pub const PARTIAL_SECS: u64 = 86_400;

fn facts(w: &Wire, hash: &str) -> R<Option<Facts>> {
    use eravon_chain::seam;
    let r = eravon_chain::read::read_agreed(&w.t, &w.table, seam::M_GET_RECEIPT, vec![Out::S(hash.to_string())])?;
    if matches!(r.value, In::Null) {
        return Ok(None);
    }
    let q = |v: &In, k: &str| v.get(k).and_then(|x| x.as_str()).and_then(|x| seam::read_quantity(x).ok());
    let shape = || Fault::new("E_P7_RECEIPT", format!("交易 {hash} 的回执缺栏位"));
    let block = q(&r.value, "blockNumber").ok_or_else(shape)?;
    eravon_cli::send::landed(w, block);
    let status = q(&r.value, "status").ok_or_else(shape)?;
    let gas_used = q(&r.value, "gasUsed").ok_or_else(shape)?;
    let price = r.value.get("effectiveGasPrice").and_then(|x| x.as_str()).and_then(|x| seam::read_big_decimal(x).ok()).and_then(|d| U256::from_dec(&d)).ok_or_else(shape)?;
    let hash_at = r.value.get("blockHash").and_then(|x| x.as_str()).map(str::to_string);
    let at = eravon_scan::scan::block_stamp_at(&w.t, &w.table, block, hash_at.as_deref()).map_err(|e| Fault::new(&e.name(), e.detail()))?;
    let l1_fee = r.value.get("l1Fee").and_then(|x| x.as_str()).and_then(|x| seam::read_big_decimal(x).ok()).and_then(|d| U256::from_dec(&d));
    Ok(Some(Facts { block, status, gas_used, price, at, index: q(&r.value, "transactionIndex"), l1_fee }))
}

fn ahead_facts(w: &Wire, hashes: &[String]) {
    use eravon_chain::seam;
    if !eravon_chain::read::holds_ahead(&w.table) {
        return;
    }
    eravon_chain::read::ahead_receipts(&w.t, &w.table, hashes);
    let blocks: Vec<u64> = hashes
        .iter()
        .filter_map(|h| eravon_chain::read::read_agreed(&w.t, &w.table, seam::M_GET_RECEIPT, vec![Out::S(h.to_string())]).ok())
        .filter_map(|r| r.value.get("blockNumber").and_then(|x| x.as_str()).and_then(|x| seam::read_quantity(x).ok()))
        .collect();
    eravon_scan::scan::ahead_stamps(&w.t, &w.table, &blocks);
}

fn fee_of(gas_used: u64, price: &U256, l1_fee: Option<&U256>) -> String {
    let w = price.mul_wide(&U256::from_u64(gas_used));
    let exec = U256([w.0[0], w.0[1], w.0[2], w.0[3]]);
    l1_fee.map_or(exec, |l1| exec.overflowing_add(l1).0).to_dec()
}

pub(crate) fn keep(k: &Keep<'_>, w: &Wire, from: &str, to: &str, hash: &str, tag: &Tag) -> R<()> {
    write(k, w, from, to, hash, &tag.kind.word().to_string(), &tag.order, &tag.token, &tag.amount)
}


#[allow(clippy::too_many_arguments)]
fn write(k: &Keep<'_>, w: &Wire, from: &str, to: &str, hash: &str, kind: &str, order: &str, token: &str, amount: &str) -> R<()> {
    let f = facts(w, hash).ok().flatten();
    let now = match &f {
        Some(x) => x.at,
        None => eravon_chain::clock::now(&w.t, &w.table)?.0.timestamp,
    };
    let s = |x: &str| x.to_string();
    let mut fields = vec![
        (s("amount"), s(amount)),
        (s(CHAIN_ID), w.chain_id.to_string()),
        (s("from"), from.to_ascii_lowercase()),
        (s("hash"), hash.to_ascii_lowercase()),
        (s("kind"), s(kind)),
        (s("order"), order.to_ascii_lowercase()),
        (s("to"), to.to_ascii_lowercase()),
        (s("token"), token.to_ascii_lowercase()),
    ];
    if let Some(x) = &f {
        fields.push((s("at"), x.at.to_string()));
        fields.push((s("block"), x.block.to_string()));
        if let Some(i) = x.index {
            fields.push((s(eravon_cli::deskops::receipts::TX_INDEX), i.to_string()));
        }
        let whole = x.l1_fee.is_some() || op_family(w) == Some(false);
        fields.push((s("fee"), fee_of(x.gas_used, &x.price, x.l1_fee.as_ref())));
        fields.push((s(eravon_cli::deskops::receipts::FEE_WHOLE), whole.to_string()));
        fields.push((s("gasPrice"), x.price.to_dec()));
        fields.push((s("gasUsed"), x.gas_used.to_string()));
        if let Some(l1) = &x.l1_fee {
            fields.push((s(eravon_cli::deskops::receipts::L1_FEE), l1.to_dec()));
        }
        fields.push((s("status"), x.status.to_string()));
    }
    fields.sort();
    let st = open_write_waiting(k, now)?;
    st.init_identity(k.owner, now)?;
    st.put(k.owner, K::TxReceipt, &record_id(hash), &fields, &[], now)?;
    Ok(())
}

pub fn write_gasless(data: &str, owner: &str, w: &Wire, tx: &str, f: &eravon_store::settings::Flow, solver: &str) -> R<()> {
    let kept = |k: &str| f.kept(k).unwrap_or_default().to_string();
    let now = eravon_chain::clock::now(&w.t, &w.table).map(|(c, _)| c.timestamp).unwrap_or(f.began);
    let s = |x: &str| x.to_string();
    let mut fields = vec![
        (s("amount"), f.amount.clone()),
        (s(CHAIN_ID), w.chain_id.to_string()),
        (s("at"), now.to_string()),
        (s("bought"), kept(crate::gasless::KEEP_BOUGHT)),
        (s("fee"), s("0")),
        (s(eravon_cli::deskops::receipts::FEE_WHOLE), s("true")),
        (s("from"), solver.to_ascii_lowercase()),
        (s("hash"), tx.to_ascii_lowercase()),
        (s("kind"), s(Kind::Gasless.word())),
        (s("order"), String::new()),
        (s(eravon_cli::deskops::receipts::SERVICE_FEE), kept(crate::gasless::KEEP_SERVICE_FEE)),
        (s("status"), s("1")),
        (s("to"), f.key.clone()),
        (s("token"), f.coin.clone()),
        (s("uid"), kept(crate::gasless::KEEP_UID)),
    ];
    fields.sort();
    let k = Keep { data, writer: "wallet", owner };
    let st = open_write_waiting(&k, now)?;
    st.init_identity(owner, now)?;
    st.put(owner, K::TxReceipt, &record_id(tx), &fields, &[], now)?;
    Ok(())
}

fn open_write_waiting(k: &Keep<'_>, now: u64) -> R<eravon_vault::store::Store> {
    let mut left = 30;
    loop {
        match eravon_vault::store::open_write(k.data, k.writer, now) {
            Err(eravon_store::fault::Fault::Locked { .. }) if left > 0 => {
                left -= 1;
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            r => return r.map_err(Fault::from),
        }
    }
}

pub fn list(data: &str, owner: &str) -> R<Vec<Tx>> {
    crate::mark::mark(crate::mark::FEATURE);
    eravon_cli::deskops::receipts::list_on(data, owner, None).map_err(|s| Fault::new(s.name, s.detail))
}

pub fn list_on(data: &str, owner: &str, chain: u64) -> R<Vec<Tx>> {
    crate::mark::mark(crate::mark::FEATURE);
    eravon_cli::deskops::receipts::list_on(data, owner, Some(chain)).map_err(|s| Fault::new(s.name, s.detail))
}

pub fn again(t: &Tx, head: u64) -> bool {
    t.fee_whole == Some(false) && head < t.at.saturating_add(PARTIAL_SECS)
}

pub fn fill(k: &Keep<'_>, w: &Wire) -> R<(usize, Option<Fault>)> {
    let mut n = 0;
    let mut refused: Option<Fault> = None;
    let all = list_on(k.data, k.owner, w.chain_id)?;
    if !all.is_empty() {
        let _ = op_family(w);
    }
    let head = eravon_chain::clock::now(&w.t, &w.table).map(|(c, _)| c.timestamp).unwrap_or(0);
    let open: Vec<Tx> = all.into_iter().filter(|t| !t.settled() || again(t, head)).collect();
    ahead_facts(w, &open.iter().map(|t| t.hash.clone()).collect::<Vec<_>>());
    for t in open {
        match facts(w, &t.hash) {
            Ok(None) => continue,
            Ok(Some(_)) => {}
            Err(e) => {
                refused.get_or_insert(Fault::new(e.token, format!("交易 {}:{}", t.hash, e.detail)));
                continue;
            }
        }
        write(k, w, &t.from, &t.to, &t.hash, &t.kind, &t.order, &t.token, &t.amount)?;
        n += 1;
    }
    Ok((n, refused))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fee_without_its_l1_part_is_read_again_only_for_a_day_of_chain_time() {
        let t = |whole: Option<bool>, at: u64| Tx { id: String::new(), hash: String::new(), from: String::new(), to: String::new(), kind: String::new(), order: String::new(), token: String::new(), amount: String::new(), block: "1".into(), status: "1".into(), gas_used: "1".into(), gas_price: "1".into(), fee: "1".into(), at, chain: 10, tx_index: None, l1_fee: String::new(), fee_whole: whole, service_fee: String::new(), bought: String::new() };
        assert!(again(&t(Some(false), 1_000), 1_000 + PARTIAL_SECS - 1), "a partial fee is read again while young");
        assert!(!again(&t(Some(false), 1_000), 1_000 + PARTIAL_SECS), "victim: one with a single endpoint, whose wallet reads the same receipts on every refresh for good");
        assert!(!again(&t(Some(true), 1_000), 1_000), "a whole fee is not read again");
        assert!(!again(&t(None, 1_000), 1_000), "a row written before this version is not filled back");
    }

    #[test]
    fn record_ids_fit_the_store_name_gate() {
        let id = record_id(&format!("0x{}", "ab".repeat(32)));
        assert!(eravon_store::seam::name_ok(&id), "{id}");
        assert_eq!(id.len(), 63);
    }

    #[test]
    fn kinds_round_trip() {
        for k in Kind::ALL {
            assert_eq!(Kind::of(k.word()), Some(k));
        }
    }

    #[test]
    fn receipts_are_listed_by_the_network_they_were_sent_on() {
        let data = eravon_vault::testing::fresh();
        let now = 1_790_000_000;
        let mut v = eravon_vault::vault::create("48261537", eravon_store::vault::Seat::Buyer, "主钥", None, now).expect("建得出库");
        v.write(&data).expect("落得下盘");
        let mut session = eravon_vault::session::Session::locked(&data);
        session.unlock("48261537").expect("开得了");
        let me = v.address.clone();
        let st = eravon_vault::store::open_write(&data, "eravon-test", now).expect("可写");
        st.init(&eravon_store::settings::Global::default()).expect("铺得下");
        st.init_identity(&me, now).expect("登记身份");
        let row = |st: &eravon_vault::store::Store, chain: Option<&str>, hash: &str| {
            let mut f = vec![("hash".to_string(), hash.to_string()), ("kind".to_string(), "pay".to_string())];
            if let Some(c) = chain {
                f.push((CHAIN_ID.to_string(), c.to_string()));
            }
            f.sort();
            st.put(&me, K::TxReceipt, &record_id(hash), &f, &[], now).expect("落档");
        };
        let (sep, main) = (format!("0x{}", "a1".repeat(32)), format!("0x{}", "f6".repeat(32)));
        row(&st, Some("11155111"), &sep);
        row(&st, Some("1"), &main);
        drop(st);
        for (chain, want) in [(11_155_111u64, &sep), (1, &main)] {
            let got: Vec<String> = list_on(&data, &me, chain).expect("列得出").into_iter().map(|t| t.hash).collect();
            assert_eq!(got, vec![want.clone()], "链 {chain} 只见本网的那一条");
        }
        let mut every: Vec<(u64, String)> = list(&data, &me).expect("列得出").into_iter().map(|t| (t.chain, t.hash)).collect();
        every.sort();
        assert_eq!(every, vec![(1, main.clone()), (11_155_111, sep.clone())], "the wallet lists every chain, each receipt with its own");
        let st = eravon_vault::store::open_write(&data, "eravon-test", now).expect("可写");
        assert_eq!(Kind::of("gas"), None);
        let gas = format!("0x{}", "d4".repeat(32));
        let mut f = vec![("hash".to_string(), gas.clone()), ("kind".to_string(), "gas".to_string()), (CHAIN_ID.to_string(), "1".to_string())];
        f.sort();
        st.put(&me, K::TxReceipt, &record_id(&gas), &f, &[], now).expect("落档");
        assert!(list(&data, &me).expect("列得出").iter().any(|t| t.hash == gas && t.kind == "gas"));
        let old = format!("0x{}", "c3".repeat(32));
        row(&st, None, &old);
        drop(st);
        let e = list(&data, &me).unwrap_err();
        assert!(e.token == "E_P7_RECORD" && e.detail.contains(&record_id(&old)), "{e:?}");
    }

    #[test]
    fn fee_total_counts_only_settled_rows_of_that_order() {
        let t = |order: &str, fee: &str| Tx {
            id: String::new(),
            hash: String::new(),
            from: String::new(),
            to: String::new(),
            kind: "pay".into(),
            order: order.into(),
            token: String::new(),
            amount: String::new(),
            block: String::new(),
            status: "1".into(),
            gas_used: String::new(),
            gas_price: String::new(),
            fee: fee.into(),
            at: 0,
            chain: 1,
            tx_index: None,
            l1_fee: String::new(),
            fee_whole: None,
            service_fee: String::new(),
            bought: String::new(),
        };
        let v = vec![t("0xaa", "100"), t("0xaa", "23"), t("0xaa", ""), t("0xbb", "7")];
        assert_eq!(fee_total(&v, "0xAA"), Some(("123".into(), 2)));
        assert_eq!(fee_total(&v, "0xcc"), None);
        assert_eq!(fee_of(21_000, &U256::from_u64(2), None), "42000");
        assert_eq!(fee_of(21_000, &U256::from_u64(2), Some(&U256::from_u64(5))), "42005", "victim: one on OP whose recorded fee leaves out the data fee paid to mainnet");
    }
}
