#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: u16,
    pub head: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Answer {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.head.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str())
    }
}

pub fn head_of(raw: &[u8]) -> Option<(u16, Vec<(String, String)>, usize)> {
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let text = std::str::from_utf8(&raw[..end]).ok()?;
    let mut lines = text.split("\r\n");
    let status = lines.next()?.split_whitespace().nth(1)?.parse().ok()?;
    let head = lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect();
    Some((status, head, end + 4))
}

fn unchunk(mut b: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let eol = b.windows(2).position(|w| w == b"\r\n")?;
        let size_text = std::str::from_utf8(&b[..eol]).ok()?.split(';').next()?.trim();
        let size = usize::from_str_radix(size_text, 16).ok()?;
        b = &b[eol + 2..];
        if size == 0 {
            return Some(out);
        }
        out.extend_from_slice(b.get(..size)?);
        b = b.get(size + 2..)?;
    }
}

pub fn read(raw: &[u8], had_body: bool) -> Option<Answer> {
    let (status, head, at) = head_of(raw)?;
    let a = Answer { status, head, body: Vec::new() };
    if !had_body {
        return Some(a);
    }
    let rest = &raw[at..];
    let body = if a.header("transfer-encoding").is_some_and(|v| v.to_ascii_lowercase().contains("chunked")) {
        unchunk(rest)?
    } else if let Some(n) = a.header("content-length").and_then(|v| v.parse::<usize>().ok()) {
        rest.get(..n)?.to_vec()
    } else {
        rest.to_vec()
    };
    Some(Answer { body, ..a })
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_length_and_a_chunked_body_both_read() {
        let a = super::read(b"HTTP/1.1 201 Created\r\nContent-Length: 2\r\n\r\nok", true).unwrap();
        assert_eq!((a.status, a.body.as_slice()), (201, &b"ok"[..]));
        let c = super::read(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nab\r\n1\r\nc\r\n0\r\n\r\n", true).unwrap();
        assert_eq!(c.body, b"abc");
        assert_eq!(super::read(b"HTTP/1.1 415 Unsupported\r\nX-Reason: media only\r\n\r\n", false).unwrap().header("x-reason"), Some("media only"));
    }
}
