use eravon_vault::places::{self, Places, ACCOUNT};

fn at(dir: &std::path::Path) -> Places {
    Places { key_account: ACCOUNT.to_string(), machine_dir: Some(dir.to_path_buf()), user_home: None }
}

#[test]
fn in_a_test_build_a_read_before_any_place_lands_nowhere_real_and_a_second_place_is_refused() {
    // SAFETY: this test binary holds one test; nothing else reads the environment meanwhile.
    unsafe {
        std::env::set_var(eravon_os::HOME_VAR, "/eravon-no-such-home");
        std::env::remove_var(eravon_os::DATA_VAR);
    }
    let read = places::get().clone();
    assert!(read.machine_dir.is_none() && read.user_home.as_ref().is_some_and(|h| h.starts_with(std::env::temp_dir())), "victim: one whose real key box a test opens because it read the data place before setting one: {read:?}");
    let machine = eravon_vault::home::machine_dir().expect("a machine folder");
    assert!(machine.starts_with(std::env::temp_dir()), "the folder it leads to is the run's own: {}", machine.display());
    let other = std::panic::catch_unwind(|| places::set(at(&std::env::temp_dir().join("eravon-place-guard"))));
    assert!(other.is_err(), "victim: a test that set its own place after one was read, and silently used the other");
    assert!(eravon_vault::testing::same(places::get(), &read), "the place stays");
}
