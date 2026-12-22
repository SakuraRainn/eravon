use super::No;
use crate::shared::Wire;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Direct {
    pub dir: String,
    pub chain: Option<u64>,
    pub from: String,
    pub to: String,
    pub txs: Vec<String>,
    pub at: eravon_watch::order::Broadcast,
}

impl Direct {
    pub fn last(&self) -> &str {
        self.txs.last().map(String::as_str).unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Checked {
    Done { tx: String, block: u64, status: u64 },
    Void(String),
    Pending(String),
    Lost(String),
}

impl Checked {
    pub fn word(&self) -> &'static str {
        match self {
            Checked::Done { status: 1, .. } => "included",
            Checked::Done { .. } => "reverted",
            Checked::Void(_) => "void",
            Checked::Pending(_) => "submitted",
            Checked::Lost(_) => "lost",
        }
    }
}

pub fn open(me: &str, secret: &[u8; 32]) -> Result<Vec<Direct>, No> {
    let machine = eravon_store::writer::machine_dir().map_err(No::store)?;
    let open = eravon_send::sent::open(&machine, secret).map_err(|e| io(crate::send::record_fault(e)))?;
    Ok(open
        .into_iter()
        .filter_map(|(dir, recs)| {
            let last = recs.last()?.clone();
            let c = &last.carried;
            (c.from.is_empty() || c.from.eq_ignore_ascii_case(me)).then(|| Direct {
                chain: chain_of(&machine, &dir),
                dir: dir.display().to_string(),
                from: c.from.clone(),
                to: c.to.clone(),
                txs: recs.iter().map(|r| r.tx_hex()).collect(),
                at: eravon_watch::order::Broadcast { nonce: last.nonce, max_fee: c.max_fee.clone(), priority_fee: c.priority_fee.clone(), gas_limit: c.gas_limit },
            })
        })
        .collect())
}

pub const CHAIN_DIR: &str = "sent-direct-chain";

fn chain_at(machine: &std::path::Path, dir: &std::path::Path) -> Option<std::path::PathBuf> {
    Some(machine.join(CHAIN_DIR).join(dir.file_name()?))
}

pub fn note_chain(machine: &std::path::Path, dir: &std::path::Path, chain: u64) -> Result<(), String> {
    let at = chain_at(machine, dir).ok_or_else(|| dir.display().to_string())?;
    if chain_of(machine, dir) == Some(chain) {
        return Ok(());
    }
    if let Some(up) = at.parent() {
        std::fs::create_dir_all(up).map_err(|e| e.to_string())?;
    }
    std::fs::write(&at, chain.to_string()).map_err(|e| e.to_string())
}

pub fn chain_of(machine: &std::path::Path, dir: &std::path::Path) -> Option<u64> {
    std::fs::read_to_string(chain_at(machine, dir)?).ok()?.trim().parse().ok()
}

pub const CALL_DIR: &str = "sent-direct-call";
pub const TX_DIR: &str = "sent-direct-tx";
pub const E_NO_CALL: &str = "E_TX_NO_CALL";
pub const E_LOST: &str = "E_TX_NOT_LANDED";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub to: String,
    pub data: Vec<u8>,
    pub value: String,
}

fn put(at: &std::path::Path, text: &str) -> Result<(), String> {
    if let Some(up) = at.parent() {
        std::fs::create_dir_all(up).map_err(|e| e.to_string())?;
    }
    std::fs::write(at, text).map_err(|e| e.to_string())
}

pub fn note_call(machine: &std::path::Path, dir: &std::path::Path, call: &Call) -> Result<(), String> {
    let name = dir.file_name().ok_or_else(|| dir.display().to_string())?;
    put(&machine.join(CALL_DIR).join(name), &format!("{}\n{}\n{}", call.to, eravon::hexfmt::encode(&call.data), call.value))
}

pub fn call_of(machine: &std::path::Path, dir: &std::path::Path) -> Option<Call> {
    let text = std::fs::read_to_string(machine.join(CALL_DIR).join(dir.file_name()?)).ok()?;
    let mut l = text.lines();
    let (to, data, value) = (l.next()?.to_string(), eravon::hexfmt::decode(l.next()?)?, l.next()?.to_string());
    Some(Call { to, data, value })
}

pub fn note_tx(machine: &std::path::Path, tx: &str, nonce: u64, from: &str) -> Result<(), String> {
    put(&machine.join(TX_DIR).join(tx.trim().to_ascii_lowercase()), &format!("{nonce}\n{}", from.to_ascii_lowercase()))
}

fn tx_of(machine: &std::path::Path, tx: &str) -> Option<(u64, String)> {
    let text = std::fs::read_to_string(machine.join(TX_DIR).join(tx.trim().to_ascii_lowercase())).ok()?;
    let mut l = text.lines();
    Some((l.next()?.trim().parse().ok()?, l.next()?.trim().to_string()))
}

