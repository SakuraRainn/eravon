use eravon_literals::json::In;
use std::path::{Path, PathBuf};

pub const FRESH_SECS: u64 = 120;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed {
    pub chain: u64,
    pub block: u64,
    pub at: u64,
    pub marks: Vec<String>,
}

pub fn file(machine: &Path) -> PathBuf {
    machine.join("read-floor.json")
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub salt: String,
    pub rows: Vec<Landed>,
}

fn kept_of(bytes: &[u8]) -> Option<Kept> {
    let doc = eravon_literals::json::read(bytes).ok()?;
    let n = |v: &In, k: &str| match v.get(k) {
        Some(In::Int(i)) => u64::try_from(*i).ok(),
        _ => None,
    };
    let row = |c: &In| {
        let In::Obj(m) = c else { return None };
        let marks = c.get("marks").and_then(In::as_arr)?.iter().map(|x| x.as_str().filter(|m| eravon_galeed::hexform::is_hex32(m)).map(str::to_string)).collect::<Option<Vec<_>>>()?;
        (m.len() == 4).then_some(Landed { chain: n(c, "chain")?, block: n(c, "block")?, at: n(c, "at")?, marks })
    };
    let salt = doc.get("salt").and_then(In::as_str).filter(|s| eravon_galeed::hexform::is_hex32(s))?.to_string();
    let rows = doc.get("chains").and_then(In::as_arr)?.iter().map(row).collect::<Option<Vec<_>>>()?;
    Some(Kept { salt, rows })
}

pub fn read(machine: &Path) -> Kept {
    let at = file(machine);
    let Ok(bytes) = eravon_store::atomic::read_file(&at.to_string_lossy()) else { return Kept::default() };
    kept_of(&bytes).unwrap_or_else(|| {
        let _ = std::fs::remove_file(&at);
        Kept::default()
    })
}

fn new_salt() -> Option<String> {
    let mut b = [0u8; 32];
    eravon_os::fill_random(&mut b).ok()?;
    Some(eravon_galeed::hash::hex_encode(&b))
}

fn write(machine: &Path, salt: &str, all: &[Landed]) {
    let int = |x: u64| In::Int(i64::try_from(x).unwrap_or(i64::MAX));
    let rows = all
        .iter()
        .map(|l| {
            In::Obj(vec![
                ("at".to_string(), int(l.at)),
                ("block".to_string(), int(l.block)),
                ("chain".to_string(), int(l.chain)),
                ("marks".to_string(), In::Arr(l.marks.iter().cloned().map(In::Str).collect())),
            ])
        })
        .collect();
    let doc = In::Obj(vec![("chains".to_string(), In::Arr(rows)), ("salt".to_string(), In::Str(salt.to_string()))]);
    let _ = eravon_store::atomic::write_atomic(&file(machine).to_string_lossy(), &eravon_literals::json::write_in(&doc));
}

pub fn landed(machine: &Path, chain: u64, block: u64, table: &eravon_chain::endpoints::Table, at: u64) {
    if table.list.is_empty() {
        return;
    }
    let kept = read(machine);
    let Some(salt) = Some(kept.salt).filter(|s| !s.is_empty()).or_else(new_salt) else { return };
    let marks: Vec<String> = table.list.iter().map(|n| eravon_chain::read::node_mark(&salt, n)).collect();
    let mut all: Vec<Landed> = kept.rows.into_iter().filter(|l| l.chain != chain && fresh(l, at)).collect();
    all.push(Landed { chain, block, at, marks });
    all.sort_by_key(|l| l.chain);
    write(machine, &salt, &all);
}

pub fn fresh(l: &Landed, now: u64) -> bool {
    now >= l.at && now - l.at <= FRESH_SECS
}

pub fn seed(machine: &Path, now: u64) {
    let kept = read(machine);
    if kept.salt.is_empty() {
        return;
    }
    eravon_chain::read::marks_salted_by(&kept.salt);
    for l in kept.rows.iter().filter(|l| fresh(l, now)) {
        for m in &l.marks {
            eravon_chain::action::landed(m, l.block);
        }
    }
}

