use std::path::PathBuf;

static RUN: std::sync::OnceLock<crate::places::Places> = std::sync::OnceLock::new();

#[track_caller]
pub(crate) fn hold_for_run(p: crate::places::Places) {
    let held = RUN.get_or_init(|| p.clone());
    taken(true, Some(held), &p);
}

#[track_caller]
pub(crate) fn taken(took: bool, now: Option<&crate::places::Places>, asked: &crate::places::Places) {
    if let Some(why) = not_taken(took, now, asked) {
        panic!("{}: {why}", std::panic::Location::caller());
    }
}

pub fn not_taken(took: bool, now: Option<&crate::places::Places>, asked: &crate::places::Places) -> Option<String> {
    match now {
        _ if took => None,
        Some(n) if same(n, asked) => None,
        n => Some(format!("the data place {asked:?} was not taken: it is already {n:?} (read before it was set, or set by another test in this process)")),
    }
}

pub fn same(a: &crate::places::Places, b: &crate::places::Places) -> bool {
    a.key_account == b.key_account && a.machine_dir == b.machine_dir && a.user_home == b.user_home
}

pub(crate) fn not_the_product_place() {
    let temp = std::env::temp_dir();
    if let Some(p) = instead_of_the_product(eravon_os::data_dir().ok().as_deref(), &temp) {
        crate::places::offer(p);
    }
}

pub fn instead_of_the_product(place: Option<&std::path::Path>, temp: &std::path::Path) -> Option<crate::places::Places> {
    let place = place?;
    if place.starts_with(temp) || nearest(place).starts_with(nearest(temp)) {
        return None;
    }
    let home = temp.join(format!("eravon-vault-home-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&home);
    Some(crate::places::Places { key_account: crate::places::ACCOUNT.to_string(), machine_dir: None, user_home: Some(home) })
}

fn nearest(p: &std::path::Path) -> PathBuf {
    let mut at = p.to_path_buf();
    let mut rest: Vec<std::ffi::OsString> = Vec::new();
    loop {
        if let Ok(real) = std::fs::canonicalize(&at) {
            return rest.iter().rev().fold(real, |acc, part| acc.join(part));
        }
        match (at.file_name().map(|f| f.to_os_string()), at.parent().map(std::path::Path::to_path_buf)) {
            (Some(name), Some(up)) => {
                rest.push(name);
                at = up;
            }
            _ => return p.to_path_buf(),
        }
    }
}

pub(crate) fn held() -> Option<&'static crate::places::Places> {
    RUN.get()
}

fn dir() -> PathBuf {
    std::env::temp_dir().join(format!("eravon-vault-machine-{}", std::process::id()))
}

fn store_dir() -> PathBuf {
    std::env::temp_dir().join(format!("eravon-store-machine-{}", std::process::id()))
}

pub fn fresh() -> String {
    crate::glue::take_turn();
    crate::kdf::set_light(None);
    let ours = dir();
    hold_for_run(crate::places::Places { key_account: crate::places::ACCOUNT.to_string(), machine_dir: Some(ours.clone()), user_home: None });
    eravon_store::writer::machine_at(Some(store_dir()));
    let d = crate::home::machine_dir().expect("the test machine directory");
    let tmp = std::fs::canonicalize(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir());
    let under_tmp = d.starts_with(std::env::temp_dir()) || std::fs::canonicalize(d.parent().unwrap_or(&d)).is_ok_and(|p| p.starts_with(&tmp));
    let home_tmp = std::env::var_os(eravon_os::HOME_VAR).map(PathBuf::from).is_some_and(|h| d.starts_with(&h) && (h.starts_with(std::env::temp_dir()) || h.starts_with(&tmp)));
    assert!(d == ours || under_tmp || home_tmp, "the test machine directory {} is not under the temporary directory", d.display());
    let data = d.display().to_string();
    crate::keybox::lock();
    eravon_store::writer::let_go(&data);
    crate::tokens::forget(&data);
    crate::local::forget_labels();
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("the test machine directory");
    crate::records::bind(&data).expect("the run binds the test machine directory");
    data
}

#[cfg(test)]
mod tests {
    use crate::places::{Places, ACCOUNT};
    use std::path::PathBuf;

    fn at(dir: &str) -> Places {
        Places { key_account: ACCOUNT.to_string(), machine_dir: Some(PathBuf::from(dir)), user_home: None }
    }

    #[test]
    fn a_place_set_again_to_another_and_a_read_of_the_products_own_place_are_not_silent() {
        assert_eq!(super::not_taken(true, Some(&at("/t/a")), &at("/t/a")), None);
        assert_eq!(super::not_taken(false, Some(&at("/t/a")), &at("/t/a")), None, "the same place again is no change");
        assert!(super::not_taken(false, Some(&at("/t/a")), &at("/t/b")).is_some(), "victim: a test that set its own place and silently used another test's");
        let temp = std::env::temp_dir();
        assert!(super::instead_of_the_product(Some(&temp.join("home/Library/Application Support/ERAVON")), &temp).is_none());
        assert!(super::instead_of_the_product(None, &temp).is_none(), "no home: no place to land on");
        let real = PathBuf::from("/eravon-no-such-home/Library/Application Support/ERAVON");
        let own = super::instead_of_the_product(Some(&real), &temp).expect("victim: one whose real key box a test opens with a test passcode");
        assert!(own.user_home.is_some_and(|h| h.starts_with(&temp)) && own.machine_dir.is_none(), "a run that set nothing has a home of its own under the temporary directory, wherever it is run");
    }
}
