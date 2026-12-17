const DIGITS: &[u8; 16] = b"0123456789abcdef";

pub fn lower(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len() * 2);
    for x in b {
        s.push(DIGITS[(x >> 4) as usize] as char);
        s.push(DIGITS[(x & 15) as usize] as char);
    }
    s
}

pub fn prefixed(b: &[u8]) -> String {
    format!("0x{}", lower(b))
}

fn nibble(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        _ => None,
    }
}

pub fn read_lower(s: &str) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    if b.len() % 2 != 0 {
        return None;
    }
    b.chunks(2).map(|p| Some(nibble(p[0])? << 4 | nibble(p[1])?)).collect()
}

pub fn fixed<const N: usize>(s: &str) -> Option<[u8; N]> {
    read_lower(s)?.try_into().ok()
}

pub fn is_address(s: &str) -> bool {
    s.len() == 42 && s.starts_with("0x") && read_lower(&s[2..]).is_some()
}

pub fn is_word(s: &str) -> bool {
    s.len() == 64 && read_lower(s).is_some()
}

pub fn address(s: &str) -> Option<String> {
    let t = s.trim();
    let body = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X"))?;
    let low = body.to_ascii_lowercase();
    (low.len() == 40 && read_lower(&low).is_some()).then(|| format!("0x{low}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_lowercase_hex_reads() {
        assert_eq!(super::read_lower("00ff"), Some(vec![0, 255]));
        assert_eq!(super::read_lower("00FF"), None);
        assert_eq!(super::read_lower("0"), None);
        assert!(super::is_address("0x00000000000000000000000000000000000000aa"));
        assert!(!super::is_address("0x00000000000000000000000000000000000000AA"));
        assert_eq!(super::address(" 0xAB00000000000000000000000000000000000000 ").as_deref(), Some("0xab00000000000000000000000000000000000000"));
    }
}