pub fn seed_here() {
    if let Ok(m) = eravon_store::writer::machine_dir() {
        seed(&m, now());
    }
}

pub fn landed_here(chain: u64, block: u64, table: &eravon_chain::endpoints::Table) {
    if let Ok(m) = eravon_store::writer::machine_dir() {
        landed(&m, chain, block, table, now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eravon_chain::endpoints::Table;
    use eravon_chain::transport::Transport;
    use std::sync::{Arc, Mutex};

    #[derive(Clone)]
    struct Heads(Arc<Mutex<Vec<(u16, u64, u64)>>>);

    impl Transport for Heads {
        fn post(&self, url: &eravon_chain::seam::Url, body: &[u8]) -> eravon_chain::fault::R<eravon_chain::transport::Answer> {
            eravon_chain::ask::each_question(body, |b| {
                let req = eravon_literals::json::read(b).expect("a JSON question");
                let id = match req.get("id") {
                    Some(In::Int(n)) => n.to_string(),
                    _ => "1".into(),
                };
                let result = match req.get("method").and_then(In::as_str).unwrap_or_default() {
                    "eth_blockNumber" => {
                        let mut hs = self.0.lock().unwrap();
                        let h = hs.iter_mut().find(|(p, _, _)| *p == url.port).expect("a node of the test");
                        let now = h.1;
                        h.1 = (h.1 + h.2).min(u64::MAX - 1);
                        format!("\"0x{now:x}\"")
                    }
                    "eth_chainId" => "\"0x7a69\"".to_string(),
                    _ => "null".to_string(),
                };
                Ok(eravon_chain::transport::Answer { status: 200, location: None, body: format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#).into_bytes() })
            })
        }
    }

    fn table(ports: &[u16]) -> Table {
        let t = Table::new(31_337, ports.iter().map(|p| format!("http://127.0.0.1:{p}")).collect()).expect("a table");
        let _ = t.chain.set(31_337);
        t
    }

    fn machine(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("eravon-floor-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("a machine folder");
        d
    }

    fn height_in_a_new_action(m: &Path, now: u64, t: &Heads, table: &Table) -> eravon_chain::fault::R<u64> {
        let _a = eravon_chain::action::open(None);
        seed(m, now);
        eravon_chain::read::height(t, table).map(|(h, _)| h)
    }

    const AT: u64 = 1_790_000_000;

    #[test]
    fn a_read_after_this_homes_own_write_landed_waits_for_that_block_and_never_answers_the_state_before_it() {
        eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let m = machine("waits");
        let wrote = table(&[30511, 30512]);
        landed(&m, 31_337, 50, &wrote, AT);
        let climbing = Heads(Arc::new(Mutex::new(vec![(30511, 45, 1), (30512, 45, 1)])));
        let h = height_in_a_new_action(&m, AT + 5, &climbing, &wrote).expect("the nodes reach the block");
        assert!(h >= 50, "victim: a buyer who confirmed and at once reads the order and is shown the state before it: head {h}");
        let stuck = Heads(Arc::new(Mutex::new(vec![(30511, 45, 0), (30512, 45, 0)])));
        let f = height_in_a_new_action(&m, AT + 5, &stuck, &wrote).expect_err("never reached: refused, not the old state");
        assert!(f.detail().starts_with("behind") && f.detail().contains("50"), "{}", f.detail());
        let _ = std::fs::remove_dir_all(&m);
    }

    #[test]
    fn a_floor_past_its_time_is_not_seeded_and_a_home_with_no_floor_reads_as_before() {
        eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let m = machine("stale");
        let wrote = table(&[30521, 30522]);
        let stuck = Heads(Arc::new(Mutex::new(vec![(30521, 7, 0), (30522, 7, 0)])));
        assert_eq!(height_in_a_new_action(&m, AT, &stuck, &wrote).expect("a head"), 7, "no floor written: the head at once");
        assert!(!file(&m).exists(), "a read writes no floor");
        landed(&m, 31_337, 50, &wrote, AT);
        assert_eq!(height_in_a_new_action(&m, AT + FRESH_SECS + 1, &stuck, &wrote).expect("a head"), 7, "victim: one whose local chain restarted from zero and whose reads would wait out every time");
        let _ = std::fs::remove_dir_all(&m);
    }

    #[test]
    fn the_newest_landing_on_a_chain_replaces_the_one_before_and_other_chains_keep_theirs() {
        let m = machine("replace");
        landed(&m, 31_337, 500, &table(&[30531]), AT);
        landed(&m, 10, 9, &table(&[30532]), AT);
        landed(&m, 31_337, 3, &table(&[30533]), AT + 1);
        let Kept { salt, rows: all } = read(&m);
        assert_eq!(all.iter().map(|l| (l.chain, l.block)).collect::<Vec<_>>(), vec![(10, 9), (31_337, 3)], "a lower block after a higher one is a chain started again");
        assert_eq!(all[1].marks, vec![eravon_chain::read::node_mark(&salt, "http://127.0.0.1:30533")]);
        let _ = std::fs::remove_dir_all(&m);
    }

    #[test]
    fn the_floor_kept_on_disk_names_no_node_and_holds_only_the_nodes_the_write_went_through() {
        eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let m = machine("marks");
        let secret = Table::new(31_337, vec!["https://eth.node.example/v2/a-secret-key".into(), "http://127.0.0.1:30541".into()]).expect("a table");
        landed(&m, 31_337, 50, &secret, AT);
        let kept = String::from_utf8(std::fs::read(file(&m)).expect("kept")).expect("text");
        for part in ["a-secret-key", "node.example", "127.0.0.1", "30541", "http"] {
            assert!(!kept.contains(part), "victim: one whose node address carries a key, readable in the machine folder, a backup or a sync of it: {part} in {kept}");
        }
        let other = machine("marks-elsewhere");
        landed(&other, 31_337, 50, &secret, AT);
        let (here, there) = (read(&m), read(&other));
        assert!(here.salt != there.salt && here.rows[0].marks.iter().all(|x| !there.rows[0].marks.contains(x)), "victim: one whose node is told by looking its mark up in a table made once for the well-known nodes");
        landed(&m, 10, 9, &secret, AT + 1);
        assert_eq!((read(&m).salt, read(&m).rows.len()), (here.salt, 2), "one salt a machine: the rows kept before still match");
        let _ = std::fs::remove_dir_all(&other);
        let behind = Heads(Arc::new(Mutex::new(vec![(30541, 45, 0), (30542, 45, 0)])));
        assert!(height_in_a_new_action(&m, AT + 5, &behind, &table(&[30541])).is_err(), "a node the write went through is held to the block");
        assert_eq!(height_in_a_new_action(&m, AT + 5, &behind, &table(&[30542])).expect("a head"), 45, "a node it did not go through is not");
        let _ = std::fs::remove_dir_all(&m);
    }

    #[test]
    fn a_floor_written_with_the_node_addresses_is_dropped_and_deleted_when_met() {
        let m = machine("addresses");
        let old = format!(r#"{{"chains":[{{"at":{AT},"block":50,"chain":31337,"nodes":["https://eth.node.example/v2/a-secret-key"]}}]}}"#);
        std::fs::write(file(&m), old).expect("laid");
        assert!(read(&m) == Kept::default() && !file(&m).exists(), "victim: one whose node key stays in the machine folder after the update");
        std::fs::write(file(&m), b"{\"chains\":").expect("cut short");
        assert!(read(&m) == Kept::default() && !file(&m).exists());
        landed(&m, 31_337, 50, &table(&[30551]), AT);
        assert_eq!(read(&m).rows.len(), 1, "and the next write keeps its own");
        let _ = std::fs::remove_dir_all(&m);
    }
}
