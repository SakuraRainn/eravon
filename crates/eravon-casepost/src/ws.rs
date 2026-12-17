use crate::{b64, sha1};
use std::time::{Duration, Instant};

pub const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
pub const MESSAGE_LIMIT: usize = 1 << 20;
pub const HEAD_LIMIT: usize = 16 * 1024;

pub trait Pipe {
    fn put(&mut self, b: &[u8], within: Duration) -> Result<(), String>;
    fn take(&mut self, buf: &mut [u8], wait: Duration) -> Result<Option<usize>, Stop>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    Closed,
    Broke(String),
}

impl Pipe for eravon_net::Line {
    fn put(&mut self, b: &[u8], within: Duration) -> Result<(), String> {
        if crate::halt::on() {
            return Err("halted".into());
        }
        self.send(b, within).map_err(|f| format!("{f:?}"))
    }

    fn take(&mut self, buf: &mut [u8], wait: Duration) -> Result<Option<usize>, Stop> {
        let until = Instant::now() + wait;
        loop {
            if crate::halt::on() {
                return Err(Stop::Closed);
            }
            let left = until.saturating_duration_since(Instant::now());
            match self.read(buf, left.min(eravon_net::SLICE)) {
                Ok(None) if !left.is_zero() && Instant::now() < until => continue,
                Ok(x) => return Ok(x),
                Err(eravon_net::Fail::Closed) => return Err(Stop::Closed),
                Err(f) => return Err(Stop::Broke(format!("{f:?}"))),
            }
        }
    }
}

