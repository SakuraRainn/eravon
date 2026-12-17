use eravon_cli::fault::{Fault as Cf, R as CR};
use eravon_cli::send::{Leg, Opts, Via};
use eravon_cli::shared::{Flags, Wire};
use eravon_literals::constants::{self as k7, Protocol};
use eravon_literals::json::Out;
use eravon_standard as a1;
use eravon_terms::u256::U256;

use crate::fault::{Fault, R};
use crate::send::{Done, Sent};
use crate::tx::{self, Keep, Kind, Tag};

pub const E_SWAP_NO_CONTRACT: &str = "E_SWAP_NO_CONTRACT";
pub const E_SWAP_NO_WETH: &str = "E_SWAP_NO_WETH";
pub const E_SWAP_NO_POOL: &str = "E_SWAP_NO_POOL";
pub const E_SWAP_UNREAD: &str = "E_SWAP_UNREAD";
pub const E_SWAP_SAME: &str = "E_SWAP_SAME";
pub const E_SWAP_IN_FLIGHT: &str = "E_SWAP_IN_FLIGHT";
pub const E_SWAP_TIER: &str = "E_SWAP_TIER";
pub const E_SWAP_MOVED: &str = "E_SWAP_MOVED";
pub const E_SWAP_NO_PERMIT: &str = "E_SWAP_NO_PERMIT";
pub const E_SWAP_NO_PRIVATE: &str = "E_SWAP_NO_PRIVATE";
pub const E_SWAP_OVER: &str = "E_SWAP_OVER";
pub const E_UNWRAP_FEE: &str = "E_UNWRAP_FEE";

pub const VIA_TABLE: &str = "table";
const SENT_UNASKED: &str = "没给 --send true,故只把这一笔的字节交出来";
const PERMIT_UNSIGNED: &str = "该币使用签名授权,签名仅在发送时生成;未加 --send true 时不返回兑换交易的字节";

fn p9(token: &str, why: impl Into<String>) -> Cf {
    Cf::Down { layer: "P9", token: token.to_string(), why: why.into() }
}

fn mark() {
    eravon_literals::trace::mark(eravon_literals::trace::Feature::P9);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Wrap,
    Unwrap,
    Pool,
    Same,
    NoContract,
    NoWeth,
}

impl Route {
    pub const fn word(self) -> &'static str {
        match self {
            Route::Wrap => "wrap",
            Route::Unwrap => "unwrap",
            Route::Pool => "pool",
            Route::Same => "same",
            Route::NoContract => "no-contract",
            Route::NoWeth => "no-weth",
        }
    }

    pub const fn refusal(self) -> Option<&'static str> {
        match self {
            Route::Same => Some(E_SWAP_SAME),
            Route::NoContract => Some(E_SWAP_NO_CONTRACT),
            Route::NoWeth => Some(E_SWAP_NO_WETH),
            Route::Wrap | Route::Unwrap | Route::Pool => None,
        }
    }
}

