use crate::named;
use std::path::Path;

pub const APP_FOLDER: &str = "ERAVON";

pub const CLI_EXE_WINDOWS: &str = "eravon-cli.exe";

pub fn cli_file_name() -> String {
    if cfg!(windows) { CLI_EXE_WINDOWS.to_string() } else { format!("{}{}", crate::cli_path::NAME, std::env::consts::EXE_SUFFIX) }
}

pub const DATA_FOLDER: &str = "ERAVON";

pub const BUNDLE_CONTENTS: &str = "Contents";
pub const BUNDLE_CODE: &str = "MacOS";
pub const BUNDLE_RESOURCES: &str = "Resources";

pub fn bundle_resources(exe_dir: &Path) -> Option<std::path::PathBuf> {
    if exe_dir.file_name()? != BUNDLE_CODE {
        return None;
    }
    Some(exe_dir.parent()?.join(BUNDLE_RESOURCES))
}

pub use crate::own::machine_default;

pub fn data_folder() -> &'static str {
    DATA_FOLDER
}

#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn app_data_dir(user_home: &Path) -> std::path::PathBuf {
    user_home.join(".local").join("share").join(data_folder())
}

#[cfg(target_os = "macos")]
pub(crate) fn app_data_dir(user_home: &Path) -> std::path::PathBuf {
    user_home.join("Library").join("Application Support").join(data_folder())
}

#[cfg(unix)]
#[path = "house_unix.rs"]
mod sys;
#[cfg(windows)]
#[path = "house_windows.rs"]
mod sys;

pub const THREAD_HEAD: &str = "eravon-";

std::thread_local! {
    static THREAD_REFUSED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn refuse_threads(on: bool) {
    THREAD_REFUSED.with(|r| r.set(on));
}

pub fn start_named<T: Send + 'static>(name: &str, work: impl FnOnce() -> T + Send + 'static) -> std::io::Result<std::thread::JoinHandle<T>> {
    if THREAD_REFUSED.with(std::cell::Cell::get) {
        return Err(std::io::Error::new(std::io::ErrorKind::OutOfMemory, format!("thread {THREAD_HEAD}{name}: the system would not start a thread")));
    }
    std::thread::Builder::new().name(format!("{THREAD_HEAD}{name}")).spawn(work).map_err(|e| named("thread", format!("{THREAD_HEAD}{name}"), e))
}

pub fn make_executable(path: &Path) -> std::io::Result<()> {
    sys::make_executable(path).map_err(|e| named("make executable", path.display(), e))
}

