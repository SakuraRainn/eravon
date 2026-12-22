use eravon_galeed::Value;

use crate::draft::Draft;

pub const V_BUNDLE: &str = "eravon.goods.bundle/1";
pub const BUNDLE_JSON: &str = "bundle.json";
pub const IMAGES_DIR: &str = "images/";
pub const BUNDLE_MAX: u64 = 16 * 1024 * 1024;
pub const IMAGE_MAX: u64 = 8 * 1024 * 1024;
pub const IMAGES_MAX: usize = 20;
pub const DRAFTS_MAX: usize = 16;
pub const OPEN_WINDOW_MAX: u64 = 259_200;
pub const WORDS_MAX: usize = 40;
pub const URL_MAX: usize = 2048;

pub const E_BUNDLE_SHAPE: &str = "E_BUNDLE_SHAPE";
pub const E_BUNDLE_MEMBER: &str = "E_BUNDLE_MEMBER";
pub const E_BUNDLE_FILE: &str = "E_BUNDLE_FILE";
pub const E_BUNDLE_IMAGE: &str = "E_BUNDLE_IMAGE";
pub const E_BUNDLE_REFS: &str = "E_BUNDLE_REFS";
pub const E_BUNDLE_DRAFT: &str = "E_BUNDLE_DRAFT";
pub const E_BUNDLE_NO_CHAIN: &str = "E_BUNDLE_NO_CHAIN";
pub const E_BUNDLE_CR: &str = "E_BUNDLE_CR";
pub const E_BUNDLE_TOO_LARGE: &str = "E_BUNDLE_TOO_LARGE";
pub const E_BUNDLE_CANDS_FULL: &str = "E_BUNDLE_CANDS_FULL";

pub const NAMES: [&str; 10] = [E_BUNDLE_SHAPE, E_BUNDLE_MEMBER, E_BUNDLE_FILE, E_BUNDLE_IMAGE, E_BUNDLE_REFS, E_BUNDLE_DRAFT, E_BUNDLE_NO_CHAIN, E_BUNDLE_CR, E_BUNDLE_TOO_LARGE, E_BUNDLE_CANDS_FULL];

pub const TOP: [&str; 7] = ["candidates", "chains", "drafts", "files", "from", "token", "v"];
pub const TAKEN: [&str; 20] = [
    "buyerMayOpen",
    "deliveryNote",
    "deliveryPrivate",
    "description",
    "goodsPrivate",
    "ladder",
    "limitOrders",
    "maxOrders",
    "name",
    "openWindow",
    "price",
    "seriesId",
    "stage",
    "stages",
    "t1",
    "t1h",
    "t1m",
    "t2",
    "t2h",
    "t2m",
];
pub const KIND_JUDGE: &str = "judge";
pub const KIND_GUILD: &str = "guild";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub name: &'static str,
    pub args: Vec<String>,
    pub detail: String,
}

fn no(name: &'static str, args: &[&str], detail: impl Into<String>) -> Refused {
    Refused { name, args: args.iter().map(|a| a.to_string()).collect(), detail: detail.into() }
}

pub type R<T> = Result<T, Refused>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct From {
    pub name: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cand {
    pub kind: String,
    pub address: String,
    pub label: String,
}

impl Cand {
    pub fn pointer(&self, chain: u64) -> String {
        if self.kind == KIND_GUILD { format!("galeed:guild:{chain}:{}", self.address) } else { self.address.clone() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub sha256: String,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bundle {
    pub fingerprint: String,
    pub from: From,
    pub chains: Vec<u64>,
    pub token: String,
    pub candidates: Vec<Cand>,
    pub drafts: Vec<Value>,
    pub files: Vec<File>,
}

impl Bundle {
    pub fn short(&self) -> String {
        format!("{} {}", &self.fingerprint[..4], &self.fingerprint[4..8])
    }

    pub fn file(&self, sha256: &str) -> Option<&File> {
        self.files.iter().find(|f| f.sha256 == sha256)
    }

    pub fn series(&self) -> bool {
        self.drafts.iter().any(|d| d.get("seriesId").and_then(Value::as_str).is_some_and(|s| !s.is_empty()))
    }
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?]))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes([*b.get(at)?, *b.get(at + 1)?, *b.get(at + 2)?, *b.get(at + 3)?]))
}

const EOCD: u32 = 0x0605_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const LOCAL: u32 = 0x0403_4b50;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;

struct Entry {
    name: String,
    method: u16,
    crc: u32,
    packed: u64,
    plain: u64,
    at: u64,
}

