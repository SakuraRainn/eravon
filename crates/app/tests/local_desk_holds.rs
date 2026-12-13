#![cfg(unix)]

mod common;

use common::{tree, Home, PIN};
use eravon_seal::credential::{Term, PASS_ENV};

const NOW: &str = "1758412800";
const ROOT: &str = "0x1111111111111111111111111111111111111111";
const REST_BASE: &str = "https://localhost:19003/v2/api";


fn keyed_home(tag: &str) -> (Home, String) {
    let mut h = Home::bare(tag);
    let ptr = eravon_os::machine::pointer_dir(&h.home);
    std::fs::create_dir_all(&ptr).expect("pointer folder");
    std::fs::write(ptr.join(eravon_os::machine::POINTER), format!("{}\n", h.data.display())).expect("pointer");
    let made = h.run(&["buyer-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "the vault is made: {} {}", made.text, made.err);
    h.address = made.get("address");
    // SAFETY: this test binary holds one test; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("unlocks");
    eravon_vault::keybox::issue_credential(Term { issued: 1, expires: None }).expect("writing alone on");
    let (pass, _) = eravon_vault::keybox::add_pass("tool", 1).expect("a program key");
    let pass = pass.expose().to_string();
    drop(s);
    eravon_store::writer::let_go(h.data_s());
    (h, pass)
}

fn run(h: &Home, args: &[&str], pass: Option<&str>) -> common::Ran {
    h.run(args, |c| {
        c.env_remove(PASS_ENV).env("LANG", "en_US.UTF-8");
        if let Some(p) = pass {
            c.env(PASS_ENV, p);
        }
    })
}

fn named(r: &common::Ran) -> (i32, String, String) {
    (r.code, r.get("reason"), r.get("downToken"))
}

#[test]
fn local_verbs_open_the_vault_by_the_program_key_and_while_the_desktop_holds_the_home_answer_as_a_business_write() {
    let (h, pass) = keyed_home("desk-holds");
    let data = h.data_s().to_string();
    let key_file = h.root.join("rest.key");
    std::fs::write(&key_file, "K-611").expect("a key file");
    let key_file = key_file.to_str().expect("utf-8").to_string();
    let local = |args: &[&str], pass: Option<&str>| {
        let mut v: Vec<&str> = args.to_vec();
        v.extend(["--data", &data, "--writer", "t", "--now", NOW, "--address", &h.address]);
        if pass.is_none() {
            v.extend(["--passcode", PIN]);
        }
        run(&h, &v, pass)
    };

    let consent = local(&["buyer-face-consent", "--identity", ROOT, "--role", "eravon-buyer"], Some(&pass));
    assert_eq!(consent.code, 0, "victim: a person whose AI app works through a program key signs the consent the way every other verb opens the vault: {} {}", consent.text, consent.err);
    assert!(!consent.get("consent").is_empty(), "the consent text: {}", consent.text);
    let rest = local(&["buyer-settings-rest-add", "--chain", "1", "--base", REST_BASE, "--rest-key-file", &key_file], Some(&pass));
    assert_eq!(rest.code, 0, "victim: the same person adds a REST key: {} {}", rest.text, rest.err);
    let bare = run(&h, &["buyer-face-consent", "--data", &data, "--writer", "t", "--now", NOW, "--address", &h.address, "--identity", ROOT, "--role", "eravon-buyer"], None);
    assert_eq!((bare.code, bare.get("reason")), (1, "E_CREDENTIAL_PASS_MISSING".to_string()), "no key brought and no passcode: refused as every other verb is: {}", bare.text);

    let mut s = eravon_vault::session::Session::locked(&data);
    s.unlock(PIN).expect("the vault opens in this process");
    let seat_home = eravon_vault::store::home_at(&data, &h.address).expect("the register reads").expect("the seat's home").join(eravon_vault::home::Slot::Settings.as_str()).display().to_string();
    let business = |pass: Option<&str>| {
        let mut v = vec!["buyer-settings-zone", "--data", &data, "--writer", "t", "--now", NOW, "--zone", "system"];
        if pass.is_none() {
            v.extend(["--passcode", PIN]);
        }
        run(&h, &v, pass)
    };
    let writes: [&[&str]; 4] = [&["buyer-settings-log-asks", "--asks", "7"], &["buyer-settings-rest-mode", "--on", "true"], &["buyer-chain-remove", "--chain", "1"], &["buyer-settings-rest-remove", "--chain", "1", "--base", REST_BASE]];
    eravon_store::writer::need_writer(&data, "desktop", 1).expect("the data root held here, as the desktop holds it");
    eravon_store::writer::need_writer(&seat_home, "desktop", 1).expect("the seat's home held here, as the desktop holds it");
    let before = (tree(&h.data), std::fs::read(h.machine().join(eravon_vault::places::machine_file())).ok());
    for pass in [None, Some(pass.as_str())] {
        let want = named(&business(pass));
        let token = if pass.is_some() { eravon_cli::home::E_CREDENTIAL_DESKTOP_HOLDS } else { "E_STORE_LOCKED" };
        assert_eq!(want.2, token, "the business write while held: {want:?}");
        for w in writes {
            let got = local(w, pass);
            assert_eq!(named(&got), want, "victim: a script that branches on the exit and the name gets one answer for one situation: {w:?} {}", got.text);
        }
        let list = local(&["buyer-chain-list"], pass);
        assert_eq!(list.code, 0, "a local read answers while held: {}", list.text);
    }

    let to = h.root.join("moved");
    let to_s = to.to_str().expect("utf-8").to_string();
    let change = || local(&["buyer-home-change", "--new-home", &to_s], None);
    let was = eravon_vault::store::home_at(&data, &h.address).expect("the register reads");
    let got = change();
    assert_eq!(named(&got).2, "E_STORE_LOCKED", "victim: someone who changes home in a terminal while the desktop keeps writing the old one: {}", got.text);
    assert_eq!(eravon_vault::store::home_at(&data, &h.address).expect("the register reads"), was, "the register still names the home the desktop writes");
    assert!(before == (tree(&h.data), std::fs::read(h.machine().join(eravon_vault::places::machine_file())).ok()), "nothing written while held");

    eravon_store::writer::let_go(&seat_home);
    eravon_store::writer::let_go(&data);
    let free = local(&["buyer-settings-log-asks", "--asks", "7"], None);
    assert_eq!(free.code, 0, "let go: the local write goes through: {}", free.text);
    let moved = change();
    assert_eq!(moved.code, 0, "the desktop gone: the home changes: {} {}", moved.text, moved.err);
    assert!(moved.get("home").ends_with("moved"), "{}", moved.text);
}
