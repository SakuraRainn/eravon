use eravon_casepost::event::Event;
use eravon_casepost::json::{self, Value};
use eravon_casepost::{b64, file, hexs};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Store = Arc<Mutex<BTreeMap<String, Vec<u8>>>>;

pub fn start(k: &super::Knobs) -> std::io::Result<String> {
    let l = TcpListener::bind("127.0.0.1:0")?;
    let port = l.local_addr()?.port();
    let url = if k.tls.0.is_some() { format!("https://localhost:{port}") } else { format!("http://127.0.0.1:{port}") };
    let store: Store = Arc::new(Mutex::new(BTreeMap::new()));
    let k = k.clone();
    let u = url.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (store, k, u) = (store.clone(), k.clone(), u.clone());
            std::thread::spawn(move || {
                let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
                match &k.tls.0 {
                    Some(wrap) => {
                        if let Some(t) = wrap(s) {
                            serve(t, &store, &k, &u);
                        }
                    }
                    None => serve(s, &store, &k, &u),
                }
            });
        }
    });
    Ok(url)
}

fn paced<S: Write>(s: &mut S, body: &[u8], pace_ms: u64) {
    if pace_ms == 0 {
        let _ = s.write_all(body);
        return;
    }
    for c in body.chunks(PACE_CHUNK) {
        if s.write_all(c).and_then(|()| s.flush()).is_err() {
            return;
        }
        std::thread::sleep(Duration::from_millis(pace_ms));
    }
}

const PACE_CHUNK: usize = 16 * 1024;

fn answer<S: Write>(s: &mut S, status: &str, head: &[(&str, String)], body: &[u8]) {
    let mut h = format!("HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n", body.len());
    for (k, v) in head {
        h.push_str(&format!("{k}: {v}\r\n"));
    }
    h.push_str("\r\n");
    let _ = s.write_all(h.as_bytes());
    let _ = s.write_all(body);
    let _ = s.flush();
}

fn bare<S: Write>(s: &mut S, status: &str, length: usize, reason: &str) {
    let mut h = format!("HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {length}\r\n");
    if !reason.is_empty() {
        h.push_str(&format!("X-Reason: {reason}\r\n"));
    }
    h.push_str("\r\n");
    let _ = s.write_all(h.as_bytes());
    let _ = s.flush();
}

fn token(auth: Option<&str>, verb: &str, x: &str) -> Option<String> {
    let body = auth?.strip_prefix("Nostr ")?;
    let e = Event::read(&String::from_utf8(b64::url_decode(body)?).ok()?)?;
    let tag = |n: &str| e.tag(n).first().and_then(|t| t.get(1)).cloned().unwrap_or_default();
    let exp: u64 = tag("expiration").parse().ok()?;
    let ok = e.verify() && e.kind == 24242 && tag("t") == verb && exp > e.created_at && tag("x") == x && matches!(tag("server").as_str(), "" | "127.0.0.1" | "localhost");
    ok.then(|| e.pubkey_hex())
}