fn shape(detail: impl Into<String>) -> Refused {
    no(E_BUNDLE_SHAPE, &[], detail)
}

fn name_ok(n: &str) -> bool {
    if n == BUNDLE_JSON {
        return true;
    }
    let Some(rest) = n.strip_prefix(IMAGES_DIR) else { return false };
    !rest.is_empty() && rest != "." && rest != ".." && !rest.contains("..") && rest.bytes().all(|c| c.is_ascii_graphic() && !matches!(c, b'/' | b'\\' | b':'))
}

fn entries(b: &[u8]) -> R<Vec<Entry>> {
    if b.len() < 22 {
        return Err(shape("too short to be a zip"));
    }
    let floor = b.len().saturating_sub(22 + 0xFFFF);
    let end = (floor..=b.len() - 22).rev().find(|i| u32_at(b, *i) == Some(EOCD)).ok_or_else(|| shape("no end of central directory"))?;
    let comment = usize::from(u16_at(b, end + 20).unwrap_or(0));
    if end + 22 + comment != b.len() {
        return Err(shape("bytes after the end of central directory"));
    }
    let (disk, cd_disk) = (u16_at(b, end + 4).unwrap_or(1), u16_at(b, end + 6).unwrap_or(1));
    let (here, total) = (u16_at(b, end + 8).unwrap_or(0), u16_at(b, end + 10).unwrap_or(0));
    let (size, offset) = (u32_at(b, end + 12).unwrap_or(0), u32_at(b, end + 16).unwrap_or(0));
    if disk != 0 || cd_disk != 0 || here != total {
        return Err(shape("split archives are not taken"));
    }
    if total == 0xFFFF || size == 0xFFFF_FFFF || offset == 0xFFFF_FFFF {
        return Err(shape("zip64 is not taken"));
    }
    if usize::from(total) > 1 + IMAGES_MAX {
        return Err(shape(format!("{total} entries; at most {}", 1 + IMAGES_MAX)));
    }
    let (start, stop) = (offset as usize, offset as usize + size as usize);
    if stop > end || start > stop {
        return Err(shape("central directory out of bounds"));
    }
    let mut out: Vec<Entry> = Vec::new();
    let mut at = start;
    for _ in 0..total {
        if u32_at(b, at) != Some(CENTRAL) {
            return Err(shape("broken central directory"));
        }
        let made = u16_at(b, at + 4).unwrap_or(0);
        let flags = u16_at(b, at + 8).unwrap_or(0);
        let method = u16_at(b, at + 10).unwrap_or(0);
        let crc = u32_at(b, at + 16).unwrap_or(0);
        let packed = u32_at(b, at + 20).unwrap_or(0);
        let plain = u32_at(b, at + 24).unwrap_or(0);
        let n = usize::from(u16_at(b, at + 28).unwrap_or(0));
        let x = usize::from(u16_at(b, at + 30).unwrap_or(0));
        let c = usize::from(u16_at(b, at + 32).unwrap_or(0));
        let disk_start = u16_at(b, at + 34).unwrap_or(1);
        let external = u32_at(b, at + 38).unwrap_or(0);
        let local = u32_at(b, at + 42).unwrap_or(0);
        let raw = b.get(at + 46..at + 46 + n).ok_or_else(|| shape("broken central directory"))?;
        if flags & 1 != 0 {
            return Err(shape("encrypted entries are not taken"));
        }
        if flags & 0x8 != 0 {
            return Err(shape("entries with a data descriptor are not taken"));
        }
        if flags & 0x800 != 0 || !raw.iter().all(|c| c.is_ascii_graphic()) {
            return Err(shape("entry names are printable ASCII"));
        }
        if disk_start != 0 || packed == 0xFFFF_FFFF || plain == 0xFFFF_FFFF || local == 0xFFFF_FFFF {
            return Err(shape("zip64 is not taken"));
        }
        if method != STORED && method != DEFLATED {
            return Err(shape(format!("method {method} is not taken")));
        }
        let kind = (external >> 16) & 0o170_000;
        if made >> 8 == 3 && kind != 0 && kind != 0o100_000 {
            return Err(shape("only plain files are taken"));
        }
        let name = String::from_utf8_lossy(raw).to_string();
        if !name_ok(&name) {
            return Err(shape(format!("entry name {name} is not taken")));
        }
        if out.iter().any(|e| e.name == name) {
            return Err(shape(format!("entry {name} appears twice")));
        }
        out.push(Entry { name, method, crc, packed: u64::from(packed), plain: u64::from(plain), at: u64::from(local) });
        at += 46 + n + x + c;
    }
    if at != stop {
        return Err(shape("central directory size does not match"));
    }
    Ok(out)
}

