use std::sync::atomic::{AtomicBool, Ordering};

static HALT: AtomicBool = AtomicBool::new(false);

pub fn set(on: bool) {
    HALT.store(on, Ordering::SeqCst);
}

pub fn flag() -> &'static AtomicBool {
    &HALT
}

pub fn on() -> bool {
    HALT.load(Ordering::SeqCst)
}
