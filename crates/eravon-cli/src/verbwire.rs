use crate::args::Args;
use crate::codes::{Exit, Reason};
use crate::out::{self, Answer, Subject};
use crate::seam;
use crate::shared::Flags;
use eravon_literals::json::Out;
use eravon_literals::misuse::Misuse;

fn seats() -> [(&'static str, &'static [&'static str]); 2] {
    [(seam::SEAT_SELLER, seam::SELLER_VERBS), (seam::SEAT_BUYER, seam::BUYER_VERBS)]
}

pub fn split(name: &str) -> Option<(&'static str, &'static str)> {
    seats().into_iter().find_map(|(seat, verbs)| {
        let rest = name.strip_prefix(seat)?.strip_prefix('-')?;
        verbs.iter().find(|v| **v == rest).map(|v| (seat, *v))
    })
}

pub const SHARED: &[&str] = &["data", "now", "writer", "endpoint", "log-index", "table", "roots", "proxy", "rest-keys", "chain", "logic", "passcode"];
pub const SENDING: &[&str] = &["data", "now", "writer", "endpoint", "log-index", "table", "roots", "proxy", "rest-keys", "chain", "logic", "passcode", "send", "wait", "gas-limit", "max-fee", "priority-fee"];
pub const WEB: &[&str] = &["data", "now", "writer", "passcode"];
pub const LOCAL: &[&str] = &["data", "now", "writer", "endpoint", "log-index", "table", "roots", "proxy", "rest-keys", "chain", "logic"];
pub const HOME_NODES: &[&str] = &["data", "now", "writer", "roots", "proxy", "rest-keys", "chain", "logic", "passcode"];
pub const DESK: &[&str] = &["data", "now", "writer", "endpoint", "table", "roots", "proxy", "rest-keys", "chain", "logic", "passcode"];
pub const DESK_SENDING: &[&str] = &["data", "now", "writer", "endpoint", "table", "roots", "proxy", "rest-keys", "chain", "logic", "passcode", "send", "wait", "gas-limit", "max-fee", "priority-fee"];

pub fn run(a: &Args) -> Answer {
    let (seat, verb) = split(a.verb()).unwrap_or_else(|| out::misuse(Reason::Args, Subject::Placed { at: 1, bytes: a.verb().len() }, out::Said::NotAVerb));
    let argv: Vec<String> = std::env::args_os().skip(1).map(|x| x.to_string_lossy().into_owned()).collect();
    eravon_literals::misuse::keep_arguments(&argv);
    if crate::deskops::web::by_hand(verb) && !argv.iter().any(|x| x == "--passcode") {
        if let Some(data) = a.one("data") {
            return crate::desk::ask(&at_the_desktop(&argv, &data));
        }
    }
    let argv = keyed(a, argv);
    let feature = match seat {
        seam::SEAT_BUYER => eravon_literals::trace::Feature::V2,
        _ => eravon_literals::trace::Feature::V1,
    };
    eravon_literals::trace::entry("eravon", feature, a.verb());
    eravon_scan::evidence::keep_blocks_on_machine();
    let mut f = Flags::read(argv.get(1..).unwrap_or_default()).unwrap_or_else(|m| misused(m, &argv));
    f.own_chain = crate::schema::chain_is_own(verb);
    f.pick = crate::schema::pick_of(seat, verb);
    f.all_kinds = crate::schema::all_kinds(verb);
    f.lays_seat = crate::schema::lays_seat(verb);
    f.web = crate::deskops::web::by_hand(verb);
    unsaid_secrets(&f);
    judge(seat, verb, &f).unwrap_or_else(|m| misused(m, &argv));
    crate::home::run_signs(crate::schema::signs(seat, verb, f.pairs()));
    let v = match seat {
        seam::SEAT_SELLER => crate::seller::run(verb, &f),
        _ => crate::buyer::run(verb, &f),
    };
    match v {
        Ok(v) => match crate::home::desktop_holds(&v) {
            Some(f) => answer_of(&crate::answer::refuse(&f)),
            None => answer_of(&v),
        },
        Err(m) => misused(m, &argv),
    }
}

fn at_the_desktop(argv: &[String], data: &str) -> Args {
    let mut out: Vec<std::ffi::OsString> = argv.iter().take(1).map(Into::into).collect();
    for pair in argv.get(1..).unwrap_or_default().chunks(2) {
        if !["--data", "--passcode-file"].contains(&pair[0].as_str()) {
            out.extend(pair.iter().map(std::ffi::OsString::from));
        }
    }
    out.extend([format!("--{}", crate::verbs::HOME_FLAG).into(), data.into()]);
    Args::read(out)
}

fn keyed(a: &Args, argv: Vec<String>) -> Vec<String> {
    if a.one("key").is_none() && a.one(crate::args::KEY_FILE).is_none() {
        return argv;
    }
    let k = a.key("key");
    let file = format!("--{}", crate::args::KEY_FILE);
    let mut out = Vec::with_capacity(argv.len());
    let mut it = argv.into_iter();
    while let Some(x) = it.next() {
        if x == "--key" || x == file {
            it.next();
            out.extend(["--key".to_string(), eravon::hexfmt::encode(&k)]);
            continue;
        }
        out.push(x);
    }
    out
}

const SECRET_SAID_FROM: usize = 8;

fn unsaid_secrets(f: &Flags) {
    let in_text = |q: String| q.replace('\\', "\\\\").replace('"', "\\\"");
    for name in eravon_literals::schema::SECRET_FLAGS {
        for v in f.many(&format!("--{name}")) {
            let said = format!("({} bytes)", v.len());
            if !v.is_empty() {
                eravon_literals::echo::hide(&in_text(format!("{v:?}")), &in_text(format!("{said:?}")));
            }
            if v.trim().len() >= SECRET_SAID_FROM {
                eravon_literals::echo::hide(&v, &said);
            }
        }
    }
}

const INPUT_FILES: [&str; 6] = ["--block", "--draft-file", "--file", "--listing", "--manifest-file", "--terms"];

fn readable_file(path: &str) -> bool {
    std::fs::File::open(path).and_then(|x| x.metadata()).is_ok_and(|m| m.is_file())
}

pub fn judge(seat: &str, verb: &str, f: &Flags) -> Result<(), Misuse> {
    crate::schema::path_gate(seat, verb, f.pairs())?;
    for (k, v) in f.pairs() {
        if INPUT_FILES.contains(&k.as_str()) && !v.is_empty() && !readable_file(v) {
            return Err(Misuse::unreadable(v, eravon_literals::misuse::UNREADABLE));
        }
    }
    eravon_literals::schema::one_form(f.pairs())?;
    if let Some(p) = f.one("--proxy") {
        if eravon_chain::transport::choice_of(p).is_err() {
            use eravon_literals::misuse::{Reason, Subject, PROXY};
            return Err(Misuse::new(Reason::Args, Subject::flag("--proxy"), PROXY));
        }
    }
    crate::shared::ctx_shape(f)?;
    Ok(())
}

pub fn answer_of(v: &Out) -> Answer {
    answer_bytes(&eravon_literals::json::write(v), eravon_literals::schema::exit_of(v))
}

pub fn answer_bytes(bytes: &[u8], code: u8) -> Answer {
    let exit = match code {
        0 => Exit::Affirmed,
        3 => Exit::Partial,
        4 => Exit::Unanswered,
        _ => Exit::Denied,
    };
    match eravon::json::parse(bytes) {
        Ok(value) if exit == Exit::Unanswered => unanswered_as_is(family_form(value)),
        Ok(value) => out::verbatim(exit, family_form(value)),
        Err(_) => out::unanswered(Reason::Desktop, vec![(crate::codes::Key::Detail, out::s(crate::codes::Door::Broken.as_str()))]),
    }
}

fn family_form(v: eravon::json::Value) -> eravon::json::Value {
    use eravon::json::Value;
    let Value::Obj(mut ms) = v else { return v };
    let refused = ms.iter().any(|(k, x)| k == "ok" && matches!(x, Value::Bool(false)));
    if refused && !ms.iter().any(|(k, _)| k == "reason") {
        if let Some(m) = ms.iter_mut().find(|(k, _)| k == "token") {
            m.0 = crate::codes::Key::Reason.as_str().to_string();
        }
    }
    Value::Obj(ms)
}

pub(crate) fn misused(m: Misuse, argv: &[String]) -> ! {
    let (reason, subject) = misuse_parts(&m, argv);
    let said = m.said();
    out::misuse(reason, subject, out::Said::Words(said.zh, said.en))
}

pub(crate) fn misuse_parts(m: &Misuse, argv: &[String]) -> (Reason, Subject) {
    use eravon_literals::misuse::{Reason as R, Subject as S};
    let reason = match m.reason() {
        R::Args => Reason::Args,
        R::Unreadable => Reason::Unreadable,
        R::Key => Reason::Key,
    };
    let subject = match m.subject() {
        S::Program => Subject::Program,
        S::Flags(names) => Subject::Flags(names.iter().map(|n| n.trim_start_matches("--")).collect()),
        S::Placed { at, bytes } => match argv.get(at.wrapping_sub(1)).and_then(|x| x.strip_prefix("--")).and_then(crate::verbs::flag_named) {
            Some(name) => Subject::flag(name),
            None => Subject::Placed { at: *at, bytes: *bytes },
        },
        S::Unplaced { bytes } => Subject::Unplaced { bytes: *bytes },
    };
    (reason, subject)
}

pub fn scrub(bytes: Vec<u8>) -> Vec<u8> {
    eravon_literals::echo::scrub(&bytes)
}



#[cfg(test)]
mod tests {
    #[test]
    fn a_read_refused_by_the_limit_on_questions_leaves_with_four_and_says_the_limit_on_stderr() {
        let over = eravon_chain::fault::Fault::OverAsks(String::new()).name();
        let line = crate::out::over_asks_line();
        let (what, next) = (eravon_glue::book::OVER_ASKS_WORDS, eravon_glue::book::OVER_ASKS_NEXT_WORDS);
        assert!(line.contains(crate::out::say(what.0, what.1)) && line.contains(crate::out::say(next.0, next.1)), "{line}");
        let a = super::answer_bytes(format!(r#"{{"ok":false,"token":"{over}","detail":"eth_getLogs OVER_ASKS 256"}}"#).as_bytes(), 4);
        assert_eq!((a.exit.code(), a.told.as_deref()), (4, Some(line.as_str())));
        let other = super::answer_bytes(br#"{"ok":false,"token":"E_CHAIN_TRANSPORT","detail":"connect refused"}"#, 4);
        assert_eq!(other.exit.code(), 4);
        assert_ne!(other.told.as_deref(), Some(line.as_str()), "another refusal does not say the limit");
    }

    #[test]
    fn a_read_the_log_index_did_not_serve_leaves_with_four_and_says_what_to_do_on_stderr() {
        let name = eravon_chain::fault::Fault::LogIndex(String::new()).name();
        let line = super::log_index_line();
        let (what, next) = (eravon_glue::book::LOG_INDEX_WORDS, eravon_glue::book::LOG_INDEX_NEXT_WORDS);
        assert!(line.contains(crate::out::say(what.0, what.1)) && line.contains(crate::out::say(next.0, next.1)), "{line}");
        let a = super::answer_bytes(format!(r#"{{"ok":false,"token":"{name}","detail":"http://127.0.0.1:1 LOG_INDEX eth_getLogs HTTP_503"}}"#).as_bytes(), 4);
        assert_eq!((a.exit.code(), a.told.as_deref()), (4, Some(line.as_str())), "victim: one told nothing on stderr, or told to change nodes, while the log index node failed");
        assert_ne!(a.told.as_deref(), Some(crate::out::over_asks_line().as_str()));
    }
}

fn over_asks_in(value: &eravon::json::Value) -> bool {
    named_in(value, eravon_chain::fault::Fault::OverAsks(String::new()).name())
}

fn log_index_in(value: &eravon::json::Value) -> bool {
    named_in(value, eravon_chain::fault::Fault::LogIndex(String::new()).name())
}

fn named_in(value: &eravon::json::Value, name: &str) -> bool {
    let named = [crate::codes::Key::Reason, crate::codes::Key::Token].iter().any(|k| value.member(k.as_str()).and_then(eravon::json::Value::as_str) == Some(name));
    named || value.member(crate::codes::Key::Detail.as_str()).and_then(eravon::json::Value::as_str).and_then(crate::fault::down_of).is_some_and(|(_, token, _)| token == name)
}

pub fn log_index_line() -> String {
    let (what, next) = (eravon_glue::book::LOG_INDEX_WORDS, eravon_glue::book::LOG_INDEX_NEXT_WORDS);
    format!("{} {}", crate::out::say(what.0, what.1), crate::out::say(next.0, next.1))
}

pub(crate) fn unanswered_as_is(value: eravon::json::Value) -> crate::out::Answer {
    let asked = value.member(crate::codes::Key::Detail.as_str()).and_then(eravon::json::Value::as_str).and_then(eravon_chain::rpc::proxy_credentials_of);
    let over = over_asks_in(&value);
    let unindexed = log_index_in(&value);
    let a = crate::out::verbatim(crate::codes::Exit::Unanswered, value);
    match asked {
        Some(true) => a.telling(crate::out::Said::ProxyCredentialsRefused.text().to_string()),
        Some(false) => a.telling(crate::out::Said::ProxyCredentialsMissing.text().to_string()),
        None if over => a.telling(crate::out::over_asks_line()),
        None if unindexed => a.telling(log_index_line()),
        None => match eravon_chain::rpc::script_trouble_last() {
            Some(x) => a.telling(crate::out::script_line(x)),
            None => a,
        },
    }
}
