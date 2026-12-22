#![cfg(unix)]

mod common;

use common::Home;

const NOW: &str = "1758412800";
const INDEX: &str = "http://127.0.0.1:9";

#[test]
fn a_verb_the_desktop_runs_itself_refuses_a_log_index_at_the_usage_layer_and_a_node_reading_verb_takes_it() {
    let h = Home::bare("log-index-desk");
    let instance = "0x00000000000000000000000000000000000000aa";
    for (verb, more) in [
        ("seller-settings-endpoints", vec!["--chain", "1", "--nodes", "http://127.0.0.1:9"]),
        ("seller-chain-list", vec![]),
        ("buyer-wallet-send", vec!["--to", "0x00000000000000000000000000000000000000b0", "--amount", "1"]),
        ("seller-message-lines", vec!["--instance", instance]),
        ("buyer-book-list", vec![]),
        ("buyer-link-pay", vec!["--link", "eravon://open?e=AA"]),
    ] {
        let mut args = vec![verb, "--data", h.data_s(), "--writer", "t", "--now", NOW, "--log-index", INDEX];
        args.extend(more);
        let r = h.run(&args, |_| {});
        assert_eq!((r.code, r.err.lines().next().unwrap_or_default()), (2, "E_ARGS --log-index"), "victim: a script that branches on E_ARGS and exit 2 as the contract says for {verb} --log-index: {} {}", r.text, r.err);
        assert_eq!(r.err.lines().nth(1), Some("not among this verb's flags"), "{verb}: {}", r.err);
    }
    let r = h.run(&["buyer-list", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--chain", "31337", "--log-index", INDEX], |_| {});
    assert_ne!(r.code, 2, "a verb that reads logs itself takes --log-index: {} {}", r.text, r.err);
    assert!(!r.err.starts_with("E_ARGS"), "{}", r.err);
}
