fn root_file(rel: &str) -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(rel);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn packaging(rel: &str) -> String {
    root_file(&format!("packaging/{rel}"))
}

fn plist_value(plist: &str, key: &str) -> Option<String> {
    let after = plist.split(&format!("<key>{key}</key>")).nth(1)?;
    let open = after.find("<string>")? + "<string>".len();
    let close = after.find("</string>")?;
    Some(after.get(open..close)?.to_string())
}

fn spelled_as_before(text: &str) -> bool {
    text.match_indices("ERAVON").any(|(at, w)| !text[at + w.len()..].starts_with(['_', '-']))
}

#[test]
fn the_name_the_system_shows_is_the_apps_name() {
    let name = app::app_name::APP_NAME;
    assert_eq!(name, "Eravon");
    let plist = packaging("macos/Info.plist");
    assert_eq!(plist_value(&plist, "CFBundleName").as_deref(), Some(name), "macOS CFBundleName");
    assert_eq!(plist_value(&plist, "CFBundleDisplayName").as_deref(), Some(name), "macOS CFBundleDisplayName");
    let desktop = packaging("linux/eravon-app.desktop");
    let entry: Vec<&str> = desktop.lines().filter_map(|l| l.strip_prefix("Name=")).collect();
    assert_eq!(entry, [name], "Linux desktop entry Name");
    assert_eq!(app::lang::t(app::lang::Key::AppName), name, "the window's own name");
    assert_eq!(app::house::bundle::APP_DIR, format!("{name}.app"), "the bundle the desktop lays out itself");
    assert_eq!(app::house::bundle::BUNDLE_NAME, name);
}

#[test]
fn the_packages_carry_the_apps_name_and_the_data_keeps_its_folder() {
    let name = app::app_name::APP_NAME;
    let control = packaging("linux/control");
    let described: Vec<&str> = control.lines().filter_map(|l| l.strip_prefix("Description: ")).collect();
    assert_eq!(described.len(), 1, "packaging/linux/control has one Description");
    assert!(described[0].starts_with(&format!("{name} ")), "packaging/linux/control Description: {}", described[0]);
    let mac = packaging("macos/build.sh");
    let bundles: Vec<&str> = mac.split(|c: char| !(c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_')).filter(|w| w.ends_with(".app")).collect();
    assert!(bundles.len() >= 4, "packaging/macos/build.sh names its bundle: {bundles:?}");
    for b in &bundles {
        assert_eq!(*b, format!("{name}.app"), "packaging/macos/build.sh bundle name");
    }
    assert!(mac.contains(&format!("-volname \"{name} $VERSION\"")), "packaging/macos/build.sh disk image volume name");
    for (file, text) in [("packaging/macos/build.sh", &mac), ("packaging/linux/control", &control)] {
        assert!(!spelled_as_before(text), "{file} still spells the name as before");
    }
    assert_eq!((eravon_os::APP_FOLDER, eravon_os::DATA_FOLDER, eravon_vault::home::HOME_STEM), ("ERAVON", "ERAVON", "ERAVON"), "the data folders keep their name");
    assert_eq!(eravon_literals::literals::BUNDLE_ID, "com.kaptonia.eravon.app", "the bundle id stays");
}

#[test]
fn the_sentences_that_name_the_app_say_its_name() {
    use app::lang::Key;
    use eravon_cli::out::Said;
    let name = app::app_name::APP_NAME;
    let (zh, en) = Said::Sealed.words();
    assert!(zh.contains(name) && en.contains(name), "the command line's Sealed: {zh} / {en}");
    for s in Said::ALL {
        let (zh, en) = s.words();
        assert!(!spelled_as_before(zh) && !spelled_as_before(en), "the command line's {s:?}: {zh} / {en}");
    }
    for k in [Key::SaidNoWindowFailed, Key::SaidNoWindowArgs, Key::FaultWhatBackupNotOurs, Key::ToastLinkUnknownNext, Key::WriteReader] {
        let (zh, en) = app::lang::both(k);
        assert!(zh.contains(name) && en.contains(name), "{k:?}: {zh} / {en}");
    }
    assert_eq!(app::lang::both(Key::FaultWhatBackupNotOurs).1, "Not an Eravon backup.");
    for (k, zh, en) in app::lang::TABLE {
        assert!(!spelled_as_before(zh) && !spelled_as_before(en), "{k:?}: {zh} / {en}");
    }
    for k in app::fault::Known::ALL {
        let (zh, en) = app::fault::translate(k);
        assert!(!spelled_as_before(zh) && !spelled_as_before(en), "{k:?}: {zh} / {en}");
    }
    let vault_faults = root_file("crates/eravon-vault/src/vfault.rs");
    assert!(vault_faults.contains(&format!("这不是 {name} 的整机备份")) && !spelled_as_before(&vault_faults), "the vault's own sentences say the name");
}
