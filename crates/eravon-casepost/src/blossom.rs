use crate::event;
use crate::file;
use crate::hexs;
use crate::http;
use crate::json::{self, Value};
use crate::observe::{self, Role};
use crate::refuse::{self, Refusal, R};
use std::time::Duration;

pub const PUT_FLOOR: Duration = Duration::from_secs(10);
pub const PUT_RATE: u64 = 128 * 1024;

pub fn put_within(bytes: usize) -> Duration {
    PUT_FLOOR + Duration::from_secs(bytes as u64 / PUT_RATE)
}

pub const GET_WITHIN: Duration = Duration::from_secs(120);
pub const HEAD_WITHIN: Duration = Duration::from_secs(10);
pub const TOKEN_LIFE: u64 = 300;

pub fn token(sk: &[u8; 32], verb: &str, x: &[u8; 32], server: &str, now: u64) -> R<String> {
    let host = eravon_net::read_address(server).map(|t| t.host).unwrap_or_default();
    let e = event::sign(
        sk,
        now,
        crate::KIND_FILE_AUTH,
        vec![
            vec!["t".into(), verb.into()],
            vec!["expiration".into(), (now + TOKEN_LIFE).to_string()],
            vec!["x".into(), hexs::lower(x)],
            vec!["server".into(), host],
        ],
        format!("{verb} an encrypted case file"),
    )?;
    Ok(format!("Nostr {}", crate::b64::url_encode(e.wire().as_bytes())))
}

fn status_refusal(server: &str, status: u16, reason: &str) -> Refusal {
    let what = format!("{server} answered {status}{}", if reason.is_empty() { String::new() } else { format!(": {reason}") });
    match status {
        415 => Refusal::new(refuse::FILES_MEDIA, what),
        413 => Refusal::new(refuse::FILES_TOO_LARGE, what),
        401 | 403 => Refusal::new(refuse::FILES_REFUSED, what),
        _ => Refusal::new(refuse::FILES_DOWN, what),
    }
}

fn exchange(server: &str, request: &[u8], within: Duration, max: usize) -> R<Vec<u8>> {
    if crate::halt::on() {
        return Err(Refusal::new(refuse::FILES_DOWN, format!("{server}: the program is locking")));
    }
    let t = file::files_target(server)?;
    eravon_net::exchange(&t, request, &eravon_net::Limits { deadline: within, max_answer: max }).map_err(|f| Refusal::new(refuse::FILES_DOWN, format!("{server}: {f:?}")))
}

pub fn upload(server: &str, sk: &[u8; 32], ct: &[u8], now: u64) -> R<String> {
    let asked = observe::ask(server, Role::Files, observe::UPLOAD);
    let r = uploaded(server, sk, ct, now);
    observe::done(asked, &r);
    r
}

fn uploaded(server: &str, sk: &[u8; 32], ct: &[u8], now: u64) -> R<String> {
    let t = file::files_target(server)?;
    let x = file::sha256(ct);
    let auth = token(sk, "upload", &x, server, now)?;
    let path = format!("{}/upload", t.path.trim_end_matches('/'));
    let head = format!(
        "PUT {path} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nAuthorization: {auth}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nX-SHA-256: {}\r\nConnection: close\r\n\r\n",
        t.authority(),
        eravon_net::USER_AGENT,
        ct.len(),
        hexs::lower(&x)
    );
    if crate::halt::on() {
        return Err(Refusal::new(refuse::FILES_DOWN, format!("{server}: the program is locking")));
    }
    crate::moving::report(0, Some(ct.len() as u64));
    let raw = eravon_net::exchange_sent(&t, head.as_bytes(), ct, &eravon_net::Limits { deadline: put_within(ct.len()), max_answer: 1 << 20 }, &mut |sent, total| crate::moving::report(sent, total))
        .map_err(|f| Refusal::new(refuse::FILES_DOWN, format!("{server}: {f:?}")))?;
    let a = http::read(&raw, true).ok_or_else(|| Refusal::new(refuse::FILES_DOWN, format!("{server}: the answer is not HTTP")))?;
    if !(200..300).contains(&a.status) {
        return Err(status_refusal(server, a.status, a.header("x-reason").unwrap_or_default()));
    }
    let v = json::parse(&a.body).ok_or_else(|| Refusal::new(refuse::FILES_DOWN, format!("{server}: the upload answer is not JSON")))?;
    let sha = v.member("sha256").and_then(Value::str).unwrap_or_default();
    let size = v.member("size").and_then(Value::u64);
    if sha != hexs::lower(&x) || size != Some(ct.len() as u64) {
        return Err(Refusal::new(refuse::FILES_DOWN, format!("{server}: the upload answer names other bytes")));
    }
    let url = v.member("url").and_then(Value::str).filter(|u| file::fetchable(u)).map(str::to_string);
    Ok(url.unwrap_or_else(|| format!("{}/{}", server.trim_end_matches('/'), hexs::lower(&x))))
}