pub fn wrap_pair(chain: u64, unwrap: bool) -> Result<(Option<String>, Option<String>), Route> {
    let w = k7::weth(chain).map(str::to_ascii_lowercase).ok_or(Route::NoWeth)?;
    Ok(if unwrap { (Some(w), None) } else { (None, Some(w)) })
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

pub fn route(chain: u64, pay: Option<&str>, get: Option<&str>) -> Route {
    let weth = k7::weth(chain);
    let is_weth = |c: Option<&str>| c.zip(weth).is_some_and(|(a, b)| same(a, b));
    match (pay, get) {
        (None, None) => Route::Same,
        (Some(a), Some(b)) if same(a, b) => Route::Same,
        (None, g) if is_weth(g) => Route::Wrap,
        (p, None) if is_weth(p) => Route::Unwrap,
        _ if k7::swap_at(chain).is_some() => Route::Pool,
        _ if weth.is_none() && k7::network_of(chain).is_none() => Route::NoContract,
        (None, _) | (_, None) if weth.is_none() => Route::NoWeth,
        _ => Route::NoContract,
    }
}


pub fn coin_of(s: Option<&str>) -> CR<Option<String>> {
    match s.map(str::trim).filter(|x| !x.is_empty()) {
        None => Ok(None),
        Some(x) => Ok(Some(eravon_vault::payout::accept(x).map_err(|e| Cf::Arg(format!("币只收地址:{}", e.detail())))?.to_ascii_lowercase())),
    }
}

pub fn coin_key(c: Option<&str>) -> String {
    c.map_or_else(|| k7::FLOW_COIN_NATIVE.to_string(), str::to_ascii_lowercase)
}

pub fn coin_back(k: &str) -> Option<String> {
    (k != k7::FLOW_COIN_NATIVE && !k.is_empty()).then(|| k.to_ascii_lowercase())
}

pub fn slippage_of(given: Option<u64>) -> CR<u32> {
    let v = given.unwrap_or(u64::from(k7::SLIPPAGE_DEFAULT_BPS));
    k7::SLIPPAGE_BPS.iter().copied().find(|x| u64::from(*x) == v).ok_or_else(|| p9(E_SWAP_TIER, format!("--slippage-bps 只收 {:?},给的是 {v}", k7::SLIPPAGE_BPS)))
}

pub fn minutes_of(given: Option<u64>) -> CR<u32> {
    let v = given.unwrap_or(u64::from(k7::DEADLINE_DEFAULT_MINS));
    k7::DEADLINE_MINS.iter().copied().find(|x| u64::from(*x) == v).ok_or_else(|| p9(E_SWAP_TIER, format!("--deadline-mins 只收 {:?},给的是 {v}", k7::DEADLINE_MINS)))
}

pub fn min_out(out: &U256, bps: u32) -> U256 {
    out.mul_div_small(u64::from(10_000u32.saturating_sub(bps)), 10_000).unwrap_or(U256::ZERO)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Way {
    None,
    Permit,
    Approve { reset: bool },
}

impl Way {
    pub const fn word(&self) -> &'static str {
        match self {
            Way::None => "none",
            Way::Permit => "permit",
            Way::Approve { .. } => "approve",
        }
    }

    pub const fn legs(&self) -> usize {
        match self {
            Way::None | Way::Permit => 1,
            Way::Approve { reset: false } => 2,
            Way::Approve { reset: true } => 3,
        }
    }

    pub const fn reset(&self) -> bool {
        matches!(self, Way::Approve { reset: true })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Private {
    Row(String),
    Gone(&'static str),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quote {
    pub chain: u64,
    pub route: Route,
    pub pay: Option<String>,
    pub get: Option<String>,
    pub amount: U256,
    pub fee: u32,
    pub out: U256,
    pub gas: u64,
    pub impact_bps: Option<u32>,
    pub way: Way,
    pub spender: String,
    pub allowance: U256,
    pub private: Option<Private>,
    pub fee_need: Result<U256, (String, String)>,
    pub agreement: &'static str,
}

impl Quote {
    pub fn legs(&self) -> usize {
        match self.route {
            Route::Pool => self.way.legs(),
            _ => 1,
        }
    }

    pub fn min_out(&self, bps: u32) -> U256 {
        match self.route {
            Route::Pool => min_out(&self.out, bps),
            _ => self.out,
        }
    }

    pub fn out(&self, bps: u32) -> Out {
        let s = |x: String| Out::S(x);
        let fee = match &self.fee_need {
            Ok(v) => Out::S(v.to_dec()),
            Err((n, d)) => Out::O(vec![("detail", s(d.clone())), ("name", s(n.clone()))]),
        };
        let via = match &self.private {
            None => Out::S(VIA_TABLE.to_string()),
            Some(Private::Row(r)) => Out::O(vec![("node", s(r.clone()))]),
            Some(Private::Gone(h)) => Out::O(vec![("gone", s((*h).to_string()))]),
        };
        Out::O(vec![
            ("agreement", s(self.agreement.to_string())),
            ("amount", s(self.amount.to_dec())),
            ("approval", self.approval()),
            ("chainId", Out::N(self.chain)),
            ("feeNeed", fee),
            ("feeTier", Out::N(u64::from(self.fee))),
            ("from", s(coin_key(self.pay.as_deref()))),
            ("gasEstimate", Out::N(self.gas)),
            ("impactBps", self.impact_bps.map_or(Out::Null, |b| Out::N(u64::from(b)))),
            ("legs", Out::N(self.legs() as u64)),
            ("minOut", s(self.min_out(bps).to_dec())),
            ("out", s(self.out.to_dec())),
            ("route", s(self.route.word().to_string())),
            ("slippageBps", Out::N(u64::from(bps))),
            ("to", s(coin_key(self.get.as_deref()))),
            ("via", via),
        ])
    }

    pub fn approval(&self) -> Out {
        let s = |x: String| Out::S(x);
        Out::O(vec![
            ("amount", s(if matches!(self.way, Way::None) { "0".to_string() } else { self.amount.to_dec() })),
            ("current", s(self.allowance.to_dec())),
            ("method", s(self.way.word().to_string())),
            ("reset", Out::B(self.way.reset())),
            ("spender", s(self.spender.clone())),
            ("token", s(coin_key(self.pay.as_deref()))),
        ])
    }
}

fn pool_token(chain: u64, c: Option<&str>) -> CR<String> {
    match c {
        Some(x) => Ok(x.to_ascii_lowercase()),
        None => k7::weth(chain).map(str::to_ascii_lowercase).ok_or_else(|| p9(E_SWAP_NO_WETH, format!("链 {chain} 没有 WETH"))),
    }
}

fn contract(chain: u64, kind: Protocol) -> CR<&'static str> {
    k7::protocol(chain, kind).ok_or_else(|| p9(E_SWAP_NO_CONTRACT, format!("链 {chain} 没有预置的兑换合约")))
}

fn ratio(x: &U256) -> f64 {
    x.to_dec().parse::<f64>().unwrap_or(0.0)
}

pub fn impact_bps(amount: &U256, out: &U256, probe: &U256, probe_out: &U256) -> Option<u32> {
    let (a, o, p, po) = (ratio(amount), ratio(out), ratio(probe), ratio(probe_out));
    if a <= 0.0 || p <= 0.0 || po <= 0.0 {
        return None;
    }
    let lost = 1.0 - (o / a) / (po / p);
    Some((lost.max(0.0) * 10_000.0).round().min(10_000.0) as u32)
}

struct Tier {
    fee: u32,
    out: U256,
    gas: u64,
    probe_out: Option<U256>,
}

fn answered(b: Option<&Vec<u8>>) -> Option<(U256, u64)> {
    let (amount, gas) = a1::call::uni_quoted(b?).ok()?;
    let v = U256::from_be(&amount);
    (!v.is_zero()).then_some((v, gas))
}

fn tiers(w: &Wire, quoter: &str, tin: &str, tout: &str, amount: &U256, probe: &U256, fees: &[u32]) -> CR<(Vec<Tier>, &'static str)> {
    let mut calls = Vec::new();
    for fee in fees {
        for a in [amount, probe] {
            let c = a1::call::uni_quote(quoter, &a1::call::Single { token_in: tin.to_string(), token_out: tout.to_string(), fee: *fee, amount_in: a.to_be() })?;
            calls.push(a1::multi::Ask { to: c.to, data: c.data });
        }
    }
    let unread = |e: String| p9(E_SWAP_UNREAD, format!("读不到报价:{e}"));
    let (answers, agreement) = match a1::multi::read(&w.t, &w.table, &calls, eravon_chain::seam::TAG_LATEST).map_err(|e| unread(format!("{}:{}", e.name(), e.detail())))? {
        Some(r) => (r.value, r.agreement),
        None => {
            let mut got = Vec::with_capacity(calls.len());
            let mut agreement = "agreed";
            for c in &calls {
                match a1::chain::call_raw(&w.t, &w.table, &c.to, &c.data) {
                    Ok(r) => {
                        if r.agreement == "single" {
                            agreement = "single";
                        }
                        got.push(Some(r.value));
                    }
                    Err(e) if a1::chain::reverted(&e) => got.push(None),
                    Err(e) => return Err(unread(format!("{}:{}", e.name(), e.detail()))),
                }
            }
            (got, agreement)
        }
    };
    let mut out = Vec::new();
    for (i, fee) in fees.iter().enumerate() {
        if let Some((v, gas)) = answered(answers.get(i * 2).and_then(Option::as_ref)) {
            out.push(Tier { fee: *fee, out: v, gas, probe_out: answered(answers.get(i * 2 + 1).and_then(Option::as_ref)).map(|(p, _)| p) });
        }
    }
    Ok((out, agreement))
}


pub fn swap_cap(gas: u64, unwrap: bool) -> u64 {
    let inner = gas.saturating_add(k7::SWAP_OUTER_GAS).saturating_add(if unwrap { k7::SWAP_UNWRAP_GAS } else { 0 });
    eravon_chain::send::limit_for(inner).max(k7::SWAP_GAS_FLOOR)
}

fn private_of(w: &Wire) -> Option<Private> {
    let host = k7::swap_at(w.chain_id)?.private?;
    Some(match eravon_chain::sending::row_on_host(&w.table, host) {
        Some(row) => Private::Row(row),
        None => Private::Gone(host),
    })
}

fn way_of(w: &Wire, me: &str, token: &str, spender: &str, amount: &U256) -> CR<(Way, U256)> {
    let current = U256::from_be(&a1::chain::erc20_allowance(&w.t, &w.table, token, me, spender)?.value);
    if current.cmp_u(amount) == std::cmp::Ordering::Equal {
        return Ok((Way::None, current));
    }
    if a1::chain::permit_facts(&w.t, &w.table, token, me)?.is_some() {
        return Ok((Way::Permit, current));
    }
    Ok((Way::Approve { reset: !current.is_zero() }, current))
}

pub fn quote(w: &Wire, me: &str, pay: Option<&str>, get: Option<&str>, amount: &U256) -> CR<Quote> {
    mark();
    if amount.is_zero() {
        return Err(eravon_cli::former::p7(eravon_cli::former::AMOUNT, "兑换的数额不许为零"));
    }
    let chain = w.chain_id;
    let r = route(chain, pay, get);
    if let Some(no) = r.refusal() {
        return Err(p9(no, match r {
            Route::Same => "付出与换得是同一枚".to_string(),
            Route::NoWeth => format!("链 {chain} 没有 WETH"),
            _ => format!("链 {chain} 没有预置的兑换合约"),
        }));
    }
    let base = Quote { chain, route: r, pay: pay.map(str::to_ascii_lowercase), get: get.map(str::to_ascii_lowercase), amount: *amount, fee: 0, out: *amount, gas: 0, impact_bps: None, way: Way::None, spender: String::new(), allowance: U256::ZERO, private: None, fee_need: Err((String::new(), String::new())), agreement: "agreed" };
    if r != Route::Pool {
        let weth = pool_token(chain, None)?;
        let call = match r {
            Route::Wrap => a1::call::weth_deposit(&weth)?,
            _ => a1::call::weth_withdraw(&weth, &amount.to_be())?,
        };
        let value = if r == Route::Wrap { amount.to_dec() } else { "0".to_string() };
        let fee_need = fee_of(w, me, &call, &value, None);
        return Ok(Quote { fee_need, ..base });
    }
    let at = k7::swap_at(chain).ok_or_else(|| p9(E_SWAP_NO_CONTRACT, format!("链 {chain} 没有预置的兑换合约")))?;
    let quoter = contract(chain, Protocol::UniQuoter)?;
    let router = contract(chain, Protocol::UniRouter)?.to_ascii_lowercase();
    let (tin, tout) = (pool_token(chain, pay)?, pool_token(chain, get)?);
    let probe = amount.div_rem_small(k7::IMPACT_PROBE_DIV).0;
    let probe = if probe.is_zero() { *amount } else { probe };
    let (found, agreement) = tiers(w, quoter, &tin, &tout, amount, &probe, at.fees)?;
    let Some(best) = found.into_iter().max_by(|a, b| a.out.cmp_u(&b.out)) else {
        return Err(p9(E_SWAP_NO_POOL, "这一对现在换不了:各费档都没有答"));
    };
    let impact = best.probe_out.as_ref().filter(|_| probe.cmp_u(amount) == std::cmp::Ordering::Less).and_then(|po| impact_bps(amount, &best.out, &probe, po));
    let (way, allowance) = match pay {
        None => (Way::None, U256::ZERO),
        Some(t) => way_of(w, me, t, &router, amount)?,
    };
    let q = Quote { fee: best.fee, out: best.out, gas: best.gas, impact_bps: impact, way, spender: router, allowance, private: private_of(w), agreement, ..base };
    let (call, value) = swap_call(w, me, &q, &min_out(&q.out, k7::SLIPPAGE_DEFAULT_BPS), u64::MAX >> 1, None)?;
    let legs = q.legs() as u64;
    let gas = swap_cap(q.gas, q.get.is_none()).saturating_add(legs.saturating_sub(1).saturating_mul(k7::SWAP_APPROVE_GAS));
    let fee_need = fee_of(w, me, &call, &value, Some(gas));
    Ok(Quote { fee_need, ..q })
}


fn fee_of(w: &Wire, me: &str, call: &a1::call::Call, value: &str, gas: Option<u64>) -> Result<U256, (String, String)> {
    let o = Opts { gas_limit: gas, ..Opts::default() };
    let c = eravon_cli::send::cost(w, me, call, value, &o).map_err(|f| (f.name().to_string(), f.detail()))?;
    let need = U256::from_dec(&c.need).unwrap_or(U256::ZERO);
    let v = U256::from_dec(value).unwrap_or(U256::ZERO);
    Ok(need.overflowing_sub(&v).0)
}

fn least_on_chain(least: &U256) -> U256 {
    *least
}


fn swap_call(w: &Wire, me: &str, q: &Quote, least: &U256, deadline: u64, permit: Option<&a1::call::Permit>) -> CR<(a1::call::Call, String)> {
    let chain = w.chain_id;
    let router = contract(chain, Protocol::UniRouter)?;
    let (tin, tout) = (pool_token(chain, q.pay.as_deref())?, pool_token(chain, q.get.as_deref())?);
    let single = a1::call::Single { token_in: tin.clone(), token_out: tout, fee: q.fee, amount_in: q.amount.to_be() };
    let mut steps = Vec::new();
    if let Some(p) = permit {
        steps.push(a1::call::uni_self_permit_step(&tin, p)?);
    }
    let least = least_on_chain(least);
    match q.get {
        Some(_) => steps.push(a1::call::uni_swap_step(&single, me, &least.to_be())?),
        None => {
            steps.push(a1::call::uni_swap_step(&single, a1::call::ROUTER_ITSELF, &least.to_be())?);
            steps.push(a1::call::uni_unwrap_step(&least.to_be(), me)?);
        }
    }
    let value = if q.pay.is_none() { q.amount.to_dec() } else { "0".to_string() };
    Ok((a1::call::uni_multicall(router, deadline, steps)?, value))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub min_out: Option<U256>,
    pub legs: Option<usize>,
}

pub struct SwapAsk<'a> {
    pub flags: &'a Flags,
    pub pay: Option<String>,
    pub get: Option<String>,
    pub slippage: u32,
    pub minutes: u32,
    pub via_table: bool,
    pub seen: Seen,
    pub held: U256,
}

fn amount_in(k: &Keep<'_>, w: &Wire, a: &SwapAsk<'_>) -> CR<U256> {
    let d = || match a.pay.as_deref() {
        None => Some(k7::NATIVE_DECIMALS),
        Some(t) => eravon_cli::shared::decimals_for(k.data, w.chain_id, Some(w), t),
    };
    let x = eravon_cli::shared::amount_flag(a.flags, "--amount", "--amount-text", d)?.ok_or_else(|| Cf::Arg("要 --amount(或 --amount-text)".into()))?;
    let v = U256::from_dec(&x).ok_or_else(|| Cf::Arg(format!("--amount 要是十进制整数:{x}")))?;
    eravon_cli::shared::send_amount(&v, &x).map_err(|(n, d)| eravon_cli::former::p7(&n, d))?;
    Ok(v)
}

fn within(w: &Wire, me: &str, a: &SwapAsk<'_>, amount: &U256, call: &a1::call::Call, value: &str) -> CR<()> {
    let avail = match a.pay.as_deref() {
        Some(t) => {
            let have = U256::from_be(&a1::chain::erc20_balance(&w.t, &w.table, t, me)?.value);
            crate::send::spendable(&have, &a.held)
        }
        None => {
            let have = U256::from_dec(&eravon_chain::read::balance(&w.t, &w.table, me, "latest")?.0).unwrap_or(U256::ZERO);
            let gas = eravon_cli::send::limit(w, me, call, value).unwrap_or(k7::SWAP_GAS_FLOOR);
            eravon_cli::former::eth_room(w, call, gas, &have, None)?.avail
        }
    };
    if amount.cmp_u(&avail) == std::cmp::Ordering::Greater {
        return Err(p9(E_SWAP_OVER, format!("超过可用:可用 {},要付 {}", avail.to_dec(), amount.to_dec())));
    }
    Ok(())
}

fn flow_on<'a>(flows: &'a [eravon_store::settings::Flow], chain: u64) -> Option<&'a eravon_store::settings::Flow> {
    flows.iter().find(|f| matches!(k7::FlowKind::of(&f.kind), Some(k7::FlowKind::Swap | k7::FlowKind::Gasless)) && f.from == chain && !f.handed && f.kept(crate::gasless::KEEP_ENDED).is_none())
}

