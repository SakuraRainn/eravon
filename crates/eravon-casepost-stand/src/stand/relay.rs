use eravon_casepost::event::Event;
use eravon_casepost::json::{self, Value};
use eravon_casepost::ws::{self, Frame};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone)]
struct Filter {
    ids: Option<Vec<String>>,
    authors: Option<Vec<String>>,
    kinds: Option<Vec<u64>>,
    tags: Vec<(String, Vec<String>)>,
    since: Option<u64>,
    until: Option<u64>,
    limit: Option<usize>,
}

impl Filter {
    fn of(v: &Value) -> Option<Filter> {
        let list = |k: &str| -> Option<Option<Vec<String>>> {
            match v.member(k) {
                None => Some(None),
                Some(x) => x.str_list().map(Some),
            }
        };
        let mut tags = Vec::new();
        for (k, x) in v.obj()? {
            if let Some(t) = k.strip_prefix('#') {
                tags.push((t.to_string(), x.str_list()?));
            }
        }
        Some(Filter {
            ids: list("ids")?,
            authors: list("authors")?,
            kinds: v.member("kinds").map(|k| k.arr().map(|a| a.iter().filter_map(Value::u64).collect())).flatten(),
            tags,
            since: v.member("since").and_then(Value::u64),
            until: v.member("until").and_then(Value::u64),
            limit: v.member("limit").and_then(Value::u64).map(|n| n as usize),
        })
    }

    fn hits(&self, e: &Event) -> bool {
        self.ids.as_ref().is_none_or(|v| v.contains(&e.id_hex()))
            && self.authors.as_ref().is_none_or(|v| v.contains(&e.pubkey_hex()))
            && self.kinds.as_ref().is_none_or(|v| v.contains(&u64::from(e.kind)))
            && self.since.is_none_or(|s| e.created_at >= s)
            && self.until.is_none_or(|u| e.created_at <= u)
            && self.tags.iter().all(|(t, vals)| e.tag(t).iter().any(|x| x.get(1).is_some_and(|y| vals.contains(y))))
    }
}

struct Peer {
    out: Sender<String>,
    subs: Vec<(String, Vec<Filter>)>,
    authed: Vec<String>,
}

struct Hub {
    events: Vec<Event>,
    peers: Vec<(u64, Arc<Mutex<Peer>>)>,
    next: u64,
}

fn d_of(e: &Event) -> String {
    e.tag("d").first().and_then(|t| t.get(1)).cloned().unwrap_or_default()
}

fn replaces(old: &Event, new: &Event) -> bool {
    let k = new.kind;
    let same = old.kind == k && old.pubkey == new.pubkey;
    (same && (k == 0 || k == 3 || (10000..20000).contains(&k))) || (same && (30000..40000).contains(&k) && d_of(old) == d_of(new))
}

impl Hub {
    fn add(&mut self, e: Event) -> bool {
        if self.events.iter().any(|x| x.id == e.id) {
            return false;
        }
        if let Some(i) = self.events.iter().position(|x| replaces(x, &e)) {
            let old = &self.events[i];
            if (old.created_at, std::cmp::Reverse(old.id)) >= (e.created_at, std::cmp::Reverse(e.id)) {
                return true;
            }
            self.events.remove(i);
        }
        self.events.push(e);
        true
    }
}

pub fn start(k: &super::Knobs) -> std::io::Result<String> {
    let l = TcpListener::bind("127.0.0.1:0")?;
    let url = format!("ws://127.0.0.1:{}", l.local_addr()?.port());
    let hub = Arc::new(Mutex::new(Hub { events: Vec::new(), peers: Vec::new(), next: 0 }));
    let k = k.clone();
    let u = url.clone();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let (hub, k, u) = (hub.clone(), k.clone(), u.clone());
            std::thread::spawn(move || serve(s, &hub, &k, &u));
        }
    });
    Ok(url)
}

fn send(s: &mut TcpStream, text: &str) -> bool {
    s.write_all(&ws::encode(0x1, text.as_bytes(), None)).is_ok()
}

fn arr(v: Vec<Value>) -> String {
    json::wire(&Value::Arr(v))
}

