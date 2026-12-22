use eravon_literals::literals as lit;

pub const E_BACK_EMPTY: &str = "E_BACK_EMPTY";
pub const E_BACK_B64: &str = "E_BACK_B64";
pub const E_BACK_UTF8: &str = "E_BACK_UTF8";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Split {
    pub link: String,
    pub back: Option<Result<String, &'static str>>,
    pub count: Option<Result<u64, &'static str>>,
}

pub const E_COUNT_FORM: &str = "E_COUNT_FORM";

pub fn split(text: &str) -> Split {
    let plain = Split { link: text.to_string(), back: None, count: None };
    let Some(rest) = text.strip_prefix(lit::PREFIX_LAUNCH) else { return plain };
    let mut parts = rest.split('&');
    let e = parts.next().unwrap_or_default();
    let key = lit::LAUNCH_BACK.trim_start_matches('&');
    let rest: Vec<&str> = parts.collect();
    let backs: Vec<&str> = rest.iter().filter_map(|p| p.strip_prefix(key)).collect();
    let back = match backs.as_slice() {
        [] => None,
        [b] => Some(back_of(b)),
        _ => return plain,
    };
    let counts: Vec<&str> = rest.iter().filter_map(|p| p.strip_prefix(lit::LAUNCH_COUNT.trim_start_matches('&'))).collect();
    let count = match counts.as_slice() {
        [] => None,
        [n] => Some(count_of(n)),
        _ => Some(Err(E_COUNT_FORM)),
    };
    Split { link: format!("{}{e}", lit::PREFIX_LINK_SCHEME), back, count }
}



pub fn count_of(n: &str) -> Result<u64, &'static str> {
    if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) || n.starts_with('0') || n.len() > 2 {
        return Err(E_COUNT_FORM);
    }
    n.parse::<u64>().ok().filter(|x| (1..=eravon_literals::literals::COUNT_MAX).contains(x)).ok_or(E_COUNT_FORM)
}

fn back_of(b: &str) -> Result<String, &'static str> {
    if b.is_empty() {
        return Err(E_BACK_EMPTY);
    }
    let bytes = eravon_terms::form::b64url_decode(b).ok_or(E_BACK_B64)?;
    String::from_utf8(bytes).map_err(|_| E_BACK_UTF8)
}

pub const E_ORDER_LINK_FORM: &str = "E_ORDER_LINK_FORM";
pub const E_ORDER_LINK_CHAIN: &str = "E_ORDER_LINK_CHAIN";
pub const E_LINK_IS_ORDER: &str = "E_LINK_IS_ORDER";
pub const ORDER_LINK_MAX: usize = 256;
pub const ORDER_TABS: [&str; 6] = ["overview", "delivery", "dispute", "record", "fee", "messages"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderLink {
    pub instance: String,
    pub chain: u64,
    pub seat: Option<eravon_store::vault::Seat>,
    pub tab: Option<String>,
}

pub const IS_ORDER_SAYS: &str = "这是订单链接,请用 buyer-show --instance 或 seller-order-show 查看这一单";

pub fn not_order(text: &str) -> Result<(), crate::fault::Fault> {
    match text.trim().starts_with(eravon_literals::literals::PREFIX_ORDER) {
        true => Err(crate::fault::Fault::Named { name: E_LINK_IS_ORDER, why: IS_ORDER_SAYS.into() }),
        false => Ok(()),
    }
}

pub const ORDER_LINK_VERB: &str = "order-link-read";

pub fn run(_a: &crate::args::Args) -> crate::out::Answer {
    let argv: Vec<String> = std::env::args_os().skip(1).map(|x| x.to_string_lossy().into_owned()).collect();
    let f = crate::shared::Flags::read(argv.get(1..).unwrap_or_default()).unwrap_or_else(|m| crate::verbwire::misused(m, &argv));
    crate::verbwire::answer_of(&crate::answer::answer(order_link_read(&f), |x| x))
}

pub fn order_link_read(f: &crate::shared::Flags) -> Result<eravon_literals::json::Out, crate::fault::Fault> {
    use eravon_literals::json::Out;
    let text = f.opt("--link").ok_or_else(|| crate::fault::Fault::Arg("要 --link".into()))?;
    let l = match order_of(text.trim()) {
        Some(Ok(l)) => l,
        _ => return Err(crate::fault::Fault::Named { name: E_ORDER_LINK_FORM, why: format!("不是可读的订单链接:{}", text.trim()) }),
    };
    let seat = l.seat.map_or(Out::Null, |s| Out::S(s.word().to_string()));
    Ok(crate::answer::ok(vec![("chain", Out::N(l.chain)), ("instance", Out::S(l.instance)), ("seat", seat), ("tab", l.tab.map_or(Out::Null, Out::S))]))
}

pub fn order_of(text: &str) -> Option<Result<OrderLink, &'static str>> {
    let rest = text.strip_prefix(eravon_literals::literals::PREFIX_ORDER)?;
    Some(order_read(text, rest))
}

