use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const EVERY: Duration = eravon_casepost::listen::EVERY;

static GEN: AtomicU64 = AtomicU64::new(0);
static PULLED: AtomicU64 = AtomicU64::new(0);
static WAKE: Mutex<Option<Arc<dyn Fn() + Send + Sync>>> = Mutex::new(None);

pub fn generation() -> u64 {
    GEN.load(Ordering::SeqCst)
}

pub fn pulled_at() -> Option<u64> {
    Some(PULLED.load(Ordering::SeqCst)).filter(|t| *t > 0)
}

pub fn bump() {
    GEN.fetch_add(1, Ordering::SeqCst);
    if let Some(w) = WAKE.lock().ok().and_then(|g| g.clone()) {
        w();
    }
}

pub fn wake_by(f: Arc<dyn Fn() + Send + Sync>) {
    if let Ok(mut g) = WAKE.lock() {
        *g = Some(f);
    }
}

pub struct Listener {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Listener {
    pub fn start(session: eravon_vault::session::Session, data: String, clock: Arc<dyn Fn() -> u64 + Send + Sync>) -> Option<Listener> {
        let stop = Arc::new(AtomicBool::new(false));
        let halt = stop.clone();
        let handle = crate::task::start_named("post", move || {
            let mut s = session;
            while !halt.load(Ordering::SeqCst) {
                let now = clock();
                let before = super::ops::outbox_marks(&s, &data);
                match super::ops::pull_all(&s, &data, now) {
                    Ok(p) => {
                        PULLED.store(now, Ordering::SeqCst);
                        if p.kept > 0 || super::ops::outbox_marks(&s, &data) != before {
                            bump();
                        }
                        if p.closing {
                            break;
                        }
                    }
                    Err(_) => bump(),
                }
                let mut waited = Duration::ZERO;
                while waited < EVERY && !halt.load(Ordering::SeqCst) {
                    std::thread::sleep(eravon_net::SLICE);
                    waited += eravon_net::SLICE;
                }
            }
            s.lock();
        })
        .ok()?;
        Some(Listener { stop, handle: Some(handle) })
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        eravon_casepost::halt::set(true);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
        eravon_casepost::halt::set(false);
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn leaves_the_home(a: &crate::action::Action) -> bool {
    use crate::action::Action;
    matches!(a, Action::Lock | Action::RestoreBackup { .. } | Action::OpenHome { .. } | Action::ChangeHome { .. } | Action::Quit)
}

#[cfg(test)]
mod leave_tests {
    use super::leaves_the_home;
    use crate::action::Action;

    #[test]
    fn every_way_out_of_the_home_stops_the_receive_loop_first() {
        let out = [Action::Lock, Action::Quit, Action::OpenHome { root: String::new() }, Action::ChangeHome { root: String::new() }];
        assert!(out.iter().all(leaves_the_home), "victim: a member whose letter is half written when the home under it changes");
        assert!(!leaves_the_home(&Action::SetLogAsks { n: 1 }));
    }
}
