use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use app::update::{self as u, Phase};
use eravon_record::book::{self, Law, Sealed};
use eravon_record::zikaron_core as z;
use z::hexfmt;
use z::json::Value;

const KEY: [u8; 32] = [
    0xac, 0x09, 0x74, 0xbe, 0xc3, 0x9a, 0x17, 0xe3, 0x6b, 0xa4, 0xa6, 0xb4, 0xd2, 0x38, 0xff, 0x94, 0x4b, 0xac, 0xb4, 0x78, 0xcb, 0xed, 0x5e, 0xfc, 0xae, 0x78, 0x4d, 0x7b, 0xf4, 0xf2, 0xff, 0x80,
];
const VERSION: u::Version = (9, 9, 9, 0);
const SMALL: u::Version = (9, 9, 9, 1);
const SMALL_PACKAGE: &[u8] = b"ERAVON 9.9.9.1 stand-in package\n";
const PACKAGE: &[u8] = b"ERAVON 9.9.9 stand-in package\n";
const REPO: &str = "kaptonia/eravon";
const KIT: &str = "eravon-9.9.9.zkit";
const FIXTURE: &str = "tests/fixtures/update-anvil.json";
const RECORD_VAR: &str = "ERAVON_UPDATE_RECORD";
const REGISTRY: &str = "pragma solidity ^0.8.24;\ncontract Registry {\n    event Anchored(address indexed sender, bytes32 indexed hash);\n    function anchor(bytes32 hash) external { emit Anchored(msg.sender, hash); }\n    function anchorMany(bytes32[] calldata hashes) external { for (uint256 i = 0; i < hashes.length; ++i) { emit Anchored(msg.sender, hashes[i]); } }\n}\n";

fn here(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(rel)
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("eravon-update-whole-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("tmp");
    d
}

fn root() -> String {
    hexfmt::encode(&z::cryptox::address_of_privkey(&KEY).expect("key"))
}

fn s(x: &str) -> Value {
    Value::Str(x.to_string())
}

fn sealed(law: Law, typ: &str, seq: u64, prev: Option<&[u8]>, body: Value) -> Vec<u8> {
    let prev = prev.map(|p| hexfmt::encode(&book::entry_id(p)));
    let sign = |pre: &[u8], domain: &str| -> Result<String, ()> {
        let (_, digest) = z::entry::presig_and_digest(pre, domain);
        let (r, s, v) = z::cryptox::sign_digest(&KEY, &digest).ok_or(())?;
        let mut sig = r.to_vec();
        sig.extend_from_slice(&s);
        sig.push(v);
        Ok(hexfmt::encode(&sig))
    };
    match book::seal(law, &root(), typ, seq, prev.as_deref(), body, sign) {
        Sealed::Done(e) => e.bytes,
        _ => panic!("sealed {typ}"),
    }
}

fn names_at(v: u::Version) -> Vec<String> {
    app::own::UPDATE_PACKAGES.iter().map(|p| p.name.replace(u::AT_VERSION, &u::shown(v))).collect()
}

fn names() -> Vec<String> {
    names_at(VERSION)
}

fn digest_of(package: &[u8]) -> String {
    hexfmt::encode(&z::cryptox::sha256(package))
}

fn digest() -> String {
    digest_of(PACKAGE)
}

struct Ledger {
    entries: Vec<Vec<u8>>,
    histories: Vec<Vec<u8>>,
}

fn ledger() -> Ledger {
    let g1 = sealed(Law::One, "genesis", 0, None, book::genesis_body("Releases", None));
    let close = sealed(Law::One, "succession", 1, Some(&g1), book::closing_body(&root(), 1, "migration"));
    let g2 = sealed(Law::Two, "genesis", 0, None, book::genesis_body("Releases", Some((&root(), &hexfmt::encode(&book::entry_id(&close))))));
    let mut entries = vec![g1, close, g2.clone()];
    let mut histories = Vec::new();
    let mut prev = g2;
    for (i, name) in names().iter().enumerate() {
        let mode = Value::Obj(vec![("mark".into(), s("bytes-sha256/1")), ("toolchain".into(), s(&hexfmt::encode(&[0x70; 32])))]);
        let h = sealed(Law::Two, "history", i as u64 + 1, Some(&prev), Value::Obj(vec![("content".into(), s(&digest())), ("mode".into(), mode), ("note_md".into(), s(name))]));
        histories.push(h.clone());
        entries.push(h.clone());
        prev = h;
    }
    Ledger { entries, histories }
}

fn kit_of(l: &Ledger, on: Option<(u64, u64, &str, &str)>) -> Vec<u8> {
    let (anchored_on, anchors) = match on {
        Some((chain, block, registry, tx)) => (
            Some(eravon_record::anchoredon::AnchoredOn { chain_id: chain, from_block: block, registry: registry.to_string() }),
            l.histories.iter().map(|h| eravon_record::pack::Anchor { entry_id: hexfmt::encode(&book::entry_id(h)), chain_id: chain, tx: tx.to_string() }).collect(),
        ),
        None => (None, Vec::new()),
    };
    let b = eravon_record::pack::Bundle { entries: l.entries.clone(), anchored_on, anchors, ..Default::default() };
    let (pairs, _) = eravon_record::pack::enumerate(b).expect("the kit packs");
    eravon_record::container::encode(&pairs)
}

fn ask(stream: &mut impl Read) -> Option<(String, String, Vec<u8>)> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = stream.read(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        raw.extend_from_slice(&buf[..n]);
        let Some(i) = raw.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
        let head = String::from_utf8_lossy(&raw[..i]).to_string();
        let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
        if raw.len() >= i + 4 + len {
            let mut first = head.lines().next().unwrap_or_default().split(' ');
            let (method, path) = (first.next().unwrap_or_default().to_string(), first.next().unwrap_or_default().to_string());
            return Some((method, path, raw[i + 4..i + 4 + len].to_vec()));
        }
    }
}