fn order_read(text: &str, rest: &str) -> Result<OrderLink, &'static str> {
    if !text.is_ascii() || text.len() > ORDER_LINK_MAX {
        return Err(E_ORDER_LINK_FORM);
    }
    let parts: Vec<(&str, &str)> = rest.split('&').map(|p| p.split_once('=').unwrap_or((p, ""))).collect();
    let one = |k: &str| -> Result<Option<&str>, ()> {
        match parts.iter().filter(|(x, _)| *x == k).map(|(_, v)| *v).collect::<Vec<_>>().as_slice() {
            [] => Ok(None),
            [v] => Ok(Some(*v)),
            _ => Err(()),
        }
    };
    let instance = one("i").ok().flatten().filter(|i| i.len() == 42 && i.starts_with("0x") && i[2..].bytes().all(|b| b.is_ascii_hexdigit())).ok_or(E_ORDER_LINK_FORM)?;
    let chain = one("c").ok().flatten().filter(|c| !c.is_empty() && c.len() <= 20 && c.bytes().all(|b| b.is_ascii_digit()) && !c.starts_with('0')).and_then(|c| c.parse::<u64>().ok()).ok_or(E_ORDER_LINK_FORM)?;
    let seat = match one("seat").map_err(|_| E_ORDER_LINK_FORM)? {
        None => None,
        Some("buyer") => Some(eravon_store::vault::Seat::Buyer),
        Some("seller") => Some(eravon_store::vault::Seat::Seller),
        Some(_) => return Err(E_ORDER_LINK_FORM),
    };
    let tab = one("tab").ok().flatten().filter(|t| ORDER_TABS.contains(t)).map(str::to_string);
    Ok(OrderLink { instance: instance.to_ascii_lowercase(), chain, seat, tab })
}

#[cfg(test)]
mod tests {
    use super::*;

fn launch_of(link: &str, back: Option<&str>) -> Option<String> {
    let e = link.strip_prefix(lit::PREFIX_LINK_SCHEME)?;
    Some(match back {
        Some(b) => format!("{}{e}{}{}", lit::PREFIX_LAUNCH, lit::LAUNCH_BACK, eravon_terms::form::b64url_encode(b.as_bytes())),
        None => format!("{}{e}", lit::PREFIX_LAUNCH),
    })
}

