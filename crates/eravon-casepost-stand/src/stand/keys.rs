use eravon_casepost::host::{Keys, Said};

pub struct Raw(pub [u8; 32]);

pub fn address(k: &[u8; 32]) -> String {
    eravon::cryptox::address_of_privkey(k).map(|a| eravon_casepost::hexs::prefixed(&a)).unwrap_or_default()
}

fn no(what: &str) -> Said {
    ("E_MSG_KEY".to_string(), what.to_string())
}

impl Keys for Raw {
    fn address(&self, _owner: &str) -> Result<String, Said> {
        Some(address(&self.0)).filter(|a| !a.is_empty()).ok_or_else(|| no("the stand's key is not a key of the curve"))
    }

    fn derive(&self, _owner: &str, info: &str) -> Result<[u8; 32], Said> {
        let prk = hmac(&[0u8; 32], &self.0);
        let mut m = info.as_bytes().to_vec();
        m.push(1);
        Ok(hmac(&prk, &m))
    }

    fn sign(&self, _owner: &str, text: &str) -> Result<[u8; 65], Said> {
        let mut b = format!("\x19Ethereum Signed Message:\n{}", text.len()).into_bytes();
        b.extend_from_slice(text.as_bytes());
        let (r, s, v) = eravon::cryptox::sign_digest(&self.0, &eravon::cryptox::keccak256(&b)).ok_or_else(|| no("the text could not be signed"))?;
        let mut out = [0u8; 65];
        out[..32].copy_from_slice(&r);
        out[32..64].copy_from_slice(&s);
        out[64] = v;
        Ok(out)
    }
}

fn hmac(key: &[u8], msg: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    k[..key.len()].copy_from_slice(key);
    let pad = |b: u8| k.iter().map(|x| x ^ b).collect::<Vec<u8>>();
    let mut inner = pad(0x36);
    inner.extend_from_slice(msg);
    let mut outer = pad(0x5c);
    outer.extend_from_slice(&eravon::cryptox::sha256(&inner));
    eravon::cryptox::sha256(&outer)
}
