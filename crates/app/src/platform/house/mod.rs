#[cfg(all(unix, not(any(target_os = "android", target_os = "ios"))))]
mod unix;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as sys;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as sys;
#[cfg(any(target_os = "android", target_os = "ios", test))]
#[cfg_attr(not(any(target_os = "android", target_os = "ios")), allow(dead_code))]
mod hosted;
#[cfg(any(target_os = "android", target_os = "ios"))]
use hosted as sys;
#[cfg(any(target_os = "android", target_os = "ios"))]
pub use hosted::{set_opener, set_outbox};
pub mod frame_disk;

pub fn set_home(dir: &str) -> Result<(), String> {
    eravon_os::set_user_home(std::path::Path::new(dir))
}

pub fn home_dir(injected: &str) -> String {
    if injected.is_empty() { sys::system_home() } else { injected.to_string() }
}

pub fn downloads_dir(home: &str) -> String {
    sys::downloads_dir(home)
}

pub fn app_data_dir(home: &str) -> String {
    eravon_os::app_data_dir(std::path::Path::new(home)).to_string_lossy().into_owned()
}

pub fn open_url(url: &str) -> Result<(), String> {
    sys::open_url(url)
}

pub fn reveal(path: &str) -> Result<(), String> {
    sys::reveal(path)
}

pub fn opens(url: &str) -> Result<bool, String> {
    sys::opens(url)
}

pub(crate) fn scheme_of(url: &str) -> Option<&str> {
    let (scheme, _) = url.split_once(':')?;
    (!scheme.is_empty() && scheme.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))).then_some(scheme)
}

pub const E_URL_SCHEME: &str = "E_APP_URL_SCHEME";

pub fn foreign_ok(url: &str) -> Result<String, &'static str> {
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    let (full, rest) = if lower.starts_with("https://") {
        (url.to_string(), &url[8..])
    } else if lower.starts_with("http://") {
        (url.to_string(), &url[7..])
    } else if bare_host(url) {
        (format!("https://{url}"), url)
    } else {
        return Err(E_URL_SCHEME);
    };
    if rest.is_empty() || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(E_URL_SCHEME);
    }
    Ok(full)
}

