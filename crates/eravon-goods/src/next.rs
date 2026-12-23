use eravon_galeed::Value;

pub const DOC_NEXT: &str = "eravon.next/1";
pub const NEXT_TOPIC: &str = "eravon.next-topic/1";
pub const ROWS_MAX: usize = 256;
pub const HOPS_MAX: usize = ROWS_MAX;
pub const TRIES: usize = 8;

pub const E_NEXT: &str = "next-unread";
pub const E_NEXT_CLOSED: &str = "next-closed";
pub const E_NEXT_V: &str = "next-form";
pub const E_NEXT_CHAIN: &str = "next-chain";
pub const E_NEXT_ROWS: &str = "next-rows";
pub const E_NEXT_ROW: &str = "next-row";
pub const E_NEXT_BOARD: &str = "next-board";
pub const E_NEXT_SIG: &str = "next-sig";

pub fn key(seller: &str) -> [u8; 32] {
    eravon_galeed::hash::sha256(format!("{NEXT_TOPIC}\n{}", seller.to_ascii_lowercase()).as_bytes())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub from: String,
    pub to: String,
    pub nonce: u64,
    pub tx: String,
    pub hash: String,
}

impl Row {
    fn value(&self) -> Value {
        let s = |x: &str| Value::Str(x.to_ascii_lowercase());
        Value::Obj(vec![("from".into(), s(&self.from)), ("hash".into(), s(&self.hash)), ("nonce".into(), Value::Int(self.nonce)), ("to".into(), s(&self.to)), ("tx".into(), s(&self.tx))])
    }

    fn of(v: &Value) -> Option<Row> {
        let m = v.as_obj()?;
        if m.len() != 5 {
            return None;
        }
        let hex = |k: &str| v.get(k).and_then(Value::as_str).filter(|x| eravon_galeed::hexform::is_hex32(x)).map(str::to_string);
        let nonce = v.get("nonce").and_then(Value::as_int)?;
        Some(Row { from: hex("from")?, to: hex("to")?, nonce, tx: hex("tx")?, hash: hex("hash")? })
    }

    pub fn text(&self) -> String {
        format!("{}|{}|{}|{}|{}", self.from, self.to, self.nonce, self.tx, self.hash)
    }

    pub fn of_text(t: &str) -> Option<Row> {
        let p: Vec<&str> = t.split('|').collect();
        let [from, to, nonce, tx, hash] = p.as_slice() else { return None };
        Some(Row { from: from.to_string(), to: to.to_string(), nonce: nonce.parse().ok()?, tx: tx.to_string(), hash: hash.to_string() })
    }
}

pub fn rows_text(rows: &[Row]) -> String {
    rows.iter().map(Row::text).collect::<Vec<_>>().join(";")
}

pub fn rows_of_text(t: &str) -> Vec<Row> {
    t.split(';').filter(|x| !x.is_empty()).filter_map(Row::of_text).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub chain: u64,
    pub board: String,
    pub rows: Vec<Row>,
    pub sig: String,
}

impl Record {
    fn covered(&self) -> Vec<(String, Value)> {
        vec![
            ("board".into(), Value::Str(self.board.to_ascii_lowercase())),
            ("chainId".into(), Value::Int(self.chain)),
            ("rows".into(), Value::Arr(self.rows.iter().map(Row::value).collect())),
            ("v".into(), Value::Str(DOC_NEXT.into())),
        ]
    }

    pub fn digest(&self) -> Result<[u8; 32], (String, String)> {
        let covered = canonical(&Value::Obj(self.covered()))?;
        Ok(eravon_terms::derive::keccak(&[DOC_NEXT.as_bytes(), b"\n", &covered].concat()))
    }

    fn bytes(&self) -> Result<Vec<u8>, (String, String)> {
        let mut m = self.covered();
        m.insert(3, ("sig".into(), Value::Str(self.sig.clone())));
        canonical(&Value::Obj(m))
    }

    pub fn signed_by(&self, seller: &str) -> bool {
        self.digest().is_ok_and(|d| eravon_terms::sig::verify_secp256k1(&d, &self.sig, &seller.to_ascii_lowercase()).is_ok())
    }
}

