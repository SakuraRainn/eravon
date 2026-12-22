use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const RETRY_FIRST: Duration = Duration::from_secs(1);
pub const RETRY_MOST: Duration = Duration::from_secs(60);
pub const TURN_EVERY: Duration = Duration::from_secs(60);
pub const TAKE_SLICE: Duration = Duration::from_millis(250);
pub const KEYS_EVERY: Duration = Duration::from_secs(2);

static GEN: AtomicU64 = AtomicU64::new(0);
static PULLED: AtomicU64 = AtomicU64::new(0);
static WAKE: Mutex<Option<Arc<dyn Fn() + Send + Sync>>> = Mutex::new(None);
static LIVE: Mutex<Vec<(String, &'static str, u64)>> = Mutex::new(Vec::new());

pub const LIVE_OK: &str = "ok";
pub const LIVE_OPENING: &str = "connecting";
pub const LIVE_DOWN: &str = "unreachable";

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

fn live_is(url: &str, state: &'static str, at: u64) {
    let mut g = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    g.retain(|(u, _, _)| u != url);
    g.push((url.to_string(), state, at));
}

pub fn live_of(url: &str) -> Option<(&'static str, u64)> {
    let n = eravon_casepost::file::relay_url(url).ok()?;
    LIVE.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(u, _, _)| *u == n).map(|(_, s, at)| (*s, *at))
}

fn live_clear() {
    LIVE.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

pub fn poke() {
    super::facts::bump();
}

struct Ctx {
    session: eravon_vault::session::Session,
    data: String,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    halt: Arc<AtomicBool>,
}

impl Ctx {
    fn home(&self) -> super::ops::Home<'_> {
        super::ops::laid(Some(&self.session), &self.data, (self.clock)(), false)
    }

    fn halted(&self) -> bool {
        self.halt.load(Ordering::SeqCst) || eravon_casepost::halt::on()
    }

    fn rest(&self, d: Duration) {
        let mut waited = Duration::ZERO;
        while waited < d && !self.halted() {
            std::thread::sleep(eravon_net::SLICE);
            waited += eravon_net::SLICE;
        }
    }
}


fn station(c: Arc<Ctx>, url: String) {
    use eravon_casepost::host::Host as _;
    let mut retry = RETRY_FIRST;
    while !c.halted() {
        live_is(&url, LIVE_OPENING, (c.clock)());
        let h = c.home();
        let owners = h.locals();
        let comms = keys_here(&h);
        if comms.is_empty() {
            c.rest(retry);
            continue;
        }
        let since = owners.iter().map(|(o, _)| eravon_casepost::post::mine_of(&h, o).mark_of(&url)).min().unwrap_or(0);
        let filter = eravon_casepost::post::live_filter(&comms, since);
        let mut live = match eravon_casepost::relay::Live::open(&url, filter, comms.clone(), (c.clock)()) {
            Ok(l) => l,
            Err(_) => {
                live_is(&url, LIVE_DOWN, (c.clock)());
                c.rest(retry);
                retry = (retry * 2).min(RETRY_MOST);
                continue;
            }
        };
        retry = RETRY_FIRST;
        let mut checked = std::time::Instant::now();
        let mut moved = false;
        loop {
            if c.halted() {
                live.close();
                return;
            }
            if checked.elapsed() >= KEYS_EVERY {
                checked = std::time::Instant::now();
                if keys_moved(&comms, &keys_here(&c.home())) {
                    live.close();
                    moved = true;
                    break;
                }
            }
            match live.take(TAKE_SLICE) {
                Ok(heard) => {
                    let mut wraps = Vec::new();
                    for x in heard {
                        match x {
                            eravon_casepost::relay::Heard::Wrap(e) => wraps.push(e),
                            eravon_casepost::relay::Heard::CaughtUp => {
                                eravon_casepost::post::caught_up(&c.home(), &url);
                                live_is(&url, LIVE_OK, (c.clock)());
                                PULLED.store((c.clock)(), Ordering::SeqCst);
                            }
                        }
                    }
                    if !wraps.is_empty() {
                        let h = c.home();
                        if eravon_casepost::post::take_pushed(&h, wraps).is_ok_and(|n| n > 0) {
                            PULLED.store((c.clock)(), Ordering::SeqCst);
                            bump();
                        }
                    }
                }
                Err(_) => {
                    live_is(&url, LIVE_DOWN, (c.clock)());
                    break;
                }
            }
        }
        if !moved {
            c.rest(retry);
        }
    }
}

fn keys_here(h: &super::ops::Home) -> Vec<[u8; 32]> {
    use eravon_casepost::host::Host as _;
    let mut v: Vec<[u8; 32]> = h.locals().iter().filter_map(|(o, _)| eravon_casepost::book::Me::of(h, o).ok().map(|m| m.comm)).collect();
    v.sort();
    v.dedup();
    v
}

