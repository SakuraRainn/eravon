use eravon_cli::fault::{Fault as Cf, R as CR};
use eravon_cli::send::Opts;
use eravon_cli::shared::{Flags, Wire};
use eravon_ethbridge::withdraw::{self as wd, Proves};
use eravon_literals::constants as k7;
use eravon_literals::ethbridge as eb;
use eravon_literals::json::{In, Out};
use eravon_standard as a1;
use eravon_store::settings::Flow;
use eravon_terms::u256::U256;

use crate::flows::{self as fl, Ring, Row, State, Wires};
use crate::send::Done;
use crate::tx::{self, Keep, Kind, Tag};

pub use eravon_ethbridge::steps::{E_FLOW_CLAIM_FAILS, E_FLOW_L1_CODE, E_FLOW_L1_SHORT, E_FLOW_USDT0};
use eravon_ethbridge::steps::{self as ws, Judged};
pub const NAMES: [&str; 7] = [E_FLOW_L1_SHORT, E_FLOW_USDT0, E_FLOW_CLAIM_FAILS, E_FLOW_L1_CODE, wd::E_FLOW_PROOF_UNREAD, wd::E_FLOW_PROOF_BAD, wd::E_FLOW_GAME_TYPE];

fn p9(token: &str, why: impl Into<String>) -> Cf {
    Cf::Down { layer: "P9", token: token.to_string(), why: why.into() }
}

fn said(e: (String, String)) -> Cf {
    p9(&e.0, e.1)
}

pub struct Pv<'a> {
    pub l1: Result<&'a Wire, String>,
    pub l2: &'a Wire,
}

impl Pv<'_> {
    fn one(&self) -> Result<&Wire, (String, String)> {
        self.l1.clone().map_err(|why| (fl::E_FLOW_UNREAD.to_string(), why))
    }
}

fn unread(e: impl std::fmt::Display) -> (String, String) {
    (wd::E_FLOW_PROOF_UNREAD.to_string(), e.to_string())
}

fn hex_list(v: Option<&In>) -> Vec<Vec<u8>> {
    v.and_then(In::as_arr).unwrap_or_default().iter().filter_map(|x| x.as_str().and_then(|h| a1::order::bytes_of("proof", h).ok())).collect()
}

