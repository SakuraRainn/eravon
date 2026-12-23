mod common;

use common::{node, recorded, seal, tree, Home, Scene};

fn included(status: u64) -> Option<String> {
    Some(format!("{{\"blockNumber\":\"0x40\",\"gasUsed\":\"0x5208\",\"status\":\"0x{status:x}\",\"transactionHash\":\"0x00\"}}"))
}

#[test]
fn a_rerun_asks_about_what_was_sent_before_signing_anything_new() {
    let h = Home::new("rerun-story");
    let n = node();
    n.set(Scene { refuse: true, ..Scene::default() });
    let r = h.send(&n);
    assert_eq!((r.code, r.get("reason")), (1, "E_SEND_REFUSED".to_string()), "{}", r.text);
    assert!(r.get("detail").contains("insufficient funds"), "each node's own words: {}", r.text);
    let first = n.hash(0);
    assert_eq!(r.get("tx"), first, "the broadcast's trouble carries the hash");
    let mut tx1 = [0u8; 32];
    tx1.copy_from_slice(&eravon::hexfmt::decode(&first).expect("hex"));
    assert_eq!(recorded(&h.record()), vec![(0, tx1)], "landed before it was handed");
    n.set(Scene { holds: true, ..Scene::default() });
    let r = h.send(&n);
    assert_eq!((r.code, r.get("txHash")), (0, first.clone()), "in the pool: {}", r.text);
    assert_eq!((n.broadcasts(), n.asked("eth_estimateGas"), n.asked("eth_getTransactionCount")), (1, 0, 0), "in the pool: nothing new");
    n.set(Scene { receipt: Some("\"0x1\"".into()), ..Scene::default() });
    let r = h.send(&n);
    assert_eq!((r.code, r.get("reason"), r.get("tx")), (4, "E_UNREACHABLE".to_string(), first.clone()), "another shape: {}", r.text);
    assert_eq!((n.broadcasts(), n.asked("eth_estimateGas")), (1, 0), "another shape: nothing new");
    n.set(Scene { receipt: included(1), ..Scene::default() });
    let r = h.send(&n);
    assert_eq!((r.code, r.get("txHash")), (0, first.clone()), "in the block: {}", r.text);
    assert_eq!(r.out.member("receipt").and_then(|x| x.member("block")), Some(&eravon::json::Value::Int(64)));
    assert_eq!(n.broadcasts(), 1, "in the block: nothing new");
    assert_eq!(recorded(&h.record()), vec![], "done: its end is known");
    n.set(Scene { pending: Some(1), latest: 1, ..Scene::default() });
    let r = h.send(&n);
    assert_eq!(n.broadcasts(), 2, "sent afresh: {}", r.text);
    assert_eq!(r.get("txHash"), n.hash(1));
}

#[test]
fn a_void_then_a_send_refused_again_answers_with_the_new_hash() {
    let h = Home::new("rerun-void-again");
    let n = node();
    n.set(Scene { refuse: true, ..Scene::default() });
    let _ = h.send(&n);
    n.set(Scene { latest: 1, pending: Some(1), ..Scene::default() });
    assert_eq!(h.send(&n).get("reason"), "E_V_SENT_VOID");
    n.set(Scene { refuse: true, latest: 1, pending: Some(1), ..Scene::default() });
    let r = h.send(&n);
    let second = n.hash(1);
    assert_eq!((r.code, r.get("reason"), r.get("tx")), (1, "E_SEND_REFUSED".to_string(), second), "{}", r.text);
    assert_eq!(recorded(&h.record()).len(), 1);
}

#[test]
fn of_two_sent_at_one_nonce_the_one_in_a_block_is_the_answer() {
    let h = Home::new("rerun-one-included");
    let n = node();
    n.set(Scene { refuse: true, ..Scene::default() });
    let _ = h.send(&n);
    n.set(Scene { refuse: true, base: Some(ABOVE), ..Scene::default() });
    let _ = h.send(&n);
    assert_eq!(recorded(&h.record()).len(), 2, "the first priced out: signed again, both kept");
    n.set(Scene { receipt: included(1), latest: 1, pending: Some(1), ..Scene::default() });
    let r = h.send(&n);
    assert_eq!((r.code, r.get("txHash")), (0, n.hash(0)), "{}", r.text);
    assert_eq!(n.broadcasts(), 2, "nothing new");
    assert_eq!(recorded(&h.record()), vec![], "the other at its nonce can never be included");
}