pub fn accept_of(key: &str) -> String {
    b64::std_encode(&sha1::digest(format!("{key}{GUID}").as_bytes()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Frame {
    Text(String),
    Binary(Vec<u8>),
    Ping(Vec<u8>),
    Pong(Vec<u8>),
    Close(Option<u16>),
}

pub fn encode(op: u8, payload: &[u8], mask: Option<[u8; 4]>) -> Vec<u8> {
    let mut out = vec![0x80 | op];
    let m = if mask.is_some() { 0x80 } else { 0 };
    match payload.len() {
        n if n < 126 => out.push(m | n as u8),
        n if n <= 0xffff => {
            out.push(m | 126);
            out.extend_from_slice(&(n as u16).to_be_bytes());
        }
        n => {
            out.push(m | 127);
            out.extend_from_slice(&(n as u64).to_be_bytes());
        }
    }
    match mask {
        Some(k) => {
            out.extend_from_slice(&k);
            out.extend(payload.iter().enumerate().map(|(i, b)| b ^ k[i % 4]));
        }
        None => out.extend_from_slice(payload),
    }
    out
}

#[derive(Debug, PartialEq, Eq)]
pub enum Bad {
    Protocol(&'static str),
    TooBig,
    NotText,
}

impl Bad {
    pub fn code(&self) -> u16 {
        match self {
            Bad::Protocol(_) => 1002,
            Bad::TooBig => 1009,
            Bad::NotText => 1007,
        }
    }
}

#[derive(Default)]
pub struct Reader {
    buf: Vec<u8>,
    parts: Vec<u8>,
    part_op: Option<u8>,
}

impl Reader {
    pub fn feed(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
    }

    pub fn next(&mut self, from_server: bool) -> Result<Option<Frame>, Bad> {
        loop {
            let b = &self.buf;
            if b.len() < 2 {
                return Ok(None);
            }
            let fin = b[0] & 0x80 != 0;
            if b[0] & 0x70 != 0 {
                return Err(Bad::Protocol("reserved bits set"));
            }
            let op = b[0] & 0x0f;
            let masked = b[1] & 0x80 != 0;
            if from_server == masked {
                return Err(Bad::Protocol(if from_server { "a masked frame from the server" } else { "an unmasked frame from the client" }));
            }
            let (len, at) = match b[1] & 0x7f {
                126 => {
                    if b.len() < 4 {
                        return Ok(None);
                    }
                    (u64::from(u16::from_be_bytes([b[2], b[3]])), 4)
                }
                127 => {
                    if b.len() < 10 {
                        return Ok(None);
                    }
                    let n = u64::from_be_bytes(b[2..10].try_into().unwrap_or([0; 8]));
                    if n >> 63 != 0 {
                        return Err(Bad::Protocol("the length's top bit is set"));
                    }
                    (n, 10)
                }
                n => (u64::from(n), 2),
            };
            if len > MESSAGE_LIMIT as u64 {
                return Err(Bad::TooBig);
            }
            let len = len as usize;
            let key_at = at;
            let body_at = at + if masked { 4 } else { 0 };
            if b.len() < body_at + len {
                return Ok(None);
            }
            let mut payload = b[body_at..body_at + len].to_vec();
            if masked {
                let k = [b[key_at], b[key_at + 1], b[key_at + 2], b[key_at + 3]];
                payload.iter_mut().enumerate().for_each(|(i, x)| *x ^= k[i % 4]);
            }
            self.buf.drain(..body_at + len);
            match op {
                0x8..=0xa => {
                    if !fin || len > 125 {
                        return Err(Bad::Protocol("a control frame split or longer than 125"));
                    }
                    return Ok(Some(match op {
                        0x8 => Frame::Close((payload.len() >= 2).then(|| u16::from_be_bytes([payload[0], payload[1]]))),
                        0x9 => Frame::Ping(payload),
                        _ => Frame::Pong(payload),
                    }));
                }
                0x1 | 0x2 => {
                    if self.part_op.is_some() {
                        return Err(Bad::Protocol("a new message inside a split one"));
                    }
                    if fin {
                        return finish(op, payload).map(Some);
                    }
                    self.part_op = Some(op);
                    self.parts = payload;
                }
                0x0 => {
                    let Some(first) = self.part_op else { return Err(Bad::Protocol("a continuation with nothing to continue")) };
                    if self.parts.len() + payload.len() > MESSAGE_LIMIT {
                        return Err(Bad::TooBig);
                    }
                    self.parts.extend_from_slice(&payload);
                    if fin {
                        self.part_op = None;
                        return finish(first, std::mem::take(&mut self.parts)).map(Some);
                    }
                }
                _ => return Err(Bad::Protocol("an unknown opcode")),
            }
        }
    }
}

fn finish(op: u8, payload: Vec<u8>) -> Result<Frame, Bad> {
    if op == 0x1 {
        String::from_utf8(payload).map(Frame::Text).map_err(|_| Bad::NotText)
    } else {
        Ok(Frame::Binary(payload))
    }
}

pub struct Client<P: Pipe> {
    pipe: P,
    reader: Reader,
    pub host: String,
    last_heard: Instant,
    pinged: Option<Instant>,
    closed: bool,
}

pub const WRITE_WITHIN: Duration = Duration::from_secs(10);
pub const PING_EVERY: Duration = Duration::from_secs(45);
pub const PONG_WITHIN: Duration = Duration::from_secs(20);

fn head_value<'a>(head: &'a str, name: &str) -> Vec<&'a str> {
    head.lines().skip(1).filter_map(|l| l.split_once(':')).filter(|(k, _)| k.trim().eq_ignore_ascii_case(name)).map(|(_, v)| v.trim()).collect()
}

fn has_token(head: &str, name: &str, token: &str) -> bool {
    head_value(head, name).iter().any(|v| v.split(',').any(|t| t.trim().eq_ignore_ascii_case(token)))
}

pub fn handshake<P: Pipe>(mut pipe: P, host: &str, path: &str, wait: Duration) -> Result<Client<P>, String> {
    let mut nonce = [0u8; 16];
    crate::refuse::random(&mut nonce).map_err(|r| r.said())?;
    let key = b64::std_encode(&nonce);
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n",
        eravon_net::USER_AGENT
    );
    pipe.put(req.as_bytes(), WRITE_WITHIN)?;
    let until = Instant::now() + wait;
    let mut got: Vec<u8> = Vec::new();
    let mut buf = [0u8; 4096];
    let end = loop {
        if let Some(i) = got.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if got.len() > HEAD_LIMIT {
            return Err("the handshake answer head is too long".into());
        }
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err("the relay did not answer the handshake in time".into());
        }
        match pipe.take(&mut buf, left) {
            Ok(Some(n)) => got.extend_from_slice(&buf[..n]),
            Ok(None) => {}
            Err(Stop::Closed) => return Err("closed".into()),
            Err(Stop::Broke(w)) => return Err(w),
        }
    };
    let head = String::from_utf8_lossy(&got[..end]).to_string();
    let status = head.lines().next().and_then(|l| l.split_whitespace().nth(1)).and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
    if status != 101 {
        return Err(format!("the relay answered {status}, not an upgrade"));
    }
    if !has_token(&head, "upgrade", "websocket") || !has_token(&head, "connection", "upgrade") {
        return Err("the relay's answer does not upgrade to websocket".into());
    }
    let accept = head_value(&head, "sec-websocket-accept");
    if accept.len() != 1 || accept[0] != accept_of(&key) {
        return Err("the relay's Sec-WebSocket-Accept does not match the key".into());
    }
    if !head_value(&head, "sec-websocket-extensions").is_empty() || !head_value(&head, "sec-websocket-protocol").is_empty() {
        return Err("the relay chose an extension or a subprotocol that was not asked for".into());
    }
    let mut reader = Reader::default();
    reader.feed(&got[end + 4..]);
    Ok(Client { pipe, reader, host: host.to_string(), last_heard: Instant::now(), pinged: None, closed: false })
}

