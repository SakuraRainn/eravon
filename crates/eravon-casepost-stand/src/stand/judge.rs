use eravon_casepost::book::{self, Me, Unwrapped};
use eravon_casepost::json::{self, Value};
use eravon_casepost::letter::{Case, Draft, Letter, Line, Type};
use eravon_casepost::member::{self, Reading, SeatRead};
use eravon_casepost::{hexs, Refusal};

pub struct Desk {
    pub identity: [u8; 32],
    pub directory: Vec<String>,
    pub inbox: Vec<String>,
    pub files: Vec<String>,
    pub now: u64,
}

pub fn reading_of(text: &str) -> Option<Reading> {
    let v = json::parse(text.as_bytes())?;
    let c = v.member("case")?.arr()?;
    let case = Case::new(c.first()?.u64()?, c.get(1)?.str()?, c.get(2)?.str()?)?;
    let seats = v.member("seats")?.arr()?.iter().map(|s| Some(SeatRead { judge: s.member("judge")?.str()?.to_ascii_lowercase(), state: u8::try_from(s.member("state")?.u64()?).ok()? })).collect::<Option<Vec<_>>>()?;
    let current = v.member("current").and_then(Value::arr).map(|a| a.iter().filter_map(|p| Some((p.arr()?.first()?.str()?.to_ascii_lowercase(), p.arr()?.get(1)?.str()?.to_ascii_lowercase()))).collect()).unwrap_or_default();
    Some(Reading { case, roles: v.member("roles")?.str()?.to_string(), parties: v.member("parties")?.str_list()?.into_iter().map(|p| p.to_ascii_lowercase()).collect(), seats, current })
}

pub enum Wrong {
    None,
    Key,
    Ox,
}

pub enum Odd {
    None,
    Stranger,
    File(String, Vec<u8>, Wrong),
}

#[allow(dead_code)]
#[derive(Debug, PartialEq, Eq)]
pub enum Unmatched {
    File(String),
    Manifest,
    Chain,
}

pub struct Kept {
    pub letter: Letter,
    pub keys: Vec<[u8; 32]>,
    pub from: String,
}

impl Desk {
    fn me(&self) -> Result<Me, Refusal> {
        Me::of(&super::keys::Raw(self.identity), "").map_err(|(_, d)| Refusal::new(eravon_casepost::refuse::KEY, d))
    }

    pub fn setup(&self, open: bool) -> Result<Value, Refusal> {
        let me = self.me()?;
        let evs = book::statements(&super::keys::Raw(self.identity), "", &me, open, &self.inbox, &self.files, self.now).map_err(|(_, d)| Refusal::new(eravon_casepost::refuse::KEY, d))?;
        let mut s = book::Session::new(&book::targets(&self.directory, &self.inbox), self.now);
        let mut taken = 0;
        for e in &evs {
            taken += s.publish_all(e, Some(&me.comm)).into_iter().filter(|(_, r)| matches!(r, Ok(eravon_casepost::relay::Put::Taken))).count();
        }
        s.close();
        Ok(Value::Obj(vec![("address".into(), Value::s(&me.address)), ("key".into(), Value::Str(hexs::lower(&me.key))), ("taken".into(), Value::n(taken as u64))]))
    }

    pub fn find(&self, address: &str) -> Value {
        let mut d = book::Session::new(&self.directory, self.now);
        let state = match d.find(address) {
            book::Find::Open { .. } => "ok",
            book::Find::Off { .. } => "closed",
            book::Find::NotSetUp => "none",
            book::Find::Unreachable => "unreachable",
            book::Find::Conflict => "conflict",
        };
        d.close();
        Value::Obj(vec![("address".into(), Value::s(address)), ("state".into(), Value::s(state))])
    }

    pub fn pull(&self, r: &Reading) -> Result<Vec<Kept>, Refusal> {
        let me = self.me()?;
        let relays = book::targets(&self.directory, &self.inbox);
        let got = book::pull(&[me.comm], &relays, &|_| 0, self.now);
        let members = r.members()?;
        let mut senders: Vec<[u8; 32]> = Vec::new();
        let mut open = Vec::new();
        for w in &got.wraps {
            if let Unwrapped::Letter { opened, letter, .. } = book::unwrap(w, &[me.comm]) {
                if !senders.contains(&letter.event.pubkey) {
                    senders.push(letter.event.pubkey);
                }
                open.push((opened.keys, *letter));
            }
        }
        let mut s = book::Session::new(&self.directory, self.now);
        let (map, _) = s.senders(&senders);
        s.close();
        let mut out: Vec<Kept> = Vec::new();
        for (keys, l) in open {
            let Some([addr]) = map.get(&l.event.pubkey).map(Vec::as_slice) else { continue };
            if l.case != r.case || member::judge(&l, addr, &me.address, &members).is_err() || out.iter().any(|k| k.letter.event.id == l.event.id) {
                continue;
            }
            out.push(Kept { letter: l, keys, from: addr.clone() });
        }
        Ok(out)
    }

