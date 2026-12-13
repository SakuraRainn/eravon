use crate::abi::{self, Ty, Val};
use crate::call::Call;
use crate::fault::{Fault, R};
use crate::order;
use crate::sol::{Ev, Fun};

pub const DEPOSIT_FOR_BURN: Fun = Fun { name: "depositForBurn", sig: "depositForBurn(uint256,uint32,bytes32,address,bytes32,uint256,uint32)" };
pub const RECEIVE_MESSAGE: Fun = Fun { name: "receiveMessage", sig: "receiveMessage(bytes,bytes)" };
pub const USED_NONCES: Fun = Fun { name: "usedNonces", sig: "usedNonces(bytes32)" };
pub const DEPOSIT_FOR_BURN_EV: Ev = Ev {
    name: "DepositForBurn",
    sig: "DepositForBurn(address,uint256,address,bytes32,uint32,bytes32,bytes32,uint256,uint32,bytes)",
    indexed: &[true, false, true, false, false, false, false, false, true, false],
};
pub const MESSAGE_SENT: Ev = Ev { name: "MessageSent", sig: "MessageSent(bytes)", indexed: &[false] };

pub const MESSAGE_VERSION: u32 = 1;
pub const BODY_VERSION: u32 = 1;
const BODY_AT: usize = 148;
const BODY_LEN: usize = 228;

fn word_of(v: u64) -> [u8; 32] {
    let mut w = [0u8; 32];
    w[24..].copy_from_slice(&v.to_be_bytes());
    w
}

pub fn padded(addr: &str) -> R<[u8; 32]> {
    let a = order::addr_of("收款人", addr)?;
    let mut w = [0u8; 32];
    w[12..].copy_from_slice(&a);
    Ok(w)
}

pub fn deposit_for_burn(messenger: &str, amount: &[u8; 32], domain: u32, recipient: &str, usdc: &str, min_finality: u32) -> R<Call> {
    let mut d = DEPOSIT_FOR_BURN.selector().to_vec();
    d.extend_from_slice(&abi::encode(&[
        Val::U256(*amount),
        Val::U256(word_of(u64::from(domain))),
        Val::B32(padded(recipient)?),
        Val::Addr(order::addr_of("被销毁的币", usdc)?),
        Val::B32([0u8; 32]),
        Val::U256([0u8; 32]),
        Val::U256(word_of(u64::from(min_finality))),
    ]));
    Ok(Call { to: order::addr_norm("TokenMessenger", messenger)?, data: d })
}

pub fn receive_message(transmitter: &str, message: &[u8], attestation: &[u8]) -> R<Call> {
    let mut d = RECEIVE_MESSAGE.selector().to_vec();
    d.extend_from_slice(&abi::encode(&[Val::Bytes(message.to_vec()), Val::Bytes(attestation.to_vec())]));
    Ok(Call { to: order::addr_norm("MessageTransmitter", transmitter)?, data: d })
}

pub fn used_nonces_ask(nonce: &[u8; 32]) -> Vec<u8> {
    let mut d = USED_NONCES.selector().to_vec();
    d.extend_from_slice(&abi::encode(&[Val::B32(*nonce)]));
    d
}

pub fn used_of(answer: &[u8]) -> R<bool> {
    let v = abi::decode(&[Ty::Uint], answer)?;
    Ok(v.first().ok_or_else(|| Fault::Abi("usedNonces 的答是空的".into()))?.word()?.iter().any(|b| *b != 0))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub version: u32,
    pub src: u32,
    pub dst: u32,
    pub nonce: [u8; 32],
    pub burn_token: [u8; 20],
    pub recipient: [u8; 20],
    pub amount: [u8; 32],
    pub expiration: [u8; 32],
}

fn u32_at(b: &[u8], at: usize) -> R<u32> {
    let x = b.get(at..at + 4).ok_or_else(|| Fault::Form("消息字节太短".into()))?;
    Ok(u32::from_be_bytes([x[0], x[1], x[2], x[3]]))
}

fn w32_at(b: &[u8], at: usize) -> R<[u8; 32]> {
    b.get(at..at + 32).and_then(|x| x.try_into().ok()).ok_or_else(|| Fault::Form("消息字节太短".into()))
}

fn addr_at(b: &[u8], at: usize) -> R<[u8; 20]> {
    let w = w32_at(b, at)?;
    if w[..12].iter().any(|x| *x != 0) {
        return Err(Fault::Form("消息里的地址格不是左补零的形".into()));
    }
    Ok(w[12..].try_into().unwrap_or([0u8; 20]))
}

