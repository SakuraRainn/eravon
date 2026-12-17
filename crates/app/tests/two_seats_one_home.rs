mod common;

use common::{Home, Ran, PIN};

const NOW: &str = "1758412800";
const OTHER: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

fn init(h: &Home, seat: &str, phrase: &str, only_mainnet: bool) -> String {
    let verb = format!("{seat}-vault-init");
    let mut args = vec![verb.as_str(), "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", phrase];
    if only_mainnet {
        args.extend(["--chain", "1"]);
    }
    let made = h.run(&args, |_| {});
    assert_eq!(made.code, 0, "the {seat} seat is made: {} {}", made.text, made.err);
    made.get("address")
}

fn run(h: &Home, verb: &str, more: &[&str]) -> Ran {
    let mut args = vec![verb, "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN];
    args.extend_from_slice(more);
    h.run(&args, |_| {})
}

fn chains(h: &Home, seat: &str, address: &str) -> Vec<(u64, bool)> {
    let r = run(h, &format!("{seat}-chain-list"), &["--address", address]);
    assert_eq!(r.code, 0, "{seat}-chain-list answers: {} {}", r.text, r.err);
    r.out
        .member("chains")
        .and_then(|v| v.as_arr())
        .expect("chains")
        .iter()
        .map(|c| (c.member("chainId").and_then(|v| v.as_int()).expect("chainId"), matches!(c.member("home"), Some(eravon::json::Value::Bool(true)))))
        .collect()
}

fn other(r: &Ran) -> (String, bool) {
    let o = r.out.member("others").and_then(|v| v.as_arr()).and_then(|v| v.first()).expect("one other seat");
    (o.member("seat").and_then(|v| v.as_str()).unwrap_or_default().to_string(), matches!(o.member("moved"), Some(eravon::json::Value::Bool(true))))
}

fn home_of(list: &[(u64, bool)]) -> Option<u64> {
    list.iter().find(|(_, h)| *h).map(|(c, _)| *c)
}

#[test]
fn a_seller_setting_the_home_chain_moves_the_sellers_seat_while_the_buyer_seat_was_last_entered() {
    let h = Home::bare("two-seats-seller-home");
    let seller = init(&h, "seller", common::PHRASE, false);
    let buyer = init(&h, "buyer", OTHER, true);
    let r = run(&h, "seller-chain-home", &["--chain", "10"]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(home_of(&chains(&h, "seller", &seller)), Some(10), "victim: a seller sharing a data folder with a buyer seat, told the home chain is set while their own seat's gas, labels and scan start stay on the old chain: {}", r.text);
    assert_eq!(chains(&h, "buyer", &buyer), vec![(1, true)], "victim: the buyer seat of the same data folder, whose chains a seller's step rewrote: {}", r.text);
    assert_eq!(other(&r), ("buyer".to_string(), false), "the answer names the other seat and that it did not move: {}", r.text);
}

#[test]
fn a_buyer_setting_the_home_chain_moves_the_buyers_seat_while_the_seller_seat_was_last_entered() {
    let h = Home::bare("two-seats-buyer-home");
    let buyer = init(&h, "buyer", OTHER, false);
    let laid = run(&h, "seller-seat-set", &["--chain", "1"]);
    assert_eq!(laid.code, 0, "the seller seat is laid out and entered last: {} {}", laid.text, laid.err);
    let seller = laid.get("address");
    let r = run(&h, "buyer-chain-home", &["--chain", "10"]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(home_of(&chains(&h, "buyer", &buyer)), Some(10), "victim: a buyer sharing a data folder with a seller seat, told the home chain is set while their own seat stays on the old chain: {}", r.text);
    assert_eq!(chains(&h, "seller", &seller), vec![(1, true)], "victim: the seller seat of the same data folder, whose chains a buyer's step rewrote: {}", r.text);
    assert_eq!(other(&r), ("seller".to_string(), false), "the answer names the other seat and that it did not move: {}", r.text);
}

#[test]
fn the_other_seat_holding_that_chain_moves_with_it() {
    let h = Home::bare("two-seats-both-home");
    let seller = init(&h, "seller", common::PHRASE, false);
    let buyer = init(&h, "buyer", OTHER, false);
    let r = run(&h, "seller-chain-home", &["--chain", "10"]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(home_of(&chains(&h, "seller", &seller)), Some(10), "{}", r.text);
    assert_eq!(home_of(&chains(&h, "buyer", &buyer)), Some(10), "the other seat holding chain 10 moves with it: {}", r.text);
    assert_eq!(other(&r), ("buyer".to_string(), true), "{}", r.text);
}
