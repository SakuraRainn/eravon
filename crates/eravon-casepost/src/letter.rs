use crate::event::Event;
use crate::hexs;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Case {
    pub chain: u64,
    pub venue: String,
    pub case_id: String,
}

impl Case {
    pub fn new(chain: u64, venue: &str, case_id: &str) -> Option<Case> {
        let venue = hexs::address(venue)?;
        let body = case_id.trim().strip_prefix("0x").unwrap_or(case_id.trim()).to_ascii_lowercase();
        if body.is_empty() || body.len() > 64 || hexs::read_lower(&format!("{}{body}", if body.len() % 2 == 1 { "0" } else { "" })).is_none() {
            return None;
        }
        Some(Case { chain, venue, case_id: format!("0x{body:0>64}") })
    }

    pub fn tag(&self) -> Vec<String> {
        vec!["case".into(), self.chain.to_string(), self.venue.clone(), self.case_id.clone()]
    }

    fn read(t: &[String]) -> Option<Case> {
        let [_, chain, venue, id] = t else { return None };
        if chain.is_empty() || (chain.len() > 1 && chain.starts_with('0')) || !chain.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        if !hexs::is_address(venue) || id.len() != 66 || !id.starts_with("0x") || hexs::read_lower(&id[2..]).is_none() {
            return None;
        }
        Some(Case { chain: chain.parse().ok()?, venue: venue.clone(), case_id: id.clone() })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Line {
    Group,
    Party(String),
}

impl Line {
    pub fn word(&self) -> String {
        match self {
            Line::Group => "group".into(),
            Line::Party(a) => a.clone(),
        }
    }

    pub fn of(w: &str) -> Option<Line> {
        if w == "group" {
            return Some(Line::Group);
        }
        hexs::is_address(w).then(|| Line::Party(w.to_string()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Type {
    Note,
    File,
    Evidence,
    Added,
    Receipt,
    Closed,
    Opened,
}

impl Type {
    pub const ALL: [Type; 7] = [Type::Note, Type::File, Type::Evidence, Type::Added, Type::Receipt, Type::Closed, Type::Opened];

    pub fn word(self) -> &'static str {
        match self {
            Type::Note => "note",
            Type::File => "file",
            Type::Evidence => "evidence",
            Type::Added => "added",
            Type::Receipt => "receipt",
            Type::Closed => "closed",
            Type::Opened => "opened",
        }
    }

    pub fn of(w: &str) -> Option<Type> {
        Type::ALL.into_iter().find(|t| t.word() == w)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Blob {
    pub name: String,
    pub x: [u8; 32],
    pub ox: [u8; 32],
    pub bytes: u64,
    pub key_hash: [u8; 32],
    pub nonce: [u8; 12],
    pub urls: Vec<String>,
}

impl Blob {
    pub fn tag(&self) -> Vec<String> {
        let mut t = vec![
            "blob".to_string(),
            self.name.clone(),
            hexs::lower(&self.x),
            hexs::lower(&self.ox),
            self.bytes.to_string(),
            hexs::lower(&self.key_hash),
            hexs::lower(&self.nonce),
        ];
        t.extend(self.urls.iter().cloned());
        t
    }

    fn read(t: &[String]) -> Option<Blob> {
        if t.len() < 8 {
            return None;
        }
        let name = crate::file::clean_name(&t[1]).filter(|n| *n == t[1])?;
        let bytes: u64 = t[4].parse().ok().filter(|_| t[4].bytes().all(|b| b.is_ascii_digit()))?;
        if bytes < 16 || bytes > crate::FILE_MAX + 16 {
            return None;
        }
        let urls: Vec<String> = t[7..].to_vec();
        if !urls.iter().all(|u| crate::file::fetchable(u)) {
            return None;
        }
        Some(Blob { name, x: hexs::fixed(&t[2])?, ox: hexs::fixed(&t[3])?, bytes, key_hash: hexs::fixed(&t[5])?, nonce: hexs::fixed(&t[6])?, urls })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Letter {
    pub event: Event,
    pub case: Case,
    pub line: Line,
    pub kind: Type,
    pub to: Vec<[u8; 32]>,
    pub blobs: Vec<Blob>,
    pub manifest: Option<String>,
    pub class: Option<String>,
    pub replies: Option<[u8; 32]>,
    pub got: Vec<[u8; 32]>,
}

fn word32(s: &str) -> Option<String> {
    (s.len() == 66 && s.starts_with("0x") && hexs::read_lower(&s[2..]).is_some()).then(|| s.to_string())
}

pub fn read(e: &Event) -> Option<Letter> {
    if e.kind != crate::KIND_LETTER {
        return None;
    }
    let one = |n: &str| -> Option<Vec<String>> {
        let v = e.tag(n);
        match v.as_slice() {
            [t] => Some((*t).clone()),
            _ => None,
        }
    };
    let case = Case::read(&one("case")?)?;
    let line = one("line").filter(|t| t.len() == 2).and_then(|t| Line::of(&t[1]))?;
    let kind = one("type").filter(|t| t.len() == 2).and_then(|t| Type::of(&t[1]))?;
    let mut to: Vec<[u8; 32]> = Vec::new();
    for t in e.tag("p") {
        let k = t.get(1).filter(|_| t.len() == 2).and_then(|x| hexs::fixed::<32>(x))?;
        if to.contains(&k) {
            return None;
        }
        to.push(k);
    }
    let blobs = e.tag("blob").into_iter().map(|t| Blob::read(t)).collect::<Option<Vec<_>>>()?;
    let lone = |n: &str| -> Option<Option<String>> {
        match e.tag(n).as_slice() {
            [] => Some(None),
            [t] if t.len() == 2 => Some(Some(t[1].clone())),
            _ => None,
        }
    };
    let manifest = match lone("manifest")? {
        Some(m) => Some(word32(&m)?),
        None => None,
    };
    let class = lone("class")?;
    let replies = match lone("e")? {
        Some(x) => Some(hexs::fixed::<32>(&x)?),
        None => None,
    };
    let got = e.tag("ox").into_iter().map(|t| t.get(1).filter(|_| t.len() == 2).and_then(|x| hexs::fixed::<32>(x))).collect::<Option<Vec<_>>>()?;
    let empty = e.content.is_empty();
    let known = ["case", "line", "type", "p", "blob", "manifest", "class", "e", "ox"];
    if e.tags.iter().any(|t| t.first().is_none_or(|n| !known.contains(&n.as_str()))) {
        return None;
    }
    let shaped = match kind {
        Type::Note => blobs.is_empty() && manifest.is_none() && class.is_none() && replies.is_none() && got.is_empty(),
        Type::File => blobs.len() == 1 && manifest.is_none() && class.is_none() && replies.is_none() && got.is_empty(),
        Type::Evidence => empty && !blobs.is_empty() && manifest.is_some() && class.is_none() && replies.is_none() && got.is_empty(),
        Type::Added => empty && blobs.is_empty() && manifest.is_some() && class.as_deref().is_some_and(|c| c == "verifier" || c == "judge") && replies.is_none() && got.is_empty(),
        Type::Receipt => empty && blobs.is_empty() && class.is_none() && replies.is_some(),
        Type::Closed | Type::Opened => empty && blobs.is_empty() && manifest.is_none() && class.is_none() && replies.is_none() && got.is_empty(),
    };
    shaped.then(|| Letter { event: e.clone(), case, line, kind, to, blobs, manifest, class, replies, got })
}

pub struct Draft {
    pub case: Case,
    pub line: Line,
    pub kind: Type,
    pub to: Vec<[u8; 32]>,
    pub content: String,
    pub blobs: Vec<Blob>,
    pub manifest: Option<String>,
    pub class: Option<String>,
    pub replies: Option<[u8; 32]>,
    pub got: Vec<[u8; 32]>,
}

impl Draft {
    pub fn new(case: &Case, line: &Line, kind: Type) -> Draft {
        Draft { case: case.clone(), line: line.clone(), kind, to: Vec::new(), content: String::new(), blobs: Vec::new(), manifest: None, class: None, replies: None, got: Vec::new() }
    }

    pub fn tags(&self) -> Vec<Vec<String>> {
        let mut t = vec![self.case.tag(), vec!["line".into(), self.line.word()], vec!["type".into(), self.kind.word().into()]];
        let mut seen: Vec<[u8; 32]> = Vec::new();
        for k in &self.to {
            if !seen.contains(k) {
                seen.push(*k);
                t.push(vec!["p".into(), hexs::lower(k)]);
            }
        }
        t.extend(self.blobs.iter().map(Blob::tag));
        if let Some(m) = &self.manifest {
            t.push(vec!["manifest".into(), m.clone()]);
        }
        if let Some(c) = &self.class {
            t.push(vec!["class".into(), c.clone()]);
        }
        if let Some(e) = &self.replies {
            t.push(vec!["e".into(), hexs::lower(e)]);
        }
        t.extend(self.got.iter().map(|x| vec!["ox".into(), hexs::lower(x)]));
        t
    }

    pub fn sign(&self, sk: &[u8; 32], now: u64) -> crate::refuse::R<Event> {
        crate::event::sign(sk, now, crate::KIND_LETTER, self.tags(), self.content.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn case() -> Case {
        Case::new(1, "0x00000000000000000000000000000000000000aa", "0x5").unwrap()
    }

    #[test]
    fn the_case_tag_pads_the_case_and_lowers_the_venue() {
        let c = Case::new(10, "0xAA000000000000000000000000000000000000BB", "0xAbC").unwrap();
        assert_eq!(c.tag(), vec!["case", "10", "0xaa000000000000000000000000000000000000bb", "0x0000000000000000000000000000000000000000000000000000000000000abc"]);
    }

    #[test]
    fn each_kind_has_its_shape_and_a_shape_out_of_the_table_does_not_read() {
        let sk = [6u8; 32];
        let mut d = Draft::new(&case(), &Line::Group, Type::Note);
        d.content = "hi".into();
        d.to = vec![[1; 32], [2; 32]];
        let l = read(&d.sign(&sk, 5).unwrap()).unwrap();
        assert_eq!((l.kind, l.line, l.to.len()), (Type::Note, Line::Group, 2));
        let mut closed = Draft::new(&case(), &Line::Group, Type::Closed);
        closed.content = "x".into();
        assert!(read(&closed.sign(&sk, 5).unwrap()).is_none(), "content must be empty");
        let mut twice = d.sign(&sk, 5).unwrap();
        twice.tags.push(vec!["p".into(), hexs::lower(&[1; 32])]);
        let twice = crate::event::sign(&sk, 5, crate::KIND_LETTER, twice.tags, "hi".into()).unwrap();
        assert!(read(&twice).is_none(), "a recipient listed twice");
        let mut two_lines = d.tags();
        two_lines.push(vec!["line".into(), "group".into()]);
        assert!(read(&crate::event::sign(&sk, 5, crate::KIND_LETTER, two_lines, "hi".into()).unwrap()).is_none());
        let mut added = Draft::new(&case(), &Line::Group, Type::Added);
        added.manifest = Some(format!("0x{}", "ab".repeat(32)));
        added.class = Some("judge".into());
        assert!(read(&added.sign(&sk, 5).unwrap()).is_some());
        added.class = Some("other".into());
        assert!(read(&added.sign(&sk, 5).unwrap()).is_none());
    }

    #[test]
    fn a_blob_with_a_bad_name_or_an_open_address_does_not_read() {
        let blob = |name: &str, url: &str| Blob { name: name.into(), x: [1; 32], ox: [2; 32], bytes: 20, key_hash: [3; 32], nonce: [4; 12], urls: vec![url.into()] };
        let sk = [6u8; 32];
        let mut d = Draft::new(&case(), &Line::Group, Type::File);
        d.blobs = vec![blob("a.txt", "https://f.example/x")];
        assert!(read(&d.sign(&sk, 5).unwrap()).is_some());
        d.blobs = vec![blob("../a.txt", "https://f.example/x")];
        assert!(read(&d.sign(&sk, 5).unwrap()).is_none(), "victim: a receiver whose file lands outside the downloads folder");
        d.blobs = vec![blob("a.txt", "http://10.0.0.1/x")];
        assert!(read(&d.sign(&sk, 5).unwrap()).is_none(), "victim: a receiver whose machine probes a private network for a member");
        d.blobs = vec![blob("a.txt", "http://127.0.0.1:9/x")];
        assert!(read(&d.sign(&sk, 5).unwrap()).is_some(), "loopback plain only for local test");
    }
}
