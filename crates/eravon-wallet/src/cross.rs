use eravon_cli::fault::{Fault as Cf, R as CR};
use eravon_cli::send::{Leg, Opts};
use eravon_cli::shared::{Flags, Wire};
use eravon_literals::constants as k7;
use eravon_literals::json::Out;
use eravon_standard as a1;
use eravon_terms::u256::U256;

use crate::flows::{self as fl, Proofs, Wires};
use crate::send::{Done, Sent};
use crate::tx::{self, Keep, Kind, Tag};

pub const E_FLOW_NO_LANE: &str = "E_FLOW_NO_LANE";
pub const E_FLOW_NOT_YET: &str = "E_FLOW_NOT_YET";
pub const E_FLOW_NO_FLOW: &str = "E_FLOW_NO_FLOW";
pub const E_FLOW_NOTHING_NEXT: &str = "E_FLOW_NOTHING_NEXT";
pub const E_FLOW_NOT_HELD: &str = "E_FLOW_NOT_HELD";
pub const NO_LANE_SAY: &str = "该代币暂不支持跨链,可先兑换为 USDC 再跨链";
const SENT_UNASKED: &str = "没给 --send true,故只把这一笔的字节交出来";
const SETTLE_SECS: u64 = 60;

fn p9(token: &str, why: impl Into<String>) -> Cf {
    Cf::Down { layer: "P9", token: token.to_string(), why: why.into() }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub lane: k7::Lane,
    pub kind: &'static str,
    pub spender: &'static str,
    pub last: &'static str,
}

pub fn route_of(coin: Option<&str>, from: u64, to: u64) -> CR<Route> {
    let Some(l) = k7::lane(coin, from, to) else { return Err(p9(E_FLOW_NO_LANE, NO_LANE_SAY)) };
    let gone = || p9(E_FLOW_NO_LANE, format!("链 {from} 上没有这条通道的合约"));
    match l.way {
        k7::Way::Withdraw => Err(p9(E_FLOW_NO_LANE, NO_LANE_SAY)),
        k7::Way::Cctp => Ok(Route { lane: l, kind: k7::FLOW_CCTP, spender: k7::protocol(from, k7::Protocol::CctpMessenger).ok_or_else(gone)?, last: fl::STEP_BURN }),
        k7::Way::Bridge(b) => Ok(Route { lane: l, kind: if coin.is_some() { k7::FLOW_TOKEN_DEPOSIT } else { k7::FLOW_ETH_DEPOSIT }, spender: b.send, last: fl::STEP_DEPOSIT }),
    }
}

fn last_call(r: &Route, me: &str, amount: &U256) -> CR<a1::call::Call> {
    let coin = r.lane.coin.unwrap_or_default();
    Ok(match r.lane.way {
        k7::Way::Cctp => {
            let dst = k7::cctp_at(r.lane.to).ok_or_else(|| p9(E_FLOW_NO_LANE, NO_LANE_SAY))?;
            a1::cctp::deposit_for_burn(r.spender, &amount.to_be(), dst.domain, me, coin, k7::CCTP_MIN_FINALITY)?
        }
        _ => eravon_ethbridge::abi::bridge_erc20(r.spender, coin, r.lane.get.unwrap_or_default(), &amount.to_be(), k7::DEPOSIT_MIN_GAS).map(crate::send::call_of).map_err(a1::fault::Fault::Form)?,
    })
}

fn last_cap(r: &Route) -> u64 {
    if r.kind == k7::FLOW_CCTP { k7::BURN_GAS } else { k7::TOKEN_DEPOSIT_GAS }
}

fn settle(w: &Wire, block: u64) -> CR<()> {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(SETTLE_SECS);
    loop {
        let (h, _) = eravon_chain::read::height(&w.t, &w.table)?;
        if h >= block {
            return Ok(());
        }
        if std::time::Instant::now() >= until {
            return Err(p9(fl::E_FLOW_UNREAD, format!("等了 {SETTLE_SECS} 秒,各节点共同到过的块还没到 {block},后一笔没有发")));
        }
        eravon_chain::action::after_a_beat(std::time::Duration::from_millis(200), || ());
    }
}

fn dummy_claim(transmitter: &str) -> CR<a1::call::Call> {
    Ok(a1::cctp::receive_message(transmitter, &[0x11; 376], &[0x22; 65])?)
}

pub struct ClaimFee {
    pub need: Result<U256, (String, String)>,
    pub have: Result<U256, (String, String)>,
}

