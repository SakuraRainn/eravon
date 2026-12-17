#![cfg(unix)]

mod common;

use common::{node, Home, Scene, PIN};

const NOW: &str = "1758412900";

#[test]
fn a_balance_asked_while_the_chain_read_is_slower_than_the_page_answers_from_the_read_that_landed() {
    let h = Home::new("balance-slow");
    let n = node();
    n.set(Scene { chain: Some(1), ..Scene::default() });
    let r = h.run(&["buyer-settings-endpoints", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", "1", "--nodes", &n.url], |_| {});
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    n.set(Scene { chain: Some(1), slow: vec![("eth_blockNumber", std::time::Duration::from_millis(4_500))], ..Scene::default() });
    let b = h.run(&["buyer-wallet-balance", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN], |_| {});
    let native = b.out.member("chains").and_then(|c| match c {
        eravon::json::Value::Arr(a) => a.iter().find(|x| x.member("chainId").and_then(|v| v.as_int()) == Some(1)).and_then(|x| x.member("native")).cloned(),
        _ => None,
    });
    let landed = native.as_ref().is_some_and(|v| v.as_str().is_some() || v.member("name").and_then(|n| n.as_str()).is_some_and(|n| n != "E_CHAIN_UNREAD" && n != "E_UNCHECKED"));
    assert!(landed && n.asked("eth_call") > 0, "victim: a script reading a balance whose node answers, told the chain is not read because the page was drawn before the read landed: {}", b.text);
    assert_eq!((b.code, b.out.member("reason").and_then(|v| v.as_str())), (4, Some("E_UNCHECKED")), "this node answers no coin: victim: a script taking exit 0 while a coin was never read: {}", b.text);
}
