use crate::windows::Own;

pub const WINDOWS: Own = Own {
    product: "Eravon",
    publisher: "Kaptonia",
    folder: "Eravon",
    menu: "Eravon",
    registry: r"Software\Kaptonia\Eravon",
    upgrade: "0514387F-2674-493B-A038-EBD090A1AC0C",
    menu_id: "7544DF54-145E-4102-9D62-F0032375672A",
    desktop_id: "591AC264-18BC-4DBF-B792-BCBCB027490A",
    machine_path_id: "6A00EEA3-7DF4-4F9C-A595-642000A7B496",
    user_path_id: "E1A915FC-A254-4F4C-A3E4-D7EAB62307B2",
    url: "https://github.com/kaptonia/eravon",
    stem: "ERAVON",
    window_exe: "eravon-app.exe",
    cli_exe: "eravon-cli.exe",
    data: "ERAVON",
    licences: LICENCES,
};

pub const LICENCES: &[&str] = &["LICENSE-NOTICE", "LICENSE", "LICENSE-CC0"];

pub const RELEASE_FEATURES: &str = "app/real-notify";

#[cfg(test)]
mod tests {
    use super::RELEASE_FEATURES;

    fn root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn every_release_line_builds_with_the_one_release_feature_set_windows_included() {
        for script in ["packaging/macos/build.sh", "packaging/linux/build.sh", "packaging/linux/cross-build.sh"] {
            let text = std::fs::read_to_string(root().join(script)).unwrap_or_else(|e| panic!("{script}: {e}"));
            assert!(text.lines().any(|l| l.trim() == format!("FEATURES={RELEASE_FEATURES}")), "{script} builds with the release features");
        }
        let windows = std::fs::read_to_string(root().join("crates/eravon-pack/src/windows.rs")).expect("windows.rs");
        let build = windows.lines().find(|l| l.contains(r#"["build", "--release", "--locked", "--target", target"#)).expect("the Windows build command");
        assert!(build.contains(r#""--features", crate::own::RELEASE_FEATURES"#), "victim: one who installed the Windows package, gets no system notification and finds each notice written in plain text into the data folder: {build}");
    }
}

