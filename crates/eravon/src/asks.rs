use crate::json::Value;

pub const VAR: &str = "ERAVON_ASKS_OUT";

pub const CAP_BYTES: u64 = 8 << 20;

struct Out {
    at: std::path::PathBuf,
    turn: std::sync::Mutex<()>,
    said: std::sync::atomic::AtomicBool,
}

fn out() -> Option<&'static Out> {
    static OUT: std::sync::OnceLock<Option<Out>> = std::sync::OnceLock::new();
    OUT.get_or_init(|| {
        std::env::var_os(VAR).filter(|v| !v.is_empty()).map(|v| Out { at: std::path::PathBuf::from(v), turn: std::sync::Mutex::new(()), said: std::sync::atomic::AtomicBool::new(false) })
    })
    .as_ref()
}

pub fn on() -> bool {
    out().is_some()
}

pub fn node_digest(place: &str) -> String {
    crate::hexfmt::encode(&crate::cryptox::sha256(place.as_bytes())).trim_start_matches("0x").to_ascii_lowercase()
}

pub fn ms_of(d: std::time::Duration) -> Value {
    Value::Int(u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

pub fn row(at: std::time::SystemTime, place: &str, lane: &str, method: &str, took: std::time::Duration, ended: &str) -> Vec<(String, Value)> {
    vec![
        ("at".into(), ms_of(at.duration_since(std::time::UNIX_EPOCH).unwrap_or_default())),
        ("ended".into(), Value::Str(ended.to_string())),
        ("lane".into(), Value::Str(lane.to_string())),
        ("method".into(), Value::Str(method.to_string())),
        ("ms".into(), ms_of(took)),
        ("node".into(), Value::Str(node_digest(place))),
        ("pid".into(), Value::Int(u64::from(std::process::id()))),
    ]
}

pub fn put(fields: Vec<(String, Value)>) {
    let Some(o) = out() else { return };
    let mut line = crate::json::canon_bytes(&Value::Obj(fields));
    line.push(b'\n');
    let _one = o.turn.lock().unwrap_or_else(|e| e.into_inner());
    if let Err(why) = append(&o.at, &line) {
        if !o.said.swap(true, std::sync::atomic::Ordering::SeqCst) {
            eprintln!("{VAR} {}: {why}", o.at.display());
        }
    }
}

pub fn before(at: &std::path::Path) -> std::path::PathBuf {
    let mut p = at.as_os_str().to_os_string();
    p.push(".1");
    std::path::PathBuf::from(p)
}

fn append(at: &std::path::Path, line: &[u8]) -> Result<(), String> {
    use std::io::Write;
    if std::fs::metadata(at).is_ok_and(|m| m.is_file() && m.len() + line.len() as u64 > CAP_BYTES) {
        std::fs::rename(at, before(at)).map_err(|e| e.to_string())?;
    }
    let mut o = std::fs::OpenOptions::new();
    o.append(true).create(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let mut f = o.open(at).map_err(|e| e.to_string())?;
    f.write_all(line).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_node_is_named_by_the_sha256_of_where_it_is() {
        assert_eq!(super::node_digest("http://127.0.0.1:9/"), "0aaac99222ebe069f2a940756a599dbc7652852f30a62e8ab0818d71efee0000", "victim: a campaign matching this product's lines with the two other products' by node");
    }

    #[test]
    fn a_full_file_steps_aside_and_the_newest_lines_are_kept() {
        let at = std::env::temp_dir().join(format!("eravon-asks-cap-{}", std::process::id()));
        let full = usize::try_from(super::CAP_BYTES).unwrap_or(0);
        for round in [b'x', b'y'] {
            std::fs::write(&at, vec![round; full - 3]).expect("a nearly full file");
            super::append(&at, b"12").expect("it still fits");
            super::append(&at, b"last\n").expect("victim: one tracing why a chain was not read, whose lines stop hours before it happened");
            assert_eq!(std::fs::read(&at).expect("the file"), b"last\n");
            let kept = std::fs::read(super::before(&at)).expect("the one before");
            assert!(kept.len() == full - 1 && kept[0] == round, "two files at most: victim: one whose disk fills from a file left on");
        }
        let _ = std::fs::remove_file(super::before(&at));
        let _ = std::fs::remove_file(&at);
    }
}
