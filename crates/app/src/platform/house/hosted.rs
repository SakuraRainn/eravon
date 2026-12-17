type Opener = std::sync::Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;

static OPENER: std::sync::RwLock<Option<Opener>> = std::sync::RwLock::new(None);
static OUTBOX: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub fn set_opener(f: impl Fn(&str) -> Result<(), String> + Send + Sync + 'static) {
    *OPENER.write().unwrap_or_else(|e| e.into_inner()) = Some(std::sync::Arc::new(f));
}

pub fn set_outbox(dir: &str) -> Result<(), String> {
    if dir.is_empty() || !std::path::Path::new(dir).is_absolute() {
        return Err(format!("the outbox must be an absolute path, not {dir:?}"));
    }
    match OUTBOX.set(dir.to_string()) {
        Ok(()) => Ok(()),
        Err(again) if OUTBOX.get() == Some(&again) => Ok(()),
        Err(again) => Err(format!("the outbox is already {:?}; not set to {again:?}", OUTBOX.get().map(String::as_str).unwrap_or_default())),
    }
}

pub fn system_home() -> String {
    eravon_os::user_home().map(|h| h.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn downloads_dir(_home: &str) -> String {
    let Some(o) = OUTBOX.get() else { return String::new() };
    let kept = std::path::Path::new(o).parent().map(|p| p.join("kept")).unwrap_or_else(|| std::path::PathBuf::from(o));
    let _ = std::fs::create_dir_all(&kept);
    kept.display().to_string()
}

pub fn open_url(url: &str) -> Result<(), String> {
    let opener = OPENER.read().unwrap_or_else(|e| e.into_inner()).clone();
    match opener {
        Some(f) => f(url),
        None => Err(format!("打不开 {url}:宿主没有接上打开链接的口")),
    }
}

pub fn opens(url: &str) -> Result<bool, String> {
    super::scheme_of(url).map(|_| true).ok_or_else(|| format!("{url}:不是带协议名的链接"))
}

pub fn reveal(path: &str) -> Result<(), String> {
    Err(format!("{path}:手机上没有文件夹可显示"))
}

pub const COMMAND_WORD: &str = "key.commandOther";

pub const LINK_DELIVERY: &str = "host";

pub fn arm_links() -> Result<(), String> {
    Ok(())
}

pub fn console() -> bool {
    false
}

pub fn alert(_text: &str) {}

#[cfg(test)]
mod tests {
    #[test]
    fn the_outbox_is_the_hosts_folder_set_once_and_none_set_is_no_folder() {
        assert_eq!(super::downloads_dir("/home/x"), "", "none set: no folder, which the seam refuses by name");
        assert!(super::set_outbox("").is_err());
        assert!(super::set_outbox("relative/out").is_err());
        assert_eq!(super::downloads_dir("/home/x"), "", "a refused folder is not kept");
        let out = std::env::temp_dir().join("eravon-outbox").to_string_lossy().into_owned();
        assert_eq!(super::set_outbox(&out), Ok(()));
        assert_eq!(super::set_outbox(&out), Ok(()), "the same again is no change");
        let other = std::env::temp_dir().join("eravon-outbox-other").to_string_lossy().into_owned();
        let e = super::set_outbox(&other).expect_err("a different one");
        assert!(e.contains("already") && e.contains(&format!("{other:?}")), "{e}");
        let kept = std::path::Path::new(&out).parent().map(|p| p.join("kept")).expect("a parent").display().to_string();
        assert_eq!(super::downloads_dir("/home/x"), kept, "the first stands, and fetched files are kept beside it where a start does not clear them");
    }

    #[test]
    fn links_open_through_the_hosts_opener_the_last_one_set() {
        assert!(super::open_url("https://a.example").expect_err("no opener").contains("https://a.example"));
        super::set_opener(|_| Err("first".to_string()));
        let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let kept = seen.clone();
        super::set_opener(move |u| {
            kept.lock().expect("seen").push(u.to_string());
            Ok(())
        });
        assert_eq!(super::open_url("https://a.example/x"), Ok(()));
        assert_eq!(*seen.lock().expect("seen"), vec!["https://a.example/x".to_string()]);
    }
}
