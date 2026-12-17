use crate::abi::{self, Val};
use crate::fault::R;
use crate::order;
use eravon_terms::derive::keccak;

pub const DOMAIN_TYPE: &str = "EIP712Domain(string name,string version,uint256 chainId,address verifyingContract)";
pub const DOMAIN_NAME: &str = "Gnosis Protocol";
pub const DOMAIN_VERSION: &str = "v2";
pub const ORDER_TYPE: &str = "Order(address sellToken,address buyToken,address receiver,uint256 sellAmount,uint256 buyAmount,uint32 validTo,bytes32 appData,uint256 feeAmount,string kind,bool partiallyFillable,string sellTokenBalance,string buyTokenBalance)";
pub const CANCEL_TYPE: &str = "OrderCancellations(bytes[] orderUids)";
pub const KIND_SELL: &str = "sell";
pub const BALANCE_ERC20: &str = "erc20";
pub const TRADE_EVENT: &str = "Trade(address,address,address,uint256,uint256,uint256,bytes)";
pub const DOMAIN_SEPARATOR_CALL: &str = "domainSeparator()";
pub const VAULT_RELAYER_CALL: &str = "vaultRelayer()";

pub fn domain(name: &str, version: &str, chain_id: u64, verifying: &str) -> R<[u8; 32]> {
    let body = abi::encode(&[
        Val::B32(keccak(DOMAIN_TYPE.as_bytes())),
        Val::B32(keccak(name.as_bytes())),
        Val::B32(keccak(version.as_bytes())),
        Val::u64(chain_id),
        Val::Addr(order::addr_of("签名域的合约", verifying)?),
    ]);
    Ok(keccak(&body))
}

pub fn settlement_domain(chain_id: u64, settlement: &str) -> R<[u8; 32]> {
    domain(DOMAIN_NAME, DOMAIN_VERSION, chain_id, settlement)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub sell_token: String,
    pub buy_token: String,
    pub receiver: String,
    pub sell_amount: [u8; 32],
    pub buy_amount: [u8; 32],
    pub valid_to: u32,
    pub app_data: [u8; 32],
}

fn typed(domain: &[u8; 32], hash: &[u8; 32]) -> [u8; 32] {
    let mut pre = vec![0x19u8, 0x01];
    pre.extend_from_slice(domain);
    pre.extend_from_slice(hash);
    keccak(&pre)
}

pub fn order_hash(o: &Order) -> R<[u8; 32]> {
    let body = abi::encode(&[
        Val::B32(keccak(ORDER_TYPE.as_bytes())),
        Val::Addr(order::addr_of("卖出的币", &o.sell_token)?),
        Val::Addr(order::addr_of("换得的币", &o.buy_token)?),
        Val::Addr(order::addr_of("收款人", &o.receiver)?),
        Val::U256(o.sell_amount),
        Val::U256(o.buy_amount),
        Val::u64(u64::from(o.valid_to)),
        Val::B32(o.app_data),
        Val::U256([0u8; 32]),
        Val::B32(keccak(KIND_SELL.as_bytes())),
        Val::Bool(false),
        Val::B32(keccak(BALANCE_ERC20.as_bytes())),
        Val::B32(keccak(BALANCE_ERC20.as_bytes())),
    ]);
    Ok(keccak(&body))
}

pub fn order_digest(domain: &[u8; 32], o: &Order) -> R<[u8; 32]> {
    Ok(typed(domain, &order_hash(o)?))
}

pub fn uid(digest: &[u8; 32], owner: &str, valid_to: u32) -> R<Vec<u8>> {
    let mut out = digest.to_vec();
    out.extend_from_slice(&order::addr_of("下单人", owner)?);
    out.extend_from_slice(&valid_to.to_be_bytes());
    Ok(out)
}

pub fn cancel_digest(domain: &[u8; 32], uids: &[Vec<u8>]) -> [u8; 32] {
    let mut each = Vec::with_capacity(uids.len() * 32);
    for u in uids {
        each.extend_from_slice(&keccak(u));
    }
    let mut body = keccak(CANCEL_TYPE.as_bytes()).to_vec();
    body.extend_from_slice(&keccak(&each));
    typed(domain, &keccak(&body))
}

