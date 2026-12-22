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

pub fn public_node(url: &str) -> bool {
    crate::rest::of_lane(url).is_none() && !url.trim().starts_with(crate::rest::PLACE_SCHEME) && eravon_net::parse(url).is_some_and(|t| !eravon_net::only_nearby(&t.host))
}

pub fn preset_in(chain_id: u64, table: &str) -> bool {
    k7::network_of(chain_id).is_some() && table.split(' ').any(public_node)
}

pub fn preset_registry(chain_id: u64, registry: &[u8; 20]) -> bool {
    let hex = eravon::hexfmt::encode(registry);
    k7::network_of(chain_id).is_some() && k7::STANDARD_TABLE.logic.eq_ignore_ascii_case(&hex)
}

pub fn keeps_its_nodes(chain_id: u64, registry: &[u8; 20], kept: &[String]) -> bool {
    preset_registry(chain_id, registry) && kept.iter().any(|n| public_node(n))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub chain_id: u64,
    pub registry: &'static str,
    pub from_block: u64,
}

pub const ROWS: [Row; 6] = [
    Row { chain_id: 11_155_111, registry: k7::JUDGE_REGISTRIES_SEPOLIA[0].address, from_block: k7::JUDGE_REGISTRIES_SEPOLIA[0].from_block },
    Row { chain_id: 1, registry: k7::JUDGE_REGISTRIES_MAINNET[0].address, from_block: k7::JUDGE_REGISTRIES_MAINNET[0].from_block },
    Row { chain_id: 11_155_420, registry: k7::JUDGE_REGISTRIES_OP_SEPOLIA[0].address, from_block: k7::JUDGE_REGISTRIES_OP_SEPOLIA[0].from_block },
    Row { chain_id: 10, registry: k7::JUDGE_REGISTRIES_OP[0].address, from_block: k7::JUDGE_REGISTRIES_OP[0].from_block },
    Row { chain_id: 8453, registry: k7::JUDGE_REGISTRIES_BASE[0].address, from_block: k7::JUDGE_REGISTRIES_BASE[0].from_block },
    Row { chain_id: 84_532, registry: k7::JUDGE_REGISTRIES_BASE_SEPOLIA[0].address, from_block: k7::JUDGE_REGISTRIES_BASE_SEPOLIA[0].from_block },
];

pub fn deployed_at(chain_id: u64, at: &[u8; 20]) -> Option<u64> {
    let hex = eravon::hexfmt::encode(at);
    let registry = ROWS.iter().filter(|r| r.chain_id == chain_id && r.registry.eq_ignore_ascii_case(&hex)).map(|r| r.from_block);
    let revocations = crate::revoke::row(chain_id).filter(|r| r.at.eq_ignore_ascii_case(&hex)).map(|r| r.from_block);
    let book = crate::book::ROWS.iter().filter(|(c, a, _)| *c == chain_id && a.eq_ignore_ascii_case(&hex)).map(|(_, _, b)| *b);
    registry.chain(revocations).chain(book).min()
}