    fn texts() -> Vec<(String, String)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/link-corpus/texts");
        let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
            .expect("the link corpus texts")
            .flatten()
            .map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read_to_string(e.path()).expect("a text")))
            .collect();
        out.sort();
        assert!(out.len() >= 30, "{}", out.len());
        out
    }

    #[test]
    fn every_link_of_the_corpus_wrapped_in_the_call_form_comes_back_byte_for_byte() {
        let back = "https://shop.example/paid?o=7";
        let mut wrapped = 0;
        for (name, text) in texts() {
            let Some(call) = launch_of(&text, Some(back)) else { continue };
            let s = split(&call);
            assert_eq!(s.link, text, "{name}");
            assert_eq!(s.back, Some(Ok(back.to_string())), "{name}");
            let bare = split(&launch_of(&text, None).expect("same prefix"));
            assert_eq!((bare.link.as_str(), bare.back), (text.as_str(), None), "a call form without back is the plain link: {name}");
            wrapped += 1;
        }
        assert!(wrapped >= 10, "{wrapped}");
    }

    #[test]
    fn a_text_not_in_the_call_form_is_left_as_it_is() {
        for (name, text) in texts() {
            assert_eq!(split(&text), Split { link: text.clone(), back: None, count: None }, "{name}");
        }
        for other in ["", "eravon://open?e=", "ERAVON://launch?e=AAAA&back=aHR0cHM6Ly9h", "eravon://launchx?e=AAAA", " eravon://launch?e=AAAA&back=aHR0cHM6Ly9h", "eravon://nope?x=1 "] {
            assert_eq!(split(other), Split { link: other.to_string(), back: None, count: None }, "{other:?}");
        }
    }

    #[test]
    fn a_bad_return_address_is_named_and_the_link_still_comes_out() {
        let call = |b: &str| format!("{}AAAA{}{b}", lit::PREFIX_LAUNCH, lit::LAUNCH_BACK);
        let link = format!("{}AAAA", lit::PREFIX_LINK_SCHEME);
        assert_eq!(split(&call("")), Split { link: link.clone(), back: Some(Err(E_BACK_EMPTY)), count: None });
        assert_eq!(split(&call("a+b/")), Split { link: link.clone(), back: Some(Err(E_BACK_B64)), count: None });
        assert_eq!(split(&call("A")), Split { link: link.clone(), back: Some(Err(E_BACK_B64)), count: None });
        assert_eq!(split(&call(&eravon_terms::form::b64url_encode(&[0xff, 0xfe]))), Split { link: link.clone(), back: Some(Err(E_BACK_UTF8)), count: None });
        let other = format!("{}AAAA&x=1{}{}&y=2", lit::PREFIX_LAUNCH, lit::LAUNCH_BACK, eravon_terms::form::b64url_encode(b"com.example.shop://paid"));
        assert_eq!(split(&other), Split { link: link.clone(), back: Some(Ok("com.example.shop://paid".into())), count: None }, "unknown parameters are passed over");
        let none = lit::PREFIX_LAUNCH.to_string();
        assert_eq!(split(&none), Split { link: lit::PREFIX_LINK_SCHEME.to_string(), back: None, count: None }, "an empty e reads as a link that is no link");
    }

    #[test]
    fn a_count_rides_on_the_call_form_only_and_any_unreadable_one_is_said_as_such() {
        let link = format!("{}AAAA", lit::PREFIX_LINK_SCHEME);
        let call = |tail: &str| split(&format!("{}AAAA{tail}", lit::PREFIX_LAUNCH));
        assert_eq!(call("").count, None, "no n is one order, as 0.1.5");
        assert_eq!(call("&n=3").count, Some(Ok(3)));
        assert_eq!(call("&n=10").count, Some(Ok(10)));
        let b = eravon_terms::form::b64url_encode(b"https://shop.example/");
        assert_eq!(call(&format!("{}{b}&n=2", lit::LAUNCH_BACK)), Split { link: link.clone(), back: Some(Ok("https://shop.example/".into())), count: Some(Ok(2)) }, "n after back");
        assert_eq!(call(&format!("&n=2{}{b}", lit::LAUNCH_BACK)).count, Some(Ok(2)), "n before back");
        for bad in ["&n=", "&n=0", "&n=11", "&n=03", "&n=-1", "&n=+3", "&n=abc", "&n=2&n=2"] {
            assert_eq!(call(bad), Split { link: link.clone(), back: None, count: Some(Err(E_COUNT_FORM)) }, "victim: a buyer whose page refuses a whole link for a bad quantity: {bad:?}");
        }
        assert_eq!(split(&format!("{}AAAA&n=3", lit::PREFIX_LINK_SCHEME)).count, None, "a plain payment link carries no quantity");
    }

    #[test]
    fn an_order_link_reads_its_four_parts_and_any_form_it_cannot_read_is_named() {
        let a = "0x00000000000000000000000000000000000000ab";
        let ok = |t: &str| order_of(t).expect("an order link").expect("read");
        let l = ok(&format!("eravon://order?i={a}&c=10&seat=seller&tab=messages"));
        assert_eq!(l, OrderLink { instance: a.into(), chain: 10, seat: Some(eravon_store::vault::Seat::Seller), tab: Some("messages".into()) });
        assert_eq!(ok(&format!("eravon://order?i={}&c=10", a.to_ascii_uppercase().replacen("0X", "0x", 1))).instance, a, "an address in capitals reads as the same lower-case address");
        for t in [format!("eravon://order?c=10&tab=fee&i={a}&seat=buyer"), format!("eravon://order?seat=buyer&tab=fee&c=10&i={a}"), format!("eravon://order?tab=fee&i={a}&seat=buyer&c=10")] {
            assert_eq!(ok(&t), OrderLink { instance: a.into(), chain: 10, seat: Some(eravon_store::vault::Seat::Buyer), tab: Some("fee".into()) }, "any order of its parts: {t}");
        }
        assert_eq!(ok(&format!("eravon://order?i={a}&c=10&later=1")).chain, 10, "a part it does not know is passed over");
        let long = format!("eravon://order?i={a}&c=10&x={}", "y".repeat(256 - format!("eravon://order?i={a}&c=10&x=").len()));
        assert_eq!(long.len(), 256);
        assert!(order_of(&long).is_some_and(|r| r.is_ok()), "256 bytes read");
        let bad = [
            "eravon://order?c=10".to_string(),
            format!("eravon://order?i={a}"),
            format!("eravon://order?i={}&c=10", &a[..41]),
            format!("eravon://order?i={}&c=10", &a[2..]),
            format!("eravon://order?i={a}&c=0"),
            format!("eravon://order?i={a}&c=010"),
            format!("eravon://order?i={a}&c=ten"),
            format!("eravon://order?i={a}&c=123456789012345678901"),
            format!("eravon://order?i={a}&i={a}&c=10"),
            format!("eravon://order?i={a}&c=10&seat=judge"),
            format!("eravon://order?i={a}&c=10&seat=buyer&seat=buyer"),
            format!("eravon://order?i={a}&c=10&x=订单"),
            format!("{long}y"),
        ];
        for t in bad {
            assert_eq!(order_of(&t), Some(Err(E_ORDER_LINK_FORM)), "victim: an app that hands over a link Eravon opens as some other order: {t}");
        }
        assert_eq!(ok(&format!("eravon://order?i={a}&c=10&tab=chat")).tab, None, "a tab it does not know opens the overview");
        assert_eq!(ok(&format!("eravon://order?i={a}&c=10&tab=fee&tab=fee")).tab, None, "a tab given twice opens the overview");
        for other in ["eravon://open?e=AAAA", "eravon://launch?e=AAAA", "eravon-receipt:AAAA", "eravon://", "eravon://orderx?i=1"] {
            assert_eq!(order_of(other), None, "{other}");
        }
    }

    #[test]
    fn a_return_address_given_twice_makes_the_text_no_call_form() {
        let b = eravon_terms::form::b64url_encode(b"https://shop.example/");
        let twice = format!("{}AAAA{}{b}{}{b}", lit::PREFIX_LAUNCH, lit::LAUNCH_BACK, lit::LAUNCH_BACK);
        assert_eq!(split(&twice), Split { link: twice.clone(), back: None, count: None });
    }
}
