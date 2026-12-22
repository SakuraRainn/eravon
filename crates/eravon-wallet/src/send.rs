use eravon_cli::shared::Wire;
use eravon_standard as a1;
use eravon_terms::u256::U256;

use crate::fault::{Fault, R};
use crate::tx::{self, Keep, Kind, Tag};

pub const E_P7_NO_ETH: &str = "E_P7_NO_ETH";
pub const E_P7_NO_TOKEN: &str = "E_P7_NO_TOKEN";

pub fn all_left(all: U256, token: bool) -> R<U256> {
    if !all.is_zero() {
        return Ok(all);
    }
    Err(if token { Fault::new(E_P7_NO_TOKEN, "该代币余额为零,没有可转的") } else { Fault::new(E_P7_NO_ETH, "留足手续费之后没有可转的 ETH") })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Amount {
    All,
    Of(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sent {
    pub tx: String,
    pub amount: String,
}

pub fn units(s: &str, decimals: u8) -> R<U256> {
    let v = amount_of(s, decimals)?;
    eravon_cli::shared::send_amount(&v, s).map_err(|(n, d)| Fault::new(n, d))?;
    Ok(v)
}

pub fn amount_of(s: &str, decimals: u8) -> R<U256> {
    let raw = eravon_literals::units::units_of(s, decimals).map_err(|name| Fault::new(name, format!("金额 {s:?} 折不成最小单位(至多 {decimals} 位小数)")))?;
    U256::from_dec(&raw).ok_or_else(|| Fault::new(eravon_literals::units::AMOUNT_TOO_LARGE, format!("金额 {s:?} 超出上限")))
}

fn decimals_for(w: &Wire, token: &str) -> R<u8> {
    let rows = eravon_vault::tokens::current();
    a1::chain::amount_decimals(&w.t, &w.table, &rows, token).ok_or_else(|| Fault::new("E_P7_DECIMALS", format!("读不到 {token} 的位数,金额折不成最小单位")))
}

fn all_of(have: U256, _decimals: impl FnOnce() -> Option<u8>) -> U256 {
    have
}


fn eth_word(wei: &U256) -> String {
    eravon_vault::tokens::amount(&wei.to_dec(), Some(eravon_literals::constants::NATIVE_DECIMALS), eravon_literals::constants::NATIVE_SYMBOL, eravon_vault::tokens::Form::Full, &eravon_vault::tokens::ZH)
}

fn gas_for(w: &Wire, me: &str, call: &a1::call::Call, value: &U256) -> R<u64> {
    Ok(eravon_cli::send::limit(w, me, call, &value.to_dec())?)
}


fn within(want: &U256, avail: &U256, who: &str) -> R<()> {
    let wei = |x: &U256| {
        let b = x.to_be();
        let mut low = [0u8; 16];
        low.copy_from_slice(&b[16..]);
        if b[..16].iter().any(|&c| c != 0) { u128::MAX } else { u128::from_be_bytes(low) }
    };
    eravon_send::batch::funds_check(wei(want), wei(avail)).map_err(|_| Fault::new("E_P7_OVER", format!("超过可用余额:{who} 可用 {},要转 {}", eth_word(avail), eth_word(want))))
}


pub fn plan(token: Option<&str>, amount: &Amount, to: &str) -> R<()> {
    let typed = match amount {
        Amount::All => None,
        Amount::Of(x) => Some(x.as_str()),
    };
    eravon_cli::shared::send_plan(token, typed, to).map(|_| ()).map_err(|(n, d)| Fault::new(n, d))
}

fn eth_room(w: &Wire, me: &str, call: &a1::call::Call, have: &U256, probe: &U256) -> R<U256> {
    let gas = gas_for(w, me, call, probe)?;
    Ok(eravon_cli::former::eth_room(w, call, gas, have, None).map_err(crate::fault::lift)?.avail)
}

pub fn spendable(have: &U256, held: &U256) -> U256 {
    let (left, under) = have.overflowing_sub(held);
    if under { U256::ZERO } else { left }
}

pub fn sendable(w: &Wire, me: &str, token: Option<&str>, to: &str, held: &U256) -> R<U256> {
    crate::mark::mark(crate::mark::FEATURE);
    let to = if to.trim().is_empty() { me.to_string() } else { eravon_vault::payout::accept(to.trim())? };
    match token {
        Some(t) => {
            let token = eravon_vault::payout::accept(t.trim())?;
            let have = U256::from_be(&a1::chain::erc20_balance(&w.t, &w.table, &token, me)?.value);
            all_left(all_of(spendable(&have, held), || decimals_for(w, &token).ok()), true)
        }
        None => {
            let have = U256::from_dec(&eravon_chain::read::balance(&w.t, &w.table, me, "latest")?.0).unwrap_or(U256::ZERO);
            all_left(have, false)?;
            let call = a1::call::Call { to, data: Vec::new() };
            all_left(eth_room(w, me, &call, &have, &have)?, false)
        }
    }
}

pub struct Done {
    pub rows: Vec<(&'static str, eravon_literals::json::Out)>,
    pub sent: Option<Sent>,
    pub unkept: Option<Fault>,
}

pub struct Ask<'a> {
    pub flags: &'a eravon_cli::shared::Flags,
    pub seller: bool,
    pub vouched: bool,
}

fn cli(e: Fault) -> eravon_cli::fault::Fault {
    eravon_cli::fault::Fault::Down { layer: "P7", token: e.token, why: e.detail }
}

fn twice(a: &Ask<'_>, to: &str) -> eravon_cli::fault::R<()> {
    let again = match (a.flags.opt("--to-again"), a.seller && !a.vouched) {
        (Some(x), _) => x,
        (None, true) => return Err(eravon_cli::fault::Fault::Arg("要 --to-again(再填一遍转入地址)".into())),
        (None, false) => return Ok(()),
    };
    if eravon_addrbook::same(&again, to) {
        return Ok(());
    }
    Err(eravon_cli::former::p7("E_P7_AGAIN", "两次填写的地址不一致"))
}

pub fn token_of(f: &eravon_cli::shared::Flags) -> Option<String> {
    f.opt("--token")
}

pub fn amount_asked(f: &eravon_cli::shared::Flags) -> Option<String> {
    f.opt("--amount-text").or_else(|| f.opt("--amount"))
}

pub struct EthOut {
    pub have: U256,
    pub want: U256,
    pub avail: U256,
    pub o: eravon_cli::send::Opts,
    pub source: &'static str,
}

impl EthOut {
    pub fn rows(&self, f: &eravon_cli::shared::Flags) -> Vec<(&'static str, eravon_literals::json::Out)> {
        use eravon_cli::shared;
        use eravon_literals::json::Out;
        let (amount, room) = (self.want.to_dec(), self.avail.to_dec());
        let fee = self.have.overflowing_sub(&self.avail).0.to_dec();
        let d = if shared::units_asked(f) { Some(eravon_literals::constants::NATIVE_DECIMALS) } else { None };
        let mut rows = shared::units_rows(f, "amount", &amount, d);
        rows.extend(shared::units_rows(f, "balance", &self.have.to_dec(), d));
        rows.extend(vec![("amount", Out::S(amount)), ("available", Out::S(room)), ("balance", Out::S(self.have.to_dec())), ("feeKept", Out::S(fee))]);
        rows
    }
}

pub fn eth_out(w: &Wire, me: &str, f: &eravon_cli::shared::Flags, call: &a1::call::Call) -> eravon_cli::fault::R<EthOut> {
    use eravon_cli::fault::Fault as Cf;
    use eravon_cli::shared;
    let have = U256::from_dec(&eravon_chain::read::balance(&w.t, &w.table, me, "latest")?.0).unwrap_or(U256::ZERO);
    let typed = match shared::amount_flag(f, "--amount", "--amount-text", || Some(eravon_literals::constants::NATIVE_DECIMALS))? {
        Some(x) => Some(U256::from_dec(&x).ok_or_else(|| Cf::Arg(format!("--amount 要是十进制整数:{x}")))?),
        None => None,
    };
    if let Some(t) = &typed {
        shared::send_amount(t, &t.to_dec()).map_err(|(n, d)| eravon_cli::former::p7(&n, d))?;
    }
    if typed.is_none() {
        all_left(have, false).map_err(cli)?;
    }
    let probe = typed.filter(|t| t.cmp_u(&have) != std::cmp::Ordering::Greater).unwrap_or(have);
    let base = eravon_cli::send::Opts::of(f)?;
    let gas = match base.gas_limit {
        Some(g) => g,
        None => gas_for(w, me, call, &probe).map_err(cli)?,
    };
    let eravon_cli::former::Room { cap, tip, avail, source, l1 } = eravon_cli::former::eth_room(w, call, gas, &have, base.fees.as_ref())?;
    let want = match typed {
        Some(t) => t,
        None => all_left(avail, false).map_err(cli)?,
    };
    within(&want, &avail, me).map_err(cli)?;
    let o = eravon_cli::send::Opts { gas_limit: Some(gas), fees: Some((cap, tip)), wait: base.wait, nonce: None, l1_fee: Some(l1), via: eravon_cli::send::Via::Table };
    Ok(EthOut { have, want, avail, o, source })
}

pub fn send_out(k: &Keep<'_>, wire_of: &dyn Fn() -> eravon_cli::fault::R<Wire>, s: &eravon_vault::session::Session, me: &str, a: &Ask<'_>, still: &dyn Fn() -> bool) -> eravon_cli::fault::R<Done> {
    use eravon_cli::fault::Fault as Cf;
    use eravon_cli::shared;
    use eravon_literals::json::Out;
    crate::mark::mark(crate::mark::FEATURE);
    let f = a.flags;
    let to = f.opt("--to").ok_or_else(|| Cf::Arg("要 --to".into()))?;
    twice(a, &to)?;
    let w = &wire_of()?;
    let p7 = |(token, why): (String, String)| Cf::Down { layer: "P7", token, why };
    let key = || s.own_key(me, me).map_err(|e| Cf::Arg(format!("{}:{}", e.name(), e.detail())));
    let stale = || eravon_cli::former::p7(eravon_cli::former::STALE, "状态已变化,操作未执行");
    let send = eravon_cli::send::asked(f);
    let mut rows: Vec<(&'static str, Out)>;
    let (call, value, tag, amount, o, source) = match token_of(f) {
        Some(token) => {
            let to = shared::send_plan(Some(&token), None, &to).map_err(p7)?;
            let token = token.trim().to_ascii_lowercase();
            let have = U256::from_be(&a1::chain::erc20_balance(&w.t, &w.table, &token, me)?.value);
            let amount = match shared::amount_flag(f, "--amount", "--amount-text", || shared::decimals_for(k.data, w.chain_id, Some(w), &token))? {
                Some(x) => x,
                None => all_left(all_of(have, || shared::decimals_for(k.data, w.chain_id, Some(w), &token)), true).map_err(cli)?.to_dec(),
            };
            let want = U256::from_dec(&amount).ok_or_else(|| Cf::Arg(format!("--amount 要是十进制整数:{amount}")))?;
            shared::send_amount(&want, &amount).map_err(p7)?;
            let at_hand = a1::precheck::funds(&w.t, &w.table, &token, me, &want.to_be())?;
            let call = a1::call::erc20_transfer(&token, &to, &want.to_be())?;
            let balance = U256::from_be(&at_hand).to_dec();
            let d = if shared::units_asked(f) { shared::decimals_for(k.data, w.chain_id, Some(w), &token) } else { None };
            rows = shared::units_rows(f, "amount", &amount, d);
            rows.extend(shared::units_rows(f, "balance", &balance, d));
            rows.extend(vec![("amount", Out::S(amount.clone())), ("balance", Out::S(balance)), ("to", Out::S(to)), ("token", Out::S(token.clone()))]);
            let tag = Tag::moving(Kind::Send, "", &token, &amount);
            (call, "0".to_string(), tag, amount, eravon_cli::send::Opts::of(f)?, None)
        }
        None => {
            let to = shared::send_plan(None, None, &to).map_err(p7)?;
            let call = a1::call::Call { to: to.clone(), data: Vec::new() };
            let e = eth_out(w, me, f, &call)?;
            rows = e.rows(f);
            rows.push(("to", Out::S(to)));
            rows.push(("token", Out::S(String::new())));
            let amount = e.want.to_dec();
            let tag = Tag::moving(Kind::Send, "", "", &amount);
            (call, amount.clone(), tag, amount, e.o, Some(e.source))
        }
    };
    rows.extend(shared::tx_rows(&call, &value));
    if !send {
        rows.push(("sent", Out::B(false)));
        rows.push(("why", Out::S("没给 --send true,故只把这一笔的字节交出来".into())));
        rows.extend(w.rows());
        return Ok(Done { rows, sent: None, unkept: None });
    }
    eravon_vault::session::need_open(s).map_err(eravon_cli::home::down)?;
    eravon_store::mirror::need_writable(k.data)?;
    if !still() {
        return Err(stale());
    }
    let mut d = eravon_cli::send::direct_ours(&key, &o, w, me, &call, &value, &eravon_cli::send::ours_in_flight(k.data, me, w.chain_id))?;
    if let Some(x) = source {
        d.fee_source = x;
    }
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
    Ok(Done { rows, sent: Some(Sent { tx: d.tx_hash.clone(), amount }), unkept })
}

pub fn move_former(k: &Keep<'_>, w: &Wire, s: &eravon_vault::session::Session, from: &str, me: &str, b: &crate::balance::Balances, still: &dyn Fn() -> bool) -> R<eravon_cli::former::Moved> {
    crate::mark::mark(crate::mark::FEATURE);
    eravon_vault::session::need_open(s)?;
    let tokens: Vec<String> = b.coins.iter().filter(|c| c.have.as_ref().is_ok_and(|x| x != "0")).map(|c| c.token.clone()).collect();
    let eth = b.native.as_ref().is_ok_and(|x| x != "0");
    let mut post = |p: &eravon_cli::former::Post<'_>| {
        let who = p.from.to_string();
        let key = move || s.own_key(&who, &who).map_err(|e| eravon_cli::fault::Fault::Arg(format!("{}:{}", e.name(), e.detail())));
        tx::post(k, w, p.from, &key, p.opts, p.call, p.value, &Tag::moving(Kind::Send, "", p.token, p.amount)).map_err(|f| eravon_cli::former::p7(&f.token, f.detail))
    };
    Ok(eravon_cli::former::run(w, from, me, &tokens, eth, &eravon_cli::send::Opts::default(), &mut post, still))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_leaves_the_escrow_of_orders_in_flight_where_it_is() {
        let n = |x: u64| U256::from_dec(&x.to_string()).unwrap_or(U256::ZERO);
        assert_eq!(spendable(&n(500), &n(120)).to_dec(), "380", "victim: a seller whose Max moves the escrow of an order in flight");
        assert_eq!(spendable(&n(100), &n(120)).to_dec(), "0");
        assert_eq!(spendable(&n(100), &n(0)).to_dec(), "100");
    }

    #[test]
    fn units_never_round() {
        let raw = |s: &str, d: u8| units(s, d).map(|v| v.to_dec()).map_err(|f| f.token);
        assert_eq!(raw("1.5", 6), Ok("1500000".into()));
        assert_eq!(raw("0.000001", 6), Ok("1".into()));
        assert_eq!(raw("12", 0), Ok("12".into()));
        assert_eq!(raw(".5", 1), Ok("5".into()));
        assert_eq!(raw("1,234.5", 6), Ok("1234500000".into()));
        assert_eq!(raw("０．５", 6), Ok("500000".into()));
        assert_eq!(raw("0.0000001", 6), Err("amount-too-precise".into()));
        assert_eq!(raw("0", 6), Err("E_P7_AMOUNT".into()));
        assert_eq!(amount_of("0", 6).map(|v| v.to_dec()).map_err(|f| f.token), Ok("0".into()), "an allowance taken back to zero converts");
        assert_eq!(raw("", 6), Err("amount-empty".into()));
        assert_eq!(raw("-1", 6), Err("amount-form".into()));
    }
}

pub const E_FLOW_NO_BRIDGE: &str = "E_FLOW_NO_BRIDGE";
pub const E_FLOW_IN_FLIGHT: &str = "E_FLOW_IN_FLIGHT";

fn p9(token: &str, why: impl Into<String>) -> eravon_cli::fault::Fault {
    eravon_cli::fault::Fault::Down { layer: "P9", token: token.to_string(), why: why.into() }
}

pub fn bridge_on(w: &Wire, to: u64) -> eravon_cli::fault::R<&'static str> {
    let r = crate::cross::route_of(None, w.chain_id, to)?;
    let at = r.spender;
    let (code, _) = eravon_chain::read::code(&w.t, &w.table, at, eravon_chain::seam::TAG_LATEST)?;
    if code.is_empty() {
        return Err(p9(E_FLOW_NO_BRIDGE, format!("链 {} 的 {at} 上没有码,这条链上没有官方桥", w.chain_id)));
    }
    Ok(at)
}

#[allow(clippy::too_many_arguments)]
pub fn deposit_out(k: &Keep<'_>, wire_of: &dyn Fn() -> eravon_cli::fault::R<Wire>, s: &eravon_vault::session::Session, me: &str, to: u64, f: &eravon_cli::shared::Flags, now: u64, still: &dyn Fn() -> bool) -> eravon_cli::fault::R<Done> {
    use eravon_cli::fault::Fault as Cf;
    use eravon_literals::json::Out;
    let w = &wire_of()?;
    let live = crate::flows::read(k.data, me).map_err(|(n, d)| p9(&n, d))?;
    if eravon_ethbridge::deposit::in_flight(&live, w.chain_id, to) {
        return Err(p9(E_FLOW_IN_FLIGHT, "上一笔存入还没到账,到了再存"));
    }
    let bridge = bridge_on(w, to)?;
    let kind = match crate::cross::route_of(None, w.chain_id, to)?.lane.way {
        eravon_literals::constants::Way::Bridge(b) => b.kind,
        _ => eravon_literals::ethbridge::BridgeKind::Op,
    };
    let call = eravon_ethbridge::deposit::call_for(kind, bridge).map(call_of).map_err(a1::fault::Fault::Form)?;
    let e = eth_out(w, me, f, &call)?;
    let amount = e.want.to_dec();
    let mut rows = e.rows(f);
    rows.extend(vec![("bridge", Out::S(bridge.to_ascii_lowercase())), ("fromChain", Out::N(w.chain_id)), ("toChain", Out::N(to))]);
    rows.extend(eravon_cli::shared::tx_rows(&call, &amount));
    if !eravon_cli::send::asked(f) {
        rows.push(("sent", Out::B(false)));
        rows.push(("why", Out::S("没给 --send true,故只把这一笔的字节交出来".into())));
        rows.extend(w.rows());
        return Ok(Done { rows, sent: None, unkept: None });
    }
    eravon_vault::session::need_open(s).map_err(eravon_cli::home::down)?;
    eravon_store::mirror::need_writable(k.data)?;
    if !still() {
        return Err(eravon_cli::former::p7(eravon_cli::former::STALE, "状态已变化,操作未执行"));
    }
    let key = || s.own_key(me, me).map_err(|e| Cf::Arg(format!("{}:{}", e.name(), e.detail())));
    let id = crate::flows::id_of(me, now, &amount);
    let book = crate::flows::Kept { data: k.data, me };
    let sender = Direct { key: &key, o: &e.o, w, me };
    let _signing = crate::flows::signing_until_return(&id);
    let mut d = match eravon_ethbridge::deposit::send(&book, &sender, crate::flows::deposit(&id, w.chain_id, to, me, &amount, now), &component_call(&call), &amount) {
        Ok(d) => d,
        Err(eravon_ethbridge::deposit::Failed::Unsaved((n, d))) => return Err(p9(&n, d)),
        Err(eravon_ethbridge::deposit::Failed::Send(err)) => return Err(err),
    };
    d.fee_source = e.source;
    let tag = Tag::moving(Kind::Deposit, "", "", &amount);
    let unkept = tx::keep(k, w, me, &call.to, &d.tx_hash, &tag).err();
    let verdict = d.verdict();
    rows.extend(d.rows());
    rows.push(("flow", Out::S(id.clone())));
    if let eravon_cli::send::Verdict::Reverted = verdict {
        eravon_ethbridge::deposit::reverted(&book, &id);
        return Err(Cf::Reverted { tx_hash: d.tx_hash.clone() });
    }
    if let Err(e) = &d.receipt {
        return Err(e.clone());
    }
    rows.extend(w.rows());
    Ok(Done { rows, sent: Some(Sent { tx: d.tx_hash.clone(), amount }), unkept })
}

pub(crate) fn call_of(c: eravon_ethbridge::abi::Call) -> a1::call::Call {
    a1::call::Call { to: c.to, data: c.data }
}

pub(crate) fn component_call(c: &a1::call::Call) -> eravon_ethbridge::abi::Call {
    eravon_ethbridge::abi::Call { to: c.to.clone(), data: c.data.clone() }
}

pub(crate) struct Direct<'a> {
    pub(crate) key: &'a dyn Fn() -> eravon_cli::fault::R<[u8; 32]>,
    pub(crate) o: &'a eravon_cli::send::Opts,
    pub(crate) w: &'a Wire,
    pub(crate) me: &'a str,
}

impl eravon_ethbridge::host::Sender for Direct<'_> {
    type Sent = eravon_cli::send::Delivered;
    type Fail = eravon_cli::fault::Fault;
    fn send(&self, call: &eravon_ethbridge::abi::Call, value: &str, note: &dyn Fn(&str) -> Result<(), String>) -> Result<Self::Sent, Self::Fail> {
        let noted = |tx: &str| note(tx).map_err(|why| eravon_cli::fault::Fault::Io(format!("搬钱的记录没记下这一笔:{why}")));
        eravon_cli::send::direct_noted(self.key, self.o, self.w, self.me, &call_of(call.clone()), value, &noted)
    }
    fn tx_of(&self, sent: &Self::Sent) -> String {
        sent.tx_hash.clone()
    }
}
