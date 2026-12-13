use crate::action::Applied;
use crate::shell::Shell;
use crate::task::{Kind, Spawned};
use crate::update::Version;
use eravon_chain::wire::W;

pub const APK: &str = ".apk";

pub const ANDROID_TAG: &str = "-android.";

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Seen {
    #[default]
    Unasked,
    Asking,
    Newer { name: String, url: String },
    Current,
    Unchecked(String),
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct State {
    pub seen: Seen,
    pub checked_at: Option<u64>,
    pub by_hand: bool,
}

pub fn code_of(v: Version, build: u64) -> Option<u64> {
    let (major, minor, patch) = v;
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

fn yes(w: &W, k: &str) -> bool {
    matches!(w.member(k).map(|x| &x.body), Some(eravon_chain::wire::Body::Bool(true)))
}

pub fn pick(listing: &[u8], installed: u64) -> Option<Seen> {
    let all = eravon_chain::wire::parse(listing)?;
    let mut best: Option<(u64, String, String)> = None;
    for r in all.as_arr()? {
        let Some((v, build)) = r.member("tag_name").and_then(W::as_str).and_then(page_of) else { continue };
        if yes(r, "draft") || yes(r, "prerelease") {
            continue;
        }
        let has_apk = r.member("assets").and_then(W::as_arr).is_some_and(|a| a.iter().any(|x| x.member("name").and_then(W::as_str).is_some_and(|n| n.ends_with(APK))));
        let (Some(code), Some(url), true) = (code_of(v, build), r.member("html_url").and_then(W::as_str), has_apk) else { continue };
        if best.as_ref().is_none_or(|b| code > b.0) {
            best = Some((code, name_of(v, build), url.to_string()));
        }
    }
    Some(match best {
        Some((code, name, url)) if code > installed => Seen::Newer { name, url },
        _ => Seen::Current,
    })
}

pub fn check(src: &crate::update::Source, installed: u64, stop: &std::sync::atomic::AtomicBool) -> Seen {
    let url = crate::update::listing_url(src);
    let mut page = Vec::new();
    match eravon_net::pull(&url, &eravon_net::Pull { idle: crate::update::IDLE, most: crate::update::LIST_MOST, stop }, &mut page, &mut |_, _| {}) {
        Ok(p) if p.status == 200 => pick(&page, installed).unwrap_or_else(|| Seen::Unchecked(eravon_net::sayable(&url))),
        Ok(p) => Seen::Unchecked(format!("{} {}", eravon_net::sayable(&url), p.status)),
        Err(f) => Seen::Unchecked(format!("{}: {f:?}", eravon_net::sayable(&url))),
    }
}

pub fn due(s: &State, now: u64) -> bool {
    s.checked_at.is_none_or(|at| now >= at.saturating_add(crate::update::EVERY))
}

pub fn wanted(shell: &Shell, auto: bool) -> bool {
    !auto || (shell.machine.update_check && due(&shell.update_phone, crate::when::wall_secs()))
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
    shell.update_phone.seen = seen.clone();
    shell.update_phone.checked_at = Some(at);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(tag: &str, asset: &str) -> String {
        format!(r#"{{"tag_name":"{tag}","html_url":"https://example.invalid/{tag}","draft":false,"prerelease":false,"assets":[{{"name":"{asset}","browser_download_url":"https://example.invalid/a","size":1}}]}}"#)
    }

    #[test]
    fn the_code_is_the_one_the_android_build_writes() {
        assert_eq!(code_of((0, 1, 4), 1), Some(10_401), "victim: a phone told of an update it already has, or not told of one it lacks");
        assert_eq!(code_of((0, 1, 2), 2), Some(10_202));
        assert_eq!(code_of((1, 0, 0), 99), Some(1_000_099));
        assert_eq!(code_of((0, 100, 0), 1), None);
        assert_eq!(code_of((0, 1, 100), 1), None);
        assert_eq!(code_of((0, 1, 0), 0), None);
        assert_eq!(code_of((0, 1, 0), 100), None);
        assert_eq!(name_of((0, 1, 4), 1), "0.1.4");
        assert_eq!(name_of((0, 1, 4), 3), "0.1.4 (3)");
    }

    #[test]
    fn a_page_is_the_main_one_or_an_android_one_and_nothing_else() {
        assert_eq!(page_of("v0.1.4"), Some(((0, 1, 4), 1)));
        assert_eq!(page_of("v0.1.2-android.2"), Some(((0, 1, 2), 2)));
        for bad in ["0.1.4", "v0.1.4-android.0", "v0.1.4-android.100", "v0.1.4-android.02", "v0.1.4-android.x", "v0.1.4-beta.1", "v0.1"] {
            assert_eq!(page_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_newest_apk_page_is_told_and_only_when_it_is_newer() {
        let list = format!("[{},{},{},{}]", page("v0.1.4", "ERAVON-0.1.4-macos-arm64.dmg"), page("v0.1.2-android.2", "eravon-0.1.2-android.2.apk"), page("v0.1.3", "eravon-0.1.3.apk"), page("v0.1.3-android.3", "eravon-0.1.3-android.3.apk"));
        assert_eq!(pick(list.as_bytes(), code_of((0, 1, 2), 2).unwrap()), Some(Seen::Newer { name: "0.1.3 (3)".into(), url: "https://example.invalid/v0.1.3-android.3".into() }), "victim: an Android user who never hears of the newer build, or is sent to a page with no apk");
        assert_eq!(pick(list.as_bytes(), code_of((0, 1, 3), 3).unwrap()), Some(Seen::Current), "victim: a phone told to update to the build it runs");
        assert_eq!(pick(b"[]", 1), Some(Seen::Current));
        assert_eq!(pick(b"not json", 1), None, "an unreadable list is not checked, never current");
        let draft = page("v9.0.0", "x.apk").replace("\"draft\":false", "\"draft\":true");
        assert_eq!(pick(format!("[{draft}]").as_bytes(), 1), Some(Seen::Current), "a draft page is no release");
    }
}
