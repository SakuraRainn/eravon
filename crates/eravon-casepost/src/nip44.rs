use crate::b64;
use crate::refuse::{self, Refusal, R};
use chacha20::ChaCha20;
use chacha20::cipher::{KeyIvInit, StreamCipher};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use k256::schnorr::VerifyingKey;
use sha2::Sha256;

pub const PAYLOAD_MAX: usize = 256 * 1024;

pub fn conversation_key(sk: &[u8; 32], pk: &[u8; 32]) -> R<[u8; 32]> {
    let secret = k256::SecretKey::from_slice(sk).map_err(|_| Refusal::new(refuse::KEY, "the secret key is not a key of the curve"))?;
    let vk = VerifyingKey::from_bytes(pk).map_err(|_| Refusal::new(refuse::KEY, "the public key is not a point of the curve"))?;
    let shared = k256::ecdh::diffie_hellman(secret.to_nonzero_scalar(), vk.as_affine());
    let (prk, _) = Hkdf::<Sha256>::extract(Some(b"nip44-v2"), shared.raw_secret_bytes());
    Ok(prk.into())
}

struct Keys {
    cipher: [u8; 32],
    nonce: [u8; 12],
    mac: [u8; 32],
}

fn message_keys(ck: &[u8; 32], nonce: &[u8; 32]) -> R<Keys> {
    let h = Hkdf::<Sha256>::from_prk(ck).map_err(|_| Refusal::new(refuse::KEY, "the conversation key is short"))?;
    let mut okm = [0u8; 76];
    h.expand(nonce, &mut okm).map_err(|_| Refusal::new(refuse::KEY, "the message keys could not be expanded"))?;
    let mut k = Keys { cipher: [0; 32], nonce: [0; 12], mac: [0; 32] };
    k.cipher.copy_from_slice(&okm[..32]);
    k.nonce.copy_from_slice(&okm[32..44]);
    k.mac.copy_from_slice(&okm[44..]);
    Ok(k)
}

pub fn padded_len(len: usize) -> usize {
    if len <= 32 {
        return 32;
    }
    let next_power = 1usize << (usize::BITS - (len - 1).leading_zeros());
    let chunk = if next_power <= 256 { 32 } else { next_power / 8 };
    chunk * ((len - 1) / chunk + 1)
}

fn pad(plain: &[u8]) -> R<Vec<u8>> {
    if plain.is_empty() || plain.len() > crate::TEXT_MAX {
        return Err(Refusal::new(refuse::TOO_LONG, format!("{} bytes; one message holds 1 to {}", plain.len(), crate::TEXT_MAX)));
    }
    let mut out = (plain.len() as u16).to_be_bytes().to_vec();
    out.extend_from_slice(plain);
    out.resize(2 + padded_len(plain.len()), 0);
    Ok(out)
}

fn unpad(p: &[u8]) -> Option<Vec<u8>> {
    let short = u16::from_be_bytes([*p.first()?, *p.get(1)?]) as usize;
    let (head, len) = if short > 0 {
        (2, short)
    } else {
        let long = u32::from_be_bytes(p.get(2..6)?.try_into().ok()?) as usize;
        if long < 65536 {
            return None;
        }
        (6, long)
    };
    if p.len() != head + padded_len(len) {
        return None;
    }
    Some(p.get(head..head + len)?.to_vec())
}

pub fn encrypt_with(ck: &[u8; 32], plain: &[u8], nonce: &[u8; 32]) -> R<String> {
    let k = message_keys(ck, nonce)?;
    let mut body = pad(plain)?;
    ChaCha20::new(&k.cipher.into(), &k.nonce.into()).apply_keystream(&mut body);
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(&k.mac).map_err(|_| Refusal::new(refuse::KEY, "the mac key"))?;
    mac.update(nonce);
    mac.update(&body);
    let tag = mac.finalize().into_bytes();
    let mut out = vec![2u8];
    out.extend_from_slice(nonce);
    out.extend_from_slice(&body);
    out.extend_from_slice(&tag);
    Ok(b64::std_encode(&out))
}

pub fn encrypt(ck: &[u8; 32], plain: &[u8]) -> R<String> {
    let mut nonce = [0u8; 32];
    refuse::random(&mut nonce)?;
    encrypt_with(ck, plain, &nonce)
}