const ABOVE: &str = "0x12a05f200";

#[test]
fn held_by_no_node_with_its_nonce_unused_the_same_bytes_go_out_again() {
    let h = Home::new("rerun-unused");
    let n = node();
    n.set(Scene { refuse: true, ..Scene::default() });
    let _ = h.send(&n);
    for base in ["0x35a4e900", "0x3b9aca00"] {
        n.set(Scene { refuse: true, base: Some(base), latest: 0, pending: Some(5), ..Scene::default() });
        let r = h.send(&n);
        let raws = n.raws.lock().unwrap_or_else(|e| e.into_inner()).clone();
        assert!(raws.len() > 1 && raws.iter().all(|x| *x == raws[0]), "victim: one whose transaction did not make a block and who runs the command again: a second one at its nonce, which a node holding the first refuses as underpriced: {}", r.text);
        assert_eq!(recorded(&h.record()).iter().map(|(nonce, _)| *nonce).collect::<Vec<_>>(), vec![0], "one row still");
    }
    assert_eq!(n.broadcasts(), 3);
}

#[cfg(unix)]
#[allow(clippy::permissions_set_readonly_false)]
#[test]
fn a_hash_that_cannot_be_landed_sends_nothing() {
    let h = Home::new("rerun-unlanded");
    let n = node();
    let at = h.record();
    std::fs::create_dir_all(&at).expect("the record's folder");
    let mut p = std::fs::metadata(&at).expect("meta").permissions();
    p.set_readonly(true);
    std::fs::set_permissions(&at, p.clone()).expect("read-only");
    let r = h.send(&n);
    p.set_readonly(false);
    std::fs::set_permissions(&at, p).expect("back");
    assert_eq!((r.code, r.get("reason")), (4, "E_V_IO".to_string()), "{}", r.text);
    assert_eq!(n.broadcasts(), 0, "nothing broadcast");
}

#[test]
fn a_record_that_does_not_read_signs_nothing() {
    let n = node();
    for (form, name, bytes) in [("notJson", "0", &b"not json"[..]), ("notNumbered", "x", &b"{}"[..]), ("noTx", "0", &b"{\"nonce\":\"0x0\"}"[..]), ("nonceNotAQuantity", "0", &b"{\"nonce\":7,\"tx\":\"0x00\"}"[..])] {
        let h = Home::new(&format!("rerun-{form}"));
        let at = h.record();
        std::fs::create_dir_all(&at).expect("the record's folder");
        std::fs::write(at.join(name), bytes).expect("a record that does not read");
        let r = h.send(&n);
        assert_eq!((r.code, r.get("reason")), (4, "E_V_IO".to_string()), "{form}: {}", r.text);
        assert!(r.get("detail").contains(&at.display().to_string()), "{form}: the record named: {}", r.get("detail"));
        assert_eq!(n.broadcasts(), 0, "{form}: nothing signed or sent");
    }
}

#[test]
fn a_machine_folder_that_does_not_read_signs_nothing() {
    let h = Home::new("rerun-pointer");
    let n = node();
    let ptr = eravon_os::machine::pointer_dir(&h.home).join(eravon_os::machine::POINTER);
    std::fs::create_dir_all(ptr.parent().expect("a parent")).expect("the pointer's folder");
    std::fs::write(&ptr, "../not a path inside\n").expect("a pointer that does not read");
    let r = h.send(&n);
    assert_ne!(r.code, 0, "{}", r.text);
    assert_eq!(n.broadcasts(), 0, "nothing signed or sent");
}

