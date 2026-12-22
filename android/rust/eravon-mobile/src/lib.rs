uniffi::setup_scaffolding!();

use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

use app::house::handset::{self, Hand, Start};
use app::house::i18n::Lang;
use eravon_literals::json::{read, write, In, Out};

fn shell_can_cross_threads<T: Send>() {}

const _: fn() = shell_can_cross_threads::<app::shell::Shell>;

const _: fn() = shell_can_cross_threads::<Hand>;

#[derive(Debug, uniffi::Error)]
pub enum MobileError {
    Refused { said: String },
}

impl std::fmt::Display for MobileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MobileError::Refused { said } => f.write_str(said),
        }
    }
}

impl std::error::Error for MobileError {}

fn refused(said: impl Into<String>) -> MobileError {
    MobileError::Refused { said: said.into() }
}

#[uniffi::export(with_foreign)]
pub trait Listener: Send + Sync {
    fn wake(&self);
    fn turned(&self, events: String);
    fn notify(&self, id: String, title: String, body: String) -> Option<String>;
    fn open_external(&self, url: String) -> Option<String>;
    fn install_package(&self, path: String) -> Option<String>;
}

#[derive(uniffi::Record)]
pub struct ZoneYear {
    pub from: i64,
    pub rule: String,
}

type Job = Box<dyn FnOnce(&mut Hand) + Send>;

#[derive(uniffi::Object)]
pub struct Engine {
    jobs: Mutex<Sender<Job>>,
    listener: Arc<dyn Listener>,
    life: Arc<Mutex<Life>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Life {
    Running,
    Closed,
    Died(String),
}

static STARTED: Mutex<Option<Arc<Engine>>> = Mutex::new(None);

fn died_said(why: &str) -> String {
    format!("the engine thread stopped: {why}")
}

fn panic_text(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned()).unwrap_or_else(|| "panic".to_string())
}

fn lang_of(lang: &str) -> Result<Lang, MobileError> {
    app::house::i18n::lang_of(lang).ok_or_else(|| refused(format!("lang is zh or en, not {lang}")))
}

fn text(v: &Out) -> String {
    String::from_utf8_lossy(&write(v)).into_owned()
}

fn json(s: &str) -> Result<In, MobileError> {
    read(s.as_bytes()).map_err(|e| refused(format!("not JSON: {e}")))
}

fn host_ports(outbox: &str, listener: &Arc<dyn Listener>) -> Result<(), MobileError> {
    let installs = listener.clone();
    app::update_phone::set_installer(move |path| match installs.install_package(path.to_string()) {
        None => Ok(()),
        Some(e) => Err(e),
    });
    let said = listener.clone();
    app::notifier::set_host_notifier(move |id, title, body| match said.notify(id.to_string(), title.to_string(), body.to_string()) {
        None => Ok(()),
        Some(e) => Err(e),
    });
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let opens = listener.clone();
        app::house::platform::set_opener(move |u| match opens.open_external(u.to_string()) {
            None => Ok(()),
            Some(e) => Err(e),
        });
        app::house::platform::set_outbox(outbox).map_err(refused)?;
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let _ = outbox;
    Ok(())
}

#[uniffi::export]
impl Engine {
    #[uniffi::constructor]
    pub fn start(home: String, outbox: String, lang: Option<String>, url: Option<String>, now_ms: u64, listener: Arc<dyn Listener>) -> Result<Arc<Engine>, MobileError> {
        let mut held = STARTED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(e) = held.as_ref() {
            match e.life() {
                Life::Running => {
                    if let Some(u) = url {
                        app::house::openurl::push(u);
                    }
                    return Ok(e.clone());
                }
                Life::Died(why) => return Err(refused(died_said(&why))),
                Life::Closed => {}
            }
        }
        let e = Engine::start_at(home, None, outbox, lang, url, now_ms, listener)?;
        *held = Some(e.clone());
        Ok(e)
    }

