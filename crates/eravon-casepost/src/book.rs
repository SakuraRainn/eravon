use crate::event::{self, Event};
use crate::file;
use crate::host::{said, Keys, Said};
use crate::hexs;
use crate::key::{self, Binding};
use crate::letter::{self, Blob, Letter};
use crate::observe::Role;
use crate::refuse::{self, Refusal, R};
use crate::relay::{self, Put, Relay};
use crate::wrap::{self, Opened};
use std::collections::BTreeMap;
use std::time::Duration;

pub struct Me {
    pub address: String,
    pub comm: [u8; 32],
    pub key: [u8; 32],
}

impl Me {
    pub fn of(keys: &dyn Keys, owner: &str) -> Result<Me, Said> {
        let mut raw = keys.derive(owner, crate::KEY_INFO)?;
        let checked = key::checked(raw);
        raw.iter_mut().for_each(|b| *b = 0);
        let comm = checked.map_err(said)?;
        let address = keys.address(owner)?.to_ascii_lowercase();
        if !hexs::is_address(&address) {
            return Err(said(Refusal::new(refuse::KEY, format!("the host gave {address:?} as the address"))));
        }
        Ok(Me { address, key: event::xonly(&comm).map_err(said)?, comm })
    }
}

impl Drop for Me {
    fn drop(&mut self) {
        self.comm.iter_mut().for_each(|b| *b = 0);
    }
}

pub fn due(last: Option<u64>, now: u64) -> bool {
    last.is_none_or(|t| now.saturating_sub(t) > crate::REPUBLISH_AFTER)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Find {
    Open { key: [u8; 32], inbox: Vec<String>, files: Vec<String> },
    Off { key: [u8; 32] },
    NotSetUp,
    Unreachable,
    Conflict,
}

impl Find {
    pub fn word(&self) -> &'static str {
        match self {
            Find::Open { .. } => "ok",
            Find::Off { .. } => "off",
            Find::NotSetUp => "notSetUp",
            Find::Unreachable => "unreachable",
            Find::Conflict => "conflict",
        }
    }
}

pub struct Session {
    urls: Vec<String>,
    open: BTreeMap<String, Option<Relay>>,
    pub down: Vec<(String, Refusal)>,
    now: u64,
    role: Role,
}

pub const QUERY_WITHIN: Duration = Duration::from_secs(8);

impl Session {
    pub fn new(urls: &[String], now: u64) -> Session {
        Session::as_role(urls, now, Role::Inbox)
    }

    pub fn directory(urls: &[String], now: u64) -> Session {
        Session::as_role(urls, now, Role::Directory)
    }

    fn as_role(urls: &[String], now: u64, role: Role) -> Session {
        let mut v: Vec<String> = Vec::new();
        for u in urls {
            if let Ok(n) = file::relay_url(u)
                && !v.contains(&n)
            {
                v.push(n);
            }
        }
        Session { urls: v, open: BTreeMap::new(), down: Vec::new(), now, role }
    }

    fn relay(&mut self, url: &str) -> Option<&mut Relay> {
        if !self.open.contains_key(url) {
            let r = match Relay::open_as(url, self.role) {
                Ok(r) => Some(r),
                Err(e) => {
                    self.down.push((url.to_string(), e));
                    None
                }
            };
            self.open.insert(url.to_string(), r);
        }
        self.open.get_mut(url).and_then(Option::as_mut)
    }

    fn drop_relay(&mut self, url: &str, e: Refusal) {
        self.open.insert(url.to_string(), None);
        self.down.push((url.to_string(), e));
    }

    pub fn closing(&self) -> bool {
        self.down.iter().any(|(_, e)| relay::closing(e))
    }

    pub fn query_one(&mut self, url: &str, filter: &crate::json::Value, keys: &[[u8; 32]]) -> Option<(Vec<Event>, bool)> {
        let now = self.now;
        let r = self.relay(url)?;
        match r.query(filter.clone(), keys, now, QUERY_WITHIN) {
            Ok(x) => Some(x),
            Err(e) if e.name == refuse::RELAY_DOWN => {
                self.drop_relay(url, e);
                None
            }
            Err(e) => {
                self.down.push((url.to_string(), e));
                None
            }
        }
    }