pub fn fetch(url: &str, bytes: u64, retry_key: Option<(&[u8; 32], &[u8; 32], u64)>) -> R<Vec<u8>> {
    let asked = observe::ask(url, Role::Files, observe::FETCH);
    let r = fetched(url, bytes, retry_key);
    observe::done(asked, &r);
    r
}

fn fetched(url: &str, bytes: u64, retry_key: Option<(&[u8; 32], &[u8; 32], u64)>) -> R<Vec<u8>> {
    if !file::fetchable(url) {
        return Err(Refusal::new(refuse::URL, format!("not fetched: {url}")));
    }
    let t = file::files_target(url)?;
    if t.scheme == eravon_net::Scheme::Https {
        return pulled(url, bytes, retry_key);
    }
    let max = usize::try_from(bytes).unwrap_or(usize::MAX).saturating_add(64 * 1024);
    let limits = eravon_net::Limits { deadline: GET_WITHIN, max_answer: max };
    let got = eravon_net::get(&t, &limits).map_err(|f| Refusal::new(refuse::FILES_DOWN, format!("{url}: {f:?}")))?;
    match got.status {
        200 => Ok(got.body),
        401 => match retry_key {
            Some((sk, x, now)) => {
                let auth = token(sk, "get", x, url, now)?;
                let req = format!("GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nAuthorization: {auth}\r\nConnection: close\r\n\r\n", t.path, t.authority(), eravon_net::USER_AGENT);
                let raw = exchange(url, req.as_bytes(), GET_WITHIN, max)?;
                let a = http::read(&raw, true).ok_or_else(|| Refusal::new(refuse::FILES_DOWN, format!("{url}: the answer is not HTTP")))?;
                if a.status == 200 { Ok(a.body) } else { Err(fetch_refusal(url, a.status)) }
            }
            None => Err(fetch_refusal(url, 401)),
        },
        s => Err(fetch_refusal(url, s)),
    }
}

fn pull_once(url: &str, bytes: u64, headers: &[(&str, &str)]) -> R<(u16, Vec<u8>)> {
    if crate::halt::on() {
        return Err(Refusal::new(refuse::FILES_DOWN, format!("{url}: the program is locking")));
    }
    let mut out = Vec::new();
    let p = eravon_net::Pull { idle: GET_WITHIN, most: bytes.saturating_add(64 * 1024), stop: crate::halt::flag() };
    crate::moving::report(0, Some(bytes));
    let got = eravon_net::pull_headed(url, &p, headers, &mut out, &mut |seen, length| crate::moving::report(seen, length.or(Some(bytes))))
        .map_err(|f| Refusal::new(refuse::FILES_DOWN, format!("{url}: {f:?}")))?;
    Ok((got.status, out))
}

fn pulled(url: &str, bytes: u64, retry_key: Option<(&[u8; 32], &[u8; 32], u64)>) -> R<Vec<u8>> {
    match pull_once(url, bytes, &[])? {
        (200, body) => Ok(body),
        (401, _) => match retry_key {
            Some((sk, x, now)) => {
                let auth = token(sk, "get", x, url, now)?;
                match pull_once(url, bytes, &[("Authorization", auth.as_str())])? {
                    (200, body) => Ok(body),
                    (s, _) => Err(fetch_refusal(url, s)),
                }
            }
            None => Err(fetch_refusal(url, 401)),
        },
        (s, _) => Err(fetch_refusal(url, s)),
    }
}

