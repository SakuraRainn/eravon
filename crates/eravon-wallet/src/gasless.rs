use eravon_chain::cow::{self as api, Said};
use eravon_cli::fault::{Fault as Cf, R as CR};
use eravon_cli::shared::Wire;
use eravon_literals::constants as k7;
use eravon_literals::json::Out;
use eravon_standard as a1;
use eravon_store::settings::{Flow, FlowStep};
use eravon_terms::u256::U256;

use crate::flows::{self as fl, Row, State, Wires};
use crate::send::Done;
use crate::tx::Keep;

pub const STEP_ORDER: &str = "order";
pub const KEEP_UID: &str = "uid";
pub const KEEP_VALID_TO: &str = "validTo";
pub const KEEP_LEAST: &str = "least";
pub const KEEP_BOUGHT: &str = "bought";
pub const KEEP_SERVICE_FEE: &str = "serviceFee";
pub const KEEP_APP_DATA: &str = "appData";
pub const KEEP_SIG: &str = "signature";
pub const KEEP_BLOCK: &str = "block";
pub const KEEP_ENDED: &str = "ended";
pub const KEEP_FILL_TX: &str = "fillTx";
pub const VIA: &str = "cow";

pub const E_GL_CHAIN: &str = "E_GL_CHAIN";
pub const E_GL_LOW: &str = "E_GL_LOW";
pub const E_GL_FEE: &str = "E_GL_FEE";
pub const E_GL_CHECK: &str = "E_GL_CHECK";
pub const E_GL_PERMIT: &str = "E_GL_PERMIT";
pub const E_GL_CODE: &str = "E_GL_CODE";
pub const E_GL_UID: &str = "E_GL_UID";
pub const E_GL_REFUSED: &str = "E_GL_REFUSED";
pub const E_GL_DOWN: &str = "E_GL_DOWN";
pub const E_GL_NOT_CANCELLED: &str = "E_GL_NOT_CANCELLED";
pub const E_GL_FILLED: &str = "E_GL_FILLED";

pub const NAMES: [&str; 11] = [E_GL_CHAIN, E_GL_LOW, E_GL_FEE, E_GL_CHECK, E_GL_PERMIT, E_GL_CODE, E_GL_UID, E_GL_REFUSED, E_GL_DOWN, E_GL_NOT_CANCELLED, E_GL_FILLED];

const ENDED_FILLED: &str = "filled";
const ENDED_EXPIRED: &str = "expired";
pub const KEEP_CANCEL_ASKED: &str = "cancelAsked";

fn p9(token: &str, why: impl Into<String>) -> Cf {
    Cf::Down { layer: "P9", token: token.to_string(), why: why.into() }
}

fn said<T>(s: Said<T>) -> CR<T> {
    match s {
        Said::Got(v) => Ok(v),
        Said::Refused(kind, detail) => Err(p9(E_GL_REFUSED, if detail.is_empty() { kind } else { format!("{kind}: {detail}") })),
        Said::Busy => Err(p9(E_GL_DOWN, "the order service asked to wait; try again in a minute")),
        Said::Down(d) => Err(p9(E_GL_DOWN, d)),
    }
}

pub fn usdc_on(chain: u64) -> Option<&'static str> {
    k7::cow_at(chain).and_then(|_| k7::cctp_at(chain)).map(|c| c.usdc)
}

pub fn offered(chain: u64, pay: Option<&str>, get: Option<&str>) -> bool {
    get.is_none() && usdc_on(chain).is_some_and(|u| pay.is_some_and(|p| p.eq_ignore_ascii_case(u)))
}

fn at_of(chain: u64) -> CR<(k7::CowAt, &'static str, &'static str, &'static str)> {
    let at = k7::cow_at(chain).ok_or_else(|| p9(E_GL_CHAIN, format!("chain {chain} has no gasless swap")))?;
    let settlement = k7::protocol(chain, k7::Protocol::CowSettlement).ok_or_else(|| p9(E_GL_CHAIN, format!("chain {chain} has no settlement contract")))?;
    let relayer = k7::protocol(chain, k7::Protocol::CowRelayer).ok_or_else(|| p9(E_GL_CHAIN, format!("chain {chain} has no vault relayer")))?;
    let usdc = usdc_on(chain).ok_or_else(|| p9(E_GL_CHAIN, format!("chain {chain} has no USDC")))?;
    Ok((at, settlement, relayer, usdc))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub chain: u64,
    pub sell: U256,
    pub buy: U256,
    pub least: U256,
    pub fee: U256,
    pub cap: U256,
    pub valid_to: u64,
}