#[test]
fn a_record_keeps_any_nonce() {
    let h = Home::bare("rerun-nonces");
    let at = h.root.join("record");
    eravon_send::sent::land(&at, &seal(&at), 0, &[1u8; 32]).expect("landed");
    eravon_send::sent::land(&at, &seal(&at), u64::MAX, &[2u8; 32]).expect("landed");
    assert_eq!(recorded(&at), vec![(0, [1u8; 32]), (u64::MAX, [2u8; 32])]);
}

#[test]
fn the_record_is_sealed_to_the_sending_key() {
    let h = Home::bare("rerun-sealed");
    let at = h.root.join("record");
    let tx = [0xabu8; 32];
    eravon_send::sent::land(&at, &seal(&at), 7, &tx).expect("landed");
    let hex_tx = eravon::hexfmt::encode(&tx);
    for e in std::fs::read_dir(&at).expect("the folder") {
        let bytes = std::fs::read(e.expect("an item").path()).expect("reads");
        assert!(!bytes.windows(hex_tx.len() - 2).any(|w| w == hex_tx[2..].as_bytes()), "no hash in the clear");
    }
    let other = eravon_send::sent::Seal::of(&[0x11u8; 32], &at);
    assert!(eravon_send::sent::read(&at, &other).is_err(), "another key reads nothing");
    assert_eq!(eravon_send::sent::read(&at, &seal(&at)).expect("read"), vec![(7, tx)], "the same key reads it back");
    let plain = h.root.join("plain");
    std::fs::create_dir_all(&plain).expect("a folder");
    std::fs::write(plain.join("0"), format!("{{\"nonce\":\"0x3\",\"tx\":\"{hex_tx}\"}}")).expect("written");
    assert_eq!(eravon_send::sent::read(&plain, &seal(&plain)).expect("read"), vec![(3, tx)], "a 0.1.x record still reads");
}

#[test]
fn a_reverted_inclusion_is_said_once_and_the_next_run_sends_afresh() {
    let h = Home::new("rerun-reverted");
    let n = node();
    n.set(Scene { refuse: true, ..Scene::default() });
    let _ = h.send(&n);
    let first = n.hash(0);
    n.set(Scene { receipt: included(0), latest: 1, pending: Some(1), ..Scene::default() });
    let r = h.send(&n);
    assert_eq!(r.code, 1, "{}", r.text);
    assert!(r.text.contains("E_V_REVERTED") && r.text.contains(&first), "{}", r.text);
    assert_eq!(n.broadcasts(), 1, "nothing sent on the run that found it");
    assert!(recorded(&h.record()).is_empty(), "marked done");
    n.set(Scene { latest: 1, pending: Some(1), ..Scene::default() });
    let r = h.send(&n);
    assert_eq!(n.broadcasts(), 2, "sent afresh: {}", r.text);
}

#[test]
fn a_hidden_file_beside_the_record_is_not_a_record() {
    let h = Home::new("rerun-hidden");
    let n = node();
    let at = h.record();
    std::fs::create_dir_all(&at).expect("the record's folder");
    std::fs::write(at.join(".DS_Store"), b"\0\0\0\x01Bud1").expect("a hidden file");
    n.set(Scene { refuse: true, ..Scene::default() });
    let r = h.send(&n);
    assert_eq!(n.broadcasts(), 1, "signed and sent: {}", r.text);
    assert_eq!(recorded(&at).len(), 1);
}

#[test]
fn a_home_handed_through_the_systems_variable_keeps_its_record_apart() {
    let h = Home::new("rerun-apart");
    let n = node();
    n.set(Scene { refuse: true, ..Scene::default() });
    let r = h.send(&n);
    assert_eq!(n.broadcasts(), 1, "signed and sent: {}", r.text);
    assert_eq!(recorded(&h.record()).len(), 1, "recorded under the home it was handed");
    let other = Home::new("rerun-apart-other");
    assert!(!other.record().exists(), "nothing under another home");
    let r = other.send(&n);
    assert_eq!(n.broadcasts(), 2, "the other home starts from nothing and sends: {}", r.text);
    assert_eq!(n.asked("eth_getTransactionByHash"), 0, "and asks about nothing it did not send");
}