pub fn logs_from(chain_id: u64, addresses: &[[u8; 20]], from: u64) -> u64 {
    let deployed: Option<Vec<u64>> = addresses.iter().map(|a| deployed_at(chain_id, a)).collect();
    deployed.and_then(|d| d.into_iter().min()).map_or(from, |d| from.max(d))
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
    fn a_preset_chain_is_judged_by_a_node_on_the_internet_and_the_standard_table_it_keeps() {
        for n in k7::PRESETS {
            let nodes: Vec<String> = k7::factory_of(&n).iter().map(|u| u.to_string()).collect();
            assert!(keeps_its_nodes(n.chain_id, &logic(), &nodes), "{}: its factory nodes", n.name);
            assert!(keeps_its_nodes(n.chain_id, &logic(), &[nodes[0].clone(), "http://127.0.0.1:8545".into()]), "{}: one factory node beside one on this machine", n.name);
            assert!(keeps_its_nodes(n.chain_id, &logic(), &["https://own.example/v2/key".into()]), "{}: the owner's own public node alone; victim: one whose node refuses a wide log read and who waits a minute at each read", n.name);
            assert!(!keeps_its_nodes(n.chain_id, &logic(), &["http://127.0.0.1:8545".into()]), "{}: a node on this machine alone; victim: one on a fork at a preset chain id whose own records would read as not on chain", n.name);
            assert!(!keeps_its_nodes(n.chain_id, &[0x77; 20], &nodes), "{}: a custom registry at the preset chain id", n.name);
            let place = crate::endpoints::place_of(nodes[0].as_str());
            assert!(preset_in(n.chain_id, &format!("{place} {}", crate::endpoints::place_of("http://127.0.0.1:8545"))), "{}: a read whose table holds a factory node", n.name);
            assert!(!preset_in(n.chain_id, &crate::endpoints::place_of("http://127.0.0.1:8545")), "{}: a read on an inline node of this machine alone", n.name);
        }
        assert!(!keeps_its_nodes(31_337, &logic(), &["http://127.0.0.1:8545".into()]), "a chain not preset keeps none");
        assert!(!preset_in(31_337, "") && !preset_in(1, "") && !preset_in(31_337, "https://own.example/"));
        assert!(!preset_in(1, &crate::endpoints::place_of(&crate::rest::lane("https://api.etherscan.io/v2/api", 1))), "a REST service is no node");
    }

    #[test]
    fn a_node_reached_only_nearby_is_told_from_one_on_the_internet() {
        for near in ["127.0.0.1", "localhost", "a.localhost", "[::1]", "0.0.0.0", "10.0.0.3", "172.16.9.1", "192.168.1.7", "169.254.1.1", "100.64.0.9", "[fd00::7]", "[fe80::1]", "[::ffff:192.168.1.7]", "anvil", "node.local", "host.docker.internal", "nas.lan", "node.home.arpa"] {
            assert!(!public_node(&format!("http://{near}:8545")), "{near}; victim: one on a local fork whose logs would come from the real chain");
        }
        for far in ["rpc.mevblocker.io", "own.example", "8.8.8.8", "100.128.0.1", "172.32.0.1", "[2606:4700::1111]", "lan.example"] {
            assert!(public_node(&format!("https://{far}/v1")), "{far}; victim: one with a public node of their own given no log index");
        }
    }

    #[test]
    fn a_factory_node_written_another_way_is_preset_alike_where_it_is_kept_and_where_it_is_read() {
        for n in k7::PRESETS {
            let first = k7::factory_of(&n)[0];
            let (scheme, rest) = first.split_once("://").expect("a url");
            let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
            let tail = if path.is_empty() { String::new() } else { format!("/{path}") };
            let mut ways = vec![format!("{scheme}://{}{tail}", host.to_ascii_uppercase()), format!("{scheme}://{host}:443{tail}")];
            if path.is_empty() {
                ways.push(format!("{first}/"));
            }
            for w in ways {
                let kept = keeps_its_nodes(n.chain_id, &logic(), std::slice::from_ref(&w));
                let read = preset_in(n.chain_id, &crate::endpoints::place_of(&w));
                assert!(kept && read, "{}: {w} is the factory node {first}; victim: one shown the preset log index unused while reads ask it, and given no new preset index (kept {kept}, read {read})", n.name);
            }
        }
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
    fn the_log_index_nodes_are_preset_on_the_six_chains_the_service_keeps() {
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
                (84_532, vec!["https://logs.galeed.xyz/base-sepolia"]),
            ],
            "victim: one whose wide log reads the public nodes refuse"
        );
        for n in k7::PRESETS {
            assert!(n.log_indexes.iter().all(|u| !k7::factory_of(&n).contains(u)), "{}: a log index node is never a public node", n.name);
        }
    }
}
