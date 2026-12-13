use std::path::{Path, PathBuf};

pub(crate) fn open_folder(dir: &Path) -> bool {
    let program = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer"
    } else {
        "xdg-open"
    };
    let child = crate::spawn(std::process::Command::new(program).arg(dir).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()));
    match child {
        Ok(mut c) => {
            std::thread::spawn(move || {
                let _ = c.wait();
            });
            true
        }
        Err(_) => false,
    }
}

#[cfg(windows)]
pub const INSTALL_RECORD: &str = r"Software\Kaptonia\Eravon";

#[cfg(windows)]
pub const RECORD_VALUE: &str = "InstallDir";

pub fn machine_default(folder: &Path, named: bool) -> PathBuf {
    if cfg!(target_os = "macos") && !named {
        folder.to_path_buf()
    } else {
        folder.join(crate::machine::APP_DIR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_products_machine_directory_stays_in_the_data_folder_itself_on_macos_while_no_folder_is_named() {
        let folder = Path::new("/data/folder");
        let unnamed = if cfg!(target_os = "macos") { folder.to_path_buf() } else { folder.join(crate::machine::APP_DIR) };
        assert_eq!(machine_default(folder, false), unnamed);
        assert_eq!(machine_default(folder, true), folder.join(crate::machine::APP_DIR));
    }
}
