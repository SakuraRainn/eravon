mod common;

use common::{node, Home, Node, Ran, Scene, AMOUNT, PIN, TO, TOKEN};

fn send(h: &Home, nodes: &[&Node]) -> Ran {
    let mut args: Vec<&str> = vec!["buyer-wallet-send", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--chain", "31337"];
    for n in nodes {
        args.extend(["--endpoint", n.url.as_str()]);
    }
    args.extend(["--to", TO, "--token", TOKEN, "--amount", AMOUNT, "--send", "true", "--wait", "0", "--passcode", PIN]);
    h.run(&args, |_| {})
}

fn nonce_of(r: &Ran) -> Option<u64> {
    r.text.split("\"nonce\":").nth(1)?.split([',', '}']).next()?.trim().parse().ok()
}

fn three(counts: [(u64, u64, bool); 3]) -> [Node; 3] {
    let n = [node(), node(), node()];
    for (x, (latest, pending, holds)) in n.iter().zip(counts) {
        x.set(Scene { latest, pending: Some(pending), holds, ..Scene::default() });
    }
    n
}

#[test]
fn a_new_send_takes_the_first_nonce_no_two_places_vouch_for_and_never_steps_over_an_empty_one() {
    let h = Home::new("next-gap");
    let [a, b, c] = three([(90, 92, false), (90, 90, false), (90, 90, false)]);
    let r = send(&h, &[&a, &b, &c]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(nonce_of(&r), Some(90), "victim: an account whose gap at 90 is never filled because one node counts the sends behind it: {}", r.text);

    let h = Home::new("next-even");
    let [a, b, c] = three([(90, 92, false), (90, 92, false), (90, 91, false)]);
    let r = send(&h, &[&a, &b, &c]);
    assert_eq!(nonce_of(&r), Some(92), "every place counts the sends up to 92: the largest, as before: {} {}", r.text, r.err);

    let h = Home::new("next-foreign");
    let [a, b, c] = three([(90, 91, true), (90, 90, false), (90, 90, false)]);
    let r = send(&h, &[&a, &b, &c]);
    assert_eq!(nonce_of(&r), Some(90), "a send this machine never made, counted by one place only, does not hold its nonce: {} {}", r.text, r.err);

    let h = Home::new("next-one-place");
    let a = node();
    a.set(Scene { latest: 90, pending: Some(92), ..Scene::default() });
    let r = send(&h, &[&a]);
    assert_eq!(nonce_of(&r), Some(92), "one place has no second to check it by: its count stands: {} {}", r.text, r.err);
}
