use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use app::update as u;
use eravon_literals::constants::UPDATE_HOST_VAR;
use eravon_literals::json::In;

const VERSION: u::Version = (9, 9, 9, 0);

static ONE_SOURCE: Mutex<()> = Mutex::new(());

static TRUST: std::sync::Once = std::sync::Once::new();

fn trust() {
    TRUST.call_once(|| assert!(eravon_net::drive_trust_root(ROOT_CERT), "the test root is added before any handshake"));
}
const REPO: &str = "kaptonia/eravon";
const ROOT_PEM: &str = "../eravon-chain/tests/fixtures/tls-root-cert.pem";
const ROOT_CERT: &[u8] = include_bytes!("../../eravon-chain/tests/fixtures/tls-root-cert.der");
const ROOT_KEY: &[u8] = include_bytes!("../../eravon-chain/tests/fixtures/tls-root-key.pk8.der");

fn phone_root() -> PathBuf {
    static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ROOT.get_or_init(|| tmp("phone")).clone()
}

fn phone_home() -> PathBuf {
    phone_root().join("home")
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("eravon-update-host-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("tmp");
    d
}

fn tls() -> Arc<rustls::ServerConfig> {
    let cert = rustls::pki_types::CertificateDer::from(ROOT_CERT.to_vec());
    let key = rustls::pki_types::PrivateKeyDer::Pkcs8(ROOT_KEY.to_vec().into());
    Arc::new(
        rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .expect("versions")
            .with_no_client_auth()
            .with_single_cert(vec![cert], key)
            .expect("server config"),
    )
}

struct Page {
    base: String,
    files: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    silent: Arc<AtomicBool>,
    asked: Arc<Mutex<Vec<String>>>,
}

fn head_of(stream: &mut impl Read) -> Option<String> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    while !raw.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        raw.extend_from_slice(&buf[..n]);
    }
    let line = String::from_utf8_lossy(&raw).lines().next().unwrap_or_default().to_string();
    line.split(' ').nth(1).map(str::to_string)
}

fn page() -> Page {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let base = format!("https://localhost:{}", l.local_addr().expect("addr").port());
    let (files, silent, asked): (Arc<Mutex<BTreeMap<String, Vec<u8>>>>, Arc<AtomicBool>, Arc<Mutex<Vec<String>>>) = Default::default();
    let (f, s, a, config) = (files.clone(), silent.clone(), asked.clone(), tls());
    std::thread::spawn(move || {
        for st in l.incoming().flatten() {
            let (f, s, a, config) = (f.clone(), s.clone(), a.clone(), config.clone());
            std::thread::spawn(move || {
                if s.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(conn) = rustls::ServerConnection::new(config) else { return };
                let mut st: rustls::StreamOwned<rustls::ServerConnection, TcpStream> = rustls::StreamOwned::new(conn, st);
                let Some(path) = head_of(&mut st) else { return };
                a.lock().unwrap_or_else(|e| e.into_inner()).push(path.clone());
                let (status, body) = match f.lock().unwrap_or_else(|e| e.into_inner()).get(&path).cloned() {
                    Some(b) => (200, b),
                    None => (404, b"{}".to_vec()),
                };
                let _ = st.write_all(format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
                let _ = st.write_all(&body);
                st.conn.send_close_notify();
                let _ = st.flush();
            });
        }
    });
    Page { base, files, silent, asked }
}

impl Page {
    fn lay(&self, tag: &str, assets: &[String]) {
        let rows: Vec<String> = assets.iter().map(|n| format!("{{\"name\":\"{n}\",\"browser_download_url\":\"{}/dl/{n}\",\"size\":1}}", self.base)).collect();
        let listing = format!(
            "[{{\"tag_name\":\"{tag}\",\"html_url\":\"{}/releases/{tag}\",\"draft\":false,\"prerelease\":false,\"published_at\":\"2026-12-11T00:00:00Z\",\"assets\":[{}]}}]",
            self.base,
            rows.join(",")
        );
        let mut f = self.files.lock().unwrap_or_else(|e| e.into_inner());
        f.clear();
        f.insert(format!("/repos/{REPO}/releases"), listing.into_bytes());
    }

    fn desktop(&self) {
        let v = u::shown(VERSION);
        let mut assets: Vec<String> = app::own::UPDATE_PACKAGES.iter().map(|p| p.name.replace(u::AT_VERSION, &v)).collect();
        assets.push(u::SUMS.to_string());
        assets.push(format!("eravon-{v}.zkit"));
        self.lay(&format!("v{v}"), &assets);
    }

    fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

fn read(b: &[u8]) -> In {
    eravon_literals::json::read(b).unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(b)))
}