fn say(stream: &mut impl Write, status: u16, body: &[u8]) {
    let _ = stream.write_all(format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
    let _ = stream.write_all(body);
    let _ = stream.flush();
}

fn rpc_key(v: &Value) -> (String, String, String) {
    let method = v.member("method").and_then(Value::as_str).unwrap_or_default().to_string();
    let params = String::from_utf8_lossy(&z::json::canon_bytes(v.member("params").unwrap_or(&Value::Arr(Vec::new())))).into_owned();
    let id = String::from_utf8_lossy(&z::json::canon_bytes(v.member("id").unwrap_or(&Value::Int(1)))).into_owned();
    (method, params, id)
}

fn kept_of(v: &Value) -> String {
    match (v.member("result"), v.member("error")) {
        (Some(r), _) => format!("{{\"result\":{}}}", String::from_utf8_lossy(&z::json::canon_bytes(r))),
        (None, Some(e)) => format!("{{\"error\":{}}}", String::from_utf8_lossy(&z::json::canon_bytes(e))),
        _ => String::new(),
    }
}

fn calls_of(v: Value) -> Vec<Value> {
    match v {
        Value::Arr(a) => a,
        other => vec![other],
    }
}

type Answers = Arc<Mutex<BTreeMap<(String, String), String>>>;
type Files = Arc<Mutex<BTreeMap<String, Vec<u8>>>>;

const ROOT_CERT: &[u8] = include_bytes!("../../eravon-chain/tests/fixtures/tls-root-cert.der");
const ROOT_KEY: &[u8] = include_bytes!("../../eravon-chain/tests/fixtures/tls-root-key.pk8.der");

fn trusted() {
    static ROOT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    assert!(*ROOT.get_or_init(|| eravon_net::drive_trust_root(ROOT_CERT)), "the test root is added before any handshake");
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

struct Stand {
    base: String,
    rpc: String,
    files: Files,
    missed: Arc<Mutex<Vec<String>>>,
}

fn page(files: Files) -> String {
    trusted();
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let base = format!("https://localhost:{}", l.local_addr().expect("addr").port());
    let config = tls();
    std::thread::spawn(move || {
        for st in l.incoming().flatten() {
            let (f, config) = (files.clone(), config.clone());
            std::thread::spawn(move || {
                let Ok(conn) = rustls::ServerConnection::new(config) else { return };
                let mut st = rustls::StreamOwned::new(conn, st);
                let Some((_, path, _)) = ask(&mut st) else { return };
                match f.lock().unwrap_or_else(|e| e.into_inner()).get(&path).cloned() {
                    Some(b) => say(&mut st, 200, &b),
                    None => say(&mut st, 404, b"{}"),
                }
                st.conn.send_close_notify();
                let _ = st.flush();
            });
        }
    });
    base
}

fn stand(answers: Answers, onward: Option<String>) -> Stand {
    let files: Files = Arc::default();
    let base = page(files.clone());
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let rpc = format!("http://{}", l.local_addr().expect("addr"));
    let missed: Arc<Mutex<Vec<String>>> = Arc::default();
    let m = missed.clone();
    std::thread::spawn(move || {
        for st in l.incoming().flatten() {
            let (m, a, onward) = (m.clone(), answers.clone(), onward.clone());
            std::thread::spawn(move || {
                let mut st = st;
                let Some((_, _, body)) = ask(&mut st) else { return };
                let asked = z::json::parse(&body).unwrap_or(Value::Null);
                let batch = matches!(asked, Value::Arr(_));
                let calls = calls_of(asked);
                if let Some(to) = &onward {
                    let got = forward(to, &body);
                    let answers = calls_of(z::json::parse(&got).unwrap_or(Value::Null));
                    for c in &calls {
                        let (rm, params, id) = rpc_key(c);
                        if let Some(r) = answers.iter().find(|r| rpc_key(r).2 == id) {
                            a.lock().unwrap_or_else(|e| e.into_inner()).insert((rm, params), kept_of(r));
                        }
                    }
                    say(&mut st, 200, &got);
                    return;
                }
                let mut outs = Vec::new();
                for c in &calls {
                    let (rm, params, id) = rpc_key(c);
                    match a.lock().unwrap_or_else(|e| e.into_inner()).get(&(rm.clone(), params.clone())).cloned() {
                        Some(kept) => {
                            let inner = kept.strip_prefix('{').and_then(|k| k.strip_suffix('}')).unwrap_or_default().to_string();
                            outs.push(format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},{inner}}}"));
                        }
                        None => {
                            m.lock().unwrap_or_else(|e| e.into_inner()).push(format!("{rm} {params}"));
                            outs.push(format!("{{\"jsonrpc\":\"2.0\",\"id\":{id},\"error\":{{\"code\":-32601,\"message\":\"not recorded\"}}}}"));
                        }
                    }
                }
                let out = if batch { format!("[{}]", outs.join(",")) } else { outs.concat() };
                say(&mut st, 200, out.as_bytes());
            });
        }
    });
    Stand { base, rpc, files, missed }
}