    pub fn query_all(&mut self, filter: &crate::json::Value, keys: &[[u8; 32]]) -> (Vec<Event>, usize) {
        let mut got: Vec<Event> = Vec::new();
        let mut answered = 0;
        for url in self.urls.clone() {
            let now = self.now;
            let Some(r) = self.relay(&url) else { continue };
            match r.query(filter.clone(), keys, now, QUERY_WITHIN) {
                Ok((evs, eose)) => {
                    if eose {
                        answered += 1;
                    }
                    for e in evs {
                        if !got.iter().any(|g| g.id == e.id) {
                            got.push(e);
                        }
                    }
                }
                Err(e) if e.name == refuse::RELAY_DOWN => self.drop_relay(&url, e),
                Err(e) => self.down.push((url, e)),
            }
        }
        (got, answered)
    }

    pub fn publish_all(&mut self, e: &Event, auth: Option<&[u8; 32]>) -> Vec<(String, R<Put>)> {
        let mut out = Vec::new();
        for url in self.urls.clone() {
            let now = self.now;
            let r = match self.relay(&url) {
                Some(r) => r.publish(e, auth, now),
                None => Err(self.down.iter().rev().find(|(u, _)| *u == url).map(|(_, e)| e.clone()).unwrap_or_else(|| Refusal::new(refuse::RELAY_DOWN, url.clone()))),
            };
            if let Err(err) = &r
                && err.name == refuse::RELAY_DOWN
            {
                self.drop_relay(&url, err.clone());
            }
            out.push((url, r));
        }
        out
    }

    pub fn bindings_for(&mut self, addresses: &[String]) -> (Vec<Binding>, usize) {
        if addresses.is_empty() {
            return (Vec::new(), 0);
        }
        let f = relay::filter(&[crate::KIND_BINDING], &[], &[("d", addresses.to_vec())], None);
        let (evs, answered) = self.query_all(&f, &[]);
        (evs.iter().filter_map(key::read).collect(), answered)
    }

    pub fn find(&mut self, address: &str) -> Find {
        let (found, answered) = self.bindings_for(&[address.to_string()]);
        match key::newest(&found, address) {
            Err(_) => Find::Conflict,
            Ok(None) if answered > 0 => Find::NotSetUp,
            Ok(None) => Find::Unreachable,
            Ok(Some(b)) if !b.open => Find::Off { key: b.key },
            Ok(Some(b)) => {
                let (inbox, files) = self.lists(&b.key);
                Find::Open { key: b.key, inbox, files }
            }
        }
    }

    pub fn lists(&mut self, key: &[u8; 32]) -> (Vec<String>, Vec<String>) {
        let f = relay::filter(&[crate::KIND_INBOX, crate::KIND_FILES], &[hexs::lower(key)], &[], None);
        let (evs, _) = self.query_all(&f, &[]);
        let newest = |k: u32| evs.iter().filter(|e| e.kind == k && e.pubkey == *key && e.verify()).max_by(|a, b| a.created_at.cmp(&b.created_at).then(b.id.cmp(&a.id)));
        let urls = |e: Option<&Event>, tag: &str, norm: fn(&str) -> R<String>| -> Vec<String> {
            e.map(|e| e.tag(tag).iter().filter_map(|t| t.get(1)).filter_map(|u| norm(u).ok()).collect()).unwrap_or_default()
        };
        (urls(newest(crate::KIND_INBOX), "relay", file::relay_url), urls(newest(crate::KIND_FILES), "server", file::files_url))
    }

    pub fn senders(&mut self, pubkeys: &[[u8; 32]]) -> (BTreeMap<[u8; 32], Vec<String>>, usize) {
        let mut out: BTreeMap<[u8; 32], Vec<String>> = BTreeMap::new();
        if pubkeys.is_empty() {
            return (out, 0);
        }
        let f = relay::filter(&[crate::KIND_BINDING], &pubkeys.iter().map(|k| hexs::lower(k)).collect::<Vec<_>>(), &[], None);
        let (evs, answered) = self.query_all(&f, &[]);
        for b in evs.iter().filter_map(key::read) {
            let v = out.entry(b.key).or_default();
            if !v.contains(&b.address) {
                v.push(b.address);
            }
        }
        (out, answered)
    }

    pub fn close(self) {
        for r in self.open.into_values().flatten() {
            r.close();
        }
    }
}

pub fn binding(keys: &dyn Keys, owner: &str, me: &Me, open: bool, now: u64) -> Result<Event, Said> {
    let sig = keys.sign(owner, &key::statement(&me.address, &me.key))?;
    key::signed(&me.address, &me.comm, &sig, open, now).map_err(said)
}

