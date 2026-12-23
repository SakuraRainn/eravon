use eravon_cli::shared::Wire;
use eravon_literals::constants as k7;
use eravon_literals::json::{In, Out};
use eravon_standard as a1;
use eravon_ethbridge::host::{Book, Chains, Decimal, Log, Reads, Seen};
use eravon_store::settings::{Flow, FlowClaim, FlowStep};

pub use eravon_literals::ethbridge::{in_flight_between, sent, step, step_landed, step_mut, step_sent};
pub use eravon_ethbridge::find::id_of;
pub const STEP_DEPOSIT: &str = eravon_literals::ethbridge::STEP_DEPOSIT;
pub const STEP_ARRIVE: &str = eravon_literals::ethbridge::STEP_ARRIVE;
pub const STEP_RESET: &str = "reset";
pub const STEP_APPROVE: &str = "approve";
pub const STEP_SWAP: &str = "swap";
pub const KEEP_GET: &str = "get";
pub const KEEP_SPENDER: &str = "spender";
pub const KEEP_FEE: &str = "fee";
pub const STEP_APPROVE0: &str = "approve0";
pub const STEP_BURN: &str = "burn";
pub const STEP_CLAIM: &str = k7::FLOW_STEP_CLAIM;
pub const KEEP_SRC: &str = "srcDomain";
pub const KEEP_DST: &str = "dstDomain";
pub const KEEP_DECIMALS: &str = "decimals";
pub const KEEP_BURN_AMOUNT: &str = "burnAmount";
pub const KEEP_BURN_DOMAIN: &str = "burnDomain";
pub const KEEP_MESSAGE: &str = k7::FLOW_KEEP_MESSAGE;
pub const KEEP_ATTESTATION: &str = k7::FLOW_KEEP_ATTESTATION;
pub const KEEP_NONCE: &str = "nonce";
pub const SIGNING: &str = eravon_literals::ethbridge::SIGNING;
pub const SENT: &str = eravon_literals::ethbridge::SENT;
pub const LANDED: &str = eravon_literals::ethbridge::LANDED;
pub const FAILED: &str = k7::FLOW_STEP_FAILED;

pub const E_FLOW_UNSAVED: &str = "E_FLOW_UNSAVED";
pub const E_FLOW_UNREAD: &str = eravon_ethbridge::judge::E_FLOW_UNREAD;
pub const E_FLOW_ATTEST_DOWN: &str = "E_FLOW_ATTEST_DOWN";
pub const E_FLOW_FIND_OTHER: &str = "E_FLOW_FIND_OTHER";
pub const E_FLOW_FIND_KIND: &str = "E_FLOW_FIND_KIND";
pub const E_FLOW_FIND_PENDING: &str = "E_FLOW_FIND_PENDING";
pub const E_FLOW_UNKNOWN: &str = "E_FLOW_UNKNOWN";

pub type Wires<'a> = &'a dyn Fn(u64) -> Result<Wire, String>;
pub type Proofs<'a> = &'a dyn Fn(u64, u32, &str) -> eravon_chain::attest::Attested;

pub fn ask_circle(chain: u64, domain: u32, tx: &str) -> eravon_chain::attest::Attested {
    match k7::attest_host(chain) {
        Some(h) => eravon_chain::attest::fetch(&h, domain, tx),
        None => eravon_chain::attest::Attested::Down(format!("链 {chain} 没有 CCTP 那一组")),
    }
}

pub fn on_network_page(kind: &str) -> bool {
    match k7::FlowKind::of(kind) {
        Some(k7::FlowKind::EthDeposit | k7::FlowKind::EthWithdraw) => true,
        Some(k7::FlowKind::TokenDeposit | k7::FlowKind::Cctp | k7::FlowKind::Swap | k7::FlowKind::Gasless | k7::FlowKind::TokenWithdraw) | None => false,
    }
}

pub fn last_leg(kind: &str) -> &'static str {
    match k7::FlowKind::of(kind) {
        Some(k7::FlowKind::Swap) => STEP_SWAP,
        Some(k7::FlowKind::Cctp) => STEP_BURN,
        Some(k7::FlowKind::EthDeposit | k7::FlowKind::TokenDeposit) => STEP_DEPOSIT,
        Some(k7::FlowKind::Gasless) => crate::gasless::STEP_ORDER,
        Some(k7::FlowKind::EthWithdraw | k7::FlowKind::TokenWithdraw) => eravon_literals::ethbridge::STEP_INITIATE,
        None => "",
    }
}

pub fn half_key(kind: &str) -> eravon_vault::lang::Key {
    match k7::FlowKind::of(kind) {
        Some(k7::FlowKind::Swap | k7::FlowKind::Gasless) => eravon_vault::lang::Key::FlowHalfSwap,
        Some(k7::FlowKind::Cctp) => eravon_vault::lang::Key::FlowHalfBurn,
        Some(k7::FlowKind::EthDeposit | k7::FlowKind::TokenDeposit | k7::FlowKind::EthWithdraw | k7::FlowKind::TokenWithdraw) | None => eravon_vault::lang::Key::FlowHalfDeposit,
    }
}