fn data_of<'a>(b: &'a [u8], e: &Entry, cd_start: usize) -> R<(usize, &'a [u8])> {
    let at = e.at as usize;
    if u32_at(b, at) != Some(LOCAL) {
        return Err(shape(format!("no local header for {}", e.name)));
    }
    let flags = u16_at(b, at + 6).unwrap_or(0);
    let method = u16_at(b, at + 8).unwrap_or(0);
    let crc = u32_at(b, at + 14).unwrap_or(0);
    let packed = u32_at(b, at + 18).unwrap_or(0);
    let plain = u32_at(b, at + 22).unwrap_or(0);
    let n = usize::from(u16_at(b, at + 26).unwrap_or(0));
    let x = usize::from(u16_at(b, at + 28).unwrap_or(0));
    let name = b.get(at + 30..at + 30 + n).ok_or_else(|| shape("broken local header"))?;
    if name != e.name.as_bytes() || method != e.method || flags & 0x9 != 0 || crc != e.crc || u64::from(packed) != e.packed || u64::from(plain) != e.plain {
        return Err(shape(format!("local header of {} differs from the central directory", e.name)));
    }
    let from = at + 30 + n + x;
    let to = from + e.packed as usize;
    if to > cd_start {
        return Err(shape(format!("{} runs into the central directory", e.name)));
    }
    Ok((at, &b[from..to]))
}

fn unpack(e: &Entry, data: &[u8]) -> R<Vec<u8>> {
    let plain = match e.method {
        STORED => data.to_vec(),
        _ => miniz_oxide::inflate::decompress_to_vec_with_limit(data, e.plain as usize).map_err(|_| shape(format!("{} does not inflate within its stated size", e.name)))?,
    };
    if plain.len() as u64 != e.plain || crc32fast::hash(&plain) != e.crc {
        return Err(shape(format!("{} does not match its stated size and checksum", e.name)));
    }
    Ok(plain)
}

pub fn unzip(b: &[u8]) -> R<Vec<(String, Vec<u8>)>> {
    if b.len() as u64 > BUNDLE_MAX {
        return Err(no(E_BUNDLE_TOO_LARGE, &[], format!("{} bytes; a bundle holds at most {BUNDLE_MAX}", b.len())));
    }
    let list = entries(b)?;
    let end = (b.len().saturating_sub(22 + 0xFFFF)..=b.len() - 22).rev().find(|i| u32_at(b, *i) == Some(EOCD)).unwrap_or(0);
    let cd_start = u32_at(b, end + 16).unwrap_or(0) as usize;
    let total: u64 = list.iter().map(|e| e.plain).sum();
    if total > BUNDLE_MAX {
        return Err(no(E_BUNDLE_TOO_LARGE, &[], format!("{total} bytes unpacked; a bundle holds at most {BUNDLE_MAX}")));
    }
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut out = Vec::new();
    for e in &list {
        if e.name != BUNDLE_JSON && e.plain > IMAGE_MAX {
            return Err(no(E_BUNDLE_IMAGE, &[&e.name], format!("{} is {} bytes; an image holds at most {IMAGE_MAX}", e.name, e.plain)));
        }
        let (at, data) = data_of(b, e, cd_start)?;
        let span = (at, at + 30 + e.name.len() + data.len());
        if spans.iter().any(|(s, t)| span.0 < *t && *s < span.1) {
            return Err(shape(format!("{} overlaps another entry", e.name)));
        }
        spans.push(span);
        out.push((e.name.clone(), unpack(e, data)?));
    }
    if !out.iter().any(|(n, _)| n == BUNDLE_JSON) {
        return Err(shape("no bundle.json at the root"));
    }
    Ok(out)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn sha256_hex(b: &[u8]) -> String {
    hex(&eravon_galeed::hash::sha256(b))
}

fn member(what: &str) -> Refused {
    no(E_BUNDLE_MEMBER, &[], what.to_string())
}

fn closed(v: &Value, allowed: &[&str], at: &str) -> R<()> {
    let o = v.as_obj().ok_or_else(|| member(&format!("{at} is not an object")))?;
    match o.iter().find(|(k, _)| !allowed.contains(&k.as_str())) {
        Some((k, _)) => Err(member(&format!("{at}.{k}"))),
        None => Ok(()),
    }
}

fn text<'a>(v: &'a Value, k: &str, at: &str) -> R<&'a str> {
    v.get(k).and_then(Value::as_str).ok_or_else(|| member(&format!("{at}.{k}")))
}