pub fn claim_fee(dest: &Wire, me: &str) -> ClaimFee {
    let err = |f: Cf| (f.name().to_string(), f.detail());
    let need = (|| -> CR<U256> {
        let at = k7::protocol(dest.chain_id, k7::Protocol::CctpTransmitter).ok_or_else(|| p9(E_FLOW_NO_LANE, NO_LANE_SAY))?;
        let o = Opts { gas_limit: Some(k7::CLAIM_GAS), ..Opts::default() };
        let c = eravon_cli::send::cost(dest, me, &dummy_claim(at)?, "0", &o)?;
        Ok(U256::from_dec(&c.need).unwrap_or(U256::ZERO))
    })()
    .map_err(err);
    let have = eravon_chain::read::balance(&dest.t, &dest.table, me, "latest").map(|(b, _)| U256::from_dec(&b).unwrap_or(U256::ZERO)).map_err(|f| (f.name().to_string(), f.detail()));
    ClaimFee { need, have }
}

pub struct BridgeAsk<'a> {
    pub flags: &'a Flags,
    pub coin: String,
    pub to: u64,
    pub held: U256,
}

pub fn available(w: &Wire, me: &str, coin: &str, held: &U256) -> CR<(U256, U256)> {
    let have = U256::from_be(&a1::chain::erc20_balance(&w.t, &w.table, coin, me)?.value);
    Ok((crate::send::spendable(&have, held), have))
}

fn amount_in(k: &Keep<'_>, w: &Wire, a: &BridgeAsk<'_>) -> CR<U256> {
    let x = eravon_cli::shared::amount_flag(a.flags, "--amount", "--amount-text", || eravon_cli::shared::decimals_for(k.data, w.chain_id, Some(w), &a.coin))?.ok_or_else(|| Cf::Arg("要 --amount(或 --amount-text)".into()))?;
    let v = U256::from_dec(&x).ok_or_else(|| Cf::Arg(format!("--amount 要是十进制整数:{x}")))?;
    eravon_cli::shared::send_amount(&v, &x).map_err(|(n, d)| eravon_cli::former::p7(&n, d))?;
    Ok(v)
}

pub(crate) fn post(k: &Keep<'_>, w: &Wire, me: &str, key: &dyn Fn() -> CR<[u8; 32]>, o: &Opts, call: &a1::call::Call, tag: &Tag, note: &dyn Fn(&str) -> CR<()>) -> CR<eravon_cli::send::Delivered> {
    eravon_store::mirror::need_writable(k.data)?;
    let d = eravon_cli::send::direct_noted(key, o, w, me, call, "0", note)?;
    let _ = tx::keep(k, w, me, &call.to, &d.tx_hash, tag);
    Ok(d)
}

pub(crate) fn key_of<'a>(s: &'a eravon_vault::session::Session, signer: &'a str) -> impl Fn() -> CR<[u8; 32]> + 'a {
    move || s.own_key(signer, signer).map_err(|e| Cf::Arg(format!("{}:{}", e.name(), e.detail())))
}

pub fn held(data: &str, key: &str) -> bool {
    eravon_vault::vault::read(data).is_ok_and(|v| v.find(key).is_ok()) || (eravon_vault::records::bind(data).is_ok() && eravon_vault::records::seat_of(key).is_ok())
}

fn txs_said(txs: &[(String, String)]) -> Vec<(String, &'static str)> {
    txs.iter().map(|(_, t)| (t.clone(), "bridge")).collect()
}