pub fn half_of(data: &str, me: &str, wires: Wires<'_>, proofs: Proofs<'_>, now: u64, id: &str, e: eravon_cli::fault::Fault) -> eravon_cli::fault::Fault {
    match judge_id(data, me, wires, proofs, now, id) {
        Ok(Some(r)) if r.state == State::Approved => eravon_cli::fault::Fault::Waits { stop: Box::new(eravon_cli::fault::Fault::Told { stop: Box::new(e), why: eravon_vault::lang::t(half_key(&r.flow.kind)).to_string() }), flow: r.flow.id.clone(), state: r.state.word().to_string(), at: r.flow.next_at },
        _ => e,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ring {
    pub step: &'static str,
    pub at: u64,
    pub firm: bool,
    pub say: eravon_vault::lang::Key,
    pub soon: eravon_vault::lang::Key,
}

pub fn rings(f: &Flow) -> Vec<Ring> {
    use eravon_vault::lang::Key;
    match k7::FlowKind::of(&f.kind) {
        Some(k7::FlowKind::Cctp) if !f.claim_unsent() => Vec::new(),
        Some(k7::FlowKind::Cctp) if f.proof_kept() => vec![Ring { step: STEP_CLAIM, at: 0, firm: true, say: Key::NoteClaim, soon: Key::NoteClaimSoon }],
        Some(k7::FlowKind::Cctp) => f.next_at.map(|at| Ring { step: STEP_CLAIM, at, firm: false, say: Key::NoteClaim, soon: Key::NoteClaimSoon }).into_iter().collect(),
        Some(k7::FlowKind::EthWithdraw | k7::FlowKind::TokenWithdraw) => crate::withdraw::rings(f),
        Some(k7::FlowKind::Swap | k7::FlowKind::Gasless | k7::FlowKind::EthDeposit | k7::FlowKind::TokenDeposit) | None => Vec::new(),
    }
}

pub fn proof_kept(f: &Flow) -> bool {
    f.proof_kept()
}

pub fn claim_unsent(f: &Flow) -> bool {
    f.claim_unsent()
}

pub fn coin_of(f: &Flow) -> Option<&str> {
    (f.coin != k7::FLOW_COIN_NATIVE && !f.coin.is_empty()).then_some(f.coin.as_str())
}

pub fn segment_open(f: &Flow, chain: u64, coin: &str, spender: &str) -> bool {
    !f.handed && f.from == chain && f.coin.eq_ignore_ascii_case(coin) && f.kept(KEEP_SPENDER).is_some_and(|x| x.eq_ignore_ascii_case(spender)) && step(f, last_leg(&f.kind)).is_none_or(|s| s.tx.is_empty() || s.state == FAILED)
}

fn mark() {
    eravon_literals::trace::mark(eravon_literals::trace::Feature::P9);
}

pub fn read(data: &str, me: &str) -> Result<Vec<Flow>, (String, String)> {
    match eravon_vault::store::read_identity(data, me) {
        Ok(t) => Ok(t.live_flows().cloned().collect()),
        Err(eravon_store::fault::Fault::Missing(_)) => Ok(Vec::new()),
        Err(e) => Err((E_FLOW_UNREAD.to_string(), format!("{}:{}", e.name(), e.detail()))),
    }
}

pub fn deposit(id: &str, from: u64, to: u64, me: &str, amount: &str, now: u64) -> Flow {
    eravon_literals::ethbridge::deposit(id, from, to, me, amount, now)
}

#[allow(clippy::too_many_arguments)]
pub fn swap(id: &str, chain: u64, me: &str, pay: &str, get: &str, amount: &str, spender: &str, fee: u32, steps: &[&str], now: u64) -> Flow {
    Flow {
        id: id.to_string(),
        kind: k7::FLOW_SWAP.to_string(),
        from: chain,
        to: chain,
        coin: pay.to_ascii_lowercase(),
        amount: amount.to_string(),
        key: me.to_ascii_lowercase(),
        steps: steps.iter().enumerate().map(|(i, n)| FlowStep { step: (*n).to_string(), chain, state: if i == 0 { SIGNING.into() } else { String::new() }, tx: String::new() }).collect(),
        keep: vec![(KEEP_FEE.to_string(), fee.to_string()), (KEEP_GET.to_string(), get.to_ascii_lowercase()), (KEEP_SPENDER.to_string(), spender.to_ascii_lowercase())],
        next_at: None,
        hands: false,
        began: now,
        handed: false,
        extra: Vec::new(),
    }
}

pub fn swap_again(f: &mut Flow, amount: &str, steps: &[&str]) {
    f.amount = amount.to_string();
    for n in steps {
        let s = step_mut(f, n);
        if s.state != LANDED || *n == STEP_SWAP {
            s.state = String::new();
            s.tx = String::new();
        }
    }
}

static SIGNED_HERE: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

fn signing(id: &str, on: bool) {
    let mut s = SIGNED_HERE.lock().unwrap_or_else(|e| e.into_inner());
    if on {
        s.insert(id.to_string());
    } else {
        s.remove(id);
    }
}

pub struct Signing(String);

impl Drop for Signing {
    fn drop(&mut self) {
        signing(&self.0, false);
    }
}

pub fn signing_until_return(id: &str) -> Signing {
    Signing(id.to_string())
}

pub fn signing_here(id: &str) -> bool {
    SIGNED_HERE.lock().unwrap_or_else(|e| e.into_inner()).contains(id)
}

pub fn begin(data: &str, me: &str, f: Flow) -> Result<(), (String, String)> {
    let id = f.id.clone();
    signing(&id, true);
    eravon_vault::store::change_identity(data, me, |t| t.flows.push(f)).map_err(|e| {
        signing(&id, false);
        (E_FLOW_UNSAVED.to_string(), format!("搬钱的记录没有落成,一笔也没发:{}:{}", e.name(), e.detail()))
    })
}


pub fn change(data: &str, me: &str, id: &str, f: impl FnOnce(&mut Flow)) -> Result<(), String> {
    let mut held = false;
    let mut numbered = false;
    eravon_vault::store::change_identity(data, me, |t| {
        if let Some(x) = t.flows.iter_mut().find(|x| x.id == id) {
            f(x);
            held = true;
            numbered = !eravon_ethbridge::steps::unsent(x);
        }
    })
    .map_err(|e| format!("{}:{}", e.name(), e.detail()))?;
    if numbered {
        signing(id, false);
    }
    if held { Ok(()) } else { Err(format!("{E_FLOW_UNSAVED}:the record {id} is no longer kept")) }
}

pub fn done(data: &str, me: &str, id: &str) -> Result<(), String> {
    signing(id, false);
    eravon_vault::store::change_identity(data, me, |t| t.flows.retain(|x| x.id != id)).map_err(|e| format!("{}:{}", e.name(), e.detail()))
}

fn done_unsent(data: &str, me: &str, id: &str) -> bool {
    if signing_here(id) {
        return false;
    }
    let mut gone = false;
    let _ = eravon_vault::store::change_identity(data, me, |t| {
        let before = t.flows.len();
        t.flows.retain(|x| x.id != id || !eravon_ethbridge::steps::unsent(x));
        gone = t.flows.len() < before;
    });
    gone
}

struct Here<'a>(Wires<'a>);

impl eravon_ethbridge::steps::Unsigned for Here<'_> {
    fn signing_here(&self, id: &str) -> bool {
        signing_here(id)
    }

    fn pending(&self, chain: u64, from: &str) -> bool {
        let Ok(w) = (self.0)(chain) else { return true };
        let pending = eravon_chain::sending::pending_nonce(&w.t, &w.table, from).map(|(n, _)| n);
        let latest = eravon_chain::sending::settled_nonce(&w.t, &w.table, from, "latest").map(|(n, _)| n);
        !matches!((pending, latest), (Ok(p), Ok(l)) if p <= l)
    }
}

fn head_of(wires: Wires<'_>, chain: u64) -> Option<u64> {
    let w = wires(chain).ok()?;
    eravon_chain::read::height(&w.t, &w.table).ok().map(|(h, _)| h)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Signing,
    Sent,
    Arriving,
    Late,
    Failed,
    Approved,
    AwaitProof,
    ProofLate,
    Claimable,
    AttestDown,
    ClaimSent,
    ClaimFailed,
    Unfinished,
    Lost,
    Unknown,
    Unsubmitted,
    Open,
    Unconfirmed,
    Filled,
    Expired,
    CancelAsked,
    AwaitGame,
    Provable,
    Proven,
    Reprove,
    Finalizable,
}

