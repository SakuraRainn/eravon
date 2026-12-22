static HERE: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);

pub fn set_here(v: Option<u64>) {
    *HERE.lock().unwrap_or_else(|e| e.into_inner()) = v;
}

pub fn here() -> u64 {
    HERE.lock().unwrap_or_else(|e| e.into_inner()).unwrap_or(eravon_os::version::SMALL)
}

pub fn small(n: u64) -> bool {
    n != 0
}
