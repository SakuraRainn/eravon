#[path = "../src/stand/mod.rs"]
#[allow(dead_code)]
mod stand;
#[path = "../src/tls.rs"]
mod tls;

use eravon_casepost::book::{self, Me};
use eravon_casepost::{blossom, event, hexs, moving};

const NOW: u64 = 1_765_000_000;
const ME: [u8; 32] = [0x52; 32];
const BIG: usize = 16 << 20;

fn trusted() {
    static ROOT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    assert!(*ROOT.get_or_init(|| eravon_net::drive_trust_root(stand::ROOT_DER)), "the stand's root is added before any handshake");
}

fn watched<T: Send>(key: &str, work: impl FnOnce() -> T + Send) -> (T, Vec<u8>, Option<moving::Moved>) {
    let mut seen: Vec<u8> = Vec::new();
    let mut said: Vec<moving::Moved> = Vec::new();
    let out = std::thread::scope(|s| {
        let h = s.spawn(|| {
            let _u = moving::under(key.to_string());
            work()
        });
        while !h.is_finished() {
            if let Some(m) = moving::of(key) {
                if said.last() != Some(&m) {
                    said.push(m);
                    println!("{key} done {} total {} share {}", m.done, m.total.map_or("-".to_string(), |t| t.to_string()), m.percent().map_or("-".to_string(), |n| format!("{n}%")));
                }
                if let Some(n) = m.percent().filter(|n| seen.last() != Some(n)) {
                    seen.push(n);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        h.join().expect("the move ends")
    });
    assert_eq!(moving::of(key), None, "once the move ends the card leaves the share for its done state");
    (out, seen, said.last().copied())
}

fn climbs(seen: &[u8], what: &str) {
    assert!(seen.windows(2).all(|w| w[0] <= w[1]), "{what}: the share only climbs: {seen:?}");
    assert!(seen.iter().any(|n| (1..100).contains(n)), "victim: one moving a large file on a slow line who sees only a moving bar, not how far it is: {what}: {seen:?}");
    assert!(seen.iter().all(|n| *n < 100), "victim: one sending through a proxy who stares at 100% and thinks it is stuck: {what}: {seen:?}");
}

#[test]
fn a_file_sent_and_fetched_on_a_slow_https_server_shows_its_share_climb_with_the_bytes_and_turn_once_every_byte_is_through() {
    trusted();
    let me = Me::of(&stand::keys::Raw(ME), "").unwrap();
    let pk = hexs::lower(&event::xonly(&me.comm).unwrap());
    let st = stand::start(&stand::Knobs { tls: tls::on().expect("the stand's https config"), pace_ms: 2, get_keys: vec![pk], ..Default::default() }).expect("the local stand listens");
    assert!(st.files.starts_with("https://localhost:"), "{}", st.files);
    let data: Vec<u8> = (0..BIG).map(|i| (i * 31 % 251) as u8).collect();
    let ((blob, key), up, up_last) = watched("outgoing-1", || book::put_file("大文件.bin", &data, &[st.files.clone()], &me.comm, NOW).expect("the file goes up"));
    climbs(&up, "sent");
    let last = up_last.expect("bytes were reported on the way up");
    assert_eq!((Some(last.done), last.percent()), (last.total, None), "every byte out and the server not yet answered reads as no share, so the card turns its arc");
    assert!(blossom::fetch(&blob.urls[0], blob.bytes, None).is_err(), "the server refuses the unsigned fetch, so the one below is the signed second try");
    let (plain, down, down_last) = watched("f1", || book::get_file(&blob, &key, &[], &me.comm, NOW).expect("the signed fetch after 401 comes back whole"));
    climbs(&down, "fetched");
    assert!(down_last.is_some(), "bytes were reported on the way down");
    assert_eq!(plain, data, "both hash checks still hold: the bytes are the ones sent");
}