pub fn resumable(f: &eravon_store::settings::Flow, pay: Option<&str>) -> bool {
    f.coin.eq_ignore_ascii_case(&coin_key(pay)) && !f.steps.iter().any(|s| s.state == crate::flows::SENT || (s.state == crate::flows::SIGNING && !s.tx.is_empty()))
}

fn post(k: &Keep<'_>, w: &Wire, me: &str, key: &dyn Fn() -> CR<[u8; 32]>, o: &Opts, call: &a1::call::Call, value: &str, tag: &Tag, note: &dyn Fn(&str) -> CR<()>) -> CR<eravon_cli::send::Delivered> {
    eravon_store::mirror::need_writable(k.data)?;
    let d = eravon_cli::send::direct_noted(key, o, w, me, call, value, note)?;
    let _ = tx::keep(k, w, me, &call.to, &d.tx_hash, tag);
    Ok(d)
}

#[allow(clippy::too_many_arguments)]
pub fn swap_out(k: &Keep<'_>, w: &Wire, s: &eravon_vault::session::Session, me: &str, a: &SwapAsk<'_>, now: u64, still: &dyn Fn() -> bool) -> CR<(Done, Quote)> {
    mark();
    let amount = amount_in(k, w, a)?;
    let live = crate::flows::read(k.data, me).map_err(|(n, d)| p9(&n, d))?;
    let resume = match flow_on(&live, w.chain_id) {
        Some(f) if f.kind == k7::FLOW_SWAP && resumable(f, a.pay.as_deref()) => Some(f.clone()),
        Some(_) => return Err(p9(E_SWAP_IN_FLIGHT, format!("链 {} 上还有一笔兑换没落定,收回授权或继续兑换之后再换", w.chain_id))),
        None => None,
    };
    let q = quote(w, me, a.pay.as_deref(), a.get.as_deref(), &amount)?;
    if q.route != Route::Pool {
        return Err(p9(E_SWAP_SAME, "这一对是包或解,走 wallet-wrap 或 wallet-unwrap 那一步"));
    }
    let least = q.min_out(a.slippage);
    let moved = a.seen.min_out.as_ref().is_some_and(|m| least.cmp_u(m) == std::cmp::Ordering::Less) || a.seen.legs.is_some_and(|l| q.legs() > l);
    if moved {
        return Err(p9(E_SWAP_MOVED, format!("价格已变,未发出;请按新报价再发:最少收到现为 {},共 {} 笔", least.to_dec(), q.legs())));
    }
    let via = match (&q.private, a.via_table) {
        (None, _) | (_, true) => Via::Table,
        (Some(Private::Row(r)), false) => Via::One(r.clone()),
        (Some(Private::Gone(h)), false) => return Err(p9(E_SWAP_NO_PRIVATE, format!("节点表里没有 {h} 那一行,主网兑换只交它一家;添回那一行,或给 --via table 照节点表交给各家"))),
    };
    let deadline = a1::precheck::chain_now(&w.t, &w.table)?.saturating_add(u64::from(a.minutes) * 60);
    let send = eravon_cli::send::asked(a.flags);
    let key = || s.own_key(me, me).map_err(|e| Cf::Arg(format!("{}:{}", e.name(), e.detail())));
    let token = q.pay.clone().unwrap_or_default();
    let mut way = match (&resume, &q.way) {
        (Some(f), Way::Approve { .. }) if crate::flows::step(f, crate::flows::STEP_APPROVE).is_some_and(|x| x.state == crate::flows::LANDED) && f.amount == amount.to_dec() => Way::None,
        _ => q.way.clone(),
    };
    let mut permit = None;
    if way == Way::Permit && send {
        let (domain, nonce) = a1::chain::permit_facts(&w.t, &w.table, &token, me)?.unwrap_or(([0u8; 32], [0u8; 32]));
        let digest = a1::call::permit_digest(&domain, me, &q.spender, &amount.to_be(), &nonce, deadline)?;
        let mut sk = key()?;
        let sig = eravon_cli::shared::sign(&sk, &digest);
        for b in sk.iter_mut() {
            *b = 0;
        }
        let _ = std::hint::black_box(&sk);
        let p = a1::call::Permit { owner: me.to_string(), spender: q.spender.clone(), value: amount.to_be(), deadline, sig: a1::order::bytes_of("permit 签名", &sig?)? };
        let simulated = a1::call::erc20_permit(&token, &p).and_then(|c| a1::chain::call_raw(&w.t, &w.table, &c.to, &c.data).map(|_| ()));
        match simulated {
            Ok(()) => permit = Some(p),
            Err(e) if a1::chain::reverted(&e) => way = Way::Approve { reset: !q.allowance.is_zero() },
            Err(e) => return Err(e.into()),
        }
    }
    if a.seen.legs.is_some_and(|l| way.legs() > l) {
        return Err(p9(E_SWAP_NO_PERMIT, format!("这枚币签不了授权,要多发一笔授权;未发出:共 {} 笔", way.legs())));
    }
    let (call, value) = swap_call(w, me, &q, &least, deadline, permit.as_ref())?;
    within(w, me, a, &amount, &call, &value)?;
    let mut rows: Vec<(&'static str, Out)> = vec![("action", Out::S("swap".into())), ("quote", q.out(a.slippage)), ("deadline", Out::N(deadline)), ("via", Out::S(match &via { Via::Table => VIA_TABLE.to_string(), Via::One(r) => r.clone() }))];
    let q = Quote { way: way.clone(), ..q };
    rows.push(("approval", q.approval()));
    let mut calls: Vec<(&'static str, a1::call::Call)> = Vec::new();
    if let Way::Approve { reset } = way {
        if reset {
            calls.push((crate::flows::STEP_RESET, a1::call::erc20_approve(&token, &q.spender, &[0u8; 32])?));
        }
        calls.push((crate::flows::STEP_APPROVE, a1::call::erc20_approve(&token, &q.spender, &crate::flows::approve_amount(&amount).to_be())?));
    }
    calls.push((crate::flows::STEP_SWAP, call));
    if !send {
        let unsigned = way == Way::Permit && permit.is_none();
        if unsigned {
            calls.retain(|(n, _)| *n != crate::flows::STEP_SWAP);
        }
        rows.push(("calls", Out::A(calls.iter().map(|(n, c)| Out::O(vec![("data", Out::S(c.hex())), ("kind", Out::S((*n).to_string())), ("to", Out::S(c.to.clone())), ("value", Out::S(if *n == crate::flows::STEP_SWAP { value.clone() } else { "0".into() }))])).collect())));
        rows.push(("sent", Out::B(false)));
        rows.push(("why", Out::S(if unsigned { PERMIT_UNSIGNED } else { SENT_UNASKED }.into())));
        rows.extend(w.rows());
        return Ok((Done { rows, sent: None, unkept: None }, q));
    }
    eravon_vault::session::need_open(s).map_err(eravon_cli::home::down)?;
    eravon_store::mirror::need_writable(k.data)?;
    if !still() {
        return Err(eravon_cli::former::p7(eravon_cli::former::STALE, "状态已变化,操作未执行"));
    }
    let base = Opts::of(a.flags)?;
    let resumed = resume.is_some();
    let id = match &resume {
        Some(f) => f.id.clone(),
        None => {
            let id = crate::flows::id_of(me, now, &amount.to_dec());
            let names: Vec<&str> = calls.iter().map(|(n, _)| *n).collect();
            crate::flows::begin(k.data, me, crate::flows::swap(&id, w.chain_id, me, &coin_key(q.pay.as_deref()), &coin_key(q.get.as_deref()), &amount.to_dec(), &q.spender, q.fee, &names, now)).map_err(|(n, d)| p9(&n, d))?;
            id
        }
    };
    let _signing = crate::flows::signing_until_return(&id);
    if resumed {
        let names: Vec<&'static str> = calls.iter().map(|(n, _)| *n).collect();
        let _ = crate::flows::change(k.data, me, &id, |x| crate::flows::swap_again(x, &amount.to_dec(), &names));
    }
    let legs: Vec<Leg<'_>> = calls.iter().enumerate().map(|(i, (n, c))| match (i, *n) {
        (0, _) => Leg::Call(c),
        (_, crate::flows::STEP_SWAP) => Leg::Capped(c, swap_cap(q.gas, q.get.is_none())),
        _ => Leg::Capped(c, k7::SWAP_APPROVE_GAS),
    }).collect();
    let opts: Vec<Opts> = if calls.len() > 1 {
        let p = eravon_cli::send::plan(w, me, &legs, &base)?;
        p.afford(w.chain_id)?;
        (0..calls.len()).map(|i| p.leg(i)).collect()
    } else if resumed && !matches!(q.way, Way::None) {
        vec![Opts { gas_limit: Some(swap_cap(q.gas, q.get.is_none())), ..base.clone() }]
    } else {
        vec![base.clone()]
    };
    let mut txs: Vec<Out> = Vec::new();
    let mut last = String::new();
    for (i, (name, c)) in calls.iter().enumerate() {
        let step = *name;
        let o = Opts { via: if step == crate::flows::STEP_SWAP { via.clone() } else { Via::Table }, ..opts.get(i).cloned().unwrap_or_default() };
        let v = if step == crate::flows::STEP_SWAP { value.clone() } else { "0".to_string() };
        let kind = if step == crate::flows::STEP_SWAP { Kind::Swap } else { Kind::Approve };
        let amount_tag = if step == crate::flows::STEP_RESET { "0".to_string() } else { amount.to_dec() };
        let tag = Tag::moving(kind, "", &token, &amount_tag);
        let note = |tx: &str| crate::flows::change(k.data, me, &id, |x| crate::flows::step_sent(x, step, tx)).map_err(|why| Cf::Io(format!("兑换的记录没记下这一笔:{why}")));
        let d = match post(k, w, me, &key, &o, c, &v, &tag, &note) {
            Ok(d) => d,
            Err(err) => {
                let unsent = crate::flows::read(k.data, me).ok().and_then(|l| l.into_iter().find(|x| x.id == id)).is_some_and(|x| x.steps.iter().all(|s| s.tx.is_empty()));
                if unsent {
                    let _ = crate::flows::done(k.data, me, &id);
                }
                let err = if txs.is_empty() { err } else { Cf::Series { sent: txs_said(&txs), stop: Box::new(err) } };
                if unsent {
                    return Err(err);
                }
                return Err(half(k, w, me, now, &id, err));
            }
        };
        last = d.tx_hash.clone();
        txs.push(Out::O(vec![("step", Out::S(step.to_string())), ("tx", Out::S(d.tx_hash.clone()))]));
        match d.verdict() {
            eravon_cli::send::Verdict::Reverted => {
                let _ = crate::flows::change(k.data, me, &id, |x| crate::flows::step_landed(x, step, false));
                if step == crate::flows::STEP_SWAP && !matches!(q.way, Way::Approve { .. }) && !resumed {
                    let _ = crate::flows::done(k.data, me, &id);
                    return Err(Cf::Reverted { tx_hash: d.tx_hash.clone() });
                }
                return Err(half(k, w, me, now, &id, Cf::Reverted { tx_hash: d.tx_hash.clone() }));
            }
            _ => {
                if let Err(e) = &d.receipt {
                    return Err(e.clone());
                }
                if matches!(d.receipt, Ok(Some(_))) {
                    let _ = crate::flows::change(k.data, me, &id, |x| crate::flows::step_landed(x, step, true));
                }
            }
        }
    }
    let landed = crate::flows::read(k.data, me).ok().and_then(|l| l.into_iter().find(|x| x.id == id)).and_then(|x| crate::flows::step(&x, crate::flows::STEP_SWAP).map(|s| s.state == crate::flows::LANDED)).unwrap_or(false);
    if landed {
        let _ = crate::flows::done(k.data, me, &id);
    }
    rows.push(("flow", Out::S(id)));
    rows.push(("txs", Out::A(txs)));
    rows.push(("sent", Out::B(true)));
    rows.extend(w.rows());
    Ok((Done { rows, sent: Some(Sent { tx: last, amount: amount.to_dec() }), unkept: None }, q))
}