#[allow(clippy::too_many_arguments)]
fn legs_out(k: &Keep<'_>, w: &Wire, s: &eravon_vault::session::Session, signer: &str, id: &str, calls: &[(&'static str, a1::call::Call)], caps: &[u64], base: &Opts, tag_of: &dyn Fn(&str) -> Tag) -> CR<Vec<(String, String)>> {
    let legs: Vec<Leg<'_>> = calls.iter().enumerate().map(|(i, (_, c))| if i == 0 { Leg::Call(c) } else { Leg::Capped(c, caps[i]) }).collect();
    let p = eravon_cli::send::plan(w, signer, &legs, base)?;
    p.afford(w.chain_id)?;
    let key = key_of(s, signer);
    let mut txs: Vec<(String, String)> = Vec::new();
    let mut after: Option<u64> = None;
    for (i, (name, c)) in calls.iter().enumerate() {
        let step = *name;
        let mut o = p.leg(i);
        if let Some(block) = after {
            let estimated = settle(w, block).and_then(|()| eravon_cli::send::limit(w, signer, c, "0"));
            match estimated {
                Ok(g) => o.gas_limit = Some(g),
                Err(e) => return Err(if txs.is_empty() { e } else { Cf::Series { sent: txs_said(&txs), stop: Box::new(e) } }),
            }
        }
        let note = |tx: &str| fl::change(k.data, signer_home(k), id, |x| fl::step_sent(x, step, tx)).map_err(|why| Cf::Io(format!("跨链的记录没记下这一笔:{why}")));
        let d = match post(k, w, signer, &key, &o, c, &tag_of(step), &note) {
            Ok(d) => d,
            Err(err) => return Err(if txs.is_empty() { err } else { Cf::Series { sent: txs_said(&txs), stop: Box::new(err) } }),
        };
        txs.push((step.to_string(), d.tx_hash.clone()));
        match d.verdict() {
            eravon_cli::send::Verdict::Reverted => {
                let _ = fl::change(k.data, signer_home(k), id, |x| fl::step_landed(x, step, false));
                return Err(Cf::Reverted { tx_hash: d.tx_hash.clone() });
            }
            _ => {
                if let Err(e) = &d.receipt {
                    return Err(e.clone());
                }
                if let Ok(Some(r)) = &d.receipt {
                    let _ = fl::change(k.data, signer_home(k), id, |x| fl::step_landed(x, step, true));
                    after = Some(r.block);
                }
            }
        }
    }
    Ok(txs)
}

fn signer_home<'a>(k: &Keep<'a>) -> &'a str {
    k.owner
}

fn txs_out(txs: &[(String, String)]) -> Out {
    Out::A(txs.iter().map(|(s, t)| Out::O(vec![("step", Out::S(s.clone())), ("tx", Out::S(t.clone()))])).collect())
}