impl State {
    pub fn word(&self) -> &'static str {
        match self {
            State::Signing => "signing",
            State::Sent => "sent",
            State::Arriving => "arriving",
            State::Late => "late",
            State::Failed => "failed",
            State::Approved => "approved",
            State::AwaitProof => "await-proof",
            State::ProofLate => "proof-late",
            State::Claimable => "claimable",
            State::AttestDown => "attest-down",
            State::ClaimSent => "claim-sent",
            State::ClaimFailed => "claim-failed",
            State::Unfinished => "unfinished",
            State::Lost => "lost",
            State::Unknown => "unknown",
            State::Unsubmitted => "unsubmitted",
            State::Open => "open",
            State::Unconfirmed => "unconfirmed",
            State::Filled => "filled",
            State::Expired => "expired",
            State::CancelAsked => "cancel-asked",
            State::AwaitGame => "await-game",
            State::Provable => "provable",
            State::Proven => "proven",
            State::Reprove => "reprove",
            State::Finalizable => "finalizable",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub flow: Flow,
    pub state: State,
    pub explorer: Option<String>,
    pub unread: Option<(String, String)>,
    pub resume: bool,
}

impl Default for Row {
    fn default() -> Row {
        Row { flow: Flow::default(), state: State::Signing, explorer: None, unread: None, resume: false }
    }
}

impl Row {
    pub fn out(&self) -> Out {
        let f = &self.flow;
        let tx = |n: &str| step(f, n).map(|s| s.tx.clone()).unwrap_or_default();
        let mut m = vec![
            ("amount", Out::S(f.amount.clone())),
            ("arriveTx", Out::S(tx(STEP_ARRIVE))),
            ("began", Out::N(f.began)),
            ("coin", Out::S(f.coin.clone())),
            ("explorer", self.explorer.clone().map_or(Out::Null, Out::S)),
            ("from", Out::N(f.from)),
            ("id", Out::S(f.id.clone())),
            ("key", Out::S(f.key.clone())),
            ("kind", Out::S(f.kind.clone())),
            ("state", Out::S(self.state.word().to_string())),
            ("to", Out::N(f.to)),
            ("tx", Out::S(tx(STEP_DEPOSIT))),
            ("unread", self.unread.as_ref().map_or(Out::Null, |(n, d)| Out::O(vec![("detail", Out::S(d.clone())), ("name", Out::S(n.clone()))]))),
        ];
        let kept = |k: &str| Out::S(f.kept(k).unwrap_or_default().to_string());
        match k7::FlowKind::of(&f.kind) {
            Some(k7::FlowKind::TokenDeposit | k7::FlowKind::Cctp | k7::FlowKind::Swap) => {
                m.push(("get", kept(KEEP_GET)));
                m.push(("spender", kept(KEEP_SPENDER)));
            }
            Some(k7::FlowKind::Gasless) => {
                m.push(("get", kept(KEEP_GET)));
                m.push(("uid", kept(crate::gasless::KEEP_UID)));
                m.push(("validTo", kept(crate::gasless::KEEP_VALID_TO)));
                m.push(("least", kept(crate::gasless::KEEP_LEAST)));
                m.push(("bought", kept(crate::gasless::KEEP_BOUGHT)));
                m.push(("serviceFee", kept(crate::gasless::KEEP_SERVICE_FEE)));
                m.push(("via", Out::S(crate::gasless::VIA.to_string())));
            }
            Some(k7::FlowKind::EthWithdraw | k7::FlowKind::TokenWithdraw) => {
                use eravon_literals::ethbridge as eb;
                m.push(("withdrawalHash", kept(eb::KEEP_HASH)));
                m.push(("game", kept(eb::KEEP_GAME)));
                m.push(("provenAt", kept(eb::KEEP_PROVEN_AT)));
                m.push(("claimAt", f.next_at.map_or(Out::Null, Out::N)));
            }
            Some(k7::FlowKind::EthDeposit) | None => {}
        }
        m.push(("steps", Out::A(f.steps.iter().map(|s| Out::O(vec![("chain", Out::N(s.chain)), ("state", Out::S(s.state.clone())), ("step", Out::S(s.step.clone())), ("tx", Out::S(s.tx.clone()))])).collect())));
        m.push(("nextAt", f.next_at.map_or(Out::Null, Out::N)));
        m.push(("hands", Out::B(f.hands)));
        m.push(("resume", Out::B(self.resume)));
        if f.kind == k7::FLOW_CCTP {
            m.push(("attest", k7::attest_host(f.from).map_or(Out::Null, Out::S)));
            m.push(("proof", Out::B(proof_kept(f))));
            m.push(("nonce", Out::S(f.kept(KEEP_NONCE).unwrap_or_default().to_string())));
        }
        m.sort_by(|a, b| a.0.cmp(b.0));
        Out::O(m)
    }
}

pub(crate) type Got = eravon_ethbridge::host::Receipt;

fn hex32(s: &str) -> Option<[u8; 32]> {
    a1::order::bytes_of("hex", s.trim()).ok().and_then(|b| b.try_into().ok())
}

fn quantity(v: Option<&In>) -> Option<u64> {
    v.and_then(|x| x.as_str()).and_then(|x| u64::from_str_radix(x.trim_start_matches("0x"), 16).ok())
}

pub(crate) fn receipt(w: &Wire, tx: &str) -> Result<Option<Got>, (String, String)> {
    let r = eravon_chain::read::counted(|| eravon_chain::read::read_agreed(&w.t, &w.table, eravon_chain::seam::M_GET_RECEIPT, vec![Out::S(tx.to_string())])).map_err(|f| (f.name().to_string(), f.detail()))?;
    let v = r.value;
    if matches!(v, In::Null) {
        return Ok(None);
    }
    let bad = |k: &str| (E_FLOW_UNREAD.to_string(), format!("{tx} 的收据上没有 {k}"));
    let status = quantity(v.get("status")).ok_or_else(|| bad("status"))?;
    let block = quantity(v.get("blockNumber")).ok_or_else(|| bad("blockNumber"))?;
    eravon_cli::send::landed(w, block);
    let mut logs = Vec::new();
    for l in v.get("logs").and_then(|x| x.as_arr()).unwrap_or_default() {
        let addr = l.get("address").and_then(|x| x.as_str()).unwrap_or_default().to_ascii_lowercase();
        let topics = l.get("topics").and_then(|x| x.as_arr()).unwrap_or_default().iter().filter_map(|t| t.as_str().and_then(hex32)).collect();
        let data = l.get("data").and_then(|x| x.as_str()).and_then(|x| a1::order::bytes_of("data", x).ok()).unwrap_or_default();
        let at = quantity(l.get("logIndex")).ok_or_else(|| bad("logIndex"))?;
        let block_hash = l.get("blockHash").and_then(|x| x.as_str()).and_then(hex32).ok_or_else(|| bad("blockHash"))?;
        logs.push(Log { address: addr, topics, data, index: at, block_hash });
    }
    Ok(Some(Got { status, block, logs }))
}

fn sender(w: &Wire, tx: &str) -> Result<String, (String, String)> {
    let r = eravon_chain::read::read_agreed(&w.t, &w.table, eravon_chain::seam::M_GET_TX, vec![Out::S(tx.to_string())]).map_err(|f| (f.name().to_string(), f.detail()))?;
    r.value.get("from").and_then(|x| x.as_str()).map(str::to_ascii_lowercase).ok_or_else(|| (E_FLOW_UNREAD.to_string(), format!("{tx} 的交易上没有 from")))
}

pub fn judge(data: &str, me: &str, wires: Wires<'_>, now: u64) -> Result<Vec<Row>, (String, String)> {
    judge_with(data, me, wires, &ask_circle, now)
}

pub fn judge_with(data: &str, me: &str, wires: Wires<'_>, proofs: Proofs<'_>, now: u64) -> Result<Vec<Row>, (String, String)> {
    mark();
    let mut rows = Vec::new();
    for f in read(data, me)? {
        if let Some(r) = judge_one(data, me, wires, proofs, now, f) {
            rows.push(r);
        }
    }
    Ok(rows)
}

pub fn judge_id(data: &str, me: &str, wires: Wires<'_>, proofs: Proofs<'_>, now: u64, id: &str) -> Result<Option<Row>, (String, String)> {
    let Some(f) = read(data, me)?.into_iter().find(|f| f.id == id) else { return Ok(None) };
    Ok(judge_one(data, me, wires, proofs, now, f))
}

fn explorer_of(f: &Flow) -> Option<String> {
    f.steps.iter().rev().find(|s| !s.tx.is_empty()).and_then(|s| k7::explorer_tx(if s.chain == 0 { f.from } else { s.chain }, &s.tx))
}

fn started(f: &Flow) -> bool {
    f.steps.iter().any(|s| !s.tx.is_empty() || s.state == LANDED)
}

pub(crate) fn read_sent(data: &str, me: &str, wires: Wires<'_>, f: &mut Flow, mut landed: impl FnMut(&mut Flow, &str, &Got)) -> Option<(String, String)> {
    let pending: Vec<(String, String, u64)> = f.steps.iter().filter(|s| s.state == SENT && !s.tx.is_empty()).map(|s| (s.step.clone(), s.tx.clone(), if s.chain == 0 { f.from } else { s.chain })).collect();
    let mut unread = None;
    for (name, tx, chain) in pending {
        let w = match wires(chain) {
            Ok(w) => w,
            Err(why) => {
                unread = Some((E_FLOW_UNREAD.to_string(), why));
                continue;
            }
        };
        match receipt(&w, &tx) {
            Ok(Some(g)) => {
                let ok = g.status == 1;
                step_landed(f, &name, ok);
                landed(f, &name, &g);
                let (st, keep, next_at, hands) = (step(f, &name).cloned().unwrap_or_default(), f.keep.clone(), f.next_at, f.hands);
                let _ = change(data, me, &f.id, |y| {
                    if let Some(x) = y.steps.iter_mut().find(|x| x.step == name) {
                        *x = st;
                    }
                    y.keep = keep;
                    y.next_at = next_at;
                    y.hands = hands;
                });
            }
            Ok(None) => {}
            Err(e) => unread = Some(e),
        }
    }
    unread
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    Same,
    Zero,
    Other,
}

pub fn approve_amount(amount: &eravon_terms::u256::U256) -> eravon_terms::u256::U256 {
    *amount
}


pub fn left_of(allowance: &eravon_terms::u256::U256, amount: &str) -> Left {
    if allowance.is_zero() {
        Left::Zero
    } else if eravon_terms::u256::U256::from_dec(amount).is_some_and(|a| a.cmp_u(allowance) == std::cmp::Ordering::Equal) {
        Left::Same
    } else {
        Left::Other
    }
}

fn approved(data: &str, me: &str, wires: Wires<'_>, f: Flow, unread: Option<(String, String)>) -> Option<Row> {
    let explorer = explorer_of(&f);
    let row = |f: Flow, resume: bool, unread| Some(Row { flow: f, state: State::Approved, explorer: explorer.clone(), unread, resume });
    let Some(spender) = f.kept(KEEP_SPENDER).map(str::to_string) else { return row(f, false, unread) };
    let w = match wires(f.from) {
        Ok(w) => w,
        Err(why) => return row(f, false, Some((E_FLOW_UNREAD.to_string(), why))),
    };
    let key = if f.key.is_empty() { me.to_string() } else { f.key.clone() };
    match a1::chain::erc20_allowance(&w.t, &w.table, &f.coin, &key, &spender) {
        Ok(r) => match left_of(&eravon_terms::u256::U256::from_be(&r.value), &f.amount) {
            Left::Same => row(f, true, unread),
            Left::Zero => {
                let _ = done(data, me, &f.id);
                None
            }
            Left::Other => row(f, false, unread),
        },
        Err(e) => row(f, false, Some((e.name(), e.detail()))),
    }
}

fn swap_approved(data: &str, me: &str, wires: Wires<'_>, f: Flow, unread: Option<(String, String)>) -> Option<Row> {
    approved(data, me, wires, f, unread)
}


fn judge_swap(data: &str, me: &str, wires: Wires<'_>, mut f: Flow) -> Option<Row> {
    let unread = read_sent(data, me, wires, &mut f, |_, _, _| {});
    let state_of = |f: &Flow, n: &str| step(f, n).map(|s| s.state.clone()).unwrap_or_default();
    if state_of(&f, STEP_SWAP) == LANDED {
        let _ = done(data, me, &f.id);
        return None;
    }
    if f.steps.iter().any(|s| s.state == SENT) {
        let explorer = explorer_of(&f);
        return Some(Row { flow: f, state: State::Sent, explorer, unread, ..Row::default() });
    }
    let last_open = step(&f, STEP_SWAP).is_none_or(|s| s.tx.is_empty() || s.state == FAILED);
    if started(&f) && last_open && f.steps.iter().any(|s| s.step != STEP_SWAP && s.state == LANDED) {
        return swap_approved(data, me, wires, f, unread);
    }
    let state = if state_of(&f, STEP_SWAP) == FAILED || f.steps.iter().any(|s| s.state == FAILED) { State::Failed } else { State::Signing };
    let explorer = explorer_of(&f);
    Some(Row { flow: f, state, explorer, unread, ..Row::default() })
}

fn unknown(f: Flow, why: String) -> Option<Row> {
    let explorer = explorer_of(&f);
    Some(Row { flow: f, state: State::Unknown, explorer, unread: Some((E_FLOW_UNKNOWN.to_string(), why)), resume: false })
}

fn judge_one(data: &str, me: &str, wires: Wires<'_>, proofs: Proofs<'_>, now: u64, f: Flow) -> Option<Row> {
    let Some(kind) = k7::FlowKind::of(&f.kind) else {
        let why = format!("kind {:?} was written by a newer version of this program; update it to go on with this transfer", f.kind);
        return unknown(f, why);
    };
    let mut f = f;
    if kind != k7::FlowKind::Gasless && eravon_ethbridge::steps::unsent(&f) {
        let (now_kept, known): (Vec<Flow>, Vec<Flow>) = read(data, me).unwrap_or_default().into_iter().partition(|x| x.id == f.id);
        let Some(fresh) = now_kept.into_iter().next() else { return None };
        f = fresh;
        if eravon_ethbridge::steps::unsent(&f) {
            let from = f.steps.first().map_or(f.from, |s| if s.chain == 0 { f.from } else { s.chain });
            match eravon_ethbridge::steps::settle(&Wired(wires), &Dec, &Here(wires), &f, &known, head_of(wires, from), now) {
                eravon_ethbridge::steps::Settled::Wait => {}
                eravon_ethbridge::steps::Settled::Drop => {
                    if done_unsent(data, me, &f.id) {
                        return None;
                    }
                }
                eravon_ethbridge::steps::Settled::Fill(x) => {
                    let numbered = x.clone();
                    let _ = change(data, me, &f.id, |y| {
                        if eravon_ethbridge::steps::unsent(y) {
                            *y = numbered;
                        }
                    });
                    f = x;
                }
            }
        }
    }
    let mut r = match kind {
        k7::FlowKind::Swap => judge_swap(data, me, wires, f),
        k7::FlowKind::Cctp => judge_cctp(data, me, wires, proofs, now, f),
        k7::FlowKind::EthDeposit | k7::FlowKind::TokenDeposit => judge_move(data, me, wires, now, f),
        k7::FlowKind::Gasless => crate::gasless::judge(data, me, wires, now, f),
        k7::FlowKind::EthWithdraw | k7::FlowKind::TokenWithdraw => crate::withdraw::judge(data, me, wires, now, f),
    }?;
    if matches!(r.state, State::Sent | State::ClaimSent | State::Late) && lost_step(wires, &r.flow).is_some() {
        r.state = State::Lost;
    }
    Some(r)
}


pub fn lost_step(wires: Wires<'_>, f: &Flow) -> Option<String> {
    f.steps.iter().filter(|s| s.state == SENT && !s.tx.is_empty()).find(|s| wires(if s.chain == 0 { f.from } else { s.chain }).is_ok_and(|w| eravon_cli::deskops::direct::lost(&w, &s.tx) == Ok(true))).map(|s| s.tx.clone())
}

fn block_time(w: &Wire, n: u64) -> Option<u64> {
    let (b, _) = eravon_chain::read::block_by_number(&w.t, &w.table, n).ok()?;
    quantity(b.get("timestamp"))
}

pub fn accept(f: &Flow, signed: &eravon_chain::attest::Signed) -> Result<(), String> {
    if signed.version != 2 {
        return Err(format!("证明的 cctpVersion 是 {},不是 2", signed.version));
    }
    let m = a1::cctp::message_of(&signed.message).map_err(|e| e.detail())?;
    let want = |k: &str| f.kept(k).and_then(|x| x.parse::<u32>().ok());
    if Some(m.src) != want(KEEP_SRC) || Some(m.dst) != want(KEEP_DST) {
        return Err(format!("消息的来去域 {}→{} 与记录不合", m.src, m.dst));
    }
    if !a1::order::hex_of(&m.recipient).eq_ignore_ascii_case(&f.key) {
        return Err("消息的收款人不是记录的钥".into());
    }
    if eravon_terms::u256::U256::from_be(&m.amount).to_dec() != f.amount {
        return Err("消息的金额与记录不合".into());
    }
    if !a1::order::hex_of(&m.burn_token).eq_ignore_ascii_case(&f.coin) {
        return Err("消息里被销毁的币与记录不合".into());
    }
    Ok(())
}


pub fn used_on(w: &Wire, nonce: &str) -> Result<bool, (String, String)> {
    let at = k7::protocol(w.chain_id, k7::Protocol::CctpTransmitter).ok_or_else(|| (E_FLOW_UNREAD.to_string(), format!("链 {} 没有 MessageTransmitter", w.chain_id)))?;
    let n = hex32(nonce).ok_or_else(|| (E_FLOW_UNREAD.to_string(), format!("记录里的 nonce 读不成:{nonce}")))?;
    let r = a1::chain::call_raw(&w.t, &w.table, at, &a1::cctp::used_nonces_ask(&n)).map_err(|e| (e.name(), e.detail()))?;
    a1::cctp::used_of(&r.value).map_err(|e| (e.name(), e.detail()))
}

fn keep_proof(data: &str, me: &str, id: &str, put: impl FnOnce(&mut Flow)) {
    let _ = change(data, me, id, put);
}


fn burns_scanned() -> bool {
    true
}


fn judge_cctp(data: &str, me: &str, wires: Wires<'_>, proofs: Proofs<'_>, now: u64, mut f: Flow) -> Option<Row> {
    let from_wire = wires(f.from).ok();
    let burned = |x: &mut Flow, g: &Got| {
        if x.next_at.is_none() {
            if let Some(t) = from_wire.as_ref().and_then(|w| block_time(w, g.block)) {
                x.next_at = Some(t.saturating_add(k7::CLAIM_EXPECT_SECS));
            }
        }
        x.hands = true;
        let messenger = k7::protocol(x.from, k7::Protocol::CctpMessenger).unwrap_or_default();
        if let Some(l) = g.logs.iter().find(|l| l.address.eq_ignore_ascii_case(messenger) && l.topics.first() == Some(&a1::cctp::DEPOSIT_FOR_BURN_EV.topic0())) {
            if let Ok(b) = a1::cctp::burned_of(&l.topics, &l.data) {
                x.put(KEEP_BURN_AMOUNT, &eravon_terms::u256::U256::from_be(&b.amount).to_dec());
                x.put(KEEP_BURN_DOMAIN, &b.domain.to_string());
            }
        }
    };
    let mut unread = read_sent(data, me, wires, &mut f, |x, name, g| {
        if name == STEP_BURN && g.status == 1 {
            burned(x, g);
        }
    });
    let landed_burn = step(&f, STEP_BURN).filter(|s| s.state == LANDED && !s.tx.is_empty()).map(|s| s.tx.clone());
    if let (Some(tx), Some(w), false) = (landed_burn, from_wire.as_ref(), f.hands) {
        match receipt(w, &tx) {
            Ok(Some(g)) if g.status == 1 => {
                burned(&mut f, &g);
                let (keep, next_at) = (f.keep.clone(), f.next_at);
                let _ = change(data, me, &f.id, |y| {
                    y.keep = keep;
                    y.next_at = next_at;
                    y.hands = true;
                });
            }
            Ok(_) => {}
            Err(e) => unread = Some(e),
        }
    }
    let claim = step(&f, STEP_CLAIM).cloned().unwrap_or_default();
    if claim.state == LANDED {
        let _ = done(data, me, &f.id);
        return None;
    }
    let explorer = explorer_of(&f);
    let row = |f: Flow, state: State, unread: Option<(String, String)>| Some(Row { explorer: explorer.clone(), flow: f, state, unread, resume: false });
    if !started(&f) {
        return row(f, State::Signing, unread);
    }
    if claim.state == FAILED && !claim.tx.is_empty() {
        if let Ok(w) = wires(f.to) {
            if used_on(&w, f.kept(KEEP_NONCE).unwrap_or_default()) == Ok(true) {
                let _ = done(data, me, &f.id);
                return None;
            }
        }
        return row(f, State::ClaimFailed, unread);
    }
    if claim.state == SENT {
        return row(f, State::ClaimSent, unread);
    }
    if f.steps.iter().any(|s| s.state == SENT) {
        return row(f, State::Sent, unread);
    }
    let burn = step(&f, STEP_BURN).cloned().unwrap_or_default();
    if burn.state != LANDED {
        if burn.tx.is_empty() || burn.state == FAILED {
            return approved(data, me, wires, f, unread);
        }
        return row(f, State::Sent, unread);
    }
    if proof_kept(&f) {
        return row(f, State::Claimable, unread);
    }
    let late = f.next_at.is_some_and(|t| now >= t);
    let wait = if late { State::ProofLate } else { State::AwaitProof };
    let domain = f.kept(KEEP_SRC).and_then(|x| x.parse::<u32>().ok()).unwrap_or_default();
    match proofs(f.from, domain, &burn.tx) {
        eravon_chain::attest::Attested::Ready(list) => {
            let mut why = String::new();
            for s in &list {
                match accept(&f, s) {
                    Ok(()) => {
                        let nonce = a1::cctp::message_of(&s.message).map(|m| a1::order::hex_of(&m.nonce)).unwrap_or_default();
                        if let Ok(w) = wires(f.to) {
                            if used_on(&w, &nonce) == Ok(true) {
                                let _ = done(data, me, &f.id);
                                return None;
                            }
                        }
                        let (msg, att) = (a1::order::hex_of(&s.message), a1::order::hex_of(&s.attestation));
                        let put = |x: &mut Flow| {
                            x.put(KEEP_MESSAGE, &msg);
                            x.put(KEEP_ATTESTATION, &att);
                            x.put(KEEP_NONCE, &nonce);
                        };
                        put(&mut f);
                        keep_proof(data, me, &f.id.clone(), put);
                        return row(f, State::Claimable, unread);
                    }
                    Err(w) => why = w,
                }
            }
            row(f, State::AttestDown, Some((E_FLOW_ATTEST_DOWN.to_string(), why)))
        }
        eravon_chain::attest::Attested::NotSeen | eravon_chain::attest::Attested::Pending => row(f, wait, unread.take()),
        eravon_chain::attest::Attested::Busy => row(f, State::AttestDown, Some((E_FLOW_ATTEST_DOWN.to_string(), "证明服务答请求太多,五分钟内不再问".to_string()))),
        eravon_chain::attest::Attested::Down(d) => row(f, State::AttestDown, Some((E_FLOW_ATTEST_DOWN.to_string(), d))),
    }
}

fn bridge_lane(f: &Flow) -> Option<eravon_ethbridge::judge::Way> {
    let l = k7::lane(coin_of(f), f.from, f.to)?;
    match l.way {
        k7::Way::Bridge(b) => Some(eravon_ethbridge::judge::way(b.kind, b.log, b.arrive, f.to)),
        _ => None,
    }
}

pub fn expect_secs(f: &Flow) -> u64 {
    k7::lane(coin_of(f), f.from, f.to).map_or(k7::CLAIM_EXPECT_SECS, |l| l.expect_secs)
}

fn judge_move(data: &str, me: &str, wires: Wires<'_>, now: u64, mut f: Flow) -> Option<Row> {
    use eravon_ethbridge::judge::{Arrive, Judged};
    let row = |f: Flow, state: State, unread: Option<(String, String)>| {
        let explorer = step(&f, STEP_ARRIVE).filter(|s| !s.tx.is_empty()).and_then(|s| k7::explorer_tx(f.to, &s.tx)).or_else(|| explorer_of(&f));
        Some(Row { flow: f, state, explorer, unread, resume: false })
    };
    let (chains, book) = (Wired(wires), Kept { data, me });
    if f.kind == k7::FLOW_ETH_DEPOSIT {
        return match eravon_ethbridge::judge::judge(&chains, &book, now, &mut f) {
            Judged::NoLane => {
                let why = format!("the lane {} → {} of this deposit is not in this version's lane table; update the program to go on with it", f.from, f.to);
                unknown(f, why)
            }
            Judged::Gone => None,
            Judged::At(s, u) => row(f, state_of(s), u),
        };
    }
    let Some(way) = bridge_lane(&f) else {
        let why = format!("the lane {} → {} of this deposit is not in this version's lane table; update the program to go on with it", f.from, f.to);
        return unknown(f, why);
    };
    let late = now.saturating_sub(f.began) > expect_secs(&f);
    let unread = read_sent(data, me, wires, &mut f, |_, _, _| {});
    if f.steps.iter().any(|s| s.step != STEP_DEPOSIT && s.step != STEP_ARRIVE && s.state == SENT) {
        return row(f, State::Sent, unread);
    }
    let sent_tx = step(&f, STEP_DEPOSIT).map(|s| s.tx.clone()).unwrap_or_default();
    let dep_failed = step(&f, STEP_DEPOSIT).is_some_and(|s| s.state == FAILED);
    if started(&f) && (sent_tx.is_empty() || dep_failed) {
        return approved(data, me, wires, f, unread);
    }
    if sent_tx.is_empty() {
        return row(f, State::Signing, unread);
    }
    match eravon_ethbridge::judge::arrive(&chains, &book, &mut f, way, false, late) {
        Arrive::Gone => None,
        Arrive::DepositFailed => {
            step_mut(&mut f, STEP_DEPOSIT).state = FAILED.into();
            let _ = change(data, me, &f.id.clone(), |x| step_mut(x, STEP_DEPOSIT).state = FAILED.into());
            approved(data, me, wires, f, None)
        }
        Arrive::At(s, u) => row(f, state_of(s), u),
    }
}

fn state_of(s: eravon_ethbridge::judge::State) -> State {
    use eravon_ethbridge::judge::State as S;
    match s {
        S::Signing => State::Signing,
        S::Sent => State::Sent,
        S::Late => State::Late,
        S::Arriving => State::Arriving,
        S::Unfinished => State::Unfinished,
        S::Failed => State::Failed,
    }
}

pub(crate) struct On<'a>(std::borrow::Cow<'a, Wire>);