#[cfg(unix)]
#[allow(clippy::permissions_set_readonly_false)]
#[test]
fn a_home_that_cannot_be_written_sends_nothing() {
    let h = Home::new("rerun-unwritable");
    let n = node();
    let m = h.machine();
    let mut p = std::fs::metadata(&m).expect("meta").permissions();
    p.set_readonly(true);
    std::fs::set_permissions(&m, p.clone()).expect("read-only");
    let r = h.send(&n);
    p.set_readonly(false);
    std::fs::set_permissions(&m, p).expect("back");
    assert_ne!(r.code, 0, "{}", r.text);
    assert_eq!(n.broadcasts(), 0, "nothing broadcast");
}

#[cfg(unix)]
#[test]
fn no_home_sends_nothing() {
    let h = Home::bare("rerun-nohome");
    let n = node();
    for (form, r) in [
        ("unset", h.send_where(&n, |c| {
            c.env_remove(eravon_os::HOME_VAR);
        })),
        ("empty", h.send_where(&n, |c| {
            c.env(eravon_os::HOME_VAR, "");
        })),
    ] {
        assert_ne!(r.code, 0, "{form}: {}", r.text);
    }
    assert_eq!(n.broadcasts(), 0, "nothing broadcast");
}

#[test]
fn a_data_folder_named_holds_what_is_sent_and_the_home_is_left_alone() {
    let h = Home::new("data-home");
    let d = h.root.join("data-named").join("not-there-yet");
    let before = tree(&h.home);
    let n = node();
    n.set(Scene { refuse: true, ..Scene::default() });
    let r = h.send_where(&n, |c| {
        c.env(eravon_os::DATA_VAR, &d);
    });
    assert_eq!((r.code, r.get("reason")), (1, "E_SEND_REFUSED".to_string()), "{}", r.text);
    assert_eq!(n.broadcasts(), 1, "sent");
    assert_eq!(recorded(&h.record_in(&eravon_os::machine_default(&d, true))).len(), 1, "landed in the named folder, made where it was not");
    assert_eq!(tree(&h.home), before, "the system's place for this home: not a byte");
}

#[test]
fn a_data_folder_not_named_in_full_is_refused_by_name_and_nothing_is_written() {
    let h = Home::new("data-rel");
    let cwd = h.root.join("cwd");
    std::fs::create_dir_all(&cwd).expect("a working folder");
    let before = tree(&h.home);
    let n = node();
    for rel in ["data", "./data", "../data"] {
        let r = h.send_where(&n, |c| {
            c.current_dir(&cwd).env(eravon_os::DATA_VAR, rel);
        });
        assert_eq!(r.code, 2, "{rel}: misuse: {}", r.err);
        assert_eq!(r.err.lines().next().unwrap_or_default(), format!("E_ARGS {}", eravon_os::DATA_VAR), "{rel}: the variable named");
        assert_eq!(tree(&cwd), Vec::new(), "{rel}: not joined to the current folder");
        assert_eq!(tree(&h.home), before, "{rel}: not the system's place either");
    }
    assert_eq!(n.broadcasts(), 0, "nothing signed or sent");
}

#[cfg(not(windows))]
#[test]
fn a_data_folder_named_as_a_file_is_refused_where_it_is_read() {
    let h = Home::new("data-file");
    let f = h.root.join("a-file");
    std::fs::write(&f, b"not a folder").expect("a file");
    let before = tree(&h.home);
    let n = node();
    let r = h.send_where(&n, |c| {
        c.env(eravon_os::DATA_VAR, &f);
    });
    assert_ne!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(n.broadcasts(), 0, "nothing signed or sent");
    assert_eq!(std::fs::read(&f).expect("the file"), b"not a folder", "the file left as it was");
    assert_eq!(tree(&h.home), before, "not the system's place instead");
}