fn fetch_refusal(url: &str, status: u16) -> Refusal {
    match status {
        404 | 410 => Refusal::new(refuse::FILE_GONE, format!("{url} answered {status}: the server no longer holds the file")),
        s => Refusal::new(refuse::FILES_DOWN, format!("{url} answered {s}")),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Takes {
    Yes,
    MediaOnly,
    Refused,
    Down,
}

impl Takes {
    pub fn word(self) -> &'static str {
        match self {
            Takes::Yes => "ok",
            Takes::MediaOnly => "mediaOnly",
            Takes::Refused => "refused",
            Takes::Down => "unreachable",
        }
    }
}

pub fn probe(server: &str, sk: &[u8; 32], now: u64) -> Takes {
    let asked = observe::ask(server, Role::Files, observe::PROBE);
    let t = probed(server, sk, now);
    if let Some(a) = asked {
        match t {
            Takes::Yes => observe::said(a, observe::ANSWERED, None),
            Takes::MediaOnly => observe::said(a, observe::REFUSED, Some(refuse::FILES_MEDIA)),
            Takes::Refused => observe::said(a, observe::REFUSED, Some(refuse::FILES_REFUSED)),
            Takes::Down => observe::said(a, observe::DOWN, Some(refuse::FILES_DOWN)),
        }
    }
    t
}

fn probed(server: &str, sk: &[u8; 32], now: u64) -> Takes {
    let Ok(t) = file::files_target(server) else { return Takes::Down };
    let sample = [0u8; 1024];
    let x = file::sha256(&sample);
    let Ok(auth) = token(sk, "upload", &x, server, now) else { return Takes::Down };
    let path = format!("{}/upload", t.path.trim_end_matches('/'));
    let req = format!(
        "HEAD {path} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nAuthorization: {auth}\r\nX-SHA-256: {}\r\nX-Content-Length: 1024\r\nX-Content-Type: application/octet-stream\r\nConnection: close\r\n\r\n",
        t.authority(),
        eravon_net::USER_AGENT,
        hexs::lower(&x)
    );
    let Ok(mut line) = eravon_net::line(&t, &eravon_net::Limits { deadline: HEAD_WITHIN, max_answer: 64 * 1024 }) else { return Takes::Down };
    if line.send(req.as_bytes(), HEAD_WITHIN).is_err() {
        return Takes::Down;
    }
    let mut got = Vec::new();
    let mut buf = [0u8; 4096];
    let until = std::time::Instant::now() + HEAD_WITHIN;
    while http::head_of(&got).is_none() && got.len() < 64 * 1024 {
        let left = until.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return Takes::Down;
        }
        match line.read(&mut buf, left) {
            Ok(Some(n)) => got.extend_from_slice(&buf[..n]),
            Ok(None) => {}
            Err(_) => break,
        }
    }
    match http::head_of(&got).map(|h| h.0) {
        Some(200..=299) => Takes::Yes,
        Some(415) => Takes::MediaOnly,
        Some(401 | 403) => Takes::Refused,
        Some(_) | None => Takes::Down,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_token_carries_each_part_and_reads_back_without_padding() {
        let t = token(&[9u8; 32], "upload", &[1; 32], "https://Files.Example/up", 1000).unwrap();
        let body = t.strip_prefix("Nostr ").unwrap();
        assert!(!body.contains('='), "url alphabet, no padding");
        let e = crate::event::Event::read(&String::from_utf8(crate::b64::url_decode(body).unwrap()).unwrap()).unwrap();
        assert!(e.verify());
        assert_eq!(e.kind, crate::KIND_FILE_AUTH);
        let get = |n: &str| e.tag(n).first().and_then(|t| t.get(1)).cloned().unwrap_or_default();
        assert_eq!((get("t"), get("expiration"), get("server")), ("upload".into(), "1300".into(), "files.example".into()), "victim: a token replayed at another server");
        assert_eq!(get("x"), hexs::lower(&[1; 32]));
    }

    #[test]
    fn each_refused_upload_has_its_name() {
        assert_eq!(status_refusal("s", 415, "").name, refuse::FILES_MEDIA);
        assert_eq!(status_refusal("s", 413, "").name, refuse::FILES_TOO_LARGE);
        assert_eq!(status_refusal("s", 401, "").name, refuse::FILES_REFUSED);
        assert_eq!(status_refusal("s", 500, "").name, refuse::FILES_DOWN);
        assert_eq!(fetch_refusal("u", 404).name, refuse::FILE_GONE);
    }
}