impl Reads for On<'_> {
    fn receipt(&self, tx: &str) -> Result<Option<Got>, (String, String)> {
        receipt(&self.0, tx)
    }

    fn value(&self, tx: &str) -> Result<Option<[u8; 32]>, (String, String)> {
        let (t, _) = eravon_chain::read::transaction(&self.0.t, &self.0.table, tx).map_err(|f| (f.name().to_string(), f.detail()))?;
        Ok(t.get("value").and_then(|x| x.as_str()).and_then(|x| {
            let h = x.trim_start_matches("0x");
            a1::order::bytes_of("value", &if h.len() % 2 == 1 { format!("0{h}") } else { h.to_string() }).ok()
        }).filter(|b| b.len() <= 32).map(|b| {
            let mut w = [0u8; 32];
            w[32 - b.len()..].copy_from_slice(&b);
            w
        }))
    }

    fn logs(&self, at: &str, topics: Vec<Vec<String>>, index: usize, from: u64, to: u64) -> Result<Vec<Seen>, (String, String)> {
        let ask = eravon_chain::read::LogAsk::named(Some(at), topics, index, from, eravon_chain::seam::Upto::Block(to));
        let (l, _) = eravon_chain::read::logs_asked_whole(&self.0.t, &self.0.table, &ask).map_err(|f| (f.name().to_string(), f.detail()))?;
        Ok(l.iter().map(|l| Seen { tx: tx_of(l), data: data_of(l) }).collect())
    }
}