fn forward(to: &str, body: &[u8]) -> Vec<u8> {
    let at = to.trim_start_matches("http://");
    let mut c = TcpStream::connect(at).expect("the chain answers");
    let _ = c.write_all(format!("POST / HTTP/1.1\r\nHost: {at}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
    let _ = c.write_all(body);
    let mut raw = Vec::new();
    let _ = c.read_to_end(&mut raw);
    let i = raw.windows(4).position(|w| w == b"\r\n\r\n").map_or(raw.len(), |i| i + 4);
    raw[i..].to_vec()
}

impl Stand {
    fn source(&self, chain: u64, registry: &str) -> u::Source {
        u::Source { base: self.base.clone(), repo: REPO.into(), root: root(), chain, registry: registry.into(), nodes: vec![format!("{}/a", self.rpc), format!("{}/b", self.rpc)] }
    }

    fn put(&self, v: u::Version, package: &[u8], kit: Option<&[u8]>) -> String {
        let shown = u::shown(v);
        let names = names_at(v);
        let sums: String = names.iter().map(|n| format!("{}  {n}\n", digest_of(package).trim_start_matches("0x"))).collect();
        let mut assets: Vec<(String, Vec<u8>)> = names.into_iter().map(|n| (n, package.to_vec())).collect();
        assets.push((u::SUMS.to_string(), sums.into_bytes()));
        assets.extend(kit.map(|k| (KIT.to_string(), k.to_vec())));
        let mut f = self.files.lock().unwrap_or_else(|e| e.into_inner());
        let rows: Vec<String> = assets
            .into_iter()
            .map(|(n, b)| {
                let row = format!("{{\"name\":\"{n}\",\"browser_download_url\":\"{}/dl/{shown}/{n}\",\"size\":{}}}", self.base, b.len());
                f.insert(format!("/dl/{shown}/{n}"), b);
                row
            })
            .collect();
        format!(
            "{{\"tag_name\":\"v{shown}\",\"html_url\":\"{}/releases/v{shown}\",\"draft\":false,\"prerelease\":{},\"published_at\":\"2026-12-11T00:00:00Z\",\"assets\":[{}]}}",
            self.base,
            kit.is_none(),
            rows.join(",")
        )
    }

    fn list(&self, rows: &[String]) {
        self.files.lock().unwrap_or_else(|e| e.into_inner()).insert(format!("/repos/{REPO}/releases"), format!("[{}]", rows.join(",")).into_bytes());
    }

    fn lay(&self, kit: &[u8]) {
        self.files.lock().unwrap_or_else(|e| e.into_inner()).clear();
        let row = self.put(VERSION, PACKAGE, Some(kit));
        self.list(&[row]);
    }
}

fn fixture() -> Value {
    z::json::parse(&std::fs::read(here(FIXTURE)).expect("the recorded chain answers are in the source")).expect("the fixture reads")
}

fn int(v: &Value, k: &str) -> u64 {
    v.member(k).and_then(Value::as_int).unwrap_or_else(|| panic!("{k}"))
}

fn text(v: &Value, k: &str) -> String {
    v.member(k).and_then(Value::as_str).unwrap_or_else(|| panic!("{k}")).to_string()
}

fn settle(sh: &mut app::shell::Shell, kind: app::task::Kind) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while sh.tasks.in_flight(kind) && std::time::Instant::now() < until {
        let _ = sh.drain();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = sh.drain();
    assert!(!sh.tasks.in_flight(kind), "{kind:?} never landed");
}

fn boot() -> app::shell::Shell {
    app::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() })
}

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

