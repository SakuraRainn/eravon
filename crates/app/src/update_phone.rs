use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::Arc;

use crate::action::Applied;
use crate::shell::Shell;
use crate::task::{Kind, Spawned};
use crate::update::{Asset, Fetched, Release, Version};
use eravon::json::Value;
use eravon_chain::wire::W;

pub const ANDROID_TAG: &str = "-android.";

pub const APK_NAME: &str = "ERAVON-{v}-android-arm64.apk";

pub const RECORD: &str = "update-phone.json";
pub const PACKAGES: &str = "update-phone";

pub const RECORD_FORM: &str = "eravon-mobile/update/1";

pub const STATUS_SUCCESS: u64 = 0;
pub const STATUS_BLOCKED: u64 = 2;
pub const STATUS_ABORTED: u64 = 3;
pub const STATUS_INVALID: u64 = 4;
pub const STATUS_CONFLICT: u64 = 5;
pub const STATUS_STORAGE: u64 = 6;
pub const STATUS_INCOMPATIBLE: u64 = 7;

pub const NEED_ALLOW: &str = "allow";

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Newer {
    pub name: String,
    pub url: String,
    pub code: u64,
    pub android_only: bool,
    pub release: Option<Release>,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Seen {
    #[default]
    Unasked,
    Asking,
    Newer(Box<Newer>),
    Current,
    Unchecked(String),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ready {
    pub code: u64,
    pub name: String,
    pub path: PathBuf,
    pub digest: String,
    pub block: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Summed {
    pub code: u64,
    pub name: String,
    pub path: PathBuf,
    pub digest: String,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Phase {
    #[default]
    Idle,
    Fetching { code: u64, name: String },
    Ready(Ready),
    Summed(Summed),
    Unverified { code: u64, name: String },
    SumsFailed { name: String },
    ChainFailed { name: String },
    Broken { name: String },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Said {
    Allow,
    NotInstalled,
    Failed(u64, String),
}

#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub got: Arc<AtomicU64>,
    pub total: Arc<AtomicU64>,
    pub stage: Arc<AtomicU8>,
}

impl Newer {
    pub fn small(&self) -> bool {
        self.release.as_ref().is_some_and(|r| !r.on_chain())
    }
}

impl Progress {
    pub fn read(&self) -> (u64, u64, u8) {
        (self.got.load(Ordering::SeqCst), self.total.load(Ordering::SeqCst), self.stage.load(Ordering::SeqCst))
    }

    fn reset(&self) {
        self.got.store(0, Ordering::SeqCst);
        self.total.store(0, Ordering::SeqCst);
        self.stage.store(0, Ordering::SeqCst);
    }
}

#[derive(Clone, Debug, Default)]
pub struct State {
    pub seen: Seen,
    pub checked_at: Option<u64>,
    pub by_hand: bool,
    pub phase: Phase,
    pub said: Option<Said>,
    pub progress: Progress,
    pub stop: Arc<AtomicBool>,
    pub restored: bool,
    pub line_kept: bool,
    pub updated: Option<String>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Do {
    Fetch,
    Cancel,
    Install { again: bool },
    Installed { status: u64, message: String },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fetch {
    pub code: u64,
    pub name: String,
    pub got: Fetched,
    pub path: PathBuf,
}

pub fn code_of(v: Version, build: u64) -> Option<u64> {
    let (major, minor, patch, small) = v;
    let build = match small {
        0 => build,
        n if build == 1 => n.checked_add(1)?,
        _ => return None,
    };
    (minor < 100 && patch < 100 && (1..100).contains(&build) && major < 10_000).then(|| (major * 10_000 + minor * 100 + patch) * 100 + build)
}

pub fn name_of(v: Version, build: u64) -> String {
    let shown = crate::update::shown(v);
    if build == 1 { shown } else { format!("{shown} ({build})") }
}

pub fn page_of(tag: &str) -> Option<(Version, u64)> {
    let bare = tag.strip_prefix('v')?;
    match bare.split_once(ANDROID_TAG) {
        None => Some((crate::update::version_of(bare)?, 1)),
        Some((v, typed)) => {
            let n = typed.parse::<u64>().ok().filter(|n| n.to_string() == typed && (1..100).contains(n))?;
            Some((crate::update::version_of(v)?, n))
        }
    }
}

pub fn apk_name(v: Version) -> String {
    APK_NAME.replace(crate::update::AT_VERSION, &crate::update::shown(v))
}

pub fn record_in(machine: &Path) -> PathBuf {
    machine.join(RECORD)
}

pub fn packages_in(machine: &Path) -> PathBuf {
    machine.join(PACKAGES)
}

fn forget(machine: &Path) {
    drop_record(&record_in(machine));
    let _ = std::fs::remove_dir_all(packages_in(machine));
}

fn yes(w: &W, k: &str) -> bool {
    matches!(w.member(k).map(|x| &x.body), Some(eravon_chain::wire::Body::Bool(true)))
}

fn asset_of(w: &W) -> Option<Asset> {
    Some(Asset { name: w.member("name")?.as_str()?.to_string(), url: w.member("browser_download_url")?.as_str()?.to_string(), size: w.member("size")?.as_u64()? })
}

fn package_of(assets: &[Asset], v: Version) -> Option<Asset> {
    let want = apk_name(v);
    assets.iter().find(|a| a.name == want).cloned()
}

pub fn pick(listing: &[u8], installed: u64, takes_small: bool) -> Option<Seen> {
    let all = eravon_chain::wire::parse(listing)?;
    let mut best: Option<Newer> = None;
    for r in all.as_arr()? {
        let Some((v, build)) = r.member("tag_name").and_then(W::as_str).and_then(page_of) else { continue };
        let small = crate::update::small(v);
        if yes(r, "draft") || yes(r, "prerelease") != small || (small && !takes_small) {
            continue;
        }
        let (Some(code), Some(url)) = (code_of(v, build), r.member("html_url").and_then(W::as_str)) else { continue };
        let assets: Vec<Asset> = r.member("assets").and_then(W::as_arr).map(|a| a.iter().filter_map(asset_of).collect()).unwrap_or_default();
        let Some(package) = package_of(&assets, v) else { continue };
        if best.as_ref().is_some_and(|b| b.code >= code) {
            continue;
        }
        let sums = assets.iter().find(|a| a.name == crate::update::SUMS).cloned();
        let kits: Vec<&Asset> = assets.iter().filter(|a| Path::new(&a.name).extension().is_some_and(|e| e == eravon_glue::container::EXT_KIT)).collect();
        let published = r.member("published_at").and_then(W::as_str).unwrap_or_default().chars().take(10).collect();
        let release = match (sums, kits.as_slice()) {
            (Some(sums), _) if small => Some(Release { version: v, published, package, sums, kit: None }),
            (Some(sums), [kit]) => Some(Release { version: v, published, package, sums, kit: Some((*kit).clone()) }),
            _ if small => continue,
            _ => None,
        };
        best = Some(Newer { name: name_of(v, build), url: url.to_string(), code, android_only: build > 1, release });
    }
    Some(match best {
        Some(n) if n.code > installed => Seen::Newer(Box::new(n)),
        _ => Seen::Current,
    })
}

pub fn check(src: &crate::update::Source, installed: u64, takes_small: bool, stop: &AtomicBool) -> Seen {
    let url = crate::update::listing_url(src);
    let mut page = Vec::new();
    match eravon_net::pull(&url, &eravon_net::Pull { idle: crate::update::IDLE, most: crate::update::LIST_MOST, stop }, &mut page, &mut |_, _| {}) {
        Ok(p) if p.status == 200 => pick(&page, installed, takes_small).unwrap_or_else(|| Seen::Unchecked(eravon_net::sayable(&url))),
        Ok(p) => Seen::Unchecked(format!("{} {}", eravon_net::sayable(&url), p.status)),
        Err(f) => Seen::Unchecked(format!("{}: {f:?}", eravon_net::sayable(&url))),
    }
}

pub fn due(s: &State, now: u64) -> bool {
    s.checked_at.is_none_or(|at| now >= at.saturating_add(crate::update::EVERY))
}

pub fn wanted(shell: &Shell, auto: bool) -> bool {
    !auto || matches!(shell.update_phone.phase, Phase::Unverified { .. }) || (shell.machine.update_check && due(&shell.update_phone, crate::when::wall_secs()))
}

pub fn began(shell: &mut Shell, got: Spawned, auto: bool) -> Applied {
    match got {
        Spawned::Started => {
            shell.update_phone.seen = Seen::Asking;
            shell.update_phone.by_hand = !auto;
            Applied::Started(Kind::UpdateCheck)
        }
        Spawned::InFlight => Applied::Refused(Kind::UpdateCheck),
    }
}

pub fn landed(shell: &mut Shell, seen: &Seen, at: u64) {
    let refused = matches!(seen, Seen::Newer(n) if n.small()) && !shell.machine.takes_small();
    shell.update_phone.seen = if refused { Seen::Unasked } else { seen.clone() };
    shell.update_phone.checked_at = Some(at);
}

pub fn relined(shell: &mut Shell, on: bool) {
    let p = &mut shell.update_phone;
    p.checked_at = None;
    if on {
        if p.seen == Seen::Current {
            p.seen = Seen::Unasked;
        }
        return;
    }
    if matches!(&p.seen, Seen::Newer(n) if n.small()) {
        p.seen = Seen::Unasked;
        p.stop.store(true, Ordering::SeqCst);
    }
    if matches!(p.phase, Phase::Summed(_)) {
        put_away(shell);
    }
}

fn put_away(shell: &mut Shell) {
    if let Ok(m) = crate::home::machine_dir() {
        forget(&m);
    }
    shell.update_phone.phase = Phase::Idle;
}

pub fn keep_line(shell: &mut Shell) {
    if shell.update_phone.line_kept || !shell.unlocked() {
        return;
    }
    shell.update_phone.line_kept = true;
    if shell.machine.update_small.is_some() || !crate::update::small(crate::update::here()) {
        return;
    }
    match crate::machine::update(|m| {
        m.update_small.get_or_insert(true);
    }) {
        Ok(m) => shell.machine = m,
        Err(f) => shell.faults.push(f),
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Record {
    pub code: u64,
    pub name: String,
    pub package: String,
    pub digest: String,
    pub verified: bool,
    pub summed: bool,
    pub block: Option<u64>,
}

pub fn record_bytes(r: &Record) -> Vec<u8> {
    let mut m: Vec<(String, Value)> = vec![
        ("code".into(), Value::Int(r.code)),
        ("digest".into(), Value::Str(r.digest.clone())),
        ("form".into(), Value::Str(RECORD_FORM.into())),
        ("name".into(), Value::Str(r.name.clone())),
        ("package".into(), Value::Str(r.package.clone())),
        ("verified".into(), Value::Bool(r.verified)),
    ];
    if r.summed {
        m.push(("summed".into(), Value::Bool(true)));
    }
    if let Some(b) = r.block {
        m.push(("block".into(), Value::Int(b)));
    }
    m.sort_by(|a, b| a.0.cmp(&b.0));
    eravon::json::canon_bytes(&Value::Obj(m))
}

pub fn record_of(bytes: &[u8]) -> Option<Record> {
    let v = eravon::json::parse(bytes).ok()?;
    if v.member("form").and_then(Value::as_str) != Some(RECORD_FORM) {
        return None;
    }
    let text = |k: &str| v.member(k).and_then(Value::as_str).map(str::to_string);
    let package = text("package").filter(|p| !p.is_empty() && Path::new(p).file_name().is_some_and(|f| f == p.as_str()))?;
    Some(Record { code: v.member("code").and_then(Value::as_int)?, name: text("name").unwrap_or_default(), package, digest: text("digest")?, verified: v.member("verified") == Some(&Value::Bool(true)), summed: v.member("summed") == Some(&Value::Bool(true)), block: v.member("block").and_then(Value::as_int) })
}

pub fn read_record(at: &Path) -> Option<Record> {
    std::fs::read(at).ok().and_then(|b| record_of(&b))
}

pub fn write_record(at: &Path, r: &Record) -> std::io::Result<()> {
    if let Some(d) = at.parent() {
        std::fs::create_dir_all(d)?;
    }
    let part = at.with_extension("json.part");
    std::fs::write(&part, record_bytes(r))?;
    std::fs::rename(&part, at)
}

fn drop_record(at: &Path) {
    let _ = std::fs::remove_file(at);
}

pub fn restore(machine: &Path, installed: u64) -> (Phase, Option<String>) {
    let Some(r) = read_record(&record_in(machine)) else { return (Phase::Idle, None) };
    if r.code <= installed {
        forget(machine);
        return (Phase::Idle, (r.code == installed && (r.verified || r.summed)).then_some(r.name));
    }
    let path = packages_in(machine).join(&r.package);
    let same = crate::update::digest_of_file(&path).is_some_and(|d| d.eq_ignore_ascii_case(&r.digest));
    match (same, r.verified, r.block) {
        (true, true, Some(block)) => (Phase::Ready(Ready { code: r.code, name: r.name, path, digest: r.digest, block }), None),
        (true, false, None) if r.summed => (Phase::Summed(Summed { code: r.code, name: r.name, path, digest: r.digest }), None),
        (true, false, _) => (Phase::Unverified { code: r.code, name: r.name }, None),
        _ => {
            forget(machine);
            (Phase::Idle, None)
        }
    }
}

pub fn restored(shell: &mut Shell, installed: u64) {
    if shell.update_phone.restored {
        return;
    }
    shell.update_phone.restored = true;
    if let Ok(m) = crate::home::machine_dir() {
        let (phase, updated) = restore(&m, installed);
        if !matches!(shell.update_phone.phase, Phase::Fetching { .. }) {
            shell.update_phone.phase = phase;
        }
        shell.update_phone.updated = updated;
    }
}

#[allow(clippy::too_many_arguments)]
pub fn fetch_now(src: &crate::update::Source, rel: &Release, code: u64, name: &str, machine: &Path, stop: &AtomicBool, p: &Progress) -> Fetch {
    let at = record_in(machine);
    forget(machine);
    let got = crate::update::fetch(
        src,
        rel,
        &crate::update::dir_in(machine),
        stop,
        &|n, of| {
            p.got.store(n, Ordering::SeqCst);
            p.total.store(of, Ordering::SeqCst);
        },
        &|s| p.stage.store(s, Ordering::SeqCst),
    );
    let path = packages_in(machine).join(&rel.package.name);
    let keep = |verified: bool, summed: bool, block: Option<u64>| -> bool {
        let from = crate::update::dir_in(machine).join(&rel.package.name);
        let moved = std::fs::create_dir_all(packages_in(machine)).and_then(|()| std::fs::rename(&from, &path)).is_ok();
        crate::update::clear(&crate::update::dir_in(machine));
        let Some(digest) = moved.then(|| crate::update::digest_of_file(&path)).flatten() else { return false };
        write_record(&at, &Record { code, name: name.to_string(), package: rel.package.name.clone(), digest, verified, summed, block }).is_ok()
    };
    let got = match got {
        Fetched::Ready(r) if keep(true, false, Some(r.block)) => Fetched::Ready(r),
        Fetched::Summed(s) if keep(false, true, None) => Fetched::Summed(s),
        Fetched::Unverified(u) if keep(false, false, None) => Fetched::Unverified(u),
        Fetched::Ready(_) | Fetched::Summed(_) | Fetched::Unverified(_) => {
            forget(machine);
            Fetched::Unreached(String::new())
        }
        other => other,
    };
    Fetch { code, name: name.to_string(), got, path }
}

pub fn fetched(shell: &mut Shell, f: &Fetch) {
    let name = f.name.clone();
    if matches!(f.got, Fetched::Summed(_)) && !shell.machine.takes_small() {
        put_away(shell);
        return;
    }
    shell.update_phone.phase = match &f.got {
        Fetched::Ready(r) => Phase::Ready(Ready { code: f.code, name, path: f.path.clone(), digest: r.digest.clone(), block: r.block }),
        Fetched::Summed(s) => Phase::Summed(Summed { code: f.code, name, path: f.path.clone(), digest: s.digest.clone() }),
        Fetched::Unverified(_) => Phase::Unverified { code: f.code, name },
        Fetched::SumsFailed => Phase::SumsFailed { name },
        Fetched::ChainFailed(_) => Phase::ChainFailed { name },
        Fetched::Unreached(_) => Phase::Broken { name },
        Fetched::Cancelled => Phase::Idle,
    };
}

type Installer = Arc<dyn Fn(&str) -> Result<(), String> + Send + Sync>;

static INSTALLER: std::sync::RwLock<Option<Installer>> = std::sync::RwLock::new(None);

pub fn set_installer(f: impl Fn(&str) -> Result<(), String> + Send + Sync + 'static) {
    *INSTALLER.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(f));
}

fn hand_over(path: &Path) -> Result<(), String> {
    let f = INSTALLER.read().unwrap_or_else(|e| e.into_inner()).clone();
    match f {
        Some(f) => f(&path.display().to_string()),
        None => Err(String::new()),
    }
}

fn may_install(path: &Path, digest: &str) -> bool {
    crate::update::digest_of_file(path).is_some_and(|d| d.eq_ignore_ascii_case(digest))
}

pub struct Plan {
    src: crate::update::Source,
    rel: Release,
    code: u64,
    name: String,
    machine: PathBuf,
    stop: Arc<AtomicBool>,
    progress: Progress,
}

impl Plan {
    pub fn run(self) -> Fetch {
        fetch_now(&self.src, &self.rel, self.code, &self.name, &self.machine, &self.stop, &self.progress)
    }
}

pub fn plan(shell: &mut Shell) -> Option<Plan> {
    let Seen::Newer(n) = &shell.update_phone.seen else { return None };
    let rel = n.release.clone()?;
    if matches!(&shell.update_phone.phase, Phase::Ready(Ready { code, .. }) | Phase::Summed(Summed { code, .. }) if *code >= n.code) {
        return None;
    }
    let machine = crate::home::machine_dir().ok()?;
    let stop = Arc::new(AtomicBool::new(false));
    shell.update_phone.stop = stop.clone();
    shell.update_phone.progress.reset();
    Some(Plan { src: crate::update::source(), rel, code: n.code, name: n.name.clone(), machine, stop, progress: shell.update_phone.progress.clone() })
}

pub fn fetch_began(shell: &mut Shell, got: Spawned) -> Applied {
    match (got, &shell.update_phone.seen) {
        (Spawned::Started, Seen::Newer(n)) => {
            shell.update_phone.said = None;
            shell.update_phone.phase = Phase::Fetching { code: n.code, name: n.name.clone() };
            Applied::Started(Kind::UpdateFetch)
        }
        _ => Applied::Refused(Kind::UpdateFetch),
    }
}

pub fn act(shell: &mut Shell, what: Do) -> Applied {
    use crate::update::Did;
    match what {
        Do::Fetch => Applied::Update(Did::Nothing),
        Do::Cancel => {
            shell.update_phone.stop.store(true, Ordering::SeqCst);
            Applied::Update(Did::Cancelled)
        }
        Do::Install { again } => {
            let (Phase::Ready(Ready { name, path, digest, .. }) | Phase::Summed(Summed { name, path, digest, .. })) = shell.update_phone.phase.clone() else { return Applied::Update(Did::Nothing) };
            if !may_install(&path, &digest) {
                if let Ok(m) = crate::home::machine_dir() {
                    forget(&m);
                }
                shell.update_phone.phase = Phase::SumsFailed { name };
                return Applied::Update(Did::Nothing);
            }
            match hand_over(&path) {
                Ok(()) => {
                    shell.update_phone.said = None;
                    Applied::Update(Did::Opened)
                }
                Err(e) if e == NEED_ALLOW => {
                    shell.update_phone.said = Some(if again { Said::NotInstalled } else { Said::Allow });
                    Applied::Update(Did::Nothing)
                }
                Err(e) => {
                    shell.update_phone.said = Some(Said::Failed(1, e));
                    Applied::Update(Did::Nothing)
                }
            }
        }
        Do::Installed { status, message } => {
            shell.update_phone.said = (status != STATUS_SUCCESS).then_some(Said::Failed(status, message));
            Applied::Update(Did::Nothing)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(tag: &str, assets: &[&str]) -> String {
        let rows: Vec<String> = assets.iter().map(|a| format!(r#"{{"name":"{a}","browser_download_url":"https://example.invalid/{a}","size":1}}"#)).collect();
        format!(r#"{{"tag_name":"{tag}","html_url":"https://example.invalid/{tag}","draft":false,"prerelease":false,"assets":[{}]}}"#, rows.join(","))
    }

    fn newer(s: Option<Seen>) -> Newer {
        match s {
            Some(Seen::Newer(n)) => *n,
            other => panic!("not newer: {other:?}"),
        }
    }

    #[test]
    fn the_code_is_the_one_the_android_build_writes() {
        assert_eq!(code_of((0, 1, 4, 0), 1), Some(10_401), "victim: a phone told of an update it already has, or not told of one it lacks");
        assert_eq!(code_of((0, 1, 2, 0), 2), Some(10_202));
        assert_eq!(code_of((1, 0, 0, 0), 99), Some(1_000_099));
        assert_eq!(code_of((0, 100, 0, 0), 1), None);
        assert_eq!(code_of((0, 1, 100, 0), 1), None);
        assert_eq!(code_of((0, 1, 0, 0), 0), None);
        assert_eq!(code_of((0, 1, 0, 0), 100), None);
        assert_eq!((code_of((0, 1, 5, 0), 1), code_of((0, 1, 5, 1), 1), code_of((0, 1, 5, 98), 1), code_of((0, 1, 6, 0), 1)), (Some(10_501), Some(10_502), Some(10_599), Some(10_601)), "a small version stands between its release and the next");
        assert_eq!((code_of((0, 1, 5, 99), 1), code_of((0, 1, 5, 1), 2)), (None, None));
        assert_eq!(name_of((0, 1, 5, 1), 1), "0.1.5.1");
        assert_eq!(name_of((0, 1, 4, 0), 1), "0.1.4");
        assert_eq!(name_of((0, 1, 4, 0), 3), "0.1.4 (3)");
    }

    #[test]
    fn a_page_is_the_main_one_or_an_android_one_and_nothing_else() {
        assert_eq!(page_of("v0.1.4"), Some(((0, 1, 4, 0), 1)));
        assert_eq!(page_of("v0.1.2-android.2"), Some(((0, 1, 2, 0), 2)));
        for bad in ["0.1.4", "v0.1.4-android.0", "v0.1.4-android.100", "v0.1.4-android.02", "v0.1.4-android.x", "v0.1.4-beta.1", "v0.1"] {
            assert_eq!(page_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_phone_takes_only_its_own_package_from_the_newest_page_that_carries_it() {
        let apk = |v: &str| format!("ERAVON-{v}-android-arm64.apk");
        let full = |tag: &str, v: &str| page(tag, &[&apk(v), crate::update::SUMS, &format!("eravon-{v}.zkit")]);
        let list = format!("[{},{},{}]", page("v0.1.4", &["ERAVON-0.1.4-macos-arm64.dmg", crate::update::SUMS, "eravon-0.1.4.zkit"]), full("v0.1.3", "0.1.3"), full("v0.1.3-android.2", "0.1.3"));
        let n = newer(pick(list.as_bytes(), code_of((0, 1, 3, 0), 1).unwrap(), false));
        assert_eq!((n.name.as_str(), n.code, n.android_only), ("0.1.3 (2)", 10_302, true), "victim: a phone on the main build never offered the higher build of the same version");
        let r = n.release.expect("a page with its sums and its one record kit installs in the app");
        assert_eq!((r.package.name, r.sums.name, r.kit.expect("its record kit").name), (apk("0.1.3"), crate::update::SUMS.to_string(), "eravon-0.1.3.zkit".to_string()));
        assert_eq!(pick(list.as_bytes(), code_of((0, 1, 3, 0), 2).unwrap(), false), Some(Seen::Current), "victim: a phone told to update to the build it runs");
        for odd in [page("v0.1.5", &["ERAVON-0.1.5-android-x86_64.apk", crate::update::SUMS, "eravon-0.1.5.zkit"]), page("v0.1.5", &["eravon-0.1.5-android.2-arm64.apk", crate::update::SUMS, "eravon-0.1.5.zkit"])] {
            assert_eq!(pick(format!("[{odd}]").as_bytes(), 1, false), Some(Seen::Current), "victim: a phone handed a package built for another machine or named in no form the record kit names: {odd}");
        }
        for skip in [full("v0.1.6", "0.1.6").replace("\"draft\":false", "\"draft\":true"), full("v0.1.6", "0.1.6").replace("\"prerelease\":false", "\"prerelease\":true")] {
            assert_eq!(pick(format!("[{skip}]").as_bytes(), 1, false), Some(Seen::Current), "a draft or a pre-release is no release");
        }
        let bare = newer(pick(format!("[{}]", page("v0.1.7", &[&apk("0.1.7"), crate::update::SUMS])).as_bytes(), 1, false));
        assert!(bare.release.is_none(), "victim: a phone that installs a package it could not check on chain: a page without its record kit is opened, not installed");
        let two = newer(pick(format!("[{}]", page("v0.1.7", &[&apk("0.1.7"), crate::update::SUMS, "a.zkit", "b.zkit"])).as_bytes(), 1, false));
        assert!(two.release.is_none(), "two record kits: none is the one");
        assert_eq!(pick(b"[]", 1, false), Some(Seen::Current));
        assert_eq!(pick(b"not json", 1, false), None, "an unreadable list is not checked, never current");
    }

    #[test]
    fn a_small_version_is_offered_only_with_the_switch_on_and_only_as_a_pre_release_with_its_sums() {
        let apk = |v: &str| format!("ERAVON-{v}-android-arm64.apk");
        let pre = |p: String| p.replace("\"prerelease\":false", "\"prerelease\":true");
        let small = pre(page("v0.1.5.1", &[&apk("0.1.5.1"), crate::update::SUMS]));
        let release = page("v0.1.5", &[&apk("0.1.5"), crate::update::SUMS, "eravon-0.1.5.zkit"]);
        let list = format!("[{small},{release}]");
        let held = code_of((0, 1, 5, 0), 1).unwrap();
        assert_eq!(pick(list.as_bytes(), held, false), Some(Seen::Current), "victim: a phone user who wants releases only and is offered a small version");
        assert_eq!(newer(pick(list.as_bytes(), 10_401, false)).name, "0.1.5", "off: what it says without the small version in the list");
        let n = newer(pick(list.as_bytes(), held, true));
        assert_eq!((n.name.as_str(), n.code, n.small()), ("0.1.5.1", 10_502, true));
        for odd in [page("v0.1.5.1", &[&apk("0.1.5.1"), crate::update::SUMS]), pre(page("v0.1.5.1", &[&apk("0.1.5.1")])), pre(page("v0.1.6", &[&apk("0.1.6"), crate::update::SUMS, "eravon-0.1.6.zkit"]))] {
            assert_eq!(pick(format!("[{odd}]").as_bytes(), held, true), Some(Seen::Current), "{odd}");
        }
        let next = page("v0.1.6", &[&apk("0.1.6"), crate::update::SUMS, "eravon-0.1.6.zkit"]);
        assert_eq!(newer(pick(format!("[{small},{next}]").as_bytes(), held, true)).name, "0.1.6", "the highest of the two lines");
    }

    #[test]
    fn a_package_held_to_its_checksum_only_comes_back_as_that_and_goes_with_the_switch() {
        let m = std::env::temp_dir().join(format!("eravon-phone-summed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&m);
        std::fs::create_dir_all(packages_in(&m)).expect("dir");
        let name = apk_name((0, 1, 5, 1));
        std::fs::write(packages_in(&m).join(&name), b"apk bytes").expect("apk");
        let digest = crate::update::digest_of_file(&packages_in(&m).join(&name)).expect("digest");
        let r = Record { code: 10_502, name: "0.1.5.1".into(), package: name, digest, verified: false, summed: true, block: None };
        write_record(&record_in(&m), &r).expect("record");
        assert_eq!(record_of(&record_bytes(&r)), Some(r.clone()));
        let (phase, _) = restore(&m, 10_501);
        assert!(matches!(&phase, Phase::Summed(s) if s.code == 10_502), "victim: one told a package no record on chain names was checked there: {phase:?}");
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.update_phone.phase = phase;
        relined(&mut sh, false);
        assert_eq!(sh.update_phone.phase, Phase::Idle, "victim: one who turned small versions off and is still offered one to install");
        let _ = std::fs::remove_dir_all(&m);
    }

    #[test]
    fn a_kept_package_comes_back_only_when_it_is_still_the_same_bytes_and_still_newer() {
        let m = std::env::temp_dir().join(format!("eravon-phone-record-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&m);
        let dir = packages_in(&m);
        std::fs::create_dir_all(&dir).expect("dir");
        let name = apk_name((0, 1, 5, 0));
        std::fs::write(dir.join(&name), b"apk bytes").expect("apk");
        let digest = crate::update::digest_of_file(&dir.join(&name)).expect("digest");
        let r = Record { code: 10_501, name: "0.1.5".into(), package: name.clone(), digest, verified: true, summed: false, block: Some(7) };
        write_record(&record_in(&m), &r).expect("record");
        assert!(matches!(restore(&m, 10_401).0, Phase::Ready(ref x) if x.code == 10_501 && x.block == 7), "victim: one who verified a download, was killed and must fetch it again");
        assert_eq!(restore(&m, 10_501), (Phase::Idle, Some("0.1.5".into())), "installed now: the package is cleared and the update is told once");
        assert!(!dir.join(&name).exists() && !record_in(&m).exists());
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join(&name), b"changed bytes").expect("apk");
        write_record(&record_in(&m), &r).expect("record");
        assert_eq!(restore(&m, 10_401).0, Phase::Idle, "victim: one handed bytes changed on disk after the check");
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join(&name), b"apk bytes").expect("apk");
        write_record(&record_in(&m), &Record { verified: false, block: None, ..r.clone() }).expect("record");
        assert_eq!(restore(&m, 10_401).0, Phase::Unverified { code: 10_501, name: "0.1.5".into() }, "an unverified package comes back unverified, never installable");
        assert_eq!(record_of(&record_bytes(&r)), Some(r.clone()));
        assert_eq!(record_of(&record_bytes(&Record { package: "../x.apk".into(), ..r })), None, "a package name with a path is not read");
        let _ = std::fs::remove_dir_all(&m);
    }
}
