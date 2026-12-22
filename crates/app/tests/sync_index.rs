mod common;

use common::{node, Home, Node, Scene, PIN};

fn on(chain: u64) -> Scene {
    Scene { logs: Some("[]".into()), chain: Some(chain), call: Some("0".repeat(64)), head: common::ok("\"0x2000000\""), ..Scene::default() }
}

fn logs(n: &Node) -> usize {
    n.asked("eth_getLogs")
}

fn addressless(n: &Node) -> usize {
    n.questions.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(m, q)| m == "eth_getLogs" && !q.contains("\"address\"")).count()
}

fn home(tag: &str) -> (Home, Node, Node) {
    let h = Home::new(tag);
    let (a, idx) = (node(), node());
    a.set(on(1));
    idx.set(on(1));
    let set = h.run(&["buyer-settings-endpoints", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--chain", "1", "--nodes", &a.url], |_| {});
    assert_eq!(set.code, 0, "{} {}", set.text, set.err);
    let added = h.run(&["buyer-settings-log-index-add", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--chain", "1", "--url", &idx.url], |_| {});
    assert!(added.code == 0 && added.text.contains("\"added\":true"), "{} {}", added.text, added.err);
    (h, a, idx)
}

fn froms(n: &Node) -> Vec<u64> {
    n.questions.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(m, _)| m == "eth_getLogs").filter_map(|(_, q)| q.split("\"fromBlock\":\"0x").nth(1).and_then(|x| x.split('"').next()).and_then(|h| u64::from_str_radix(h, 16).ok())).collect()
}

fn notes(h: &Home) -> common::Ran {
    h.run(&["buyer-note-list", "--data", h.data_s(), "--writer", "t", "--now", "1758412900", "--passcode", PIN], |_| {})
}

#[test]
fn the_read_behind_notes_asks_the_log_index_first_and_reads_on_from_what_it_kept() {
    let (h, a, idx) = home("sync-index");
    let r = notes(&h);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert!(logs(&idx) >= 1, "victim: a seller whose notes take minutes because every log question went to the public nodes past the log index: index {} · public {}", logs(&idx), logs(&a));
    assert_eq!((logs(&a), addressless(&a)), (0, 0), "the public node is asked no logs, and none without an address");
    let first = froms(&idx);
    let r = notes(&h);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    let again: Vec<u64> = froms(&idx).into_iter().skip(first.len()).collect();
    let floor = first.iter().copied().min().unwrap_or(0);
    assert!(!again.is_empty() && again.iter().all(|f| *f > floor), "victim: a read that scans from the registry's first block every time, as its kept reads were never used: first {first:?} · again {again:?}");
}
