use eravon_literals::constants as k7;
use eravon_literals::json::{Out, Raw};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said<T> {
    Got(T),
    Refused(String, String),
    Busy,
    Down(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quoted {
    pub sell: String,
    pub buy: String,
    pub fee: String,
    pub valid_to: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub status: String,
    pub bought: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuoteAsk {
    pub sell_token: String,
    pub buy_token: String,
    pub from: String,
    pub sell_amount: String,
    pub app_data: String,
    pub app_data_hash: String,
    pub valid_to: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub sell_token: String,
    pub buy_token: String,
    pub receiver: String,
    pub sell_amount: String,
    pub buy_amount: String,
    pub valid_to: u64,
    pub app_data: String,
    pub app_data_hash: String,
    pub from: String,
    pub signature: String,
}

static LAST: Mutex<BTreeMap<String, Instant>> = Mutex::new(BTreeMap::new());
static QUIET: Mutex<BTreeMap<String, Instant>> = Mutex::new(BTreeMap::new());

fn quiet(host: &str) -> bool {
    let q = QUIET.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    q.get(host).is_some_and(|t| Instant::now() < *t)
}

fn hush(host: &str) {
    let mut q = QUIET.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    q.insert(host.to_string(), Instant::now() + Duration::from_secs(k7::COW_QUIET_SECS));
}

fn paced(key: &str, gap: Duration) {
    let wait = {
        let mut l = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let now = Instant::now();
        let next = l.get(key).map_or(now, |t| (*t + gap).max(now));
        l.insert(key.to_string(), next);
        next.saturating_duration_since(now)
    };
    if !wait.is_zero() {
        std::thread::sleep(wait);
    }
}

fn limits() -> eravon_net::Limits {
    eravon_net::Limits { deadline: Duration::from_secs(k7::COW_TIMEOUT_SECS), max_answer: k7::COW_MAX_BYTES }
}

fn url(host: &str, net: &str, path: &str) -> String {
    format!("{}/{net}{path}", host.trim_end_matches('/'))
}

fn target(u: &str) -> Result<eravon_net::Target, String> {
    eravon_net::read_address(u).map_err(|e| format!("{u}: {e:?}"))
}

fn text(v: &Raw, k: &str) -> String {
    match v.get(k) {
        Some(Raw::Str(s)) | Some(Raw::Num(s)) => s.clone(),
        _ => String::new(),
    }
}

fn refused<T>(host: &str, status: u16, body: &[u8]) -> Said<T> {
    if status == 429 {
        hush(host);
        return Said::Busy;
    }
    let v = eravon_literals::json::read_raw(body).unwrap_or(Raw::Null);
    let kind = text(&v, "errorType");
    if (400..500).contains(&status) {
        let detail = text(&v, "description");
        return Said::Refused(if kind.is_empty() { format!("HTTP{status}") } else { kind }, detail);
    }
    Said::Down(format!("order service answered {status}"))
}

pub fn quote_body(a: &QuoteAsk) -> Vec<u8> {
    let s = |x: &str| Out::S(x.to_string());
    eravon_literals::json::write(&Out::O(vec![
        ("appData", s(&a.app_data)),
        ("appDataHash", s(&a.app_data_hash)),
        ("buyToken", s(&a.buy_token)),
        ("from", s(&a.from)),
        ("kind", s("sell")),
        ("partiallyFillable", Out::B(false)),
        ("receiver", s(&a.from)),
        ("sellAmountBeforeFee", s(&a.sell_amount)),
        ("sellToken", s(&a.sell_token)),
        ("signingScheme", s("eip712")),
        ("validTo", Out::N(a.valid_to)),
    ]))
}

pub fn read_quote(status: u16, body: &[u8], host: &str) -> Said<Quoted> {
    if status != 200 {
        return refused(host, status, body);
    }
    let Ok(v) = eravon_literals::json::read_raw(body) else { return Said::Down("the quote answer is not JSON".into()) };
    let Some(q) = v.get("quote") else { return Said::Down("the quote answer has no quote".into()) };
    let (sell, buy, fee) = (text(q, "sellAmount"), text(q, "buyAmount"), text(q, "feeAmount"));
    let valid_to = q.get("validTo").and_then(Raw::as_u64).unwrap_or(0);
    let digits = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    if !digits(&sell) || !digits(&buy) || !digits(&fee) {
        return Said::Down("the quote answer has no whole sell, buy and fee amounts".into());
    }
    Said::Got(Quoted { sell, buy, fee, valid_to })
}

pub fn quote(host: &str, net: &str, a: &QuoteAsk) -> Said<Quoted> {
    if quiet(host) {
        return Said::Busy;
    }
    paced(host, Duration::from_millis(k7::COW_QUOTE_GAP_MS));
    let t = match target(&url(host, net, "/api/v1/quote")) {
        Ok(t) => t,
        Err(e) => return Said::Down(e),
    };
    match eravon_net::post_json(&t, &quote_body(a), &limits(), eravon_net::Ask::Once) {
        Ok(r) => read_quote(r.status, &r.body, host),
        Err(f) => Said::Down(format!("{f:?}")),
    }
}

pub fn order_body(p: &Placed) -> Vec<u8> {
    let s = |x: &str| Out::S(x.to_string());
    eravon_literals::json::write(&Out::O(vec![
        ("appData", s(&p.app_data)),
        ("appDataHash", s(&p.app_data_hash)),
        ("buyAmount", s(&p.buy_amount)),
        ("buyToken", s(&p.buy_token)),
        ("buyTokenBalance", s("erc20")),
        ("feeAmount", s("0")),
        ("from", s(&p.from)),
        ("kind", s("sell")),
        ("partiallyFillable", Out::B(false)),
        ("receiver", s(&p.receiver)),
        ("sellAmount", s(&p.sell_amount)),
        ("sellToken", s(&p.sell_token)),
        ("sellTokenBalance", s("erc20")),
        ("signature", s(&p.signature)),
        ("signingScheme", s("eip712")),
        ("validTo", Out::N(p.valid_to)),
    ]))
}

pub fn place(host: &str, net: &str, p: &Placed) -> Said<String> {
    if quiet(host) {
        return Said::Busy;
    }
    let t = match target(&url(host, net, "/api/v1/orders")) {
        Ok(t) => t,
        Err(e) => return Said::Down(e),
    };
    match eravon_net::post_json(&t, &order_body(p), &limits(), eravon_net::Ask::Once) {
        Ok(r) if r.status == 201 || r.status == 200 => match eravon_literals::json::read_raw(&r.body) {
            Ok(Raw::Str(uid)) => Said::Got(uid.to_ascii_lowercase()),
            _ => Said::Down("the order answer is not the order's id".into()),
        },
        Ok(r) => refused(host, r.status, &r.body),
        Err(f) => Said::Down(format!("{f:?}")),
    }
}

pub fn status(host: &str, net: &str, uid: &str) -> Said<Status> {
    if quiet(host) {
        return Said::Busy;
    }
    paced(&format!("{host}#{uid}"), Duration::from_millis(k7::COW_STATUS_GAP_MS));
    let t = match target(&url(host, net, &format!("/api/v1/orders/{uid}"))) {
        Ok(t) => t,
        Err(e) => return Said::Down(e),
    };
    match eravon_net::get(&t, &limits()) {
        Ok(r) if r.status == 200 => match eravon_literals::json::read_raw(&r.body) {
            Ok(v) => Said::Got(Status { status: text(&v, "status"), bought: text(&v, "executedBuyAmount") }),
            Err(_) => Said::Down("the order answer is not JSON".into()),
        },
        Ok(r) => refused(host, r.status, &r.body),
        Err(f) => Said::Down(format!("{f:?}")),
    }
}

pub fn cancel_request(t: &eravon_net::Target, uid: &str, signature: &str) -> Vec<u8> {
    let body = eravon_literals::json::write(&Out::O(vec![("orderUids", Out::A(vec![Out::S(uid.to_string())])), ("signature", Out::S(signature.to_string())), ("signingScheme", Out::S("eip712".into()))]));
    let mut req = format!(
        "DELETE {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nAccept: application/json\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        t.path,
        t.authority(),
        eravon_net::USER_AGENT,
        body.len()
    )
    .into_bytes();
    req.extend_from_slice(&body);
    req
}

pub fn cancel_answered(raw: &[u8]) -> Option<u16> {
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&raw[..end]).ok()?;
    let mut lines = head.split("\r\n");
    let status: u16 = lines.next()?.split_whitespace().nth(1)?.parse().ok()?;
    let mut length = None;
    for l in lines {
        let (k, v) = l.split_once(':')?;
        let k = k.trim().to_ascii_lowercase();
        if k == "transfer-encoding" {
            return None;
        }
        if k == "content-length" {
            length = v.trim().parse::<usize>().ok();
        }
    }
    (raw.len() - end - 4 == length?).then_some(status)
}

pub fn cancel(host: &str, net: &str, uid: &str, signature: &str) -> Said<()> {
    let t = match target(&url(host, net, "/api/v1/orders")) {
        Ok(t) => t,
        Err(e) => return Said::Down(e),
    };
    match eravon_net::exchange(&t, &cancel_request(&t, uid, signature), &limits()) {
        Ok(raw) => match cancel_answered(&raw) {
            Some(200) => Said::Got(()),
            Some(s) => Said::Refused(format!("HTTP{s}"), String::new()),
            None => Said::Down("the cancel answer could not be read whole".into()),
        },
        Err(f) => Said::Down(format!("{f:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cancel_answer_counts_only_when_its_length_is_whole() {
        assert_eq!(cancel_answered(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}"), Some(200));
        assert_eq!(cancel_answered(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\n{}"), None, "victim: one told a cancel went through while the answer was cut");
        assert_eq!(cancel_answered(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n{}\r\n0\r\n\r\n"), None, "a chunked answer is read as not cancelled");
        assert_eq!(cancel_answered(b"HTTP/1.1 400 Bad\r\nContent-Length: 0\r\n\r\n"), Some(400));
        assert_eq!(cancel_answered(b"garbage"), None);
    }

    #[test]
    fn a_quote_with_decimal_fields_still_reads_and_a_missing_amount_is_down() {
        let ok = br#"{"quote":{"sellAmount":"990000","buyAmount":"300000000000000","feeAmount":"10000","validTo":1700000000,"gasPrice":"12.5"},"id":7}"#;
        assert_eq!(read_quote(200, ok, "h"), Said::Got(Quoted { sell: "990000".into(), buy: "300000000000000".into(), fee: "10000".into(), valid_to: 1_700_000_000 }));
        assert!(matches!(read_quote(200, br#"{"quote":{"sellAmount":"1"}}"#, "h"), Said::Down(_)));
        assert!(matches!(read_quote(400, br#"{"errorType":"SellAmountDoesNotCoverFee","description":"x"}"#, "h"), Said::Refused(k, _) if k == "SellAmountDoesNotCoverFee"));
    }
}
