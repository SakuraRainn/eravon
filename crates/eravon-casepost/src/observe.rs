use std::sync::{Arc, RwLock};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Inbox,
    Directory,
    Files,
}

impl Role {
    pub fn word(self) -> &'static str {
        match self {
            Role::Inbox => "inbox",
            Role::Directory => "directory",
            Role::Files => "files",
        }
    }
}

pub const OPEN: &str = "open";
pub const AUTH: &str = "auth";
pub const PUBLISH: &str = "publish";
pub const QUERY: &str = "query";
pub const SUBSCRIBE: &str = "subscribe";
pub const UPLOAD: &str = "upload";
pub const FETCH: &str = "fetch";
pub const PROBE: &str = "probe";

pub const ACTS: [&str; 8] = [OPEN, AUTH, PUBLISH, QUERY, SUBSCRIBE, UPLOAD, FETCH, PROBE];

pub const ANSWERED: &str = "answered";
pub const REFUSED: &str = "refused";
pub const DOWN: &str = "down";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub url: String,
    pub role: Role,
    pub act: &'static str,
    pub started_ms: u64,
    pub took_ms: u64,
    pub outcome: &'static str,
    pub refusal: Option<&'static str>,
}

type Watcher = Arc<dyn Fn(&Seen) + Send + Sync>;

static WATCHER: RwLock<Option<Watcher>> = RwLock::new(None);

pub fn set(w: Option<Watcher>) {
    if let Ok(mut g) = WATCHER.write() {
        *g = w;
    }
}

pub fn on() -> bool {
    WATCHER.read().is_ok_and(|g| g.is_some())
}

pub struct Asked {
    url: String,
    role: Role,
    act: &'static str,
    started_ms: u64,
    at: Instant,
}

pub fn ask(url: &str, role: Role, act: &'static str) -> Option<Asked> {
    on().then(|| Asked { url: url.to_string(), role, act, started_ms: wall_ms(), at: Instant::now() })
}

pub fn done<T>(a: Option<Asked>, r: &Result<T, crate::Refusal>) {
    let Some(a) = a else { return };
    let (outcome, refusal) = match r {
        Ok(_) => (ANSWERED, None),
        Err(e) if e.name == crate::refuse::RELAY_DOWN || e.name == crate::refuse::FILES_DOWN => (DOWN, Some(e.name)),
        Err(e) => (REFUSED, Some(e.name)),
    };
    said(a, outcome, refusal);
}

pub fn said(a: Asked, outcome: &'static str, refusal: Option<&'static str>) {
    let seen = Seen { url: a.url, role: a.role, act: a.act, started_ms: a.started_ms, took_ms: a.at.elapsed().as_millis() as u64, outcome, refusal };
    let w = WATCHER.read().ok().and_then(|g| g.clone());
    if let Some(w) = w {
        w(&seen);
    }
}

pub fn wall_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}
