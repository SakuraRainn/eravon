use eravon_chain as a2;
use eravon_chain::endpoints::Table;
use eravon_chain::transport::Transport;
use eravon_link as k3;
use eravon_literals::constants as k7;
use eravon_standard as a1;

use crate::board::{self, Post};
use crate::fault::{Fault, R};
use crate::log::Log;

pub const HASHED_SEGMENTS: [&str; 2] = ["goodsHash", "deliveryHash"];

#[derive(Clone, Debug)]
pub struct Document {
    pub post: Post,
    pub listing: k3::listing::Listing,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug)]
pub enum Found {
    Document(Box<Document>),
    Unposted,
    Mismatch([u8; 32]),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    pub case_id: [u8; 32],
    pub seller: String,
    pub terms_hash: [u8; 32],
    pub block: u64,
}

pub fn floor(chain: u64) -> u64 {
    let current = (k7::STANDARD_TABLE.chain_id == chain).then_some(k7::STANDARD_TABLE.first_block);
    let net = k7::network_of(chain);
    let records = net.map(|n| n.records_first_block).filter(|b| *b > 0);
    let registries: Vec<u64> = net.map(|n| n.registries.get().copied().unwrap_or(&[]).iter().map(|r| r.from_block).collect()).unwrap_or_default();
    current.into_iter().chain(k7::past_rows(chain).iter().map(|r| r.first_block)).chain(records).chain(registries).min().unwrap_or(0)
}

pub fn document<T: Transport>(t: &T, table: &Table, terms_hash: &[u8; 32], seller: &str, from: u64) -> R<Found> {
    crate::mark::mark(crate::mark::FEATURE);
    let posts = board::by_key(t, table, terms_hash, from, a2::seam::Upto::Latest)?;
    Ok(chosen(&posts, terms_hash, seller))
}

pub fn chosen(posts: &[Post], terms_hash: &[u8; 32], seller: &str) -> Found {
    let Some((post, listing)) = board::latest_listing(posts, terms_hash, seller) else { return Found::Unposted };
    let bytes = listing.terms_text.clone().into_bytes();
    let got = eravon_terms::doc::terms_hash(&bytes);
    if &got != terms_hash {
        return Found::Mismatch(got);
    }
    Found::Document(Box::new(Document { post, listing, bytes }))
}


pub fn hashed_only(bytes: &[u8]) -> Vec<(&'static str, String)> {
    let Ok(t) = eravon_terms::doc::terms(bytes) else { return Vec::new() };
    HASHED_SEGMENTS.iter().filter_map(|k| t.block.get(k).and_then(eravon_galeed::Value::as_str).map(|h| (*k, h.to_string()))).collect()
}

pub fn opened<T: Transport>(t: &T, table: &Table, instance: &str, from: u64) -> R<Option<Opened>> {
    crate::mark::mark(crate::mark::FEATURE);
    let topic = a1::order::hex_of(&a1::sol::OPENED.topic0());
    let ask = a2::read::LogAsk { topics: vec![vec![topic]], ..a2::read::LogAsk::instance(instance, a2::read::Deployed::Look, from, a2::seam::Upto::Latest) };
    let (rows, _) = a2::read::logs_asked(t, table, &ask).map_err(Fault::from)?;
    for v in &rows {
        let l = Log::read(v)?;
        if !l.address.eq_ignore_ascii_case(instance) || l.topics.len() != 4 {
            continue;
        }
        let Ok(d) = a1::event::decode(&l.topics, &l.data) else { continue };
        let (Ok(seller), Ok(terms)) = (l.topic_address(2), d.at(5).and_then(|x| x.word())) else { continue };
        return Ok(Some(Opened { case_id: l.topics[1], seller, terms_hash: terms, block: l.block }));
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_floor_is_the_earliest_deploy_block_the_chain_carries_and_none_leaves_the_node_tables_own() {
        assert!(floor(1) > 0 && floor(1) <= k7::MAINNET_FIRST_BLOCK, "victim: a judge on mainnet whose read starts at genesis and is refused for its span");
        assert_eq!(floor(10), k7::OP_RECORDS_FIRST_BLOCK, "victim: a seller on OP, the default chain to publish, whose read from block 0 runs past the asks a read may send");
        assert_eq!(floor(11_155_420), k7::OP_SEPOLIA_RECORDS_FIRST_BLOCK, "a test home trades on OP Sepolia");
        assert_eq!(floor(84_532), k7::BASE_SEPOLIA_RECORDS_FIRST_BLOCK, "a test home trades on Base Sepolia from the succession book's block");
        assert!(floor(11_155_111) > 0 && floor(11_155_111) <= k7::past_rows(11_155_111).iter().map(|r| r.first_block).min().unwrap_or(u64::MAX));
        for n in k7::PRESETS.iter().filter(|n| n.kind.trades()) {
            assert!(floor(n.chain_id) > 0, "{}: every factory trade chain starts its read at a deploy block it carries", n.name);
        }
        assert_eq!(floor(31_337), 0);
    }
}
