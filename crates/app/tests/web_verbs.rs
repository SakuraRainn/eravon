mod common;

use common::*;

const NOW: &str = "1758412800";
const AT: u64 = 1_758_412_800;

fn b64(s: &str) -> String {
    eravon_terms::form::b64url_encode(s.as_bytes())
}

fn tail(x: u64) -> String {
    format!("n=0123456789abcdef&x={x}&back={}", b64("https://market.example/p"))
}

fn asked(h: &Home, verb: &str, link: &str, more: &[&str]) -> Ran {
    let mut args = vec![verb, "--data", h.data_s(), "--writer", "t", "--now", NOW, "--link", link];
    args.extend(more);
    h.run(&args, |_| {})
}

#[test]
fn a_proof_and_a_sign_in_are_signed_at_the_command_line_with_the_passcode_given_there_and_refused_by_name() {
    let h = Home::new("web-verbs");
    let me = h.address.to_ascii_lowercase();
    let pin = ["--passcode", PIN];
    let prove = |a: &str, x: u64| format!("eravon://prove?a={a}&u=me&{}", tail(x));
    let login = |x: u64| format!("eravon://login?{}", tail(x));
    let r = asked(&h, "buyer-address-prove", &prove(&me, AT + 600), &pin);
    assert_eq!((r.code, r.get("address"), r.get("account"), r.get("site"), r.get("nonce")), (0, me.clone(), "me".into(), "market.example".into(), "0123456789abcdef".into()), "{} {}", r.text, r.err);
    assert!(r.get("text").starts_with("eravon.address/1\nsite:market.example\naccount:me\n") && r.get("back").contains(&format!("eravon_address={me}&eravon_proof={}", r.get("sig"))), "{}", r.text);
    let r = asked(&h, "buyer-login-sign", &login(AT + 600), &pin);
    assert_eq!((r.code, r.get("address"), r.get("site")), (0, me.clone(), "market.example".into()), "{} {}", r.text, r.err);
    assert!(r.get("text").starts_with("eravon.login/1\n") && r.get("back").contains("eravon_seat=buyer&eravon_proof=0x"), "{}", r.text);
    let none = "0x00000000000000000000000000000000000000ab";
    for (verb, link, more, name) in [
        ("buyer-address-prove", prove("0x12", AT + 600), &[][..], "E_PROVE_LINK_FORM"),
        ("buyer-address-prove", login(AT + 600), &[][..], "E_PROVE_LINK_FORM"),
        ("buyer-address-prove", prove(&me, AT), &[][..], "E_PROVE_EXPIRED"),
        ("buyer-address-prove", prove(&me, AT + 3601), &[][..], "E_PROVE_LINK_FORM"),
        ("buyer-address-prove", prove(none, AT + 600), &[][..], "E_PROVE_NOT_HELD"),
        ("buyer-login-sign", prove(&me, AT + 600), &[][..], "E_LOGIN_LINK_FORM"),
        ("buyer-login-sign", login(AT), &[][..], "E_LOGIN_EXPIRED"),
        ("buyer-login-sign", login(AT + 600), &["--address", none][..], "E_LOGIN_NOT_HELD"),
        ("buyer-open", prove(&me, AT + 600), &[][..], "E_LINK_IS_PROVE"),
        ("buyer-open", login(AT + 600), &[][..], "E_LINK_IS_LOGIN"),
    ] {
        let r = asked(&h, verb, &link, &[&pin[..], more].concat());
        assert_eq!((r.code, r.get("reason").as_str()), (1, name), "{verb}: {} {}", r.text, r.err);
        assert!(r.get("sig").is_empty(), "{}", r.text);
    }
    for (verb, link) in [("buyer-address-prove", prove(&me, AT + 600)), ("buyer-login-sign", login(AT + 600))] {
        let r = asked(&h, verb, &link, &[]);
        assert!(r.code != 0 && r.get("sig").is_empty() && r.text.contains("DESKTOP"), "victim: a person whose standing key signs a sign-in nobody looked at: it goes to the desktop, which is not open here: {} {}", r.text, r.err);
    }
}
