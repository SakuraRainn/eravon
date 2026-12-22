mod common;

use common::{Home, PHRASE, PIN};

const NOW: &str = "1758412900";
const NODES: [&str; 4] = ["--chain", "11155111", "--endpoint", "http://127.0.0.1:9"];
const SOMEONE: &str = "0x0000000000000000000000000000000000000001";
const INSTANCE: &str = "0x00000000000000000000000000000000000000aa";

fn given(verb: &str, file: &str) -> Vec<String> {
    let bare = verb.split_once('-').map(|(_, v)| v).unwrap_or(verb);
    let v: Vec<&str> = match bare {
        "terms-hash" | "terms-check" | "link-encode" => vec!["--file", file],
        "link-decode" => vec!["--link", "x"],
        "choose" => vec!["--link", "x", "--candidate", "0"],
        "vault-derive" => vec!["--role", "x"],
        "vault-rotate" => vec!["--continue", "true"],
        "history" => vec!["--who", SOMEONE],
        "product-show" | "product-live" => vec!["--id", "x"],
        "candidate-show" => vec!["--candidate", SOMEONE],
        "order-show" | "show" | "offers" | "message-lines" => vec!["--instance", INSTANCE],
        "message-list" => vec!["--instance", INSTANCE, "--line", "all"],
        "settle-sign" => vec!["--settle", "x"],
        "wallet-tx" => vec!["--tx", "0x00"],
        _ => vec![],
    };
    v.into_iter().map(str::to_string).collect()
}

fn both_seats(tag: &str) -> Home {
    let h = Home::new(tag);
    let seller = h.run(&["seller-seat-set", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN], |_| {});
    assert_eq!(seller.code, 0, "the seller seat is laid out: {} {}", seller.text, seller.err);
    h
}

fn run_locked(h: &Home, verb: &str, file: &str) -> (i32, String, String, String) {
    let mut args: Vec<String> = vec![verb.to_string(), "--data".into(), h.data_s().to_string(), "--now".into(), NOW.into()];
    let on_home_nodes = verb.ends_with("-wallet-balance");
    args.extend(NODES.iter().take(if on_home_nodes { 2 } else { NODES.len() }).map(|x| x.to_string()));
    args.extend(given(verb, file));
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let r = h.run(&refs, |_| {});
    (r.code, r.get("reason"), r.get("downToken"), format!("{} {}", r.text, r.err))
}

#[test]
fn a_verb_off_the_door_answers_locked_and_one_on_it_needs_the_vault() {
    let h = both_seats("door-rows");
    let file = h.root.join("terms.md");
    std::fs::write(&file, b"# terms\n").expect("a file");
    let file = file.to_str().expect("utf-8").to_string();
    let homed = |v: &str| eravon_cli::verbs::HOME.iter().any(|(r, _)| *r == v);
    let mut here = 0;
    let mut sealed = 0;
    for verb in eravon_cli::verbs::VERBS.iter().copied().filter(|v| eravon_cli::verbwire::split(v).is_some()) {
        let (seat, bare) = eravon_cli::verbwire::split(verb).expect("a seat's verb");
        assert_ne!(homed(verb), eravon_cli::schema::runs_here(verb), "{verb}: a row of the door, or run here, exactly one");
        if bare == "self-check" {
            let (code, _, token, said) = run_locked(&h, verb, &file);
            assert!(code == 0 && token != "E_VAULT_LOCKED", "{verb} reports on this process without the vault: {said}");
        } else if eravon_cli::schema::runs_here(verb) {
            let (code, reason, token, said) = run_locked(&h, verb, &file);
            assert!(code != 2 && token != "E_VAULT_LOCKED" && reason != "E_VAULT_LOCKED", "{verb} answers on a locked data root: {said}");
            here += 1;
        } else if !eravon_cli::schema::writes(seat, bare) && !eravon_cli::schema::sends(seat, bare) && bare != "seal" && !eravon_cli::deskops::web::by_hand(bare) || bare == "vault-rotate" {
            let (_, _, token, said) = run_locked(&h, verb, &file);
            assert_eq!(token, "E_VAULT_LOCKED", "{verb} opens the vault, so it is the door's on that line: {said}");
            sealed += 1;
        }
    }
    assert_eq!((here, sealed), (11, 55), "eleven run here; the reads of sealed data, the chain list and check, the wallet, quote, notice, address book and case message reads, the countersignatures, the complaints and the rotations need the vault");
}