impl Proves for Pv<'_> {
    fn l1_call(&self, at: &str, data: &[u8]) -> Result<Vec<u8>, (String, String)> {
        a1::chain::call_raw(&self.one()?.t, &self.one()?.table, at, data).map(|r| r.value).map_err(|e| (e.name(), e.detail()))
    }

    fn l1_answer(&self, at: &str, data: &[u8]) -> Result<Option<Vec<u8>>, (String, String)> {
        match a1::chain::call_raw(&self.one()?.t, &self.one()?.table, at, data) {
            Ok(r) => Ok(Some(r.value)),
            Err(e) if e.name() == eravon_chain::fault::Fault::Execution(String::new()).name() => Ok(None),
            Err(e) => Err((e.name(), e.detail())),
        }
    }

    fn l1_now(&self) -> Result<u64, (String, String)> {
        a1::precheck::chain_now(&self.one()?.t, &self.one()?.table).map_err(|e| (e.name(), e.detail()))
    }

    fn l2_head(&self) -> Result<u64, (String, String)> {
        eravon_chain::clock::now(&self.l2.t, &self.l2.table).map(|(n, _)| n.block).map_err(|f| unread(f.detail()))
    }

    fn l2_header(&self, n: u64) -> Result<(Vec<(String, String)>, [u8; 32]), (String, String)> {
        let (b, _) = eravon_chain::read::block_by_number(&self.l2.t, &self.l2.table, n).map_err(|f| unread(f.detail()))?;
        let hash: [u8; 32] = b.get("hash").and_then(In::as_str).and_then(|h| a1::order::bytes_of("hash", h).ok()).and_then(|v| v.try_into().ok()).ok_or_else(|| unread(format!("block {n} has no hash")))?;
        let fields = eravon_chain::ahead::HEADER_FIELDS.iter().filter_map(|k| b.get(k).and_then(In::as_str).map(|v| ((*k).to_string(), v.to_string()))).collect();
        Ok((fields, hash))
    }

    fn l2_proof(&self, addr: &str, slot: &[u8; 32], n: u64) -> Result<(Vec<Vec<u8>>, Vec<Vec<u8>>), (String, String)> {
        let mut said = Vec::new();
        for row in &self.l2.table.list {
            let mut one = self.l2.table.clone();
            one.list = vec![row.clone()];
            match eravon_chain::read::storage_proof(&self.l2.t, &one, addr, &a1::order::hex_of(slot), n) {
                Ok((v, _)) => {
                    let storage = v.get("storageProof").and_then(In::as_arr).and_then(|a| a.first()).map(|x| hex_list(x.get("proof"))).unwrap_or_default();
                    let account = hex_list(v.get("accountProof"));
                    if !account.is_empty() {
                        return Ok((account, storage));
                    }
                    said.push(format!("{}: no account proof", eravon_chain::seam::NodeAt::new(row.clone()).said()));
                }
                Err(f) => said.push(f.detail()),
            }
        }
        Err(unread(format!("no node gave a proof for block {n} ({}); a node that keeps proofs this old is needed", said.join("; "))))
    }

    fn l1_cost(&self, gas: u64) -> Result<u128, (String, String)> {
        let (p, _) = eravon_chain::gas::price(&self.one()?.t, &self.one()?.table).map_err(|f| (f.name().to_string(), f.detail()))?;
        let price = U256::from_dec(&p).ok_or_else(|| unread(format!("gas price {p} is not a whole number")))?;
        let need = price.mul_wide(&U256::from_u64(gas));
        Ok(U256([need.0[0], need.0[1], need.0[2], need.0[3]]).to_dec().parse::<u128>().unwrap_or(u128::MAX))
    }

    fn l1_balance(&self, who: &str) -> Result<u128, (String, String)> {
        let (b, _) = eravon_chain::read::balance(&self.one()?.t, &self.one()?.table, who, "latest").map_err(|f| (f.name().to_string(), f.detail()))?;
        Ok(b.parse::<u128>().unwrap_or(0))
    }

    fn l1_code(&self, who: &str) -> Result<bool, (String, String)> {
        a1::chain::has_code(&self.one()?.t, &self.one()?.table, who).map_err(|e| (e.name(), e.detail()))
    }

    fn l1_limit(&self, from: &str, call: &eravon_ethbridge::abi::Call) -> Result<Result<u64, String>, (String, String)> {
        match eravon_cli::send::limit(self.one()?, from, &crate::send::call_of(call.clone()), "0") {
            Ok(g) => Ok(Ok(g)),
            Err(Cf::Down { token, why, .. }) if token == eravon_chain::fault::Fault::Execution(String::new()).name() => Ok(Err(why)),
            Err(Cf::Down { token, why, .. }) => Err((token, why)),
            Err(e) => Err((e.name().to_string(), e.detail())),
        }
    }
}

pub fn found(me: &str, from: u64, to: u64, tx: &str, got: &eravon_ethbridge::host::Receipt, now: u64) -> Option<Flow> {
    ws::found(&fl::Dec, me, from, to, tx, got, now)
}

pub fn lane_for(from: u64, to: u64) -> Option<eb::WithdrawLane> {
    eb::withdraw_lane(from, to)
}

pub fn goes_back(coin: Option<&str>, from: u64, to: u64) -> bool {
    lane_for(from, to).is_some() && coin.is_none_or(|c| c.eq_ignore_ascii_case(k7::OP_OLD_USDT) || c.eq_ignore_ascii_case(k7::OP_USDT0))
}

