mod common;

use common::*;
use eravon_literals::json::In;
use std::sync::Arc;

const NONCE: &str = "00112233445566778899aabbccddeeff";
const BACK: &str = "aHR0cHM6Ly9tYXJrZXQuZXhhbXBsZS9pbg";

fn soon() -> u64 {
    now_ms() / 1000 + 600
}

fn card(e: &eravon_mobile::Engine) -> Option<In> {
    snap(e, "shell").get("shown").and_then(|s| s.get("web")).filter(|w| !matches!(w, In::Null)).cloned()
}

fn comes(e: &eravon_mobile::Engine, victim: &str) -> In {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let _ = e.turn(now_ms());
        if let Some(c) = card(e) {
            return c;
        }
        assert!(std::time::Instant::now() < until, "{victim}");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn row(c: &In, i: usize, k: &str) -> String {
    match c.get("who") {
        Some(In::Arr(a)) => text(&a[i], k).to_string(),
        other => panic!("who: {other:?}"),
    }
}

#[test]
fn a_link_from_a_website_opens_its_card_signs_only_on_the_key_and_goes_back() {
    let r = root("web-links");
    let heard = Arc::new(Heard::default());
    let e = start(&r, &heard);
    e.wizard(Some("pin".into())).expect("the first setting-up is on the screen");
    e.push_url(format!("eravon://login?n={NONCE}&x={}&back={BACK}", soon()));
    let _ = e.turn(now_ms());
    assert!(card(&e).is_none(), "a link that comes while the setting-up is on the screen waits");
    set_up(&e);
    assert!(ok(&act(&e, "set-way", r#"{"to":"http://127.0.0.1:9"}"#)));
    e.wizard(None).expect("the setting-up is done");
    let c = comes(&e, "victim: one whose browser started the program with a sign-in link and who sees nothing");
    let buyer = row(&c, 0, "address");
    assert_eq!((text(&c, "kind"), text(&c, "site"), text(&c, "account")), ("login", "market.example", ""));
    assert!(heard.opened.lock().unwrap().is_empty(), "nothing is signed before the key is pressed");
    let mut names = Vec::new();
    if let Some(In::Arr(a)) = c.get("who") {
        for i in 0..a.len() {
            assert!(ok(&act(&e, "web-pick", &format!(r#"{{"n":"{i}"}}"#))), "victim: a phone that lists an identity and does not let it be picked");
            names.push(row(&c, i, "name"));
        }
    }
    assert!(!names.is_empty() && names.iter().all(|n| !n.is_empty()));
    assert!(ok(&act(&e, "web-pick", r#"{"n":"0"}"#)));
    assert!(ok(&act(&e, "web-answer", r#"{"v":"go"}"#)));
    let went = heard.opened.lock().unwrap().clone();
    assert_eq!(went.len(), 1);
    assert!(went[0].starts_with("https://market.example/in?eravon_status=login&eravon_address=") && went[0].contains(&buyer.to_lowercase()), "{went:?}");
    let done = card(&e).expect("the result stays on the screen");
    assert_eq!(text(done.get("done").expect("done"), "url"), went[0], "what is copied is what was opened");
    assert!(ok(&act(&e, "web-answer", r#"{"v":"again"}"#)));
    assert_eq!(heard.opened.lock().unwrap().len(), 2);
    assert!(ok(&act(&e, "web-answer", r#"{"v":"cancel"}"#)));
    assert!(card(&e).is_none());

    e.push_url(format!("eravon://prove?a={buyer}&u=buyer_7f3a&n={NONCE}&x={}&back={BACK}", soon()));
    let c = comes(&e, "the proof card, the program open");
    assert_eq!((text(&c, "kind"), text(&c, "account"), row(&c, 0, "address")), ("prove", "buyer_7f3a", buyer.clone()));
    assert!(ok(&act(&e, "web-answer", r#"{"v":"cancel"}"#)));
    assert_eq!(heard.opened.lock().unwrap().len(), 2, "cancelled: nothing signed, nothing opened");

    assert!(e.quit().expect("asked"));
    let listener: Arc<dyn eravon_mobile::Listener> = heard.clone();
    let cold = format!("eravon://prove?a={buyer}&u=buyer_7f3a&n={NONCE}&x={}&back={BACK}", soon());
    let e = eravon_mobile::Engine::start_at(r.join("home").display().to_string(), Some(r.join("data").display().to_string()), r.join("out").display().to_string(), Some("zh".to_string()), Some(cold), now_ms(), listener).expect("the engine starts again");
    let _ = e.turn(now_ms());
    assert!(card(&e).is_none(), "locked: the link waits for the passcode");
    assert!(ok(&family(&e, &format!(r#"{{"do":"Unlock","pin":"{PIN}"}}"#))));
    assert_eq!(text(&comes(&e, "victim: one whose tap on the link started the program, who unlocked it and sees nothing"), "kind"), "prove");
    let _ = std::fs::remove_dir_all(&r);
}

#[test]
fn a_scanned_code_is_told_apart_and_a_sign_in_link_is_not_taken_from_a_picture() {
    let (n, x) = (NONCE, soon());
    let prove = format!("eravon://prove?a=0x{}&u=u&n={n}&x={x}&back={BACK}", "ab".repeat(20));
    let login = format!(" eravon://login?n={n}&x={x}&back={BACK}\n");
    assert_eq!(eravon_mobile::web_link(prove.clone()), "prove");
    assert_eq!(eravon_mobile::web_link(login.clone()), "login", "victim: one shown somebody else's sign-in code who signs that person in");
    for other in ["eravon://open?e=MDEyMzQ1Njc4OQ", "https://market.example/in", "", "WIFI:S:home;;"] {
        assert_eq!(eravon_mobile::web_link(other.to_string()), "", "{other}");
    }
    assert!(!eravon_mobile::is_pay_link(prove) && !eravon_mobile::is_pay_link(login), "neither is a payment link");
}
