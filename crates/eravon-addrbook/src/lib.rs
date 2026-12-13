#![forbid(unsafe_code)]

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub address: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Related {
    pub address: String,
    pub chain: u64,
    pub instance: String,
    pub number: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    pub entry: Entry,
    pub orders: Vec<Related>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bad {
    Address,
    Label,
    Named(String),
    NotIn,
}

impl Bad {
    pub fn field(&self) -> &'static str {
        match self {
            Bad::Address | Bad::Named(_) | Bad::NotIn => "address",
            Bad::Label => "label",
        }
    }
}

pub type Write = (String, String);

pub const SEARCH_ORDER_MIN: usize = 4;

pub fn fold<I: IntoIterator<Item = (String, String)>>(raw: I) -> Vec<Entry> {
    let mut seen: Vec<Entry> = Vec::new();
    for (address, label) in raw {
        let address = address.trim().to_ascii_lowercase();
        if address.is_empty() || seen.iter().any(|e| e.address == address) {
            continue;
        }
        seen.push(Entry { address, label: label.trim().to_string() });
    }
    seen.retain(|e| !e.label.is_empty());
    seen
}

pub fn shape_ok(address: &str) -> bool {
    let a = address.trim();
    a.len() == 42 && a.starts_with("0x") && a[2..].bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn address(raw: &str, checksum: impl Fn(&str) -> Option<String>) -> Result<String, Bad> {
    let a = raw.trim();
    if !shape_ok(a) {
        return Err(Bad::Address);
    }
    let body = &a[2..];
    let mixed = body.bytes().any(|b| b.is_ascii_uppercase()) && body.bytes().any(|b| b.is_ascii_lowercase());
    if mixed && checksum(a).as_deref() != Some(a) {
        return Err(Bad::Address);
    }
    Ok(a.to_ascii_lowercase())
}

pub fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

pub fn named<'a>(book: &'a [Entry], address: &str) -> Option<&'a Entry> {
    book.iter().find(|e| same(&e.address, address))
}

pub fn vouched(to: &str, book: &[Entry], seats: &[String]) -> bool {
    named(book, to).is_some() || seats.iter().any(|s| same(s, to))
}

fn label_of(label: &str) -> Result<String, Bad> {
    let l = label.trim();
    if l.is_empty() { Err(Bad::Label) } else { Ok(l.to_string()) }
}

pub fn add(book: &[Entry], raw: &str, label: &str, checksum: impl Fn(&str) -> Option<String>) -> Result<Vec<Write>, Bad> {
    let a = address(raw, checksum)?;
    if let Some(e) = named(book, &a) {
        return Err(Bad::Named(e.label.clone()));
    }
    Ok(vec![(a, label_of(label)?)])
}

pub fn rename(book: &[Entry], address: &str, label: &str) -> Result<Vec<Write>, Bad> {
    let e = named(book, address).ok_or(Bad::NotIn)?;
    Ok(vec![(e.address.clone(), label_of(label)?)])
}

pub fn remove(book: &[Entry], address: &str) -> Result<Vec<Write>, Bad> {
    let e = named(book, address).ok_or(Bad::NotIn)?;
    Ok(vec![(e.address.clone(), String::new())])
}

pub fn readdress(book: &[Entry], was: &str, raw: &str, checksum: impl Fn(&str) -> Option<String>) -> Result<Vec<Write>, Bad> {
    let old = named(book, was).ok_or(Bad::NotIn)?;
    let a = address(raw, checksum)?;
    if let Some(e) = named(book, &a) {
        return Err(Bad::Named(e.label.clone()));
    }
    Ok(vec![(old.address.clone(), String::new()), (a, old.label.clone())])
}

pub fn pin(book: &[Entry], address: &str, label: &str) -> Vec<Write> {
    let l = label.trim();
    let a = address.trim().to_ascii_lowercase();
    if l.is_empty() && named(book, &a).is_none() {
        return Vec::new();
    }
    vec![(a, l.to_string())]
}

fn plain(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace() && *c != '\u{b7}').collect::<String>().to_lowercase()
}

pub fn search(book: &[Entry], related: &[Related], q: &str) -> Vec<Hit> {
    let raw = q.trim().to_lowercase();
    if raw.is_empty() {
        return book.iter().cloned().map(|entry| Hit { entry, orders: Vec::new() }).collect();
    }
    let mut out: Vec<Hit> = book
        .iter()
        .filter(|e| e.label.to_lowercase().contains(&raw) || e.address.contains(&raw))
        .cloned()
        .map(|entry| Hit { entry, orders: Vec::new() })
        .collect();
    let n = plain(q);
    if n.chars().count() >= SEARCH_ORDER_MIN {
        for e in book {
            if out.iter().any(|h| h.entry.address == e.address) {
                continue;
            }
            let orders: Vec<Related> = related
                .iter()
                .filter(|r| same(&r.address, &e.address) && (plain(&r.number).contains(&n) || r.instance.to_lowercase().contains(&n)))
                .cloned()
                .collect();
            if !orders.is_empty() {
                out.push(Hit { entry: e.clone(), orders });
            }
        }
    }
    out
}
