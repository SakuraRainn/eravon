mod common;

use common::{Home, PIN};

fn tree(at: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    common::tree(at)
        .into_iter()
        .filter(|(p, _)| !p.file_name().is_some_and(|n| n == ".lock" || n == ".writer-mark"))
        .map(|(p, b)| (p.strip_prefix(at).map(|x| x.to_path_buf()).unwrap_or(p), b))
        .collect()
}

fn moved(h: &Home, to: &std::path::Path) -> common::Ran {
    h.run(&["buyer-home-move", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--new-home", to.to_str().expect("utf-8")], |_| {})
}

fn seat_home(h: &Home) -> std::path::PathBuf {
    std::fs::read_dir(&h.data).expect("the data root lists").flatten().map(|e| e.path().join("buyer")).find(|p| p.is_dir()).expect("the buyer seat's home")
}

#[test]
fn a_move_is_refused_by_name_for_a_folder_not_empty_a_file_a_place_inside_the_home_and_a_relative_path() {
    let h = Home::new("move-refused");
    let at = seat_home(&h);
    let before = tree(&at);
    let full = h.root.join("full");
    std::fs::create_dir_all(&full).expect("a folder");
    std::fs::write(full.join("a.txt"), b"x").expect("a file in it");
    let file = h.root.join("a-file");
    std::fs::write(&file, b"x").expect("a file");
    for (to, token, victim) in [
        (full.clone(), "E_OCCUPIED", "one whose own files in the folder would be mixed with the home"),
        (file.clone(), "E_OCCUPIED", "one who picked a file and would lose it"),
        (at.join("inside"), "E_INSIDE_HOME", "one whose home would be copied into itself without end"),
        (std::path::PathBuf::from("rel/x"), "E_PATH_RELATIVE", "one whose home would land wherever the command happened to run"),
    ] {
        let r = moved(&h, &to);
        assert_eq!((r.code, r.get("reason"), r.get("downToken")), (1, "E_V_DOWN".to_string(), token.to_string()), "victim: {victim}: {} {}", r.text, r.err);
    }
    assert_eq!(tree(&at), before, "nothing of the home moved or changed");
    assert_eq!(std::fs::read(full.join("a.txt")).expect("still there"), b"x");
}

#[test]
fn a_move_to_an_empty_folder_copies_the_home_and_every_write_after_it_lands_there() {
    let h = Home::new("move-done");
    let at = seat_home(&h);
    let to = h.root.join("moved");
    std::fs::create_dir_all(&to).expect("an empty folder");
    let r = moved(&h, &to);
    assert!(r.code == 0 && r.text.contains("\"moved\":true"), "{} {}", r.text, r.err);
    let copied: Vec<_> = tree(&to).into_iter().map(|(p, _)| p).collect();
    let kept: Vec<_> = tree(&at).into_iter().map(|(p, _)| p).collect();
    assert!(!copied.is_empty() && copied.iter().all(|p| kept.contains(p)), "every file copied: {copied:?} {kept:?}");
    let old = tree(&at);
    let added = h.run(&["buyer-settings-log-index-add", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--chain", "1", "--url", "http://127.0.0.1:9/logs"], |_| {});
    assert_eq!(added.code, 0, "{} {}", added.text, added.err);
    assert_eq!(tree(&at), old, "victim: one whose writes after the move still go to the folder left behind");
    let listed = h.run(&["buyer-chain-list", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN], |_| {});
    assert!(listed.text.contains("127.0.0.1:9/logs"), "read back from the new place: {}", listed.text);
}

#[test]
fn a_change_to_an_empty_folder_makes_a_new_home_there_and_leaves_the_former_one_as_it_was() {
    let h = Home::new("change-fresh");
    let at = seat_home(&h);
    let before = tree(&at);
    let to = h.root.join("fresh");
    std::fs::create_dir_all(&to).expect("an empty folder");
    let r = h.run(&["buyer-home-change", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--new-home", to.to_str().expect("utf-8")], |_| {});
    assert!(r.code == 0 && r.text.contains("\"fresh\":true"), "{} {}", r.text, r.err);
    assert_eq!(tree(&at), before, "victim: one who switched folders and found the former one emptied");
    let back = h.run(&["buyer-home-change", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--new-home", at.to_str().expect("utf-8")], |_| {});
    assert!(back.code == 0 && back.text.contains("\"fresh\":false"), "an existing home opens: {} {}", back.text, back.err);
}

fn drive(h: &Home, steps: &str, lang: &str) -> eravon::json::Value {
    let script = h.root.join(format!("drive-{}.json", steps.len()));
    std::fs::write(&script, format!(r#"{{"steps":[{steps}]}}"#)).expect("a script");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app"))
        .args(["drive", "--data", h.data_s(), "--now", "1758412800", "--lang", lang, "--passcode", PIN, "--script", script.to_str().expect("utf-8")])
        .env(eravon_os::HOME_VAR, &h.home)
        .output()
        .expect("the drive door runs");
    common::answer(&o.stdout)
}

fn chain_ids(h: &Home) -> Vec<u64> {
    let l = h.run(&["buyer-chain-list", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN], |_| {});
    match l.out.member("chains") {
        Some(eravon::json::Value::Arr(a)) => a.iter().filter_map(|c| c.member("chainId").and_then(|x| x.as_int())).collect(),
        _ => panic!("chain-list answers its chains: {}", l.text),
    }
}

#[test]
fn a_home_changed_to_an_empty_folder_stands_on_no_chain_until_the_network_step_lays_the_factory_set() {
    let h = Home::new("change-network");
    let to = h.root.join("fresh");
    std::fs::create_dir_all(&to).expect("an empty folder");
    let r = h.run(&["buyer-home-change", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--new-home", to.to_str().expect("utf-8")], |_| {});
    assert!(r.code == 0 && r.text.contains("\"fresh\":true"), "{} {}", r.text, r.err);
    let born = to.join("settings").join("desk.json");
    assert!(born.is_file(), "a home this version makes is born with its settings file, an explicit empty chain set, never read as the old form");
    assert_eq!(chain_ids(&h), Vec::<u64>::new(), "victim: one who made a new data folder and found a main chain with no node in it");
    let seated = drive(&h, r#"{"do":"seat","to":"buyer"}"#, "zh");
    assert_eq!(seated.member("first").and_then(|f| f.member("next")).and_then(|x| x.as_str()), Some("network"), "the seat goes to the network step: {seated:?}");
    let _ = drive(&h, r#"{"do":"seat","to":"buyer"},{"do":"network"}"#, "zh");
    let l = h.run(&["buyer-chain-list", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN], |_| {});
    assert_eq!(chain_ids(&h), vec![1, 10, 8453], "the factory set once the network step is taken: {}", l.text);
    assert!(l.text.contains("https://logs.galeed.xyz/base") && l.text.contains("\"nodes\":[\"https://"), "with their preset nodes and log index nodes: {}", l.text);
}

#[test]
fn a_cross_chain_sheet_from_base_says_where_eth_and_the_other_tokens_go() {
    let h = Home::new("cross-note");
    let _ = drive(&h, r#"{"do":"seat","to":"buyer"},{"do":"network"}"#, "zh");
    let open = |from: &str, to: &str, lang: &str| {
        let d = drive(&h, &format!(r#"{{"do":"seat","to":"buyer"}},{{"do":"page","to":"wallet"}},{{"do":"flow-deposit","sheet":"open","entry":"wallet","from-chain":"{from}","to-chain":"{to}"}}"#), lang);
        let s = d.member("crossSheet").cloned().unwrap_or(eravon::json::Value::Null);
        (match s.member("ethLine") { Some(eravon::json::Value::Bool(b)) => Some(*b), _ => None }, s.member("routeNote").and_then(|x| x.as_str()).map(str::to_string))
    };
    let (eth, note) = open("8453", "1", "zh");
    assert_eq!(eth, Some(true), "victim: a seller on Base told ETH cannot go back to mainnet, where Base's official bridge now takes it");
    assert!(note.as_deref().is_some_and(|n| n.contains("Base") && !n.contains("ETH") && n.contains("USDC")), "victim: a seller holding another token on Base told nothing, or told ETH has no road: {note:?}");
    let (eth, note) = open("8453", "1", "en");
    assert!(eth == Some(true) && note.as_deref().is_some_and(|n| n.contains("Base") && n.contains("USDC")), "the English sheet says the same: {note:?}");
    let (eth, note) = open("1", "10", "zh");
    assert!(eth == Some(true) && note.as_deref().is_some_and(|n| !n.contains("ETH")), "mainnet keeps its ETH road; only the other tokens are pointed to a swap: {note:?}");
}


#[test]
fn a_refused_vault_init_and_a_read_at_a_wrong_folder_leave_no_lock_and_no_folder_behind() {
    let h = Home::new("move-no-lock");
    let target = h.root.join("target");
    std::fs::create_dir_all(&target).expect("an empty folder");
    let r = h.run(&["seller-vault-init", "--data", target.to_str().expect("utf-8"), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--chain", "42161", "--phrase", "test test test test test test test test test test test junk"], |_| {});
    assert_ne!(r.code, 0, "an init on a wallet chain is refused: {} {}", r.text, r.err);
    assert!(std::fs::read_dir(&target).expect("the folder lists").next().is_none(), "victim: one who tried the command line first and then picks the same folder to move into, told it is not empty");
    let moved_to = moved(&h, &target);
    assert_eq!(moved_to.code, 0, "the folder the refused init left untouched takes the move: {} {}", moved_to.text, moved_to.err);
    let typo = h.root.join("no-such-folder");
    let r = h.run(&["buyer-vault-list", "--data", typo.to_str().expect("utf-8"), "--now", "1758412800", "--passcode", PIN], |_| {});
    assert!(!typo.exists(), "victim: one who mistyped --data and finds the mistyped folder made with a lock in it: {}", r.text);
}