impl<P: Pipe> Client<P> {
    fn mask() -> [u8; 4] {
        let mut k = [0u8; 4];
        let _ = crate::refuse::random(&mut k);
        k
    }

    pub fn send_text(&mut self, s: &str) -> Result<(), String> {
        if self.closed {
            return Err("closed".into());
        }
        self.pipe.put(&encode(0x1, s.as_bytes(), Some(Self::mask())), WRITE_WITHIN).inspect_err(|_| self.closed = true)
    }

    fn control(&mut self, op: u8, payload: &[u8]) -> Result<(), String> {
        self.pipe.put(&encode(op, payload, Some(Self::mask())), WRITE_WITHIN).inspect_err(|_| self.closed = true)
    }

    pub fn recv(&mut self, wait: Duration) -> Result<Option<String>, Stop> {
        let until = Instant::now() + wait;
        let mut buf = [0u8; 16384];
        loop {
            match self.reader.next(true) {
                Ok(Some(Frame::Text(t))) => {
                    self.last_heard = Instant::now();
                    return Ok(Some(t));
                }
                Ok(Some(Frame::Binary(_))) => self.last_heard = Instant::now(),
                Ok(Some(Frame::Ping(p))) => {
                    self.last_heard = Instant::now();
                    self.control(0xa, &p).map_err(Stop::Broke)?;
                }
                Ok(Some(Frame::Pong(_))) => {
                    self.last_heard = Instant::now();
                    self.pinged = None;
                }
                Ok(Some(Frame::Close(_))) => {
                    let _ = self.control(0x8, &1000u16.to_be_bytes());
                    self.closed = true;
                    return Err(Stop::Broke("the relay closed the connection".into()));
                }
                Ok(None) => {}
                Err(bad) => {
                    let _ = self.control(0x8, &bad.code().to_be_bytes());
                    self.closed = true;
                    return Err(Stop::Broke(format!("{bad:?}")));
                }
            }
            if let Some(at) = self.pinged
                && at.elapsed() > PONG_WITHIN
            {
                self.closed = true;
                return Err(Stop::Broke("the relay did not answer a ping".into()));
            }
            if self.pinged.is_none() && self.last_heard.elapsed() > PING_EVERY {
                self.control(0x9, b"k").map_err(Stop::Broke)?;
                self.pinged = Some(Instant::now());
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            match self.pipe.take(&mut buf, left.min(Duration::from_millis(250))) {
                Ok(Some(n)) => self.reader.feed(&buf[..n]),
                Ok(None) => {}
                Err(s) => {
                    self.closed = true;
                    return Err(s);
                }
            }
        }
    }

    pub fn close(mut self) {
        if !self.closed {
            let _ = self.pipe.put(&encode(0x8, &1000u16.to_be_bytes(), Some(Self::mask())), Duration::from_secs(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rfc_6455_accept_value() {
        assert_eq!(accept_of("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    #[test]
    fn frames_read_back_and_each_broken_frame_closes() {
        let mut r = Reader::default();
        r.feed(&encode(0x1, "你好".as_bytes(), None));
        assert_eq!(r.next(true), Ok(Some(Frame::Text("你好".into()))));
        let mut r = Reader::default();
        r.feed(&encode(0x1, b"x", Some([1, 2, 3, 4])));
        assert_eq!(r.next(true), Err(Bad::Protocol("a masked frame from the server")), "victim: a client that trusts a malformed server");
        let mut r = Reader::default();
        let mut f = encode(0x1, b"x", None);
        f[0] |= 0x40;
        r.feed(&f);
        assert!(matches!(r.next(true), Err(Bad::Protocol(_))));
        let mut r = Reader::default();
        r.feed(&encode(0x9, &[0u8; 126], None));
        assert!(matches!(r.next(true), Err(Bad::Protocol(_))), "a control frame over 125 bytes");
        let mut r = Reader::default();
        r.feed(&encode(0x1, &[0xff, 0xfe], None));
        assert_eq!(r.next(true), Err(Bad::NotText));
    }

    #[test]
    fn a_split_message_joins_and_a_ping_between_its_parts_comes_through() {
        let mut r = Reader::default();
        let mut first = encode(0x1, b"ab", None);
        first[0] &= 0x7f;
        r.feed(&first);
        r.feed(&encode(0x9, b"p", None));
        r.feed(&encode(0x0, b"cd", None));
        assert_eq!(r.next(true), Ok(Some(Frame::Ping(b"p".to_vec()))));
        assert_eq!(r.next(true), Ok(Some(Frame::Text("abcd".into()))));
        let mut r = Reader::default();
        let mut big = vec![0x81u8, 127];
        big.extend_from_slice(&((MESSAGE_LIMIT as u64) + 1).to_be_bytes());
        r.feed(&big);
        assert_eq!(r.next(true), Err(Bad::TooBig));
    }

    struct Fake {
        answer: Vec<u8>,
        sent: Vec<u8>,
    }

    impl Pipe for Fake {
        fn put(&mut self, b: &[u8], _: Duration) -> Result<(), String> {
            self.sent.extend_from_slice(b);
            Ok(())
        }
        fn take(&mut self, buf: &mut [u8], _: Duration) -> Result<Option<usize>, Stop> {
            if self.answer.is_empty() {
                return Ok(None);
            }
            let key = String::from_utf8_lossy(&self.sent).lines().find_map(|l| l.strip_prefix("Sec-WebSocket-Key: ").map(str::to_string)).unwrap_or_default();
            let a = String::from_utf8_lossy(&self.answer).replace("{ACCEPT}", &accept_of(&key)).into_bytes();
            self.answer.clear();
            buf[..a.len()].copy_from_slice(&a);
            Ok(Some(a.len()))
        }
    }

    #[test]
    fn the_handshake_checks_the_accept_value() {
        let ok = Fake { answer: b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {ACCEPT}\r\n\r\n".to_vec(), sent: Vec::new() };
        let c = handshake(ok, "r.example", "/", Duration::from_secs(1)).expect("upgrades");
        assert!(String::from_utf8_lossy(&c.pipe.sent).contains("User-Agent: ERAVON\r\n"), "victim: a relay that answers 503 to a request without a user agent");
        let wrong = Fake { answer: b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: AAAA\r\n\r\n".to_vec(), sent: Vec::new() };
        assert!(handshake(wrong, "r.example", "/", Duration::from_secs(1)).is_err(), "victim: a user whose messages go to whatever answers on the port");
        let ext = Fake { answer: b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {ACCEPT}\r\nSec-WebSocket-Extensions: permessage-deflate\r\n\r\n".to_vec(), sent: Vec::new() };
        assert!(handshake(ext, "r.example", "/", Duration::from_secs(1)).is_err());
        let no = Fake { answer: b"HTTP/1.1 503 Busy\r\n\r\n".to_vec(), sent: Vec::new() };
        assert!(handshake(no, "r.example", "/", Duration::from_secs(1)).err().is_some_and(|e| e.contains("503")));
    }
}
