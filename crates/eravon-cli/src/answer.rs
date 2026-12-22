use eravon_literals::json::Out;

use crate::fault::Fault;

pub const EXIT_OK: u8 = 0;
pub const EXIT_MISUSE: u8 = 2;

pub fn ok(mut members: Vec<(&'static str, Out)>) -> Out {
    members.push(("ok", Out::B(true)));
    Out::O(members)
}

pub fn refuse(e: &Fault) -> Out {
    refused(e.name(), e.detail(), e.extra())
}

pub fn refuse_with(e: &Fault, members: Vec<(&'static str, Out)>) -> Out {
    let mut m = e.extra();
    m.extend(members.into_iter().filter(|(k, _)| !m.iter().any(|(x, _)| x == k)).collect::<Vec<_>>());
    refused(e.name(), e.detail(), m)
}

pub const E_SOME_UNDONE: &str = "E_SOME_UNDONE";

pub fn undone(layer: &'static str, undone: &[(String, String, String)], members: Vec<(&'static str, Out)>) -> Out {
    let one = undone.first().map(|(_, token, _)| token.clone()).filter(|t| undone.iter().all(|(_, x, _)| x == t));
    let stop = match (undone, one) {
        ([(_, token, why)], _) => Fault::Down { layer, token: token.clone(), why: why.clone() },
        (_, Some(token)) => Fault::Down { layer, token, why: undone.iter().map(|(what, _, why)| format!("{what}:{why}")).collect::<Vec<_>>().join(", ") },
        _ => Fault::Down { layer, token: E_SOME_UNDONE.to_string(), why: undone.iter().map(|(what, token, _)| format!("{what}:{token}")).collect::<Vec<_>>().join(", ") },
    };
    refuse_with(&stop, members)
}

pub fn refused(token: &str, detail: String, members: Vec<(&'static str, Out)>) -> Out {
    let mut m: Vec<(&'static str, Out)> = members.into_iter().filter(|(k, _)| !matches!(*k, "detail" | "ok" | "reason" | "token")).collect();
    m.push(("detail", Out::S(detail)));
    m.push(("ok", Out::B(false)));
    m.push(("token", Out::S(token.to_string())));
    Out::O(m)
}

pub fn answer<T>(r: Result<T, Fault>, f: impl FnOnce(T) -> Out) -> Out {
    match r {
        Ok(v) => f(v),
        Err(e) => refuse(&e),
    }
}

pub fn strs<S: AsRef<str>>(xs: impl IntoIterator<Item = S>) -> Out {
    Out::A(xs.into_iter().map(|x| Out::S(x.as_ref().to_string())).collect())
}

pub fn hex(b: &[u8]) -> String {
    let mut s = String::with_capacity(2 + b.len() * 2);
    s.push_str("0x");
    for x in b {
        s.push_str(&format!("{x:02x}"));
    }
    s
}