    pub fn running(&self) -> Result<(), MobileError> {
        match self.life() {
            Life::Running => Ok(()),
            Life::Closed => Err(refused("the engine is closed")),
            Life::Died(why) => Err(refused(died_said(&why))),
        }
    }

    pub fn turn(&self, now_ms: u64) -> Result<Option<u64>, MobileError> {
        let listener = self.listener.clone();
        self.call(move |h| {
            let t = h.turn(now_ms);
            if t.changed || !t.notices.is_empty() || t.pin.is_some() || !t.applied.is_empty() {
                listener.turned(text(&t.out()));
            }
            t.wake_ms
        })
    }

    pub fn touch(&self, now_ms: u64) -> Result<bool, MobileError> {
        self.call(move |h| h.touch(now_ms))
    }

    pub fn act(&self, step: String, args: String) -> Result<String, MobileError> {
        let args = if args.trim().is_empty() { In::Obj(Vec::new()) } else { json(&args)? };
        self.call(move |h| h.act_taken(&step, &args).map(|o| text(&o)))?.map_err(refused)
    }

    pub fn family(&self, action: String) -> Result<String, MobileError> {
        let st = json(&action)?;
        self.call(move |h| text(&h.family_out(&st)))
    }

    pub fn snapshot(&self, page: String) -> Result<String, MobileError> {
        self.call(move |h| h.snapshot(&page).map(|o| text(&o)))?.map_err(refused)
    }

    pub fn watch(&self, path: String, key: Option<Vec<u8>>) -> Result<(), MobileError> {
        self.call(move |h| h.watch(&path, key.as_deref()))?.map_err(refused)
    }

    pub fn check_pin(&self, pin: String) -> Result<(), MobileError> {
        self.call(move |h| h.check_pin(app::secret::Secret::of(&pin)))?.map_err(refused)
    }

    pub fn bo_hit(&self, tag: String, input: String, note: String, kit: Option<String>, first: String) -> Result<String, MobileError> {
        self.call(move |h| text(&eravon_literals::json::Out::O(match h.bo_hit(&tag, &input, &note, kit.as_deref(), &first) {
            Ok(s) => vec![("ok", eravon_literals::json::Out::B(true)), ("said", eravon_literals::json::Out::S(s))],
            Err(e) => vec![("ok", eravon_literals::json::Out::B(false)), ("said", eravon_literals::json::Out::S(e))],
        })))
    }

    pub fn payout_typed(&self, typed: String) -> Result<(), MobileError> {
        self.call(move |h| h.pl_payout_typed(&typed))
    }

    pub fn open_wallet(&self, uri: String) -> Result<(), MobileError> {
        self.call(move |h| h.open_wallet(&uri))
    }

    pub fn gate_card(&self, recover: bool, reseal: bool) -> Result<String, MobileError> {
        self.call(move |h| h.gate_card(recover, reseal).to_string())
    }

    pub fn aside_plan(&self) -> Result<String, MobileError> {
        self.call(|h| text(&h.aside_plan()))
    }

    pub fn wizard(&self, at: Option<String>) -> Result<(), MobileError> {
        self.call(move |h| h.wizard_up(at.as_deref()))?.map_err(refused)
    }

    pub fn wiz_chain_landed(&self, cells: Vec<String>) -> Result<bool, MobileError> {
        self.call(move |h| h.wiz_chain_landed(&cells))
    }

    pub fn backup_waiting(&self) -> Result<Option<String>, MobileError> {
        self.call(|h| h.backup_waiting().map(str::to_string))
    }

    pub fn backup_stored(&self, stored: bool) -> Result<(), MobileError> {
        self.call(move |h| h.backup_stored(stored))?.map_err(refused)
    }

    pub fn key_waiting(&self) -> Result<Option<String>, MobileError> {
        self.call(|h| h.key_waiting().map(str::to_string))
    }

    pub fn key_stored(&self, stored: bool) -> Result<(), MobileError> {
        self.call(move |h| h.key_stored(stored))?.map_err(refused)
    }