fn chains_of(h: &Home, seat: &str) -> (Vec<u64>, bool) {
    let l = h.run(&[&format!("{seat}-chain-list"), "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN], |_| {});
    assert_eq!(l.code, 0, "{} {}", l.text, l.err);
    let ids = l.out.member("chains").and_then(|v| v.as_arr()).map(|a| a.iter().filter_map(|c| c.member("chainId").and_then(|x| x.as_int())).collect()).unwrap_or_default();
    (ids, l.text.contains("\"testMode\":true"))
}

fn born(tag: &str, seat: &str, chain: Option<&str>) -> Home {
    let h = Home::bare(tag);
    let mut a = vec![format!("{seat}-vault-init"), "--data".into(), h.data_s().to_string(), "--writer".into(), "t".into(), "--now".into(), NOW.into(), "--passcode".into(), PIN.into(), "--phrase".into(), PHRASE.into()];
    if let Some(c) = chain {
        a.extend(["--chain".to_string(), c.to_string()]);
    }
    let r = h.run(&a.iter().map(String::as_str).collect::<Vec<_>>(), |_| {});
    assert_eq!(r.code, 0, "vault-init {chain:?}: {} {}", r.text, r.err);
    h
}

#[test]
fn a_home_founded_on_a_named_chain_stands_on_that_chain_alone_at_every_door() {
    for chain in [1u64, 10, 11_155_111] {
        let named = chain.to_string();
        let by_verb = born(&format!("named-verb-{chain}"), "seller", Some(&named));
        let by_step = born(&format!("named-step-{chain}"), "seller", None);
        assert_eq!(chains_of(&by_step, "seller"), (vec![1, 10, 8453], false), "the home made with no chain named stands on the factory set");
        let script = by_step.root.join("network.json");
        std::fs::write(&script, format!(r#"{{"steps":[{{"do":"network","chain":"{named}"}}]}}"#)).expect("the script");
        let o = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app"))
            .args(["drive", "--data", by_step.data_s(), "--now", NOW, "--passcode", PIN, "--script", script.to_str().expect("utf-8")])
            .env(eravon_os::HOME_VAR, &by_step.home)
            .output()
            .expect("the drive door runs");
        let said = String::from_utf8_lossy(&o.stdout);
        assert!(o.status.success() && said.contains("\"ok\":true"), "the network step: {said}");
        assert_eq!(chains_of(&by_verb, "seller"), (vec![chain], false), "vault-init --chain {chain}");
        assert_eq!(chains_of(&by_step, "seller"), chains_of(&by_verb, "seller"), "victim: one naming chain {chain} at the network step who gets the factory wallet chain the command line does not lay");
    }
}

#[test]
fn a_chain_named_on_a_home_already_there_is_refused_by_name_and_the_same_chain_or_none_lays_the_seat_as_before() {
    let factory = born("seat-set-factory", "buyer", None);
    let with = |h: &Home, verb: &str, more: &[&str]| {
        let mut a: Vec<&str> = vec![verb];
        a.extend(["--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN]);
        a.extend(more);
        h.run(&a, |_| {})
    };
    for (verb, more) in [("buyer-seat-set", vec!["--chain", "1"]), ("buyer-seat-set", vec!["--chain", "10"]), ("buyer-vault-init", vec!["--chain", "1", "--phrase", PHRASE])] {
        let r = with(&factory, verb, &more);
        assert!(r.code != 0 && r.get("downToken") == "E_CHAIN_PICK" && r.text.contains("buyer-chain-add") && r.text.contains("buyer-chain-remove"), "victim: a script that asks for one chain on a home of three and reads success while the home stays on three: {verb} {more:?} {} {}", r.text, r.err);
    }
    assert_eq!(chains_of(&factory, "buyer"), (vec![1, 10, 8453], false), "a refused seat-set leaves the home as it stood");
    let r = with(&factory, "buyer-seat-set", &[]);
    assert_eq!(r.code, 0, "no chain named lays the seat as before: {} {}", r.text, r.err);
    let one = Home::new("seat-set-one");
    for more in [vec![], vec!["--chain", "1"]] {
        let r = with(&one, "buyer-seat-set", &more);
        assert_eq!(r.code, 0, "the home's own chain or no chain lays the seat as before: {more:?} {} {}", r.text, r.err);
        assert_eq!(r.get("address"), one.address, "{}", r.text);
    }
    let r = with(&one, "buyer-seat-set", &["--chain", "10"]);
    assert!(r.code != 0 && !r.get("downToken").is_empty(), "a chain the home has not added is refused by name: {}", r.text);
}

#[test]
fn a_second_seat_of_one_key_on_a_chain_other_than_mainnet_is_laid_whichever_seat_came_first() {
    for (first, second) in [("seller", "buyer"), ("buyer", "seller")] {
        let h = born(&format!("second-seat-{first}"), first, Some("11155111"));
        let r = h.run(&[&format!("{second}-seat-set"), "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", "11155111"], |_| {});
        assert_eq!(r.code, 0, "victim: one key both selling and buying on Sepolia, whose {second} seat laid after the {first} seat is refused as standing on mainnet: {} {}", r.text, r.err);
        assert_eq!(chains_of(&h, second), (vec![11_155_111], false), "the {second} seat stands on the chain it named");
        let r = h.run(&[&format!("{second}-seat-set"), "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", "1"], |_| {});
        assert!(r.code != 0 && ["E_CHAIN_PICK", "E_CHAIN_NOT_ADDED"].contains(&r.get("downToken").as_str()), "a seat whose own settings stand on Sepolia is still refused another chain by name: {}", r.text);
    }
}
