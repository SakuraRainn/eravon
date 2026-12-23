#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Added {
    pub chain_id: u64,
    pub node: &'static str,
    pub shipped: &'static [&'static [&'static str]],
}

pub const ADDED: [Added; 3] = [
    Added { chain_id: 10, node: "https://optimism.drpc.org", shipped: &[&["https://mainnet.optimism.io", "https://optimism.gateway.tenderly.co", "https://optimism-rpc.publicnode.com"]] },
    Added { chain_id: 11_155_420, node: "https://optimism-sepolia.drpc.org", shipped: &[&["https://sepolia.optimism.io", "https://optimism-sepolia.gateway.tenderly.co", "https://optimism-sepolia-rpc.publicnode.com"]] },
    Added {
        chain_id: 11_155_111,
        node: "https://sepolia.drpc.org",
        shipped: &[
            &["https://rpc.sepolia.ethpandaops.io", "https://sepolia.gateway.tenderly.co", "https://ethereum-sepolia-rpc.publicnode.com"],
            &["https://sepolia.gateway.tenderly.co", "https://ethereum-sepolia-rpc.publicnode.com", "https://rpc.sepolia.ethpandaops.io"],
        ],
    },
];
