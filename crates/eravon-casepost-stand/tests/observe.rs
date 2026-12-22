#[path = "../src/stand/mod.rs"]
#[allow(dead_code)]
mod stand;

use eravon_casepost::observe::{self, Role, Seen};
use std::sync::{Arc, Mutex};

const NOW: u64 = 1_765_000_000;

#[test]
fn each_request_to_a_station_is_told_once_and_nothing_is_told_with_no_watcher() {
    let st = stand::start(&stand::Knobs { auth_wraps: true, ..stand::Knobs::default() }).expect("the local stand listens");
    let seen: Arc<Mutex<Vec<Seen>>> = Arc::default();
    let s2 = seen.clone();
    observe::set(Some(Arc::new(move |x: &Seen| s2.lock().expect("the list").push(x.clone()))));
    let sk = [0x91u8; 32];
    let me = eravon_casepost::book::Me::of(&stand::keys::Raw(sk), "").expect("a key");
    let mut s = eravon_casepost::book::Session::directory(&[st.relay.clone()], NOW);
    for e in eravon_casepost::book::statements(&stand::keys::Raw(sk), "", &me, true, &[st.relay.clone()], &[st.files.clone()], NOW).expect("the statements") {
        let _ = s.publish_all(&e, Some(&me.comm));
    }
    let _ = s.find(&me.address);
    s.close();
    let mut live = eravon_casepost::relay::Live::open(&st.relay, eravon_casepost::post::live_filter(&[me.comm], NOW), vec![me.comm], NOW).expect("a live line");
    let _ = live.take(std::time::Duration::from_secs(3));
    live.close();
    let url = eravon_casepost::blossom::upload(&st.files, &me.comm, b"sealed bytes", NOW).expect("an upload");
    let _ = eravon_casepost::blossom::fetch(&url, 12, None);
    let _ = eravon_casepost::blossom::probe(&st.files, &me.comm, NOW);
    let got = seen.lock().expect("the list").clone();
    let acts = |a: &str| got.iter().filter(|x| x.act == a).collect::<Vec<_>>();
    for a in observe::ACTS {
        assert!(!acts(a).is_empty(), "victim: one reading the station log for a {a} that the component never told: {got:?}");
    }
    assert!(acts(observe::UPLOAD).iter().chain(acts(observe::FETCH).iter()).chain(acts(observe::PROBE).iter()).all(|x| x.role == Role::Files));
    assert!(acts(observe::QUERY).iter().all(|x| x.role == Role::Directory), "a directory query is told as the directory's: {got:?}");
    assert!(acts(observe::SUBSCRIBE).iter().all(|x| x.role == Role::Inbox));
    assert_eq!(acts(observe::UPLOAD).len(), 1, "one upload is told once");
    assert!(got.iter().all(|x| x.started_ms > 0 && x.url.starts_with("ws://") || x.url.starts_with("http://")));
    observe::set(None);
    let before = seen.lock().expect("the list").len();
    let _ = eravon_casepost::blossom::probe(&st.files, &me.comm, NOW);
    assert_eq!(seen.lock().expect("the list").len(), before, "with no watcher set the component tells nothing");
}