fn half(k: &Keep<'_>, w: &Wire, me: &str, now: u64, id: &str, e: Cf) -> Cf {
    let wire = w.clone();
    let one = move |c: u64| if c == wire.chain_id { Ok(wire.clone()) } else { Err(format!("链 {c} 不在这一笔里")) };
    crate::flows::half_of(k.data, me, &one, &crate::flows::ask_circle, now, id, e)
}

fn txs_said(txs: &[Out]) -> Vec<(String, &'static str)> {
    txs.iter()
        .filter_map(|t| match t {
            Out::O(m) => m.iter().find(|(k, _)| *k == "tx").and_then(|(_, v)| match v {
                Out::S(s) => Some((s.clone(), "swap")),
                _ => None,
            }),
            _ => None,
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub fn wrap_out(k: &Keep<'_>, w: &Wire, s: &eravon_vault::session::Session, me: &str, f: &Flags, unwrap: bool, still: &dyn Fn() -> bool) -> CR<Done> {
    mark();
    let chain = w.chain_id;
    let weth = k7::weth(chain).ok_or_else(|| p9(E_SWAP_NO_WETH, format!("链 {chain} 没有 WETH")))?.to_ascii_lowercase();
    let send = eravon_cli::send::asked(f);
    let mut rows: Vec<(&'static str, Out)> = vec![("action", Out::S(if unwrap { "unwrap" } else { "wrap" }.into())), ("weth", Out::S(weth.clone()))];
    let (call, value, o, source, amount) = if unwrap {
        let have = U256::from_be(&a1::chain::erc20_balance(&w.t, &w.table, &weth, me)?.value);
        let amount = match eravon_cli::shared::amount_flag(f, "--amount", "--amount-text", || Some(k7::NATIVE_DECIMALS))? {
            Some(x) => U256::from_dec(&x).ok_or_else(|| Cf::Arg(format!("--amount 要是十进制整数:{x}")))?,
            None => have,
        };
        eravon_cli::shared::send_amount(&amount, &amount.to_dec()).map_err(|(n, d)| eravon_cli::former::p7(&n, d))?;
        if amount.cmp_u(&have) == std::cmp::Ordering::Greater {
            return Err(p9(E_SWAP_OVER, format!("超过可用:可用 {},要解 {}", have.to_dec(), amount.to_dec())));
        }
        let call = a1::call::weth_withdraw(&weth, &amount.to_be())?;
        let base = Opts::of(f)?;
        let c = eravon_cli::send::cost(w, me, &call, "0", &base)?;
        if !c.covered() {
            return Err(p9(E_UNWRAP_FEE, format!("解包也要 ETH 付手续费:这一笔最多要 {},手里 {}", c.need, c.balance)));
        }
        rows.extend(vec![("amount", Out::S(amount.to_dec())), ("balance", Out::S(have.to_dec()))]);
        (call, "0".to_string(), base, None, amount)
    } else {
        let call = a1::call::weth_deposit(&weth)?;
        let e = crate::send::eth_out(w, me, f, &call)?;
        rows.extend(e.rows(f));
        (call, e.want.to_dec(), e.o, Some(e.source), e.want)
    };
    rows.extend(eravon_cli::shared::tx_rows(&call, &value));
    if !send {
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
    let key = || s.own_key(me, me).map_err(|e| Cf::Arg(format!("{}:{}", e.name(), e.detail())));
    let mut d = eravon_cli::send::deliver_key(&key, &o, w, me, &call, &value)?;
    if let Some(x) = source {
        d.fee_source = x;
    }
    let tag = Tag::moving(if unwrap { Kind::Unwrap } else { Kind::Wrap }, "", &weth, &amount.to_dec());
    let unkept = tx::keep(k, w, me, &call.to, &d.tx_hash, &tag).err();
    let verdict = d.verdict();
    rows.extend(d.rows());
    if let eravon_cli::send::Verdict::Reverted = verdict {
        return Err(Cf::Reverted { tx_hash: d.tx_hash.clone() });
    }
    if let Err(e) = &d.receipt {
        return Err(e.clone());
    }
    rows.extend(w.rows());
    Ok(Done { rows, sent: Some(Sent { tx: d.tx_hash.clone(), amount: amount.to_dec() }), unkept })
}

pub struct Take<'a> {
    pub token: &'a str,
    pub spender: Option<&'a str>,
    pub signer: Option<&'a str>,
}

#[allow(clippy::too_many_arguments)]
pub fn revoke_out(k: &Keep<'_>, w: &Wire, s: &eravon_vault::session::Session, me: &str, f: &Flags, take: &Take<'_>, still: &dyn Fn() -> bool) -> CR<Done> {
    mark();
    let chain = w.chain_id;
    let router = match take.spender {
        Some(x) if k7::spender_known(chain, x) => x.to_ascii_lowercase(),
        Some(x) => return Err(p9(E_SWAP_NO_CONTRACT, format!("{x} 不在链 {chain} 能被授权的合约之列"))),
        None => contract(chain, Protocol::UniRouter)?.to_ascii_lowercase(),
    };
    let token = take.token.to_ascii_lowercase();
    let signer = take.signer.unwrap_or(me).to_ascii_lowercase();
    let current = U256::from_be(&a1::chain::erc20_allowance(&w.t, &w.table, &token, &signer, &router)?.value);
    let send = eravon_cli::send::asked(f);
    let mut rows: Vec<(&'static str, Out)> = vec![("action", Out::S("revoke".into())), ("allowance", Out::S(current.to_dec())), ("spender", Out::S(router.clone())), ("token", Out::S(token.clone()))];
    let clear = || -> CR<usize> {
        let live = crate::flows::read(k.data, me).map_err(|(n, d)| p9(&n, d))?;
        let mine: Vec<String> = live.iter().filter(|x| x.kind != k7::FLOW_ETH_DEPOSIT && x.from == chain && x.coin.eq_ignore_ascii_case(&token) && x.kept(crate::flows::KEEP_SPENDER).is_some_and(|y| y.eq_ignore_ascii_case(&router)) && crate::flows::step(x, crate::flows::last_leg(&x.kind)).is_none_or(|y| y.tx.is_empty() || y.state == crate::flows::FAILED)).map(|x| x.id.clone()).collect();
        for id in &mine {
            crate::flows::done(k.data, me, id).map_err(|why| Cf::Io(format!("兑换的记录没删掉:{why}")))?;
        }
        Ok(mine.len())
    };
    if current.is_zero() {
        if send {
            eravon_store::mirror::need_writable(k.data)?;
            rows.push(("cleared", Out::N(clear()? as u64)));
        }
        rows.push(("sent", Out::B(false)));
        rows.push(("why", Out::S("链上额度已是零,只结掉记录,没有发".into())));
        rows.extend(w.rows());
        return Ok(Done { rows, sent: None, unkept: None });
    }
    let call = a1::call::erc20_approve(&token, &router, &[0u8; 32])?;
    rows.extend(eravon_cli::shared::tx_rows(&call, "0"));
    if !send {
        rows.push(("sent", Out::B(false)));
        rows.push(("why", Out::S(SENT_UNASKED.into())));
        rows.extend(w.rows());
        return Ok(Done { rows, sent: None, unkept: None });
    }
    if !crate::cross::held(k.data, &signer) {
        return Err(p9(crate::cross::E_FLOW_NOT_HELD, format!("这一笔授权要由钥 {signer} 收回,本机没有这把钥")));
    }
    eravon_vault::session::need_open(s).map_err(eravon_cli::home::down)?;
    eravon_store::mirror::need_writable(k.data)?;
    if !still() {
        return Err(eravon_cli::former::p7(eravon_cli::former::STALE, "状态已变化,操作未执行"));
    }
    let key = || s.own_key(&signer, &signer).map_err(|e| Cf::Arg(format!("{}:{}", e.name(), e.detail())));
    let d = eravon_cli::send::deliver_key(&key, &Opts::of(f)?, w, &signer, &call, "0")?;
    let unkept = tx::keep(k, w, &signer, &call.to, &d.tx_hash, &Tag::moving(Kind::Revoke, "", &token, "0")).err();
    let verdict = d.verdict();
    rows.extend(d.rows());
    if let eravon_cli::send::Verdict::Reverted = verdict {
        return Err(Cf::Reverted { tx_hash: d.tx_hash.clone() });
    }
    if let Err(e) = &d.receipt {
        return Err(e.clone());
    }
    rows.push(("cleared", Out::N(clear()? as u64)));
    rows.extend(w.rows());
    Ok(Done { rows, sent: Some(Sent { tx: d.tx_hash.clone(), amount: "0".into() }), unkept })
}

pub fn all_of(w: &Wire, me: &str, pay: Option<&str>, get: Option<&str>, held: &U256) -> CR<U256> {
    mark();
    if let Some(t) = pay {
        let have = U256::from_be(&a1::chain::erc20_balance(&w.t, &w.table, t, me)?.value);
        return Ok(crate::send::spendable(&have, held));
    }
    let have = U256::from_dec(&eravon_chain::read::balance(&w.t, &w.table, me, "latest")?.0).unwrap_or(U256::ZERO);
    if have.is_zero() {
        return Ok(U256::ZERO);
    }
    let probe = have.div_rem_small(2).0;
    let (call, gas) = match route(w.chain_id, None, get) {
        Route::Pool => {
            let q = quote(w, me, None, get, &if probe.is_zero() { have } else { probe })?;
            let (call, _) = swap_call(w, me, &q, &U256::ZERO, u64::MAX >> 1, None)?;
            (call, swap_cap(q.gas, false))
        }
        _ => {
            let call = a1::call::weth_deposit(&pool_token(w.chain_id, None)?)?;
            let gas = eravon_cli::send::limit(w, me, &call, &probe.to_dec())?;
            (call, gas)
        }
    };
    Ok(eravon_cli::former::eth_room(w, &call, gas, &have, None)?.avail)
}

pub fn lift(f: Cf) -> Fault {
    crate::fault::lift(f)
}

pub fn read_quote(w: &Wire, me: &str, pay: Option<&str>, get: Option<&str>, amount: &U256) -> R<Quote> {
    quote(w, me, pay, get, amount).map_err(lift)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WETH1: &str = "0xc02aaa39b223fe8d0a0e5c4f27ead9083c756cc2";

    #[test]
    fn a_wrap_on_a_chain_without_weth_is_named_no_weth() {
        assert_eq!(wrap_pair(31_337, false).map_err(Route::refusal), Err(Some(E_SWAP_NO_WETH)), "victim: one told the two coins are the same on a chain with no WETH");
        assert_eq!(wrap_pair(31_337, true).map_err(Route::refusal), Err(Some(E_SWAP_NO_WETH)));
        let (p, g) = wrap_pair(1, false).expect("mainnet has WETH");
        assert_eq!((p.as_deref(), g.as_deref()), (None, Some(WETH1)));
        assert_eq!(route(1, p.as_deref(), g.as_deref()), Route::Wrap);
        let (p, g) = wrap_pair(1, true).expect("mainnet has WETH");
        assert_eq!(route(1, p.as_deref(), g.as_deref()), Route::Unwrap);
    }
    const USDC1: &str = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";

    #[test]
    fn one_place_decides_wrap_unwrap_pool_or_nothing() {
        assert_eq!(route(1, None, Some(WETH1)), Route::Wrap, "victim: one whose ETH to WETH is sent through a pool and pays a fee for a wrap");
        assert_eq!(route(1, Some(WETH1), None), Route::Unwrap);
        assert_eq!(route(1, Some(USDC1), None), Route::Pool);
        assert_eq!(route(1, None, Some(USDC1)), Route::Pool);
        assert_eq!(route(1, Some(USDC1), Some(&USDC1.to_ascii_uppercase().replace("0X", "0x"))), Route::Same);
        assert_eq!(route(1, None, None), Route::Same);
        assert_eq!(route(11_155_111, None, Some("0xfff9976782d46cc05630d1f6ebab18b2324d6b14")), Route::Wrap, "victim: a test home that cannot try the wrap path");
        assert_eq!(route(11_155_111, Some("0x1c7d4b196cb0c7b01d743fbc6116a902379c7238"), None), Route::NoContract, "victim: a test home offered a swap through contracts nobody preset");
        assert_eq!(route(31_337, None, Some(USDC1)), Route::NoContract, "victim: one on a chain they added who is told the chain has no swap, not that a wrap is missing");
    }

    #[test]
    fn the_least_received_is_the_quote_less_the_slippage_rounded_down() {
        let u = |n: u64| U256::from_u64(n);
        assert_eq!(min_out(&u(1_000_000), 50), u(995_000));
        assert_eq!(min_out(&u(999), 50), u(994), "victim: one promised a floor one unit above what the pool may pay");
        assert_eq!(min_out(&u(0), 100), u(0));
        assert_eq!(min_out(&U256::MAX, 10).cmp_u(&U256::MAX), std::cmp::Ordering::Less);
    }

    #[test]
    fn only_the_table_values_are_taken_for_slippage_and_deadline() {
        assert_eq!(slippage_of(None).ok(), Some(50));
        assert_eq!(slippage_of(Some(100)).ok(), Some(100));
        for bad in [0, 5, 101, 4_294_967_346] {
            assert!(slippage_of(Some(bad)).is_err(), "victim: one whose swap runs at a slippage {bad} the sheet never offers");
        }
        assert_eq!(minutes_of(None).ok(), Some(20));
        for bad in [0, 15, 31, 60] {
            assert!(minutes_of(Some(bad)).is_err());
        }
    }

    #[test]
    fn the_impact_is_the_average_price_lost_against_a_small_trade() {
        let u = |n: u64| U256::from_u64(n);
        assert_eq!(impact_bps(&u(1_000), &u(990), &u(1), &u(1)), Some(100));
        assert_eq!(impact_bps(&u(1_000), &u(1_000), &u(1), &u(1)), Some(0));
        assert_eq!(impact_bps(&u(1_000), &u(1_100), &u(1), &u(1)), Some(0), "a better average than the probe is no impact");
        assert_eq!(impact_bps(&u(1_000), &u(900), &u(10), &u(0)), None);
    }

    #[test]
    fn a_way_counts_its_transactions() {
        assert_eq!(Way::None.legs(), 1);
        assert_eq!(Way::Permit.legs(), 1);
        assert_eq!(Way::Approve { reset: false }.legs(), 2);
        assert_eq!(Way::Approve { reset: true }.legs(), 3, "victim: a USDT-like holder told one approval where a reset to zero comes first");
    }

    #[test]
    fn the_capped_leg_never_falls_under_the_floor_nor_over_the_block() {
        assert_eq!(swap_cap(0, false), k7::SWAP_GAS_FLOOR);
        assert!(swap_cap(200_000, true) > swap_cap(200_000, false));
        assert_eq!(swap_cap(u64::MAX, false), eravon_chain::send::GAS_LIMIT);
    }
}
