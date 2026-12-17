use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/contract_errors.rs"));

pub const CALL_FAILED: &str = "CallFailed";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub selector: [u8; 4],
    pub name: &'static str,
    pub sig: &'static str,
}

fn table() -> &'static [Error] {
    static T: OnceLock<Vec<Error>> = OnceLock::new();
    T.get_or_init(|| {
        let mut v: Vec<Error> = Vec::new();
        for (_, name, sig) in ERRORS {
            let h = eravon::cryptox::keccak256(sig.as_bytes());
            let e = Error { selector: [h[0], h[1], h[2], h[3]], name, sig };
            if !v.contains(&e) {
                v.push(e);
            }
        }
        v
    })
}

pub fn all() -> &'static [Error] {
    table()
}

pub fn names() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = table().iter().map(|e| e.name).collect();
    v.sort_unstable();
    v.dedup();
    v
}

pub fn name_of(selector: &[u8; 4]) -> Option<&'static str> {
    let mut hit = table().iter().filter(|e| &e.selector == selector).map(|e| e.name);
    let first = hit.next()?;
    hit.all(|n| n == first).then_some(first)
}

pub fn sig_of(selector: &[u8; 4]) -> Option<&'static str> {
    name_of(selector).and_then(|n| table().iter().find(|e| e.name == n && &e.selector == selector)).map(|e| e.sig)
}

pub fn known(name: &str) -> Option<&'static str> {
    table().iter().find(|e| e.name == name).map(|e| e.name)
}

pub fn selector_of(name: &str) -> Option<[u8; 4]> {
    table().iter().find(|e| e.name == name).map(|e| e.selector)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_reads_every_error_the_sources_declare_and_each_selector_names_one_error() {
        let groups: Vec<&str> = DECLARED.iter().map(|(g, _)| *g).collect();
        for want in ["eravon:Eravon", "eravon:EravonPanelBook", "galeed:GaleedRouter", "chelek:Chelek", "chelek:ChelekLedger", "chelek:ChelekWallet", "past:Eravon"] {
            assert!(groups.contains(&want), "victim: a user whose refusal from {want} goes unnamed: {groups:?}");
        }
        for (group, n) in DECLARED {
            let listed = ERRORS.iter().filter(|(g, _, _)| g == group).count();
            assert_eq!(listed, *n, "{group}: every declared error is in the table once");
        }
        for e in all() {
            assert_eq!(name_of(&e.selector), Some(e.name), "{}: two errors of one selector would name neither", e.sig);
        }
        let window = eravon::cryptox::keccak256(b"WindowClosed()");
        assert_eq!(name_of(&[window[0], window[1], window[2], window[3]]), Some("WindowClosed"));
        assert_eq!([window[0], window[1], window[2], window[3]], [0x2f, 0x23, 0xcf, 0xcd], "the selector the judge saw on Sepolia");
        for shared in ["TransferFailed", "NotCurrent", "Reentered", "WrongAddress"] {
            assert!(known(shared).is_some(), "{shared}");
        }
        for past in ["BadPasskey", "PanelExpired"] {
            assert!(known(past).is_some(), "victim: a party on a case of the past generation: {past}");
        }
        assert_eq!(name_of(&[0, 0, 0, 0]), None);
    }
}
