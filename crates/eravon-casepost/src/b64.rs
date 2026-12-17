const STD: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

fn encode_with(b: &[u8], alpha: &[u8; 64], pad: bool) -> String {
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for chunk in b.chunks(3) {
        let n = match chunk.len() {
            3 => (u32::from(chunk[0]) << 16) | (u32::from(chunk[1]) << 8) | u32::from(chunk[2]),
            2 => (u32::from(chunk[0]) << 16) | (u32::from(chunk[1]) << 8),
            _ => u32::from(chunk[0]) << 16,
        };
        let keep = chunk.len() + 1;
        for i in 0..4 {
            if i < keep {
                out.push(alpha[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else if pad {
                out.push('=');
            }
        }
    }
    out
}

fn decode_with(s: &str, alpha: &[u8; 64], pad: bool) -> Option<Vec<u8>> {
    let b = s.as_bytes();
    let body: &[u8] = if pad {
        if b.len() % 4 != 0 {
            return None;
        }
        let trim = b.iter().rev().take_while(|c| **c == b'=').count();
        if trim > 2 {
            return None;
        }
        &b[..b.len() - trim]
    } else {
        if b.len() % 4 == 1 {
            return None;
        }
        b
    };
    let val = |c: u8| alpha.iter().position(|a| *a == c).map(|p| p as u32);
    let mut out = Vec::with_capacity(body.len() * 3 / 4);
    for chunk in body.chunks(4) {
        let mut n: u32 = 0;
        for (i, c) in chunk.iter().enumerate() {
            n |= val(*c)? << (18 - 6 * i);
        }
        match chunk.len() {
            4 => out.extend_from_slice(&[(n >> 16) as u8, (n >> 8) as u8, n as u8]),
            3 => {
                if n & 0xff != 0 {
                    return None;
                }
                out.extend_from_slice(&[(n >> 16) as u8, (n >> 8) as u8]);
            }
            2 => {
                if n & 0xffff != 0 {
                    return None;
                }
                out.push((n >> 16) as u8);
            }
            _ => return None,
        }
    }
    if pad && !b.is_empty() && body.len() % 4 == 0 && b.len() != body.len() {
        return None;
    }
    Some(out)
}

pub fn std_encode(b: &[u8]) -> String {
    encode_with(b, STD, true)
}

pub fn std_decode(s: &str) -> Option<Vec<u8>> {
    decode_with(s, STD, true)
}

pub fn url_encode(b: &[u8]) -> String {
    encode_with(b, URL, false)
}

pub fn url_decode(s: &str) -> Option<Vec<u8>> {
    decode_with(s, URL, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rfc_4648_vectors_in_both_alphabets() {
        let cases: [(&str, &str); 7] = [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg=="), ("fooba", "Zm9vYmE="), ("foobar", "Zm9vYmFy")];
        for (plain, coded) in cases {
            assert_eq!(std_encode(plain.as_bytes()), coded);
            assert_eq!(std_decode(coded).as_deref(), Some(plain.as_bytes()));
            let bare = coded.trim_end_matches('=');
            assert_eq!(url_encode(plain.as_bytes()), bare);
            assert_eq!(url_decode(bare).as_deref(), Some(plain.as_bytes()));
        }
        assert_eq!(std_encode(&[0xfb, 0xff]), "+/8=");
        assert_eq!(url_encode(&[0xfb, 0xff]), "-_8");
    }

    #[test]
    fn a_non_canonical_tail_and_a_wrong_pad_do_not_read() {
        assert_eq!(std_decode("Zh=="), None, "the low bits of the last symbol must be zero");
        assert_eq!(std_decode("Zg="), None);
        assert_eq!(std_decode("Zg"), None);
        assert_eq!(url_decode("Zg=="), None);
        assert_eq!(std_decode("Z==="), None);
    }
}