fn unheld_all(w: &Wire, txs: &[String]) -> Result<bool, No> {
    for tx in txs {
        let (held, _) = eravon_chain::read::transaction(&w.t, &w.table, tx).map_err(|e| No::new(e.name(), vec![e.detail()]))?;
        if !matches!(held, eravon_literals::json::In::Null) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn unused(w: &Wire, from: &str, txs: &[String], nonce: u64) -> Result<bool, No> {
    let Some(last) = txs.last() else { return Ok(false) };
    let at = eravon_watch::order::Broadcast { nonce, max_fee: String::new(), priority_fee: String::new(), gas_limit: 0 };
    Ok(matches!(eravon_watch::send::void_check(from, &sw(w), last, &at).map_err(|(n, why)| No::new(&n, vec![why]))?, eravon_watch::send::Voided::Unused { .. }) && unheld_all(w, txs)?)
}

pub fn lost(w: &Wire, tx: &str) -> Result<bool, No> {
    let machine = eravon_store::writer::machine_dir().map_err(No::store)?;
    let Some((nonce, from)) = tx_of(&machine, tx) else { return Ok(false) };
    if let Some(r) = eravon_chain::sending::receipt(&w.t, &w.table, tx).map_err(|e| No::new(e.name(), vec![e.detail()]))? {
        crate::send::landed(w, r.block);
        return Ok(false);
    }
    unused(w, &from, &[tx.to_string()], nonce)
}

pub fn judges_on(d: &Direct, chain: u64, sole: bool) -> bool {
    match d.chain {
        Some(c) => c == chain,
        None => sole,
    }
}

pub fn find(me: &str, secret: &[u8; 32], tx: &str) -> Result<Direct, No> {
    open(me, secret)?.into_iter().find(|d| d.txs.iter().any(|t| t.eq_ignore_ascii_case(tx))).ok_or_else(|| No::new("E_V_MISSING", vec![tx.to_string()]))
}

fn sw(w: &Wire) -> eravon_watch::Wire<'_> {
    eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries }
}

fn void(dir: &std::path::Path, d: &Direct, secret: &[u8; 32]) -> Result<(), No> {
    let txs = d.txs.iter().map(|t| crate::send::hash_of(t).map(|h| (d.at.nonce, h))).collect::<Result<Vec<_>, _>>().map_err(io)?;
    eravon_send::sent::void(dir, &eravon_send::sent::Seal::of(secret, dir), &txs).map_err(|e| io(crate::send::record_fault(e)))
}

fn io(e: crate::fault::Fault) -> No {
    No::new(e.name(), vec![e.detail()])
}

pub fn check(w: &Wire, d: &Direct, secret: &[u8; 32], sole: bool) -> Result<Checked, No> {
    let dir = std::path::Path::new(&d.dir);
    eravon_chain::read::ahead_receipts(&w.t, &w.table, &d.txs);
    for tx in &d.txs {
        if let Some(r) = eravon_chain::sending::receipt(&w.t, &w.table, tx).map_err(|e| No::new(e.name(), vec![e.detail()]))? {
            crate::send::landed(w, r.block);
            eravon_send::sent::done(dir, &eravon_send::sent::Seal::of(secret, dir), &crate::send::hash_of(tx).map_err(io)?).map_err(|e| io(crate::send::record_fault(e)))?;
            return Ok(Checked::Done { tx: tx.clone(), block: r.block, status: r.status });
        }
    }
    if d.from.is_empty() || !judges_on(d, w.chain_id, sole) {
        return Ok(Checked::Pending(d.last().to_string()));
    }
    match eravon_watch::send::void_check(&d.from, &sw(w), d.last(), &d.at).map_err(|(n, why)| No::new(&n, vec![why]))? {
        eravon_watch::send::Voided::Void => {
            void(dir, d, secret)?;
            Ok(Checked::Void(d.last().to_string()))
        }
        eravon_watch::send::Voided::Unused { .. } if unheld_all(w, &d.txs)? => Ok(lost_state(d.last())),
        _ => Ok(Checked::Pending(d.last().to_string())),
    }
}

fn lost_state(tx: &str) -> Checked {
    Checked::Lost(tx.to_string())
}


fn resend_only(w: &Wire, d: &Direct, key: &[u8; 32], sole: bool) -> Result<Checked, No> {
    let machine = eravon_store::writer::machine_dir().map_err(No::store)?;
    let call = call_of(&machine, std::path::Path::new(&d.dir)).ok_or_else(|| No::new(E_NO_CALL, vec![d.last().to_string()]))?;
    match check(w, d, key, sole)? {
        Checked::Lost(_) => {}
        other => return Err(No::new(eravon_watch::send::NOT_VOID, vec![d.last().to_string(), other.word().to_string()])),
    }
    let key = *key;
    let sent = crate::send::direct(&|| Ok(key), &crate::send::Opts::default(), w, &d.from, &eravon_standard::call::Call { to: call.to, data: call.data }, &call.value).map_err(io)?;
    Ok(match sent.receipt {
        Ok(Some(r)) => Checked::Done { tx: sent.tx_hash, block: r.block, status: r.status },
        _ => Checked::Pending(sent.tx_hash),
    })
}