pub fn keys_moved(subscribed: &[[u8; 32]], now: &[[u8; 32]]) -> bool {
    let mut a = subscribed.to_vec();
    a.sort();
    a.dedup();
    let mut b = now.to_vec();
    b.sort();
    b.dedup();
    a != b
}

fn turn(c: Arc<Ctx>) {
    use eravon_casepost::host::Host as _;
    let mut seen = super::facts::turn_now().wrapping_sub(1);
    let mut round = std::time::Instant::now();
    let mut first = true;
    while !c.halted() {
        let now_turn = super::facts::turn_now();
        let due = first || round.elapsed() >= TURN_EVERY;
        if now_turn == seen && !due {
            let _ = super::facts::wait_turn(seen, Duration::from_millis(500));
            continue;
        }
        seen = now_turn;
        if due {
            round = std::time::Instant::now();
        }
        let h = c.home();
        let ob = super::ops::Evidence { data: &c.data, now: (c.clock)(), inline: false };
        let before = (super::ops::outbox_marks(&c.session, &c.data), marks_of(&h));
        if due && let Some(set) = h.set().filter(|s| s.on) {
            for (owner, _) in h.locals() {
                if first {
                    let _ = eravon_casepost::post::publish(&h, &owner, &set, true);
                } else {
                    super::ops::card_out(&h, &owner);
                }
            }
        }
        first = false;
        let kept = eravon_casepost::listen::facts_changed(&h, Some(&ob), &super::ops::Threads);
        if kept > 0 || (super::ops::outbox_marks(&c.session, &c.data), marks_of(&h)) != before {
            bump();
        }
    }
}

fn marks_of(h: &super::ops::Home<'_>) -> Vec<(String, usize)> {
    use eravon_casepost::host::Host as _;
    let mut out = Vec::new();
    for (owner, _) in h.locals() {
        for b in eravon_casepost::post::books(h, &owner).unwrap_or_default() {
            let landed = b.out.iter().flat_map(|(_, ds)| ds.iter()).filter(|d| d.state != eravon_casepost::post::SENDING).count();
            out.push((b.id.clone(), landed));
        }
    }
    out
}

pub struct Listener {
    stop: Arc<AtomicBool>,
    threads: Vec<std::thread::JoinHandle<()>>,
    reader: Option<super::facts::Reader>,
}

impl Listener {
    pub fn start(session: eravon_vault::session::Session, data: String, clock: Arc<dyn Fn() -> u64 + Send + Sync>) -> Option<Listener> {
        let stop = Arc::new(AtomicBool::new(false));
        let set = super::ops::set_of(&data)?;
        let reader = super::facts::Reader::start(clock.clone());
        let urls = eravon_casepost::book::targets(&super::ops::directory(), &set.inbox);
        let mut threads = Vec::new();
        let ctx = |s: eravon_vault::session::Session| Arc::new(Ctx { session: s, data: data.clone(), clock: clock.clone(), halt: stop.clone() });
        if set.on {
            for url in urls {
                let Ok(fork) = session.fork() else { continue };
                let c = ctx(fork);
                if let Ok(h) = crate::task::start_named("post-live", move || station(c, url)) {
                    threads.push(h);
                }
            }
        }
        let c = ctx(session);
        let t = crate::task::start_named("post-turn", move || turn(c)).ok()?;
        threads.push(t);
        Some(Listener { stop, threads, reader })
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        eravon_casepost::halt::set(true);
        poke();
        for h in self.threads.drain(..) {
            let _ = h.join();
        }
        if let Some(mut r) = self.reader.take() {
            r.stop();
        }
        eravon_casepost::halt::set(false);
        live_clear();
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

pub fn relistens_on(a: &crate::action::Action) -> bool {
    matches!(a, crate::action::Action::TakeWriter)
}

pub fn relistens_after(step: &crate::house::action::Action) -> bool {
    use crate::house::action::Action as Step;
    matches!(step, Step::SetMessages | Step::SetInboxAdd | Step::SetInboxRemove)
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

    #[test]
    fn taking_over_the_writer_listens_again_where_a_station_or_messages_change_does() {
        use crate::house::action::Action as Step;
        assert!(super::relistens_on(&Action::TakeWriter), "victim: one who takes over writing and does not see the letters that came while the home was only read");
        assert!(!super::relistens_on(&Action::Lock));
        assert!([Step::SetMessages, Step::SetInboxAdd, Step::SetInboxRemove].iter().all(super::relistens_after));
        assert!(!super::relistens_after(&Step::MsgInbox));
    }
}
