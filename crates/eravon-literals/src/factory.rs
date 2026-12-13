#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Trade,
    Wallet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Factory {
    pub kind: Kind,
    pub chain_id: u64,
    pub name: &'static str,
    pub native: &'static str,
    pub block_ms: u64,
    pub nodes: &'static [&'static str],
}

pub const MAINNET: Factory = Factory {
    kind: Kind::Trade,
    chain_id: 1,
    name: "mainnet",
    native: "ETH",
    block_ms: 12_000,
    nodes: &["https://mainnet.gateway.tenderly.co", "https://rpc.mevblocker.io", "https://ethereum-rpc.publicnode.com"],
};

pub const OP: Factory = Factory {
    kind: Kind::Trade,
    chain_id: 10,
    name: "op-mainnet",
    native: "ETH",
    block_ms: 2_000,
    nodes: &["https://mainnet.optimism.io", "https://optimism.gateway.tenderly.co", "https://optimism-rpc.publicnode.com"],
};

pub const BASE: Factory = Factory {
    kind: Kind::Wallet,
    chain_id: 8453,
    name: "base",
    native: "ETH",
    block_ms: 200,
    nodes: &["https://mainnet.base.org", "https://base.gateway.tenderly.co", "https://base-rpc.publicnode.com"],
};

pub const ARBITRUM: Factory = Factory {
    kind: Kind::Wallet,
    chain_id: 42_161,
    name: "arbitrum",
    native: "ETH",
    block_ms: 250,
    nodes: &["https://arb1.arbitrum.io/rpc", "https://arbitrum.gateway.tenderly.co", "https://arbitrum-one-rpc.publicnode.com"],
};

pub const ROWS: [Factory; 4] = [MAINNET, OP, BASE, ARBITRUM];

pub fn row_of(chain_id: u64) -> Option<Factory> {
    ROWS.iter().copied().find(|r| r.chain_id == chain_id)
}

#[cfg(test)]
mod tests {
    fn host(url: &str) -> &str {
        url.trim_start_matches("https://").split(['/', ':']).next().unwrap_or_default()
    }

    #[test]
    fn each_factory_row_names_its_chain_once_with_three_nodes_of_three_hosts() {
        let mut ids: Vec<u64> = super::ROWS.iter().map(|r| r.chain_id).collect();
        ids.dedup();
        assert_eq!(ids.len(), super::ROWS.len(), "victim: two rows on one chain, the later never read");
        for r in super::ROWS {
            assert_eq!(r.nodes.len(), 3, "{}: three nodes", r.name);
            assert!(r.nodes.iter().all(|n| n.starts_with("https://")), "{}: every node over https", r.name);
            let mut hosts: Vec<&str> = r.nodes.iter().map(|n| host(n)).collect();
            hosts.sort_unstable();
            hosts.dedup();
            assert_eq!(hosts.len(), 3, "victim: a home whose one operator going down leaves the chain unread: {}", r.name);
            assert!(r.block_ms > 0 && !r.native.is_empty() && !r.name.is_empty(), "{}", r.name);
            assert_eq!(super::row_of(r.chain_id), Some(r));
        }
        assert_eq!(super::row_of(0), None);
        assert!(super::ROWS.iter().any(|r| r.kind == super::Kind::Trade) && super::ROWS.iter().any(|r| r.kind == super::Kind::Wallet), "both kinds have a row");
    }
}
