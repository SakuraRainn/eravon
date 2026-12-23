use eravon_literals::constants as k7;
use eravon_literals::json::Out;
use eravon_terms::u256::U256;
use eravon_wallet::swap as sw;

use super::face::{obj, s, said_opt};
use crate::house::coin::Form;
use crate::house::i18n::{filln_in, get, Key, Lang};
use crate::house::swap::{decimals, key_of, lack, quote_lack};
use crate::house::wallet::Wallet;

fn w(lang: Lang, k: Key) -> String {
    get(lang, k).0
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coin {
    pub key: String,
    pub name: String,
    pub have: Option<String>,
    pub said: Option<String>,
    pub held: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub label: String,
    pub value: String,
    pub warn: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Main {
    pub word: String,
    pub lit: bool,
    pub why: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub chain: u64,
    pub chain_name: String,
    pub chains: Vec<(u64, String)>,
    pub subs: Vec<String>,
    pub coins: Vec<Coin>,
    pub pays: Vec<Coin>,
    pub pay: Coin,
    pub get: Coin,
    pub wrap: bool,
    pub amount: String,
    pub out: String,
    pub slippage: u32,
    pub slippages: Vec<u32>,
    pub minutes: u32,
    pub minutes_all: Vec<u32>,
    pub rows: Vec<Row>,
    pub note: Option<String>,
    pub no_mev: Option<String>,
    pub sub: Option<String>,
    pub main: Main,
    pub quoting: bool,
    pub busy: bool,
    pub all_busy: bool,
    pub said: Option<crate::house::seller::Said>,
    pub half: Option<String>,
    pub min: Option<String>,
    pub legs: Option<usize>,
    pub eth_way: Option<crate::house::flows::EthWayView>,
    pub gasless: Option<Gl>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gl {
    pub on: bool,
    pub rows: Vec<Row>,
}

fn decimals_or(w: &Wallet, chain: u64, coin: Option<&str>) -> Option<u8> {
    decimals(w, chain, coin).or_else(|| {
        let t = coin?;
        if k7::weth(chain).is_some_and(|x| x.eq_ignore_ascii_case(t)) {
            return Some(k7::NATIVE_DECIMALS);
        }
        eravon_vault::tokens::factory().iter().find(|r| r.chain == chain && r.address.eq_ignore_ascii_case(t)).and_then(|r| r.decimals)
    })
}

fn name_of(chain: u64, lang: Lang, coin: Option<&str>) -> String {
    match coin {
        None => crate::house::coin::native_name(chain, lang),
        Some(t) => crate::house::coin::name(chain, lang, t),
    }
}

fn shown(lang: Lang, raw: &str, d: Option<u8>) -> String {
    crate::house::coin::figure(lang, raw, d.map(u64::from), Form::Full)
}

fn brief(lang: Lang, raw: &str, d: Option<u8>) -> String {
    crate::house::coin::short(lang, raw, d.map(u64::from))
}

pub fn held(w: &Wallet, chain: u64, pay: Option<&str>, seller: bool) -> U256 {
    let Some(t) = pay else { return U256::ZERO };
    if !seller {
        return U256::ZERO;
    }
    let Some(Ok(v)) = w.vaults.iter().find(|(c, _)| *c == chain).map(|(_, v)| v) else { return U256::ZERO };
    if !v.own {
        return U256::ZERO;
    }
    match &v.in_flight {
        Some(Ok(rows)) => rows.iter().filter(|(x, _)| x.eq_ignore_ascii_case(t)).fold(U256::ZERO, |a, (_, n)| a.overflowing_add(n).0),
        _ => U256::ZERO,
    }
}

pub fn have(w: &Wallet, chain: u64, coin: Option<&str>, seller: bool) -> Option<String> {
    let b = w.purse(chain)?.balances.as_ref().ok()?;
    let raw = match coin {
        None => b.native.as_ref().ok()?.clone(),
        Some(t) => b.coin(t)?.have.as_ref().ok()?.clone(),
    };
    let have = U256::from_dec(&raw)?;
    let (left, under) = have.overflowing_sub(&held(w, chain, coin, seller));
    Some(if under { "0".to_string() } else { left.to_dec() })
}

fn coin(w: &Wallet, chain: u64, lang: Lang, c: Option<&str>, seller: bool) -> Coin {
    let d = decimals_or(w, chain, c);
    let name = name_of(chain, lang, c);
    let raw = have(w, chain, c, seller);
    let have = raw.as_deref().map(|h| brief(lang, h, d));
    let said = have.as_ref().map(|h| format!("{} {h} {name}", get(lang, Key::WlHave).0));
    Coin { key: sw::coin_key(c), name, have, said, held: raw.is_some_and(|h| h != "0") }
}

pub fn coins(w: &Wallet, chain: u64, lang: Lang, seller: bool) -> Vec<Coin> {
    let mut v = vec![coin(w, chain, lang, None, seller)];
    if let Some(Ok(b)) = w.purse(chain).map(|p| &p.balances) {
        for c in &b.coins {
            v.push(coin(w, chain, lang, Some(&c.token), seller));
        }
    }
    if let Some(x) = k7::weth(chain) {
        if !v.iter().any(|c| c.key.eq_ignore_ascii_case(x)) {
            v.push(coin(w, chain, lang, Some(x), seller));
        }
    }
    v
}

fn rate(lang: Lang, q: &sw::Quote, dp: u8, dg: u8, pay: &str, get: &str) -> String {
    let f = |x: &U256, d: u8| x.to_dec().parse::<f64>().unwrap_or(0.0) / 10f64.powi(i32::from(d));
    let (a, o) = (f(&q.amount, dp), f(&q.out, dg));
    if a <= 0.0 || o <= 0.0 {
        return String::new();
    }
    let (one, r, other) = if o / a >= 1.0 { (pay, o / a, get) } else { (get, a / o, pay) };
    let raw = format!("{:.0}", r * 1e6);
    format!("1 {one} ≈ {} {other}", crate::house::coin::figure(lang, &raw, Some(6), Form::Full))
}

fn private_row(q: &sw::Quote) -> Option<String> {
    match &q.private {
        Some(sw::Private::Row(r)) => Some(eravon_chain::seam::parse_url(r).map(|u| u.host).unwrap_or_else(|_| r.clone())),
        _ => None,
    }
}

pub fn view(sh: &crate::shell::Shell, lang: Lang) -> Option<View> {
    let f = sh.desk.swap_form.as_ref()?;
    let empty = Wallet::default();
    let wl = sh.desk.sh.wallet.as_ref().unwrap_or(&empty);
    let seller = sh.desk.seat() == crate::house::shell::Seat::Seller;
    let chain = f.chain;
    let named = |c: u64| crate::house::coin::chain_name_in(lang, c, sh.settings.chain(c).and_then(|x| x.name.as_deref()));
    let chains: Vec<(u64, String)> = crate::house::sync::chains_of(&sh.desk.data, &sh.desk.addr, crate::house::sync::ALL).into_iter().map(|c| (c, named(c))).collect();
    let route = sw::route(chain, f.pay.as_deref(), f.get.as_deref());
    let wrap = matches!(route, sw::Route::Wrap | sw::Route::Unwrap);
    let (dp, dg) = (decimals_or(wl, chain, f.pay.as_deref()), decimals_or(wl, chain, f.get.as_deref()));
    let key = key_of(wl, f);
    let q = wl.quote.as_ref().filter(|q| key.as_ref() == Some(&q.key));
    let got = q.and_then(|q| q.got.as_ref().ok());
    let busy_of = |s| sh.key_busy(crate::task::Kind::Wallet, s);
    let quoting = busy_of(crate::house::action::Action::WlQuote) || (key.is_some() && q.is_none() && route.refusal().is_none());
    let pay_name = name_of(chain, lang, f.pay.as_deref());
    let get_name = name_of(chain, lang, f.get.as_deref());
    let out = got.map(|g| brief(lang, &g.out.to_dec(), dg)).unwrap_or_default();
    let mut rows: Vec<Row> = Vec::new();
    let row = |label: Key, value: String| Row { label: w(lang, label), value, warn: false };
    let mut note = None;
    let mut no_mev = None;
    if let (Some(g), Some(dp), Some(dg)) = (got, dp, dg) {
        if wrap {
            rows.push(row(Key::CandsTabQuotes, format!("1 {pay_name} = 1 {get_name}")));
            rows.push(row(Key::FlowRoute, format!("{} · {}", w(lang, if route == sw::Route::Wrap { Key::WlKindWrap } else { Key::WlKindUnwrap }), w(lang, Key::WlRouteWrap))));
        } else {
            rows.push(row(Key::CandsTabQuotes, rate(lang, g, dp, dg, &pay_name, &get_name)));
            if let Some(b) = g.impact_bps.filter(|b| *b >= k7::IMPACT_SHOWN_BPS) {
                rows.push(Row { label: w(lang, Key::WlImpact), value: filln_in(lang, Key::WlAbout, &[&format!("{}.{:01}%", b / 100, (b % 100) / 10)]), warn: true });
            }
            rows.push(row(Key::WlMinGet, format!("{} {get_name}", shown(lang, &g.min_out(f.slippage).to_dec(), Some(dg)))));
            let amount = format!("{} {pay_name}", shown(lang, &g.amount.to_dec(), Some(dp)));
            let approve = match g.way {
                sw::Way::None if f.pay.is_some() => Some(w(lang, Key::WlApproveNone)),
                sw::Way::None => None,
                sw::Way::Permit => Some(filln_in(lang, Key::WlApprovePermit, &[&amount])),
                sw::Way::Approve { reset: false } => Some(filln_in(lang, Key::WlApproveOnly, &[&amount])),
                sw::Way::Approve { reset: true } => Some(filln_in(lang, Key::WlApproveReset, &[&amount])),
            };
            if let Some(a) = approve {
                rows.push(row(Key::WlKindApprove, a));
            }
            rows.push(row(Key::FlowRoute, private_row(g).map_or_else(|| w(lang, Key::WlRouteSwap), |h| filln_in(lang, Key::WlRouteSwapOne, &[&h]))));
            note = match g.legs() {
                2 => Some(w(lang, Key::WlSwapNote2)),
                3 => Some(w(lang, Key::WlSwapNote3)),
                _ => None,
            };
            if let Some(sw::Private::Gone(_)) = g.private {
                no_mev = Some(w(lang, Key::WlNoMev));
            }
        }
        if let Ok(fee) = &g.fee_need {
            rows.push(row(Key::WlFee, filln_in(lang, Key::WlAbout, &[&crate::house::gasusd::fee(chain, lang, &fee.to_dec()).shown])));
        }
    }
    let legs = got.map(sw::Quote::legs);
    let word = match route {
        sw::Route::Wrap => w(lang, Key::WlKindWrap),
        sw::Route::Unwrap => w(lang, Key::WlKindUnwrap),
        _ => match legs {
            Some(n) if n > 1 => filln_in(lang, Key::WlSwapLegs, &[&n.to_string()]),
            _ => w(lang, Key::WlSwap),
        },
    };
    let busy = busy_of(crate::house::action::Action::WlSwap) || busy_of(crate::house::action::Action::WlWrap) || busy_of(crate::house::action::Action::WlUnwrap);
    let lacked = lack(sh, chain, f.pay.as_deref(), f.get.as_deref()).or_else(|| got.and_then(|g| quote_lack(wl, g)));
    let q_err = q.and_then(|q| q.got.as_ref().err());
    let pool_gone = q_err.is_some_and(|e| e.name == sw::E_SWAP_NO_POOL);
    let over = match (have(wl, chain, f.pay.as_deref(), seller), key.as_ref()) {
        (Some(h), Some(k)) => U256::from_dec(&h).zip(U256::from_dec(&k.amount)).is_some_and(|(h, a)| a.cmp_u(&h) == std::cmp::Ordering::Greater),
        _ => false,
    };
    let why = match (&lacked, q_err) {
        (Some(l), _) => Some(crate::house::refusal::line(lang, &l.name, &l.why)),
        (None, Some(e)) => Some(crate::house::refusal::line(lang, &e.name, &e.detail)),
        _ if over => Some(crate::house::refusal::line(lang, sw::E_SWAP_OVER, "")),
        _ => None,
    };
    let fee_chain = lacked.as_ref().map(|l| l.why.clone()).into_iter().chain(wl.said.as_ref().map(|x| x.detail.clone())).find_map(|d| eravon_cli::send::fee_gap(&d).and_then(|g| g.chain));
    let eth_way = fee_chain.and_then(|c| crate::house::flows::eth_way_view(sh, lang, c)).filter(|e| e.say.is_some() || e.chain != chain);
    let gl_shown = eravon_wallet::gasless::offered(chain, f.pay.as_deref(), f.get.as_deref());
    let gl_on = gl_shown && crate::house::swap::gasless_on(wl, f);
    let gl_got = wl.gl_quote.as_ref().filter(|(k, _)| key.as_ref().is_some_and(|x| x.chain == k.chain && x.amount == k.amount && x.pay == k.pay)).map(|(_, g)| g);
    let mut gl_rows: Vec<Row> = Vec::new();
    if let (true, Some(Ok(o)), Some(dp)) = (gl_on, gl_got, dp) {
        let eth = |v: &U256| format!("{} {get_name}", brief(lang, &v.to_dec(), Some(k7::NATIVE_DECIMALS)));
        gl_rows.push(row(Key::CandsTabQuotes, eth(&o.buy)));
        gl_rows.push(row(Key::WlMinGet, eth(&o.least)));
        gl_rows.push(row(Key::GlServiceFee, filln_in(lang, Key::GlServiceFeeValue, &[&shown(lang, &o.fee.to_dec(), Some(dp))])));
        gl_rows.push(row(Key::BoExpiry, eravon_orders::when::short(o.valid_to)));
        gl_rows.push(row(Key::FlowRoute, w(lang, Key::GlVia)));
    }
    if gl_on {
        rows = Vec::new();
        note = None;
        no_mev = None;
    }
    let gl_err = gl_got.and_then(|g| g.as_ref().err());
    if let Some(mine) = gl_err.filter(|e| e.name == eravon_wallet::gasless::E_GL_LOW).and_then(|e| eravon_wallet::gasless::low_of(&e.detail)) {
        let eth = format!("{} {get_name}", brief(lang, &mine.to_dec(), Some(k7::NATIVE_DECIMALS)));
        gl_rows.insert(0, row(Key::GlMine, filln_in(lang, Key::WlAbout, &[&eth])));
    }
    let lit = if gl_on { lacked.as_ref().is_none_or(|l| l.name == sw::E_UNWRAP_FEE || l.name == "E_V_PRECHECK") && matches!(gl_got, Some(Ok(_))) && !busy && !over } else { lacked.is_none() && !pool_gone && !over && got.is_some() && !busy && !quoting && (no_mev.is_none()) };
    let word = if gl_on { w(lang, Key::GlSign) } else { word };
    let why = if gl_on { gl_err.map(|e| crate::house::refusal::line(lang, &e.name, &e.detail)).or(why) } else { why };
    let sub = (seller && crate::house::orders::company_mode(&sh.desk.data, &sh.desk.addr).is_some()).then(|| w(lang, Key::WlOwnOnly));
    Some(View {
        chain,
        chain_name: named(chain),
        subs: chains.iter().map(|(c, _)| crate::house::flows::target_sub(sh, lang, *c)).collect(),
        chains,
        coins: coins(wl, chain, lang, seller),
        pays: coins(wl, chain, lang, seller).into_iter().filter(|c| c.held).collect(),
        pay: coin(wl, chain, lang, f.pay.as_deref(), seller),
        get: coin(wl, chain, lang, f.get.as_deref(), seller),
        wrap,
        amount: f.amount.clone(),
        out,
        slippage: f.slippage,
        slippages: k7::SLIPPAGE_BPS.to_vec(),
        minutes: f.minutes,
        minutes_all: k7::DEADLINE_MINS.to_vec(),
        rows,
        note,
        no_mev,
        sub,
        main: Main { word, lit, why: if lit { None } else { why } },
        quoting,
        busy,
        all_busy: sh.desk.flying.iter().any(|(k, x)| x.site == crate::house::desk::Site::Sheet(crate::house::swap::SWAP_ALL) && sh.tasks.in_flight(*k)),
        said: wl.said.clone(),
        half: wl.said.as_ref().filter(|x| x.tone == crate::house::seller::Tone::Bad).and_then(|_| crate::house::flows::half_on(sh, lang, chain, f.pay.as_deref(), true)),
        min: got.filter(|_| !wrap).map(|g| g.min_out(f.slippage).to_dec()),
        legs,
        eth_way,
        gasless: gl_shown.then_some(Gl { on: gl_on, rows: gl_rows }),
    })
}

impl View {
    pub fn out(&self, lang: Lang) -> Out {
        let coin = |c: &Coin| obj(vec![("have", c.have.clone().map_or(Out::Null, s)), ("key", s(c.key.clone())), ("name", s(c.name.clone())), ("said", c.said.clone().map_or(Out::Null, s))]);
        let n = |x: u32| Out::N(u64::from(x));
        obj(vec![
            ("all", Out::B(self.all_busy)),
            ("amount", s(self.amount.clone())),
            ("busy", Out::B(self.busy)),
            ("chainId", Out::N(self.chain)),
            ("chainName", s(self.chain_name.clone())),
            ("chains", Out::A(self.chains.iter().zip(&self.subs).map(|((c, n), sub)| obj(vec![("chainId", Out::N(*c)), ("name", s(n.clone())), ("sub", s(sub.clone()))])).collect())),
            ("coins", Out::A(self.coins.iter().map(coin).collect())),
            ("deadline", n(self.minutes)),
            ("deadlines", Out::A(self.minutes_all.iter().map(|m| obj(vec![("mins", n(*m)), ("word", s(filln_in(lang, Key::MinutesN, &[&m.to_string()])))])).collect())),
            ("get", coin(&self.get)),
            ("legs", self.legs.map_or(Out::Null, |l| Out::N(l as u64))),
            ("ethWay", self.eth_way.as_ref().map_or(Out::Null, |e| crate::house::flows::eth_way_out(e.chain, e))),
            ("main", obj(vec![("lit", Out::B(self.main.lit)), ("why", self.main.why.clone().map_or(Out::Null, s)), ("word", s(self.main.word.clone()))])),
            ("min", self.min.clone().map_or(Out::Null, s)),
            ("noMev", self.no_mev.clone().map_or(Out::Null, |t| obj(vec![("addBack", s(w(lang, Key::WlAddBack))), ("byTable", s(w(lang, Key::WlByTable))), ("text", s(t)), ("url", crate::house::swap::add_back_url(self.chain).map_or(Out::Null, s))]))),
            ("note", self.note.clone().map_or(Out::Null, s)),
            ("out", s(self.out.clone())),
            ("pay", coin(&self.pay)),
            ("pays", Out::A(self.pays.iter().map(coin).collect())),
            ("quoting", Out::B(self.quoting)),
            ("rows", Out::A(self.rows.iter().map(|r| obj(vec![("label", s(r.label.clone())), ("value", s(r.value.clone())), ("warn", Out::B(r.warn))])).collect())),
            ("half", self.half.clone().map_or(Out::Null, s)),
            ("said", said_opt(lang, self.said.as_ref())),
            ("slippage", n(self.slippage)),
            ("slippages", Out::A(self.slippages.iter().map(|b| n(*b)).collect())),
            ("sub", self.sub.clone().map_or(Out::Null, s)),
            ("title", s(w(lang, Key::WlSwap))),
            ("wrap", Out::B(self.wrap)),
            ("gasless", self.gasless.as_ref().map_or(Out::Null, |g| obj(vec![("on", Out::B(g.on)), ("rows", Out::A(g.rows.iter().map(|r| obj(vec![("label", s(r.label.clone())), ("value", s(r.value.clone())), ("warn", Out::B(r.warn))])).collect())), ("say", s(w(lang, Key::GlSay))), ("sub", s(w(lang, Key::GlSwitchSub))), ("word", s(w(lang, Key::GlSwitch))), ("foot", s(w(lang, Key::GlFoot)))]))),
        ])
    }
}

#[cfg(test)]
mod have_tests {
    use super::*;

    const USDC: &str = "0x0b2c639c533813f4aa9d7837caf62653d097ff85";

    fn wallet(own: bool) -> Wallet {
        let coin = eravon_wallet::balance::Coin { token: USDC.into(), symbol: "USDC".into(), decimals: Some(6), have: Ok("500000000".into()), worth: None };
        let b = eravon_wallet::balance::Balances { address: "0xa1".into(), native: Ok("0".into()), coins: vec![coin], fee_unread: false };
        let held = vec![(USDC.to_ascii_uppercase().replacen("0X", "0x", 1), U256::from_dec("120000000").expect("a number"))];
        let v = crate::house::wallet::Vault { chain: 10, own, in_flight: Some(Ok(held)), ..Default::default() };
        Wallet { purses: vec![crate::house::wallet::Purse { chain: 10, balances: Ok(b), formers: Vec::new() }], vaults: vec![(10, Ok(v))], ..Default::default() }
    }

    #[test]
    fn a_seller_own_vault_offers_its_balance_less_the_deposits_of_orders_in_flight() {
        assert_eq!(have(&wallet(true), 10, Some(USDC), true).as_deref(), Some("380000000"), "victim: a seller who swaps away the coin backing an order in flight");
        assert_eq!(have(&wallet(true), 10, Some(USDC), false).as_deref(), Some("500000000"), "a buyer's key backs no order");
        assert_eq!(have(&wallet(false), 10, Some(USDC), true).as_deref(), Some("500000000"), "a vault that is not this key holds the deposits itself");
        let c = coin(&wallet(true), 10, Lang::Zh, Some(USDC), true);
        assert_eq!(c.said.as_deref(), Some("可用 380 USDC"), "the sheet's available line names the coin in the wallet page's figure");
    }
}

pub fn card_rows(sh: &crate::shell::Shell, lang: Lang, verb: &str, args: &[(String, String)]) -> Vec<(String, String)> {
    let arg = |k: &str| args.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    let mut out = Vec::new();
    if verb.ends_with("-wallet-swap-cancel") {
        out.push((w(lang, Key::OrdersOrder), arg("flow").unwrap_or_default()));
        out.push((w(lang, Key::FlowRoute), w(lang, Key::GlVia)));
        out.push((w(lang, Key::BoActCancel), w(lang, Key::GlCancelNote)));
        return out;
    }
    if !(verb.ends_with("-wallet-swap") && arg("gasless").as_deref() == Some("true")) {
        return out;
    }
    let chain: u64 = arg("chain").and_then(|c| c.parse().ok()).unwrap_or(0);
    let usdc = eravon_wallet::gasless::usdc_on(chain);
    let dp = sh.desk.sh.wallet.as_ref().and_then(|wl| decimals_or(wl, chain, usdc));
    let pay = match (arg("amount-text"), arg("amount")) {
        (Some(t), _) => t,
        (None, Some(raw)) => shown(lang, &raw, dp),
        _ => String::new(),
    };
    out.push((w(lang, Key::WlKindPay), format!("{pay} USDC")));
    let got = sh.desk.sh.wallet.as_ref().and_then(|wl| wl.gl_quote.as_ref()).filter(|(k, _)| k.chain == chain).map(|(_, g)| g);
    match got {
        Some(Ok(o)) => {
            let eth = |v: &U256| format!("{} ETH", shown(lang, &v.to_dec(), Some(k7::NATIVE_DECIMALS)));
            out.push((w(lang, Key::WlMinGet), eth(&o.least)));
            out.push((w(lang, Key::GlServiceFee), filln_in(lang, Key::GlServiceFeeValue, &[&shown(lang, &o.fee.to_dec(), dp)])));
            out.push((w(lang, Key::BoExpiry), eravon_orders::when::short(o.valid_to)));
        }
        Some(Err(e)) => out.push((w(lang, Key::WlMinGet), crate::house::refusal::line(lang, &e.name, &e.detail))),
        None => out.push((w(lang, Key::WlMinGet), w(lang, Key::DoingQuote))),
    }
    out.push((w(lang, Key::FlowRoute), w(lang, Key::GlVia)));
    out
}
