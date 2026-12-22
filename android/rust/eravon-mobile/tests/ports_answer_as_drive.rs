mod common;

use common::*;
use eravon_literals::json::{read, In};
use std::sync::Arc;

const PAGES: [(&str, &str, &str); 7] = [
    ("home", "home", "buyerHome"),
    ("orders", "orders", "buyerOrders"),
    ("wallet", "wallet", "wallet"),
    ("export", "export", "export"),
    ("queue", "queue", "queue"),
    ("paylink", "paylink", "paylink"),
    ("settings", "settings", "settings"),
];

const SHELL: [&str; 9] = ["seat", "mode", "sheetOpen", "sync", "chains", "links", "write", "routeNow", "wizard"];

fn steps(upto: usize) -> String {
    let mut s = vec![
        format!(r#"{{"do":"set-pin","d":"{PIN}"}}"#),
        format!(r#"{{"do":"set-pin","d":"{PIN}"}}"#),
        r#"{"do":"set-way","to":"http://127.0.0.1:9"}"#.to_string(),
        r#"{"do":"first-label","v":"t"}"#.to_string(),
        format!(r#"{{"do":"cells","w":"{WORDS}"}}"#),
        r#"{"do":"network","test":"on"}"#.to_string(),
        r#"{"do":"role","to":"buyer"}"#.to_string(),
        r#"{"do":"set-lang","v":"en"}"#.to_string(),
        r#"{"do":"set-autolock","on":"on","minutes":"5"}"#.to_string(),
        r#"{"do":"set-every","v":"120"}"#.to_string(),
        r#"{"do":"set-look","v":"dark"}"#.to_string(),
        r#"{"do":"lock"}"#.to_string(),
        format!(r#"{{"do":"pin","d":"{PIN}"}}"#),
        r#"{"do":"unlock"}"#.to_string(),
    ];
    for (to, _, _) in PAGES.iter().take(upto + 1) {
        s.push(format!(r#"{{"do":"page","to":"{to}"}}"#));
    }
    format!(r#"{{"steps":[{}]}}"#, s.join(","))
}

fn same(a: &In, b: &In, at: &str, roots: &[(String, String)], out: &mut Vec<String>) {
    match (a, b) {
        (In::Obj(x), In::Obj(y)) => {
            let keys: std::collections::BTreeSet<&String> = x.iter().map(|(k, _)| k).chain(y.iter().map(|(k, _)| k)).collect();
            for k in keys {
                match (a.get(k), b.get(k)) {
                    (Some(p), Some(q)) => same(p, q, &format!("{at}.{k}"), roots, out),
                    (p, q) => out.push(format!("{at}.{k}: {p:?} / {q:?}")),
                }
            }
        }
        (In::Arr(x), In::Arr(y)) if x.len() == y.len() => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                same(p, q, &format!("{at}[{i}]"), roots, out);
            }
        }
        (In::Str(x), In::Str(y)) => {
            let mut x = x.clone();
            for (phone, desk) in roots {
                x = x.replace(phone.as_str(), desk.as_str());
            }
            if &x != y {
                out.push(format!("{at}: {x:?} / {y:?}"));
            }
        }
        (p, q) if p == q => {}
        (p, q) => out.push(format!("{at}: {p:?} / {q:?}")),
    }
}

#[test]
fn the_phone_ports_answer_each_page_block_as_the_drive_door_does_for_the_same_steps() {
    let r = root("ports");
    let heard = Arc::new(Heard::default());
    let e = start(&r, &heard);
    assert!(ok(&family(&e, &format!(r#"{{"do":"SetPin","pin":"{PIN}","again":"{PIN}"}}"#))));
    settle(&e);
    assert!(ok(&act(&e, "set-way", r#"{"to":"http://127.0.0.1:9"}"#)));
    settle(&e);
    assert!(ok(&family(&e, &format!(r#"{{"do":"ImportIdentity","words":"{WORDS}","label":"t"}}"#))));
    settle(&e);
    assert!(ok(&act(&e, "network", r#"{"test":"on"}"#)));
    settle(&e);
    for (step, args) in [("set-lang", r#"{"v":"en"}"#), ("set-autolock", r#"{"on":"on","minutes":"5"}"#), ("set-every", r#"{"v":"120"}"#), ("set-look", r#"{"v":"dark"}"#)] {
        let a = act(&e, step, args);
        assert!(ok(&a), "{step}: {a:?}");
        settle(&e);
    }
    assert!(ok(&family(&e, r#"{"do":"Lock"}"#)));
    settle(&e);
    assert_eq!(text(&snap(&e, "vault"), "vault"), "locked");
    assert!(ok(&family(&e, &format!(r#"{{"do":"Unlock","pin":"{PIN}"}}"#))));
    settle(&e);
    assert_eq!(text(&snap(&e, "vault"), "vault"), "open");
    let mut phone: Vec<(&str, In)> = Vec::new();
    for (to, page, key) in PAGES {
        assert!(ok(&act(&e, "page", &format!(r#"{{"to":"{to}"}}"#))), "page {to}");
        settle(&e);
        let s = snap(&e, page);
        if !matches!(key, "queue" | "paylink") {
            assert!(matches!(s.get(key), Some(In::Obj(m)) if !m.is_empty()), "{key} is loaded on the phone: {s:?}");
        }
        phone.push((key, s.get(key).cloned().unwrap_or(In::Null)));
    }
    let shown = snap(&e, "home");
    assert!(matches!(shown.get("shown").and_then(|s| s.get("active")).and_then(|a| a.get("figure")), Some(In::Str(x)) if !x.is_empty()), "the home snapshot carries its display words: {shown:?}");
    assert!(matches!(snap(&e, "shell").get("shown").and_then(|s| s.get("title")), Some(In::Str(_))), "the shell snapshot carries the page title");
    let shell = snap(&e, "shell");
    for k in SHELL {
        phone.push((k, shell.get(k).cloned().unwrap_or(In::Null)));
    }

    let exe_dir = |p: &std::path::Path| p.parent().map(|d| d.display().to_string()).unwrap_or_default();
    let mine = exe_dir(&std::env::current_exe().expect("this test"));
    let host = env!("CARGO_BIN_EXE_eravon-mobile-drive");
    let runs: Vec<_> = (0..PAGES.len())
        .map(|i| {
            let d = root(&format!("ports-desk{i}"));
            let script = d.join("script.json");
            std::fs::write(&script, steps(i)).expect("script");
            let child = std::process::Command::new(host)
                .args(["drive", "--data", &d.join("data").display().to_string(), "--script", &script.display().to_string(), "--lang", "zh", "--budget-ms", "30000", "--now", &(now_ms() / 1000).to_string()])
                .env(eravon_os::HOME_VAR, d.join("home"))
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .expect("the drive host runs");
            (d, child)
        })
        .collect();
    let mut diffs = Vec::new();
    let mut blocks = 0;
    for (i, (d, child)) in runs.into_iter().enumerate() {
        let out = child.wait_with_output().expect("the drive host answers");
        assert!(out.status.success(), "{} {}", String::from_utf8_lossy(&out.stderr), String::from_utf8_lossy(&out.stdout));
        let desk = read(&out.stdout).expect("the drive answer is JSON");
        let roots = vec![(r.join("data").display().to_string(), d.join("data").display().to_string()), (r.join("home").display().to_string(), d.join("home").display().to_string()), (mine.clone(), exe_dir(std::path::Path::new(host)))];
        let (_, _, key) = PAGES[i];
        let mut check = vec![(key, phone.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()).unwrap_or(In::Null))];
        if i + 1 == PAGES.len() {
            check.extend(SHELL.iter().map(|k| (*k, shell.get(k).cloned().unwrap_or(In::Null))));
        }
        for (k, v) in check {
            blocks += 1;
            same(&v, desk.get(k).unwrap_or(&In::Null), k, &roots, &mut diffs);
        }
        let _ = std::fs::remove_dir_all(&d);
    }
    assert!(diffs.is_empty(), "{blocks} blocks, {} differences:\n{}", diffs.len(), diffs.join("\n"));
    let _ = std::fs::remove_dir_all(&r);
}