fn serve<S: Read + Write>(mut s: S, store: &Store, k: &super::Knobs, url: &str) {
    let hold = k.files_ms.load(std::sync::atomic::Ordering::SeqCst);
    if hold > 0 {
        std::thread::sleep(Duration::from_millis(hold));
    }
    let mut raw = Vec::new();
    let mut buf = [0u8; 65536];
    let end = loop {
        if let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        match s.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => raw.extend_from_slice(&buf[..n]),
        }
        if raw.len() > 65536 {
            return;
        }
    };
    let text = String::from_utf8_lossy(&raw[..end]).to_string();
    let mut first = text.lines().next().unwrap_or_default().split_whitespace();
    let (method, path) = (first.next().unwrap_or_default().to_string(), first.next().unwrap_or_default().to_string());
    let header = |n: &str| text.lines().skip(1).find_map(|l| l.split_once(':').filter(|(a, _)| a.trim().eq_ignore_ascii_case(n)).map(|(_, b)| b.trim().to_string()));
    let length: usize = header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut body = raw[end + 4..].to_vec();
    let mut small = [0u8; PACE_CHUNK];
    while body.len() < length {
        let into: &mut [u8] = if k.pace_ms > 0 { &mut small } else { &mut buf };
        match s.read(into) {
            Ok(0) | Err(_) => return,
            Ok(n) => body.extend_from_slice(&into[..n]),
        }
        if k.pace_ms > 0 {
            std::thread::sleep(Duration::from_millis(k.pace_ms));
        }
    }
    body.truncate(length);
    let too_big = |n: u64| k.files_max.is_some_and(|m| n > m);
    match (method.as_str(), path.as_str()) {
        ("HEAD", "/upload") => {
            let ty = header("x-content-type").unwrap_or_default();
            let n: u64 = header("x-content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
            let x = header("x-sha-256").unwrap_or_default();
            if k.media_only && !(ty.starts_with("image/") || ty.starts_with("audio/") || ty.starts_with("video/")) {
                bare(&mut s, "415 Unsupported Media Type", 0, "only images, audio and video");
            } else if too_big(n) {
                bare(&mut s, "413 Payload Too Large", 0, "too large");
            } else if !k.files_keys.is_empty() && token(header("authorization").as_deref(), "upload", &x).is_none_or(|p| !k.files_keys.contains(&p)) {
                bare(&mut s, "401 Unauthorized", 0, "this key may not upload");
            } else {
                bare(&mut s, "200 OK", 0, "");
            }
        }
        ("PUT", "/upload") => {
            let x = hexs::lower(&file::sha256(&body));
            let ty = header("content-type").unwrap_or_default();
            let who = token(header("authorization").as_deref(), "upload", &x);
            if k.media_only && !(ty.starts_with("image/") || ty.starts_with("audio/") || ty.starts_with("video/")) {
                answer(&mut s, "415 Unsupported Media Type", &[("X-Reason", "only images, audio and video".into())], b"");
            } else if too_big(body.len() as u64) {
                answer(&mut s, "413 Payload Too Large", &[("X-Reason", "too large".into())], b"");
            } else if who.as_ref().is_none_or(|p| !k.files_keys.is_empty() && !k.files_keys.contains(p)) {
                answer(&mut s, "401 Unauthorized", &[("X-Reason", "no valid upload token for this key".into())], b"");
            } else {
                let size = body.len() as u64;
                store.lock().unwrap_or_else(|p| p.into_inner()).insert(x.clone(), body);
                let v = Value::Obj(vec![
                    ("url".into(), Value::Str(format!("{url}/{x}"))),
                    ("sha256".into(), Value::Str(x)),
                    ("size".into(), Value::n(size)),
                    ("type".into(), Value::s("application/octet-stream")),
                    ("uploaded".into(), Value::n(super::now())),
                ]);
                answer(&mut s, "201 Created", &[("Content-Type", "application/json".into())], json::wire(&v).as_bytes());
            }
        }
        ("GET" | "HEAD", p) => {
            let x = p.trim_start_matches('/').split('.').next().unwrap_or_default().to_string();
            let got = store.lock().unwrap_or_else(|p| p.into_inner()).get(&x).cloned();
            let signed = || token(header("authorization").as_deref(), "get", &x).is_some_and(|p| k.get_keys.contains(&p));
            match got {
                Some(_) if !k.gone && !k.get_keys.is_empty() && !signed() => answer(&mut s, "401 Unauthorized", &[("X-Reason", "this file is fetched with a signed token".into())], b""),
                Some(mut b) if !k.gone => {
                    if k.swap_bytes && !b.is_empty() {
                        b[0] ^= 1;
                    }
                    if method == "HEAD" {
                        bare(&mut s, "200 OK", b.len(), "");
                    } else {
                        let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\n\r\n", b.len()).as_bytes());
                        paced(&mut s, &b, k.pace_ms);
                        let _ = s.flush();
                    }
                }
                _ => answer(&mut s, "404 Not Found", &[], b""),
            }
        }
        _ => answer(&mut s, "405 Method Not Allowed", &[], b""),
    }
}