#[cfg(unix)]
#[allow(clippy::permissions_set_readonly_false)]
#[test]
fn a_data_folder_without_write_permission_is_refused_where_it_is_written() {
    let h = Home::new("data-ro");
    let d = h.root.join("data-ro");
    std::fs::create_dir_all(&d).expect("a folder");
    let before = tree(&h.home);
    let n = node();
    let mut p = std::fs::metadata(&d).expect("meta").permissions();
    p.set_readonly(true);
    std::fs::set_permissions(&d, p.clone()).expect("read-only");
    let r = h.send_where(&n, |c| {
        c.env(eravon_os::DATA_VAR, &d);
    });
    p.set_readonly(false);
    std::fs::set_permissions(&d, p).expect("back");
    assert_ne!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(n.broadcasts(), 0, "nothing signed or sent");
    assert_eq!(tree(&d), Vec::new(), "nothing written there");
    assert_eq!(tree(&h.home), before, "not the system's place instead");
}

#[cfg(unix)]
#[test]
fn no_home_with_a_data_folder_named_sends_and_keeps_its_record_there() {
    let h = Home::new("data-no-home");
    let d = h.root.join("data-no-home");
    std::fs::create_dir_all(&d).expect("a folder");
    let n = node();
    n.set(Scene { refuse: true, ..Scene::default() });
    let r = h.send_where(&n, |c| {
        c.env_remove(eravon_os::HOME_VAR).env(eravon_os::DATA_VAR, &d);
    });
    assert_eq!((r.code, r.get("reason")), (1, "E_SEND_REFUSED".to_string()), "{} {}", r.text, r.err);
    assert_eq!(n.broadcasts(), 1, "sent: the home is not asked");
    assert_eq!(recorded(&h.record_in(&eravon_os::machine_default(&d, true))).len(), 1, "kept in the named folder");
}

#[test]
fn every_node_refusing_the_transaction_itself_is_a_named_refusal_and_one_that_takes_it_sends_it() {
    let h = Home::new("two-refuse");
    let (a, b) = (node(), node());
    a.set(Scene { refuse: true, ..Scene::default() });
    b.set(Scene { refuse: true, ..Scene::default() });
    let both = |h: &Home| {
        let mut args = h.send_args(&a);
        let at = args.iter().position(|x| *x == a.url.as_str()).expect("the first node") + 1;
        args.splice(at..at, ["--endpoint", b.url.as_str()]);
        h.run(&args, |_| {})
    };
    let r = both(&h);
    assert_eq!((r.code, r.get("reason")), (1, "E_SEND_REFUSED".to_string()), "victim: one whose every node refused the transaction itself, told it is unknown: {}", r.text);
    assert_eq!(r.get("detail").matches("insufficient funds").count(), 2, "each node's own words: {}", r.text);
    assert!(!r.get("tx").is_empty() && recorded(&h.record()).len() == 1, "the transaction named and its record kept: {}", r.text);
    b.set(Scene::default());
    let r = both(&h);
    assert_ne!(r.get("reason"), "E_SEND_REFUSED", "one node took it: not a refusal: {}", r.text);
}

#[test]
fn a_run_again_after_a_refusal_signs_with_the_gas_limit_given_now() {
    let h = Home::new("refused-gas");
    let n = node();
    n.set(Scene { refuse: true, ..Scene::default() });
    let r = h.send(&n);
    assert_eq!(r.get("reason"), "E_SEND_REFUSED", "{}", r.text);
    n.set(Scene { latest: 0, pending: Some(0), ..Scene::default() });
    let mut args = h.send_args(&n);
    args.extend(["--gas-limit", "90000"]);
    let r = h.run(&args, |_| {});
    let raw = n.raws.lock().unwrap_or_else(|e| e.into_inner()).last().cloned().expect("a second broadcast");
    let Some(eravon_chain::rlp::Item::List(items)) = eravon_chain::rlp::decode_all(&raw[1..]) else { panic!("a typed transaction") };
    let Some(eravon_chain::rlp::Item::Bytes(g)) = items.get(4) else { panic!("its gas limit") };
    let gas = g.iter().fold(0u64, |a, b| (a << 8) | u64::from(*b));
    assert_eq!(gas, 90_000, "victim: one refused for gas too low who raised it and was refused again for the same cause: {}", r.text);
}

