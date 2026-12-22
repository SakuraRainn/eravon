use eravon_chain::endpoints::Table;
use eravon_chain::transport::Auto;
use eravon_literals::json::Out;
use eravon_scan as a3;

use crate::fault::{Fault, R};
use crate::home::{self, Source};
use crate::shared::Flags;

pub const VERB: &str = "terms-export";
pub const E_TERMS_EXPORT_UNPOSTED: &str = "E_TERMS_EXPORT_UNPOSTED";
pub const E_TERMS_EXPORT_MISMATCH: &str = "E_TERMS_EXPORT_MISMATCH";
pub const E_TERMS_EXPORT_NOT_OPENED: &str = "E_TERMS_EXPORT_NOT_OPENED";
pub const E_TERMS_EXPORT_NO_NODES: &str = "E_TERMS_EXPORT_NO_NODES";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Order(String),
    Hash { terms_hash: [u8; 32], seller: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exported {
    pub terms_hash: [u8; 32],
    pub seller: String,
    pub order: Option<(String, [u8; 32])>,
    pub bytes: usize,
    pub tx: String,
    pub block: u64,
    pub poster: String,
    pub out: String,
    pub hashed: Vec<(&'static str, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    File(String),
    Folder(String),
}

impl Place {
    pub fn path(&self, terms_hash: &[u8; 32]) -> String {
        match self {
            Place::File(p) => p.clone(),
            Place::Folder(d) => std::path::Path::new(d).join(file_name(terms_hash)).display().to_string(),
        }
    }
}

pub fn file_name(terms_hash: &[u8; 32]) -> String {
    format!("terms-{}.md", &eravon_standard::order::hex_of(terms_hash)[2..18])
}

fn scan_down(e: a3::fault::Fault) -> Fault {
    Fault::Down { layer: "A3", token: e.name(), why: e.detail() }
}

pub fn export(t: &Auto, table: &Table, asked: &Asked, place: &Place) -> R<Exported> {
    let from = a3::terms::floor(table.on);
    let (order, terms_hash, seller) = match asked {
        Asked::Order(instance) => {
            let o = a3::terms::opened(t, table, instance, from).map_err(scan_down)?.ok_or_else(|| Fault::Named { name: E_TERMS_EXPORT_NOT_OPENED, why: format!("{instance} 在链 {} 上没有开案记录(Opened)", table.on) })?;
            (Some((instance.to_ascii_lowercase(), o.case_id)), o.terms_hash, o.seller)
        }
        Asked::Hash { terms_hash, seller } => (None, *terms_hash, seller.to_ascii_lowercase()),
    };
    let hex = eravon_standard::order::hex_of(&terms_hash);
    let d = match a3::terms::document(t, table, &terms_hash, &seller, from).map_err(scan_down)? {
        a3::terms::Found::Document(d) => d,
        a3::terms::Found::Unposted => return Err(Fault::Named { name: E_TERMS_EXPORT_UNPOSTED, why: format!("公告板上没有卖家 {seller} 以 termsHash {hex} 登的清单") }),
        a3::terms::Found::Mismatch(got) => return Err(Fault::Named { name: E_TERMS_EXPORT_MISMATCH, why: format!("取到的条款 sha256 是 {},链上 termsHash 是 {hex};没有写入文件", eravon_standard::order::hex_of(&got)) }),
    };
    let out = place.path(&terms_hash);
    crate::write::land(&out, &d.bytes)?;
    Ok(Exported { terms_hash, seller, order, bytes: d.bytes.len(), tx: d.post.tx.clone(), block: d.post.block, poster: d.post.poster.clone(), out, hashed: a3::terms::hashed_only(&d.bytes) })
}

pub fn rows(x: &Exported) -> Vec<(&'static str, Out)> {
    let mut v = vec![
        ("block", Out::N(x.block)),
        ("bytes", Out::N(x.bytes as u64)),
        ("hashedOnly", Out::A(x.hashed.iter().map(|(k, h)| Out::O(vec![("hash", Out::S(h.clone())), ("segment", Out::S((*k).to_string()))])).collect())),
        ("out", Out::S(x.out.clone())),
        ("poster", Out::S(x.poster.clone())),
        ("seller", Out::S(x.seller.clone())),
        ("termsHash", Out::S(eravon_standard::order::hex_of(&x.terms_hash))),
        ("tx", Out::S(x.tx.clone())),
    ];
    if let Some((instance, case)) = &x.order {
        v.push(("caseId", Out::S(eravon_standard::order::hex_of(case))));
        v.push(("instance", Out::S(instance.clone())));
    }
    v
}

pub fn run(_a: &crate::args::Args) -> crate::out::Answer {
    let argv: Vec<String> = std::env::args_os().skip(1).map(|x| x.to_string_lossy().into_owned()).collect();
    eravon_literals::trace::entry("eravon", eravon_literals::trace::Feature::A3, VERB);
    let f = Flags::read(argv.get(1..).unwrap_or_default()).unwrap_or_else(|m| crate::verbwire::misused(m, &argv));
    crate::verbwire::answer_of(&crate::answer::answer(answered(&f), |x| x))
}

fn answered(f: &Flags) -> R<Out> {
    let chain = f.opt_int("--chain")?.ok_or_else(|| Fault::Arg("要 --chain".into()))?;
    let asked = asked(f)?;
    let out = f.opt("--out").filter(|o| !o.trim().is_empty()).ok_or_else(|| Fault::Arg("要 --out".into()))?;
    let (t, table, source) = wire(f, chain)?;
    let x = crate::deskops::terms::export(&t, &table, &asked, &Place::File(out))?;
    let mut rows = rows(&x);
    rows.push(("chainId", Out::N(chain)));
    rows.push(("endpointCount", Out::N(table.list.len() as u64)));
    rows.push(("endpointSource", Out::S(source.word().to_string())));
    Ok(crate::answer::ok(rows))
}

pub fn asked(f: &Flags) -> R<Asked> {
    match (f.opt("--instance"), f.opt("--terms-hash"), f.opt("--seller")) {
        (Some(i), None, None) => Ok(Asked::Order(eravon_standard::order::addr_norm("--instance", &i)?)),
        (None, Some(h), Some(s)) => Ok(Asked::Hash { terms_hash: eravon_standard::order::b32_of("--terms-hash", &h)?, seller: eravon_standard::order::addr_norm("--seller", &s)? }),
        _ => Err(Fault::Arg("给 --instance,或同时给 --terms-hash 与 --seller".into())),
    }
}

pub fn wire(f: &Flags, chain: u64) -> R<(Auto, Table, Source)> {
    let (inline, file) = crate::shared::nodes_given(f);
    if !inline.is_empty() || file.is_some() {
        let (table, source) = home::table(chain, None, &inline, file, None)?;
        let table = table.and_indexes(crate::shared::log_indexes_given(f, chain)?);
        return Ok((home::transport(f.one("--roots"), f.one("--proxy"), false)?, table, source));
    }
    if let (Some(data), Some(addr)) = (f.one("--data"), f.one("--address")) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let c = home::open_ctx(data.to_string(), now, "eravon".to_string(), eravon_store::vault::Seat::Buyer, f.one("--passcode"));
        if let home::Opened::Failed(e) = c.opened() {
            return Err(e);
        }
        let (nodes, facts) = home::or_missing(eravon_vault::store::reach(data, addr, chain).map_err(Fault::from).map_err(|e| locked_said(&c, e)))?;
        if !nodes.is_empty() {
            let table = Table::new(chain, nodes)?.with_facts(facts).with_indexes(eravon_vault::store::indexes(data, addr)).and_indexes(crate::shared::log_indexes_given(f, chain)?);
            return Ok((home::transport(f.one("--roots"), f.one("--proxy"), true)?, table, Source::Identity));
        }
    }
    match eravon_literals::constants::network_of(chain) {
        Some(n) => {
            let table = Table::new(chain, n.factory.iter().map(|x| x.to_string()).collect())?.and_indexes(crate::shared::log_indexes_given(f, chain)?);
            Ok((home::transport(f.one("--roots"), f.one("--proxy"), false)?, table, Source::Factory))
        }
        None => Err(Fault::Named { name: E_TERMS_EXPORT_NO_NODES, why: format!("链 {chain} 不是已知的网:用 --endpoint 或 --table 给节点,或用 --data 与 --address 指明自己的数据目录与地址(加 --passcode 解锁)") }),
    }
}

fn locked_said(c: &crate::home::Ctx, e: Fault) -> Fault {
    match (&e, c.opened()) {
        (Fault::Down { token, layer, .. }, home::Opened::Closed) if token == "E_VAULT_LOCKED" => Fault::Down { layer: *layer, token: token.clone(), why: "读 --data 里这个地址的节点要先解锁:请加 --passcode(或 --passcode-file),或给 --endpoint、--table".to_string() },
        _ => c.why_locked(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flags(xs: &[&str]) -> Flags {
        Flags::read(&xs.iter().map(|x| x.to_string()).collect::<Vec<_>>()).expect("flags read")
    }

    #[test]
    fn the_node_layer_is_the_one_given_else_the_homes_else_the_known_networks_factory_list() {
        let (_, t, s) = wire(&flags(&["--endpoint", "http://127.0.0.1:8545"]), 31_337).expect("given");
        assert_eq!((s, t.list.len()), (Source::Inline, 1));
        let (_, t, s) = wire(&flags(&[]), 1).expect("victim: a judge with no data folder of this case, on a known network");
        assert_eq!(s, Source::Factory);
        assert_eq!(t.list, eravon_literals::constants::network_of(1).expect("mainnet").factory.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        let home = eravon_vault::testing::fresh();
        let (_, _, s) = wire(&flags(&["--data", &home, "--address", "0x00000000000000000000000000000000000000a1"]), 10).expect("victim: a judge whose own home never saw this case, read from the known network's factory list");
        assert_eq!(s, Source::Factory);
        let empty = std::env::temp_dir().join(format!("eravon-terms-export-{}", std::process::id()));
        std::fs::create_dir_all(&empty).expect("an empty folder");
        let not_home = wire(&flags(&["--data", &empty.display().to_string(), "--address", "0x00000000000000000000000000000000000000a1"]), 10).err();
        assert!(matches!(not_home, Some(Fault::Down { token: ref t, .. }) if t == "E_STORE_ROOT"), "victim: one who named a folder that is no home, told so rather than read from other nodes: {not_home:?}");
        let none = wire(&flags(&[]), 31_337).err();
        assert!(matches!(none, Some(Fault::Named { name: E_TERMS_EXPORT_NO_NODES, .. })), "victim: a caller told nothing on a private chain: {none:?}");
    }

    #[test]
    fn the_order_or_the_hash_with_its_seller_is_asked_and_nothing_between() {
        let i = "0x00000000000000000000000000000000000000c1";
        let h = format!("0x{}", "ab".repeat(32));
        assert!(matches!(asked(&flags(&["--instance", i])), Ok(Asked::Order(_))));
        assert!(matches!(asked(&flags(&["--terms-hash", &h, "--seller", i])), Ok(Asked::Hash { .. })));
        for bad in [vec!["--terms-hash", h.as_str()], vec!["--instance", i, "--terms-hash", h.as_str(), "--seller", i], vec![]] {
            assert!(matches!(asked(&flags(&bad)), Err(Fault::Arg(_))), "{bad:?}");
        }
        assert_eq!(file_name(&[0xab; 32]), "terms-abababababababab.md");
    }
}