impl Offer {
    pub fn out(&self) -> Out {
        let s = |x: &U256| Out::S(x.to_dec());
        Out::O(vec![
            ("buy", s(&self.buy)),
            ("chainId", Out::N(self.chain)),
            ("feeCap", s(&self.cap)),
            ("least", s(&self.least)),
            ("sell", s(&self.sell)),
            ("serviceFee", s(&self.fee)),
            ("validTo", Out::N(self.valid_to)),
            ("via", Out::S(VIA.to_string())),
        ])
    }
}

fn word(b: &[u8]) -> CR<[u8; 32]> {
    b.try_into().map_err(|_| p9(E_GL_CHECK, "the settlement contract answered a word of the wrong size"))
}

pub fn checked(w: &Wire, me: &str) -> CR<()> {
    let (_, settlement, relayer, _) = at_of(w.chain_id)?;
    if !a1::chain::has_code(&w.t, &w.table, settlement)? || !a1::chain::has_code(&w.t, &w.table, relayer)? {
        return Err(p9(E_GL_CHECK, "the settlement contract or its vault relayer has no code on this chain"));
    }
    let dom = a1::chain::call_raw(&w.t, &w.table, settlement, &a1::cow::selector(a1::cow::DOMAIN_SEPARATOR_CALL))?.value;
    if word(&dom)? != a1::cow::settlement_domain(w.chain_id, settlement)? {
        return Err(p9(E_GL_CHECK, "the settlement contract signs for another domain than this program expects"));
    }
    let rel = word(&a1::chain::call_raw(&w.t, &w.table, settlement, &a1::cow::selector(a1::cow::VAULT_RELAYER_CALL))?.value)?;
    if !a1::order::hex_of(&rel[12..]).eq_ignore_ascii_case(relayer) {
        return Err(p9(E_GL_CHECK, "the settlement contract names another vault relayer"));
    }
    if a1::chain::has_code(&w.t, &w.table, me)? {
        return Err(p9(E_GL_CODE, format!("{me} has code; the ETH would be paid with too little gas to reach it")));
    }
    Ok(())
}


fn hook(usdc: &str, me: &str, relayer: &str, amount: &U256, deadline: u64, sig: Vec<u8>) -> CR<String> {
    let p = a1::call::Permit { owner: me.to_string(), spender: relayer.to_string(), value: amount.to_be(), deadline, sig };
    let c = a1::call::erc20_permit(usdc, &p)?;
    Ok(a1::cow::app_data(k7::COW_APP_CODE, &c.to, &c.hex(), k7::COW_HOOK_GAS))
}

fn app_hash(app: &str) -> String {
    a1::order::hex_of(&eravon_terms::derive::keccak(app.as_bytes()))
}

fn floor_kept(buy: &U256, least: &U256) -> bool {
    buy.cmp_u(least) != std::cmp::Ordering::Less
}


