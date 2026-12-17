#![forbid(unsafe_code)]

mod stand;
mod tls;

use eravon_casepost::json::{self, Value};
use eravon_casepost::letter::{Line, Type};
use std::io::Read as _;

fn flag(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}

fn list(args: &[String], name: &str) -> Vec<String> {
    flag(args, name).map(|v| v.split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect()).unwrap_or_default()
}

fn out(v: Value) {
    println!("{}", json::wire(&v));
}

fn fail(name: &str, detail: &str) -> ! {
    out(Value::Obj(vec![("ok".into(), Value::Bool(false)), ("name".into(), Value::s(name)), ("detail".into(), Value::s(detail))]));
    std::process::exit(1)
}

fn serve(args: &[String]) {
    let k = stand::Knobs {
        auth_wraps: args.iter().any(|a| a == "--auth-wraps"),
        max_message: flag(args, "--max-message").and_then(|v| v.parse().ok()),
        need_agent: args.iter().any(|a| a == "--need-agent"),
        media_only: args.iter().any(|a| a == "--media-only"),
        files_max: flag(args, "--files-max").and_then(|v| v.parse().ok()),
        files_keys: list(args, "--files-keys"),
        swap_bytes: args.iter().any(|a| a == "--swap-bytes"),
        gone: args.iter().any(|a| a == "--gone"),
        slow_ms: flag(args, "--slow-ms").and_then(|v| v.parse().ok()).unwrap_or(0),
        refuse_to: Default::default(),
        files_ms: Default::default(),
        tls: if args.iter().any(|a| a == "--https") { tls::on().unwrap_or_else(|e| fail("stand: --https", &e)) } else { stand::Tls::default() },
        pace_ms: flag(args, "--pace-ms").and_then(|v| v.parse().ok()).unwrap_or(0),
        get_keys: list(args, "--get-keys"),
    };
    if let Some(at) = flag(args, "--roots-out") {
        std::fs::write(&at, stand::root_pem()).unwrap_or_else(|e| fail("stand: --roots-out", &e.to_string()));
    }
    if let Some(file) = flag(args, "--slow-file") {
        let ms = k.files_ms.clone();
        std::thread::spawn(move || loop {
            let now = std::fs::read_to_string(&file).ok().and_then(|t| t.trim().parse::<u64>().ok()).unwrap_or(0);
            ms.store(now, std::sync::atomic::Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(200));
        });
    }
    if let Some(file) = flag(args, "--refuse-file") {
        let to = k.refuse_to.clone();
        std::thread::spawn(move || loop {
            let now: Vec<String> = std::fs::read_to_string(&file).unwrap_or_default().split_whitespace().map(str::to_string).collect();
            *to.lock().unwrap_or_else(|p| p.into_inner()) = now;
            std::thread::sleep(std::time::Duration::from_millis(200));
        });
    }
    let r = stand::start(&k).unwrap_or_else(|e| fail("stand: start", &e.to_string()));
    println!("relay {}", r.relay);
    println!("files {}", r.files);
    let mut sink = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut sink);
}

fn judge(args: &[String]) {
    let verb = args.get(2).cloned().unwrap_or_default();
    let identity = flag(args, "--identity").and_then(|h| eravon_casepost::hexs::fixed::<32>(h.trim_start_matches("0x"))).unwrap_or_else(|| fail("stand: arguments", "--identity <64 hex>"));
    let desk = stand::judge::Desk {
        identity,
        directory: list(args, "--directory"),
        inbox: list(args, "--inbox"),
        files: list(args, "--files"),
        now: flag(args, "--now").and_then(|v| v.parse().ok()).unwrap_or_else(stand::now),
    };
    if desk.files.iter().any(|f| f.starts_with("https://localhost:")) {
        eravon_net::drive_trust_root(stand::ROOT_DER);
    }
    let reading = || {
        let path = flag(args, "--reading").unwrap_or_else(|| fail("stand: arguments", "--reading <file>"));
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| fail("stand: arguments", &e.to_string()));
        stand::judge::reading_of(&text).unwrap_or_else(|| fail("stand: arguments", "the reading file does not read"))
    };
    let done = |r: Result<Value, eravon_casepost::Refusal>| match r {
        Ok(v) => out(Value::Obj(vec![("ok".into(), Value::Bool(true)), ("answer".into(), v)])),
        Err(e) => fail(e.name, &e.detail),
    };
    let pick = |r: &eravon_casepost::member::Reading| {
        let id = flag(args, "--letter").unwrap_or_else(|| fail("stand: arguments", "--letter <id>"));
        let kept = desk.pull(r).unwrap_or_else(|e| fail(e.name, &e.detail));
        kept.into_iter().find(|k| k.letter.event.id_hex() == id).unwrap_or_else(|| fail("stand: no such letter", &id))
    };
    match verb.as_str() {
        "setup" => done(desk.setup(flag(args, "--open").as_deref() != Some("false"))),
        "find" => done(Ok(desk.find(&flag(args, "--address").unwrap_or_else(|| fail("stand: arguments", "--address <0x…>"))))),
        "pull" => {
            let r = reading();
            done(desk.pull(&r).map(|v| Value::Arr(v.iter().map(stand::judge::kept_value).collect())))
        }
        "fetch" => {
            let r = reading();
            let k = pick(&r);
            let dir = flag(args, "--out").unwrap_or_else(|| fail("stand: arguments", "--out <dir>"));
            done(desk.fetch(&k, std::path::Path::new(&dir)).map(Value::Arr))
        }
        "receipt" => {
            let r = reading();
            let k = pick(&r);
            done(desk.send(&r, &k.letter.line.clone(), Type::Receipt, "", Some(&k), None, None))
        }
        "send" => {
            let r = reading();
            let line = flag(args, "--line").and_then(|l| Line::of(&l)).unwrap_or_else(|| fail("stand: arguments", "--line group|0x…"));
            let odd = if args.iter().any(|a| a == "--stranger") { stand::judge::Odd::Stranger } else { stand::judge::Odd::None };
            done(desk.send_as(&r, &line, Type::Note, &flag(args, "--text").unwrap_or_default(), None, None, None, odd))
        }
        "sendfile" => {
            let r = reading();
            let line = flag(args, "--line").and_then(|l| Line::of(&l)).unwrap_or_else(|| fail("stand: arguments", "--line group|0x…"));
            let path = flag(args, "--file").unwrap_or_else(|| fail("stand: arguments", "--file <path>"));
            let plain = std::fs::read(&path).unwrap_or_else(|e| fail("stand: arguments", &e.to_string()));
            let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let how = match flag(args, "--wrong").as_deref() {
                Some("key") => stand::judge::Wrong::Key,
                Some("ox") => stand::judge::Wrong::Ox,
                _ => stand::judge::Wrong::None,
            };
            done(desk.send_as(&r, &line, Type::File, "", None, None, None, stand::judge::Odd::File(name, plain, how)))
        }
        "added" => {
            let r = reading();
            done(desk.send(&r, &Line::Group, Type::Added, "", None, flag(args, "--manifest"), Some(flag(args, "--class").unwrap_or_else(|| "judge".into()))))
        }
        "close" | "open" => {
            let r = reading();
            done(desk.send(&r, &Line::Group, if verb == "close" { Type::Closed } else { Type::Opened }, "", None, None, None))
        }
        _ => fail("stand: arguments", "judge setup|find|pull|fetch|receipt|send|sendfile|added|close|open"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("serve") => serve(&args),
        Some("judge") => judge(&args),
        _ => fail("stand: arguments", "casepost-stand serve [knobs] | judge <verb> --identity … --directory … --inbox … --files …"),
    }
}
