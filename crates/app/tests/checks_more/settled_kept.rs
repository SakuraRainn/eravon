#[test]
fn a_part_the_desktop_cannot_write_for_the_store_locked_is_told_apart() {
    if super::alone_in(module_path!(), "a_part_the_desktop_cannot_write_for_the_store_locked_is_told_apart") {
        return;
    }
    super::vault_open();
    let keep = app::chainx::settled_keeper().expect("a keeper");
    assert_eq!(keep.save("notes", b"{}"), Ok(()), "written while open");
    eravon_seal::keybox::lock();
    assert_eq!(keep.save("notes", b"{}"), Err(eravon_chain::settled::Unkept::Locked), "the lock's write: told apart, never said");
}

#[test]
fn a_part_read_under_a_key_since_replaced_is_dropped_and_said_by_nobody() {
    if super::alone_in(module_path!(), "a_part_read_under_a_key_since_replaced_is_dropped_and_said_by_nobody") {
        return;
    }
    super::vault_open();
    let keep = app::chainx::settled_keeper().expect("a keeper");
    assert_eq!(keep.save("notes", b"{}"), Ok(()), "written under the key it was read under");
    assert!(keep.load("notes").is_some());
    let mut slots: Vec<(String, Vec<u8>)> = Vec::new();
    for a in app::keybox::accounts().expect("the accounts") {
        if let Some(b) = app::keybox::get(&a).expect("a slot") {
            slots.push((a, b));
        }
    }
    let nb = app::keybox::build_new(app::keybox::PinFor::New("48261937"), None, &slots).expect("a new book");
    app::keybox::stage_new(&nb).expect("staged");
    app::keybox::commit_new(nb).expect("the key replaced");
    let _ = eravon_chain::settled::unkept();
    assert_eq!(keep.save("notes", b"{}"), Err(eravon_chain::settled::Unkept::KeyChanged), "read under the key replaced: dropped");
    assert_eq!(keep.load("notes"), None, "nor read back under the new key");
    assert!(eravon_chain::settled::unkept().is_empty(), "said by nobody");
}

#[test]
fn a_read_whose_source_moved_on_keeps_its_part_in_the_machines_room_and_writes_nothing_home() {
    if super::alone_in(module_path!(), "a_read_whose_source_moved_on_keeps_its_part_in_the_machines_room_and_writes_nothing_home") {
        return;
    }
    super::vault_open();
    let machine = app::home::machine_dir().expect("the machine directory");
    let home = std::env::temp_dir().join(format!("eravon-aside-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let part = format!("aside{}", std::process::id());
    let mut t = app::task::Tasks::new();
    let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
    type Said = (Result<(), eravon_chain::settled::Unkept>, Option<app::fault::Known>, Result<(), eravon_chain::settled::Unkept>, bool);
    let (said_tx, said_rx) = std::sync::mpsc::channel::<Said>();
    let (p, h, room) = (part.clone(), home.clone(), machine.join(eravon_send::checked::DIR));
    let _ = t.spawn(app::task::Kind::Wallet, move || {
        let _ = go_rx.recv();
        let kept = app::chainx::settled_keeper().expect("a keeper").save(&p, b"{\"kept\":1}");
        let home_write = app::home::put_at(&h, "moved-on", b"x").err().and_then(|f| f.which());
        let was = std::fs::metadata(&room).map(|m| m.permissions());
        if let Ok(w) = &was {
            let mut ro = w.clone();
            ro.set_readonly(true);
            let _ = std::fs::set_permissions(&room, ro);
        }
        let unwritable = app::chainx::settled_keeper().expect("a keeper").save(&format!("{p}x"), b"{}");
        if let Ok(w) = was {
            let _ = std::fs::set_permissions(&room, w);
        }
        let held_again = std::panic::catch_unwind(|| app::task::aside(|| -> () { panic!("inside") })).is_err() && app::task::ticket_void();
        let _ = said_tx.send((kept, home_write, unwritable, held_again));
        Ok(app::task::Done::Path(None))
    });
    t.new_epoch();
    let _ = go_tx.send(());
    let (kept, home_write, unwritable, held_again) = said_rx.recv_timeout(std::time::Duration::from_secs(30)).expect("the task ran");
    assert!(matches!(unwritable, Err(eravon_chain::settled::Unkept::Said(_))), "a machine's room it cannot write is still said: {unwritable:?}");
    assert!(held_again, "the ticket is back after a panic inside");
    assert_eq!(kept, Ok(()), "the part read lands in the machine's room though the source moved on");
    assert_eq!(home_write, Some(app::fault::Known::HomeUnreachable), "a write into the home it left is still refused");
    assert!(machine.join(eravon_send::checked::DIR).join(eravon_send::checked::logs_file(&part)).exists(), "the machine's copy is there");
    assert_eq!(app::chainx::settled_keeper().expect("a keeper").load(&part).as_deref(), Some(&b"{\"kept\":1}"[..]), "the next read takes up from it");
    assert!(!home.join("moved-on").exists(), "nothing written home");
    assert!(eravon_chain::settled::unkept().is_empty(), "nothing said unkept");
    let _ = std::fs::remove_file(machine.join(eravon_send::checked::DIR).join(eravon_send::checked::logs_file(&part)));
    let _ = std::fs::remove_dir_all(&home);
}