static PRESSED: Mutex<Vec<(PathBuf, Option<u::Form>)>> = Mutex::new(Vec::new());

fn stand_in(path: &Path, form: Option<u::Form>) -> bool {
    PRESSED.lock().unwrap_or_else(|e| e.into_inner()).push((path.to_path_buf(), form));
    true
}

#[test]
fn a_release_is_found_downloaded_checked_on_its_anchor_and_opened_and_an_unanchored_one_is_never_opened() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let rec = fixture();
    let (chain, block, registry) = (int(&rec, "chainId"), int(&rec, "block"), text(&rec, "registry"));
    let mut answers = BTreeMap::new();
    if let Some(Value::Arr(rows)) = rec.member("rpc") {
        for r in rows {
            answers.insert((text(r, "method"), text(r, "params")), text(r, "answer"));
        }
    }
    let st = stand(Arc::new(Mutex::new(answers)), None);
    let home = tmp("home");
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &home) };
    u::set_source(Some(st.source(chain, &registry)));
    let kit = hexfmt::decode(&text(&rec, "kit")).expect("the recorded kit");
    st.lay(&kit);

    let mut sh = boot();
    let Some(name) = u::name_here(VERSION) else {
        assert_eq!(app::action::apply(&mut sh, app::action::Action::CheckUpdate), app::action::Applied::Started(app::task::Kind::UpdateCheck));
        settle(&mut sh, app::task::Kind::UpdateCheck);
        assert_eq!(sh.update.phase, Phase::NoPackage(VERSION), "a machine with no package of its own is told there is none");
        return;
    };
    assert_eq!(app::action::apply(&mut sh, app::action::Action::CheckUpdate), app::action::Applied::Started(app::task::Kind::UpdateCheck));
    settle(&mut sh, app::task::Kind::UpdateCheck);
    let Phase::Found(rel) = sh.update.phase.clone() else { panic!("victim: a desktop user never told of the newer release: {:?}", sh.update.phase) };
    assert_eq!((rel.version, rel.package.name.as_str(), rel.kit.as_ref().map(|k| k.name.as_str())), (VERSION, name.as_str(), Some(KIT)));

    assert_eq!(app::action::apply(&mut sh, app::action::Action::FetchUpdate), app::action::Applied::Started(app::task::Kind::UpdateFetch));
    settle(&mut sh, app::task::Kind::UpdateFetch);
    let Phase::Ready(ready) = sh.update.phase.clone() else { panic!("victim: a desktop user whose download is never checked ready: {:?} missed {:?} on chain {:?}", sh.update.phase, st.missed.lock().unwrap_or_else(|e| e.into_inner()), u::on_chain(&st.source(chain, &registry), &kit, &name, &digest())) };
    assert_eq!(std::fs::read(&ready.path).expect("the package is on disk"), PACKAGE, "what is kept is what the release page served");
    assert!(ready.digest.eq_ignore_ascii_case(&digest()), "the digest checked is the package's own");
    let dir = ready.path.parent().expect("dir").to_path_buf();
    assert_eq!(u::sums_line(&std::fs::read(dir.join(u::SUMS)).expect("sums kept"), &name).as_deref(), Some(digest().as_str()), "the sums line kept names this package with that digest");
    assert_eq!(std::fs::read(dir.join(KIT)).expect("kit kept"), kit, "the record package kept is the one checked on chain");
    assert_eq!(ready.block, block, "the check found the anchor in the block it was recorded in");
    let kept = u::read_kept(&dir);
    assert!(kept.verified && kept.block == Some(block) && kept.package.as_deref() == Some(name.as_str()), "{kept:?}");

    u::set_opener(Some(stand_in));
    let did = app::action::apply(&mut sh, app::action::Action::OpenUpdate);
    u::set_opener(None);
    assert_eq!(did, app::action::Applied::Update(u::Did::Opened));
    let form = app::own::UPDATE_PACKAGES.iter().find(|p| p.name.replace(u::AT_VERSION, &u::shown(VERSION)) == name).map(|p| p.form);
    assert_eq!(*PRESSED.lock().unwrap_or_else(|e| e.into_inner()), vec![(ready.path.clone(), form)], "victim: an install that hands over another file than the one checked");
    assert_eq!(*st.missed.lock().unwrap_or_else(|e| e.into_inner()), Vec::<String>::new(), "every chain question was one recorded");

    u::clear(&dir);
    PRESSED.lock().unwrap_or_else(|e| e.into_inner()).clear();
    st.lay(&kit_of(&ledger(), None));
    let mut sh = boot();
    let _ = app::action::apply(&mut sh, app::action::Action::CheckUpdate);
    settle(&mut sh, app::task::Kind::UpdateCheck);
    assert!(matches!(sh.update.phase, Phase::Found(_)), "{:?}", sh.update.phase);
    let _ = app::action::apply(&mut sh, app::action::Action::FetchUpdate);
    settle(&mut sh, app::task::Kind::UpdateFetch);
    assert!(matches!(sh.update.phase, Phase::Failed { sums: false, .. }), "victim: a desktop user offered to install a package no anchor holds: {:?}", sh.update.phase);
    assert!(!dir.join(&name).exists(), "a package that failed its check is not kept");
    u::set_opener(Some(stand_in));
    let did = app::action::apply(&mut sh, app::action::Action::OpenUpdate);
    u::set_opener(None);
    assert_ne!(did, app::action::Applied::Update(u::Did::Opened));
    assert!(PRESSED.lock().unwrap_or_else(|e| e.into_inner()).is_empty(), "nothing unanchored is handed to the installer");
    u::set_source(None);
    let _ = std::fs::remove_dir_all(&home);
}

