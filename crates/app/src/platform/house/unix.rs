pub fn system_home() -> String {
    eravon_os::user_home().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn downloads_dir(home: &str) -> String {
    std::path::Path::new(home).join("Downloads").to_string_lossy().into_owned()
}

pub fn console() -> bool {
    true
}

pub fn alert(_text: &str) {}

pub fn run(bin: &str, args: &[&str]) -> Result<(), String> {
    let st = eravon_os::spawn(std::process::Command::new(bin).args(args)).and_then(|mut c| c.wait()).map_err(|e| crate::fill!(crate::house::i18n::Key::ErrCantStart; bin, e.to_string()))?;
    if st.success() { Ok(()) } else { Err(crate::fill!(crate::house::i18n::Key::ErrExited; bin, format!("{:?}", st.code()))) }
}

pub fn launch(bin: &str, args: &[&str]) -> Result<(), String> {
    let mut c = eravon_os::spawn(std::process::Command::new(bin).args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()))
        .map_err(|e| crate::fill!(crate::house::i18n::Key::ErrCantStart; bin, e.to_string()))?;
    std::thread::spawn(move || {
        let _ = c.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn launch_returns_while_the_opener_is_still_running() {
        let t = std::time::Instant::now();
        assert!(super::launch("sh", &["-c", "sleep 5"]).is_ok());
        assert!(t.elapsed() < std::time::Duration::from_secs(2));
    }

    #[test]
    fn launch_says_when_the_opener_cannot_start() {
        assert!(super::launch("eravon-no-such-opener", &[]).is_err());
    }
}
