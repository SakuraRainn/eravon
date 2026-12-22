#![cfg(unix)]

use std::path::PathBuf;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_eravon");

fn text(v: &eravon::json::Value, k: &str) -> String {
    v.member(k).and_then(|x| x.as_str()).unwrap_or_default().to_string()
}

#[test]
fn an_update_verb_with_no_desktop_is_refused_by_its_own_name_and_writes_nothing() {
    let base = if std::env::temp_dir().as_os_str().len() <= 40 { std::env::temp_dir() } else { PathBuf::from("/tmp") };
    let root = base.join(format!("evu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (user, data) = (root.join("u"), root.join("h"));
    for d in [&user, &data] {
        std::fs::create_dir_all(d).expect("dir");
    }
    let verbs: Vec<&str> = eravon_cli::verbs::VERBS.iter().copied().filter(|v| v.contains("update-")).collect();
    assert_eq!(verbs.len(), 14, "check, fetch, cancel, install and the three switches, for each seat");
    for v in verbs {
        let mut args = vec![v, "--data", data.to_str().expect("utf-8"), "--now", "1"];
        if v.contains("settings-update-") {
            args.extend(["--on", "true"]);
        }
        let o = Command::new(BIN).args(&args).current_dir(&root).env(eravon_os::HOME_VAR, &user).env("LANG", "en_US.UTF-8").output().expect("runs");
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_ne!(o.status.code(), Some(0), "{v}: {err}");
        let got = eravon::json::parse(&o.stdout).expect("one answer");
        assert_eq!(text(&got, "downToken"), eravon_cli::deskverbs::E_V_ON_DESKTOP, "{v}: {err}");
    }
    assert_eq!(std::fs::read_dir(&data).expect("data").count(), 0, "nothing written into the data root");
    let _ = std::fs::remove_dir_all(&root);
}
