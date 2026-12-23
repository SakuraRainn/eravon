use crate::deploy::Deployment;
use crate::lang::Key;

pub const DEPLOYMENTS: [Deployment; 7] = [
    of_preset(PRESET_MAINNET, crate::deploy::Kind::Wizard, Key::DeployMainnet, STANDARD_REGISTRY, 26_087_229),
    of_preset(PRESET_SEPOLIA, crate::deploy::Kind::TestOnly, Key::SetChainSepolia, "0xC29410B882c4C3b77e33659d2f06ac563e7B08a3", 11_715_660),
    of_preset(PRESET_OP_SEPOLIA, crate::deploy::Kind::TestOnly, Key::SetChainOpSepolia, STANDARD_REGISTRY, 52_436_763),
    Deployment {
        name: "arbitrum-one",
        label: Key::ChainArbitrumOne,
        kind: crate::deploy::Kind::Legacy,
        chain_id: 42_161,
        registry: STANDARD_REGISTRY,
        from_block: 511_445_184,
        nodes: &["https://arb1.arbitrum.io/rpc", "https://arbitrum.gateway.tenderly.co"],
        log_indexes: &[],
        own: (),
    },
    of_preset(PRESET_OP, crate::deploy::Kind::Preset, Key::ChainOpMainnet, STANDARD_REGISTRY, 157_735_914),
    of_preset(PRESET_BASE, crate::deploy::Kind::Preset, Key::ChainBase, STANDARD_REGISTRY, 52_140_621),
    of_preset(PRESET_BASE_SEPOLIA, crate::deploy::Kind::TestOnly, Key::SetChainBaseSepolia, STANDARD_REGISTRY, 74_004_532),
];

pub const STANDARD_REGISTRY: &str = "0x36Ea8A857a5FE813429d4D9947000C644A88809A";

pub type DeployOwn = ();

const PRESET_MAINNET: eravon_literals::constants::Network = eravon_literals::constants::NETWORK_MAINNET;
const PRESET_SEPOLIA: eravon_literals::constants::Network = eravon_literals::constants::NETWORK_SEPOLIA;
const PRESET_OP_SEPOLIA: eravon_literals::constants::Network = eravon_literals::constants::NETWORK_OP_SEPOLIA;
const PRESET_OP: eravon_literals::constants::Network = eravon_literals::constants::NETWORK_OP;
const PRESET_BASE: eravon_literals::constants::Network = eravon_literals::constants::NETWORK_BASE;
const PRESET_BASE_SEPOLIA: eravon_literals::constants::Network = eravon_literals::constants::NETWORK_BASE_SEPOLIA;

const fn of_preset(n: eravon_literals::constants::Network, kind: crate::deploy::Kind, label: Key, registry: &'static str, from_block: u64) -> Deployment {
    Deployment { name: n.name, label, kind, chain_id: n.chain_id, registry, from_block, nodes: n.factory, log_indexes: n.log_indexes, own: () }
}

pub fn seed_log_indexes(c: &mut eravon_seal::ground::Chain) -> bool {
    if !eravon_chain::deploy::keeps_its_nodes(c.chain_id, &c.registry, &c.nodes) {
        return false;
    }
    let mut changed = false;
    for u in eravon_chain::deploy::log_indexes_of(c.chain_id) {
        if c.log_indexes_seeded.iter().any(|x| x == u) {
            continue;
        }
        if !c.log_indexes.iter().any(|x| x == u) {
            c.log_indexes.push(u.to_string());
        }
        c.log_indexes_seeded.push(u.to_string());
        changed = true;
    }
    changed
}

pub fn seed_nodes(c: &mut eravon_seal::ground::Chain) -> bool {
    if !eravon_chain::deploy::preset_registry(c.chain_id, &c.registry) {
        return false;
    }
    let mut changed = false;
    for a in eravon_literals::shipped::ADDED.iter().filter(|a| a.chain_id == c.chain_id) {
        if c.nodes_seeded.iter().any(|x| x == a.node) || !a.shipped.iter().any(|s| c.nodes == *s) {
            continue;
        }
        c.nodes.push(a.node.to_string());
        c.nodes_seeded.push(a.node.to_string());
        changed = true;
    }
    changed
}

pub fn same_index(chain: u64, a: &str, b: &str) -> bool {
    let at = |u: &str| crate::chainx::typed(&format!("{chain}={u}")).ok().map(|x| x.url.for_transport().trim_end_matches('/').to_string());
    a == b || at(a).is_some_and(|x| at(b) == Some(x))
}

pub fn index_offered(c: &mut eravon_seal::ground::Chain, taken: &[&str]) {
    if !eravon_chain::deploy::preset_registry(c.chain_id, &c.registry) {
        return;
    }
    for u in eravon_chain::deploy::log_indexes_of(c.chain_id) {
        let mut held = false;
        for i in 0..c.log_indexes.len() {
            if same_index(c.chain_id, &c.log_indexes[i], u) {
                c.log_indexes[i] = u.to_string();
                held = true;
            }
        }
        if (held || taken.contains(&u)) && !c.log_indexes_seeded.iter().any(|x| x == u) {
            c.log_indexes_seeded.push(u.to_string());
        }
    }
}

pub const DEPLOY_DEFAULT: &str = "mainnet";

pub const DEPLOY_CODE_HASH: &str = "0xfa97a1d9b22fab2b52f4e27c9a965b32734c40001b565ab365d05c887118f57d";

#[cfg(test)]
mod tests {
    #[test]
    fn every_network_has_its_deployment_row_on_its_chain() {
        for n in eravon_literals::constants::PRESETS {
            if n.kind == eravon_literals::constants::PresetKind::Wallet {
                assert!(super::DEPLOYMENTS.iter().all(|d| d.chain_id != n.chain_id || d.kind == crate::deploy::Kind::Legacy), "{}: a wallet chain carries no deployment a new home is offered", n.name);
                continue;
            }
            let row = super::DEPLOYMENTS.iter().find(|d| d.name == n.name).unwrap_or_else(|| panic!("{}: no deployment row", n.name));
            assert_eq!(row.chain_id, n.chain_id, "{}", n.name);
            assert_eq!(row.nodes, n.factory, "{}: the deployment row carries every factory node of the preset", n.name);
            assert_eq!(row.kind == crate::deploy::Kind::Wizard, n.name == super::DEPLOY_DEFAULT, "{}", n.name);
            assert_eq!(row.kind == crate::deploy::Kind::TestOnly, n.kind == eravon_literals::constants::PresetKind::Test, "{}", n.name);
        }
        assert!(eravon_literals::constants::PRESETS.iter().any(|n| n.name == super::DEPLOY_DEFAULT), "the default row is a network's");
    }

    #[test]
    fn the_deployment_test_set_is_the_test_presets_in_their_order() {
        let set: Vec<u64> = crate::deploy::test_set().map(|d| d.chain_id).collect();
        let presets: Vec<u64> = eravon_literals::constants::presets_of(eravon_literals::constants::PresetKind::Test).map(|n| n.chain_id).collect();
        assert_eq!(set, presets, "victim: one whose test home lays chains the deployment table does not hold, or in another order");
        assert_eq!(set, eravon_literals::constants::factory_set(true).iter().map(|n| n.chain_id).collect::<Vec<_>>());
    }
}
