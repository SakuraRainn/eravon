use eravon_literals::json::Out;

use crate::house::i18n::{get, Key, Lang};
use crate::house::seller::Said;

pub fn s(x: impl Into<String>) -> Out {
    Out::S(x.into())
}

pub fn opt(x: Option<String>) -> Out {
    x.map_or(Out::Null, Out::S)
}

pub fn obj(mut m: Vec<(&'static str, Out)>) -> Out {
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

pub fn pairs(rows: &[(String, String)]) -> Out {
    Out::A(rows.iter().map(|(k, v)| Out::A(vec![s(k.clone()), s(v.clone())])).collect())
}

pub fn amount(a: &(String, String)) -> Out {
    obj(vec![("shown", s(a.0.clone())), ("whole", s(a.1.clone()))])
}

pub fn err_box(lang: Lang, head: Key, next: Key, e: &Said) -> Out {
    obj(vec![("head", s(get(lang, head).0)), ("next", s(get(lang, next).0)), ("raw", s(crate::house::shown::said::raw_of(&e.name, &e.detail))), ("rawTitle", s(get(lang, Key::U3RawError).0))])
}

pub fn refusal_box(lang: Lang, head: &str, e: &Said) -> Out {
    obj(vec![("head", s(head)), ("next", s(String::new())), ("raw", s(crate::house::shown::said::raw_of(&e.name, &e.detail))), ("rawTitle", s(get(lang, Key::U3RawError).0))])
}

pub fn line_of(lang: Lang, e: &Said) -> String {
    crate::house::refusal::line(lang, &e.name, &e.detail)
}

pub fn section<T>(lang: Lang, v: &Option<Result<T, Said>>, syncing: bool) -> Out {
    match v {
        None => obj(vec![("state", s("loading"))]),
        Some(Ok(_)) => obj(vec![("state", s("ok"))]),
        Some(Err(e)) if crate::house::shown::order::unread(&e.name) && syncing => obj(vec![("state", s("loading"))]),
        Some(Err(e)) if crate::house::shown::order::unread(&e.name) => obj(vec![("state", s("unread")), ("said", s(crate::house::shown::order::unread_word(false)))]),
        Some(Err(e)) => obj(vec![("box", err_box(lang, Key::SyncNever, crate::house::sync::unsynced_next(e), e)), ("state", s("error"))]),
    }
}

pub fn key_row(act: &str, label: String, enabled: bool, why: &str) -> Out {
    obj(vec![("act", s(act)), ("enabled", Out::B(enabled)), ("label", s(label)), ("why", s(if enabled { String::new() } else { why.to_string() }))])
}

pub fn said(lang: Lang, x: &Said) -> Out {
    let f = crate::house::shown::said::face(lang, x, "");
    let fee_chain = eravon_cli::send::fee_gap(&x.detail).and_then(|g| g.chain).map_or(Out::Null, Out::N);
    obj(vec![("bad", Out::B(f.bad)), ("detail", s(f.detail)), ("feeChain", fee_chain), ("head", s(f.head)), ("next", s(f.next))])
}

pub fn said_opt(lang: Lang, x: Option<&Said>) -> Out {
    x.map_or(Out::Null, |x| said(lang, x))
}