    pub fn close_card(&self) -> Result<(), MobileError> {
        self.call(|h| h.close_card())
    }

    pub fn push_url(&self, url: String) {
        app::house::openurl::push(url);
    }

    pub fn word(&self, lang: String, key: String) -> Result<String, MobileError> {
        let lang = lang_of(&lang)?;
        self.call(move |h| h.word(lang, &key).0)
    }

    pub fn word_misses(&self) -> Result<Vec<String>, MobileError> {
        self.call(|h| h.misses().to_vec())
    }

    pub fn shown_words(&self) -> Result<Vec<String>, MobileError> {
        self.call(|h| h.shown_words())
    }

    pub fn quit(&self) -> Result<bool, MobileError> {
        let life = self.life.clone();
        self.call(move |h| {
            let closed = h.close();
            if closed {
                *life.lock().unwrap_or_else(|e| e.into_inner()) = Life::Closed;
            }
            closed
        })
    }
}

impl Engine {
    pub fn start_at(home: String, data: Option<String>, outbox: String, lang: Option<String>, url: Option<String>, now_ms: u64, listener: Arc<dyn Listener>) -> Result<Arc<Engine>, MobileError> {
        let lang = lang.as_deref().map(lang_of).transpose()?;
        host_ports(&outbox, &listener)?;
        let woken = listener.clone();
        let wake: handset::Wake = Arc::new(move || woken.wake());
        let opens = listener.clone();
        let open: handset::Open = Arc::new(move |u: &str| match opens.open_external(u.to_string()) {
            None => Ok(()),
            Some(e) => Err(e),
        });
        let (jobs, inbox) = channel::<Job>();
        let (booted, boot) = channel::<Result<(), String>>();
        let start = Start { home, data, lang, url, now_ms, open };
        let life = Arc::new(Mutex::new(Life::Running));
        let ends = life.clone();
        std::thread::Builder::new()
            .name(format!("{}engine", eravon_os::THREAD_HEAD))
            .spawn(move || {
                let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut hand = match handset::boot(&start, wake) {
                        Ok(h) => {
                            let _ = booted.send(Ok(()));
                            h
                        }
                        Err(e) => {
                            let _ = booted.send(Err(e));
                            return;
                        }
                    };
                    while let Ok(job) = inbox.recv() {
                        job(&mut hand);
                        if *ends.lock().unwrap_or_else(|e| e.into_inner()) == Life::Closed {
                            return;
                        }
                    }
                }));
                if let Err(p) = ran {
                    *ends.lock().unwrap_or_else(|e| e.into_inner()) = Life::Died(panic_text(&*p));
                }
            })
            .map_err(|e| refused(e.to_string()))?;
        boot.recv().map_err(|e| refused(e.to_string()))?.map_err(refused)?;
        Ok(Arc::new(Engine { jobs: Mutex::new(jobs), listener, life }))
    }

    fn life(&self) -> Life {
        self.life.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn call<T: Send + 'static>(&self, f: impl FnOnce(&mut Hand) -> T + Send + 'static) -> Result<T, MobileError> {
        let stopped = || match self.life() {
            Life::Died(why) => refused(died_said(&why)),
            _ => refused("the engine has stopped"),
        };
        let (tx, rx) = channel();
        let job: Job = Box::new(move |h| {
            let _ = tx.send(f(h));
        });
        self.jobs.lock().unwrap_or_else(|e| e.into_inner()).send(job).map_err(|_| stopped())?;
        rx.recv().map_err(|_| stopped())
    }
}

#[derive(uniffi::Record)]
pub struct WatchNote {
    pub id: String,
    pub title: String,
    pub body: String,
}

#[derive(uniffi::Record)]
pub struct WatchRound {
    pub notes: Vec<WatchNote>,
    pub said: Option<String>,
}