fn serve(mut s: TcpStream, hub: &Arc<Mutex<Hub>>, k: &super::Knobs, url: &str) {
    let mut head = Vec::new();
    let mut buf = [0u8; 16384];
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    while !head.windows(4).any(|w| w == b"\r\n\r\n") {
        match s.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => head.extend_from_slice(&buf[..n]),
        }
        if head.len() > 16384 {
            return;
        }
    }
    let end = head.windows(4).position(|w| w == b"\r\n\r\n").unwrap_or(0);
    let text = String::from_utf8_lossy(&head[..end]).to_string();
    let header = |n: &str| text.lines().skip(1).find_map(|l| l.split_once(':').filter(|(a, _)| a.trim().eq_ignore_ascii_case(n)).map(|(_, b)| b.trim().to_string()));
    if k.need_agent && header("user-agent").is_none() {
        let _ = s.write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\n\r\n");
        return;
    }
    let Some(key) = header("sec-websocket-key") else {
        let _ = s.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n");
        return;
    };
    let answer = format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", ws::accept_of(&key));
    if s.write_all(answer.as_bytes()).is_err() {
        return;
    }
    let (tx, rx): (Sender<String>, Receiver<String>) = channel();
    let peer = Arc::new(Mutex::new(Peer { out: tx, subs: Vec::new(), authed: Vec::new() }));
    let me = {
        let mut h = hub.lock().unwrap_or_else(|p| p.into_inner());
        h.next += 1;
        let id = h.next;
        h.peers.push((id, peer.clone()));
        id
    };
    let challenge = format!("c{me}-{}", super::now());
    if k.auth_wraps && !send(&mut s, &arr(vec![Value::s("AUTH"), Value::s(&challenge)])) {
        return;
    }
    let mut reader = ws::Reader::default();
    reader.feed(&head[end + 4..]);
    let _ = s.set_read_timeout(Some(Duration::from_millis(40)));
    'outer: loop {
        while let Ok(t) = rx.try_recv() {
            if !send(&mut s, &t) {
                break 'outer;
            }
        }
        loop {
            match reader.next(false) {
                Ok(Some(Frame::Text(t))) => {
                    if k.max_message.is_some_and(|m| t.len() > m) {
                        let _ = send(&mut s, &arr(vec![Value::s("NOTICE"), Value::s("invalid: message too large")]));
                        continue;
                    }
                    for line in handle(&t, hub, &peer, me, k, url, &challenge) {
                        if !send(&mut s, &line) {
                            break 'outer;
                        }
                    }
                }
                Ok(Some(Frame::Ping(p))) => {
                    let _ = s.write_all(&ws::encode(0xa, &p, None));
                }
                Ok(Some(Frame::Close(_))) => {
                    let _ = s.write_all(&ws::encode(0x8, &1000u16.to_be_bytes(), None));
                    break 'outer;
                }
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(b) => {
                    let _ = s.write_all(&ws::encode(0x8, &b.code().to_be_bytes(), None));
                    break 'outer;
                }
            }
        }
        match s.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => reader.feed(&buf[..n]),
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(_) => break,
        }
    }
    let mut h = hub.lock().unwrap_or_else(|p| p.into_inner());
    h.peers.retain(|(id, _)| *id != me);
}

fn wraps_allowed(f: &Filter, authed: &[String]) -> bool {
    if !f.kinds.as_ref().is_some_and(|k| k.contains(&1059)) {
        return true;
    }
    let ps: Vec<&String> = f.tags.iter().filter(|(t, _)| t == "p").flat_map(|(_, v)| v.iter()).collect();
    !ps.is_empty() && ps.iter().all(|p| authed.contains(p))
}

