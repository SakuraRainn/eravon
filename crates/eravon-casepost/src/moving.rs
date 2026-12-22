use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    pub done: u64,
    pub total: Option<u64>,
}

impl Moved {
    pub fn percent(&self) -> Option<u8> {
        let total = self.total.filter(|t| *t > 0 && self.done < *t)?;
        Some(u8::try_from(self.done.saturating_mul(100) / total).unwrap_or(99))
    }
}

static MOVING: Mutex<BTreeMap<String, Moved>> = Mutex::new(BTreeMap::new());

thread_local! {
    static UNDER: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

pub struct Under {
    key: String,
}

impl Drop for Under {
    fn drop(&mut self) {
        UNDER.with(|u| *u.borrow_mut() = None);
        MOVING.lock().unwrap_or_else(|e| e.into_inner()).remove(&self.key);
    }
}

pub fn under(key: String) -> Under {
    UNDER.with(|u| *u.borrow_mut() = Some(key.clone()));
    Under { key }
}

pub fn report(done: u64, total: Option<u64>) {
    let Some(key) = UNDER.with(|u| u.borrow().clone()) else { return };
    MOVING.lock().unwrap_or_else(|e| e.into_inner()).insert(key, Moved { done, total });
}

pub fn all() -> Vec<(String, Moved)> {
    MOVING.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(k, v)| (k.clone(), *v)).collect()
}

pub fn of(key: &str) -> Option<Moved> {
    MOVING.lock().unwrap_or_else(|e| e.into_inner()).get(key).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_move_is_seen_only_while_it_runs_and_its_percent_is_of_the_bytes_reported() {
        let key = "outgoing-1".to_string();
        {
            let _u = under(key.clone());
            report(0, Some(400));
            assert_eq!(of(&key).and_then(|m| m.percent()), Some(0));
            report(100, Some(400));
            assert_eq!(of(&key).and_then(|m| m.percent()), Some(25));
            report(399, Some(400));
            assert_eq!(of(&key).and_then(|m| m.percent()), Some(99));
            report(400, Some(400));
            assert_eq!(of(&key).and_then(|m| m.percent()), None, "every byte is out but the server has not answered: no share, the arc turns");
            report(10, None);
            assert_eq!(of(&key).and_then(|m| m.percent()), None, "no length known: no percent");
        }
        assert_eq!(of(&key), None, "gone once the move ends");
        report(5, Some(10));
        assert_eq!(of(&key), None, "a report outside a move goes nowhere");
    }
}