#[allow(clippy::too_many_arguments)]
pub fn withdraw_out(k: &Keep<'_>, wires: Wires<'_>, s: &eravon_vault::session::Session, me: &str, from: u64, to: u64, coin: Option<&str>, f: &Flags, now: u64, still: &dyn Fn() -> bool) -> CR<Done> {
    let lane = lane_for(from, to).ok_or_else(|| p9(crate::cross::E_FLOW_NO_LANE, crate::cross::NO_LANE_SAY))?;
    if coin.is_some_and(|c| c.eq_ignore_ascii_case(k7::OP_USDT0)) {
        return Err(p9(E_FLOW_USDT0, "USD₮0 does not go back to mainnet over the OP bridge"));
    }
    if coin.is_some_and(|c| !c.eq_ignore_ascii_case(k7::OP_OLD_USDT)) {
        return Err(p9(crate::cross::E_FLOW_NO_LANE, crate::cross::NO_LANE_SAY));
    }
    let l2 = wires(from).map_err(|why| p9(fl::E_FLOW_UNREAD, why))?;
    let l1 = wires(to).map_err(|why| p9(fl::E_FLOW_UNREAD, why))?;
    let checked = ws::check(&Pv { l1: Ok(&l1), l2: &l2 }, &lane, me, coin.is_some()).map_err(said)?;
    let mut rows: Vec<(&'static str, Out)> = vec![("action", Out::S("withdraw".into())), ("fromChain", Out::N(from)), ("toChain", Out::N(to)), ("l1Need", Out::S(checked.need.to_string())), ("l1Have", Out::S(checked.have.to_string()))];
    rows.push(("claimAfter", Out::N(checked.claim_after)));
    let (call, value, amount, kind) = match coin {
        None => {
            let call = crate::send::call_of(wd::initiate_call(&lane, me, eb::WITHDRAW_MIN_GAS).map_err(a1::fault::Fault::Form)?);
            let e = crate::send::eth_out(&l2, me, f, &call)?;
            let v = e.want.to_dec();
            (call, v.clone(), v, k7::FLOW_ETH_WITHDRAW)
        }
        Some(c) => {
            let d = || eravon_cli::shared::decimals_for(k.data, from, Some(&l2), c);
            let x = eravon_cli::shared::amount_flag(f, "--amount", "--amount-text", d)?.ok_or_else(|| Cf::Arg("--amount (or --amount-text) is needed".into()))?;
            let a = U256::from_dec(&x).ok_or_else(|| Cf::Arg(format!("--amount takes a whole number: {x}")))?;
            let held = U256::from_be(&a1::chain::erc20_balance(&l2.t, &l2.table, c, me)?.value);
            if a.is_zero() || a.cmp_u(&held) == std::cmp::Ordering::Greater {
                return Err(eravon_cli::former::p7("E_P7_OVER", format!("over what can be used: {} available, {} asked", held.to_dec(), a.to_dec())));
            }
            (crate::send::call_of(wd::token_call(&lane, c, &a.to_be(), eb::WITHDRAW_MIN_GAS).map_err(a1::fault::Fault::Form)?), "0".to_string(), a.to_dec(), k7::FLOW_TOKEN_WITHDRAW)
        }
    };
    rows.extend(eravon_cli::shared::tx_rows(&call, &value));
    if !eravon_cli::send::asked(f) {
        rows.push(("sent", Out::B(false)));
        rows.push(("why", Out::S("no --send true; only the transaction is shown".into())));
        rows.extend(l2.rows());
        return Ok(Done { rows, sent: None, unkept: None });
    }
    eravon_vault::session::need_open(s).map_err(eravon_cli::home::down)?;
    eravon_store::mirror::need_writable(k.data)?;
    if !still() {
        return Err(eravon_cli::former::p7(eravon_cli::former::STALE, "the state changed; nothing was sent"));
    }
    let o = Opts::of(f)?;
    let id = fl::id_of(me, now, &amount);
    let key = crate::cross::key_of(s, me);
    let sender = crate::send::Direct { key: &key, o: &o, w: &l2, me };
    let book = fl::Kept { data: k.data, me };
    let _signing = fl::signing_until_return(&id);
    let d = match eravon_ethbridge::deposit::send_step(&book, &sender, eb::withdraw(&id, kind, from, to, me, coin.unwrap_or(k7::FLOW_COIN_NATIVE), &amount, now), eb::STEP_INITIATE, &crate::send::component_call(&call), &value) {
        Ok(d) => d,
        Err(eravon_ethbridge::deposit::Failed::Unsaved((n, d))) => return Err(p9(&n, d)),
        Err(eravon_ethbridge::deposit::Failed::Send(e)) => return Err(e),
    };
    let unkept = tx::keep(k, &l2, me, &call.to, &d.tx_hash, &Tag::moving(Kind::Withdraw, "", coin.unwrap_or_default(), &amount)).err();
    rows.extend(d.rows());
    rows.push(("flow", Out::S(id.clone())));
    if let eravon_cli::send::Verdict::Reverted = d.verdict() {
        let _ = fl::change(k.data, me, &id, |x| fl::step_landed(x, eb::STEP_INITIATE, false));
        return Err(Cf::Reverted { tx_hash: d.tx_hash.clone() });
    }
    rows.extend(l2.rows());
    Ok(Done { rows, sent: Some(crate::send::Sent { tx: d.tx_hash.clone(), amount }), unkept })
}

pub fn rings(f: &Flow) -> Vec<Ring> {
    use eravon_vault::lang::Key;
    let unsent = |n: &str| fl::step(f, n).is_none_or(|s| s.tx.is_empty() || s.state == fl::FAILED);
    let mut out = Vec::new();
    if f.kept(eb::KEEP_PROVEN_AT).is_none() && unsent(eb::STEP_PROVE) {
        if let Some(at) = f.kept(eb::KEEP_PROVABLE_AT).and_then(|x| x.parse().ok()) {
            out.push(Ring { step: eb::STEP_PROVE, at, firm: true, say: Key::NoteProve, soon: Key::NoteProveSoon });
        }
    }
    if f.kept(eb::KEEP_PROVEN_AT).is_some() && unsent(eb::STEP_FINALIZE) {
        if let Some(at) = f.next_at {
            out.push(Ring { step: eb::STEP_FINALIZE, at, firm: true, say: Key::NoteClaim, soon: Key::NoteClaimSoon });
        }
    }
    out
}

fn row(f: Flow, state: State, unread: Option<(String, String)>) -> Option<Row> {
    let explorer = f.steps.iter().rev().find(|s| !s.tx.is_empty()).and_then(|s| k7::explorer_tx(s.chain, &s.tx));
    Some(Row { flow: f, state, explorer, unread, resume: false })
}

pub fn judge(data: &str, me: &str, wires: Wires<'_>, now: u64, mut f: Flow) -> Option<Row> {
    let l2 = match wires(f.from) {
        Ok(w) => w,
        Err(e) => {
            let state = if ws::unsent(&f) { State::Signing } else { State::Sent };
            return row(f, state, Some((fl::E_FLOW_UNREAD.to_string(), e)));
        }
    };
    let l1 = wires(f.to);
    let p = Pv { l1: l1.as_ref().map_err(String::clone), l2: &l2 };
    let book = fl::Kept { data, me };
    match ws::judge(&p, &fl::Wired(wires), &book, now, &mut f) {
        Judged::NoLane => row(f, State::Unknown, Some((fl::E_FLOW_UNKNOWN.to_string(), "this withdrawal's lane is not in this version's table".into()))),
        Judged::Gone => None,
        Judged::At(s, unread) => row(f, state_of(s), unread),
    }
}

fn state_of(s: ws::State) -> State {
    match s {
        ws::State::Signing => State::Signing,
        ws::State::Sent => State::Sent,
        ws::State::Failed => State::Failed,
        ws::State::AwaitGame => State::AwaitGame,
        ws::State::Provable => State::Provable,
        ws::State::Reprove => State::Reprove,
        ws::State::Proven => State::Proven,
        ws::State::ClaimSent => State::ClaimSent,
        ws::State::Finalizable => State::Finalizable,
    }
}

fn step_of(s: &State) -> Option<ws::State> {
    Some(match s {
        State::Provable => ws::State::Provable,
        State::Reprove => ws::State::Reprove,
        State::Finalizable => ws::State::Finalizable,
        _ => return None,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn next_out(k: &Keep<'_>, wires: Wires<'_>, s: &eravon_vault::session::Session, me: &str, signer: &str, r: &Row, flags: &Flags, now: u64, still: &dyn Fn() -> bool) -> CR<Done> {
    lane_for(r.flow.from, r.flow.to).ok_or_else(|| p9(crate::cross::E_FLOW_NO_LANE, crate::cross::NO_LANE_SAY))?;
    let (step, kind) = match r.state {
        State::Provable | State::Reprove => (eb::STEP_PROVE, Kind::Prove),
        State::Finalizable => (eb::STEP_FINALIZE, Kind::Finalize),
        State::AwaitGame => return Err(crate::cross::waits(crate::cross::E_FLOW_NOT_YET, "no game covers this withdrawal yet; it can be proven once one does".into(), r)),
        State::Proven => return Err(crate::cross::waits(crate::cross::E_FLOW_NOT_YET, format!("proven; the claim opens at {}", r.flow.next_at.unwrap_or_default()), r)),
        _ => return Err(crate::cross::waits(crate::cross::E_FLOW_NOTHING_NEXT, format!("this withdrawal is {}; nothing waits for a hand", r.state.word()), r)),
    };
    let l1 = wires(r.flow.to).map_err(|why| p9(fl::E_FLOW_UNREAD, why))?;
    let l2 = wires(r.flow.from).map_err(|why| p9(fl::E_FLOW_UNREAD, why))?;
    let p = Pv { l1: Ok(&l1), l2: &l2 };
    let mut flow = r.flow.clone();
    let book = fl::Kept { data: k.data, me };
    let at = step_of(&r.state).ok_or_else(|| p9(crate::cross::E_FLOW_NOTHING_NEXT, "nothing waits for a hand"))?;
    let next = ws::next(&p, &book, &mut flow, at, signer).map_err(|(n, d)| if n == ws::E_FLOW_NOT_YET { crate::cross::waits(crate::cross::E_FLOW_NOT_YET, d, r) } else { p9(&n, d) })?;
    let (call, floor) = (crate::send::call_of(next.call.clone()), next.floor);
    let mut rows: Vec<(&'static str, Out)> = vec![("action", Out::S(format!("withdraw-{step}"))), ("step", Out::S(step.into()))];
    rows.extend(crate::cross::row_rows(r));
    rows.extend(eravon_cli::shared::tx_rows(&call, "0"));
    let gas = eravon_cli::send::limit(&l1, signer, &call, "0")?.max(floor);
    let base = Opts { gas_limit: Some(gas), ..Opts::of(flags)? };
    let c = eravon_cli::send::cost(&l1, signer, &call, "0", &base)?;
    rows.push(("fee", Out::S(c.need.clone())));
    if !c.covered() {
        return Err(eravon_cli::send::fee_short(l1.chain_id, &c.balance, &c.need));
    }
    if !eravon_cli::send::asked(flags) {
        rows.push(("sent", Out::B(false)));
        rows.extend(l1.rows());
        return Ok(Done { rows, sent: None, unkept: None });
    }
    crate::cross::need_held(k.data, signer)?;
    eravon_vault::session::need_open(s).map_err(eravon_cli::home::down)?;
    if !still() {
        return Err(eravon_cli::former::p7(eravon_cli::former::STALE, "the state changed; nothing was sent"));
    }
    let id = r.flow.id.clone();
    ws::opened(&book, &id, step);
    let key = crate::cross::key_of(s, signer);
    let note = |tx: &str| fl::change(k.data, me, &id, |x| fl::step_sent(x, step, tx)).map_err(|why| Cf::Io(format!("the record did not take the transaction: {why}")));
    let d = crate::cross::post(&Keep { owner: me, ..*k }, &l1, signer, &key, &base, &call, &Tag::moving(kind, "", "", &r.flow.amount), &note)?;
    rows.extend(d.rows());
    let _ = now;
    if let eravon_cli::send::Verdict::Reverted = d.verdict() {
        let _ = fl::change(k.data, me, &id, |x| fl::step_landed(x, step, false));
        return Err(Cf::Reverted { tx_hash: d.tx_hash.clone() });
    }
    rows.extend(l1.rows());
    Ok(Done { rows, sent: Some(crate::send::Sent { tx: d.tx_hash.clone(), amount: r.flow.amount.clone() }), unkept: None })
}
