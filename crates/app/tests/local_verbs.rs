#![cfg(unix)]

use std::path::PathBuf;
use std::process::Command;

const BIN: &str = env!("CARGO_BIN_EXE_eravon");
const PIN: &str = "48261537";
const WORDS: &str = "test test test test test test test test test test test junk";
const ROOT: &str = "0x1111111111111111111111111111111111111111";

struct Bench {
    root: PathBuf,
    user: PathBuf,
    data: PathBuf,
}

impl Bench {
    fn new(tag: &str) -> Bench {
        let base = if std::env::temp_dir().as_os_str().len() <= 40 { std::env::temp_dir() } else { PathBuf::from("/tmp") };
        let root = base.join(format!("evl-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (user, machine, data) = (root.join("u"), root.join("m"), root.join("h"));
        for d in [&user, &machine, &data] {
            std::fs::create_dir_all(d).expect("dir");
        }
        let machine = std::fs::canonicalize(&machine).expect("machine");
        let ptr = eravon_os::machine::pointer_dir(&user);
        std::fs::create_dir_all(&ptr).expect("pointer folder");
        std::fs::write(ptr.join(eravon_os::machine::POINTER), format!("{}\n", machine.display())).expect("pointer");
        Bench { root, user, data }
    }

    fn data(&self) -> String {
        self.data.to_str().expect("utf-8").to_string()
    }

    fn run(&self, args: &[&str]) -> (i32, String) {
        let o = Command::new(BIN).args(args).current_dir(&self.root).env(eravon_os::HOME_VAR, &self.user).env("LANG", "en_US.UTF-8").output().expect("runs");
        (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).into_owned())
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn member(out: &str, k: &str) -> String {
    let v = eravon::json::parse_tests_1_3(out.as_bytes()).unwrap_or_else(|_| panic!("not one value: {out}"));
    v.member(k).and_then(|x| x.as_str()).unwrap_or_default().to_string()
}

fn seller(b: &Bench) -> String {
    let data = b.data();
    let (code, out) = b.run(&["seller-vault-init", "--chain", "1", "--data", &data, "--writer", "w", "--now", "1", "--passcode", PIN, "--phrase", WORDS]);
    assert_eq!(code, 0, "{out}");
    member(&out, "address").to_ascii_lowercase()
}

#[test]
fn the_command_line_signs_a_consent_with_the_seats_own_key_and_refuses_the_payout_role_and_a_queue_only_desktop() {
    let b = Bench::new("consent");
    let data = b.data();
    let me = seller(&b);
    let consent = |role: &str| b.run(&["seller-face-consent", "--data", &data, "--writer", "w", "--now", "2", "--passcode", PIN, "--address", &me, "--identity", ROOT, "--role", role]);
    let (code, out) = consent("eravon-seller");
    assert_eq!(code, 0, "the seller signs: {out}");
    let text = member(&out, "consent");
    let c = eravon_glue::face::Consent::parse(&text).unwrap_or_else(|_| panic!("a consent text: {out}"));
    assert!(c.holds(), "the signature holds under its own root and role: {text}");
    assert_eq!(eravon::hexfmt::encode(&c.address).to_ascii_lowercase(), me, "signed by the seat's key in office, the --address one");
    assert_eq!((c.role.as_str(), eravon::hexfmt::encode(&c.root).to_ascii_lowercase()), ("eravon-seller", ROOT.to_string()));
    let (again, out2) = consent("eravon-seller");
    assert_eq!((again, member(&out2, "consent")), (0, text.clone()), "the same text each time: one key, one root, one role");

    let (code, out) = consent("payout");
    assert_ne!(code, 0, "the payout address is no role to sign in: {out}");
    assert!(out.contains("--role") && !out.contains("zikaron-consent:"), "{out}");

    // SAFETY: this test binary runs this one test that touches the environment; nothing else reads it meanwhile.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &b.user) };
    let mut s = eravon_vault::session::Session::locked(&data);
    s.unlock(PIN).expect("unlocks");
    eravon_vault::machine::update(|m| {
        m.cli_alone = None;
        m.cli_desktop = true;
        m.cli_anchor = eravon_seal::machine::CliAnchor::Queue;
    })
    .expect("the switches");
    let (code, out) = consent("eravon-seller");
    assert_ne!(code, 0, "queue only: {out}");
    assert!(out.contains(eravon_cli::home::E_QUEUE_ONLY), "refused by name: {out}");
    eravon_vault::machine::update(|m| m.cli_anchor = eravon_seal::machine::CliAnchor::Send).expect("the cell");
    let (code, out) = consent("eravon-seller");
    assert_eq!((code, member(&out, "consent")), (0, text), "sending directly, signed again: {out}");
}

#[test]
fn the_three_local_verbs_answer_on_the_command_line_and_measuring_does_not_answer_busy() {
    let b = Bench::new("local");
    let data = b.data();
    let me = seller(&b);
    let (code, out) = b.run(&["seller-self-check", "--data", &data, "--writer", "w", "--now", "2"]);
    assert_eq!((code, member(&out, "process")), (0, "command-line".to_string()), "the report names the process it is of: {out}");
    assert!(out.contains("\"faces\":[") && out.contains("\"sink\":"), "{out}");
    let (code, out) = b.run(&["seller-home-measure", "--data", &data, "--writer", "w", "--now", "2", "--passcode", PIN, "--address", &me]);
    assert_eq!(code, 0, "the measure the open started is read, not refused as busy: {out}");
    assert!(!out.contains("E_IN_FLIGHT") && out.contains("\"bytes\":") && out.contains("\"records\":"), "{out}");
    let other = format!("0x{}", "ab".repeat(20));
    let to = b.root.join("moved").display().to_string();
    let (code, out) = b.run(&["seller-home-change", "--data", &data, "--writer", "w", "--now", "2", "--passcode", PIN, "--address", &other, "--new-home", &to]);
    assert_ne!(code, 0, "{out}");
    let (code, out) = b.run(&["seller-home-change", "--data", &data, "--writer", "w", "--now", "2", "--passcode", PIN, "--address", &me, "--new-home", &to]);
    assert_eq!(code, 0, "{out}");
    assert!(member(&out, "home").ends_with("moved"), "{out}");
}