pub fn message_of(b: &[u8]) -> R<Message> {
    if b.len() < BODY_AT + BODY_LEN {
        return Err(Fault::Form(format!("消息字节只有 {} 字节,短于 CCTP 第二版的销毁消息", b.len())));
    }
    let body = &b[BODY_AT..];
    let m = Message {
        version: u32_at(b, 0)?,
        src: u32_at(b, 4)?,
        dst: u32_at(b, 8)?,
        nonce: w32_at(b, 12)?,
        burn_token: addr_at(body, 4)?,
        recipient: addr_at(body, 36)?,
        amount: w32_at(body, 68)?,
        expiration: w32_at(body, 196)?,
    };
    if m.version != MESSAGE_VERSION || u32_at(body, 0)? != BODY_VERSION {
        return Err(Fault::Form(format!("消息的版本是 {}/{},不是 CCTP 第二版", m.version, u32_at(body, 0)?)));
    }
    Ok(m)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Burned {
    pub amount: [u8; 32],
    pub domain: u32,
    pub recipient: [u8; 32],
}

pub fn burned_of(topics: &[[u8; 32]], data: &[u8]) -> R<Burned> {
    if topics.first() != Some(&DEPOSIT_FOR_BURN_EV.topic0()) {
        return Err(Fault::Form("不是 DepositForBurn 那一条".into()));
    }
    let amount = w32_at(data, 0)?;
    let recipient = w32_at(data, 32)?;
    let d = w32_at(data, 64)?;
    if d[..28].iter().any(|x| *x != 0) {
        return Err(Fault::Form("DepositForBurn 的目标域格过大".into()));
    }
    Ok(Burned { amount, domain: u32::from_be_bytes([d[28], d[29], d[30], d[31]]), recipient })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(src: u32, dst: u32, nonce: u8, to: &str, amount: u64) -> Vec<u8> {
        let mut m = Vec::new();
        m.extend_from_slice(&MESSAGE_VERSION.to_be_bytes());
        m.extend_from_slice(&src.to_be_bytes());
        m.extend_from_slice(&dst.to_be_bytes());
        m.extend_from_slice(&[nonce; 32]);
        m.extend_from_slice(&[0u8; 32 * 3]);
        m.extend_from_slice(&2_000u32.to_be_bytes());
        m.extend_from_slice(&2_000u32.to_be_bytes());
        m.extend_from_slice(&BODY_VERSION.to_be_bytes());
        m.extend_from_slice(&padded("0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48").unwrap());
        m.extend_from_slice(&padded(to).unwrap());
        m.extend_from_slice(&word_of(amount));
        m.extend_from_slice(&[0u8; 32 * 4]);
        m
    }

    #[test]
    fn the_selectors_and_topics_are_the_ones_the_chain_answers_to() {
        assert_eq!(order::hex_of(&DEPOSIT_FOR_BURN.selector()), "0x8e0250ee");
        assert_eq!(order::hex_of(&RECEIVE_MESSAGE.selector()), "0x57ecfd28");
        assert_eq!(order::hex_of(&USED_NONCES.selector()), "0xfeb61724");
        assert_eq!(order::hex_of(&DEPOSIT_FOR_BURN_EV.topic0()), "0x0c8c1cbdc5190613ebd485511d4e2812cfa45eecb79d845893331fedad5130a5");
        assert_eq!(order::hex_of(&MESSAGE_SENT.topic0()), "0x8c5261668696ce22758910d05bab8f186d6eb247ceac2af2e82c7dc17669b036");
    }

    #[test]
    fn the_burn_mints_to_the_key_itself_with_no_caller_no_fee_and_the_standard_threshold() {
        let me = "0x98e503f35d0a019cb0a251ad243a4ccfcf371f46";
        let c = deposit_for_burn("0x28b5a0e9C621a5BadaA536219b3a228C8168cf5d", &word_of(5_000_000), 2, me, "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", 2_000).expect("the call");
        assert_eq!(c.data.len(), 4 + 32 * 7);
        let w = |i: usize| &c.data[4 + 32 * i..4 + 32 * (i + 1)];
        assert_eq!(w(1)[28..], 2u32.to_be_bytes(), "the target domain");
        assert_eq!(w(2), padded(me).unwrap(), "victim: one whose USDC is minted to an address that is not his");
        assert_eq!(w(4), [0u8; 32], "anyone may submit the message");
        assert_eq!(w(5), [0u8; 32], "no fee is taken from the amount");
        assert_eq!(w(6)[28..], 2_000u32.to_be_bytes(), "standard transfer");
    }

    #[test]
    fn a_message_is_read_at_its_fixed_offsets_and_a_short_or_wrong_version_is_refused() {
        let me = "0x98e503f35d0a019cb0a251ad243a4ccfcf371f46";
        let m = message_of(&sample(0, 2, 7, me, 5_000_000)).expect("reads");
        assert_eq!((m.src, m.dst, m.nonce), (0, 2, [7u8; 32]), "the nonce comes from the bytes themselves");
        assert_eq!(order::hex_of(&m.recipient), me);
        assert_eq!(m.amount, word_of(5_000_000));
        let mut short = sample(0, 2, 7, me, 1);
        short.truncate(300);
        assert!(message_of(&short).is_err());
        let mut v1 = sample(0, 2, 7, me, 1);
        v1[3] = 0;
        assert!(message_of(&v1).is_err(), "victim: one whose claim is built from a first-version message the contract will refuse");
    }

    #[test]
    fn the_burn_log_gives_amount_domain_and_recipient() {
        let mut data = word_of(9).to_vec();
        data.extend_from_slice(&padded("0x98e503f35d0a019cb0a251ad243a4ccfcf371f46").unwrap());
        data.extend_from_slice(&word_of(2));
        data.extend_from_slice(&[0u8; 32 * 5]);
        let b = burned_of(&[DEPOSIT_FOR_BURN_EV.topic0()], &data).expect("reads");
        assert_eq!((b.amount, b.domain), (word_of(9), 2));
        assert!(burned_of(&[MESSAGE_SENT.topic0()], &data).is_err());
        assert!(used_of(&word_of(1)).unwrap());
        assert!(!used_of(&word_of(0)).unwrap());
    }
}