pub fn quote(w: &Wire, me: &str, amount: &U256, slippage: u32) -> CR<Offer> {
    let (at, _, relayer, usdc) = at_of(w.chain_id)?;
    if amount.is_zero() {
        return Err(eravon_cli::former::p7(eravon_cli::former::AMOUNT, "the amount to sell is zero"));
    }
    let valid_to = a1::precheck::chain_now(&w.t, &w.table)?.saturating_add(k7::COW_VALID_SECS);
    let dummy = hook(usdc, me, relayer, amount, valid_to, vec![0u8; 65])?;
    let ask = api::QuoteAsk { sell_token: usdc.to_ascii_lowercase(), buy_token: k7::COW_BUY_ETH.to_string(), from: me.to_ascii_lowercase(), sell_amount: amount.to_dec(), app_data: dummy.clone(), app_data_hash: app_hash(&dummy), valid_to };
    let q = said(api::quote(&k7::cow_host(&at), at.net, &ask))?;
    let (sell, buy, fee) = (U256::from_dec(&q.sell).unwrap_or(U256::ZERO), U256::from_dec(&q.buy).unwrap_or(U256::ZERO), U256::from_dec(&q.fee).unwrap_or(U256::ZERO));
    let local = crate::swap::quote(w, me, Some(usdc), None, &sell)?;
    let least = crate::swap::min_out(&local.out, slippage);
    if !floor_kept(&buy, &least) {
        return Err(p9(E_GL_LOW, low_said(&buy, &least)));
    }
    let price = U256::from_dec(&eravon_chain::gas::price(&w.t, &w.table)?.0).unwrap_or(U256::ZERO);
    let gas_wei = price.mul_wide(&U256::from_u64(k7::COW_SETTLE_GAS));
    let gas_wei = U256([gas_wei.0[0], gas_wei.0[1], gas_wei.0[2], gas_wei.0[3]]);
    let one = if gas_wei.is_zero() { U256::ZERO } else { crate::swap::quote(w, me, None, Some(usdc), &gas_wei)?.out };
    let cap = one.mul_wide(&U256::from_u64(k7::COW_FEE_TIMES));
    let cap = U256([cap.0[0], cap.0[1], cap.0[2], cap.0[3]]);
    if fee.cmp_u(&cap) == std::cmp::Ordering::Greater {
        return Err(p9(E_GL_FEE, format!("the service fee {} is over {} (three times your own node's cost of settling)", fee.to_dec(), cap.to_dec())));
    }
    Ok(Offer { chain: w.chain_id, sell: *amount, buy, least, fee, cap, valid_to })
}

const LOW_UNDER: &str = " wei, under ";
const LOW_TAIL: &str = " wei from your own node's price";

fn low_said(buy: &U256, least: &U256) -> String {
    format!("the service offers {}{LOW_UNDER}{}{LOW_TAIL}", buy.to_dec(), least.to_dec())
}

pub fn low_of(detail: &str) -> Option<U256> {
    let (_, rest) = detail.split_once(LOW_UNDER)?;
    U256::from_dec(rest.split_once(LOW_TAIL)?.0)
}

fn open_on(flows: &[Flow], chain: u64) -> Option<&Flow> {
    flows.iter().find(|f| !f.handed && f.from == chain && matches!(k7::FlowKind::of(&f.kind), Some(k7::FlowKind::Gasless | k7::FlowKind::Swap)) && f.kept(KEEP_ENDED).is_none())
}

pub struct Ask<'a> {
    pub amount: U256,
    pub slippage: u32,
    pub send: bool,
    pub held: U256,
    pub flags: &'a eravon_cli::shared::Flags,
}

fn sign(s: &eravon_vault::session::Session, me: &str, digest: &[u8; 32]) -> CR<Vec<u8>> {
    let mut sk = s.own_key(me, me).map_err(|e| Cf::Arg(format!("{}:{}", e.name(), e.detail())))?;
    let sig = eravon_cli::shared::sign(&sk, digest);
    for b in sk.iter_mut() {
        *b = 0;
    }
    let _ = std::hint::black_box(&sk);
    Ok(a1::order::bytes_of("签名", &sig?)?)
}

fn placed_of(f: &Flow) -> CR<api::Placed> {
    let k = |n: &str| f.kept(n).unwrap_or_default().to_string();
    let app = k(KEEP_APP_DATA);
    Ok(api::Placed { sell_token: f.coin.clone(), buy_token: k7::COW_BUY_ETH.to_string(), receiver: f.key.clone(), sell_amount: f.amount.clone(), buy_amount: k(KEEP_LEAST), valid_to: k(KEEP_VALID_TO).parse().unwrap_or(0), app_data_hash: app_hash(&app), app_data: app, from: f.key.clone(), signature: k(KEEP_SIG) })
}

fn submit(w: &Wire, data: &str, me: &str, f: &Flow) -> CR<String> {
    let (at, ..) = at_of(f.from)?;
    let uid = said(api::place(&k7::cow_host(&at), at.net, &placed_of(f)?))?;
    let mine = f.kept(KEEP_UID).unwrap_or_default();
    if !uid.eq_ignore_ascii_case(mine) {
        return Err(p9(E_GL_UID, format!("the service answered order {uid}, not the order signed here {mine}")));
    }
    let _ = w;
    fl::change(data, me, &f.id, |x| {
        fl::step_mut(x, STEP_ORDER).state = fl::LANDED.into();
    })
    .map_err(|why| Cf::Io(format!("the order went out but its record did not change: {why}")))?;
    Ok(uid)
}