pub fn decrypt(ck: &[u8; 32], payload: &str) -> Option<Vec<u8>> {
    if payload.starts_with('#') || payload.len() > PAYLOAD_MAX * 4 / 3 + 4 {
        return None;
    }
    let raw = b64::std_decode(payload)?;
    if raw.len() < 99 || raw[0] != 2 {
        return None;
    }
    let nonce: [u8; 32] = raw[1..33].try_into().ok()?;
    let (body, tag) = raw[33..].split_at(raw.len() - 33 - 32);
    let k = message_keys(ck, &nonce).ok()?;
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(&k.mac).ok()?;
    mac.update(&nonce);
    mac.update(body);
    mac.verify_slice(tag).ok()?;
    let mut plain = body.to_vec();
    ChaCha20::new(&k.cipher.into(), &k.nonce.into()).apply_keystream(&mut plain);
    unpad(&plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hexs;

    #[test]
    fn the_padding_grows_by_the_published_steps() {
        let cases = [(1, 32), (16, 32), (32, 32), (33, 64), (37, 64), (45, 64), (49, 64), (64, 64), (65, 96), (100, 128), (111, 128), (200, 224), (250, 256), (320, 320), (383, 384), (384, 384), (400, 448), (500, 512), (512, 512), (515, 640), (700, 768), (800, 896), (900, 1024), (1020, 1024), (65536, 65536)];
        for (n, want) in cases {
            assert_eq!(padded_len(n), want, "{n}");
        }
    }

    #[test]
    fn the_first_published_vector_encrypts_to_its_payload() {
        let sk1 = hexs::fixed::<32>("0000000000000000000000000000000000000000000000000000000000000001").unwrap();
        let sk2 = hexs::fixed::<32>("0000000000000000000000000000000000000000000000000000000000000002").unwrap();
        let pk2 = crate::event::xonly(&sk2).unwrap();
        let ck = conversation_key(&sk1, &pk2).unwrap();
        assert_eq!(hexs::lower(&ck), "c41c775356fd92eadc63ff5a0dc1da211b268cbea22316767095b2871ea1412d");
        let nonce = hexs::fixed::<32>("0000000000000000000000000000000000000000000000000000000000000001").unwrap();
        let p = encrypt_with(&ck, b"a", &nonce).unwrap();
        assert_eq!(p, "AgAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAABee0G5VSK0/9YypIObAtDKfYEAjD35uVkHyB0F4DwrcNaCXlCWZKaArsGrY6M9wnuTMxWfp1RTN9Xga8no+kF5Vsb");
        assert_eq!(decrypt(&ck, &p).as_deref(), Some(&b"a"[..]));
        let pk1 = crate::event::xonly(&sk1).unwrap();
        assert_eq!(conversation_key(&sk2, &pk1).unwrap(), ck, "both sides reach one key");
    }

    #[test]
    fn a_changed_byte_and_a_wrong_key_open_nothing() {
        let ck = [9u8; 32];
        let p = encrypt(&ck, "案内消息".as_bytes()).unwrap();
        assert_eq!(decrypt(&ck, &p).as_deref(), Some("案内消息".as_bytes()));
        let mut raw = b64::std_decode(&p).unwrap();
        raw[40] ^= 1;
        assert_eq!(decrypt(&ck, &b64::std_encode(&raw)), None, "victim: a reader shown words a relay altered");
        assert_eq!(decrypt(&[8u8; 32], &p), None);
        assert_eq!(encrypt(&ck, &vec![b'x'; crate::TEXT_MAX + 1]).unwrap_err().name, refuse::TOO_LONG);
        assert!(encrypt(&ck, &vec![b'x'; crate::TEXT_MAX]).is_ok());
    }

    #[test]
    fn the_long_length_prefix_reads() {
        let len = 70_000usize;
        let mut p = vec![0u8, 0];
        p.extend_from_slice(&(len as u32).to_be_bytes());
        p.extend(std::iter::repeat_n(b'y', len));
        p.resize(6 + padded_len(len), 0);
        assert_eq!(unpad(&p).map(|v| v.len()), Some(len), "victim: a member whose client sends a long message in the newer frame");
        let mut short = vec![0u8, 0];
        short.extend_from_slice(&100u32.to_be_bytes());
        short.resize(6 + padded_len(100), 0);
        assert_eq!(unpad(&short), None, "a long frame under 65536 is not a frame");
    }
}
