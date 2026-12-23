use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use eravon_store::record::Record;

pub const PART_MOST: usize = 256 << 10;
pub const BYTES_MOST: usize = 64 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stands {
    len: u64,
    at: std::time::SystemTime,
    node: u64,
}

#[derive(Clone, Debug)]
pub enum What {
    Record(Record),
    Part(Vec<u8>),
}

impl What {
    fn size(&self) -> usize {
        match self {
            What::Record(r) => 128 + r.fields.iter().map(|(k, v)| 48 + k.len() + v.len()).sum::<usize>() + r.parts.iter().map(|(n, _)| 32 + n.len()).sum::<usize>(),
            What::Part(b) => 64 + b.len(),
        }
    }
}

struct One {
    folder: Stands,
    path: PathBuf,
    file: Stands,
    what: What,
}

#[derive(Default)]
struct Held {
    by: BTreeMap<PathBuf, BTreeMap<String, One>>,
    bytes: usize,
}

static HELD: Mutex<Held> = Mutex::new(Held { by: BTreeMap::new(), bytes: 0 });

fn held() -> std::sync::MutexGuard<'static, Held> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn of(p: &Path) -> Option<Stands> {
    let m = std::fs::metadata(p).ok()?;
    #[cfg(unix)]
    let node = std::os::unix::fs::MetadataExt::ino(&m);
    #[cfg(not(unix))]
    let node = 0;
    Some(Stands { len: if m.is_dir() { 0 } else { m.len() }, at: m.modified().ok()?, node })
}

pub fn take(dir: &Path, name: &str) -> Option<(PathBuf, What)> {
    if crate::keybox::local_key().is_err() {
        let_go();
        return None;
    }
    let (folder, path, file) = held().by.get(dir).and_then(|m| m.get(name)).map(|o| (o.folder, o.path.clone(), o.file))?;
    crate::reads::touch();
    if of(dir) != Some(folder) || of(&path) != Some(file) {
        return None;
    }
    held().by.get(dir).and_then(|m| m.get(name)).filter(|o| o.file == file).map(|o| (path, o.what.clone()))
}

pub fn keep(dir: &Path, name: &str, folder: Option<Stands>, path: &Path, file: Option<Stands>, what: What) {
    let (Some(folder), Some(file)) = (folder, file) else { return };
    if of(dir) != Some(folder) || of(path) != Some(file) {
        return;
    }
    let size = what.size();
    let mut h = held();
    if crate::keybox::local_key().is_err() {
        return;
    }
    if let Some(was) = h.by.get_mut(dir).and_then(|m| m.remove(name)) {
        h.bytes = h.bytes.saturating_sub(was.what.size());
    }
    if h.bytes + size > BYTES_MOST {
        return;
    }
    h.bytes += size;
    h.by.entry(dir.to_path_buf()).or_default().insert(name.to_string(), One { folder, path: path.to_path_buf(), file, what });
}

pub fn forget(dir: &Path) {
    let mut h = held();
    if let Some(m) = h.by.remove(dir) {
        h.bytes = h.bytes.saturating_sub(m.values().map(|o| o.what.size()).sum());
    }
}

pub fn let_go() {
    let mut h = held();
    h.by.clear();
    h.bytes = 0;
    drop(h);
    *register_held() = None;
    *worked_held() = Worked::default();
    *face_held() = None;
}

type Face = Option<(PathBuf, [Option<Stands>; 2], std::sync::Arc<crate::machine::Machine>)>;

fn face_held() -> std::sync::MutexGuard<'static, Face> {
    static HELD: Mutex<Face> = Mutex::new(None);
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn face() -> Result<std::sync::Arc<crate::machine::Machine>, crate::fault::Fault> {
    let at = crate::machine::sealed_path()?;
    let now = || [of(&at), crate::machine::path().ok().as_deref().and_then(of)];
    let stands = now();
    if let (true, Some((path, was, m))) = (crate::keybox::local_key().is_ok(), face_held().as_ref()) {
        if *path == at && *was == stands {
            return Ok(m.clone());
        }
    }
    let m = std::sync::Arc::new(crate::machine::read_face()?);
    let mut held = face_held();
    *held = (m.held() && now() == stands && crate::keybox::local_key().is_ok()).then(|| (at.clone(), stands, m.clone()));
    Ok(m)
}

type Any = std::sync::Arc<dyn std::any::Any + Send + Sync>;

#[derive(Default)]
struct Worked {
    by: BTreeMap<(&'static str, [u8; 32]), Any>,
    bytes: usize,
}

fn worked_held() -> std::sync::MutexGuard<'static, Worked> {
    static HELD: Mutex<Worked> = Mutex::new(Worked { by: BTreeMap::new(), bytes: 0 });
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn worked<T: Send + Sync + 'static>(what: &'static str, bytes: &[u8], make: impl FnOnce() -> T) -> std::sync::Arc<T> {
    let key = (what, eravon::cryptox::sha256(bytes));
    if let Some(Ok(got)) = worked_held().by.get(&key).cloned().map(|x| x.downcast::<T>()) {
        return got;
    }
    let made = std::sync::Arc::new(make());
    let mut h = worked_held();
    if crate::keybox::local_key().is_err() || bytes.len() > PART_MOST {
        return made;
    }
    if h.bytes + bytes.len() > BYTES_MOST / 4 {
        *h = Worked::default();
    }
    h.bytes += bytes.len();
    h.by.insert(key, made.clone());
    made
}

const ALONE: &str = "";

pub fn take_file(path: &Path) -> Option<Vec<u8>> {
    match take(path, ALONE) {
        Some((_, What::Part(b))) => Some(b),
        _ => None,
    }
}

pub fn keep_file(path: &Path, stands: Option<Stands>, bytes: &[u8]) {
    if bytes.len() <= PART_MOST {
        keep(path, ALONE, stands, path, stands, What::Part(bytes.to_vec()));
    }
}

type Register = Option<(PathBuf, Stands, std::sync::Arc<crate::identity::Registry>)>;

fn register_held() -> std::sync::MutexGuard<'static, Register> {
    static HELD: Mutex<Register> = Mutex::new(None);
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn register() -> Result<std::sync::Arc<crate::identity::Registry>, crate::fault::Fault> {
    let path = crate::register::path()?;
    let stands = of(&path);
    let open = crate::keybox::local_key().is_ok();
    if let (true, Some(now), Some((at, was, reg))) = (open, stands, register_held().as_ref()) {
        if *at == path && *was == now {
            crate::reads::touch();
            crate::trace::mark(crate::feature::Feature::H3);
            return Ok(reg.clone());
        }
    }
    let reg = std::sync::Arc::new(crate::register::read()?.unwrap_or_default());
    let mut held = register_held();
    *held = stands.filter(|s| of(&path) == Some(*s) && crate::keybox::local_key().is_ok()).map(|s| (path, s, reg.clone()));
    Ok(reg)
}
