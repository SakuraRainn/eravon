use crate::host::{Keys, Said};
use hkdf::Hkdf;
use sha2::Sha256;

pub struct Raw(pub [u8; 32]);

impl Keys for Raw {
    fn address(&self, _owner: &str) -> Result<String, Said> {
        eravon::cryptox::address_of_privkey(&self.0).map(|a| crate::hexs::prefixed(&a)).ok_or_else(|| ("E_MSG_KEY".into(), "no key".into()))
    }

    fn derive(&self, _owner: &str, info: &str) -> Result<[u8; 32], Said> {
        let mut out = [0u8; 32];
        Hkdf::<Sha256>::new(None, &self.0).expand(info.as_bytes(), &mut out).map_err(|_| ("E_MSG_KEY".to_string(), "expand".to_string()))?;
        Ok(out)
    }

    fn sign(&self, _owner: &str, text: &str) -> Result<[u8; 65], Said> {
        let mut b = format!("\x19Ethereum Signed Message:\n{}", text.len()).into_bytes();
        b.extend_from_slice(text.as_bytes());
        let (r, s, v) = eravon::cryptox::sign_digest(&self.0, &eravon::cryptox::keccak256(&b)).ok_or_else(|| ("E_MSG_KEY".to_string(), "sign".to_string()))?;
        let mut out = [0u8; 65];
        out[..32].copy_from_slice(&r);
        out[32..64].copy_from_slice(&s);
        out[64] = v;
        Ok(out)
    }
}
