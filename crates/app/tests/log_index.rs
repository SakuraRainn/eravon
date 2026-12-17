mod common;

use common::{node, Home, Node, Scene, PIN};

fn logs_asked(n: &Node) -> usize {
    n.asked("eth_getLogs")
}

fn list(h: &Home, chain: &str, publics: &[&Node], index: Option<&Node>) -> common::Ran {
    let mut args: Vec<String> = ["buyer-list", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--chain", chain, "--passcode", PIN].iter().map(|s| s.to_string()).collect();
    for n in publics {
        args.extend(["--endpoint".to_string(), n.url.clone()]);
    }
    if let Some(i) = index {
        args.extend(["--log-index".to_string(), i.url.clone()]);
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    h.run(&refs, |_| {})
}

fn on(chain: u64) -> Scene {
    Scene { logs: Some("[]".into()), chain: Some(chain), ..Scene::default() }
}

#[test]
fn a_log_index_node_given_is_asked_the_logs_and_the_public_nodes_are_not() {
    let h = Home::new("log-index-given");
    let (a, b, idx) = (node(), node(), node());
    for n in [&a, &b, &idx] {
        n.set(on(31_337));
    }
    let r = list(&h, "31337", &[&a, &b], Some(&idx));
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert!(logs_asked(&idx) >= 1, "victim: one who gave a log index node and whose wide reads still went to the public nodes: {}", r.text);
    assert_eq!((logs_asked(&a), logs_asked(&b)), (0, 0), "the public nodes are asked no logs while the log index node serves");
    assert_eq!(r.get("agreement"), "agreed", "logs read from one source are no single-source reading; victim: one whose script re-checks every read flagged single: {}", r.text);
}

#[test]
fn a_log_index_node_that_fails_hands_the_read_back_to_the_public_nodes() {
    let h = Home::new("log-index-fails");
    let (a, idx) = (node(), node());
    a.set(on(31_337));
    idx.set(Scene { fail: vec!["eth_getLogs"], ..on(31_337) });
    let r = list(&h, "31337", &[&a], Some(&idx));
    assert_eq!(r.code, 0, "the list still reads: {} {}", r.text, r.err);
    assert!(logs_asked(&a) >= 1, "victim: one whose log index node is down and whose reads stop: {}", r.text);
}

#[test]
fn a_log_index_node_kept_in_the_home_is_used_by_a_verb_of_that_home() {
    let h = Home::new("log-index-home");
    let (a, idx) = (node(), node());
    a.set(on(1));
    idx.set(on(1));
    let added = h.run(&["buyer-settings-log-index-add", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--chain", "1", "--url", &idx.url], |_| {});
    assert!(added.code == 0 && added.text.contains("\"added\":true"), "{} {}", added.text, added.err);
    let listed = h.run(&["buyer-chain-list", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN], |_| {});
    assert!(listed.text.contains(&format!("\"logIndexes\":[\"{}\"]", idx.url)), "the one added is listed; a home on no preset node takes no preset log index node: {}", listed.text);
    let r = list(&h, "1", &[&a], None);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert!(logs_asked(&idx) >= 1, "victim: one who added a log index node to the home and whose verbs never asked it: {}", r.text);
    assert_eq!(logs_asked(&a), 0, "the public node is asked no logs");
    let removed = h.run(&["buyer-settings-log-index-remove", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--chain", "1", "--url", &idx.url], |_| {});
    assert_eq!(removed.code, 0, "{} {}", removed.text, removed.err);
    let before = logs_asked(&idx);
    let r = list(&h, "1", &[&a], None);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(logs_asked(&idx), before, "removed: asked no more");
    assert!(logs_asked(&a) >= 1, "the public node reads the logs again");
}

#[test]
fn the_preset_log_index_node_is_not_asked_when_the_read_goes_to_inline_nodes_on_its_chain() {
    let h = Home::new("log-index-inline");
    let a = node();
    a.set(on(1));
    let r = list(&h, "1", &[&a], None);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert!(logs_asked(&a) >= 1, "victim: one on a fork at chain id 1 whose own logs would come from the real chain: {}", r.text);
    assert!(!r.text.contains("logs.galeed.xyz") && !r.err.contains("logs.galeed.xyz"), "the preset log index node is never named, never asked: {} {}", r.text, r.err);
}