#[test]
fn a_small_version_is_taken_only_with_the_switch_on_held_to_its_checksum_alone_and_never_by_itself() {
    let _alone = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    use app::action::{apply, Action, Applied};
    use app::task::Kind;
    let st = stand(Arc::default(), None);
    let home = tmp("small-home");
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(home.join("machine")), user_home: None });
    app::keybox::set_pin("27618394").expect("a vault of this test");
    u::set_source(Some(st.source(1, "0x00000000000000000000000000000000000000a1")));
    let asked = || st.missed.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let check = |sh: &mut app::shell::Shell| {
        assert_eq!(apply(sh, Action::CheckUpdate), Applied::Started(Kind::UpdateCheck));
        settle(sh, Kind::UpdateCheck);
        sh.update.phase.clone()
    };
    let release = st.put(VERSION, PACKAGE, Some(b"a record package"));
    let small = st.put(SMALL, SMALL_PACKAGE, None);

    let mut sh = boot();
    assert_eq!(apply(&mut sh, Action::SetUpdateSmall { on: false }), Applied::Update(u::Did::SmallSet(false)));
    st.list(std::slice::from_ref(&release));
    let without = check(&mut sh);
    st.list(&[small.clone(), release.clone()]);
    assert_eq!(check(&mut sh), without, "victim: one who takes releases only and is answered otherwise once a small version is on the page");
    st.list(std::slice::from_ref(&small));
    assert_eq!(check(&mut boot()), Phase::Current, "off: a page with a small version alone says nothing new");

    let Some(name) = u::name_here(SMALL) else {
        u::set_source(None);
        return;
    };
    st.list(&[small, release]);
    assert_eq!(apply(&mut sh, Action::SetUpdateFetch { on: true }), Applied::Update(u::Did::FetchSet(true)));
    assert_eq!(apply(&mut sh, Action::SetUpdateSmall { on: true }), Applied::Update(u::Did::SmallSet(true)));
    let Phase::Found(rel) = check(&mut sh) else { panic!("victim: one who asked for small versions and is not told of one: {:?}", sh.update.phase) };
    assert_eq!((rel.version, rel.package.name.as_str(), rel.kit.is_none()), (SMALL, name.as_str(), true), "the higher of the two lines");
    assert!(!sh.tasks.in_flight(Kind::UpdateFetch), "downloading by itself is on, and a small version still waits for the press");

    assert_eq!(apply(&mut sh, Action::FetchUpdate), Applied::Started(Kind::UpdateFetch));
    settle(&mut sh, Kind::UpdateFetch);
    let Phase::Summed(got) = sh.update.phase.clone() else { panic!("a small version held to its checksum: {:?}", sh.update.phase) };
    assert_eq!(std::fs::read(&got.path).expect("the package is on disk"), SMALL_PACKAGE);
    assert!(got.version == SMALL && got.digest.eq_ignore_ascii_case(&digest_of(SMALL_PACKAGE)));
    let dir = got.path.parent().expect("dir").to_path_buf();
    let kept = u::read_kept(&dir);
    assert!(kept.summed && !kept.verified && kept.block.is_none(), "victim: one told a package was checked on chain when no record on chain names it: {kept:?}");
    assert_eq!(asked(), Vec::<String>::new(), "no question goes to the chain for a small version");
    assert!(PRESSED.lock().unwrap_or_else(|e| e.into_inner()).is_empty(), "nothing is opened before the press");

    u::set_opener(Some(stand_in));
    let did = apply(&mut sh, Action::OpenUpdate);
    u::set_opener(None);
    assert_eq!(did, Applied::Update(u::Did::Opened));
    assert_eq!(PRESSED.lock().unwrap_or_else(|e| e.into_inner()).drain(..).map(|(p, _)| p).collect::<Vec<_>>(), vec![got.path.clone()]);

    st.put(SMALL, b"another package", None);
    st.files.lock().unwrap_or_else(|e| e.into_inner()).insert(format!("/dl/{}/{name}", u::shown(SMALL)), b"bent bytes".to_vec());
    u::clear(&dir);
    let mut sh = boot();
    assert!(matches!(check(&mut sh), Phase::Found(r) if r.version == SMALL), "the switch is kept over a restart");
    let _ = apply(&mut sh, Action::FetchUpdate);
    settle(&mut sh, Kind::UpdateFetch);
    assert!(matches!(sh.update.phase, Phase::Failed { sums: true, .. }), "victim: one handed bytes the checksum list does not name: {:?}", sh.update.phase);
    assert!(!dir.join(&name).exists(), "a package that failed its check is not kept");
    u::set_source(None);
    let _ = std::fs::remove_dir_all(&home);
}