#[uniffi::export]
pub fn watch_round(path: String, key: Vec<u8>, now_ms: u64) -> Result<WatchRound, MobileError> {
    let key = <[u8; 32]>::try_from(key.as_slice()).map_err(|_| refused(format!("the watch key is 32 bytes, not {}", key.len())))?;
    let path = std::path::Path::new(&path);
    let list = app::house::lookout::read(path, &key).map_err(refused)?;
    let (told, next, said) = app::house::lookout::round(&list, now_ms / 1000);
    app::house::lookout::write(path, &key, &next).map_err(refused)?;
    Ok(WatchRound { notes: told.into_iter().map(|n| WatchNote { id: n.id, title: n.title, body: n.body }).collect(), said: (!said.is_empty()).then(|| said.join("; ")) })
}

#[uniffi::export]
pub fn watch_posted(path: String, key: Vec<u8>, ids: Vec<String>) -> Result<(), MobileError> {
    let key = <[u8; 32]>::try_from(key.as_slice()).map_err(|_| refused(format!("the watch key is 32 bytes, not {}", key.len())))?;
    let path = std::path::Path::new(&path);
    let list = app::house::lookout::read(path, &key).map_err(refused)?;
    app::house::lookout::write(path, &key, &app::house::lookout::posted(&list, &ids)).map_err(refused)
}

#[uniffi::export]
pub fn version() -> String {
    app::about::version().to_string()
}

#[uniffi::export]
pub fn third_party() -> String {
    NOTICES.to_string()
}

const NOTICES: &str = include_str!(concat!(env!("OUT_DIR"), "/third-party-notices.txt"));

#[uniffi::export]
pub fn order_link_tab(text: String) -> Option<String> {
    app::house::link::order_tab(text.trim())
}

#[uniffi::export]
pub fn is_pay_link(text: String) -> bool {
    app::house::link::route(&app::house::link::dispatch(text.trim())) == app::house::link::Route::Pay
}

#[uniffi::export]
pub fn web_link(text: String) -> String {
    app::house::web::kind(&text).to_string()
}

#[uniffi::export]
pub fn word_keys() -> Vec<String> {
    handset::words::names()
}

#[uniffi::export]
pub fn word(lang: String, key: String) -> Result<String, MobileError> {
    Ok(handset::words::word(lang_of(&lang)?, &key).0)
}

#[uniffi::export]
pub fn word_named(lang: String, name: String) -> Result<String, MobileError> {
    Ok(handset::words::named(lang_of(&lang)?, &name))
}

#[uniffi::export]
pub fn day_range(lang: String, from: String, to: String) -> Result<String, MobileError> {
    Ok(app::house::shown::figure::range_said(lang_of(&lang)?, &from, &to))
}

#[uniffi::export]
pub fn size_said(lang: String, bytes: u64) -> Result<String, MobileError> {
    Ok(app::house::shown::figure::size_said(lang_of(&lang)?, bytes))
}

#[uniffi::export]
pub fn qr_modules(text: String) -> Vec<Vec<bool>> {
    handset::words::qr_modules(&text)
}

#[uniffi::export]
pub fn pin_trouble(pin: String) -> Option<String> {
    handset::pin_trouble(&pin).map(str::to_string)
}

#[derive(uniffi::Record)]
pub struct ChainCells {
    pub blank: Vec<String>,
    pub name: u32,
    pub chain: u32,
    pub from: u32,
    pub nodes: u32,
    pub indexes: u32,
    pub token: u32,
}

#[uniffi::export]
pub fn chain_cells() -> ChainCells {
    use app::house::handset::cells;
    ChainCells { blank: cells::blank(), name: cells::NAME as u32, chain: cells::CHAIN as u32, from: cells::FROM as u32, nodes: cells::NODES as u32, indexes: cells::INDEXES as u32, token: cells::TOKEN as u32 }
}

#[uniffi::export]
pub fn chain_typed(cells: Vec<String>, at: u32, value: String) -> Vec<String> {
    handset::chain_typed(cells, at as usize, value)
}

#[uniffi::export]
pub fn strangers(cells: Vec<String>) -> Vec<bool> {
    handset::strangers(&cells)
}

