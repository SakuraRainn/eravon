mod common;

use common::{node, Home, Node, Scene, PIN};

const NOW: &str = "1758412900";
const DOWN: [&str; 8] = ["eth_chainId", "eth_blockNumber", "eth_call", "eth_getLogs", "eth_getBlockByNumber", "eth_getCode", "eth_getBalance", "eth_getTransactionReceipt"];

fn seller(tag: &str) -> Home {
    let mut h = Home::bare(tag);
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "the vault is made: {} {}", made.text, made.err);
    h.address = made.get("address");
    h
}

fn nodes(h: &Home, seat: &str, chain: u64, n: &Node) {
    let r = h.run(&[&format!("{seat}-settings-endpoints"), "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", &chain.to_string(), "--nodes", &n.url], |_| {});
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
}

fn notes(h: &Home, seat: &str) -> common::Ran {
    h.run(&[&format!("{seat}-note-list"), "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN], |_| {})
}

fn unread_of(r: &common::Ran) -> usize {
    r.text.matches("\"kind\":\"unread\"").count()
}

#[test]
fn a_seat_whose_chain_cannot_be_read_is_told_so_in_its_notes_and_never_answered_none() {
    for seat in ["seller", "buyer"] {
        let h = if seat == "seller" { seller("notes-unread-seller") } else { Home::new("notes-unread-buyer") };
        let n = node();
        n.set(Scene { chain: Some(1), ..Scene::default() });
        nodes(&h, seat, 1, &n);
        n.set(Scene { chain: Some(1), fail: DOWN.to_vec(), ..Scene::default() });
        let r = notes(&h, seat);
        let empty_ok = r.code == 0 && unread_of(&r) == 0;
        assert!(!empty_ok, "victim: a {seat} with orders to act on, told there is nothing to do while the chain was not read: {} {}", r.text, r.err);
        assert_eq!((r.code, unread_of(&r)), (0, 1), "one note says the chain was not read: {} {}", r.text, r.err);
    }
}

#[test]
fn a_seat_drawn_from_what_its_last_read_kept_still_says_the_chain_was_not_read_this_time() {
    let zero = "0".repeat(64);
    for seat in ["seller", "buyer"] {
        let h = if seat == "seller" { seller("notes-kept-seller") } else { Home::new("notes-kept-buyer") };
        let n = node();
        let answering = || Scene { chain: Some(1), logs: Some("[]".into()), call: Some(zero.clone()), ..Scene::default() };
        n.set(answering());
        nodes(&h, seat, 1, &n);
        let read = notes(&h, seat);
        assert_eq!((read.code, unread_of(&read)), (0, 0), "the chain read: {} {}", read.text, read.err);
        n.set(Scene { fail: DOWN.to_vec(), ..answering() });
        let r = notes(&h, seat);
        assert_eq!((r.code, unread_of(&r)), (0, 1), "victim: a {seat} shown what was kept from the last read as if the chain had been read now: {} {}", r.text, r.err);
    }
}
