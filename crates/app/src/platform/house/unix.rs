pub fn system_home() -> String {
    eravon_os::user_home().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn downloads_dir(home: &str) -> String {
    std::path::Path::new(home).join("Downloads").to_string_lossy().into_owned()
}

pub fn console() -> bool {
    true
}

pub fn alert(_text: &str) {}

fn ended(bin: &str, st: std::process::ExitStatus) -> Result<(), String> {
    if st.success() { Ok(()) } else { Err(crate::fill!(crate::house::i18n::Key::ErrExited; bin, format!("{:?}", st.code()))) }
}

fn cant_start(bin: &str, e: &std::io::Error) -> String {
    crate::fill!(crate::house::i18n::Key::ErrCantStart; bin, e.to_string())
}

#[cfg(target_os = "linux")]
pub fn run(bin: &str, args: &[&str]) -> Result<(), String> {
    let st = eravon_os::spawn(std::process::Command::new(bin).args(args)).and_then(|mut c| c.wait()).map_err(|e| cant_start(bin, &e))?;
    ended(bin, st)
}

pub const GLANCE: std::time::Duration = std::time::Duration::from_millis(300);

const GLANCE_STEP: std::time::Duration = std::time::Duration::from_millis(5);

pub fn launch(bin: &str, args: &[&str]) -> Result<(), String> {
    let until = std::time::Instant::now() + GLANCE;
    launch_while(bin, args, || {
        std::thread::sleep(GLANCE_STEP);
        std::time::Instant::now() < until
    })
}

fn launch_while(bin: &str, args: &[&str], looking: impl FnMut() -> bool) -> Result<(), String> {
    use std::process::Stdio;
    let mut c = eravon_os::spawn(std::process::Command::new(bin).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())).map_err(|e| cant_start(bin, &e))?;
    match glance(|| c.try_wait().ok().flatten(), looking) {
        Some(st) => ended(bin, st),
        None => {
            std::thread::spawn(move || {
                let _ = c.wait();
            });
            Ok(())
        }
    }
}

fn glance<T>(mut seen: impl FnMut() -> Option<T>, mut looking: impl FnMut() -> bool) -> Option<T> {
    loop {
        if let Some(t) = seen() {
            return Some(t);
        }
        if !looking() {
            return None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELD_FOR: std::time::Duration = std::time::Duration::from_secs(600);

    #[test]
    fn an_opener_still_running_is_left_running() {
        let dir = std::env::temp_dir().join(format!("eravon-launch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let go = dir.join("go");
        let (back, came_back) = std::sync::mpsc::channel::<()>();
        let at = go.clone();
        let holder = std::thread::spawn(move || {
            let first = came_back.recv_timeout(HELD_FOR).is_ok();
            std::fs::write(at, b"").expect("let go");
            first
        });
        let said = launch("sh", &["-c", "until [ -e \"$0\" ]; do sleep 0.05; done", &go.display().to_string()]);
        let _ = back.send(());
        assert!(holder.join().expect("the holder"), "victim: a buyer on Linux whose window stands still until he closes the browser it opened");
        assert_eq!(said, Ok(()));
    }

    #[test]
    fn an_opener_that_cannot_start_is_said() {
        assert!(launch("eravon-no-such-opener", &[]).expect_err("not started").contains("eravon-no-such-opener"));
    }

    #[test]
    fn an_opener_that_fails_at_once_is_said_and_one_that_ends_well_is_not() {
        let why = launch_while("sh", &["-c", "exit 3"], || true).expect_err("victim: one with no browser set who is told the page is opening");
        assert_eq!(why, crate::fill!(crate::house::i18n::Key::ErrExited; "sh", format!("{:?}", Some(3))));
        assert_eq!(launch_while("sh", &["-c", "exit 0"], || true), Ok(()));
    }

    #[test]
    fn a_glance_takes_the_first_ending_seen_and_gives_up_only_when_told() {
        let mut looks = 0;
        assert_eq!(glance(|| Some(7), || false), Some(7), "ended before the first look");
        assert_eq!(glance(|| { looks += 1; (looks == 3).then_some(looks) }, || true), Some(3));
        let mut left = 2;
        assert_eq!(glance(|| None::<u8>, || { left -= 1; left > 0 }), None, "still running when the look is over");
        assert_eq!(left, 0);
    }
}
