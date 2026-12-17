#![cfg(unix)]

mod common;

use common::{Home, PHRASE, PIN};

const NOW: &str = "1758412800";

#[test]
fn a_publish_asked_to_send_that_posts_nothing_is_refused_by_name_and_the_draft_is_kept() {
    let mut h = Home::bare("publish-unsent");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address");
    let saved = h.run(&["seller-product-save", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--title", "一件没定价的货"], |_| {});
    let id = saved.text.split("\"id\":\"").nth(1).and_then(|x| x.split('"').next()).unwrap_or_default().to_string();
    assert!(!id.is_empty(), "the draft is saved with its id: {} {}", saved.text, saved.err);
    let r = h.run(&["seller-product-publish", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--id", &id, "--send", "true"], |_| {});
    assert!(r.code != 0 && r.text.contains("\"ok\":false"), "victim: a seller told a product was published while buyers can never see it: {} {}", r.code, r.text);
    assert!(r.text.contains("草稿照存"), "the answer says the draft stays: {}", r.text);
    let list = h.run(&["seller-product-list", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN], |_| {});
    assert!(list.text.contains("一件没定价的货"), "the draft is saved: {}", list.text);
    let post = h.run(&["seller-product-post", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--id", &id, "--send", "true"], |_| {});
    assert!(post.code != 0 && post.text.contains("E_GOODS_NOTHING") && post.text.contains(&format!("{id} 是草稿")), "a post asked to send of a draft is refused by name, saying the piece named is a draft: {}", post.text);
}
