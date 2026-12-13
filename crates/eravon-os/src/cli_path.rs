use std::path::{Path, PathBuf};

pub const NAME: &str = "eravon";

pub const ENV_DIR: &str = "ERAVON_CLI_LINK_DIR";

pub const PATH_STAND_IN: &str = "user-path";

pub const MACHINE_PATH_STAND_IN: &str = "machine-path";

pub const MACHINE_INSTALLED_STAND_IN: &str = "machine-installed";

pub const USER_INSTALLED_STAND_IN: &str = "user-installed";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Installed {
    Machine,
    User,
}

pub fn installed_of(machine: Option<&str>, user: Option<&str>, here: &Path, same: &dyn Fn(&str, &Path) -> bool) -> Option<Installed> {
    if machine.is_some_and(|m| same(m, here)) {
        return Some(Installed::Machine);
    }
    if user.is_some_and(|u| same(u, here)) {
        return Some(Installed::User);
    }
    None
}

pub const WITHOUT_PATH: &str = "installed without adding the command line to PATH; run the installer again to add it";

pub fn installer_state(installed: Installed, machine_path: &str, user_path: &str, here: &Path, same: &dyn Fn(&str, &Path) -> bool) -> State {
    let path = match installed {
        Installed::Machine => machine_path,
        Installed::User => user_path,
    };
    if path.split(';').any(|e| same(e, here)) { State::Provided } else { State::InstalledWithoutPath }
}

fn installer_paths() -> (String, String) {
    if moved() {
        let read = |name: &str| place_dir().and_then(|d| std::fs::read_to_string(d.join(name)).ok()).unwrap_or_default();
        return (read(MACHINE_PATH_STAND_IN), read(PATH_STAND_IN));
    }
    crate::imp::installer_paths()
}

pub fn installed_at(dir: &Path) -> Option<Installed> {
    let (machine, user) = records();
    installed_of(machine.as_deref(), user.as_deref(), dir, &crate::imp::same_dir)
}

pub fn installed() -> Option<Installed> {
    let me = std::env::current_exe().ok()?;
    installed_at(me.parent()?)
}

fn records() -> (Option<String>, Option<String>) {
    if moved() {
        let read = |name: &str| place_dir().and_then(|d| std::fs::read_to_string(d.join(name)).ok());
        return (read(MACHINE_INSTALLED_STAND_IN), read(USER_INSTALLED_STAND_IN));
    }
    crate::imp::installed_records()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    On,
    Off,
    Taken(String),
    Provided,
    InstalledWithoutPath,
    Unsupported(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Taken(String),
    Cancelled,
    NotAllowed(String),
    Unsupported(String),
    TooLong(usize),
}

pub fn beside_this_program() -> Option<PathBuf> {
    let me = std::env::current_exe().ok()?;
    Some(me.parent()?.join(crate::cli_file_name()))
}

pub fn place_dir() -> Option<PathBuf> {
    match std::env::var_os(ENV_DIR) {
        Some(d) if !d.is_empty() => Some(PathBuf::from(d)),
        _ => crate::imp::cli_default_dir(),
    }
}

fn moved() -> bool {
    std::env::var_os(ENV_DIR).is_some_and(|d| !d.is_empty())
}

pub fn state(cli: &Path) -> State {
    if let Some(why) = unsupported(cli) {
        return State::Unsupported(why);
    }
    if let Some(dir) = cli.parent() {
        if let Some(kind) = installed_at(dir) {
            let (machine, user) = installer_paths();
            return installer_state(kind, &machine, &user, dir, &crate::imp::same_dir);
        }
    }
    if crate::imp::cli_provided(cli, moved()) {
        return State::Provided;
    }
    crate::imp::cli_state(cli, moved())
}

pub fn enable(cli: &Path) -> Result<State, Refused> {
    match state(cli) {
        State::On | State::Provided => Ok(state(cli)),
        State::InstalledWithoutPath => Err(Refused::Unsupported(WITHOUT_PATH.into())),
        State::Unsupported(why) => Err(Refused::Unsupported(why)),
        State::Taken(what) => Err(Refused::Taken(what)),
        State::Off => {
            crate::imp::cli_enable(cli, moved())?;
            Ok(state(cli))
        }
    }
}

pub fn disable(cli: &Path) -> Result<State, Refused> {
    match state(cli) {
        State::Off | State::Provided => Ok(state(cli)),
        State::InstalledWithoutPath => Err(Refused::Unsupported(WITHOUT_PATH.into())),
        State::Unsupported(why) => Err(Refused::Unsupported(why)),
        State::Taken(what) => taken_off(cli, what),
        State::On => {
            crate::imp::cli_disable(cli, moved())?;
            Ok(state(cli))
        }
    }
}

fn taken_off(_cli: &Path, what: String) -> Result<State, Refused> {
    Err(Refused::Taken(what))
}


fn unsupported(cli: &Path) -> Option<String> {
    if !cli.is_file() {
        return Some(format!("no command line at {}", cli.display()));
    }
    crate::imp::cli_unsupported(cli)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_installed_where_an_install_record_names_its_folder() {
        let here = Path::new("/apps/Eravon");
        let same = |r: &str, d: &Path| r.trim_end_matches('/') == d.display().to_string();
        assert_eq!(installed_of(Some("/apps/Eravon/"), None, here, &same), Some(Installed::Machine), "the machine-wide record");
        assert_eq!(installed_of(None, Some("/apps/Eravon"), here, &same), Some(Installed::User), "the user's record");
        assert_eq!(installed_of(Some("/apps/Other"), Some("/opt/u/Eravon"), here, &same), None, "records naming another folder: a copy run from elsewhere");
        assert_eq!(installed_of(None, None, here, &same), None, "no record: not installed");
        assert_eq!(installed_of(Some("/apps/Eravon"), Some("/apps/Eravon"), here, &same), Some(Installed::Machine));
        assert_eq!(installed_of(Some(""), Some(""), here, &same), None, "an empty record names no folder");
    }

    #[test]
    fn the_installer_provides_the_command_line_only_where_it_wrote_its_folder_into_its_own_path() {
        let here = Path::new("/apps/Eravon");
        let same = |e: &str, d: &Path| !e.trim().is_empty() && e.trim().trim_end_matches('/') == d.display().to_string();
        assert_eq!(installer_state(Installed::Machine, "/bin;/apps/Eravon/", "", here, &same), State::Provided, "whole machine, on the machine's PATH");
        assert_eq!(installer_state(Installed::User, "", "/apps/Eravon", here, &same), State::Provided, "one user, on the user's PATH");
        assert_eq!(installer_state(Installed::Machine, "/bin", "", here, &same), State::InstalledWithoutPath, "whole machine, left off the machine's PATH");
        assert_eq!(installer_state(Installed::User, "", "/bin;", here, &same), State::InstalledWithoutPath, "one user, left off the user's PATH");
        assert_eq!(installer_state(Installed::Machine, "", "/apps/Eravon", here, &same), State::InstalledWithoutPath, "a whole-machine install is not provided by an entry on the user's side");
        assert_eq!(installer_state(Installed::User, "/apps/Eravon", "", here, &same), State::InstalledWithoutPath, "nor a one-user install by the machine's side");
    }
}
