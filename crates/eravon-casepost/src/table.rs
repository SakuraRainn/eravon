use std::sync::RwLock;

pub const DIRECTORY: [&str; 4] = ["wss://nos.lol", "wss://relay.damus.io", "wss://relay.primal.net", "wss://nostr.mom"];
pub const INBOX: [&str; 3] = ["wss://nos.lol", "wss://relay.damus.io", "wss://relay.primal.net"];
pub const FILES: [&str; 2] = ["https://nostr.download", "https://files.sovbit.host"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stations {
    pub directory: Vec<String>,
    pub inbox: Vec<String>,
    pub files: Vec<String>,
}

static OVERRIDE: RwLock<Option<Stations>> = RwLock::new(None);

pub fn set_stations(s: Option<Stations>) {
    if let Ok(mut g) = OVERRIDE.write() {
        *g = s;
    }
}

pub fn stations() -> Stations {
    if let Some(s) = OVERRIDE.read().ok().and_then(|g| g.clone()) {
        return s;
    }
    let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
    Stations { directory: own(&DIRECTORY), inbox: own(&INBOX), files: own(&FILES) }
}

pub fn read_override(text: &str) -> Option<Stations> {
    let mut s = Stations { directory: Vec::new(), inbox: Vec::new(), files: Vec::new() };
    for part in text.split(';') {
        let (k, v) = part.split_once('=')?;
        let list: Vec<String> = v.split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect();
        match k.trim() {
            "directory" => s.directory = list,
            "inbox" => s.inbox = list,
            "files" => s.files = list,
            _ => return None,
        }
    }
    (!s.directory.is_empty()).then_some(s)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_listed_station_is_a_usable_address() {
        for r in super::DIRECTORY.iter().chain(super::INBOX.iter()) {
            assert!(crate::file::relay_url(r).is_ok(), "{r}");
        }
        for f in super::FILES {
            assert!(crate::file::files_url(f).is_ok(), "{f}");
        }
        let s = super::read_override("directory=ws://127.0.0.1:1;inbox=ws://127.0.0.1:1;files=http://127.0.0.1:2").unwrap();
        assert_eq!(s.files, vec!["http://127.0.0.1:2"]);
        assert_eq!(super::read_override("x=1"), None);
    }
}