fn image_kind(b: &[u8]) -> bool {
    b.starts_with(&[0xFF, 0xD8, 0xFF]) || b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) || (b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP")
}

fn hex_digest(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

fn address_ok(s: &str) -> bool {
    s.len() == 42 && s.starts_with("0x") && s[2..].bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

pub fn open(b: &[u8]) -> R<Bundle> {
    let all = unzip(b)?;
    let json = &all.iter().find(|(n, _)| n == BUNDLE_JSON).expect("unzip keeps bundle.json").1;
    let v = eravon_galeed::canon::read_open(json).ok_or_else(|| shape("bundle.json is not JSON"))?;
    if eravon_galeed::canon::canonical(&v).as_deref() != Ok(json.as_slice()) {
        return Err(shape("bundle.json is not in canonical form: members in byte order, no spaces, whole numbers"));
    }
    closed(&v, &TOP, "bundle")?;
    if v.get("v").and_then(Value::as_str) != Some(V_BUNDLE) {
        return Err(member("v"));
    }
    let f = v.get("from").ok_or_else(|| member("from"))?;
    closed(f, &["name", "url"], "from")?;
    let from = From { name: text(f, "name", "from")?.to_string(), url: text(f, "url", "from")?.to_string() };
    if from.name.trim().is_empty() || from.name.chars().count() > WORDS_MAX || from.name.contains(['\r', '\n']) {
        return Err(member("from.name"));
    }
    if !from.url.starts_with("https://") || from.url.len() > URL_MAX || !from.url.bytes().all(|c| c.is_ascii_graphic()) {
        return Err(member("from.url"));
    }
    let chains: Vec<u64> = v.get("chains").and_then(Value::as_arr).ok_or_else(|| member("chains"))?.iter().map(Value::as_int).collect::<Option<Vec<_>>>().ok_or_else(|| member("chains"))?;
    if chains.is_empty() || chains.windows(2).any(|w| w[0] >= w[1]) {
        return Err(member("chains"));
    }
    let token = text(&v, "token", "bundle")?.to_string();
    if token.trim().is_empty() || token.len() > WORDS_MAX {
        return Err(member("token"));
    }
    let mut candidates: Vec<Cand> = Vec::new();
    for (i, c) in v.get("candidates").and_then(Value::as_arr).ok_or_else(|| member("candidates"))?.iter().enumerate() {
        let at = format!("candidates[{i}]");
        closed(c, &["address", "kind", "label"], &at)?;
        let cand = Cand { kind: text(c, "kind", &at)?.to_string(), address: text(c, "address", &at)?.to_string(), label: text(c, "label", &at)?.to_string() };
        if cand.kind != KIND_JUDGE && cand.kind != KIND_GUILD {
            return Err(member(&format!("{at}.kind")));
        }
        if !address_ok(&cand.address) {
            return Err(member(&format!("{at}.address")));
        }
        if cand.label.trim().is_empty() || cand.label.chars().count() > WORDS_MAX || cand.label.contains(['\r', '\n']) {
            return Err(member(&format!("{at}.label")));
        }
        if candidates.iter().any(|x| x.address == cand.address) {
            return Err(member(&format!("{at}.address")));
        }
        candidates.push(cand);
    }
    if candidates.is_empty() || candidates.len() > eravon_literals::constants::CANDIDATE_CAP {
        return Err(member("candidates"));
    }
    let drafts: Vec<Value> = v.get("drafts").and_then(Value::as_arr).ok_or_else(|| member("drafts"))?.clone();
    if drafts.is_empty() || drafts.len() > DRAFTS_MAX {
        return Err(member("drafts"));
    }
    let mut files: Vec<File> = Vec::new();
    for (i, x) in v.get("files").and_then(Value::as_arr).ok_or_else(|| member("files"))?.iter().enumerate() {
        let at = format!("files[{i}]");
        closed(x, &["bytes", "path", "sha256"], &at)?;
        let file = File { path: text(x, "path", &at)?.to_string(), sha256: text(x, "sha256", &at)?.to_string(), bytes: x.get("bytes").and_then(Value::as_int).ok_or_else(|| member(&format!("{at}.bytes")))? };
        if !hex_digest(&file.sha256) || files.iter().any(|f| f.path == file.path) {
            return Err(no(E_BUNDLE_FILE, &[&file.path], format!("{at} is listed twice or its sha256 is not 64 lowercase hex")));
        }
        files.push(file);
    }
    let images: Vec<&(String, Vec<u8>)> = all.iter().filter(|(n, _)| n != BUNDLE_JSON).collect();
    if images.len() > IMAGES_MAX {
        return Err(no(E_BUNDLE_IMAGE, &[], format!("{} images; at most {IMAGES_MAX}", images.len())));
    }
    for f in &files {
        let Some((_, bytes)) = images.iter().find(|(n, _)| *n == f.path) else { return Err(no(E_BUNDLE_FILE, &[&f.path], format!("{} is listed but not in the bundle", f.path))) };
        if bytes.len() as u64 != f.bytes || sha256_hex(bytes) != f.sha256 {
            return Err(no(E_BUNDLE_FILE, &[&f.path], format!("{} does not match its listed size and sha256", f.path)));
        }
        if !image_kind(bytes) {
            return Err(no(E_BUNDLE_IMAGE, &[&f.path], format!("{} is not a JPEG, PNG or WebP image", f.path)));
        }
    }
    if let Some((n, _)) = images.iter().find(|(n, _)| !files.iter().any(|f| f.path == *n)) {
        return Err(no(E_BUNDLE_FILE, &[n], format!("{n} is in the bundle but not listed")));
    }
    let b = Bundle { fingerprint: sha256_hex(json), from, chains, token, candidates, drafts, files };
    for i in 0..b.drafts.len() {
        draft_of(&b, i, 0, &b.candidates.iter().map(|c| c.address.clone()).collect::<Vec<_>>())?;
    }
    series_of(&b)?;
    let used: Vec<String> = b.drafts.iter().flat_map(|d| crate::refs::read(d.get("description").and_then(Value::as_str).unwrap_or_default()).refs.images.into_iter().map(|i| i.sha256)).collect();
    if let Some(f) = b.files.iter().find(|f| !used.contains(&f.sha256)) {
        return Err(no(E_BUNDLE_FILE, &[&f.path], format!("{} is referred to by no product", f.path)));
    }
    Ok(b)
}

fn draft_cell(i: usize, cell: &str, detail: impl Into<String>) -> Refused {
    no(E_BUNDLE_DRAFT, &[&(i + 1).to_string(), cell], detail)
}

fn typed(d: &Value, i: usize) -> R<()> {
    for k in ["name", "description", "price", "t1", "t2", "deliveryNote"] {
        if d.get(k).and_then(Value::as_str).is_none() {
            return Err(draft_cell(i, k, format!("drafts[{i}].{k} is missing or not a string")));
        }
    }
    for k in ["t1h", "t1m", "t2h", "t2m", "seriesId", "stage", "stages"] {
        if d.get(k).is_some_and(|x| x.as_str().is_none()) {
            return Err(draft_cell(i, k, format!("drafts[{i}].{k} is not a string")));
        }
    }
    for k in ["goodsPrivate", "deliveryPrivate", "limitOrders"] {
        if d.get(k).is_some_and(|x| !matches!(x, Value::Bool(_))) {
            return Err(draft_cell(i, k, format!("drafts[{i}].{k} is not true or false")));
        }
    }
    if d.get("maxOrders").is_some_and(|x| x.as_int().is_none_or(|n| n == 0)) {
        return Err(draft_cell(i, "maxOrders", format!("drafts[{i}].maxOrders is not a whole number from 1")));
    }
    match d.get("openWindow") {
        None => {}
        Some(x) if x.as_int().is_some_and(|n| (1..=OPEN_WINDOW_MAX).contains(&n)) => {}
        Some(_) => return Err(draft_cell(i, "openWindow", format!("drafts[{i}].openWindow is not 1 to {OPEN_WINDOW_MAX} seconds"))),
    }
    let ladder_ok = d.get("ladder").and_then(Value::as_arr).is_some_and(|a| a.iter().all(|t| t.as_obj().is_some_and(|o| o.len() == 2) && t.get("name").and_then(Value::as_str).is_some() && t.get("pct").and_then(Value::as_str).is_some()));
    if !ladder_ok {
        return Err(draft_cell(i, "ladder", format!("drafts[{i}].ladder is not a list of name and pct")));
    }
    Ok(())
}

pub fn draft_of(b: &Bundle, i: usize, chain: u64, cands: &[String]) -> R<Draft> {
    let d = &b.drafts[i];
    let at = format!("drafts[{i}]");
    let o = d.as_obj().ok_or_else(|| member(&at))?;
    if let Some((k, _)) = o.iter().find(|(k, _)| !TAKEN.contains(&k.as_str())) {
        return Err(member(&format!("{at}.{k}")));
    }
    match d.get("buyerMayOpen") {
        None | Some(Value::Bool(false)) => {}
        Some(_) => return Err(member(&format!("{at}.buyerMayOpen"))),
    }
    typed(d, i)?;
    let mut members: Vec<(String, Value)> = o.iter().filter(|(k, _)| k != "buyerMayOpen" || d.get("buyerMayOpen").is_some()).cloned().collect();
    members.push(("v".into(), Value::Str(crate::draft::V_DRAFT.into())));
    members.push(("token".into(), Value::Str(b.token.clone())));
    members.push(("cands".into(), Value::Arr(cands.iter().map(|c| Value::Str(c.clone())).collect())));
    members.sort_by(|x, y| x.0.cmp(&y.0));
    let bytes = eravon_galeed::canon::canonical(&Value::Obj(members)).map_err(|t| draft_cell(i, "", format!("{at} cannot be written: {}", t.name())))?;
    let draft = Draft::open(&bytes, chain).ok_or_else(|| draft_cell(i, "", format!("{at} is not a readable draft")))?;
    let mut v = crate::verdict::Verdict::default();
    crate::verdict::presence(&draft, &mut v);
    if let Some(m) = v.missing.iter().find(|m| m.name == "E_GOODS_CR") {
        return Err(no(E_BUNDLE_CR, &[&(i + 1).to_string(), &m.cell], format!("{at}.{} holds a carriage return", m.cell)));
    }
    if let Some(m) = v.missing.iter().find(|m| m.cell != "token") {
        return Err(draft_cell(i, &m.cell, format!("{at}.{}: {}", m.cell, m.name)));
    }
    let refs = crate::refs::read(&draft.description).refs;
    if let Some(img) = refs.images.iter().find(|r| b.file(&r.sha256).is_none()) {
        return Err(no(E_BUNDLE_REFS, &[&draft.name], format!("{at} refers to image {} which is not in the bundle", img.sha256)));
    }
    Ok(draft)
}

fn series_of(b: &Bundle) -> R<()> {
    let staged: Vec<(usize, &Value)> = b.drafts.iter().enumerate().filter(|(_, d)| d.get("seriesId").and_then(Value::as_str).is_some_and(|s| !s.is_empty())).collect();
    if staged.is_empty() {
        return Ok(());
    }
    let id = |d: &Value| d.get("seriesId").and_then(Value::as_str).unwrap_or_default().to_string();
    let n = |d: &Value, k: &str| d.get(k).and_then(Value::as_str).and_then(|s| s.parse::<u64>().ok());
    let first = id(staged[0].1);
    if staged.len() != b.drafts.len() || staged.iter().any(|(_, d)| id(d) != first) {
        return Err(draft_cell(staged[0].0, "seriesId", "a bundle holds one series or none, and every draft of a series names it"));
    }
    if b.candidates.len() != 1 {
        return Err(member("candidates"));
    }
    let total = n(staged[0].1, "stages").filter(|t| *t as usize == staged.len()).ok_or_else(|| draft_cell(staged[0].0, "stages", "stages is not the number of drafts in the series"))?;
    let mut seen: Vec<u64> = Vec::new();
    for (i, d) in &staged {
        let s = n(d, "stage").filter(|s| (1..=total).contains(s) && !seen.contains(s)).ok_or_else(|| draft_cell(*i, "stage", "stages run from 1 without a gap or a repeat"))?;
        if n(d, "stages") != Some(total) {
            return Err(draft_cell(*i, "stages", "every installment names the same number of stages"));
        }
        if s > 1 && d.get("buyerMayOpen").is_some() {
            return Err(member(&format!("drafts[{i}].buyerMayOpen")));
        }
        seen.push(s);
    }
    Ok(())
}

pub fn stage_of(d: &Value) -> u64 {
    d.get("stage").and_then(Value::as_str).and_then(|s| s.parse().ok()).unwrap_or(0)
}

#[cfg(test)]
pub mod make {
    pub fn zip(entries: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::new();
        let mut central: Vec<u8> = Vec::new();
        for (name, plain) in entries {
            let packed = if deflate { miniz_oxide::deflate::compress_to_vec(plain, 6) } else { plain.to_vec() };
            let method: u16 = if deflate { 8 } else { 0 };
            let crc = crc32fast::hash(plain);
            let at = out.len() as u32;
            let head = |sig: u32, central: bool| {
                let mut h: Vec<u8> = Vec::new();
                h.extend(sig.to_le_bytes());
                if central {
                    h.extend(0x0314u16.to_le_bytes());
                }
                h.extend(20u16.to_le_bytes());
                h.extend(0u16.to_le_bytes());
                h.extend(method.to_le_bytes());
                h.extend([0u8; 4]);
                h.extend(crc.to_le_bytes());
                h.extend((packed.len() as u32).to_le_bytes());
                h.extend((plain.len() as u32).to_le_bytes());
                h.extend((name.len() as u16).to_le_bytes());
                h.extend(0u16.to_le_bytes());
                if central {
                    h.extend(0u16.to_le_bytes());
                    h.extend(0u16.to_le_bytes());
                    h.extend(0u16.to_le_bytes());
                    h.extend((0o100_644u32 << 16).to_le_bytes());
                    h.extend(at.to_le_bytes());
                }
                h.extend(name.as_bytes());
                h
            };
            out.extend(head(0x0403_4b50, false));
            out.extend(&packed);
            central.extend(head(0x0201_4b50, true));
        }
        let cd_at = out.len() as u32;
        out.extend(&central);
        out.extend(0x0605_4b50u32.to_le_bytes());
        out.extend([0u8; 4]);
        out.extend((entries.len() as u16).to_le_bytes());
        out.extend((entries.len() as u16).to_le_bytes());
        out.extend((central.len() as u32).to_le_bytes());
        out.extend(cd_at.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JUDGE: &str = "0x00000000000000000000000000000000000000d1";
    const GUILD: &str = "0x00000000000000000000000000000000000000a9";

    fn png() -> Vec<u8> {
        let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        v.extend(b"rest of a small image");
        v
    }

    fn draft(name: &str, extra: &str, image: Option<&str>) -> String {
        let desc = match image {
            Some(h) => format!("好东西\\n\\n```eravon.goods-refs/1\\nimage {h} a.png\\n```"),
            None => "好东西".into(),
        };
        format!(r#"{{"deliveryNote":"","description":"{desc}","ladder":[{{"name":"驳回","pct":"0"}},{{"name":"全额退款","pct":"100"}}],"name":"{name}","price":"12.5","t1":"3","t2":"2"{extra}}}"#)
    }

    fn bundle(drafts: &[String], files: &str, cands: &str) -> String {
        format!(r#"{{"candidates":{cands},"chains":[10,8453],"drafts":[{}],"files":{files},"from":{{"name":"圣山市场","url":"https://shop.example"}},"token":"USDC","v":"eravon.goods.bundle/1"}}"#, drafts.join(","))
    }

    fn canon(json: &str) -> Vec<u8> {
        eravon_galeed::canon::canonical(&eravon_galeed::canon::read_open(json.as_bytes()).expect("json")).expect("canonical")
    }

    fn whole(drafts: &[String], with_image: bool, cands: &str) -> Vec<u8> {
        let img = png();
        let files = if with_image { format!(r#"[{{"bytes":{},"path":"images/a.png","sha256":"{}"}}]"#, img.len(), sha256_hex(&img)) } else { "[]".into() };
        let json = canon(&bundle(drafts, &files, cands));
        let mut e: Vec<(&str, &[u8])> = vec![("bundle.json", &json)];
        if with_image {
            e.push(("images/a.png", &img));
        }
        make::zip(&e, true)
    }

    fn cands() -> String {
        format!(r#"[{{"address":"{JUDGE}","kind":"judge","label":"北山判官"}},{{"address":"{GUILD}","kind":"guild","label":"北山行会"}}]"#)
    }

    #[test]
    fn a_bundle_reads_back_its_drafts_candidates_and_images() {
        let img = sha256_hex(&png());
        let b = open(&whole(&[draft("书", "", Some(&img)), draft("课", r#","openWindow":3600"#, None)], true, &cands())).expect("a good bundle opens");
        assert_eq!((b.chains.clone(), b.drafts.len(), b.candidates.len(), b.files.len()), (vec![10, 8453], 2, 2, 1));
        let d = draft_of(&b, 1, 10, &[JUDGE.to_string()]).expect("the second draft reads");
        assert_eq!((d.name.as_str(), d.open_window, d.buyer_may_open), ("课", Some(3600), None));
        assert_eq!(b.candidates[1].pointer(10), format!("galeed:guild:10:{GUILD}"));
        assert_eq!(b.fingerprint.len(), 64);
        assert!(open(&whole(&[draft("书", "", Some(&img))], true, &cands())).is_ok_and(|x| x.fingerprint != b.fingerprint));
    }

    #[test]
    fn each_refusal_has_its_name() {
        let img = sha256_hex(&png());
        let named = |b: Vec<u8>| open(&b).map(|_| "").unwrap_or_else(|r| r.name);
        let ok = |d: &str| draft("书", d, None);
        assert_eq!(named(b"not a zip at all, just some words".to_vec()), E_BUNDLE_SHAPE, "victim: a seller handed a broken file who is told nothing");
        assert_eq!(named(whole(&[ok(r#","stray":"x""#)], false, &cands())), E_BUNDLE_MEMBER);
        assert_eq!(named(whole(&[ok("")], false, &format!(r#"[{{"address":"{JUDGE}","kind":"judge","label":" "}}]"#))), E_BUNDLE_MEMBER, "victim: a seller whose candidate table gains a judge with no name to tell it by");
        assert_eq!(named(whole(&[ok(r#","autoOpen":true"#)], false, &cands())), E_BUNDLE_MEMBER);
        assert_eq!(named(whole(&[ok(r#","buyerMayOpen":true"#)], false, &cands())), E_BUNDLE_MEMBER, "victim: a seller whose deposit any buyer could pull because a website switched this on");
        assert_eq!(named(whole(&[ok(r#","openWindow":259201"#)], false, &cands())), E_BUNDLE_DRAFT);
        assert_eq!(named(whole(&[draft("书", "", Some(&img))], false, &cands())), E_BUNDLE_REFS);
        assert_eq!(named(whole(&[ok("")], true, &cands())), E_BUNDLE_FILE, "an image no product refers to");
        let cr = r#"{"deliveryNote":"","description":"a\r\nb","ladder":[{"name":"驳回","pct":"0"},{"name":"全额退款","pct":"100"}],"name":"书","price":"12.5","t1":"3","t2":"2"}"#.to_string();
        assert_eq!(open(&whole(&[cr], false, &cands())).map_err(|r| (r.name, r.args)), Err((E_BUNDLE_CR, vec!["1".to_string(), "description".to_string()])), "victim: a seller whose imported description cannot be published");
        let wrong = canon(&bundle(&[ok("")], r#"[{"bytes":3,"path":"images/a.png","sha256":"00"}]"#, &cands()));
        assert_eq!(named(make::zip(&[("bundle.json", &wrong), ("images/a.png", &png())], false)), E_BUNDLE_FILE);
        let not_image = b"just text".to_vec();
        let listed = canon(&bundle(&[draft("书", "", Some(&sha256_hex(&not_image)))], &format!(r#"[{{"bytes":{},"path":"images/a.png","sha256":"{}"}}]"#, not_image.len(), sha256_hex(&not_image)), &cands()));
        assert_eq!(named(make::zip(&[("bundle.json", &listed), ("images/a.png", &not_image)], false)), E_BUNDLE_IMAGE);
        let json = canon(&bundle(&[ok("")], "[]", &cands()));
        assert_eq!(named(make::zip(&[("bundle.json", &json), ("../a.png", &png())], false)), E_BUNDLE_SHAPE, "a path that climbs out");
        assert_eq!(named(make::zip(&[("bundle.json", &json), ("bundle.json", &json)], false)), E_BUNDLE_SHAPE, "a name twice");
        let mut encrypted = make::zip(&[("bundle.json", &json)], false);
        let cd = encrypted.len() - 22 - 46 - "bundle.json".len();
        encrypted[6] |= 1;
        encrypted[cd + 8] |= 1;
        assert_eq!(named(encrypted), E_BUNDLE_SHAPE, "an encrypted entry");
        let big = vec![0u8; BUNDLE_MAX as usize + 1];
        assert_eq!(named(big), E_BUNDLE_TOO_LARGE);
    }

    #[test]
    fn a_series_is_one_id_with_stages_in_a_row_and_one_candidate() {
        let one = format!(r#"[{{"address":"{JUDGE}","kind":"judge","label":"北山判官"}}]"#);
        let s = |stage: &str| draft("期", &format!(r#","seriesId":"x","stage":"{stage}","stages":"3""#), None);
        assert!(open(&whole(&[s("1"), s("2"), s("3")], false, &one)).is_ok());
        assert_eq!(open(&whole(&[s("1"), s("3"), s("3")], false, &one)).map(|_| "").unwrap_or_else(|r| r.name), E_BUNDLE_DRAFT);
        assert_eq!(open(&whole(&[s("1"), s("2"), s("3")], false, &cands())).map(|_| "").unwrap_or_else(|r| r.name), E_BUNDLE_MEMBER, "a series signs one candidate per installment");
    }
}