    pub fn fetch(&self, k: &Kept, out: &std::path::Path) -> Result<Vec<Value>, Refusal> {
        let me = self.me()?;
        let mut s = book::Session::new(&self.directory, self.now);
        let also = match s.find(&k.from) {
            book::Find::Open { files, .. } => files,
            _ => Vec::new(),
        };
        s.close();
        let mut rows = Vec::new();
        for (b, key) in k.letter.blobs.iter().zip(&k.keys) {
            let plain = book::get_file(b, key, &also, &me.comm, self.now)?;
            std::fs::write(out.join(&b.name), &plain).map_err(|e| Refusal::new(eravon_casepost::refuse::FILES_DOWN, e.to_string()))?;
            rows.push(Value::Obj(vec![("name".into(), Value::s(&b.name)), ("x".into(), Value::Str(hexs::lower(&b.x))), ("ox".into(), Value::Str(hexs::lower(&b.ox))), ("bytes".into(), Value::n(plain.len() as u64))]));
        }
        Ok(rows)
    }

    #[allow(dead_code)]
    pub fn judged(&self, k: &Kept, open: &dyn Fn(&[(String, Vec<u8>)]) -> Option<Vec<u8>>, committed: &dyn Fn(&str) -> bool) -> Result<(), Unmatched> {
        let me = self.me().map_err(|r| Unmatched::File(r.name.to_string()))?;
        let mut s = book::Session::new(&self.directory, self.now);
        let also = match s.find(&k.from) {
            book::Find::Open { files, .. } => files,
            _ => Vec::new(),
        };
        s.close();
        let mut parts = Vec::new();
        for (b, key) in k.letter.blobs.iter().zip(&k.keys) {
            let plain = book::get_file(b, key, &also, &me.comm, self.now).map_err(|r| Unmatched::File(r.name.to_string()))?;
            parts.push((b.name.clone(), plain));
        }
        let manifest = k.letter.manifest.clone().unwrap_or_default();
        let opened = open(&parts).ok_or(Unmatched::Manifest)?;
        if !hexs::prefixed(&eravon_casepost::file::sha256(&opened)).eq_ignore_ascii_case(&manifest) {
            return Err(Unmatched::Manifest);
        }
        if !committed(&manifest) {
            return Err(Unmatched::Chain);
        }
        Ok(())
    }

    pub fn send(&self, r: &Reading, line: &Line, kind: Type, content: &str, replies: Option<&Kept>, manifest: Option<String>, class: Option<String>) -> Result<Value, Refusal> {
        self.send_as(r, line, kind, content, replies, manifest, class, Odd::None)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn send_as(&self, r: &Reading, line: &Line, kind: Type, content: &str, replies: Option<&Kept>, manifest: Option<String>, class: Option<String>, odd: Odd) -> Result<Value, Refusal> {
        let me = self.me()?;
        let members = r.members()?;
        let on: Vec<&member::Member> = match odd {
            Odd::Stranger => members.parties.iter().chain(members.judges.iter()).collect(),
            _ => members.sendable(line, &me.address)?,
        };
        let mut d = Draft::new(&r.case, line, kind);
        d.content = content.to_string();
        d.manifest = manifest;
        d.class = class;
        let mut dir = book::Session::new(&self.directory, self.now);
        let mut targets: Vec<([u8; 32], Vec<String>)> = vec![(me.key, book::targets(&self.directory, &self.inbox))];
        let only: Option<String> = replies.map(|k| k.from.clone());
        for m in on {
            if m.address == me.address || only.as_ref().is_some_and(|o| *o != m.address) {
                continue;
            }
            if let book::Find::Open { key, inbox, .. } = dir.find(&m.address) {
                targets.push((key, if inbox.is_empty() { self.directory.clone() } else { inbox }));
            }
        }
        dir.close();
        if let Some(k) = replies {
            d.replies = Some(k.letter.event.id);
            d.got = k.letter.blobs.iter().map(|b| b.ox).collect();
            if d.manifest.is_none() {
                d.manifest = k.letter.manifest.clone();
            }
        }
        let mut keys: Vec<[u8; 32]> = Vec::new();
        if let Odd::File(name, plain, how) = &odd {
            let (mut b, key) = book::put_file(name, plain, &self.files, &me.comm, self.now)?;
            match how {
                Wrong::Key => keys.push([0x5a; 32]),
                Wrong::Ox => {
                    b.ox = [0x5a; 32];
                    keys.push(key);
                }
                Wrong::None => keys.push(key),
            }
            d.blobs.push(b);
        }
        d.to = targets.iter().map(|(k, _)| *k).collect();
        let letter = d.sign(&me.comm, self.now)?;
        let mut delivered = Vec::new();
        for (k, relays) in &targets {
            let sent = book::deliver(&letter, &keys, k, relays, &me.comm, self.now)?;
            if sent.delivered() {
                delivered.push(Value::Str(hexs::lower(k)));
            }
        }
        Ok(Value::Obj(vec![("id".into(), Value::Str(letter.id_hex())), ("delivered".into(), Value::Arr(delivered))]))
    }
}

pub fn kept_value(k: &Kept) -> Value {
    let l = &k.letter;
    Value::Obj(vec![
        ("id".into(), Value::Str(l.event.id_hex())),
        ("from".into(), Value::s(&k.from)),
        ("line".into(), Value::Str(l.line.word())),
        ("type".into(), Value::s(l.kind.word())),
        ("text".into(), Value::s(&l.event.content)),
        ("manifest".into(), l.manifest.clone().map_or(Value::Null, Value::Str)),
        ("blobs".into(), Value::Arr(l.blobs.iter().map(|b| Value::Obj(vec![("name".into(), Value::s(&b.name)), ("x".into(), Value::Str(hexs::lower(&b.x))), ("ox".into(), Value::Str(hexs::lower(&b.ox)))])).collect())),
    ])
}