fn canonical(v: &Value) -> Result<Vec<u8>, (String, String)> {
    eravon_galeed::canon::canonical(v).map_err(|t| (E_NEXT.to_string(), format!("{t:?}")))
}

pub fn doc(chain: u64, board: &str, rows: &[Row], sign: impl FnOnce(&[u8; 32]) -> Result<String, (String, String)>) -> Result<Vec<u8>, (String, String)> {
    if rows.is_empty() || rows.len() > ROWS_MAX {
        return Err((E_NEXT_ROWS.to_string(), format!("a record carries 1 to {ROWS_MAX} rows, not {}", rows.len())));
    }
    let mut r = Record { chain, board: board.to_ascii_lowercase(), rows: rows.to_vec(), sig: String::new() };
    r.sig = sign(&r.digest()?)?;
    let bytes = r.bytes()?;
    read(&bytes).map_err(|t| (t.to_string(), "the record does not read back".to_string()))?;
    Ok(bytes)
}

pub fn read(b: &[u8]) -> Result<Record, &'static str> {
    let v = eravon_galeed::canon::accept(b).map_err(|_| E_NEXT)?;
    let m = v.as_obj().ok_or(E_NEXT)?;
    if m.len() != 5 || ["board", "chainId", "rows", "sig", "v"].iter().any(|k| v.get(k).is_none()) {
        return Err(E_NEXT_CLOSED);
    }
    if v.get("v").and_then(Value::as_str) != Some(DOC_NEXT) {
        return Err(E_NEXT_V);
    }
    let chain = v.get("chainId").and_then(Value::as_int).ok_or(E_NEXT_CHAIN)?;
    let rows = v.get("rows").and_then(Value::as_arr).filter(|a| !a.is_empty() && a.len() <= ROWS_MAX).ok_or(E_NEXT_ROWS)?;
    let rows = rows.iter().map(Row::of).collect::<Option<Vec<Row>>>().ok_or(E_NEXT_ROW)?;
    let board = v.get("board").and_then(Value::as_str).filter(|x| eravon_galeed::hexform::is_hex20(x)).ok_or(E_NEXT_BOARD)?.to_string();
    let sig = v.get("sig").and_then(Value::as_str).filter(|x| eravon_galeed::hexform::is_hex65(x)).ok_or(E_NEXT_SIG)?.to_string();
    Ok(Record { chain, board, rows, sig })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Posted {
    pub block: u64,
    pub log_index: u64,
    pub chain: u64,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hop {
    pub row: Row,
    pub hops: usize,
}

pub fn walk(start: &str, start_nonce: u64, chain: u64, posts: &[Posted]) -> Option<Hop> {
    walks(start, start_nonce, chain, posts).into_iter().next()
}

pub fn walks(start: &str, start_nonce: u64, chain: u64, posts: &[Posted]) -> Vec<Hop> {
    let mut out = Vec::new();
    step(&start.to_ascii_lowercase(), start_nonce, 0, None, chain, posts, &mut out);
    out
}

fn step(at: &str, floor: u64, depth: usize, last: Option<&Row>, chain: u64, posts: &[Posted], out: &mut Vec<Hop>) {
    if out.len() >= TRIES {
        return;
    }
    let mut next: Vec<(&Row, (u64, u64, usize))> = if depth >= HOPS_MAX {
        Vec::new()
    } else {
        posts
            .iter()
            .filter(|p| p.chain == chain)
            .flat_map(|p| p.rows.iter().enumerate().map(move |(i, r)| (r, (p.block, p.log_index, i))))
            .filter(|(r, _)| r.from.eq_ignore_ascii_case(at) && r.nonce > floor)
            .collect()
    };
    next.sort_by(|a, b| b.1.cmp(&a.1));
    for (r, _) in next {
        step(&r.to.to_ascii_lowercase(), r.nonce, depth + 1, Some(r), chain, posts, out);
        if out.len() >= TRIES {
            return;
        }
    }
    if let Some(r) = last {
        out.push(Hop { row: r.clone(), hops: depth });
    }
}

const MAY_DIFFER: [&str; 7] = ["sellerKey", "sellerPayout", "sellerFund", "nonce", "expiry", "judges", "guilds"];
const CANDIDATE_MAY_DIFFER: [&str; 5] = ["amanahHash", "quoteHash", "seq", "panelHash", "sig"];

fn without(v: &Value, keys: &[&str]) -> Value {
    match v {
        Value::Obj(m) => Value::Obj(m.iter().filter(|(k, _)| !keys.contains(&k.as_str())).cloned().collect()),
        other => other.clone(),
    }
}

fn candidates(v: &Value, k: &str) -> Vec<Value> {
    v.get(k).and_then(Value::as_arr).map(|a| a.iter().map(|x| without(x, &CANDIDATE_MAY_DIFFER)).collect()).unwrap_or_default()
}

const OF_TIME: [&str; 2] = ["expiry", "nonce"];

pub fn same_but_for_time(old: &eravon_terms::doc::Terms, new: &eravon_terms::doc::Terms) -> bool {
    without(&old.block, &OF_TIME) == without(&new.block, &OF_TIME)
}

pub fn same_content(old: &eravon_terms::doc::Terms, new: &eravon_terms::doc::Terms) -> bool {
    new.seller_key.eq_ignore_ascii_case(&old.seller_key)
        && without(&old.block, &MAY_DIFFER) == without(&new.block, &MAY_DIFFER)
        && candidates(&old.block, "judges") == candidates(&new.block, "judges")
        && candidates(&old.block, "guilds") == candidates(&new.block, "guilds")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn h(c: char) -> String {
        format!("0x{}", c.to_string().repeat(64))
    }

    fn row(from: char, to: char, nonce: u64) -> Row {
        Row { from: h(from), to: h(to), nonce, tx: h('e'), hash: h('f') }
    }

    #[test]
    fn a_record_reads_back_closed_and_canonical() {
        let rows = vec![row('1', '2', 2), row('3', '4', 5)];
        let b = signed(&KEY, 10, BOARD, &rows);
        let r = read(&b).expect("reads back");
        assert_eq!((r.chain, r.board.as_str(), &r.rows), (10, BOARD, &rows));
        assert_eq!(rows_of_text(&rows_text(&rows)), rows);
        assert!(doc(10, BOARD, &[], |_| Ok(String::new())).is_err(), "a record with no row is not written");
        let extra = String::from_utf8(b.clone()).unwrap().replacen("{\"board\"", "{\"a\":1,\"board\"", 1);
        assert_eq!(read(extra.as_bytes()), Err(E_NEXT_CLOSED), "victim: a buyer led by a record with members no reader checks");
        let other = String::from_utf8(b).unwrap().replace(DOC_NEXT, "eravon.next/2");
        assert_eq!(read(other.as_bytes()), Err(E_NEXT_V));
        assert_eq!(key(&seller(&KEY).to_uppercase().replace("0X", "0x")), eravon_galeed::hash::sha256(format!("eravon.next-topic/1\n{}", seller(&KEY)).as_bytes()), "each seller's records stand under a topic of their own");
    }

    const KEY: [u8; 32] = [0x11; 32];
    const OTHER: [u8; 32] = [0x22; 32];
    const BOARD: &str = "0x00000000000000000000000000000000000000bd";

    pub(crate) fn seller(key: &[u8; 32]) -> String {
        eravon_terms::sig::sign_secp256k1(key, &[1; 32]).expect("a key").1
    }

    pub(crate) fn signed(key: &[u8; 32], chain: u64, board: &str, rows: &[Row]) -> Vec<u8> {
        doc(chain, board, rows, |d| Ok(eravon_terms::sig::sign_secp256k1(key, d).expect("signs").0)).expect("written")
    }

    #[test]
    fn a_record_is_the_sellers_only_by_a_signature_over_all_of_it() {
        let rows = vec![row('1', '2', 2), row('3', '4', 5)];
        let good = read(&signed(&KEY, 10, BOARD, &rows)).expect("reads");
        assert!(good.signed_by(&seller(&KEY)) && good.signed_by(&seller(&KEY).to_uppercase().replace("0X", "0x")));
        assert!(!good.signed_by(&seller(&OTHER)), "another seller's");
        let bent = [
            ("a row dropped", Record { rows: rows[..1].to_vec(), ..good.clone() }),
            ("a row's version raised", Record { rows: vec![Row { nonce: u64::from(u32::MAX), ..rows[0].clone() }, rows[1].clone()], ..good.clone() }),
            ("a row led elsewhere", Record { rows: vec![Row { to: h('9'), ..rows[0].clone() }, rows[1].clone()], ..good.clone() }),
            ("another chain", Record { chain: 1, ..good.clone() }),
            ("another board", Record { board: "0x00000000000000000000000000000000000000be".into(), ..good.clone() }),
        ];
        for (what, r) in bent {
            assert!(!r.signed_by(&seller(&KEY)), "{what}: victim: a buyer with an old link led back to a payout address the seller gave up");
        }
        let mine = good.digest().expect("a digest");
        let plain = eravon_terms::derive::keccak(&good.bytes().expect("bytes"));
        assert!(mine != plain && mine != eravon_galeed::hash::sha256(&good.bytes().expect("bytes")), "the signature covers this form's own preimage");
    }

    #[test]
    fn a_record_without_a_signature_does_not_read() {
        let b = String::from_utf8(signed(&KEY, 10, BOARD, &[row('1', '2', 2)])).expect("text");
        let sig = b.split("\"sig\":\"").nth(1).and_then(|x| x.split('"').next()).expect("a signature").to_string();
        assert_eq!(read(b.replace(&format!("\"sig\":\"{sig}\","), "").as_bytes()), Err(E_NEXT_CLOSED), "the form written before signatures");
        assert_eq!(read(b.replace(&sig, "").as_bytes()), Err(E_NEXT_SIG));
        assert_eq!(read(b.replace(BOARD, "0xbd").as_bytes()), Err(E_NEXT_BOARD));
    }

    pub(crate) fn sample() -> String {
        String::from_utf8(std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/terms-corpus/docs/d001_ok_full.md")).expect("terms sample")).expect("utf8")
    }

    #[test]
    fn a_version_signed_again_with_nothing_new_in_it_differs_only_by_its_time_and_number() {
        let base = sample();
        let t = |s: &str| eravon_terms::doc::terms(s.as_bytes()).expect("terms read");
        let later = base.replace("\"nonce\":7", "\"nonce\":8").replace("\"expiry\":1800000000", "\"expiry\":1800086400");
        assert!(later != base && same_but_for_time(&t(&base), &t(&later)));
        let covenant = later.replace("0xcd447e35b8b6d8fe442e3d437204e52db2221a58008a05a6c4647159c324c985", "0x1d447e35b8b6d8fe442e3d437204e52db2221a58008a05a6c4647159c324c985");
        assert!(covenant != later && !same_but_for_time(&t(&base), &t(&covenant)), "a covenant that moved is something new to sign");
    }

    #[test]
    fn two_versions_are_the_same_product_only_where_the_buyer_would_pay_the_same_thing() {
        let base = sample();
        let t = |s: &str| eravon_terms::doc::terms(s.as_bytes()).expect("terms read");
        let old = t(&base);
        let moved = base
            .replace("\"nonce\":7", "\"nonce\":8")
            .replace("\"expiry\":1800000000", "\"expiry\":1800086400")
            .replace("0xcd447e35b8b6d8fe442e3d437204e52db2221a58008a05a6c4647159c324c985", "0x1d447e35b8b6d8fe442e3d437204e52db2221a58008a05a6c4647159c324c985")
            .replace("0x8be49d3546d52d371a0e73735d0129ece9a002521fe2807b0b412a0376504147", "0x1be49d3546d52d371a0e73735d0129ece9a002521fe2807b0b412a0376504147")
            .replace("0x6151695fba25e8cc29a92726747a5e15b4046017", "0x7151695fba25e8cc29a92726747a5e15b4046017");
        assert!(same_content(&old, &t(&moved)), "victim: a buyer whose old link stops at a covenant the judge replaced");
        for (what, changed) in [
            ("price", base.replace("\"amount\":\"1000000000\"", "\"amount\":\"2000000000\"")),
            ("goods", base.replace("One illustration", "Two illustration")),
            ("window", base.replace("\"confirmWindow\":259200", "\"confirmWindow\":259201")),
            ("rung", base.replace("\"buyerBps\":5000,\"feeBearer\":2,\"sellerBps\":5000", "\"buyerBps\":6000,\"feeBearer\":2,\"sellerBps\":4000")),
            ("judge", base.replace("0x9aea86d88b9067cd9e474a3169d3512ce68d4b3f", "0x1aea86d88b9067cd9e474a3169d3512ce68d4b3f")),
        ] {
            assert!(!same_content(&old, &t(&changed)), "{what}: victim: a buyer led from one product to another");
        }
        let other_key = base.replace("\"sellerKey\":\"0x2818235edef9d6156efcdb45467e304effdc70da\"", "\"sellerKey\":\"0x3818235edef9d6156efcdb45467e304effdc70da\"");
        assert!(!same_content(&old, &t(&other_key)), "victim: a buyer led by an old link to a version under a key the seller changed to: old links end with a key change, they do not follow it");
        let staged = String::from_utf8(std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/terms-corpus/docs/d3716_ok_series.md")).expect("series sample")).expect("utf8");
        let handed = staged.replace("\"sellerKey\":\"0x2818235edef9d6156efcdb45467e304effdc70da\"", "\"sellerKey\":\"0x3818235edef9d6156efcdb45467e304effdc70da\"");
        assert!(same_content(&t(&staged), &t(&staged.replace("\"nonce\":", "\"nonce\":1"))), "a stage re-signed under the same key is the same product");
        assert!(!same_content(&t(&staged), &t(&handed)), "victim: a buyer led past the one-order-a-stage check once the seller's key changed: a stage re-signed under a new key is not followed");
    }

    #[test]
    fn the_walk_goes_forward_only_to_higher_versions_takes_the_latest_posted_and_falls_back_to_the_next() {
        let post = |rows: Vec<Row>, block: u64| Posted { block, log_index: 0, chain: 10, rows };
        let posts = vec![post(vec![row('1', '2', 2)], 5), post(vec![row('2', '3', 3), row('2', '9', 1)], 6)];
        assert_eq!(walk(&h('1'), 1, 10, &posts).map(|x| (x.row.to.clone(), x.hops)), Some((h('3'), 2)), "victim: a buyer holding the first link of a product updated twice");
        assert_eq!(walk(&h('1'), 1, 1, &posts), None, "another chain's records are not followed");
        assert_eq!(walk(&h('1'), 2, 10, &posts), None, "a row to a version no higher than the link's is not followed");
        let back = vec![post(vec![row('1', '2', 2), row('2', '1', 3)], 5)];
        assert_eq!(walk(&h('1'), 1, 10, &back).map(|x| x.hops), Some(2), "a loop ends where versions stop rising");
        let chain_of = |n: u64| -> Vec<Posted> { (0..n).map(|i| post(vec![Row { from: format!("0x{:064x}", i), to: format!("0x{:064x}", i + 1), nonce: i + 2, tx: h('e'), hash: h('f') }], i)).collect() };
        assert_eq!(walk(&format!("0x{:064x}", 0), 1, 10, &chain_of(30)).map(|x| x.hops), Some(30), "victim: the earliest link of a product re-signed more than sixteen times");
        assert_eq!(walk(&format!("0x{:064x}", 0), 1, 10, &chain_of(300)).map(|x| x.hops), Some(HOPS_MAX));
        let stolen = vec![post(vec![row('1', '7', u64::MAX)], 5), post(vec![row('1', '3', 4)], 9)];
        let ends: Vec<String> = walks(&h('1'), 1, 10, &stolen).into_iter().map(|x| x.row.to).collect();
        assert_eq!(ends, vec![h('3'), h('7')], "victim: a seller whose stolen key posted a row at the highest version: the latest posted row is tried first, the other is the fallback");
        let two = vec![post(vec![row('1', '2', 2), row('1', '3', 4)], 5)];
        assert_eq!(walk(&h('1'), 1, 10, &two).map(|x| x.row.to), Some(h('3')), "of two rows in one record the later one is taken");
        let deep = vec![post(vec![row('1', '2', 2)], 5), post(vec![row('2', '3', 3)], 6)];
        let ends: Vec<(String, usize)> = walks(&h('1'), 1, 10, &deep).into_iter().map(|x| (x.row.to, x.hops)).collect();
        assert_eq!(ends, vec![(h('3'), 2), (h('2'), 1)], "a version the walk passed is the fallback when the last one fails");
    }

}