fn member<'a>(v: &'a In, path: &[&str]) -> Option<&'a In> {
    path.iter().try_fold(v, |at, k| at.get(k))
}

fn word(v: &In, path: &[&str]) -> String {
    member(v, path).and_then(In::as_str).unwrap_or_default().to_string()
}

fn drive(root: &std::path::Path, host: Option<&str>) -> (Option<i32>, In) {
    let (data, home, script) = (root.join("data"), root.join("home"), root.join("script.json"));
    std::fs::create_dir_all(&data).expect("data");
    std::fs::create_dir_all(&home).expect("home");
    std::fs::write(&script, r#"{"steps":[{"do":"update-check"}]}"#).expect("script");
    let roots = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(ROOT_PEM);
    let mut c = std::process::Command::new(env!("CARGO_BIN_EXE_eravon-app"));
    c.args(["drive", "--data", &data.display().to_string(), "--script", &script.display().to_string(), "--budget-ms", "20000", "--roots", &roots.display().to_string()]).env(eravon_os::HOME_VAR, &home);
    match host {
        Some(h) => c.env(UPDATE_HOST_VAR, h),
        None => c.env_remove(UPDATE_HOST_VAR),
    };
    let out = c.output().expect("the binary runs");
    (out.status.code(), read(&out.stdout))
}

#[test]
fn the_drive_door_checks_the_release_page_the_variable_names_and_without_it_stays_offline() {
    let p = page();
    p.desktop();
    let root = tmp("drive");
    let (code, out) = drive(&root.join("set"), Some(&format!("  {}/ ", p.base)));
    assert_eq!(code, Some(0), "{out:?}");
    let want = if u::name_here(VERSION).is_some() { "found" } else { "noPackage" };
    assert_eq!(word(&out, &["update", "phase"]), want, "victim: a stand-in release page a windowless body never reads: {:?}", member(&out, &["update"]));
    assert_eq!(word(&out, &["update", "version"]), u::shown(VERSION), "the version answered is the one on the page the variable names");
    assert_eq!(p.asked(), vec![format!("/repos/{REPO}/releases")], "only the release list is read for a check");

    let before = p.asked().len();
    let (code, out) = drive(&root.join("unset"), None);
    assert_eq!(code, Some(0), "{out:?}");
    assert_eq!(word(&out, &["update", "phase"]), "unknown", "without the variable a windowless body does not go online");
    assert_eq!(member(&out, &["update", "version"]), Some(&In::Null));
    assert_eq!(p.asked().len(), before);
    let _ = std::fs::remove_dir_all(&root);
}

fn turn_until_landed(h: &mut app::house::handset::Hand) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while h.shell.tasks.in_flight(app::task::Kind::UpdateCheck) && std::time::Instant::now() < until {
        let _ = h.turn(0);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = h.turn(0);
    assert!(!h.shell.tasks.in_flight(app::task::Kind::UpdateCheck), "the phone check never landed");
}

fn phone_update(h: &mut app::house::handset::Hand, code: u64) -> In {
    phone_update_as(h, code, false)
}

fn phone_update_as(h: &mut app::house::handset::Hand, code: u64, auto: bool) -> In {
    let st = read(format!(r#"{{"do":"CheckPhoneUpdate","code":{code},"auto":{auto}}}"#).as_bytes());
    assert!(h.family_in(&st).is_ok(), "the phone check starts");
    turn_until_landed(h);
    let snap = read(&eravon_literals::json::write(&h.snapshot("settings").expect("the settings page")));
    member(&snap, &["shown", "update"]).cloned().unwrap_or_else(|| panic!("no update cell: {snap:?}"))
}

#[test]
fn the_phone_about_page_reads_the_page_the_variable_names_and_only_the_host_changes() {
    let _one = ONE_SOURCE.lock().unwrap_or_else(|e| e.into_inner());
    let default = u::source();
    let p = page();
    let root = phone_root();
    std::fs::create_dir_all(phone_home()).expect("home");
    std::fs::create_dir_all(root.join("data")).expect("data");
    trust();
    let _ = std::fs::remove_file(app::update_phone::record_in(&root.join("data")));
    let _ = std::fs::remove_dir_all(app::update_phone::packages_in(&root.join("data")));
    unsafe { std::env::set_var(UPDATE_HOST_VAR, format!("{}/", p.base)) };
    let start = app::house::handset::Start {
        home: phone_home().display().to_string(),
        data: Some(root.join("data").display().to_string()),
        lang: None,
        url: None,
        now_ms: 0,
        open: Arc::new(|_: &str| Ok(())),
    };
    let mut h = app::house::handset::boot(&start, Arc::new(|| {})).unwrap_or_else(|e| panic!("the phone engine boots: {e}"));
    let src = u::source();
    assert_eq!(src.base, p.base, "the release page host is the one the variable names");
    assert_eq!((src.repo, src.root, src.chain, src.registry, src.nodes), (default.repo, default.root, default.chain, default.registry, default.nodes), "victim: a desktop user offered a package checked against a chain or publisher someone else chose");

    let code = app::update_phone::code_of(u::here(), 1).expect("this build has a version code");
    let apk = app::update_phone::apk_name(VERSION);
    p.lay(&format!("v{}", u::shown(VERSION)), &[apk.clone()]);
    let cell = phone_update(&mut h, code);
    assert_eq!(word(&cell, &["state"]), "pageOnly", "victim: a phone user never shown the newer Android release, or offered an in-app install no record kit can check: {cell:?}");
    assert_eq!(word(&cell, &["url"]), format!("{}/releases/v{}", p.base, u::shown(VERSION)), "the button opens that release's page");
    assert!(!word(&cell, &["line"]).is_empty());
    p.lay(&format!("v{}", u::shown(VERSION)), &[apk.clone(), u::SUMS.to_string(), format!("eravon-{}.zkit", u::shown(VERSION))]);
    let cell = phone_update(&mut h, code);
    assert_eq!(word(&cell, &["state"]), "newer", "a page with its sums and record kit is fetched in the app: {cell:?}");
    assert_eq!(word(&cell, &["key", "step"]), "fetch");

    p.lay("v0.0.1", &[apk]);
    let cell = phone_update(&mut h, code);
    assert_eq!(word(&cell, &["state"]), "current", "victim: one who taps check for updates and is shown nothing at all: {cell:?}");
    assert_eq!(word(&cell, &["line"]), app::house::i18n::get(app::lang::lang(), app::house::i18n::Key::UpdateCurrent).0, "a check asked by hand says the phone is up to date");
    assert!(!matches!(member(&cell, &["url"]), Some(In::Str(_))), "no page to open: {cell:?}");
    h.shell.machine.update_check = true;
    h.shell.update_phone.checked_at = None;
    let cell = phone_update_as(&mut h, code, true);
    assert_eq!(word(&cell, &["state"]), "none", "the check on opening the page shows nothing when no Android release is newer: {cell:?}");
    assert_eq!(word(&cell, &["line"]), "");
    assert!(!matches!(member(&cell, &["url"]), Some(In::Str(_))), "no page to open: {cell:?}");

    p.silent.store(true, Ordering::SeqCst);
    let cell = phone_update(&mut h, code);
    assert_eq!(word(&cell, &["state"]), "unchecked", "a page that does not answer reads as not checked: {cell:?}");
    assert!(!matches!(member(&cell, &["url"]), Some(In::Str(_))), "no page to open: {cell:?}");

    unsafe { std::env::remove_var(UPDATE_HOST_VAR) };
    u::set_source(None);
    let _ = std::fs::remove_dir_all(&root);
}

fn turn_until_fetched(h: &mut app::house::handset::Hand) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while h.shell.tasks.in_flight(app::task::Kind::UpdateFetch) && std::time::Instant::now() < until {
        let _ = h.turn(0);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = h.turn(0);
    assert!(!h.shell.tasks.in_flight(app::task::Kind::UpdateFetch), "the phone download never landed");
}

fn phone_step(h: &mut app::house::handset::Hand, step: &str) -> In {
    let st = read(format!(r#"{{"do":"PhoneUpdate","step":"{step}"}}"#).as_bytes());
    assert!(h.family_in(&st).is_ok(), "the phone update step {step} is taken");
    turn_until_fetched(h);
    let snap = read(&eravon_literals::json::write(&h.snapshot("settings").expect("the settings page")));
    member(&snap, &["shown", "update"]).cloned().unwrap_or_else(|| panic!("no update cell: {snap:?}"))
}

#[test]
fn the_phone_fetches_through_the_desktop_check_and_hands_only_checked_bytes_to_the_installer() {
    let _one = ONE_SOURCE.lock().unwrap_or_else(|e| e.into_inner());
    let p = page();
    let root = phone_root();
    std::fs::create_dir_all(phone_home()).expect("home");
    std::fs::create_dir_all(root.join("data")).expect("data");
    trust();
    let _ = std::fs::remove_file(app::update_phone::record_in(&root.join("data")));
    let _ = std::fs::remove_dir_all(app::update_phone::packages_in(&root.join("data")));
    let start = app::house::handset::Start { home: phone_home().display().to_string(), data: Some(root.join("data").display().to_string()), lang: None, url: None, now_ms: 0, open: Arc::new(|_: &str| Ok(())) };
    let mut h = app::house::handset::boot(&start, Arc::new(|| {})).unwrap_or_else(|e| panic!("the phone engine boots: {e}"));
    u::set_source(Some(u::Source { base: p.base.clone(), nodes: vec!["http://127.0.0.1:9".into()], ..u::source() }));
    let handed: Arc<Mutex<Vec<String>>> = Arc::default();
    let h2 = handed.clone();
    app::update_phone::set_installer(move |path| {
        h2.lock().unwrap_or_else(|e| e.into_inner()).push(path.to_string());
        Ok(())
    });
    let v = u::shown(VERSION);
    let (apk, kit) = (app::update_phone::apk_name(VERSION), format!("eravon-{v}.zkit"));
    let bytes = b"the android package".to_vec();
    let digest = {
        let mut d = app::cryptx::Sha256Stream::new();
        d.update(&bytes);
        eravon::hexfmt::encode(&d.finish())
    };
    let serve = |sums: &str| {
        p.lay(&format!("v{v}"), &[apk.clone(), u::SUMS.to_string(), kit.clone()]);
        let mut f = p.files.lock().unwrap_or_else(|e| e.into_inner());
        f.insert(format!("/dl/{apk}"), bytes.clone());
        f.insert(format!("/dl/{}", u::SUMS), format!("{sums}  {apk}\n").into_bytes());
        f.insert(format!("/dl/{kit}"), b"not a record kit".to_vec());
    };
    let code = app::update_phone::code_of(u::here(), 1).expect("this build has a version code");
    serve(&"00".repeat(32));
    assert_eq!(word(&phone_update(&mut h, code), &["state"]), "newer");
    let cell = phone_step(&mut h, "fetch");
    assert_eq!(word(&cell, &["state"]), "sumsFailed", "victim: a phone that keeps bytes the published sums do not name: {cell:?}");
    let machine = app::home::machine_dir().expect("the machine folder");
    assert!(!u::dir_in(&machine).join(&apk).exists(), "a package that fails its sum is deleted");
    serve(&digest.trim_start_matches("0x").to_string());
    let cell = phone_step(&mut h, "fetch");
    assert_eq!(word(&cell, &["state"]), "chainFailed", "victim: a phone that installs a package no record on chain names: {cell:?}");
    assert!(!u::dir_in(&machine).join(&apk).exists() && !app::update_phone::record_in(&machine).exists(), "a package the chain does not hold is deleted and not kept");
    let _ = phone_step(&mut h, "install");
    assert!(handed.lock().unwrap_or_else(|e| e.into_inner()).is_empty(), "nothing unchecked is handed to the system installer");

    p.files.lock().unwrap_or_else(|e| e.into_inner()).remove(&format!("/dl/{kit}"));
    let cell = phone_step(&mut h, "fetch");
    assert_eq!(word(&cell, &["state"]), "unverified", "a download whose record kit cannot be read is kept, not installable: {cell:?}");
    let kept = app::update_phone::packages_in(&machine).join(&apk);
    let rec = app::update_phone::read_record(&app::update_phone::record_in(&machine)).expect("the phone keeps its record");
    assert!(kept.exists() && !rec.verified && rec.package == apk && rec.digest == digest, "the package lives in the phone's own folder: {rec:?}");
    assert!(!u::dir_in(&machine).join(&apk).exists(), "nothing of the phone's is left where the desktop update keeps its files");
    drop(h);
    let mut h = app::house::handset::boot(&start, Arc::new(|| {})).unwrap_or_else(|e| panic!("the phone engine boots again: {e}"));
    let cell = phone_update(&mut h, code);
    assert_eq!(word(&cell, &["state"]), "unverified", "victim: one who downloaded the update, left the app and finds the package gone: {cell:?}");
    assert!(kept.exists(), "the package survives the restart");
    app::update_phone::write_record(&app::update_phone::record_in(&machine), &app::update_phone::Record { verified: true, block: Some(9), ..rec.clone() }).expect("the check passed");
    drop(h);
    let mut h = app::house::handset::boot(&start, Arc::new(|| {})).unwrap_or_else(|e| panic!("the phone engine boots again: {e}"));
    let cell = phone_update(&mut h, code);
    assert_eq!((word(&cell, &["state"]), word(&cell, &["key", "step"])), ("ready".to_string(), "install".to_string()), "victim: one who verified a download and must fetch it again after the app was killed: {cell:?}");
    let _ = phone_step(&mut h, "install");
    assert_eq!(handed.lock().unwrap_or_else(|e| e.into_inner()).clone(), vec![kept.display().to_string()], "the checked package goes to the system installer");
    std::fs::write(&kept, b"changed after the check").expect("changed");
    let cell = phone_step(&mut h, "install");
    assert_eq!(word(&cell, &["state"]), "sumsFailed", "victim: one handed bytes changed on disk after the check: {cell:?}");
    assert_eq!(handed.lock().unwrap_or_else(|e| e.into_inner()).len(), 1, "changed bytes are not handed over");
    assert!(!kept.exists() && !app::update_phone::record_in(&machine).exists(), "changed bytes are deleted with their record");

    app::update_phone::set_installer(|_| Err(app::update_phone::NEED_ALLOW.to_string()));
    std::fs::create_dir_all(app::update_phone::packages_in(&machine)).expect("the phone's folder");
    std::fs::write(&kept, &bytes).expect("the kept package");
    app::update_phone::write_record(&app::update_phone::record_in(&machine), &app::update_phone::Record { verified: true, block: Some(9), ..rec.clone() }).expect("the record");
    drop(h);
    let mut h = app::house::handset::boot(&start, Arc::new(|| {})).unwrap_or_else(|e| panic!("the phone engine boots again: {e}"));
    let _ = phone_update(&mut h, code);
    let cell = phone_step(&mut h, "install");
    assert_eq!(member(&cell, &["said", "allow"]), Some(&In::Bool(true)), "victim: one who taps install and nothing happens because unknown apps are not allowed: {cell:?}");
    let st = read(br#"{"do":"PhoneUpdate","step":"installed","status":5,"message":"x"}"#);
    assert!(h.family_in(&st).is_ok());
    let snap = read(&eravon_literals::json::write(&h.snapshot("settings").expect("the settings page")));
    assert_eq!(word(member(&snap, &["shown", "update"]).expect("cell"), &["said", "text"]), app::house::i18n::get(app::lang::lang(), app::house::i18n::Key::PhoneInstallConflict).0, "victim: one whose install the system refused, told nothing");

    drop(h);
    let _ = std::fs::remove_file(app::update_phone::record_in(&machine));
    let _ = std::fs::remove_dir_all(app::update_phone::packages_in(&machine));
    let mut h = app::house::handset::boot(&start, Arc::new(|| {})).unwrap_or_else(|e| panic!("the phone engine boots again: {e}"));
    let (major, minor, patch, small) = u::here();
    let full = (major, minor, patch, 0);
    let here = u::shown(full);
    let same = app::update_phone::apk_name(full);
    let tag = format!("v{here}-android.{}", small + 2);
    p.lay(&tag, &[same.clone(), u::SUMS.to_string(), format!("eravon-{here}.zkit")]);
    {
        let mut f = p.files.lock().unwrap_or_else(|e| e.into_inner());
        f.insert(format!("/dl/{same}"), bytes.clone());
        f.insert(format!("/dl/{}", u::SUMS), format!("{}  {same}\n", digest.trim_start_matches("0x")).into_bytes());
    }
    let cell = phone_update(&mut h, code);
    assert_eq!(word(&cell, &["state"]), "newer", "an Android-only page of this same version is newer by its build: {cell:?}");
    let cell = phone_step(&mut h, "fetch");
    assert_eq!(word(&cell, &["state"]), "unverified", "{cell:?}");
    drop(h);
    let mut h = app::house::handset::boot(&start, Arc::new(|| {})).unwrap_or_else(|e| panic!("the phone engine boots again: {e}"));
    let cell = phone_update(&mut h, code);
    assert_eq!(word(&cell, &["state"]), "unverified", "victim: one whose Android-only update of the same version is dropped on restart: {cell:?}");
    assert!(app::update_phone::packages_in(&machine).join(&same).exists(), "the same-version package survives the restart");
    drop(h);
    u::set_source(None);
    let _ = std::fs::remove_dir_all(&root);
}
