#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eravon_literals::json::{read, In};
use eravon_mobile::{Engine, Listener};

pub const PIN: &str = "48261537";
pub const WRONG: &str = "11112222";
pub const WORDS: &str = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

#[derive(Default)]
pub struct Heard {
    pub turned: Mutex<Vec<String>>,
    pub opened: Mutex<Vec<String>>,
    pub installed: Mutex<Vec<String>>,
    pub woke: Mutex<usize>,
}

impl Listener for Heard {
    fn wake(&self) {
        *self.woke.lock().unwrap() += 1;
    }
    fn turned(&self, events: String) {
        self.turned.lock().unwrap().push(events);
    }
    fn notify(&self, _id: String, _title: String, _body: String) -> Option<String> {
        None
    }
    fn open_external(&self, url: String) -> Option<String> {
        self.opened.lock().unwrap().push(url);
        None
    }
    fn install_package(&self, path: String) -> Option<String> {
        self.installed.lock().unwrap().push(path);
        None
    }
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn root(tag: &str) -> PathBuf {
    let r = std::env::temp_dir().join(format!("em-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&r);
    std::fs::create_dir_all(r.join("home")).expect("home");
    std::fs::create_dir_all(r.join("data")).expect("data");
    std::fs::create_dir_all(r.join("out")).expect("out");
    r
}

pub fn start(r: &std::path::Path, heard: &Arc<Heard>) -> Arc<Engine> {
    let listener: Arc<dyn Listener> = heard.clone();
    Engine::start_at(r.join("home").display().to_string(), Some(r.join("data").display().to_string()), r.join("out").display().to_string(), Some("zh".to_string()), None, now_ms(), listener).expect("the engine starts")
}

pub fn settle(e: &Engine) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        let wake = e.turn(now_ms()).expect("turn");
        let busy = wake.is_some_and(|w| w <= 100);
        let flying = !matches!(get(&snap(e, "shell"), "flying"), Some(In::Arr(a)) if a.is_empty());
        if (!busy && !flying) || std::time::Instant::now() >= until {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

pub fn snap(e: &Engine, page: &str) -> In {
    read(e.snapshot(page.to_string()).expect("snapshot").as_bytes()).expect("snapshot is JSON")
}

pub fn get<'a>(v: &'a In, key: &str) -> Option<&'a In> {
    v.get(key)
}

pub fn text<'a>(v: &'a In, key: &str) -> &'a str {
    v.get(key).and_then(In::as_str).unwrap_or_default()
}

pub fn family(e: &Engine, json: &str) -> In {
    let out = e.family(json.to_string()).expect("family");
    read(out.as_bytes()).expect("family answer is JSON")
}

pub fn act(e: &Engine, step: &str, args: &str) -> In {
    let out = e.act(step.to_string(), args.to_string()).expect("act");
    read(out.as_bytes()).expect("act answer is JSON")
}

pub fn ok(v: &In) -> bool {
    matches!(v.get("ok"), Some(In::Bool(true)))
}

pub fn set_up(e: &Engine) {
    assert!(ok(&family(e, &format!(r#"{{"do":"SetPin","pin":"{PIN}","again":"{PIN}"}}"#))));
    settle(e);
    assert_eq!(text(&snap(e, "vault"), "vault"), "open");
    assert!(ok(&family(e, &format!(r#"{{"do":"ImportIdentity","words":"{WORDS}","label":"t"}}"#))));
    settle(e);
    assert!(matches!(snap(e, "vault").get("identities"), Some(In::Arr(a)) if a.len() == 1), "one identity after the import");
}