fn give_up_only(w: &Wire, d: &Direct, secret: &[u8; 32], sole: bool) -> Result<(), No> {
    if d.from.is_empty() || !judges_on(d, w.chain_id, sole) {
        return Err(No::new(eravon_watch::send::NOT_VOID, vec![d.last().to_string()]));
    }
    match eravon_watch::send::void_check(&d.from, &sw(w), d.last(), &d.at).map_err(|(n, why)| No::new(&n, vec![why]))? {
        eravon_watch::send::Voided::Void => void(std::path::Path::new(&d.dir), d, secret),
        eravon_watch::send::Voided::Unused { .. } if unheld_all(w, &d.txs)? => void(std::path::Path::new(&d.dir), d, secret),
        eravon_watch::send::Voided::Unused { done } => Err(No::new(eravon_watch::send::NOT_VOID, vec![d.last().to_string(), format!("{done} \u{2264} {}", d.at.nonce)])),
        eravon_watch::send::Voided::Held(said) => Err(No::new(eravon_watch::send::NOT_VOID, vec![d.last().to_string(), said])),
    }
}

pub fn follow_steps(flows: &mut [eravon_store::settings::Flow], txs: &[String], now: Option<&str>) -> bool {
    use eravon_literals::ethbridge::{FAILED, SENT};
    let mut moved = false;
    for s in flows.iter_mut().flat_map(|f| f.steps.iter_mut()).filter(|s| s.state == SENT && txs.iter().any(|x| x.eq_ignore_ascii_case(&s.tx))) {
        match now {
            Some(tx) => s.tx = tx.to_ascii_lowercase(),
            None => s.state = FAILED.to_string(),
        }
        moved = true;
    }
    moved
}

pub fn follow(data: &str, me: &str, d: &Direct, now: Option<&str>) -> Result<(), No> {
    eravon_vault::store::identity_turn(data, me, eravon_vault::store::identity_to_change, |t| (follow_steps(&mut t.flows, &d.txs, now), Ok(())))
    .map(|_| ())
    .map_err(No::store)
}

pub fn resend(data: &str, me: &str, w: &Wire, d: &Direct, key: &[u8; 32], sole: bool) -> Result<Checked, No> {
    let got = resend_only(w, d, key, sole)?;
    let tx = match &got {
        Checked::Done { tx, .. } | Checked::Pending(tx) | Checked::Void(tx) | Checked::Lost(tx) => tx.clone(),
    };
    follow(data, me, d, Some(&tx))?;
    Ok(got)
}

pub fn give_up(data: &str, me: &str, w: &Wire, d: &Direct, secret: &[u8; 32], sole: bool) -> Result<(), No> {
    give_up_only(w, d, secret, sole)?;
    follow(data, me, d, None)
}


#[cfg(test)]
mod tests {
    use eravon_literals::ethbridge as eb;

    #[test]
    fn a_resent_or_given_up_send_carries_its_flow_step_along() {
        let mut f: eravon_store::settings::Flow = eb::deposit("d1", 1, 10, "0xa1", "5", 1);
        eb::sent(&mut f, "0xAA");
        let mut done: eravon_store::settings::Flow = eb::deposit("d2", 1, 10, "0xa1", "5", 1);
        eb::sent(&mut done, "0xaa");
        eb::step_mut(&mut done, eb::STEP_DEPOSIT).state = eb::LANDED.into();
        let mut flows = vec![f, done];
        let txs = vec!["0xaa".to_string()];
        assert!(super::follow_steps(&mut flows, &txs, Some("0xBB")), "victim: one whose resent deposit stays on the old hash for good");
        assert_eq!(eb::step(&flows[0], eb::STEP_DEPOSIT).map(|s| (s.tx.clone(), s.state.clone())), Some(("0xbb".to_string(), eb::SENT.to_string())));
        assert_eq!(eb::step(&flows[1], eb::STEP_DEPOSIT).map(|s| s.tx.clone()), Some("0xaa".to_string()), "a landed step is left as it is");
        assert!(super::follow_steps(&mut flows, &["0xbb".to_string()], None));
        assert_eq!(eb::step(&flows[0], eb::STEP_DEPOSIT).map(|s| s.state.clone()), Some(eb::FAILED.to_string()), "a given-up send fails its step");
        assert!(!super::follow_steps(&mut flows, &["0xcc".to_string()], None), "no step of another send moves");
    }
}