pub(crate) struct Wired<'a>(pub(crate) Wires<'a>);

impl Chains for Wired<'_> {
    type On = On<'static>;
    fn on(&self, chain: u64) -> Result<On<'static>, String> {
        (self.0)(chain).map(|w| On(std::borrow::Cow::Owned(w)))
    }
}

pub(crate) struct Dec;

impl Decimal for Dec {
    fn decimal(&self, word: &[u8; 32]) -> String {
        eravon_terms::u256::U256::from_be(word).to_dec()
    }
}

pub(crate) struct Kept<'a> {
    pub(crate) data: &'a str,
    pub(crate) me: &'a str,
}

impl Book for Kept<'_> {
    type X = In;
    fn flows(&self) -> Result<Vec<Flow>, (String, String)> {
        read(self.data, self.me)
    }
    fn begin(&self, f: Flow) -> Result<(), (String, String)> {
        begin(self.data, self.me, f)
    }
    fn change(&self, id: &str, f: &mut dyn FnMut(&mut Flow)) -> Result<(), String> {
        change(self.data, self.me, id, f)
    }
    fn done(&self, id: &str) -> Result<(), String> {
        done(self.data, self.me, id)
    }
    fn found(&self, name: &str, tx: &str, f: Flow) -> Result<(), (String, String)> {
        add_found(self.data, self.me, name, tx, f)
    }
}

