use crate::hexs;
use crate::json::{self, Value};
use crate::refuse::{self, Refusal, R};
use k256::schnorr::{Signature, SigningKey, VerifyingKey};
use sha2::{Digest as _, Sha256};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub id: [u8; 32],
    pub pubkey: [u8; 32],
    pub created_at: u64,
    pub kind: u32,
    pub tags: Vec<Vec<String>>,
    pub content: String,
    pub sig: [u8; 64],
}

pub fn serial(pubkey: &[u8; 32], created_at: u64, kind: u32, tags: &[Vec<String>], content: &str) -> String {
    let mut s = String::from("[0,\"");
    s.push_str(&hexs::lower(pubkey));
    s.push_str(&format!("\",{created_at},{kind},["));
    for (i, t) in tags.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        s.push('[');
        for (j, x) in t.iter().enumerate() {
            if j > 0 {
                s.push(',');
            }
            json::nip01_str(x, &mut s);
        }
        s.push(']');
    }
    s.push_str("],");
    json::nip01_str(content, &mut s);
    s.push(']');
    s
}

pub fn id_of(pubkey: &[u8; 32], created_at: u64, kind: u32, tags: &[Vec<String>], content: &str) -> [u8; 32] {
    Sha256::digest(serial(pubkey, created_at, kind, tags, content).as_bytes()).into()
}

pub fn signer(sk: &[u8; 32]) -> R<SigningKey> {
    SigningKey::from_bytes(sk).map_err(|_| Refusal::new(refuse::KEY, "the signing key is not a key of the curve"))
}

pub fn xonly(sk: &[u8; 32]) -> R<[u8; 32]> {
    Ok(signer(sk)?.verifying_key().to_bytes().into())
}

pub fn sign(sk: &[u8; 32], created_at: u64, kind: u32, tags: Vec<Vec<String>>, content: String) -> R<Event> {
    let k = signer(sk)?;
    let pubkey: [u8; 32] = k.verifying_key().to_bytes().into();
    let id = id_of(&pubkey, created_at, kind, &tags, &content);
    let mut aux = [0u8; 32];
    refuse::random(&mut aux)?;
    let sig = k.sign_raw(&id, &aux).map_err(|_| Refusal::new(refuse::KEY, "the signature could not be made"))?;
    Ok(Event { id, pubkey, created_at, kind, tags, content, sig: sig.to_bytes() })
}

impl Event {
    pub fn verify(&self) -> bool {
        if id_of(&self.pubkey, self.created_at, self.kind, &self.tags, &self.content) != self.id {
            return false;
        }
        let Ok(vk) = VerifyingKey::from_bytes(&self.pubkey) else { return false };
        let Ok(sig) = Signature::try_from(&self.sig[..]) else { return false };
        vk.verify_raw(&self.id, &sig).is_ok()
    }

    pub fn tag(&self, name: &str) -> Vec<&Vec<String>> {
        self.tags.iter().filter(|t| t.first().is_some_and(|n| n == name)).collect()
    }

    pub fn id_hex(&self) -> String {
        hexs::lower(&self.id)
    }

    pub fn pubkey_hex(&self) -> String {
        hexs::lower(&self.pubkey)
    }

    pub fn value(&self) -> Value {
        Value::Obj(vec![
            ("id".into(), Value::Str(hexs::lower(&self.id))),
            ("pubkey".into(), Value::Str(hexs::lower(&self.pubkey))),
            ("created_at".into(), Value::n(self.created_at)),
            ("kind".into(), Value::n(u64::from(self.kind))),
            ("tags".into(), Value::Arr(self.tags.iter().map(|t| Value::Arr(t.iter().map(|x| Value::s(x)).collect())).collect())),
            ("content".into(), Value::s(&self.content)),
            ("sig".into(), Value::Str(hexs::lower(&self.sig))),
        ])
    }

    pub fn wire(&self) -> String {
        json::wire(&self.value())
    }

    pub fn of(v: &Value) -> Option<Event> {
        let id = hexs::fixed::<32>(v.member("id")?.str()?)?;
        let pubkey = hexs::fixed::<32>(v.member("pubkey")?.str()?)?;
        let created_at = v.member("created_at")?.u64()?;
        let kind = u32::try_from(v.member("kind")?.u64()?).ok()?;
        let tags = v.member("tags")?.arr()?.iter().map(Value::str_list).collect::<Option<Vec<_>>>()?;
        let content = v.member("content")?.str()?.to_string();
        let sig = hexs::fixed::<64>(v.member("sig")?.str()?)?;
        Some(Event { id, pubkey, created_at, kind, tags, content, sig })
    }

    pub fn read(text: &str) -> Option<Event> {
        Event::of(&json::parse(text.as_bytes())?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_id_is_the_sha256_of_the_nip01_serial_computed_outside_this_crate() {
        let pk = hexs::fixed::<32>("79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798").unwrap();
        let tags = vec![vec!["p".to_string(), "x".to_string()]];
        assert_eq!(serial(&pk, 1700000000, 1, &tags, "hi"), r#"[0,"79be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798",1700000000,1,[["p","x"]],"hi"]"#);
        assert_eq!(hexs::lower(&id_of(&pk, 1700000000, 1, &tags, "hi")), "eda0d5ce9c65c1f82b0d79e8261cc599e2aee9b4898b3051ef6c27d0d809333e");
        assert_eq!(hexs::lower(&id_of(&pk, 1700000000, 1087, &[], "a\u{1}b\n\u{7f}")), "4c196d602ca32911bb9c2b2ed03e3590bd957e10495b13f9577332ebcc2bc8ac", "victim: a relay that recomputes a different id for a message with a control byte");
    }

    #[test]
    fn a_signed_event_verifies_and_one_changed_byte_does_not() {
        let sk = [7u8; 32];
        let e = sign(&sk, 1700000000, 1087, vec![vec!["type".into(), "note".into()]], "hello".into()).unwrap();
        assert!(e.verify());
        let back = Event::read(&e.wire()).unwrap();
        assert_eq!(back, e);
        let mut bad = e.clone();
        bad.content.push('!');
        assert!(!bad.verify(), "victim: a judge shown altered words under a valid signature");
        let mut bad = e;
        bad.sig[5] ^= 1;
        assert!(!bad.verify());
    }

    #[test]
    fn the_bip340_vector_zero_signs_as_published() {
        let sk = hexs::fixed::<32>("0000000000000000000000000000000000000000000000000000000000000003").unwrap();
        let k = signer(&sk).unwrap();
        assert_eq!(hexs::lower(&k.verifying_key().to_bytes()), "f9308a019258c31049344f85f89d5229b531c845836f99b08601f113bce036f9");
        let sig = k.sign_raw(&[0u8; 32], &[0u8; 32]).unwrap();
        assert_eq!(hexs::lower(&sig.to_bytes()), "e907831f80848d1069a5371b402410364bdf1c5f8307b0084c55f1ce2dca821525f66a4a85ea8b71e482a74f382d2ce5ebeee8fdb2172f477df4900d310536c0");
    }
}
