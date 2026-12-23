use std::sync::Mutex;

use eravon::json::{canon_bytes, parse, Value};
use eravon_casepost::host::{Shelf, Store};

use super::page::Outgoing;

const RECORD: &str = eravon_dispute::host::WORDS_GOING;
const PART: &str = "words";

static GOING: Mutex<Vec<(String, Outgoing)>> = Mutex::new(Vec::new());

pub struct Going(String, Outgoing);

impl Going {
    pub fn on(me: &str, o: &Outgoing) -> Going {
        GOING.lock().unwrap_or_else(|e| e.into_inner()).push((me.to_string(), o.clone()));
        Going(me.to_string(), o.clone())
    }
}

impl Drop for Going {
    fn drop(&mut self) {
        let mut all = GOING.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = all.iter().position(|(m, o)| *m == self.0 && *o == self.1) {
            all.remove(i);
        }
    }
}

fn home(data: &str, now: u64) -> super::ops::Home<'_> {
    super::ops::Home { now, ..super::ops::Home::of(data) }
}

fn all(h: &super::ops::Home<'_>, me: &str) -> Result<Vec<Outgoing>, String> {
    let Some(b) = h.part(me, Shelf::Post, RECORD, PART).map_err(super::ops::said)? else { return Ok(Vec::new()) };
    let row = |v: &Value| {
        let s = |k: &str| v.member(k).and_then(Value::as_str).map(str::to_string);
        Some(Outgoing { instance: s("instance")?, line: s("line")?, text: s("text")? })
    };
    Ok(parse(&b).ok().and_then(|v| v.as_arr().map(|a| a.iter().filter_map(row).collect())).unwrap_or_default())
}

fn change(data: &str, me: &str, now: u64, f: impl FnOnce(&mut Vec<Outgoing>)) -> Result<(), String> {
    let _g = eravon_casepost::post::guard();
    let h = home(data, now);
    let was = all(&h, me)?;
    let mut words = was.clone();
    f(&mut words);
    if words == was {
        return Ok(());
    }
    if words.is_empty() {
        return h.delete(me, Shelf::Post, RECORD).map_err(super::ops::said);
    }
    let s = |v: &str| Value::Str(v.to_string());
    let rows = words.iter().map(|o| Value::Obj(vec![("instance".into(), s(&o.instance)), ("line".into(), s(&o.line)), ("text".into(), s(&o.text))])).collect();
    h.put(me, Shelf::Post, RECORD, &[], &[(PART.to_string(), canon_bytes(&Value::Arr(rows)))]).map_err(super::ops::said)
}

pub fn hold(data: &str, me: &str, now: u64, o: &Outgoing) -> Result<(), String> {
    if o.text.trim().is_empty() {
        return Ok(());
    }
    change(data, me, now, |all| all.push(o.clone()))
}

pub fn let_go(data: &str, me: &str, now: u64, o: &Outgoing) -> Result<(), String> {
    if o.text.trim().is_empty() {
        return Ok(());
    }
    change(data, me, now, |all| {
        if let Some(i) = all.iter().position(|x| x == o) {
            all.remove(i);
        }
    })
}

pub fn taken(data: &str, me: &str, now: u64, instance: &str, still: &[Outgoing]) -> Result<(), String> {
    change(data, me, now, |all| {
        all.retain(|x| !x.instance.eq_ignore_ascii_case(instance) || still.contains(x) || going(me, x));
    })
}

fn going(me: &str, o: &Outgoing) -> bool {
    GOING.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(m, x)| m == me && x == o)
}

pub fn on_disk(data: &str, me: &str) -> Vec<Outgoing> {
    all(&home(data, 0), me).unwrap_or_default()
}

pub fn left(data: &str, me: &str, instance: &str) -> Vec<Outgoing> {
    on_disk(data, me).into_iter().filter(|o| o.instance.eq_ignore_ascii_case(instance) && !going(me, o)).collect()
}
