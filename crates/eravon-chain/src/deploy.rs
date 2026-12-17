use eravon_literals::constants as k7;

pub use eravon_literals::constants::{HEAD_LAG_BLOCKS, HEAD_LAG_MS};

pub const BLOCK_MS_UNLISTED: u64 = k7::BLOCK_MS_UNMEASURED;

pub fn block_ms(chain_id: u64) -> u64 {
    k7::block_ms_of(chain_id)
}

pub fn blocks_in(chain_id: u64, ms: u64) -> u64 {
    k7::blocks_in(chain_id, ms)
}

pub fn nodes(chain_id: u64) -> &'static [&'static str] {
    k7::network_of(chain_id).map_or(&[], |n| k7::factory_of(&n))
}

pub fn registry() -> [u8; 20] {
    eravon::hexfmt::decode(k7::STANDARD_TABLE.logic).and_then(|b| b.try_into().ok()).unwrap_or([0; 20])
}

pub fn preset_in(chain_id: u64, table: &str) -> bool {
    nodes(chain_id).iter().any(|n| table.split(' ').any(|p| !p.is_empty() && p == crate::endpoints::place_of(n)))
}

pub fn preset_registry(chain_id: u64, registry: &[u8; 20]) -> bool {
    let hex = eravon::hexfmt::encode(registry);
    k7::network_of(chain_id).is_some() && k7::STANDARD_TABLE.logic.eq_ignore_ascii_case(&hex)
}

pub fn keeps_its_nodes(chain_id: u64, registry: &[u8; 20], kept: &[String]) -> bool {
    preset_registry(chain_id, registry) && kept.iter().any(|n| nodes(chain_id).contains(&n.as_str()))
}

pub fn log_indexes_of(chain_id: u64) -> &'static [&'static str] {
    k7::network_of(chain_id).map_or(&[], |n| n.log_indexes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn logic() -> [u8; 20] {
        eravon::hexfmt::decode(k7::STANDARD_TABLE.logic).and_then(|b| b.try_into().ok()).expect("an address")
    }

    #[test]
    fn a_preset_chain_is_judged_by_its_factory_nodes_and_the_standard_table_it_keeps() {
        for n in k7::PRESETS {
            let nodes: Vec<String> = k7::factory_of(&n).iter().map(|u| u.to_string()).collect();
            assert!(keeps_its_nodes(n.chain_id, &logic(), &nodes), "{}: its factory nodes", n.name);
            assert!(keeps_its_nodes(n.chain_id, &logic(), &[nodes[0].clone(), "http://127.0.0.1:8545".into()]), "{}: one factory node beside one of the owner's", n.name);
            assert!(!keeps_its_nodes(n.chain_id, &logic(), &["http://127.0.0.1:8545".into()]), "{}: the owner's nodes alone; victim: one on a fork at a preset chain id whose own records would read as not on chain", n.name);
            assert!(!keeps_its_nodes(n.chain_id, &[0x77; 20], &nodes), "{}: a custom registry at the preset chain id", n.name);
            let place = crate::endpoints::place_of(nodes[0].as_str());
            assert!(preset_in(n.chain_id, &format!("{place} {}", crate::endpoints::place_of("http://127.0.0.1:8545"))), "{}: a read whose table holds a factory node", n.name);
            assert!(!preset_in(n.chain_id, &crate::endpoints::place_of("http://127.0.0.1:8545")), "{}: a read on inline nodes alone", n.name);
        }
        assert!(!keeps_its_nodes(31_337, &logic(), &["http://127.0.0.1:8545".into()]), "a chain not preset keeps none");
        assert!(!preset_in(31_337, ""));
    }

    #[test]
    fn blocks_are_counted_from_the_preset_pace_and_twelve_seconds_off_the_table() {
        assert_eq!(block_ms(1), 12_000);
        assert_eq!(block_ms(10), 2_000);
        assert_eq!(block_ms(8453), 200);
        assert_eq!(block_ms(42_161), 250);
        assert_eq!(block_ms(31_337), BLOCK_MS_UNLISTED, "a chain not preset reads at twelve seconds");
        assert_eq!(blocks_in(8453, 768_000), 3840);
        assert_eq!(blocks_in(10, 768_000), 384);
        assert_eq!(blocks_in(1, 1), 1, "never zero blocks");
    }

    #[test]
    fn the_log_index_nodes_are_preset_on_the_five_chains_the_service_keeps() {
        let indexed: Vec<(u64, Vec<&str>)> = k7::PRESETS.iter().map(|n| (n.chain_id, log_indexes_of(n.chain_id).to_vec())).collect();
        assert_eq!(
            indexed,
            [
                (1, vec!["https://logs.galeed.xyz/mainnet"]),
                (11_155_111, vec!["https://logs.galeed.xyz/sepolia"]),
                (11_155_420, vec!["https://logs.galeed.xyz/op-sepolia"]),
                (10, vec!["https://logs.galeed.xyz/optimism"]),
                (8453, vec!["https://logs.galeed.xyz/base"]),
                (42_161, vec![]),
            ],
            "victim: one whose wide log reads the public nodes refuse"
        );
        for n in k7::PRESETS {
            assert!(n.log_indexes.iter().all(|u| !k7::factory_of(&n).contains(u)), "{}: a log index node is never a public node", n.name);
        }
    }
}