#[uniffi::export]
pub fn pages() -> Vec<String> {
    handset::PAGES.iter().map(|p| p.to_string()).collect()
}

#[uniffi::export]
pub fn set_zone_file(tzif: Vec<u8>) -> Result<(), MobileError> {
    eravon_os::set_zone_rules(eravon_os::Zone::File(tzif)).map_err(refused)
}

#[uniffi::export]
pub fn set_zone_rule(rule: String) -> Result<(), MobileError> {
    eravon_os::set_zone_rules(eravon_os::Zone::Rule(rule)).map_err(refused)
}

#[uniffi::export]
pub fn set_zone_years(years: Vec<ZoneYear>) -> Result<(), MobileError> {
    eravon_os::set_zone_rules(eravon_os::Zone::ByYear(years.into_iter().map(|y| (y.from, y.rule)).collect())).map_err(refused)
}

#[uniffi::export]
pub fn set_proxy(host: String, port: u16, exceptions: Vec<String>, pac_url: Option<String>) {
    let place = (!host.is_empty() && port > 0).then(|| eravon_os::ProxyPlace { scheme: "http".to_string(), host, port, user: None, pass: None });
    eravon_os::set_system_proxies(eravon_os::Proxies { https: place.clone(), http: place, socks: None, exceptions, pac_url: pac_url.filter(|u| !u.is_empty()) });
}

#[cfg(test)]
mod tests {
    struct Deaf;

    impl super::Listener for Deaf {
        fn wake(&self) {}
        fn turned(&self, _events: String) {}
        fn notify(&self, _id: String, _title: String, _body: String) -> Option<String> {
            None
        }
        fn open_external(&self, _url: String) -> Option<String> {
            None
        }
        fn install_package(&self, _path: String) -> Option<String> {
            None
        }
    }

    #[test]
    fn starting_again_answers_the_running_engine_and_a_dead_engine_thread_is_said() {
        let r = std::env::temp_dir().join(format!("em-start-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(r.join("home")).expect("home");
        std::fs::create_dir_all(r.join("out")).expect("out");
        let (home, out) = (r.join("home").display().to_string(), r.join("out").display().to_string());
        let start = || super::Engine::start(home.clone(), out.clone(), Some("zh".into()), None, 1_700_000_000_000, std::sync::Arc::new(Deaf));
        let first = start().expect("starts");
        let again = start().expect("starts again");
        assert!(std::sync::Arc::ptr_eq(&first, &again), "one engine per process: the second start answers the first");
        assert!(first.running().is_ok());
        let _ = first.call(|_| -> () { panic!("boom in a job") });
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while first.running().is_ok() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let said = first.running().expect_err("the engine thread is gone").to_string();
        assert!(said.contains("stopped") && said.contains("boom in a job"), "{said}");
        let said = first.turn(1_700_000_000_000).expect_err("calls after the death are refused").to_string();
        assert!(said.contains("boom in a job"), "{said}");
        let said = start().err().expect("a dead engine is not restarted behind the host's back").to_string();
        assert!(said.contains("boom in a job"), "{said}");
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn the_word_table_is_the_whole_key_list_by_variant_name() {
        let keys = super::word_keys();
        assert_eq!(keys.len(), app::lang::Key::ALL.len());
        assert_eq!(keys.iter().collect::<std::collections::BTreeSet<_>>().len(), keys.len(), "one name per key");
        for k in &keys {
            assert_ne!(super::word("zh".into(), k.clone()).expect("zh"), format!("⟦{k}⟧"));
            assert_ne!(super::word("en".into(), k.clone()).expect("en"), format!("⟦{k}⟧"));
        }
        assert_eq!(super::word("en".into(), "NoSuchWord".into()).expect("en"), "⟦NoSuchWord⟧", "a word not in the table comes back in the placeholder form");
        assert!(super::word("fr".into(), "PinLockedTitle".into()).is_err());
    }
}
