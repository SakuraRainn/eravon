use eravon_cli::deskops::back::{E_BACK_HOST, E_BACK_SCHEME};
use eravon_cli::deskops::web::*;
use eravon_store::vault::Seat;

const ME: &str = "0x19e7e376e7c213b7e7e7e46cc70a5dd086daff2a";
const PROVE: &str = "eravon://prove?a=0x19E7E376E7C213B7E7E7E46CC70A5DD086DAFF2A&u=0x00000000000000000000000000000000000000ab&n=0123456789abcdef0123456789abcdef&x=1800000000&back=aHR0cHM6Ly9zaG9wLmV4YW1wbGUvcHJvb2Y_cj0x";
const LOGIN: &str = "eravon://login?n=0123456789abcdef0123456789abcdef&x=1800000000&back=aHR0cHM6Ly9zaG9wLmV4YW1wbGUvc2lnbmluP3I9MQ";
const PROVE_SIG: &str = "0x670862c7cd96db4f84344474c95b9e48728a865de3443fd3c37be2cff686b80a5dd2e0b1a70cd2959a23bbfc41df2e44a727d9ede54b007421e8774d3d448f151c";
const LOGIN_SIG: &str = "0xf1960ade8e89ac555c19c2c86fa0edf989dcce44b5545c38cdbf00addc4451fe764abc451ac8e20f5701e7708e2cf62deed42e19931ba9c4fe02fc09057d4d031c";

fn b64(s: &str) -> String {
    eravon_terms::form::b64url_encode(s.as_bytes())
}

fn sig(text: &str) -> String {
    eravon::hexfmt::encode(&eravon_vault::session::text_signed(&[0x11; 32], text).expect("signed"))
}

fn signer(text: &str, sig: &str) -> String {
    let b = eravon::hexfmt::decode(sig).expect("hex");
    let mut m = format!("\x19Ethereum Signed Message:\n{}", text.len()).into_bytes();
    m.extend_from_slice(text.as_bytes());
    let (r, s) = (b[..32].try_into().expect("r"), b[32..64].try_into().expect("s"));
    eravon::cryptox::recover_address(&eravon::cryptox::keccak256(&m), &r, &s, b[64] - 27).map(|a| eravon::hexfmt::encode(&a)).unwrap_or_default()
}

#[test]
fn the_proof_and_the_sign_in_are_the_agreed_bytes() {
    let p = prove_of(PROVE).expect("a proof link").expect("read");
    let text = prove_text(&p);
    assert_eq!(text, format!("eravon.address/1\nsite:shop.example\naccount:0x00000000000000000000000000000000000000ab\naddress:{ME}\nnonce:0123456789abcdef0123456789abcdef\nexpires:1800000000\nback:2626ab0e8bbe355a77672a36dd1097c4f10d83cd125cec1f77005b1168d8397a"));
    assert_eq!((text.len(), sig(&text).as_str(), signer(&text, PROVE_SIG).as_str()), (264, PROVE_SIG, ME));
    assert_eq!(prove_back(&p, PROVE_SIG), format!("https://shop.example/proof?r=1&eravon_status=proved&eravon_address={ME}&eravon_proof={PROVE_SIG}"));
    let l = login_of(LOGIN).expect("a sign-in link").expect("read");
    let text = login_text(&l, &ME.to_ascii_uppercase().replacen("0X", "0x", 1));
    assert_eq!(text, format!("eravon.login/1\nsite:shop.example\naddress:{ME}\nnonce:0123456789abcdef0123456789abcdef\nexpires:1800000000\nback:bbf9b9266052b5a09e9a5d5457bd8eeabc5f62f0f03db037854aad30485bd4a5"));
    assert_eq!((text.len(), sig(&text).as_str(), signer(&text, LOGIN_SIG).as_str()), (211, LOGIN_SIG, ME));
    assert_eq!(login_back(&l, ME, Seat::Seller, LOGIN_SIG), format!("https://shop.example/signin?r=1&eravon_status=login&eravon_address={ME}&eravon_seat=seller&eravon_proof={LOGIN_SIG}"));
    assert_ne!(signer(&prove_text(&p), LOGIN_SIG), ME, "a sign-in proves no address");
    assert_ne!(signer(&text, PROVE_SIG), ME, "a proof signs no one in");
}

fn parts(a: &str, u: &str, n: &str, x: &str, back: &str) -> String {
    format!("eravon://prove?a={a}&u={u}&n={n}&x={x}&back={back}")
}

const N: &str = "0123456789abcdef";