fn tx_of(l: &In) -> String {
    l.get("transactionHash").and_then(|x| x.as_str()).unwrap_or_default().to_ascii_lowercase()
}

fn data_of(l: &In) -> Vec<u8> {
    l.get("data").and_then(|x| x.as_str()).and_then(|x| a1::order::bytes_of("data", x).ok()).unwrap_or_default()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scanned {
    pub chain: u64,
    pub kind: String,
    pub from: u64,
    pub to: u64,
    pub found: usize,
    pub added: usize,
}

impl Scanned {
    pub fn out(&self) -> Out {
        Out::O(vec![("added", Out::N(self.added as u64)), ("chain", Out::N(self.chain)), ("found", Out::N(self.found as u64)), ("fromBlock", Out::N(self.from)), ("kind", Out::S(self.kind.clone())), ("toBlock", Out::N(self.to))])
    }
}

use eravon_ethbridge::find::{key_topic, known_tx};

fn word_dec(d: &[u8], i: usize) -> String {
    eravon_ethbridge::find::word_of(d, i).map(|w| Dec.decimal(&w)).unwrap_or_default()
}

fn add_found(data: &str, me: &str, name: &str, tx: &str, f: Flow) -> Result<(), (String, String)> {
    eravon_vault::store::change_identity(data, me, |t| {
        if !t.flows.iter().any(|x| step(x, name).is_some_and(|s| s.tx.eq_ignore_ascii_case(tx))) {
            t.flows.push(f);
        }
    })
    .map_err(|e| (E_FLOW_UNSAVED.to_string(), format!("{}:{}", e.name(), e.detail())))
}

#[allow(clippy::too_many_arguments)]
pub fn cross_flow(id: &str, kind: &str, from: u64, to: u64, me: &str, coin: &str, amount: &str, spender: &str, decimals: Option<u8>, legs: &[&str], now: u64) -> Flow {
    let (last, end) = if kind == k7::FLOW_CCTP { (STEP_BURN, STEP_CLAIM) } else { (STEP_DEPOSIT, STEP_ARRIVE) };
    let get = k7::lane(Some(coin), from, to).and_then(|l| l.get).unwrap_or_default().to_ascii_lowercase();
    let mut steps: Vec<FlowStep> = legs.iter().map(|n| FlowStep { step: (*n).to_string(), chain: from, state: String::new(), tx: String::new() }).collect();
    steps.push(FlowStep { step: last.into(), chain: from, state: String::new(), tx: String::new() });
    steps.push(FlowStep { step: end.into(), chain: to, state: String::new(), tx: String::new() });
    steps[0].state = SIGNING.into();
    let mut keep = vec![(KEEP_GET.to_string(), get), (KEEP_SPENDER.to_string(), spender.to_ascii_lowercase())];
    if let Some(d) = decimals {
        keep.push((KEEP_DECIMALS.to_string(), d.to_string()));
    }
    if kind == k7::FLOW_CCTP {
        keep.push((KEEP_SRC.to_string(), k7::cctp_at(from).map(|c| c.domain).unwrap_or_default().to_string()));
        keep.push((KEEP_DST.to_string(), k7::cctp_at(to).map(|c| c.domain).unwrap_or_default().to_string()));
    }
    keep.sort();
    Flow { id: id.to_string(), kind: kind.to_string(), from, to, coin: coin.to_ascii_lowercase(), amount: amount.to_string(), key: me.to_ascii_lowercase(), steps, keep, next_at: None, hands: false, began: now, handed: false, extra: Vec::new() }
}

pub fn scan(data: &str, me: &str, wires: Wires<'_>, now: u64) -> Result<Vec<Scanned>, (String, String)> {
    mark();
    let mut out = Vec::new();
    let home = home_chains(data, me);
    let window = |w: &Wire, span: u64| -> Result<(u64, u64), (String, String)> {
        let (head, _) = eravon_chain::read::height(&w.t, &w.table).map_err(|f| (f.name().to_string(), f.detail()))?;
        Ok((head.saturating_sub(span), head))
    };
    let logs_of = |w: &Wire, addr: &str, topics: Vec<Vec<String>>, at: usize, from: u64, head: u64| -> Result<Vec<In>, (String, String)> {
        let ask = eravon_chain::read::LogAsk::named(Some(addr), topics, at, from, eravon_chain::seam::Upto::Block(head));
        eravon_chain::read::logs_asked_whole(&w.t, &w.table, &ask).map(|(l, _)| l).map_err(|f| (f.name().to_string(), f.detail()))
    };
    for from in &home {
        let Some(span) = k7::flow_scan_blocks(*from) else { continue };
        for l in lanes_from(data, me, *from) {
            let (to, coin) = (&l.to, l.coin);
            let kind = match (l.way, coin) {
                (k7::Way::Bridge(b), _) if b.kind == k7::BridgeKind::Arb => continue,
                (k7::Way::Bridge(_), None) => k7::FLOW_ETH_DEPOSIT,
                (k7::Way::Bridge(_), Some(_)) => k7::FLOW_TOKEN_DEPOSIT,
                (k7::Way::Cctp, _) => k7::FLOW_CCTP,
                (k7::Way::Withdraw, _) => continue,
            };
            let w = wires(*from).map_err(|why| (E_FLOW_UNREAD.to_string(), why))?;
            let digits = |c: &str| eravon_cli::shared::decimals_for(data, *from, Some(&w), c);
            let (start, head) = window(&w, span)?;
            let known = read(data, me)?;
            let mut found = 0;
            let mut added = 0;
            match (l.way, coin) {
                (k7::Way::Bridge(b), None) => {
                    let lane = k7eth(&l, b);
                    let on = On(std::borrow::Cow::Borrowed(&w));
                    let (n, a) = eravon_ethbridge::find::scan_lane(&on, &Wired(wires), &Kept { data, me }, &Dec, &lane, me, start, head, &known, now)?;
                    found += n;
                    added += a;
                }
                (k7::Way::Bridge(b), Some(c)) => {
                    let bridge = b.send;
                    let topics = vec![vec![a1::order::hex_of(&eravon_ethbridge::abi::ERC20_DEPOSIT_INITIATED.topic0())], vec![key_topic(c)], vec![], vec![key_topic(me)]];
                    for lg in logs_of(&w, bridge, topics, 3, start, head)? {
                        let tx = tx_of(&lg);
                        let (topics, d) = (topics_of(&lg), data_of(&lg));
                        let Some(amount) = token_deposit_of(bridge, c, me, &Logged { address: bridge, topics: &topics, data: &d }) else { continue };
                        if tx.is_empty() || known_tx(&known, STEP_DEPOSIT, &tx) {
                            continue;
                        }
                        found += 1;
                        let mut f = cross_flow(&id_of(me, now, &tx), kind, *from, *to, me, c, &amount, bridge, digits(c), &[], now);
                        step_sent(&mut f, STEP_DEPOSIT, &tx);
                        if let Some(arrive) = still_in_flight(&w, wires, &f)? {
                            step_mut(&mut f, STEP_ARRIVE).tx = arrive;
                            step_mut(&mut f, STEP_DEPOSIT).state = LANDED.into();
                            add_found(data, me, STEP_DEPOSIT, &tx, f)?;
                            added += 1;
                        }
                    }
                    let open = known.iter().any(|f| segment_open(f, *from, c, bridge));
                    if !open {
                        if let Ok(r) = a1::chain::erc20_allowance(&w.t, &w.table, c, me, bridge) {
                            let left = eravon_terms::u256::U256::from_be(&r.value);
                            if !left.is_zero() {
                                found += 1;
                                let mut f = cross_flow(&id_of(me, now, "allowance"), kind, *from, *to, me, c, &left.to_dec(), bridge, digits(c), &[STEP_APPROVE], now);
                                step_mut(&mut f, STEP_APPROVE).state = LANDED.into();
                                eravon_vault::store::change_identity(data, me, |t| t.flows.push(f)).map_err(|e| (E_FLOW_UNSAVED.to_string(), format!("{}:{}", e.name(), e.detail())))?;
                                added += 1;
                            }
                        }
                    }
                }
                (k7::Way::Cctp, Some(c)) if burns_scanned() => {
                    let Some(messenger) = k7::protocol(*from, k7::Protocol::CctpMessenger) else { continue };
                    let topics = vec![vec![a1::order::hex_of(&a1::cctp::DEPOSIT_FOR_BURN_EV.topic0())], vec![key_topic(c)], vec![key_topic(me)]];
                    for lg in logs_of(&w, messenger, topics, 2, start, head)? {
                        let tx = tx_of(&lg);
                        let (topics, d) = (topics_of(&lg), data_of(&lg));
                        let Some(amount) = burn_of(messenger, c, me, *to, &Logged { address: messenger, topics: &topics, data: &d }) else { continue };
                        if tx.is_empty() || known_tx(&known, STEP_BURN, &tx) {
                            continue;
                        }
                        found += 1;
                        let mut f = cross_flow(&id_of(me, now, &tx), kind, *from, *to, me, c, &amount, messenger, digits(c), &[], now);
                        step_sent(&mut f, STEP_BURN, &tx);
                        add_found(data, me, STEP_BURN, &tx, f)?;
                        added += 1;
                    }
                }
                _ => continue,
            }
            out.push(Scanned { chain: *from, kind: kind.to_string(), from: start, to: head, found, added });
        }
    }
    Ok(out)
}


pub fn find_tx(data: &str, me: &str, wires: Wires<'_>, chain: u64, tx: &str, now: u64) -> Result<String, (String, String)> {
    mark();
    let tx = tx.trim().to_ascii_lowercase();
    let w = wires(chain).map_err(|why| (E_FLOW_UNREAD.to_string(), why))?;
    let got = receipt(&w, &tx)?.ok_or_else(|| (E_FLOW_FIND_PENDING.to_string(), tx.clone()))?;
    let from = sender(&w, &tx)?;
    if !from.eq_ignore_ascii_case(me) {
        return Err((E_FLOW_FIND_OTHER.to_string(), format!("{tx} · {from}")));
    }
    let kind_no = || (E_FLOW_FIND_KIND.to_string(), tx.clone());
    if got.status != 1 {
        return Err(kind_no());
    }
    let known = read(data, me)?;
    if let Some(f) = known.iter().find(|f| f.steps.iter().any(|s| s.tx.eq_ignore_ascii_case(&tx))) {
        return Ok(f.id.clone());
    }
    for to in eb_targets(chain) {
        if let Some(f) = crate::withdraw::found(me, chain, to, &tx, &got, now) {
            let id = f.id.clone();
            add_found(data, me, eravon_literals::ethbridge::STEP_INITIATE, &tx, f)?;
            return Ok(id);
        }
    }
    let on = On(std::borrow::Cow::Borrowed(&w));
    let digits = |c: &str| eravon_cli::shared::decimals_for(data, chain, Some(&w), c);
    let logs: Vec<Logged<'_>> = got.logs.iter().map(|l| Logged { address: &l.address, topics: &l.topics, data: &l.data }).collect();
    for l in lanes_from(data, me, chain) {
        let f = match (l.way, l.coin) {
            (k7::Way::Bridge(b), None) => {
                let Some(f) = eravon_ethbridge::find::find_one(&on, &Dec, &k7eth(&l, b), &got, me, &tx, now)? else { continue };
                (f, STEP_DEPOSIT)
            }
            (k7::Way::Bridge(b), Some(c)) => {
                let Some(amount) = logs.iter().find_map(|x| token_deposit_of(b.send, c, me, x)) else { continue };
                let mut f = cross_flow(&id_of(me, now, &tx), k7::FLOW_TOKEN_DEPOSIT, chain, l.to, me, c, &amount, b.send, digits(c), &[], now);
                step_sent(&mut f, STEP_DEPOSIT, &tx);
                if let Some(arrive) = still_in_flight(&w, wires, &f)? {
                    step_mut(&mut f, STEP_ARRIVE).tx = arrive;
                }
                step_mut(&mut f, STEP_DEPOSIT).state = LANDED.into();
                (f, STEP_DEPOSIT)
            }
            (k7::Way::Cctp, Some(c)) => {
                let Some(messenger) = k7::protocol(chain, k7::Protocol::CctpMessenger) else { continue };
                let Some(amount) = logs.iter().find_map(|x| burn_of(messenger, c, me, l.to, x)) else { continue };
                let mut f = cross_flow(&id_of(me, now, &tx), k7::FLOW_CCTP, chain, l.to, me, c, &amount, messenger, digits(c), &[], now);
                step_sent(&mut f, STEP_BURN, &tx);
                (f, STEP_BURN)
            }
            _ => continue,
        };
        let (f, name) = f;
        let id = f.id.clone();
        add_found(data, me, name, &tx, f)?;
        return Ok(id);
    }
    Err(kind_no())
}

fn eb_targets(from: u64) -> Vec<u64> {
    eravon_literals::ethbridge::withdraw_targets(from)
}

pub struct Logged<'a> {
    pub address: &'a str,
    pub topics: &'a [[u8; 32]],
    pub data: &'a [u8],
}