pub fn at_exit(cb: extern "C" fn()) {
    sys::at_exit(cb);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Zone {
    File(Vec<u8>),
    Rule(String),
    ByYear(Vec<(i64, String)>),
}

static HOSTED_HOME: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
static HOSTED_ZONE: std::sync::OnceLock<Zone> = std::sync::OnceLock::new();
static HOSTED_PROXIES: std::sync::RwLock<Option<crate::Proxies>> = std::sync::RwLock::new(None);

fn set_once<T: PartialEq + std::fmt::Debug>(slot: &std::sync::OnceLock<T>, value: T, what: &str) -> Result<(), String> {
    match slot.set(value) {
        Ok(()) => Ok(()),
        Err(value) if slot.get() == Some(&value) => Ok(()),
        Err(value) => Err(format!("{what} is already {:?}; not set to {value:?}", slot.get())),
    }
}

fn home_given(dir: &Path) -> Result<std::path::PathBuf, String> {
    if dir.as_os_str().is_empty() || !dir.is_absolute() {
        return Err(format!("the user's home must be an absolute path, not {:?}", dir.display().to_string()));
    }
    Ok(dir.to_path_buf())
}

pub fn set_user_home(dir: &Path) -> Result<(), String> {
    set_once(&HOSTED_HOME, home_given(dir)?, "the user's home")
}

pub(crate) fn hosted_home() -> Option<std::path::PathBuf> {
    HOSTED_HOME.get().cloned()
}

pub fn set_zone_rules(zone: Zone) -> Result<(), String> {
    set_once(&HOSTED_ZONE, zone, "the zone rules")
}

pub fn zone_rules() -> Option<Zone> {
    HOSTED_ZONE.get().cloned().or_else(sys::zone_rules)
}

pub fn set_system_proxies(proxies: crate::Proxies) {
    *HOSTED_PROXIES.write().unwrap_or_else(|e| e.into_inner()) = Some(proxies);
}

const HOST_READS_PROXIES: bool = cfg!(any(target_os = "android", target_os = "ios"));

fn proxies_or(given: Option<crate::Proxies>, hosted: bool, read: fn() -> Option<crate::Proxies>) -> Option<crate::Proxies> {
    match given {
        Some(p) => Some(p),
        None if hosted => None,
        None => read(),
    }
}

pub(crate) fn system_or(read: fn() -> Option<crate::Proxies>) -> Option<crate::Proxies> {
    let given = HOSTED_PROXIES.read().unwrap_or_else(|e| e.into_inner()).clone();
    proxies_or(given, HOST_READS_PROXIES, read)
}

#[cfg(test)]
mod tests {
    use crate::{lock_now, owner_only, pretend_entropy_fails, random, spawn, wipe, LockFile, Options, ENTROPY_SOURCE};

    fn scratch(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("eravon-os-house-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("scratch");
        d
    }

    #[test]
    fn entropy_is_read_and_an_unreadable_source_is_said_by_name() {
        let (a, b) = (random(32).expect("entropy"), random(32).expect("entropy"));
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
        pretend_entropy_fails(true);
        let e = random(8).err().expect("refused");
        pretend_entropy_fails(false);
        assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(e.to_string().starts_with(&format!("entropy {ENTROPY_SOURCE}: ")), "{e}");
        assert_eq!(random(8).expect("read again").len(), 8);
    }

    #[test]
    fn the_kernel_lock_is_one_holder_and_goes_with_its_descriptor() {
        let d = scratch("lock");
        let p = d.join("lock");
        let open = || {
            let mut o = Options::new();
            o.read(true).write(true).create(true);
            LockFile::open(owner_only(&mut o), &p).expect("lock file")
        };
        let first = open();
        assert!(lock_now(first.file()), "the first takes it");
        let second = open();
        assert!(!lock_now(second.file()), "held: the second does not take it");
        drop(first);
        assert!(lock_now(second.file()), "let go: taken");
        assert!(p.exists(), "the file stays; it is not the lock");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_bundles_resources_are_beside_its_code_folder() {
        use super::{bundle_resources, BUNDLE_CODE, BUNDLE_CONTENTS, BUNDLE_RESOURCES};
        let d = scratch("bundle-place");
        let contents = d.join("X.app").join(BUNDLE_CONTENTS);
        assert_eq!(bundle_resources(&contents.join(BUNDLE_CODE)), Some(contents.join(BUNDLE_RESOURCES)));
        assert_eq!(bundle_resources(&d), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_hosted_value_is_set_once_and_a_different_one_after_it_is_refused() {
        let slot = std::sync::OnceLock::new();
        assert_eq!(super::set_once(&slot, 1u8, "n"), Ok(()));
        assert_eq!(super::set_once(&slot, 1u8, "n"), Ok(()), "the same again is no change");
        let e = super::set_once(&slot, 2u8, "n").expect_err("a different one");
        assert!(e.starts_with("n is already Some(1)"), "{e}");
        assert_eq!(slot.get(), Some(&1), "the first stands");
    }

    #[test]
    fn a_hosted_home_is_an_absolute_path_only() {
        use std::path::Path;
        for bad in ["", "relative/home", "./home"] {
            assert!(super::home_given(Path::new(bad)).is_err(), "{bad:?}");
        }
        let here = std::env::temp_dir();
        assert_eq!(super::home_given(&here), Ok(here.clone()));
        assert!(super::set_user_home(Path::new("relative")).is_err());
        assert_eq!(super::hosted_home(), None, "a refused home is not kept");
    }

    #[test]
    fn the_hosts_proxies_come_first_and_without_them_a_phone_reads_none_and_a_desktop_its_own() {
        use crate::proxy::Place;
        use crate::Proxies;
        fn at(host: &str, port: u16) -> Option<Place> {
            Some(Place { scheme: "http".into(), host: host.into(), port, user: None, pass: None })
        }
        fn desktop() -> Option<Proxies> {
            Some(Proxies { http: at("127.0.0.1", 1), ..Proxies::default() })
        }
        let given = Proxies { https: at("10.0.0.1", 8080), exceptions: vec!["*.local".into()], ..Proxies::default() };
        assert_eq!(super::proxies_or(Some(given.clone()), true, desktop), Some(given.clone()), "a phone: the host's");
        assert_eq!(super::proxies_or(Some(given.clone()), false, desktop), Some(given), "a desktop given them: the host's");
        assert_eq!(super::proxies_or(None, true, desktop), None, "a phone with none given: none read");
        assert_eq!(super::proxies_or(None, false, desktop), desktop(), "a desktop: its own");
        let here = if super::HOST_READS_PROXIES { None } else { desktop() };
        assert_eq!(super::system_or(desktop), here, "nothing is given here: a phone reads none, a desktop its own");
    }

    #[test]
    fn wiped_bytes_are_zero() {
        let mut b = *b"plain text";
        wipe(&mut b);
        assert_eq!(b, [0u8; 10]);
    }

    #[test]
    fn a_child_starts_through_the_one_door() {
        let mut c = std::process::Command::new(std::env::current_exe().expect("this test binary"));
        c.arg("--list").stdout(std::process::Stdio::null());
        let mut child = spawn(&mut c).expect("started");
        assert!(child.wait().expect("waited").success());
    }
}
