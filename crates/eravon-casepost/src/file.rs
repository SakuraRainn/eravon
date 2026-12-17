use crate::refuse::{self, Refusal, R};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::ChaCha20Poly1305;
use sha2::{Digest as _, Sha256};

pub const NAME_MAX: usize = 120;

pub struct Sealed {
    pub key: [u8; 32],
    pub nonce: [u8; 12],
    pub ct: Vec<u8>,
    pub x: [u8; 32],
    pub ox: [u8; 32],
}

pub fn sha256(b: &[u8]) -> [u8; 32] {
    Sha256::digest(b).into()
}

pub fn seal(plain: &[u8]) -> R<Sealed> {
    if plain.len() as u64 > crate::FILE_MAX {
        return Err(Refusal::new(refuse::TOO_LARGE, format!("{} bytes; one file holds at most {}", plain.len(), crate::FILE_MAX)));
    }
    let mut key = [0u8; 32];
    let mut nonce = [0u8; 12];
    refuse::random(&mut key)?;
    refuse::random(&mut nonce)?;
    let ct = ChaCha20Poly1305::new(&key.into()).encrypt(&nonce.into(), plain).map_err(|_| Refusal::new(refuse::KEY, "the file could not be sealed"))?;
    Ok(Sealed { key, nonce, x: sha256(&ct), ox: sha256(plain), ct })
}

pub fn open(ct: &[u8], x: &[u8; 32], ox: &[u8; 32], key: &[u8; 32], nonce: &[u8; 12]) -> R<Vec<u8>> {
    if sha256(ct) != *x {
        return Err(Refusal::new(refuse::FILE_HASH, "the file server returned bytes whose hash is not the one in the message"));
    }
    let plain = ChaCha20Poly1305::new(key.into()).decrypt(nonce.into(), ct).map_err(|_| Refusal::new(refuse::FILE_HASH, "the file does not open with its key"))?;
    if sha256(&plain) != *ox {
        return Err(Refusal::new(refuse::FILE_HASH, "the opened file's hash is not the one in the message"));
    }
    Ok(plain)
}

const RESERVED: [&str; 22] = ["con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9"];

pub fn clean_name(name: &str) -> Option<String> {
    if name.contains('/') || name.contains('\\') || name.contains("..") || name.chars().any(|c| c.is_control()) {
        return None;
    }
    let t = name.trim().trim_end_matches(['.', ' ']);
    if t.is_empty() {
        return None;
    }
    let stem = t.split('.').next().unwrap_or_default().to_ascii_lowercase();
    if RESERVED.contains(&stem.as_str()) || t.contains([':', '*', '?', '"', '<', '>', '|']) {
        return None;
    }
    let mut out = String::new();
    for c in t.chars() {
        if out.len() + c.len_utf8() > NAME_MAX {
            break;
        }
        out.push(c);
    }
    Some(out)
}

pub fn name_for(path_name: &str) -> R<String> {
    let base: String = path_name.chars().map(|c| if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c }).collect();
    let base = base.replace("..", "_");
    clean_name(&base).ok_or_else(|| Refusal::new(refuse::FILE_NAME, format!("no usable name in {path_name:?}")))
}

pub fn loopback(host: &str) -> bool {
    let h = host.trim_start_matches('[').trim_end_matches(']');
    h == "localhost" || h.parse::<std::net::IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

pub fn fetchable(url: &str) -> bool {
    match eravon_net::read_address(url) {
        Ok(t) => t.scheme == eravon_net::Scheme::Https || loopback(&t.host),
        Err(_) => false,
    }
}

pub fn ws_target(url: &str) -> R<eravon_net::Target> {
    let bad = || Refusal::new(refuse::URL, format!("not a relay address: {url}"));
    let (scheme, rest) = url.trim().split_once("://").ok_or_else(bad)?;
    let http = match scheme.to_ascii_lowercase().as_str() {
        "wss" => format!("https://{rest}"),
        "ws" => format!("http://{rest}"),
        _ => return Err(bad()),
    };
    let t = eravon_net::read_address(&http).map_err(|_| bad())?;
    if t.scheme == eravon_net::Scheme::Http && !loopback(&t.host) {
        return Err(bad());
    }
    Ok(t)
}

pub fn files_target(url: &str) -> R<eravon_net::Target> {
    let t = eravon_net::read_address(url).map_err(|_| Refusal::new(refuse::URL, format!("not a file server address: {url}")))?;
    if t.scheme == eravon_net::Scheme::Http && !loopback(&t.host) {
        return Err(Refusal::new(refuse::URL, format!("a file server is reached over https: {url}")));
    }
    Ok(t)
}

pub fn relay_url(raw: &str) -> R<String> {
    let t = ws_target(raw)?;
    let scheme = if t.scheme == eravon_net::Scheme::Https { "wss" } else { "ws" };
    let path = if t.path == "/" { String::new() } else { t.path.clone() };
    Ok(format!("{scheme}://{}{path}", t.authority()))
}

pub fn files_url(raw: &str) -> R<String> {
    let t = files_target(raw)?;
    let path = t.path.trim_end_matches('/');
    Ok(format!("{}://{}{path}", t.scheme.as_str(), t.authority()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_opens_only_with_both_hashes_right() {
        let s = seal(b"invoice").unwrap();
        assert_eq!(s.ct.len(), 7 + 16);
        assert_eq!(open(&s.ct, &s.x, &s.ox, &s.key, &s.nonce).unwrap(), b"invoice");
        let mut swapped = s.ct.clone();
        swapped[0] ^= 1;
        assert_eq!(open(&swapped, &s.x, &s.ox, &s.key, &s.nonce).unwrap_err().name, refuse::FILE_HASH, "victim: a receiver handed other bytes by the file server");
        assert_eq!(open(&s.ct, &s.x, &[0; 32], &s.key, &s.nonce).unwrap_err().name, refuse::FILE_HASH);
    }

    #[test]
    fn names_that_climb_out_or_are_reserved_are_refused() {
        assert_eq!(clean_name("合同.pdf").as_deref(), Some("合同.pdf"));
        for bad in ["../x", "a/b", "a\\b", "CON.txt", "nul", "a\u{0}b", "..", " ", "a:b"] {
            assert!(clean_name(bad).is_none(), "{bad:?}");
        }
        assert!(clean_name(&"长".repeat(200)).unwrap().len() <= NAME_MAX);
        assert_eq!(name_for("a/b:c.txt").unwrap(), "a_b_c.txt");
    }

    #[test]
    fn only_https_or_loopback_plain_addresses_are_reached() {
        assert!(fetchable("https://files.example/abc"));
        assert!(fetchable("http://127.0.0.1:8080/abc"));
        assert!(!fetchable("http://files.example/abc"));
        assert!(!fetchable("file:///etc/passwd"));
        assert_eq!(relay_url("wss://Relay.Example/").unwrap(), "wss://relay.example");
        assert_eq!(relay_url("ws://127.0.0.1:7000").unwrap(), "ws://127.0.0.1:7000");
        assert_eq!(relay_url("ws://relay.example").unwrap_err().name, refuse::URL);
        assert_eq!(files_url("https://F.example/").unwrap(), "https://f.example");
    }
}