pub fn statements(keys: &dyn Keys, owner: &str, me: &Me, open: bool, inbox: &[String], files: &[String], now: u64) -> Result<Vec<Event>, Said> {
    let list = |tag: &str, v: &[String]| v.iter().map(|u| vec![tag.to_string(), u.clone()]).collect::<Vec<_>>();
    Ok(vec![
        binding(keys, owner, me, open, now)?,
        event::sign(&me.comm, now, crate::KIND_INBOX, list("relay", inbox), String::new()).map_err(said)?,
        event::sign(&me.comm, now, crate::KIND_FILES, list("server", files), String::new()).map_err(said)?,
    ])
}

pub fn targets(directory: &[String], inbox: &[String]) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for u in directory.iter().chain(inbox.iter()) {
        if let Ok(n) = file::relay_url(u)
            && !v.contains(&n)
        {
            v.push(n);
        }
    }
    v
}

pub struct Sent {
    pub to: [u8; 32],
    pub taken: Vec<String>,
    pub refused: Vec<(String, Refusal)>,
}

impl Sent {
    pub fn delivered(&self) -> bool {
        !self.taken.is_empty()
    }

    pub fn why(&self) -> Option<&Refusal> {
        self.refused.first().map(|(_, r)| r)
    }
}

pub fn deliver(letter: &Event, keys: &[[u8; 32]], to: &[u8; 32], relays: &[String], auth: &[u8; 32], now: u64) -> R<Sent> {
    let w = wrap::wrap(letter, keys, to, now)?;
    let mut s = Session::new(relays, now);
    let mut sent = Sent { to: *to, taken: Vec::new(), refused: Vec::new() };
    for (url, r) in s.publish_all(&w, Some(auth)) {
        match r {
            Ok(Put::Taken) => sent.taken.push(url),
            Ok(Put::Refused(m)) => sent.refused.push((url.clone(), Refusal::new(if m.starts_with("restricted:") { refuse::AUTH_REFUSED } else { refuse::RELAY_REFUSED }, format!("{url}: {m}")))),
            Err(e) => sent.refused.push((url, e)),
        }
    }
    s.close();
    Ok(sent)
}

pub struct Pulled {
    pub wraps: Vec<Event>,
    pub reached: usize,
    pub answered: Vec<String>,
    pub down: Vec<(String, Refusal)>,
    pub refused_keys: Vec<[u8; 32]>,
    pub closing: bool,
}