fn run(cmd: &str, args: &[&str], at: Option<&Path>) -> String {
    let mut c = std::process::Command::new(cmd);
    c.args(args);
    if let Some(d) = at {
        c.current_dir(d);
    }
    let o = c.output().unwrap_or_else(|e| panic!("{cmd}: {e}"));
    assert!(o.status.success(), "{cmd} {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn member_text(json: &str, k: &str) -> String {
    let v = z::json::parse(json.trim().as_bytes()).unwrap_or(Value::Null);
    match v.member(k) {
        Some(Value::Str(x)) => x.clone(),
        Some(Value::Int(n)) => n.to_string(),
        _ => panic!("{k} in {json}"),
    }
}

#[test]
#[ignore]
fn records_the_registry_answers() {
    if std::env::var_os(RECORD_VAR).is_none() {
        return;
    }
    let work = tmp("forge");
    std::fs::create_dir_all(work.join("src")).expect("src");
    std::fs::write(work.join("src/Registry.sol"), REGISTRY).expect("the registry source");
    std::fs::write(work.join("foundry.toml"), "[profile.default]\nsrc = \"src\"\nout = \"out\"\nlibs = []\nsolc = \"0.8.28\"\nevm_version = \"cancun\"\n").expect("foundry.toml");
    run("forge", &["build", "--offline"], Some(&work));
    let art = z::json::parse(&std::fs::read(work.join("out/Registry.sol/Registry.json")).expect("artifact")).expect("artifact reads");
    let code = art.member("bytecode").and_then(|b| b.member("object")).and_then(Value::as_str).expect("bytecode").to_string();
    let port = TcpListener::bind("127.0.0.1:0").expect("bind").local_addr().expect("addr").port();
    let url = format!("http://127.0.0.1:{port}");
    let mut chain = std::process::Command::new("anvil").args(["--port", &port.to_string(), "--silent"]).spawn().expect("anvil");
    let up = (0..100).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(100));
        std::process::Command::new("cast").args(["chain-id", "--rpc-url", &url]).output().is_ok_and(|o| o.status.success())
    });
    assert!(up, "anvil came up");
    let key = hexfmt::encode(&KEY);
    let made = run("cast", &["send", "--private-key", &key, "--rpc-url", &url, "--json", "--create", &code], None);
    let registry = member_text(&made, "contractAddress").to_ascii_lowercase();
    let l = ledger();
    let hashes: Vec<String> = l.histories.iter().map(|h| hexfmt::encode(&book::entry_id(h))).collect();
    let sent = run("cast", &["send", "--private-key", &key, "--rpc-url", &url, "--json", &registry, "anchorMany(bytes32[])", &format!("[{}]", hashes.join(","))], None);
    let tx = member_text(&sent, "transactionHash").to_ascii_lowercase();
    let b = member_text(&sent, "blockNumber");
    let block = b.strip_prefix("0x").map_or_else(|| b.parse::<u64>().expect("block"), |h| u64::from_str_radix(h, 16).expect("block"));
    run("cast", &["rpc", "--rpc-url", &url, "anvil_mine", "0x100"], None);
    let chain_id: u64 = run("cast", &["chain-id", "--rpc-url", &url], None).trim().parse().expect("chain id");
    let kit = kit_of(&l, Some((chain_id, block, &registry, &tx)));
    let answers: Answers = Arc::default();
    let st = stand(answers.clone(), Some(url.clone()));
    let home = tmp("record-home");
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &home) };
    let src = st.source(chain_id, &registry);
    u::set_source(Some(src.clone()));
    st.lay(&kit);
    let mut sh = boot();
    let _ = app::action::apply(&mut sh, app::action::Action::CheckUpdate);
    settle(&mut sh, app::task::Kind::UpdateCheck);
    if u::name_here(VERSION).is_some() {
        let _ = app::action::apply(&mut sh, app::action::Action::FetchUpdate);
        settle(&mut sh, app::task::Kind::UpdateFetch);
        assert!(matches!(&sh.update.phase, Phase::Ready(r) if r.block == block), "{:?}", sh.update.phase);
    }
    u::set_source(None);
    for n in names() {
        assert_eq!(u::on_chain(&src, &kit, &n, &digest()), u::Chain::Held(block), "{n}");
    }
    let _ = chain.kill();
    let rows: Vec<Value> = answers
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|((m, p), a)| Value::Obj(vec![("answer".into(), s(a)), ("method".into(), s(m)), ("params".into(), s(p))]))
        .collect();
    let doc = Value::Obj(vec![
        ("_".into(), s("Recorded by records_the_registry_answers: anvil, the bare-form registry of this test (anchor and anchorMany emitting Anchored(address indexed, bytes32 indexed)) built with forge, the ledger of this test anchored by anchorMany from its own key, 256 blocks mined after; each chain question the update check asked, with anvil's answer.")),
        ("block".into(), Value::Int(block)),
        ("chainId".into(), Value::Int(chain_id)),
        ("kit".into(), s(&hexfmt::encode(&kit))),
        ("registry".into(), s(&registry)),
        ("rpc".into(), Value::Arr(rows)),
        ("tx".into(), s(&tx)),
    ]);
    std::fs::write(here(FIXTURE), z::json::canon_bytes(&doc)).expect("the fixture is written");
    let _ = std::fs::remove_dir_all(&home);
    let _ = std::fs::remove_dir_all(&work);
}
