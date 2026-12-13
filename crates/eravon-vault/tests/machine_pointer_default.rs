use eravon_os::machine::{default_dir, of, Layer, APP_DIR, POINTER};
use eravon_os::machine_default as default_for;
use eravon_vault::home::{pointer_dir, settle_machine, write_machine_pointer};

fn scratch() -> std::path::PathBuf {
    let base = if std::env::temp_dir().as_os_str().len() <= 40 { std::env::temp_dir() } else { std::path::PathBuf::from("/tmp") };
    let d = base.join(format!("evmp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("scratch");
    d
}

#[test]
fn the_default_place_keeps_no_pointer_and_another_place_keeps_one() {
    let u = scratch().join("u");
    std::fs::create_dir_all(&u).expect("user home");
    assert!(eravon_vault::places::set(eravon_vault::places::Places { key_account: eravon_vault::places::ACCOUNT.to_string(), machine_dir: None, user_home: Some(u.clone()) }));
    let ptr = pointer_dir(&u).join(POINTER);

    let s = settle_machine().expect("settled");
    assert_eq!(s.machine, default_dir(&pointer_dir(&u)));
    assert!(!ptr.exists(), "no pointer for the default place");
    assert_eq!(of(&pointer_dir(&u)).expect("read"), (default_dir(&pointer_dir(&u)), Layer::Default));

    std::fs::create_dir_all(pointer_dir(&u)).expect("pointer dir");
    std::fs::write(&ptr, format!("{}\n", default_dir(&pointer_dir(&u)).display())).expect("an old pointer");
    assert!(write_machine_pointer(&default_dir(&pointer_dir(&u))).expect("written"), "the old pointer was there to take away");
    assert!(!ptr.exists(), "and is gone");
    assert!(!write_machine_pointer(&default_dir(&pointer_dir(&u))).expect("written"), "nothing to take away a second time");

    let copy = u.parent().expect("parent").join("copy");
    std::fs::create_dir_all(default_dir(&pointer_dir(&copy))).expect("the copy");
    assert_eq!(of(&pointer_dir(&copy)).expect("read").0, default_dir(&pointer_dir(&copy)));

    let away = u.parent().expect("parent").join("away");
    std::fs::create_dir_all(&away).expect("away");
    assert!(write_machine_pointer(&away).expect("written"));
    assert!(ptr.is_file(), "a pointer for a place elsewhere");
    assert_eq!(of(&pointer_dir(&u)).expect("read"), (away, Layer::Pointer));
}

#[test]
fn the_machine_folder_stays_where_this_product_kept_it_unless_a_data_folder_is_named() {
    let u = std::env::temp_dir().join("someone");
    let folder = pointer_dir(&u);
    let kept = if cfg!(target_os = "macos") {
        u.join("Library").join("Application Support").join("ERAVON")
    } else {
        folder.join(APP_DIR)
    };
    assert_eq!(default_for(&folder, false), kept, "no data folder named: the machine folder where every earlier version kept it");
    assert_eq!(default_dir(&folder), kept, "the variable unset in this process: the same place");
    let named = std::env::temp_dir().join("elsewhere");
    assert_eq!(default_for(&named, true), named.join(APP_DIR), "a data folder named: the machine folder inside it on every system");
}