pub fn pull(keys: &[[u8; 32]], relays: &[String], since_of: &dyn Fn(&str) -> u64, now: u64) -> Pulled {
    let mut s = Session::new(relays, now);
    let pks: Vec<String> = keys.iter().filter_map(|k| event::xonly(k).ok()).map(|k| hexs::lower(&k)).collect();
    let mut wraps: Vec<Event> = Vec::new();
    let mut answered = Vec::new();
    for url in s.urls.clone() {
        let f = relay::filter(&[crate::KIND_WRAP], &[], &[("p", pks.clone())], Some(since_of(&url).saturating_sub(crate::BACKDATE_MAX)));
        let Some((evs, eose)) = s.query_one(&url, &f, keys) else { continue };
        if eose {
            answered.push(url.clone());
        }
        for e in evs {
            if !wraps.iter().any(|g| g.id == e.id) {
                wraps.push(e);
            }
        }
    }
    let refused_keys = s.open.values().flatten().flat_map(|r| r.refused_keys.clone()).collect();
    let closing = s.closing();
    let down = std::mem::take(&mut s.down);
    s.close();
    Pulled { wraps, reached: answered.len(), answered, down, refused_keys, closing }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Unwrapped {
    Letter { opened: Opened, letter: Box<Letter>, to: usize },
    Drop(&'static str),
}

fn keys_match(l: &Letter, keys: &[[u8; 32]]) -> bool {
    {
        l.blobs.len() == keys.len() && l.blobs.iter().zip(keys).all(|(b, k)| file::sha256(k) == b.key_hash)
    }
}

pub fn unwrap(w: &Event, keys: &[[u8; 32]]) -> Unwrapped {
    let Some((to, opened)) = keys.iter().enumerate().find_map(|(i, k)| wrap::open(w, k).map(|o| (i, o))) else { return Unwrapped::Drop("unopened") };
    if !opened.letter.verify() {
        return Unwrapped::Drop("unsigned");
    }
    let Some(l) = letter::read(&opened.letter) else { return Unwrapped::Drop("unshaped") };
    if !keys_match(&l, &opened.keys) {
        return Unwrapped::Drop("keys");
    }
    Unwrapped::Letter { letter: Box::new(l), opened, to }
}

pub fn put_file(name: &str, plain: &[u8], servers: &[String], sk: &[u8; 32], now: u64) -> R<(Blob, [u8; 32])> {
    let name = file::name_for(name)?;
    let s = file::seal(plain)?;
    let url = put_sealed(&s.ct, servers, sk, now)?;
    let blob = Blob { name, x: s.x, ox: s.ox, bytes: s.ct.len() as u64, key_hash: file::sha256(&s.key), nonce: s.nonce, urls: vec![url] };
    Ok((blob, s.key))
}

pub fn put_sealed(ct: &[u8], servers: &[String], sk: &[u8; 32], now: u64) -> R<String> {
    let mut tried: Vec<Refusal> = Vec::new();
    for srv in servers {
        match crate::blossom::upload(srv, sk, ct, now) {
            Ok(u) => return Ok(u),
            Err(e) => tried.push(e),
        }
    }
    Err(all_refused(tried))
}

pub fn all_refused(tried: Vec<Refusal>) -> Refusal {
    const FIRST: [&str; 3] = [refuse::FILES_TOO_LARGE, refuse::FILES_MEDIA, refuse::FILES_REFUSED];
    let name = FIRST.into_iter().find(|n| tried.iter().any(|r| r.name == *n)).or_else(|| tried.first().map(|r| r.name)).unwrap_or(refuse::FILES_DOWN);
    let detail = if tried.is_empty() { "no file server is set".to_string() } else { tried.iter().map(|r| r.detail.clone()).collect::<Vec<_>>().join("; ") };
    Refusal::new(name, detail)
}

pub fn planned_urls(x: &[u8; 32], servers: &[String]) -> Vec<String> {
    servers.iter().map(|s| format!("{}/{}", s.trim_end_matches('/'), hexs::lower(x))).filter(|u| file::fetchable(u)).collect()
}

pub fn get_file(b: &Blob, key: &[u8; 32], also: &[String], sk: &[u8; 32], now: u64) -> R<Vec<u8>> {
    let mut tried: Vec<String> = b.urls.clone();
    for s in also {
        let u = format!("{}/{}", s.trim_end_matches('/'), hexs::lower(&b.x));
        if !tried.contains(&u) {
            tried.push(u);
        }
    }
    let mut last = Refusal::new(refuse::FILE_GONE, "no address to fetch the file from");
    for u in tried {
        match crate::blossom::fetch(&u, b.bytes, Some((sk, &b.x, now))) {
            Ok(ct) => return file::open(&ct, &b.x, &b.ox, key, &b.nonce),
            Err(e) => {
                if last.name == refuse::FILE_GONE || e.name == refuse::FILE_HASH {
                    last = e;
                }
            }
        }
    }
    Err(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::letter::{Case, Draft, Line, Type};

    #[test]
    fn a_wrap_whose_keys_do_not_match_its_blobs_is_dropped_whole() {
        let author = [3u8; 32];
        let me = [4u8; 32];
        let pk = event::xonly(&me).unwrap();
        let mut d = Draft::new(&Case::new(1, "0x00000000000000000000000000000000000000aa", "0x1").unwrap(), &Line::Group, Type::File);
        let key = [8u8; 32];
        d.blobs = vec![Blob { name: "a.txt".into(), x: [1; 32], ox: [2; 32], bytes: 20, key_hash: file::sha256(&key), nonce: [0; 12], urls: vec!["https://f.example/x".into()] }];
        let l = d.sign(&author, 5).unwrap();
        let good = wrap::wrap(&l, &[key], &pk, 100).unwrap();
        assert!(matches!(unwrap(&good, &[me]), Unwrapped::Letter { .. }));
        let bad = wrap::wrap(&l, &[[9u8; 32]], &pk, 100).unwrap();
        assert_eq!(unwrap(&bad, &[me]), Unwrapped::Drop("keys"), "victim: a receiver who keeps a letter whose file never opens");
        let none = wrap::wrap(&l, &[], &pk, 100).unwrap();
        assert_eq!(unwrap(&none, &[me]), Unwrapped::Drop("keys"));
        assert!(matches!(unwrap(&good, &[me]), Unwrapped::Letter { .. }), "the same letter with the right key is taken afterwards");
    }

    #[test]
    fn republishing_waits_a_day() {
        assert!(due(None, 5));
        assert!(!due(Some(100), 100 + crate::REPUBLISH_AFTER));
        assert!(due(Some(100), 101 + crate::REPUBLISH_AFTER));
    }
}
