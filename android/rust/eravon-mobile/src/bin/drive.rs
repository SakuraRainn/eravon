#![forbid(unsafe_code)]

use std::process::ExitCode;

use app::house::drive::{self, Run};
use app::house::i18n::{self, Lang};
use app::house::seam;
use eravon_literals::json::{write, Out};
use eravon_literals::misuse::Misuse;
use eravon_literals::schema::{Arg, Verb, T_ARR, T_INT, T_PATH, T_STR};

const EXIT_MISUSE: u8 = 2;
const FILE_BOUND: u64 = 16 * 1024 * 1024;
const BIN: &str = "eravon-app";
const C_CHAIN: &str = "eravon.chain/1 · 端点与三分法闭集(E_CHAIN_USAGE · E_CHAIN_TRANSPORT · E_CHAIN_ENDPOINT · E_CHAIN_EXECUTION · E_CHAIN_DISAGREE · E_CHAIN_WRONG)";

const SCENE: &[Arg] = &[
    Arg::need("--data", T_PATH),
    Arg::need("--script", T_PATH),
    Arg::opt("--lang", T_STR),
    Arg::opt("--budget-ms", T_INT),
    Arg::opt("--now", T_INT),
    Arg::opt("--registry", T_ARR),
    Arg::opt("--home", T_PATH),
    Arg::opt("--passcode", T_STR),
    Arg::opt("--zone-offset", T_STR),
];

const VERBS: &[Verb] = &[Verb::new(seam::V_DRIVE, SCENE, &["E_APP_SCRIPT"], &[C_CHAIN])];

fn main() -> ExitCode {
    eravon_ui::trace::install(eravon_literals::trace::mark_code);
    let Some(args) = std::env::args_os().skip(1).map(|a| a.into_string().ok()).collect::<Option<Vec<String>>>() else {
        return misuse(&Misuse::not_text());
    };
    eravon_literals::misuse::keep_arguments(&args);
    eravon_literals::trace::entry(BIN, app::house::mark::FEATURE, args.first().map(String::as_str).unwrap_or(""));
    eravon_scan::evidence::keep_blocks_on_machine();
    eravon_scan::judged::keep_by(|| app::chainx::sealed_room().map(|r| r as std::sync::Arc<eravon_scan::judged::Room>));
    app::own::update_host_taken();
    let verb = args.first().map(String::as_str);
    if verb != Some(seam::V_DRIVE) {
        return misuse(&Misuse::verb(verb));
    }
    match answer(&args[1..]) {
        Ok(v) => {
            print(&v);
            ExitCode::from(eravon_literals::schema::exit_of(&v))
        }
        Err(m) => misuse(&m),
    }
}

fn misuse(m: &Misuse) -> ExitCode {
    m.say(BIN);
    ExitCode::from(EXIT_MISUSE)
}

fn print(v: &Out) {
    use std::io::Write;
    let out = std::io::stdout();
    let mut h = out.lock();
    if h.write_all(&eravon_literals::echo::scrub(&write(v))).is_err() || h.flush().is_err() {
        std::process::exit(EXIT_MISUSE as i32);
    }
}

fn refuse(token: &str, detail: String) -> Out {
    Out::O(vec![("detail", Out::S(detail)), ("ok", Out::B(false)), ("token", Out::S(token.to_string()))])
}

fn bad_lang(given: &str) -> Misuse {
    Misuse::bad("--lang", given, eravon_literals::misuse::said("要是 zh 或 en", "zh or en"))
}

fn one<'a>(pairs: &'a [(String, String)], k: &str) -> Option<&'a str> {
    pairs.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
}

fn read_bounded(path: &str) -> Result<Vec<u8>, Misuse> {
    let m = std::fs::metadata(path).map_err(|_| Misuse::unreadable(path, eravon_literals::misuse::UNREADABLE))?;
    if !m.is_file() || m.len() > FILE_BOUND {
        return Err(Misuse::unreadable(path, eravon_literals::misuse::TOO_BIG));
    }
    std::fs::read(path).map_err(|_| Misuse::unreadable(path, eravon_literals::misuse::UNREADABLE))
}

fn zone_probe(pairs: &[(String, String)]) -> Result<(), Misuse> {
    let Some(v) = one(pairs, "--zone-offset") else { return Ok(()) };
    let p = if v == "unread" {
        eravon_orders::when::Probe::Unread
    } else {
        eravon_orders::when::Probe::Offset(v.parse::<i64>().map_err(|_| Misuse::bad("--zone-offset", v, eravon_literals::misuse::said("要是秒数(东为正)或 unread", "seconds (east positive) or unread")))?)
    };
    eravon_orders::when::inject(p);
    Ok(())
}

fn answer(args: &[String]) -> Result<Out, Misuse> {
    let pairs = eravon_literals::schema::read_pairs(args)?;
    eravon_literals::schema::form_gate(VERBS, seam::V_DRIVE, &pairs)?;
    let data = one(&pairs, "--data").ok_or_else(|| Misuse::missing("--data"))?.to_string();
    let script = one(&pairs, "--script").ok_or_else(|| Misuse::missing("--script"))?.to_string();
    let lang = match one(&pairs, "--lang") {
        None => Lang::Zh,
        Some(l) => i18n::lang_of(l).ok_or_else(|| bad_lang(l))?,
    };
    let budget_ms: u64 = match one(&pairs, "--budget-ms") {
        None => 4000,
        Some(s) => s.parse().map_err(|_| Misuse::not_int("--budget-ms", s))?,
    };
    let now: u64 = match one(&pairs, "--now") {
        None => 0,
        Some(s) => s.parse().map_err(|_| Misuse::not_int("--now", s))?,
    };
    let bytes = read_bounded(&script)?;
    let registries: Vec<String> = pairs.iter().filter(|(a, _)| a == "--registry").map(|(_, v)| v.clone()).collect();
    let home = one(&pairs, "--home").unwrap_or_default().to_string();
    let passcode = one(&pairs, "--passcode").map(str::to_string);
    zone_probe(&pairs)?;
    let r = Run { data: &data, lang, budget_ms, now, door_tallied: Default::default(), registries, home, passcode };
    if let Err(e) = drive::watch(budget_ms, |said| {
        let v = refuse("E_APP_SCRIPT", said);
        print(&v);
        std::process::exit(i32::from(eravon_literals::schema::exit_of(&v)));
    }) {
        return Ok(refuse("E_APP_SCRIPT", e));
    }
    match drive::run(&bytes, &r) {
        Err(e) => Ok(refuse("E_APP_SCRIPT", e)),
        Ok(d) => {
            let mut rows = drive::rows(&d);
            rows.push(("ok", Out::B(true)));
            rows.sort_by(|a, b| a.0.cmp(b.0));
            Ok(Out::O(rows))
        }
    }
}