#[allow(clippy::too_many_arguments)]
pub fn bridge_out(k: &Keep<'_>, w: &Wire, wires: Wires<'_>, proofs: Proofs<'_>, s: &eravon_vault::session::Session, me: &str, a: &BridgeAsk<'_>, now: u64, still: &dyn Fn() -> bool) -> CR<Done> {
    let coin = a1::order::addr_norm("--token", &a.coin)?;
    let r = route_of(Some(&coin), w.chain_id, a.to)?;
    let send = eravon_cli::send::asked(a.flags);
    let (avail, have) = available(w, me, &coin, &a.held)?;
    let typed = crate::send::amount_asked(a.flags).is_some();
    let amount = if !send && !typed { avail } else { amount_in(k, w, a)? };
    let live = fl::read(k.data, me).map_err(|(n, d)| p9(&n, d))?;
    if live.iter().any(|f| fl::segment_open(f, w.chain_id, &coin, r.spender)) {
        return Err(p9(crate::send::E_FLOW_IN_FLIGHT, "这枚币对这个合约还有一笔授权没走完,继续或收回授权之后再发"));
    }
    if amount.cmp_u(&avail) == std::cmp::Ordering::Greater {
        return Err(eravon_cli::former::p7("E_P7_OVER", format!("超过可用:可用 {},要跨 {}", avail.to_dec(), amount.to_dec())));
    }
    let current = U256::from_be(&a1::chain::erc20_allowance(&w.t, &w.table, &coin, me, r.spender)?.value);
    let mut calls: Vec<(&'static str, a1::call::Call)> = Vec::new();
    let mut caps: Vec<u64> = Vec::new();
    if current.cmp_u(&amount) != std::cmp::Ordering::Equal {
        if !current.is_zero() {
            calls.push((fl::STEP_APPROVE0, a1::call::erc20_approve(&coin, r.spender, &[0u8; 32])?));
            caps.push(k7::SWAP_APPROVE_GAS);
        }
        calls.push((fl::STEP_APPROVE, a1::call::erc20_approve(&coin, r.spender, &fl::approve_amount(&amount).to_be())?));
        caps.push(k7::SWAP_APPROVE_GAS);
    }
    calls.push((r.last, last_call(&r, me, &amount)?));
    caps.push(last_cap(&r));
    let approve = calls.len() > 1;
    let mut rows: Vec<(&'static str, Out)> = vec![
        ("action", Out::S("bridge".into())),
        ("allowance", Out::S(current.to_dec())),
        ("amount", Out::S(amount.to_dec())),
        ("approve", Out::B(approve)),
        ("available", Out::S(avail.to_dec())),
        ("balance", Out::S(have.to_dec())),
        ("fromChain", Out::N(w.chain_id)),
        ("get", Out::S(r.lane.get.unwrap_or_default().to_ascii_lowercase())),
        ("kind", Out::S(r.kind.to_string())),
        ("legs", Out::N(calls.len() as u64)),
        ("spender", Out::S(r.spender.to_ascii_lowercase())),
        ("toChain", Out::N(a.to)),
        ("token", Out::S(coin.clone())),
    ];
    let base = Opts::of(a.flags)?;
    if !send {
        let legs: Vec<Leg<'_>> = calls.iter().enumerate().map(|(i, (_, c))| if i == 0 { Leg::Call(c) } else { Leg::Capped(c, caps[i]) }).collect();
        match eravon_cli::send::plan(w, me, &legs, &base) {
            Ok(p) => {
                rows.push(("fee", Out::S(p.cost.need.clone())));
                rows.push(("feeCovered", Out::B(p.cost.covered())));
            }
            Err(e) => rows.push(("feeUnread", Out::O(vec![("detail", Out::S(e.detail())), ("name", Out::S(e.name().to_string()))]))),
        }
        if r.kind == k7::FLOW_CCTP {
            let pair = |x: Result<U256, (String, String)>| match x {
                Ok(v) => Out::S(v.to_dec()),
                Err((n, d)) => Out::O(vec![("detail", Out::S(d)), ("name", Out::S(n))]),
            };
            match wires(a.to) {
                Ok(dest) => {
                    let c = claim_fee(&dest, me);
                    rows.push(("claimFee", pair(c.need)));
                    rows.push(("claimHave", pair(c.have)));
                }
                Err(why) => rows.push(("claimHave", Out::O(vec![("detail", Out::S(why)), ("name", Out::S(fl::E_FLOW_UNREAD.into()))]))),
            }
        }
        rows.push(("calls", Out::A(calls.iter().map(|(n, c)| Out::O(vec![("data", Out::S(c.hex())), ("kind", Out::S((*n).to_string())), ("to", Out::S(c.to.clone()))])).collect())));
        rows.push(("sent", Out::B(false)));
        rows.push(("why", Out::S(SENT_UNASKED.into())));
        rows.extend(w.rows());
        return Ok(Done { rows, sent: None, unkept: None });
    }
    eravon_vault::session::need_open(s).map_err(eravon_cli::home::down)?;
    eravon_store::mirror::need_writable(k.data)?;
    if !still() {
        return Err(eravon_cli::former::p7(eravon_cli::former::STALE, "状态已变化,操作未执行"));
    }
    let id = fl::id_of(me, now, &amount.to_dec());
    let names: Vec<&str> = calls.iter().take(calls.len() - 1).map(|(n, _)| *n).collect();
    fl::begin(k.data, me, fl::cross_flow(&id, r.kind, w.chain_id, a.to, me, &coin, &amount.to_dec(), r.spender, eravon_cli::shared::decimals_for(k.data, w.chain_id, Some(w), &coin), &names, now)).map_err(|(n, d)| p9(&n, d))?;
    let _signing = fl::signing_until_return(&id);
    let tag_of = |step: &str| if step == r.last { Tag::moving(Kind::Deposit, "", &coin, &amount.to_dec()) } else { Tag::moving(Kind::Approve, "", &coin, if step == fl::STEP_APPROVE0 { "0" } else { "" }) };
    let txs = match legs_out(k, w, s, me, &id, &calls, &caps, &base, &tag_of) {
        Ok(t) => t,
        Err(e) => {
            let unsent = fl::read(k.data, me).ok().and_then(|l| l.into_iter().find(|x| x.id == id)).is_some_and(|x| x.steps.iter().all(|s| s.tx.is_empty()));
            if unsent {
                let _ = fl::done(k.data, me, &id);
                return Err(e);
            }
            return Err(fl::half_of(k.data, me, wires, proofs, now, &id, e));
        }
    };
    let _ = fl::judge_id(k.data, me, wires, proofs, now, &id);
    rows.push(("flow", Out::S(id)));
    let last = txs.last().map(|(_, t)| t.clone()).unwrap_or_default();
    rows.push(("txs", txs_out(&txs)));
    rows.push(("sent", Out::B(true)));
    rows.extend(w.rows());
    Ok(Done { rows, sent: Some(Sent { tx: last, amount: amount.to_dec() }), unkept: None })
}

pub(crate) fn row_rows(r: &fl::Row) -> Vec<(&'static str, Out)> {
    vec![("flow", Out::S(r.flow.id.clone())), ("nextAt", r.flow.next_at.map_or(Out::Null, Out::N)), ("state", Out::S(r.state.word().to_string()))]
}

pub(crate) fn waits(token: &str, why: String, r: &fl::Row) -> Cf {
    Cf::Waits { stop: Box::new(p9(token, why)), flow: r.flow.id.clone(), state: r.state.word().to_string(), at: r.flow.next_at }
}

#[allow(clippy::too_many_arguments)]
pub fn next_out(k: &Keep<'_>, wires: Wires<'_>, proofs: Proofs<'_>, s: &eravon_vault::session::Session, me: &str, id: &str, f: &Flags, now: u64, still: &dyn Fn() -> bool) -> CR<Done> {
    let Some(row) = fl::judge_id(k.data, me, wires, proofs, now, id).map_err(|(n, d)| p9(&n, d))? else {
        let gone = fl::read(k.data, me).map_err(|(n, d)| p9(&n, d))?.iter().all(|x| x.id != id);
        return Err(if gone { p9(E_FLOW_NO_FLOW, format!("没有这一条在途记录 {id}(已到账或已结掉)")) } else { p9(E_FLOW_NOTHING_NEXT, "这一条已了结") });
    };
    let signer = if row.flow.key.is_empty() { me.to_string() } else { row.flow.key.clone() };
    match k7::FlowKind::of(&row.flow.kind) {
        Some(k7::FlowKind::Swap | k7::FlowKind::Cctp | k7::FlowKind::EthDeposit | k7::FlowKind::TokenDeposit) => {}
        Some(k7::FlowKind::Gasless) => return crate::gasless::next_out(k, wires, s, me, &signer, &row, f, now, still),
        Some(k7::FlowKind::EthWithdraw | k7::FlowKind::TokenWithdraw) => return crate::withdraw::next_out(k, wires, s, me, &signer, &row, f, now, still),
        None => return Err(waits(fl::E_FLOW_UNKNOWN, row.unread.as_ref().map(|(_, d)| d.clone()).unwrap_or_default(), &row)),
    }
    match row.state {
        fl::State::Claimable | fl::State::ClaimFailed => claim_out(k, wires, s, me, &signer, &row, f, now, still),
        fl::State::Approved if row.resume => last_out(k, wires, proofs, s, me, &signer, &row, f, now, still),
        fl::State::AwaitProof | fl::State::ProofLate | fl::State::AttestDown => {
            let why = match &row.unread {
                Some((_, d)) if row.state == fl::State::AttestDown => format!("证明还没取到:{d}"),
                _ => "证明还没出,到了预计时刻再领".to_string(),
            };
            Err(waits(if row.state == fl::State::AttestDown { fl::E_FLOW_ATTEST_DOWN } else { E_FLOW_NOT_YET }, why, &row))
        }
        _ => Err(waits(E_FLOW_NOTHING_NEXT, format!("这一条现在是 {},没有要人做的一步", row.state.word()), &row)),
    }
}

pub(crate) fn need_held(data: &str, signer: &str) -> CR<()> {
    if held(data, signer) { Ok(()) } else { Err(p9(E_FLOW_NOT_HELD, format!("这一条要由钥 {signer} 签,本机没有这把钥"))) }
}

#[allow(clippy::too_many_arguments)]
fn last_out(k: &Keep<'_>, wires: Wires<'_>, proofs: Proofs<'_>, s: &eravon_vault::session::Session, me: &str, signer: &str, row: &fl::Row, f: &Flags, now: u64, still: &dyn Fn() -> bool) -> CR<Done> {
    let flow = &row.flow;
    let r = route_of(fl::coin_of(flow), flow.from, flow.to)?;
    let w = wires(flow.from).map_err(|why| p9(fl::E_FLOW_UNREAD, why))?;
    let amount = U256::from_dec(&flow.amount).ok_or_else(|| p9(fl::E_FLOW_UNREAD, format!("记录里的数额读不成:{}", flow.amount)))?;
    let (legs, caps) = resume_legs(&r, signer, &amount)?;
    let call = legs.last().map(|(_, c)| c.clone()).ok_or_else(|| p9(E_FLOW_NOTHING_NEXT, "这一条没有末一腿"))?;
    let mut rows: Vec<(&'static str, Out)> = vec![("action", Out::S("bridge-next".into())), ("step", Out::S(r.last.into()))];
    rows.extend(row_rows(row));
    rows.extend(eravon_cli::shared::tx_rows(&call, "0"));
    if !eravon_cli::send::asked(f) {
        rows.push(("sent", Out::B(false)));
        rows.push(("why", Out::S(SENT_UNASKED.into())));
        rows.extend(w.rows());
        return Ok(Done { rows, sent: None, unkept: None });
    }
    need_held(k.data, signer)?;
    eravon_vault::session::need_open(s).map_err(eravon_cli::home::down)?;
    eravon_store::mirror::need_writable(k.data)?;
    if !still() {
        return Err(eravon_cli::former::p7(eravon_cli::former::STALE, "状态已变化,操作未执行"));
    }
    let base = Opts::of(f)?;
    let tag = |_: &str| Tag::moving(Kind::Deposit, "", &flow.coin, &flow.amount);
    let txs = legs_out(&Keep { owner: me, ..*k }, &w, s, signer, &flow.id, &legs, &caps, &base, &tag)?;
    let _ = fl::judge_id(k.data, me, wires, proofs, now, &flow.id);
    let last = txs.last().map(|(_, t)| t.clone()).unwrap_or_default();
    rows.push(("txs", txs_out(&txs)));
    rows.push(("sent", Out::B(true)));
    rows.extend(w.rows());
    Ok(Done { rows, sent: Some(Sent { tx: last, amount: flow.amount.clone() }), unkept: None })
}

fn resume_legs(r: &Route, signer: &str, amount: &U256) -> CR<(Vec<(&'static str, a1::call::Call)>, Vec<u64>)> {
    Ok((vec![(r.last, last_call(r, signer, amount)?)], vec![last_cap(r)]))
}


fn claim_on(f: &eravon_store::settings::Flow) -> u64 {
    f.to
}


fn expired(w: &Wire, chain: u64, msg: &[u8]) -> bool {
    let Ok(m) = a1::cctp::message_of(msg) else { return false };
    let exp = U256::from_be(&m.expiration);
    if exp.is_zero() {
        return false;
    }
    let Ok((h, _)) = eravon_chain::read::height(&w.t, &w.table) else { return false };
    let at = if k7::cctp_at(chain).is_some_and(|c| c.l1_blocks) {
        let Ok((b, _)) = eravon_chain::read::block_by_number(&w.t, &w.table, h) else { return false };
        let Some(l1) = b.get("l1BlockNumber").and_then(|x| x.as_str()).and_then(|x| u64::from_str_radix(x.trim_start_matches("0x"), 16).ok()) else { return false };
        l1
    } else {
        h
    };
    U256::from_dec(&at.to_string()).is_some_and(|h| h.cmp_u(&exp) != std::cmp::Ordering::Less)
}

#[allow(clippy::too_many_arguments)]
fn claim_out(k: &Keep<'_>, wires: Wires<'_>, s: &eravon_vault::session::Session, me: &str, signer: &str, row: &fl::Row, f: &Flags, now: u64, still: &dyn Fn() -> bool) -> CR<Done> {
    let flow = row.flow.clone();
    let w = wires(claim_on(&flow)).map_err(|why| p9(fl::E_FLOW_UNREAD, why))?;
    let nonce = flow.kept(fl::KEEP_NONCE).unwrap_or_default().to_string();
    let mut rows: Vec<(&'static str, Out)> = vec![("action", Out::S("claim".into())), ("step", Out::S(fl::STEP_CLAIM.into()))];
    rows.extend(row_rows(row));
    if fl::used_on(&w, &nonce).map_err(|(n, d)| p9(&n, d))? {
        if eravon_cli::send::asked(f) {
            fl::done(k.data, me, &flow.id).map_err(|why| Cf::Io(format!("跨链的记录没删掉:{why}")))?;
        }
        rows.push(("arrived", Out::B(true)));
        rows.push(("sent", Out::B(false)));
        rows.push(("why", Out::S("这一笔已经领过(链上已记这一 nonce),记录已结掉".into())));
        rows.extend(w.rows());
        return Ok(Done { rows, sent: None, unkept: None });
    }
    let transmitter = k7::protocol(claim_on(&flow), k7::Protocol::CctpTransmitter).ok_or_else(|| p9(E_FLOW_NO_LANE, NO_LANE_SAY))?;
    let mut msg = a1::order::bytes_of("message", flow.kept(fl::KEEP_MESSAGE).unwrap_or_default())?;
    let mut att = a1::order::bytes_of("attestation", flow.kept(fl::KEEP_ATTESTATION).unwrap_or_default())?;
    if expired(&w, claim_on(&flow), &msg) {
        let host = k7::attest_host(flow.from).unwrap_or_default();
        eravon_chain::attest::reattest(&host, &nonce).map_err(|why| p9(fl::E_FLOW_ATTEST_DOWN, format!("消息已过期,要证明服务重签:{why}")))?;
        let burn = fl::step(&flow, fl::STEP_BURN).map(|x| x.tx.clone()).unwrap_or_default();
        let domain = flow.kept(fl::KEEP_SRC).and_then(|x| x.parse::<u32>().ok()).unwrap_or_default();
        let eravon_chain::attest::Attested::Ready(list) = eravon_chain::attest::fetch(&host, domain, &burn) else {
            return Err(waits(E_FLOW_NOT_YET, "消息已过期,重签还没出".into(), row));
        };
        let fresh = list.into_iter().find(|x| fl::accept(&flow, x).is_ok()).ok_or_else(|| p9(fl::E_FLOW_ATTEST_DOWN, "重签后证明服务答的消息与记录不合"))?;
        msg = fresh.message;
        att = fresh.attestation;
        let (m, a) = (a1::order::hex_of(&msg), a1::order::hex_of(&att));
        let _ = fl::change(k.data, me, &flow.id, |x| {
            x.put(fl::KEEP_MESSAGE, &m);
            x.put(fl::KEEP_ATTESTATION, &a);
        });
    }
    let call = a1::cctp::receive_message(transmitter, &msg, &att)?;
    rows.extend(eravon_cli::shared::tx_rows(&call, "0"));
    let gas = eravon_cli::send::limit(&w, signer, &call, "0")?;
    let base = Opts { gas_limit: Some(gas), ..Opts::of(f)? };
    let c = eravon_cli::send::cost(&w, signer, &call, "0", &base)?;
    rows.push(("fee", Out::S(c.need.clone())));
    if !c.covered() {
        return Err(eravon_cli::send::fee_short(w.chain_id, &c.balance, &c.need));
    }
    if !eravon_cli::send::asked(f) {
        rows.push(("sent", Out::B(false)));
        rows.push(("why", Out::S(SENT_UNASKED.into())));
        rows.extend(w.rows());
        return Ok(Done { rows, sent: None, unkept: None });
    }
    need_held(k.data, signer)?;
    eravon_vault::session::need_open(s).map_err(eravon_cli::home::down)?;
    eravon_store::mirror::need_writable(k.data)?;
    if !still() {
        return Err(eravon_cli::former::p7(eravon_cli::former::STALE, "状态已变化,操作未执行"));
    }
    let _ = fl::change(k.data, me, &flow.id, |x| {
        if let Some(st) = x.steps.iter_mut().find(|st| st.step == fl::STEP_CLAIM) {
            st.state = String::new();
            st.tx = String::new();
        }
    });
    let key = key_of(s, signer);
    let note = |tx: &str| fl::change(k.data, me, &flow.id, |x| fl::step_sent(x, fl::STEP_CLAIM, tx)).map_err(|why| Cf::Io(format!("跨链的记录没记下这一笔:{why}")));
    let d = post(&Keep { owner: me, ..*k }, &w, signer, &key, &base, &call, &Tag::moving(Kind::Deposit, "", flow.kept(fl::KEEP_GET).unwrap_or_default(), &flow.amount), &note)?;
    rows.extend(d.rows());
    match d.verdict() {
        eravon_cli::send::Verdict::Reverted => {
            if fl::used_on(&w, &nonce) == Ok(true) {
                let _ = fl::done(k.data, me, &flow.id);
            } else {
                let _ = fl::change(k.data, me, &flow.id, |x| fl::step_landed(x, fl::STEP_CLAIM, false));
            }
            Err(Cf::Reverted { tx_hash: d.tx_hash.clone() })
        }
        _ => {
            if let Err(e) = &d.receipt {
                return Err(e.clone());
            }
            if matches!(d.receipt, Ok(Some(_))) {
                let _ = fl::done(k.data, me, &flow.id);
            }
            let _ = now;
            rows.extend(w.rows());
            Ok(Done { rows, sent: Some(Sent { tx: d.tx_hash.clone(), amount: flow.amount.clone() }), unkept: None })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_usdc_address_is_routed_by_burn_and_never_as_eth() {
        let usdc = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";
        let r = route_of(Some(usdc), 1, 10).expect("a lane");
        assert_eq!((r.kind, r.last), (k7::FLOW_CCTP, fl::STEP_BURN), "victim: one who gives a USDC address and has ETH moved instead");
        assert_eq!(route_of(None, 1, 10).map(|r| r.kind), Ok(k7::FLOW_ETH_DEPOSIT));
        let usdt = route_of(Some("0xdac17f958d2ee523a2206206994597c13d831ec7"), 1, 10).expect("a lane");
        assert_eq!((usdt.kind, usdt.spender), (k7::FLOW_TOKEN_DEPOSIT, "0x99C9fc46f92E8a1c0deC1b1747d010903E884bE1"));
        let back = route_of(Some("0x94b008aa00579c1307b0ef2c499ad98a8ce58e58"), 10, 1).map(|_| ());
        assert!(back.is_err(), "the old USDT back to mainnet is a withdrawal, never a deposit route");
        let none = route_of(Some("0x6b175474e89094c44da98b954eedeac495271d0f"), 1, 10).map(|_| ()).map_err(|e| e.detail());
        assert!(none.as_ref().is_err_and(|d| d.contains(NO_LANE_SAY)));
    }

    #[test]
    fn every_new_kind_writes_only_strings_into_keep_and_reads_back_whole() {
        for (kind, coin, to) in [(k7::FLOW_CCTP, "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48", 10), (k7::FLOW_TOKEN_DEPOSIT, "0xdac17f958d2ee523a2206206994597c13d831ec7", 10)] {
            let mut f = fl::cross_flow("x1", kind, 1, to, "0x98e503f35d0a019cb0a251ad243a4ccfcf371f46", coin, "5000000", "0x28b5a0e9c621a5badaa536219b3a228c8168cf5d", Some(6), &[fl::STEP_APPROVE0, fl::STEP_APPROVE], 7);
            f.next_at = Some(1_140);
            f.hands = true;
            f.put(fl::KEEP_NONCE, "0x07");
            f.put(fl::KEEP_MESSAGE, "0x0102");
            let t = eravon_store::settings::Identity { flows: vec![f.clone()], ..Default::default() };
            let back = eravon_store::settings::Identity::open(&t.seal()).expect("a record of a new kind reads back");
            assert_eq!(back.flows, vec![f], "victim: one whose in-flight record is refused on the next read and the coins are lost from view");
        }
    }

    #[test]
    fn the_allowance_left_decides_go_on_take_back_or_forget() {
        assert_eq!(fl::left_of(&U256::from_dec("5").unwrap(), "5"), fl::Left::Same, "both keys");
        assert_eq!(fl::left_of(&U256::ZERO, "5"), fl::Left::Zero, "nothing approved: the record goes");
        assert_eq!(fl::left_of(&U256::from_dec("3").unwrap(), "5"), fl::Left::Other, "take back only");
    }

    #[test]
    fn a_proof_is_taken_only_when_it_answers_the_record() {
        let me = "0x98e503f35d0a019cb0a251ad243a4ccfcf371f46";
        let f = fl::cross_flow("x1", k7::FLOW_CCTP, 1, 10, me, "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48", "5000000", "0x28b5a0e9c621a5badaa536219b3a228c8168cf5d", Some(6), &[], 7);
        let msg = |src: u32, to: &str, amount: u64| {
            let mut m = Vec::new();
            m.extend_from_slice(&1u32.to_be_bytes());
            m.extend_from_slice(&src.to_be_bytes());
            m.extend_from_slice(&2u32.to_be_bytes());
            m.extend_from_slice(&[9u8; 32]);
            m.extend_from_slice(&[0u8; 96]);
            m.extend_from_slice(&[0u8; 8]);
            m.extend_from_slice(&1u32.to_be_bytes());
            m.extend_from_slice(&a1::cctp::padded("0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48").unwrap());
            m.extend_from_slice(&a1::cctp::padded(to).unwrap());
            m.extend_from_slice(&U256::from_dec(&amount.to_string()).unwrap().to_be());
            m.extend_from_slice(&[0u8; 128]);
            m
        };
        let signed = |m: Vec<u8>, v: i64| eravon_chain::attest::Signed { message: m, attestation: vec![1; 65], version: v };
        assert_eq!(fl::accept(&f, &signed(msg(0, me, 5_000_000), 2)), Ok(()));
        assert!(fl::accept(&f, &signed(msg(0, me, 5_000_000), 1)).is_err(), "a first-version answer is refused");
        assert!(fl::accept(&f, &signed(msg(3, me, 5_000_000), 2)).is_err(), "another source domain");
        assert!(fl::accept(&f, &signed(msg(0, "0x0000000000000000000000000000000000000001", 5_000_000), 2)).is_err(), "victim: one whose claim mints to someone else");
        assert!(fl::accept(&f, &signed(msg(0, me, 4), 2)).is_err(), "another amount");
    }
}
