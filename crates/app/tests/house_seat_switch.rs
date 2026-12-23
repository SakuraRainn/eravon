use std::path::{Path, PathBuf};
use std::process::Command;

const PIN: &str = "Qw7Rt2Lp";
const NOW: &str = "1758412800";

struct Bench {
    root: PathBuf,
    data: PathBuf,
    home: PathBuf,
}

impl Bench {
    fn new(tag: &str) -> Bench {
        let root = std::env::temp_dir().join(format!("ev-seat-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (data, home) = (root.join("data"), root.join("home"));
        std::fs::create_dir_all(&data).expect("data root");
        std::fs::create_dir_all(&home).expect("home");
        Bench { root, data, home }
    }

    fn drive(&self, tag: &str, steps: &str, unlocked: bool) -> (Option<i32>, String) {
        let script = self.root.join(format!("{tag}.json"));
        std::fs::write(&script, format!("{{\"steps\":[{steps}]}}")).expect("script");
        let mut args = vec!["drive".to_string(), "--data".into(), self.data.display().to_string(), "--script".into(), script.display().to_string(), "--now".into(), NOW.into()];
        if unlocked {
            args.extend(["--passcode".to_string(), PIN.to_string()]);
        }
        let out = Command::new(env!("CARGO_BIN_EXE_eravon-app")).args(&args).env(eravon_os::HOME_VAR, &self.home).output().expect("the binary runs");
        (out.status.code(), String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn first_run(&self) {
        let steps = format!(
            r#"{{"do":"first"}},{{"do":"set-pin","d":"{PIN}"}},{{"do":"set-pin","d":"{PIN}"}},{{"do":"set-way","to":"http://127.0.0.1:9"}},{{"do":"way","w":"gen"}},{{"do":"reveal"}},{{"do":"verify"}},{{"do":"answer"}},{{"do":"role","to":"seller"}},{{"do":"payout"}}"#
        );
        let (code, out) = self.drive("first", &steps, false);
        assert_eq!(code, Some(0), "the first run: {out}");
    }

    fn identities(&self) -> Vec<(String, bool)> {
        let (code, out) = self.drive("menu", r#"{"do":"id-open"}"#, true);
        assert_eq!(code, Some(0), "the menu opens: {out}");
        rows(&out)
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn rows(answer: &str) -> Vec<(String, bool)> {
    let v = eravon::json::parse_tests_1_3(answer.as_bytes()).expect("the answer is JSON");
    let Some(eravon::json::Value::Arr(rows)) = v.member("idMenu").and_then(|m| m.member("rows")) else { panic!("no menu rows: {answer}") };
    rows.iter()
        .map(|r| {
            let address = match r.member("address") {
                Some(eravon::json::Value::Str(s)) => s.clone(),
                _ => panic!("a row without its address: {answer}"),
            };
            (address, matches!(r.member("current"), Some(eravon::json::Value::Bool(true))))
        })
        .collect()
}

fn current(rows: &[(String, bool)]) -> String {
    rows.iter().find(|(_, c)| *c).map(|(a, _)| a.clone()).expect("a current identity")
}

fn seat(answer: &str) -> String {
    let v = eravon::json::parse_tests_1_3(answer.as_bytes()).expect("the answer is JSON");
    match v.member("seat") {
        Some(eravon::json::Value::Str(s)) => s.clone(),
        _ => panic!("no seat: {answer}"),
    }
}

fn buyer_locks(data: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(data).expect("the data root lists") {
        let p = e.expect("an entry").path();
        if p.join("seller").is_dir() {
            let settings = p.join("buyer").join("settings");
            std::fs::create_dir_all(&settings).expect("the buyer home's settings folder");
            out.push(settings.join(".lock"));
        }
    }
    out
}

#[test]
fn a_reader_instance_switching_to_a_seat_another_writer_holds_is_refused_by_name_and_moves_nothing() {
    let b = Bench::new("reader");
    b.first_run();
    let before = current(&b.identities());
    let held: Vec<std::fs::File> = buyer_locks(&b.data)
        .iter()
        .map(|p| {
            let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(p).expect("the lock file opens");
            f.lock().expect("held");
            f
        })
        .collect();
    assert!(!held.is_empty(), "an identity's home is there");
    let (code, out) = b.drive("to-buyer", r#"{"do":"seat","to":"buyer"}"#, true);
    assert_eq!(code, Some(1), "the switch is refused: {out}");
    assert!(out.contains("READ_ONLY"), "refused by name: {out}");
    let (code, out) = b.drive("after", r#"{"do":"id-open"}"#, true);
    assert_eq!(code, Some(0), "{out}");
    assert_eq!(seat(&out), "seller", "the register still names the seller seat: {out}");
    assert_eq!(current(&rows(&out)), before, "the same identity is current");
    assert!(!out.contains("READ_ONLY"), "no home opened read-only at start: {out}");
    drop(held);
}

fn hold(locks: &[PathBuf]) -> Vec<std::fs::File> {
    locks
        .iter()
        .map(|p| {
            let f = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(p).expect("the lock file opens");
            f.lock().expect("held");
            f
        })
        .collect()
}

fn page(answer: &str) -> String {
    let v = eravon::json::parse_tests_1_3(answer.as_bytes()).expect("the answer is JSON");
    match v.member("page") {
        Some(eravon::json::Value::Str(s)) => s.clone(),
        _ => String::new(),
    }
}

#[test]
fn a_pay_link_that_would_change_to_a_seat_another_window_writes_leaves_the_person_where_they_were() {
    let b = Bench::new("link-held");
    b.first_run();
    let held = hold(&buyer_locks(&b.data));
    let link = r#"{"do":"page","to":"goods"},{"do":"url","u":"eravon://open?e=AAAA"}"#;
    let (_, out) = b.drive("link", link, true);
    assert!(out.contains("READ_ONLY"), "said by name: {out}");
    assert_eq!((seat(&out).as_str(), page(&out).as_str()), ("seller", "goods"), "victim: one told they are the buyer now, who finds there that nothing can be written: {out}");
    drop(held);
    let (_, out) = b.drive("link-free", link, true);
    assert_eq!(seat(&out), "buyer", "with no other writer the link goes to the buyer seat as before: {out}");
}

#[test]
fn a_second_identity_asked_while_a_switch_runs_is_where_the_switch_ends() {
    let b = Bench::new("presses");
    b.first_run();
    for label in ["b", "c"] {
        let steps = format!(r#"{{"do":"page","to":"settings"}},{{"do":"set-new","label":"{label}"}},{{"do":"set-new-reveal"}},{{"do":"set-new-ask"}},{{"do":"set-new-verify"}}"#);
        let (code, out) = b.drive(&format!("new-{label}"), &steps, true);
        assert_eq!(code, Some(0), "identity {label}: {out}");
    }
    let ids = b.identities();
    assert_eq!(ids.len(), 3, "three identities: {ids:?}");
    let start = current(&ids);
    let others: Vec<String> = ids.iter().map(|(a, _)| a.clone()).filter(|a| *a != start).collect();
    let (first, last) = (&others[0], &others[1]);
    let steps = format!(r#"{{"do":"win"}},{{"do":"win-key","to":"{first}","hold":"true"}},{{"do":"win-key","to":"{last}","hold":"true"}},{{"do":"win-settle"}}"#);
    let (code, out) = b.drive("presses", &steps, true);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.matches("在飞").count() >= 2, "both presses went while a switch was in flight: {out}");
    assert_eq!(&current(&b.identities()), last, "the last one asked is current (start {start}, first asked {first})");
}

impl Bench {
    fn wizard_to_role(&self) {
        let steps = format!(
            r#"{{"do":"first"}},{{"do":"set-pin","d":"{PIN}"}},{{"do":"set-pin","d":"{PIN}"}},{{"do":"set-way","to":"http://127.0.0.1:9"}},{{"do":"way","w":"gen"}},{{"do":"reveal"}},{{"do":"verify"}},{{"do":"answer"}}"#
        );
        let (code, out) = self.drive("to-role", &steps, false);
        assert_eq!(code, Some(0), "the wizard to its seat step: {out}");
    }
}

fn wizard_steps(answer: &str) -> (Vec<String>, String) {
    let v = eravon::json::parse_tests_1_3(answer.as_bytes()).expect("the answer is JSON");
    let first = v.member("first").unwrap_or_else(|| panic!("no first-run block: {answer}"));
    let done = match first.member("done") {
        Some(eravon::json::Value::Arr(a)) => a.iter().filter_map(|x| if let eravon::json::Value::Str(s) = x { Some(s.clone()) } else { None }).collect(),
        _ => panic!("no steps done: {answer}"),
    };
    let next = match first.member("next") {
        Some(eravon::json::Value::Str(s)) => s.clone(),
        _ => String::new(),
    };
    (done, next)
}

fn fault_codes(answer: &str) -> Vec<String> {
    let v = eravon::json::parse_tests_1_3(answer.as_bytes()).expect("the answer is JSON");
    match v.member("faults") {
        Some(eravon::json::Value::Arr(a)) => a.iter().filter_map(|f| match f.member("code") { Some(eravon::json::Value::Str(s)) => Some(s.clone()), _ => None }).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn the_wizard_seat_step_pressed_again_while_its_switch_runs_ends_on_the_seat_last_named() {
    for (second, ends) in [("buyer", "buyer"), ("seller", "seller")] {
        let b = Bench::new(&format!("wiz-{second}"));
        b.wizard_to_role();
        let steps = format!(r#"{{"do":"role","to":"buyer","hold":"true"}},{{"do":"role","to":"{second}"}}"#);
        let (code, out) = b.drive("presses", &steps, true);
        assert_eq!(code, Some(0), "{out}");
        assert_eq!(seat(&out), ends, "the seat last named: {out}");
        let (done, next) = wizard_steps(&out);
        assert!(done.iter().any(|d| d == "role"), "the seat was laid out where the switch landed: {out}");
        assert_eq!(next, if ends == "buyer" { "backup" } else { "tail" }, "{out}");
        assert!(fault_codes(&out).is_empty(), "{out}");
    }
}

#[test]
fn the_wizard_seat_step_whose_switch_fails_says_so_and_lays_nothing_out() {
    let b = Bench::new("wiz-fails");
    b.wizard_to_role();
    let id = std::fs::read_dir(&b.data).expect("the data root lists").flatten().map(|e| e.path()).find(|p| p.join("seller").is_dir()).expect("the identity's folder");
    let _ = std::fs::remove_dir_all(id.join("buyer"));
    std::fs::write(id.join("buyer"), b"not a home").expect("a file where the buyer home goes");
    let (code, out) = b.drive("fails", r#"{"do":"role","to":"buyer"}"#, true);
    assert_eq!(code, Some(0), "{out}");
    assert_eq!(seat(&out), "seller", "the shell stays where it was: {out}");
    let (done, next) = wizard_steps(&out);
    assert!(!done.iter().any(|d| d == "role" || d == "network"), "nothing laid out: {out}");
    assert_eq!(next, "network", "the step still stands: {out}");
    let named = if cfg!(windows) { "CANNOT_LAY" } else { "NOT_A_FOLDER" };
    assert!(fault_codes(&out).iter().any(|c| c == named), "the refusal is said: {out}");
}

#[test]
fn asking_for_the_identity_in_use_moves_nothing() {
    let b = Bench::new("kept");
    b.first_run();
    let before = current(&b.identities());
    let (code, out) = b.drive("kept", &format!(r#"{{"do":"set-switch","a":"{before}"}}"#), true);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("IdentityKept"), "answered as kept: {out}");
    assert_eq!(seat(&out), "seller", "the same seat: {out}");
    assert_eq!(current(&b.identities()), before, "the same identity is current");
}

#[test]
fn a_buyer_home_the_command_line_wrote_on_another_machine_opens_read_only_on_its_seat_and_not_in_the_first_run() {
    let b = Bench::new("other-machine");
    let made = b.root.join("made");
    let other = b.root.join("other-home");
    std::fs::create_dir_all(&other).expect("the other machine's user folder");
    let cli = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_eravon")).args(args).args(["--data", &made.display().to_string(), "--passcode", PIN, "--now", NOW]).env(eravon_os::HOME_VAR, &other).output().expect("the command line runs");
        assert!(out.status.success(), "{args:?}: {}", String::from_utf8_lossy(&out.stdout));
    };
    cli(&["buyer-vault-init", "--phrase", "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about", "--test-mode", "on"]);
    cli(&["buyer-seat-set", "--writer", "j"]);
    let _ = std::fs::remove_dir_all(&b.data);
    copy_all(&made, &b.data);
    let (code, out) = b.drive("opened", r#"{"do":"win"},{"do":"win-settle"}"#, true);
    assert_eq!(code, Some(0), "the window opens: {out}");
    let v = eravon::json::parse_tests_1_3(out.as_bytes()).expect("the answer is JSON");
    let text = |k: &str| match v.member(k) {
        Some(eravon::json::Value::Str(s)) => s.clone(),
        _ => String::new(),
    };
    let writer = match v.member("write").and_then(|w| w.member("writer")) {
        Some(eravon::json::Value::Str(s)) => s.clone(),
        _ => String::new(),
    };
    assert_eq!(writer, "other-machine", "the home another machine wrote opens read-only here: {out}");
    assert_eq!((text("seat").as_str(), text("wizard").as_str()), ("buyer", ""), "victim: one who copies a buyer home to another machine and is dropped into the first run, told another window is writing: {out}");
}

fn copy_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("a folder");
    for e in std::fs::read_dir(from).expect("a folder to copy").flatten() {
        let at = to.join(e.file_name());
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            copy_all(&e.path(), &at);
        } else {
            std::fs::copy(e.path(), &at).expect("a file copied");
        }
    }
}