fn handle(t: &str, hub: &Arc<Mutex<Hub>>, peer: &Arc<Mutex<Peer>>, me: u64, k: &super::Knobs, url: &str, challenge: &str) -> Vec<String> {
    let Some(v) = json::parse(t.as_bytes()) else { return vec![arr(vec![Value::s("NOTICE"), Value::s("invalid: not json")])] };
    let Some(a) = v.arr() else { return vec![] };
    match a.first().and_then(Value::str) {
        Some("EVENT") => {
            let Some(e) = a.get(1).and_then(Event::of) else { return vec![arr(vec![Value::s("NOTICE"), Value::s("invalid: event shape")])] };
            if !e.verify() {
                return vec![arr(vec![Value::s("OK"), Value::Str(e.id_hex()), Value::Bool(false), Value::s("invalid: bad id or signature")])];
            }
            if k.slow_ms > 0 {
                std::thread::sleep(std::time::Duration::from_millis(k.slow_ms));
            }
            let refused = k.refuse_to.lock().unwrap_or_else(|p| p.into_inner()).clone();
            if e.kind == 1059 && e.tag("p").iter().any(|t| t.get(1).is_some_and(|p| refused.iter().any(|r| r.eq_ignore_ascii_case(p)))) {
                return vec![arr(vec![Value::s("OK"), Value::Str(e.id_hex()), Value::Bool(false), Value::s("blocked: this inbox takes nothing now")])];
            }
            let mut h = hub.lock().unwrap_or_else(|p| p.into_inner());
            let fresh = h.add(e.clone());
            if fresh {
                for (id, p) in &h.peers {
                    if *id == me {
                        continue;
                    }
                    let p = p.lock().unwrap_or_else(|x| x.into_inner());
                    for (sid, fs) in &p.subs {
                        if fs.iter().any(|f| f.hits(&e) && (!k.auth_wraps || wraps_allowed(f, &p.authed))) {
                            let _ = p.out.send(arr(vec![Value::s("EVENT"), Value::s(sid), e.value()]));
                        }
                    }
                }
                let p = peer.lock().unwrap_or_else(|x| x.into_inner());
                let mine: Vec<String> = p.subs.iter().filter(|(_, fs)| fs.iter().any(|f| f.hits(&e))).map(|(s, _)| s.clone()).collect();
                drop(p);
                let mut out = vec![arr(vec![Value::s("OK"), Value::Str(e.id_hex()), Value::Bool(true), Value::s("")])];
                out.extend(mine.into_iter().map(|s| arr(vec![Value::s("EVENT"), Value::s(&s), e.value()])));
                return out;
            }
            vec![arr(vec![Value::s("OK"), Value::Str(e.id_hex()), Value::Bool(true), Value::s("duplicate: already have it")])]
        }
        Some("REQ") => {
            let Some(sid) = a.get(1).and_then(Value::str) else { return vec![] };
            let Some(fs) = a[2..].iter().map(Filter::of).collect::<Option<Vec<_>>>() else {
                return vec![arr(vec![Value::s("CLOSED"), Value::s(sid), Value::s("invalid: filter")])];
            };
            let authed = peer.lock().unwrap_or_else(|x| x.into_inner()).authed.clone();
            if k.auth_wraps && fs.iter().any(|f| !wraps_allowed(f, &authed)) {
                return vec![arr(vec![Value::s("CLOSED"), Value::s(sid), Value::s("auth-required: wraps are read by their recipient")])];
            }
            let h = hub.lock().unwrap_or_else(|p| p.into_inner());
            let mut out = Vec::new();
            for f in &fs {
                let mut hit: Vec<&Event> = h.events.iter().filter(|e| f.hits(e)).collect();
                hit.sort_by(|x, y| y.created_at.cmp(&x.created_at));
                if let Some(n) = f.limit {
                    hit.truncate(n);
                }
                out.extend(hit.into_iter().map(|e| arr(vec![Value::s("EVENT"), Value::s(sid), e.value()])));
            }
            out.push(arr(vec![Value::s("EOSE"), Value::s(sid)]));
            drop(h);
            let mut p = peer.lock().unwrap_or_else(|x| x.into_inner());
            p.subs.retain(|(s, _)| s != sid);
            p.subs.push((sid.to_string(), fs));
            out
        }
        Some("CLOSE") => {
            if let Some(sid) = a.get(1).and_then(Value::str) {
                peer.lock().unwrap_or_else(|x| x.into_inner()).subs.retain(|(s, _)| s != sid);
            }
            vec![]
        }
        Some("AUTH") => {
            let Some(e) = a.get(1).and_then(Event::of) else { return vec![] };
            let tag = |n: &str| e.tag(n).first().and_then(|t| t.get(1)).cloned().unwrap_or_default();
            let ok = e.verify() && e.kind == 22242 && tag("relay") == url && tag("challenge") == challenge;
            if ok {
                peer.lock().unwrap_or_else(|x| x.into_inner()).authed.push(e.pubkey_hex());
            }
            vec![arr(vec![Value::s("OK"), Value::Str(e.id_hex()), Value::Bool(ok), Value::s(if ok { "" } else { "restricted: the auth event does not stand" })])]
        }
        _ => vec![arr(vec![Value::s("NOTICE"), Value::s("invalid: unknown message")])],
    }
}
