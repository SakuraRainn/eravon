pub use super::unix::{alert, console, downloads_dir, system_home};

pub fn open_url(url: &str) -> Result<(), String> {
    super::unix::launch("xdg-open", &[url])
}

pub fn opens(url: &str) -> Result<bool, String> {
    let scheme = super::scheme_of(url).ok_or_else(|| format!("{url}:不是带协议名的链接"))?;
    let child = eravon_os::spawn(std::process::Command::new("xdg-mime").args(["query", "default", &format!("x-scheme-handler/{scheme}")]).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()))
        .map_err(|e| crate::fill!(crate::house::i18n::Key::ErrCantStart; "xdg-mime", e.to_string()))?;
    let out = child.wait_with_output().map_err(|e| crate::fill!(crate::house::i18n::Key::ErrCantStart; "xdg-mime", e.to_string()))?;
    Ok(out.status.success() && !String::from_utf8_lossy(&out.stdout).trim().is_empty())
}

pub fn reveal(path: &str) -> Result<(), String> {
    let dir = std::path::Path::new(path).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
    super::unix::launch("xdg-open", &[&dir])
}

pub const COMMAND_WORD: &str = "key.commandOther";

pub const LINK_DELIVERY: &str = "argv";

pub fn arm_links() -> Result<(), String> {
    let exe = match std::env::var_os("APPIMAGE").filter(|v| !v.is_empty()) {
        Some(image) => std::path::PathBuf::from(image),
        None => std::env::current_exe().map_err(|e| format!("登记不了 eravon:// 链接:找不到本程序的位置:{e}"))?,
    };
    let scheme = eravon_literals::literals::URL_SCHEME;
    let base = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map(std::path::PathBuf::from).unwrap_or_else(|| std::path::Path::new(&system_home()).join(".local").join("share"));
    let dir = base.join("applications");
    let name = format!("{scheme}-url.desktop");
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec=\"{}\" {} --url %u\nNoDisplay=true\nTerminal=false\nMimeType=x-scheme-handler/{scheme};\n",
        crate::app_name::APP_NAME,
        exe.display().to_string().replace('\\', "\\\\").replace('"', "\\\""),
        crate::house::seam::V_WINDOW
    );
    std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(dir.join(&name), entry)).map_err(|e| format!("登记不了 eravon:// 链接:写不进 {}:{e}", dir.display()))?;
    super::unix::run("xdg-mime", &["default", &name, &format!("x-scheme-handler/{scheme}")]).map_err(|e| format!("登记不了 eravon:// 链接:{e}"))
}
