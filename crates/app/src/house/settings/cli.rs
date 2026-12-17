use eravon_os::cli_path::{self, State};

fn beside() -> Result<std::path::PathBuf, State> {
    cli_path::beside_this_program().ok_or_else(|| State::Unsupported("这个程序的位置读不出来".into()))
}

pub fn cli_read() -> State {
    match beside() {
        Ok(cli) => cli_path::state(&cli),
        Err(s) => s,
    }
}

pub use eravon_cli::deskops::home::cli_word;