pub fn trade_topic() -> [u8; 32] {
    keccak(TRADE_EVENT.as_bytes())
}

pub fn selector(sig: &str) -> Vec<u8> {
    keccak(sig.as_bytes())[..4].to_vec()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trade {
    pub sell_amount: [u8; 32],
    pub buy_amount: [u8; 32],
    pub uid: Vec<u8>,
}

pub fn trade_of(data: &[u8]) -> R<Trade> {
    use crate::abi::Ty;
    let v = abi::decode(&[Ty::Addr, Ty::Addr, Ty::Uint, Ty::Uint, Ty::Uint, Ty::Bytes], data)?;
    Ok(Trade { sell_amount: v[2].word()?, buy_amount: v[3].word()?, uid: v[5].bytes()?.to_vec() })
}

pub fn app_data(app_code: &str, hook_target: &str, hook_data: &str, hook_gas: u64) -> String {
    format!(r#"{{"appCode":"{app_code}","metadata":{{"hooks":{{"pre":[{{"callData":"{hook_data}","gasLimit":"{hook_gas}","target":"{hook_target}"}}],"version":"0.1.0"}}}},"version":"1.3.0"}}"#)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_signed_forms_are_the_settlement_contracts_and_the_order_services() {
        let hx = |b: &[u8]| crate::order::hex_of(b);
        assert_eq!(hx(&keccak(ORDER_TYPE.as_bytes())), "0xd5a25ba2e97094ad7d83dc28a6572da797d6b3e7fc6663bd93efb789fc17e489", "GPv2Order.TYPE_HASH");
        assert_eq!(hx(&keccak(CANCEL_TYPE.as_bytes())), "0x4c89efb91ae246f78d2fe68b47db2fa1444a121a4f2dc3fda7a5a408c2e3588e", "the order service's OrderCancellations TYPE_HASH");
        let settlement = "0x9008D19f58AAbD9eD0D60971565AA8510560ab41";
        assert_eq!(hx(&settlement_domain(1, settlement).unwrap()), "0xc078f884a2676e1345748b1feace7b0abee5d00ecadb6e574dcdd109a63e8943", "domainSeparator() read on Ethereum");
        assert_eq!(hx(&settlement_domain(8453, settlement).unwrap()), "0xd72ffa789b6fae41254d0b5a13e6e1e92ed947ec6a251edf1cf0b6c02c257b4b", "domainSeparator() read on Base");
    }

    const SETTLEMENT: &str = "0x9008D19f58AAbD9eD0D60971565AA8510560ab41";

    #[test]
    fn the_order_digest_moves_with_every_field_and_the_uid_carries_owner_and_expiry() {
        let d = settlement_domain(1, SETTLEMENT).unwrap();
        assert_ne!(d, settlement_domain(8453, SETTLEMENT).unwrap(), "victim: one whose order signed for one chain is good on another");
        let base = Order { sell_token: "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48".into(), buy_token: "0xeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee".into(), receiver: "0x00000000000000000000000000000000000000b1".into(), sell_amount: [1; 32], buy_amount: [2; 32], valid_to: 1_000, app_data: [3; 32] };
        let h = order_digest(&d, &base).unwrap();
        for changed in [Order { receiver: "0x00000000000000000000000000000000000000b2".into(), ..base.clone() }, Order { buy_amount: [1; 32], ..base.clone() }, Order { valid_to: 1_001, ..base.clone() }, Order { app_data: [4; 32], ..base.clone() }] {
            assert_ne!(order_digest(&d, &changed).unwrap(), h, "victim: one whose signature also covers an order with another receiver, floor, expiry or hook");
        }
        let u = uid(&h, &base.receiver, base.valid_to).unwrap();
        assert_eq!(u.len(), 56);
        assert_eq!(&u[52..], &1_000u32.to_be_bytes());
        assert_ne!(cancel_digest(&d, &[u.clone()]), cancel_digest(&d, &[uid(&h, &base.receiver, 1_001).unwrap()]));
    }

    #[test]
    fn the_domain_type_hash_is_the_standard_one() {
        assert_eq!(order::hex_of(&keccak(DOMAIN_TYPE.as_bytes())), "0x8b73c3c69bb8fe3d512ecc4cf759cc79239f7b179b0ffacaa9a75d522b39400f");
    }
}