fn bare_host(url: &str) -> bool {
    let head = url.split(['/', '?', '#']).next().unwrap_or_default();
    let host = match head.split_once(':') {
        Some((h, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => h,
        Some(_) => return false,
        None => head,
    };
    host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && !host.contains("..") && !host.chars().any(|c| c.is_whitespace() || c.is_control() || c == '@')
}


pub fn open_foreign(url: &str) -> Result<(), String> {
    let full = foreign_ok(url).map_err(str::to_string)?;
    sys::open_url(&full)
}

pub use eravon_cli::deskops::back::{back_ok, BACK_MAX, E_BACK_CHARS, E_BACK_HOST, E_BACK_LONG, E_BACK_SCHEME};

#[cfg(test)]
mod opens_tests {
    use super::*;

    #[test]
    fn a_scheme_this_system_has_no_program_for_is_answered_before_anything_is_handed_over() {
        assert_eq!(scheme_of("ethereum:0xabc@1/transfer?uint256=1"), Some("ethereum"));
        assert_eq!(scheme_of("0xabc"), None);
        assert!(opens("0xabc").is_err(), "a bare address is not a link to hand over");
        assert!(!matches!(opens("eravon-nothing-handles-this:x"), Ok(true)), "victim: a buyer sent to an app store, or shown nothing, for a link no program here takes");
        #[cfg(target_os = "macos")]
        assert_eq!(opens("https://example.com"), Ok(true), "the system browser takes https");
    }
}

#[cfg(test)]
mod foreign_tests {
    use super::*;

    #[test]
    fn only_http_and_https_addresses_from_others_documents_open() {
        for ok in ["https://chenheng.law", "http://a.example/x?y=1#z", "HTTPS://A.EXAMPLE", "Http://a"] {
            assert_eq!(foreign_ok(ok), Ok(ok.to_string()), "{ok}");
        }
        for (bare, full) in [
            ("chenheng.law", "https://chenheng.law"),
            ("shop.example:8443/item/7?x=1#top", "https://shop.example:8443/item/7?x=1#top"),
            ("a.example/path", "https://a.example/path"),
            ("律师.中国/主页", "https://律师.中国/主页"),
        ] {
            assert_eq!(foreign_ok(bare), Ok(full.to_string()), "victim: a buyer clicking a judge's homepage written without https: {bare}");
        }
        for bad in [
            "",
            "https://",
            "http://",
            "http:/a.example",
            "ftp://a.example",
            "file:///Applications/Calculator.app",
            "javascript:alert(1)",
            "x-man-page://ls",
            "mailto:someone",
            " https://a.example",
            "https://a.example/a b",
            "https://a.example\n",
            "https://a.example\u{7}",
            "xhttps://a.example",
            "localhost",
            "localhost:8080/x",
            "chenheng.law:http",
            "a.example@b",
            ".a.example",
            "a.example.",
            " a.example",
        ] {
            assert_eq!(foreign_ok(bad), Err(E_URL_SCHEME), "{bad:?}");
            assert_eq!(open_foreign(bad), Err(E_URL_SCHEME.to_string()), "nothing is handed to the system: {bad:?}");
        }
    }
}

#[cfg(test)]
mod back_tests {
    use super::*;

    #[test]
    fn a_return_address_passes_as_https_to_a_domain_or_a_dotted_app_scheme_and_nothing_else() {
        for (ok, shown) in [
            ("https://shop.example/paid?o=123", "shop.example"),
            ("HTTPS://SHOP.EXAMPLE/x", "shop.example"),
            ("https://shop.example?o=1", "shop.example"),
            ("https://shop.example:8443/x", "shop.example"),
            ("https://xn--fsqu00a.xn--0zwm56d/", "xn--fsqu00a.xn--0zwm56d"),
            ("https://a.shop.example#paid", "a.shop.example"),
            ("com.example.shop://paid", "com.example.shop"),
            ("COM.Example.Shop://paid", "com.example.shop"),
            ("com.example.shop:/cb", "com.example.shop"),
        ] {
            assert_eq!(back_ok(ok), Ok(shown.to_string()), "{ok}");
        }
        for (bad, name) in [
            ("http://shop.example/paid", E_BACK_SCHEME),
            ("file:///etc/passwd", E_BACK_SCHEME),
            ("javascript:alert(1)", E_BACK_SCHEME),
            ("data:text/html,x", E_BACK_SCHEME),
            ("intent://x#Intent;end", E_BACK_SCHEME),
            ("eravon://open?e=AAAA", E_BACK_SCHEME),
            ("eravon-receipt:AAAA", E_BACK_SCHEME),
            ("myapp://cb", E_BACK_SCHEME),
            ("ms-settings:privacy", E_BACK_SCHEME),
            ("x-apple.systempreferences:com.apple.preference", E_BACK_SCHEME),
            ("com.apple.x://y", E_BACK_SCHEME),
            ("com.google.android.apps://y", E_BACK_SCHEME),
            ("org.freedesktop.x://y", E_BACK_SCHEME),
            ("com.kaptonia.eravon.app://paid", E_BACK_SCHEME),
            (".example://x", E_BACK_SCHEME),
            ("com.://x", E_BACK_SCHEME),
            ("1com.example://x", E_BACK_SCHEME),
            ("shop.example", E_BACK_SCHEME),
            ("https:///x", E_BACK_HOST),
            ("https:shop.example", E_BACK_HOST),
            ("https://localhost/x", E_BACK_HOST),
            ("https://127.0.0.1/x", E_BACK_HOST),
            ("https://shop.example:0/", E_BACK_HOST),
            ("https://shop.example:99999/", E_BACK_HOST),
            ("https://shop.example:/", E_BACK_HOST),
            ("https://-shop.example/", E_BACK_HOST),
            ("https://shop_x.example/", E_BACK_HOST),
            ("https://\u{4f8b}\u{5b50}.\u{6d4b}\u{8bd5}/", E_BACK_CHARS),
            ("https://shop.example/\u{202e}gpj", E_BACK_CHARS),
            ("https://shop.example/\u{200e}", E_BACK_CHARS),
            ("https://shop.example/\u{2066}x", E_BACK_CHARS),
            ("https://shop.example/a b", E_BACK_CHARS),
            ("https://shop.example/\n", E_BACK_CHARS),
            ("", E_BACK_CHARS),
        ] {
            assert_eq!(back_ok(bad), Err(name), "{bad:?}");
        }
        for userinfo in [["https://user:pw", "shop.example/"], ["https://shop.example", "evil.example/"]] {
            assert_eq!(back_ok(&userinfo.join("@")), Err(E_BACK_HOST), "{userinfo:?}");
        }
        let long = format!("https://shop.example/{}", "a".repeat(BACK_MAX));
        assert_eq!(back_ok(&long), Err(E_BACK_LONG));
        let edge = format!("https://shop.example/{}", "a".repeat(BACK_MAX - "https://shop.example/".len()));
        assert_eq!(back_ok(&edge), Ok("shop.example".to_string()), "exactly at the limit");
    }

    #[test]
    fn the_gate_for_return_addresses_leaves_the_gate_for_others_links_as_it_was() {
        assert_eq!(foreign_ok("http://a.example/x"), Ok("http://a.example/x".to_string()));
        assert_eq!(back_ok("http://a.example/x"), Err(E_BACK_SCHEME));
        assert_eq!(foreign_ok("com.example.shop://paid"), Err(E_URL_SCHEME));
    }
}

pub const LINK_DELIVERY: &str = sys::LINK_DELIVERY;

pub fn arm_links() -> Result<(), String> {
    sys::arm_links()
}

pub const COMMAND_WORD: &str = sys::COMMAND_WORD;

pub fn make_executable(p: &std::path::Path) -> Result<(), String> {
    eravon_os::make_executable(p).map_err(|e| format!("设不上 {} 的权限:{e}", p.display()))
}

pub fn console() -> bool {
    sys::console()
}

pub fn alert(text: &str) {
    sys::alert(text);
}

static START: std::sync::Mutex<Option<(std::time::Instant, String)>> = std::sync::Mutex::new(None);

const START_FRESH: std::time::Duration = std::time::Duration::from_secs(2);

pub fn dialog_starts_in(dir: &str) {
    if let Ok(mut g) = START.lock() {
        *g = (!dir.is_empty()).then(|| (std::time::Instant::now(), dir.to_string()));
    }
}

pub(crate) fn take_start() -> Option<String> {
    let got = START.lock().ok()?.take()?;
    (got.0.elapsed() < START_FRESH).then_some(got.1)
}

#[cfg(all(feature = "desktop", not(target_os = "macos")))]
pub(crate) fn dialog_in(d: rfd::FileDialog, start: Option<String>) -> rfd::FileDialog {
    match start {
        Some(dir) => d.set_directory(dir),
        None => d,
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn start_panel(panel: *mut std::ffi::c_void) {
    if let Some(dir) = take_start() {
        macos::panel_in(panel, &dir);
    }
}

#[cfg(test)]
mod start_tests {
    #[test]
    fn a_dialog_folder_is_taken_once_and_a_stale_one_not_at_all() {
        super::dialog_starts_in("/srv/me/Downloads");
        assert_eq!(super::take_start().as_deref(), Some("/srv/me/Downloads"));
        assert_eq!(super::take_start(), None, "taken once");
        super::dialog_starts_in("");
        assert_eq!(super::take_start(), None, "empty sets nothing");
        if let Ok(mut g) = super::START.lock() {
            *g = Some((std::time::Instant::now() - super::START_FRESH - std::time::Duration::from_millis(1), "/old".into()));
        }
        assert_eq!(super::take_start(), None, "stale");
    }
}
