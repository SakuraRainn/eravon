use super::Notice;
use crate::lang::{fill1, t, Key};
use crate::task::Done;

pub fn of_landed(o: &crate::task::Outcome) -> Option<Notice> {
    match &o.result {
        Ok(Done::Check(r)) => Some(self_checked(r)),
        Ok(Done::Keystore(crate::task::Keystore::BackedUp { path, .. })) => Some(Notice::note(fill1(Key::SaidKeyBackedUp, &eravon_ui::width::file_name(path)))),
        Ok(Done::BackupMade { path, .. }) => Some(Notice::note(fill1(Key::SaidBackupMade, &eravon_ui::width::file_name(path)))),
        Ok(Done::CliPath(eravon_os::cli_path::State::On)) => Some(Notice::note(t(Key::SaidCliPathOn).to_string())),
        Ok(Done::CliPath(eravon_os::cli_path::State::Off)) => Some(Notice::note(t(Key::SaidCliPathOff).to_string())),
        Ok(Done::Copied { root, .. }) => Some(Notice::note(fill1(Key::SaidMigrated, &root.display().to_string()))),
        Ok(Done::BackupSeen { .. } | Done::Vault(_) | Done::House(_) | Done::Archive { .. } | Done::Path(_) | Done::CliPath(_) | Done::Door(_) | Done::Seated(_) | Done::Kept(_) | Done::ChainGas { .. } | Done::ChainsGas { .. } | Done::Updated(_) | Done::PhoneUpdate(..) | Done::PhoneFetched(_)) => None,
        Err(_) => None,
    }
}

pub fn quiet(o: &crate::task::Outcome) -> bool {
    use crate::landing::OnOk;
    o.result.is_ok() && (crate::landing::of(o.kind).ok == OnOk::Quiet || o.stale)
}

pub fn self_checked(r: &crate::probe::Report) -> Notice {
    if r.missing.is_empty() {
        Notice::note(t(Key::SaidSelfCheck).to_string())
    } else {
        Notice::bad(fill1(Key::SelfCheckShort, &r.missing.len().to_string()))
    }
}

#[cfg(test)]
mod self_check {
    #[test]
    fn the_self_check_says_all_good_only_when_nothing_is_missing() {
        let report = |missing: Vec<&'static str>| crate::probe::Report { faces: Vec::new(), missing, sink: String::new(), trace_lines: None, marks: 0 };
        let good = super::self_checked(&report(Vec::new()));
        assert_eq!((good.head.as_str(), good.tone), (crate::lang::t(crate::lang::Key::SaidSelfCheck), crate::house::seller::Tone::Note));
        let short = super::self_checked(&report(vec!["cjk", "mono"]));
        assert_eq!(short.head, crate::lang::fill1(crate::lang::Key::SelfCheckShort, "2"));
        assert_eq!(short.tone, crate::house::seller::Tone::Bad);
    }
}
