use eravon_literals::constants as k7;
use eravon_literals::json::In;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signed {
    pub message: Vec<u8>,
    pub attestation: Vec<u8>,
    pub version: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Attested {
    Ready(Vec<Signed>),
    NotSeen,
    Pending,
    Busy,
    Down(String),
}

impl Attested {
    pub fn word(&self) -> &'static str {
        match self {
            Attested::Ready(_) => "ready",
            Attested::NotSeen => "not-seen",
            Attested::Pending => "pending",
            Attested::Busy => "busy",
            Attested::Down(_) => "down",
        }
    }
}

static QUIET: Mutex<BTreeMap<String, Instant>> = Mutex::new(BTreeMap::new());

fn quiet(host: &str) -> bool {
    let mut q = QUIET.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    match q.get(host) {
        Some(t) if Instant::now() < *t => true,
        Some(_) => {
            q.remove(host);
            false
        }
        None => false,
    }
}

fn hush(host: &str) {
    let mut q = QUIET.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    q.insert(host.to_string(), Instant::now() + Duration::from_secs(k7::ATTEST_QUIET_SECS));
}

fn limits() -> eravon_net::Limits {
    eravon_net::Limits { deadline: Duration::from_secs(k7::ATTEST_TIMEOUT_SECS), max_answer: k7::ATTEST_MAX_BYTES }
}

fn hex_bytes(s: &str) -> Option<Vec<u8>> {
    let h = s.trim().strip_prefix("0x")?;
    if h.len() % 2 != 0 {
        return None;
    }
    (0..h.len()).step_by(2).map(|i| u8::from_str_radix(&h[i..i + 2], 16).ok()).collect()
}

pub fn read_answer(status: u16, body: &[u8]) -> Attested {
    match status {
        404 => return Attested::NotSeen,
        429 => return Attested::Busy,
        200 => {}
        n => return Attested::Down(format!("证明服务答 {n}")),
    }
    let Ok(v) = eravon_literals::json::read(body) else { return Attested::Down("证明服务的答不是 JSON".into()) };
    let Some(list) = v.get("messages").and_then(In::as_arr) else { return Attested::Down("证明服务的答里没有 messages".into()) };
    if list.is_empty() {
        return Attested::NotSeen;
    }
    let mut ready = Vec::new();
    for m in list {
        let done = m.get("status").and_then(In::as_str) == Some("complete");
        let att = m.get("attestation").and_then(In::as_str).unwrap_or_default();
        if !done || att.eq_ignore_ascii_case("PENDING") {
            continue;
        }
        let version = match m.get("cctpVersion") {
            Some(In::Int(n)) => *n,
            Some(In::Str(s)) => s.trim().parse().unwrap_or(0),
            _ => 0,
        };
        let (Some(message), Some(attestation)) = (m.get("message").and_then(In::as_str).and_then(hex_bytes), hex_bytes(att)) else { continue };
        ready.push(Signed { message, attestation, version });
    }
    if ready.is_empty() { Attested::Pending } else { Attested::Ready(ready) }
}

fn target(url: &str) -> Result<eravon_net::Target, String> {
    eravon_net::read_address(url).map_err(|e| format!("证明服务的地址读不成:{e:?}"))
}

pub fn fetch(host: &str, src_domain: u32, tx: &str) -> Attested {
    if quiet(host) {
        return Attested::Busy;
    }
    let url = format!("{}/v2/messages/{src_domain}?transactionHash={}", host.trim_end_matches('/'), tx.trim());
    let t = match target(&url) {
        Ok(t) => t,
        Err(e) => return Attested::Down(e),
    };
    let got = match eravon_net::get(&t, &limits()) {
        Ok(a) => read_answer(a.status, &a.body),
        Err(f) => Attested::Down(format!("{f:?}")),
    };
    if got == Attested::Busy {
        hush(host);
    }
    got
}

pub fn reattest(host: &str, nonce: &str) -> Result<(), String> {
    if quiet(host) {
        return Err("证明服务刚答过请求太多,五分钟内不再问".into());
    }
    let t = target(&format!("{}/v2/reattest/{}", host.trim_end_matches('/'), nonce.trim()))?;
    let a = eravon_net::post(&t, "application/json", b"{}", &limits(), eravon_net::Ask::Once).map_err(|f| format!("{f:?}"))?;
    match a.status {
        200..=299 => Ok(()),
        429 => {
            hush(host);
            Err("证明服务答请求太多".into())
        }
        n => Err(format!("证明服务答 {n}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_complete_answer_with_both_byte_strings_is_ready_and_each_other_form_has_its_name() {
        assert_eq!(read_answer(404, b""), Attested::NotSeen);
        assert_eq!(read_answer(200, br#"{"messages":[]}"#), Attested::NotSeen, "an empty list is not seen yet");
        assert_eq!(read_answer(200, br#"{"messages":[{"status":"pending_confirmations","attestation":"PENDING","message":"0x"}]}"#), Attested::Pending);
        assert_eq!(read_answer(200, br#"{"messages":[{"status":"complete","attestation":"PENDING","message":"0x01"}]}"#), Attested::Pending, "victim: one whose claim is sent with no signature");
        assert_eq!(read_answer(429, b""), Attested::Busy);
        assert!(matches!(read_answer(500, b""), Attested::Down(_)));
        assert!(matches!(read_answer(200, b"<html>"), Attested::Down(_)), "a captive page is not an answer");
        let ok = read_answer(200, br#"{"messages":[{"status":"complete","attestation":"0xaabb","message":"0x0102","cctpVersion":2}]}"#);
        assert_eq!(ok, Attested::Ready(vec![Signed { message: vec![1, 2], attestation: vec![0xaa, 0xbb], version: 2 }]));
    }

    #[test]
    fn a_host_that_said_too_many_is_not_asked_again_within_the_quiet_window() {
        let host = "http://127.0.0.1:9";
        assert!(!quiet(host));
        hush(host);
        assert_eq!(fetch(host, 0, "0x01"), Attested::Busy, "no request leaves while the window is open");
    }
}