fn topics_of(l: &In) -> Vec<[u8; 32]> {
    l.get("topics").and_then(|x| x.as_arr()).unwrap_or_default().iter().filter_map(|t| t.as_str().and_then(hex32)).collect()
}

fn topic_is(l: &Logged<'_>, i: usize, who: &str) -> bool {
    l.topics.get(i) == hex32(&key_topic(who)).as_ref()
}

fn home_chains(data: &str, me: &str) -> Vec<u64> {
    eravon_vault::store::home_settings(data, me).ok().flatten().map(|s| eravon_vault::chains::all_chains(&s)).unwrap_or_default()
}

pub fn lanes_from(data: &str, me: &str, from: u64) -> Vec<k7::Lane> {
    let home = home_chains(data, me);
    let mut out = Vec::new();
    for to in &home {
        for coin in std::iter::once(None).chain(k7::lane_coins(from).into_iter().map(Some)) {
            if let Some(l) = k7::lane(coin, from, *to).filter(|l| l.way != k7::Way::Withdraw) {
                out.push(l);
            }
        }
    }
    out
}

pub fn token_deposit_of(bridge: &str, coin: &str, me: &str, l: &Logged<'_>) -> Option<String> {
    let hit = l.address.eq_ignore_ascii_case(bridge) && l.topics.first() == Some(&eravon_ethbridge::abi::ERC20_DEPOSIT_INITIATED.topic0()) && topic_is(l, 1, coin) && topic_is(l, 3, me);
    hit.then(|| word_dec(l.data, 1))
}