#[test]
fn a_proof_link_reads_in_any_order_and_any_form_it_cannot_read_is_refused() {
    let back = b64("https://shop.example/p?u=me#top");
    let ok = parts(ME, "a.b_c-d@e", N, "1800000000", &back);
    let l = prove_of(&ok).expect("one").expect("read");
    assert_eq!((l.account.as_str(), l.ask.expires, l.ask.site.as_str()), ("a.b_c-d@e", 1_800_000_000, "shop.example"));
    assert_eq!(prove_back(&l, "0xab"), format!("https://shop.example/p?u=me&eravon_status=proved&eravon_address={ME}&eravon_proof=0xab#top"), "its own query and its # part stay");
    let turned = format!("eravon://prove?later=1&back={back}&x=1800000000&n={N}&u=a.b_c-d@e&a={ME}");
    assert_eq!(prove_of(&turned), Some(Ok(l)));
    let long = |k: usize| format!("{ok}&z={}", "y".repeat(k - ok.len() - 3));
    assert!(prove_of(&long(4096)).is_some_and(|r| r.is_ok()) && prove_of(&long(4097)) == Some(Err(WHY_FORM)));
    let short = "a".repeat(65);
    let bad = [
        parts(&ME[..41], "u", N, "1800000000", &back),
        parts(&ME[2..], "u", N, "1800000000", &back),
        parts(ME, "", N, "1800000000", &back),
        parts(ME, &short, N, "1800000000", &back),
        parts(ME, "a\nb", N, "1800000000", &back),
        parts(ME, "a%0ab", N, "1800000000", &back),
        parts(ME, "a b", N, "1800000000", &back),
        parts(ME, "a:b", N, "1800000000", &back),
        parts(ME, "u", &N[..15], "1800000000", &back),
        parts(ME, "u", &short, "1800000000", &back),
        parts(ME, "u", "0123456789abcde\n", "1800000000", &back),
        parts(ME, "u", "0123456789abc%0a", "1800000000", &back),
        parts(ME, "u", "0123456789 abcdef", "1800000000", &back),
        parts(ME, "u", "0123456789:abcdef", "1800000000", &back),
        parts(ME, "u", N, "", &back),
        parts(ME, "u", N, "01800000000", &back),
        parts(ME, "u", N, "+1800000000", &back),
        parts(ME, "u", N, "1234567890123", &back),
        parts(ME, "u", N, "1800000000", "a+b/"),
        parts(ME, "用户", N, "1800000000", &back),
        format!("eravon://prove?u=u&n={N}&x=1800000000&back={back}"),
        format!("eravon://prove?a={ME}&n={N}&x=1800000000&back={back}"),
        format!("eravon://prove?a={ME}&u=u&x=1800000000&back={back}"),
        format!("eravon://prove?a={ME}&u=u&n={N}&back={back}"),
        format!("eravon://prove?a={ME}&u=u&n={N}&x=1800000000"),
        format!("{ok}&a={ME}"),
        format!("{ok}&u=u"),
        format!("{ok}&n={N}"),
        format!("{ok}&x=1800000000"),
        format!("{ok}&back={back}"),
    ];
    for t in &bad {
        assert_eq!(prove_of(t), Some(Err(WHY_FORM)), "victim: a person shown a proof of something the site did not ask: {t:?}");
    }
    for (url, why) in [
        ("https://shop.example:8443/p", WHY_PORT),
        ("https://shop.example:443/p", WHY_PORT),
        ("com.example.shop://p", E_BACK_SCHEME),
        ("http://shop.example/p", E_BACK_SCHEME),
        ("https://localhost/p", E_BACK_HOST),
    ] {
        assert_eq!(prove_of(&parts(ME, "u", N, "1800000000", &b64(url))), Some(Err(why)), "{url}");
    }
    let named = ["https://user", "shop.example/p"].join("@");
    assert_eq!(prove_of(&parts(ME, "u", N, "1800000000", &b64(&named))), Some(Err(E_BACK_HOST)));
    for other in ["eravon://open?e=AAAA", "eravon://order?i=1&c=1", "eravon://launch?e=AAAA", "eravon://proves?a=1", LOGIN] {
        assert_eq!(prove_of(other), None, "{other}");
    }
}

#[test]
fn a_sign_in_link_names_an_address_or_none_and_the_two_refuse_each_other() {
    let back = b64("https://shop.example/in");
    let bare = format!("eravon://login?n={N}&x=1800000000&back={back}");
    assert_eq!(login_of(&bare).expect("one").expect("read").address, None);
    assert_eq!(login_of(&format!("{bare}&a={}", ME.to_ascii_uppercase().replacen("0X", "0x", 1))).expect("one").expect("read").address.as_deref(), Some(ME));
    for bad in [format!("{bare}&a={}", &ME[..40]), format!("{bare}&a={ME}&a={ME}"), format!("{bare}&n={N}"), format!("eravon://login?x=1800000000&back={back}")] {
        assert_eq!(login_of(&bad), Some(Err(WHY_FORM)), "{bad}");
    }
    assert_eq!(login_of(PROVE), None);
    assert_eq!(not_web(PROVE).map_err(|e| e.name().to_string()), Err(E_LINK_IS_PROVE.to_string()));
    assert_eq!(not_web(LOGIN).map_err(|e| e.name().to_string()), Err(E_LINK_IS_LOGIN.to_string()));
    assert!(not_web("eravon://open?e=AAAA").is_ok());
    let l = login_of(&bare).expect("one").expect("read").ask;
    assert_eq!((l.due(1_799_999_999), l.due(1_800_000_000), l.due(1_799_996_400), l.due(1_799_996_399)), (Due::Open, Due::Late, Due::Open, Due::Far));
}