pub fn order_out(k: &Keep<'_>, w: &Wire, s: &eravon_vault::session::Session, me: &str, a: &Ask<'_>, now: u64, still: &dyn Fn() -> bool) -> CR<Done> {
    eravon_literals::trace::mark(eravon_literals::trace::Feature::P9);
    let (_, settlement, relayer, usdc) = at_of(w.chain_id)?;
    let live = fl::read(k.data, me).map_err(|(n, d)| p9(&n, d))?;
    if open_on(&live, w.chain_id).is_some() {
        return Err(p9(crate::swap::E_SWAP_IN_FLIGHT, format!("a swap on chain {} is not settled yet; wait for it or cancel it first", w.chain_id)));
    }
    let have = U256::from_be(&a1::chain::erc20_balance(&w.t, &w.table, usdc, me)?.value);
    let avail = crate::send::spendable(&have, &a.held);
    if a.amount.cmp_u(&avail) == std::cmp::Ordering::Greater {
        return Err(p9(crate::swap::E_SWAP_OVER, format!("over what can be used: {} available, {} asked", avail.to_dec(), a.amount.to_dec())));
    }
    checked(w, me)?;
    let (token_domain, nonce) = a1::chain::permit_facts(&w.t, &w.table, usdc, me)?.ok_or_else(|| p9(E_GL_PERMIT, "the token gives no permit facts; nothing was signed"))?;
    let offer = quote(w, me, &a.amount, a.slippage)?;
    let mut rows: Vec<(&'static str, Out)> = vec![("action", Out::S("gasless".into())), ("offer", offer.out())];
    if !a.send {
        rows.push(("sent", Out::B(false)));
        rows.push(("why", Out::S("no --send true; only the order that would be signed is shown".into())));
        rows.extend(w.rows());
        return Ok(Done { rows, sent: None, unkept: None });
    }
    eravon_vault::session::need_open(s).map_err(eravon_cli::home::down)?;
    eravon_store::mirror::need_writable(k.data)?;
    if !still() {
        return Err(eravon_cli::former::p7(eravon_cli::former::STALE, "the state changed; nothing was signed"));
    }
    let permit = a1::call::permit_digest(&token_domain, me, relayer, &a.amount.to_be(), &nonce, offer.valid_to)?;
    let app = hook(usdc, me, relayer, &a.amount, offer.valid_to, sign(s, me, &permit)?)?;
    let app_word: [u8; 32] = eravon_terms::derive::keccak(app.as_bytes());
    let valid_to = u32::try_from(offer.valid_to).map_err(|_| p9(E_GL_CHECK, "the expiry does not fit an order"))?;
    let order = a1::cow::Order { sell_token: usdc.to_string(), buy_token: k7::COW_BUY_ETH.to_string(), receiver: me.to_string(), sell_amount: a.amount.to_be(), buy_amount: offer.least.to_be(), valid_to, app_data: app_word };
    let digest = a1::cow::order_digest(&a1::cow::settlement_domain(w.chain_id, settlement)?, &order)?;
    let sig = sign(s, me, &digest)?;
    let uid = a1::order::hex_of(&a1::cow::uid(&digest, me, valid_to)?);
    let id = fl::id_of(me, now, &uid);
    let mut f = record(&id, w.chain_id, me, usdc, &a.amount, &offer, &uid, &app, &a1::order::hex_of(&sig), now);
    f.put(KEEP_BLOCK, &eravon_chain::read::height(&w.t, &w.table)?.0.to_string());
    fl::begin(k.data, me, f.clone()).map_err(|(n, d)| p9(&n, d))?;
    let _signing = fl::signing_until_return(&id);
    rows.push(("flow", Out::S(id.clone())));
    rows.push(("uid", Out::S(uid.clone())));
    match submit(w, k.data, me, &f) {
        Ok(_) => {
            rows.push(("sent", Out::B(true)));
            rows.extend(w.rows());
            Ok(Done { rows, sent: None, unkept: None })
        }
        Err(e) => Err(Cf::Waits { stop: Box::new(e), flow: id, state: State::Unsubmitted.word().to_string(), at: None }),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn record(id: &str, chain: u64, me: &str, usdc: &str, amount: &U256, o: &Offer, uid: &str, app: &str, sig: &str, now: u64) -> Flow {
    let mut keep = vec![
        (KEEP_APP_DATA.to_string(), app.to_string()),
        (fl::KEEP_GET.to_string(), k7::FLOW_COIN_NATIVE.to_string()),
        (KEEP_LEAST.to_string(), o.least.to_dec()),
        (KEEP_SERVICE_FEE.to_string(), o.fee.to_dec()),
        (KEEP_SIG.to_string(), sig.to_string()),
        (KEEP_UID.to_string(), uid.to_ascii_lowercase()),
        (KEEP_VALID_TO.to_string(), o.valid_to.to_string()),
    ];
    keep.sort();
    Flow {
        id: id.to_string(),
        kind: k7::FLOW_GASLESS.to_string(),
        from: chain,
        to: chain,
        coin: usdc.to_ascii_lowercase(),
        amount: amount.to_dec(),
        key: me.to_ascii_lowercase(),
        steps: vec![FlowStep { step: STEP_ORDER.into(), chain, state: fl::SIGNING.into(), tx: String::new() }],
        keep,
        next_at: Some(o.valid_to),
        hands: false,
        began: now,
        handed: false,
        extra: Vec::new(),
    }
}

fn traded(w: &Wire, f: &Flow, uid: &[u8]) -> Result<Option<(String, U256, String)>, (String, String)> {
    let Some(settlement) = k7::protocol(f.from, k7::Protocol::CowSettlement) else { return Ok(None) };
    let start: u64 = f.kept(KEEP_BLOCK).and_then(|x| x.parse().ok()).unwrap_or(0);
    let (head, _) = eravon_chain::read::height(&w.t, &w.table).map_err(|e| (e.name().to_string(), e.detail()))?;
    let end = head.min(start.saturating_add(k7::COW_TRADE_SPAN));
    let owner = format!("0x{:0>64}", f.key.trim_start_matches("0x").to_ascii_lowercase());
    let ask = eravon_chain::read::LogAsk::named(Some(settlement), vec![vec![a1::order::hex_of(&a1::cow::trade_topic())], vec![owner]], 1, start, eravon_chain::seam::Upto::Block(end));
    let (logs, _) = eravon_chain::read::logs_asked_whole(&w.t, &w.table, &ask).map_err(|e| (e.name().to_string(), e.detail()))?;
    for l in logs {
        let data = l.get("data").and_then(|x| x.as_str()).and_then(|x| a1::order::bytes_of("data", x).ok()).unwrap_or_default();
        let Ok(t) = a1::cow::trade_of(&data) else { continue };
        if t.uid == uid {
            let tx = l.get("transactionHash").and_then(|x| x.as_str()).unwrap_or_default().to_ascii_lowercase();
            let solver = eravon_chain::read::transaction(&w.t, &w.table, &tx).ok().and_then(|(t, _)| t.get("from").and_then(|x| x.as_str()).map(str::to_ascii_lowercase)).unwrap_or_default();
            return Ok(Some((tx, U256::from_be(&t.buy_amount), solver)));
        }
    }
    Ok(None)
}

fn ended(data: &str, me: &str, f: &mut Flow, how: &str) {
    f.put(KEEP_ENDED, how);
    let _ = fl::change(data, me, &f.id, |x| x.put(KEEP_ENDED, how));
}

fn chain_says_filled(found: Option<&(String, U256, String)>, _service: &str) -> bool {
    found.is_some()
}


pub fn judge(data: &str, me: &str, wires: Wires<'_>, now: u64, mut f: Flow) -> Option<Row> {
    let row = |f: Flow, state: State, unread: Option<(String, String)>| {
        let explorer = f.kept(KEEP_FILL_TX).and_then(|tx| k7::explorer_tx(f.from, tx));
        Some(Row { flow: f, state, explorer, unread, resume: false })
    };
    if f.kept(KEEP_ENDED).is_some() {
        let _ = fl::done(data, me, &f.id);
        return None;
    }
    let placed = fl::step(&f, STEP_ORDER).is_some_and(|s| s.state == fl::LANDED);
    let waiting = if placed { State::Open } else { State::Unsubmitted };
    let w = match wires(f.from) {
        Ok(w) => w,
        Err(why) => return row(f, waiting, Some((fl::E_FLOW_UNREAD.to_string(), why))),
    };
    let uid = a1::order::bytes_of("uid", f.kept(KEEP_UID).unwrap_or_default()).unwrap_or_default();
    let chain_now = match a1::precheck::chain_now(&w.t, &w.table) {
        Ok(t) => t,
        Err(e) => return row(f, waiting, Some((e.name(), e.detail()))),
    };
    let found = match traded(&w, &f, &uid) {
        Ok(x) => x,
        Err(e) => return row(f, waiting, Some(e)),
    };
    let host = k7::cow_at(f.from).map(|at| (k7::cow_host(&at), at.net));
    let service = match &host {
        Some((h, net)) if found.is_none() && placed => match api::status(h, net, f.kept(KEEP_UID).unwrap_or_default()) {
            Said::Got(s) => s.status,
            _ => String::new(),
        },
        _ => String::new(),
    };
    let valid_to: u64 = f.kept(KEEP_VALID_TO).and_then(|x| x.parse().ok()).unwrap_or(0);
    let v = verdict(chain_says_filled(found.as_ref(), &service), chain_now, valid_to, &service, f.kept(KEEP_CANCEL_ASKED).is_some());
    if v == Verdict::Filled {
        let (tx, bought, solver) = found.unwrap_or((String::new(), U256::ZERO, String::new()));
        f.put(KEEP_BOUGHT, &bought.to_dec());
        f.put(KEEP_FILL_TX, &tx);
        let (b, t) = (bought.to_dec(), tx.clone());
        let _ = fl::change(data, me, &f.id, |x| {
            x.put(KEEP_BOUGHT, &b);
            x.put(KEEP_FILL_TX, &t);
        });
        if !tx.is_empty() {
            let _ = crate::tx::write_gasless(data, me, &w, &tx, &f, &solver);
        }
        ended(data, me, &mut f, ENDED_FILLED);
        return row(f, State::Filled, None);
    }
    let _ = now;
    match v {
        Verdict::Expired => {
            ended(data, me, &mut f, ENDED_EXPIRED);
            row(f, State::Expired, None)
        }
        Verdict::Unconfirmed => row(f, State::Unconfirmed, None),
        Verdict::CancelAsked => row(f, State::CancelAsked, None),
        Verdict::Filled | Verdict::Waiting => row(f, waiting, None),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Filled,
    Expired,
    Unconfirmed,
    CancelAsked,
    Waiting,
}

fn verdict(filled: bool, chain_now: u64, valid_to: u64, service: &str, asked: bool) -> Verdict {
    if filled {
        return Verdict::Filled;
    }
    if chain_now > valid_to {
        return Verdict::Expired;
    }
    match service {
        "fulfilled" => Verdict::Unconfirmed,
        _ if asked || service == "cancelled" => Verdict::CancelAsked,
        _ => Verdict::Waiting,
    }
}

fn waits(token: &str, why: impl Into<String>, r: &Row) -> Cf {
    Cf::Waits { stop: Box::new(p9(token, why)), flow: r.flow.id.clone(), state: r.state.word().to_string(), at: r.flow.next_at }
}

#[allow(clippy::too_many_arguments)]
pub fn next_out(k: &Keep<'_>, wires: Wires<'_>, _s: &eravon_vault::session::Session, me: &str, _signer: &str, row: &Row, _f: &eravon_cli::shared::Flags, _now: u64, still: &dyn Fn() -> bool) -> CR<Done> {
    if row.state != State::Unsubmitted || row.flow.kept(KEEP_CANCEL_ASKED).is_some() {
        return Err(waits(crate::cross::E_FLOW_NOTHING_NEXT, format!("this order is {}; nothing waits for a hand", row.state.word()), row));
    }
    let w = wires(row.flow.from).map_err(|why| p9(fl::E_FLOW_UNREAD, why))?;
    if !still() {
        return Err(eravon_cli::former::p7(eravon_cli::former::STALE, "the state changed; nothing was sent"));
    }
    let uid = submit(&w, k.data, me, &row.flow)?;
    let mut rows: Vec<(&'static str, Out)> = vec![("action", Out::S("gasless".into())), ("flow", Out::S(row.flow.id.clone())), ("sent", Out::B(true)), ("uid", Out::S(uid))];
    rows.extend(w.rows());
    Ok(Done { rows, sent: None, unkept: None })
}

pub fn cancel_out(k: &Keep<'_>, wires: Wires<'_>, s: &eravon_vault::session::Session, me: &str, id: &str, send: bool, now: u64) -> CR<Done> {
    let row = fl::judge_id(k.data, me, wires, &fl::ask_circle, now, id).map_err(|(n, d)| p9(&n, d))?.ok_or_else(|| p9(crate::cross::E_FLOW_NO_FLOW, format!("no order {id} in flight")))?;
    if k7::FlowKind::of(&row.flow.kind) != Some(k7::FlowKind::Gasless) {
        return Err(p9(crate::cross::E_FLOW_NO_FLOW, format!("{id} is not a gasless order")));
    }
    match row.state {
        State::Filled => return Err(p9(E_GL_FILLED, format!("the order was filled; {} wei came in", row.flow.kept(KEEP_BOUGHT).unwrap_or_default()))),
        State::Open | State::Unconfirmed | State::Unsubmitted | State::CancelAsked => {}
        _ => return Err(waits(crate::cross::E_FLOW_NOTHING_NEXT, format!("this order is {}; there is nothing to cancel", row.state.word()), &row)),
    }
    let (at, settlement, ..) = at_of(row.flow.from)?;
    let uid = row.flow.kept(KEEP_UID).unwrap_or_default().to_string();
    let w = wires(row.flow.from).map_err(|why| p9(fl::E_FLOW_UNREAD, why))?;
    let mut rows: Vec<(&'static str, Out)> = vec![("action", Out::S("gasless-cancel".into())), ("flow", Out::S(id.to_string())), ("uid", Out::S(uid.clone()))];
    if !send {
        rows.push(("sent", Out::B(false)));
        rows.extend(w.rows());
        return Ok(Done { rows, sent: None, unkept: None });
    }
    let digest = a1::cow::cancel_digest(&a1::cow::settlement_domain(row.flow.from, settlement)?, &[a1::order::bytes_of("uid", &uid)?]);
    let sig = a1::order::hex_of(&sign(s, me, &digest)?);
    match api::cancel(&k7::cow_host(&at), at.net, &uid, &sig) {
        Said::Got(()) => {
            fl::change(k.data, me, id, |x| x.put(KEEP_CANCEL_ASKED, &now.to_string())).map_err(|why| Cf::Io(format!("the cancel went out but its record did not change: {why}")))?;
            rows.push(("cancelAsked", Out::B(true)));
            rows.push(("validTo", Out::S(row.flow.kept(KEEP_VALID_TO).unwrap_or_default().to_string())));
            rows.extend(w.rows());
            Ok(Done { rows, sent: None, unkept: None })
        }
        _ => {
            let now_row = fl::judge_id(k.data, me, wires, &fl::ask_circle, now, id).ok().flatten();
            if now_row.as_ref().is_some_and(|r| r.state == State::Filled) {
                return Err(p9(E_GL_FILLED, "the order was filled before the cancel went through"));
            }
            Err(p9(E_GL_NOT_CANCELLED, "the cancel could not be confirmed; the order stays open until it expires"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_low_refusal_carries_your_own_nodes_price() {
        let said = low_said(&U256::from_u64(5), &U256::from_u64(29_280_000_000_000_000));
        assert_eq!(low_of(&said), Some(U256::from_u64(29_280_000_000_000_000)), "victim: one told the service's price is low without seeing the price it was held to");
        assert_eq!(low_of(&format!("E_GL_LOW: {said}")), Some(U256::from_u64(29_280_000_000_000_000)));
        assert_eq!(low_of("the service answered 500"), None);
    }

    #[test]
    fn an_order_ends_only_by_what_the_chain_shows() {
        assert_eq!(verdict(true, 100, 200, "cancelled", true), Verdict::Filled, "victim: one told cancelled while the trade went through after the cancel was answered");
        assert_eq!(verdict(false, 100, 200, "expired", false), Verdict::Waiting, "the service saying expired before the chain's time passes the expiry ends nothing");
        assert_eq!(verdict(true, 100, 200, "", false), Verdict::Filled, "an order never answered as placed is still filled when the chain shows its trade");
        assert_eq!(verdict(false, 201, 200, "open", true), Verdict::Expired, "only the chain's time past the expiry with no trade ends it unfilled");
        assert_eq!(verdict(false, 100, 200, "fulfilled", false), Verdict::Unconfirmed);
        assert_eq!(verdict(false, 100, 200, "open", true), Verdict::CancelAsked);
    }
}