pub fn burn_of(messenger: &str, coin: &str, me: &str, to: u64, l: &Logged<'_>) -> Option<String> {
    if !(l.address.eq_ignore_ascii_case(messenger) && l.topics.first() == Some(&a1::cctp::DEPOSIT_FOR_BURN_EV.topic0()) && topic_is(l, 1, coin) && topic_is(l, 2, me)) {
        return None;
    }
    let b = a1::cctp::burned_of(l.topics, l.data).ok()?;
    let ours = Some(b.domain) == k7::cctp_at(to).map(|x| x.domain) && b.recipient == a1::cctp::padded(me).unwrap_or_default();
    ours.then(|| eravon_terms::u256::U256::from_be(&b.amount).to_dec())
}

fn still_in_flight(w: &Wire, wires: Wires<'_>, f: &Flow) -> Result<Option<String>, (String, String)> {
    let Some(way) = bridge_lane(f) else { return Ok(None) };
    eravon_ethbridge::judge::still_in_flight(&On(std::borrow::Cow::Borrowed(w)), &Wired(wires), way, f.kind == k7::FLOW_ETH_DEPOSIT, f)
}

fn k7eth(l: &k7::Lane, b: k7::Bridge) -> eravon_literals::ethbridge::EthLane {
    eravon_literals::ethbridge::EthLane { from: l.from, to: l.to, bridge: b, expect_secs: l.expect_secs }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: &str = "0x1111111111111111111111111111111111111111";

    fn no_wire(_: u64) -> Result<Wire, String> {
        Err("no node in this test".into())
    }

    fn no_proof(_: u64, _: u32, _: &str) -> eravon_chain::attest::Attested {
        eravon_chain::attest::Attested::Down("no service in this test".into())
    }

    fn flow(kind: &str, from: u64, to: u64) -> Flow {
        Flow { id: format!("t-{kind}"), kind: kind.into(), from, to, key: ME.into(), amount: "1".into(), ..Flow::default() }
    }

    #[test]
    fn a_kind_this_version_does_not_know_is_named_and_stays_in_flight() {
        let dir = std::env::temp_dir().join(format!("flows-unknown-{}", std::process::id()));
        let r = judge_one(&dir.to_string_lossy(), ME, &no_wire, &no_proof, 0, flow("bridge-later", 1, 10)).expect("an unknown record still has a row");
        assert_eq!(r.state, State::Unknown, "victim: one whose newer record would be read as arrived and dropped");
        assert_eq!(r.unread.as_ref().map(|u| u.0.as_str()), Some(E_FLOW_UNKNOWN));
    }

    #[test]
    fn every_kind_has_its_own_judge() {
        let dir = std::env::temp_dir().join(format!("flows-kinds-{}", std::process::id()));
        for k in k7::FlowKind::ALL {
            let (from, to) = if k.withdraws() { (10, 1) } else if matches!(k, k7::FlowKind::Swap | k7::FlowKind::Gasless) { (1, 1) } else { (1, 10) };
            let r = judge_one(&dir.to_string_lossy(), ME, &no_wire, &no_proof, 0, flow(k.word(), from, to));
            assert!(r.as_ref().is_none_or(|r| r.unread.as_ref().map(|u| u.0.as_str()) != Some(E_FLOW_UNKNOWN)), "{}: a kind in the list falls to the unknown row", k.word());
        }
    }

    #[test]
    fn a_record_being_signed_here_is_left_alone_until_the_send_returns_and_no_node_means_wait() {
        signing("sg-1", true);
        {
            let _signing = signing_until_return("sg-1");
            assert!(signing_here("sg-1"), "victim: one whose deposit is ended by a second look while this process still signs it");
        }
        assert!(!signing_here("sg-1"), "victim: one whose swap stays signing for good after a send that stopped early");
        use eravon_ethbridge::steps::Unsigned;
        assert!(Here(&no_wire).pending(1, ME), "no node to ask whether a send is pending: the record waits, it is not dropped");
    }

    #[test]
    fn a_transaction_is_noted_only_on_a_record_still_kept() {
        let dir = std::env::temp_dir().join(format!("flows-held-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let data = dir.to_string_lossy().to_string();
        let got = change(&data, ME, "gone", |x| step_sent(x, STEP_DEPOSIT, "0xab"));
        assert!(got.is_err(), "victim: one whose send goes out after its record was ended, with nothing left to follow it: {got:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
