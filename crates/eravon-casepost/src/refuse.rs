#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub name: &'static str,
    pub detail: String,
}

impl Refusal {
    pub fn new(name: &'static str, detail: impl Into<String>) -> Refusal {
        Refusal { name, detail: detail.into() }
    }

    pub fn said(&self) -> String {
        format!("{}: {}", self.name, self.detail)
    }
}

pub type R<T> = Result<T, Refusal>;

pub const KEY: &str = "E_MSG_KEY";
pub const TOO_LONG: &str = "E_MSG_TOO_LONG";
pub const TOO_LARGE: &str = "E_MSG_TOO_LARGE";
pub const FILES_TOO_LARGE: &str = "E_MSG_FILES_TOO_LARGE";
pub const FILES_MEDIA: &str = "E_MSG_FILES_MEDIA";
pub const FILES_REFUSED: &str = "E_MSG_FILES_REFUSED";
pub const FILES_DOWN: &str = "E_MSG_FILES_DOWN";
pub const FILE_GONE: &str = "E_MSG_FILE_GONE";
pub const FILE_HASH: &str = "E_MSG_FILE_HASH";
pub const FILE_NAME: &str = "E_MSG_FILE_NAME";
pub const PARTIES_SHORT: &str = "E_MSG_PARTIES_SHORT";
pub const LINE_ALONE: &str = "E_MSG_LINE_ALONE";
pub const NOT_MEMBER: &str = "E_MSG_NOT_MEMBER";
pub const RELAY_DOWN: &str = "E_MSG_RELAY_DOWN";
pub const RELAY_REFUSED: &str = "E_MSG_RELAY_REFUSED";
pub const AUTH_REFUSED: &str = "E_MSG_AUTH_REFUSED";
pub const SHAPE: &str = "E_MSG_SHAPE";
pub const URL: &str = "E_MSG_STATION_URL";
pub const CONFLICT: &str = "E_MSG_CONFLICT";
pub const TRANSCRIPT: &str = "E_MSG_TRANSCRIPT";
pub const TRANSCRIPT_SIGNED: &str = "E_MSG_TRANSCRIPT_SIGNED";
pub const TRANSCRIPT_CHANGED: &str = "E_MSG_TRANSCRIPT_CHANGED";
pub const TRANSCRIPT_MEMBER: &str = "E_MSG_TRANSCRIPT_MEMBER";
pub const ENTROPY: &str = "E_MSG_ENTROPY";

pub const NAMES: [&str; 24] = [
    KEY,
    TOO_LONG,
    TOO_LARGE,
    FILES_TOO_LARGE,
    FILES_MEDIA,
    FILES_REFUSED,
    FILES_DOWN,
    FILE_GONE,
    FILE_HASH,
    FILE_NAME,
    PARTIES_SHORT,
    LINE_ALONE,
    NOT_MEMBER,
    RELAY_DOWN,
    RELAY_REFUSED,
    AUTH_REFUSED,
    SHAPE,
    URL,
    CONFLICT,
    TRANSCRIPT,
    TRANSCRIPT_SIGNED,
    TRANSCRIPT_CHANGED,
    TRANSCRIPT_MEMBER,
    ENTROPY,
];

pub fn random(buf: &mut [u8]) -> R<()> {
    eravon_os::fill_random(buf).map_err(|e| Refusal::new(ENTROPY, e.to_string()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_name_is_listed_once_and_shaped_like_a_refusal() {
        let mut v = super::NAMES.to_vec();
        v.sort_unstable();
        v.dedup();
        assert_eq!(v.len(), super::NAMES.len(), "a name listed twice");
        assert!(super::NAMES.iter().all(|n| n.starts_with("E_MSG_") && n.bytes().all(|b| b.is_ascii_uppercase() || b == b'_')));
    }
}
