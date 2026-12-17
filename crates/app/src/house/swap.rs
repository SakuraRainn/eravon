use eravon_literals::constants as k7;
use eravon_literals::json::Out;
use eravon_terms::u256::U256;
use eravon_wallet::swap as sw;

use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::desk::{Site, SwapForm};
use crate::house::seller::{Said, Tone};
use crate::house::wallet::Wallet;
use crate::shell::Shell;

pub const SWAP_SHEET: &str = "wallet-swap";
pub const SWAP_ALL: &str = "wallet-swap-all";
pub const SWAP_QUOTE: &str = "wallet-swap-quote";

const OWN_FLAGS: [&str; 5] = ["from-token", "to-token", "slippage-bps", "deadline-mins", "via"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuoteKey {
    pub chain: u64,
    pub pay: Option<String>,
    pub get: Option<String>,
    pub amount: String,
}

#[derive(Clone, Debug)]
pub struct QuoteRead {
    pub key: QuoteKey,
    pub at: u64,
    pub got: Result<sw::Quote, Said>,
}

impl QuoteRead {
    pub fn fresh(&self, key: &QuoteKey, now: u64) -> bool {
        self.key == *key && now.saturating_sub(self.at) < k7::QUOTE_KEEP_SECS
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lack {
    pub name: String,
    pub why: String,
}

impl Lack {
    fn named(name: &str) -> Lack {
        Lack { name: name.to_string(), why: crate::house::refusal::what(crate::lang::lang(), name).unwrap_or_default() }
    }

    pub fn refusal(&self) -> String {
        format!("{}:{}", self.name, self.why)
    }
}

fn coin_arg(a: &Act, k: &str) -> Result<Option<String>, String> {
    match a.opt(k).map(str::trim) {
        None | Some("") => Ok(None),
        Some(x) if x == k7::FLOW_COIN_NATIVE => Ok(None),
        Some(x) => sw::coin_of(Some(x)).map_err(|f| format!("{}:{}", f.name(), f.detail())),
    }
}

fn whole(a: &Act, k: &str) -> Result<Option<u64>, String> {
    a.opt(k).map(str::trim).filter(|x| !x.is_empty()).map(|x| x.parse::<u64>().map_err(|_| format!("{k} 要整数,给的是 {x:?}"))).transpose()
}

fn tier(f: Result<u32, eravon_cli::fault::Fault>) -> Result<u32, String> {
    f.map_err(|e| format!("{}:{}", e.name(), e.detail()))
}

fn argv(a: &Act) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    let mut put = |k: &str, x: &str| {
        v.push(format!("--{k}"));
        v.push(x.to_string());
    };
    for (k, x) in &a.args {
        let k = k.as_str();
        if (crate::house::exec::wallet::SEND_FLAGS.contains(&k) && k != "to" && k != "token") || OWN_FLAGS.contains(&k) {
            put(k, x.trim());
        }
    }
    match (a.opt("units"), a.opt("amount")) {
        (Some(u), _) => put("amount", u.trim()),
        (None, Some(x)) if x != "all" && !x.trim().is_empty() => put("amount-text", x.trim()),
        _ => {}
    }
    if a.opt("send").is_none() {
        put("send", "true");
    }
    v
}

fn flags(a: &Act) -> Result<eravon_cli::shared::Flags, String> {
    eravon_cli::shared::Flags::read(&argv(a)).map_err(|m| format!("{m:?}"))
}

fn home_of(sh: &Shell) -> Vec<u64> {
    crate::house::sync::chains_of(&sh.desk.data, &sh.desk.addr, crate::house::sync::ALL)
}

pub fn swappable(chain: u64) -> bool {
    k7::swap_at(chain).is_some() || k7::weth(chain).is_some()
}

pub fn first_chain(sh: &Shell) -> Option<u64> {
    home_of(sh).into_iter().find(|c| swappable(*c))
}

fn chain_given(sh: &Shell, a: &Act) -> Result<u64, String> {
    let home = home_of(sh);
    match whole(a, "chain")? {
        Some(c) if home.contains(&c) || home.is_empty() => Ok(c),
        Some(c) => Err(format!("{}:{c}", eravon_cli::deskops::chain::E_CHAIN_NOT_ADDED)),
        None => match home.as_slice() {
            [one] => Ok(*one),
            [] => Ok(crate::house::coin::here(&sh.desk.data, &sh.desk.addr)),
            many => Err(format!("{}:{}", eravon_cli::deskops::chain::E_CHAIN_PICK, many.iter().map(u64::to_string).collect::<Vec<_>>().join("、"))),
        },
    }
}

pub fn swaps_on(sh: &Shell, chain: u64) -> Vec<&eravon_wallet::flows::Row> {
    sh.desk.sh.flows.as_ref().map(|f| f.live().iter().filter(|r| r.flow.kind == k7::FLOW_SWAP && r.flow.from == chain).collect()).unwrap_or_default()
}

pub fn swaps(sh: &Shell) -> Vec<&eravon_wallet::flows::Row> {
    sh.desk.sh.flows.as_ref().map(|f| f.live().iter().filter(|r| r.flow.kind == k7::FLOW_SWAP).collect()).unwrap_or_default()
}

fn unadded(sh: &Shell, chain: u64) -> Option<Lack> {
    (!home_of(sh).contains(&chain)).then(|| Lack { name: eravon_cli::deskops::chain::E_CHAIN_NOT_ADDED.to_string(), why: chain.to_string() })
}

pub fn lack(sh: &Shell, chain: u64, pay: Option<&str>, get: Option<&str>) -> Option<Lack> {
    if let Some(l) = unadded(sh, chain) {
        return Some(l);
    }
    if let Some(no) = sw::route(chain, pay, get).refusal() {
        return Some(Lack::named(no));
    }
    if let Some(w) = sh.send_why(chain) {
        return Some(Lack { name: "E_APP_WRITE".to_string(), why: w });
    }
    let pool = sw::route(chain, pay, get) == sw::Route::Pool;
    if pool && swaps_on(sh, chain).iter().any(|r| !sw::resumable(&r.flow, pay)) {
        return Some(Lack::named(sw::E_SWAP_IN_FLIGHT));
    }
    None
}


pub fn quote_lack(w: &Wallet, q: &sw::Quote) -> Option<Lack> {
    if q.route != sw::Route::Unwrap {
        return None;
    }
    let need = q.fee_need.as_ref().ok()?;
    let have = w.purse(q.chain)?.balances.as_ref().ok()?.native.as_ref().ok().and_then(|x| U256::from_dec(x))?;
    (need.cmp_u(&have) == std::cmp::Ordering::Greater).then(|| Lack::named(sw::E_UNWRAP_FEE))
}

pub fn decimals(w: &Wallet, chain: u64, coin: Option<&str>) -> Option<u8> {
    match coin {
        None => Some(k7::NATIVE_DECIMALS),
        Some(t) => w.decimals_of(chain, t).and_then(|d| u8::try_from(d).ok()),
    }
}

pub fn key_of(w: &Wallet, f: &SwapForm) -> Option<QuoteKey> {
    let d = decimals(w, f.chain, f.pay.as_deref())?;
    let raw = eravon_literals::units::units_of(f.amount.trim(), d).ok()?;
    U256::from_dec(&raw).filter(|x| !x.is_zero())?;
    Some(QuoteKey { chain: f.chain, pay: f.pay.clone(), get: f.get.clone(), amount: raw })
}

fn default_get(w: &Wallet, chain: u64, pay: Option<&str>) -> Option<String> {
    let listed: Vec<String> = w.purse(chain).and_then(|p| p.balances.as_ref().ok()).map(|b| b.coins.iter().map(|c| c.token.to_ascii_lowercase()).collect()).unwrap_or_default();
    let factory = eravon_vault::tokens::factory();
    let usdc = factory.iter().find(|t| t.chain == chain && t.label == "USDC").map(|t| t.address.clone());
    match pay {
        None => usdc.or_else(|| listed.first().cloned()),
        Some(_) => None,
    }
}

impl Wallet {
    #[allow(clippy::too_many_arguments)]
    pub fn quote_on(&mut self, data: &str, me: &str, chain: u64, pay: Option<String>, get: Option<String>, flags: &eravon_cli::shared::Flags, now: u64) {
        let got = (|| -> Result<(String, sw::Quote), Said> {
            let w = crate::house::wallet::wire_once(data, me, chain, flags).map_err(|f| crate::house::wallet::bad(eravon_wallet::fault::lift(f)))?;
            crate::house::gasusd::read_on(&w, crate::house::desk::wall_now());
            let d = || match pay.as_deref() {
                None => Some(k7::NATIVE_DECIMALS),
                Some(t) => eravon_cli::shared::decimals_for(data, chain, Some(&w), t),
            };
            let raw = eravon_cli::shared::amount_given(flags, d).map_err(|f| crate::house::wallet::bad(eravon_wallet::fault::lift(f)))?.ok_or_else(|| Said::bad(eravon_cli::former::AMOUNT, crate::house::i18n::t(crate::house::i18n::Key::SwapAmountNeeded)))?;
            let amount = U256::from_dec(&raw).ok_or_else(|| Said::bad(eravon_cli::former::AMOUNT, crate::fill!(crate::house::i18n::Key::SwapAmountNotInt; raw.clone())))?;
            sw::read_quote(&w, me, pay.as_deref(), get.as_deref(), &amount).map(|q| (raw, q)).map_err(crate::house::wallet::bad)
        })();
        let (amount, got) = match got {
            Ok((raw, q)) => (raw, Ok(q)),
            Err(e) => (flags.opt(eravon_cli::shared::AMOUNT_FLAG).unwrap_or_default(), Err(e)),
        };
        self.quote = Some(QuoteRead { key: QuoteKey { chain, pay, get, amount }, at: now, got });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn gasless_quote_on(&mut self, data: &str, me: &str, chain: u64, pay: Option<String>, flags: &eravon_cli::shared::Flags, slippage: u32) {
        let mut raw = String::new();
        let got = (|| -> Result<eravon_wallet::gasless::Offer, Said> {
            let w = crate::house::wallet::wire_once(data, me, chain, flags).map_err(|f| crate::house::wallet::bad(eravon_wallet::fault::lift(f)))?;
            let d = || pay.as_deref().and_then(|t| eravon_cli::shared::decimals_for(data, chain, Some(&w), t));
            raw = eravon_cli::shared::amount_given(flags, d).map_err(|f| crate::house::wallet::bad(eravon_wallet::fault::lift(f)))?.ok_or_else(|| Said::bad(eravon_cli::former::AMOUNT, crate::house::i18n::t(crate::house::i18n::Key::SwapAmountNeeded)))?;
            let amount = U256::from_dec(&raw).ok_or_else(|| Said::bad(eravon_cli::former::AMOUNT, crate::fill!(crate::house::i18n::Key::SwapAmountNotInt; raw.clone())))?;
            eravon_wallet::gasless::quote(&w, me, &amount, slippage).map_err(|f| crate::house::wallet::bad(eravon_wallet::fault::lift(f)))
        })();
        self.gl_quote = Some((QuoteKey { chain, pay, get: None, amount: raw }, got));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn gasless_send(&mut self, s: &eravon_vault::session::Session, data: &str, me: &str, chain: u64, ask: &Ask, seller: bool, now: u64, still: &dyn Fn() -> bool) {
        if !self.me.eq_ignore_ascii_case(me) {
            return self.key_changed(me);
        }
        let k = eravon_wallet::tx::Keep { data, writer: crate::house::seam::WRITER, owner: me };
        let mut asked = String::new();
        let got = crate::house::wallet::wire_once(data, me, chain, &ask.flags).and_then(|w| {
            let held = held_on(data, me, chain, ask.pay.as_deref(), seller).map_err(|e| eravon_cli::fault::Fault::Down { layer: "P9", token: e.name.clone(), why: e.detail.clone() })?;
            let d = || ask.pay.as_deref().and_then(|t| eravon_cli::shared::decimals_for(data, chain, Some(&w), t));
            let raw = eravon_cli::shared::amount_given(&ask.flags, d)?.ok_or_else(|| eravon_cli::fault::Fault::Arg("--amount (or --amount-text) is needed".into()))?;
            asked = raw.clone();
            let amount = U256::from_dec(&raw).ok_or_else(|| eravon_cli::fault::Fault::Arg(format!("--amount takes a whole number: {raw}")))?;
            let a = eravon_wallet::gasless::Ask { amount, slippage: ask.slippage, send: eravon_cli::send::asked(&ask.flags), held, flags: &ask.flags };
            eravon_wallet::gasless::order_out(&k, &w, s, me, &a, now, still)
        });
        if let Err(f) = &got {
            let said = crate::house::wallet::bad(eravon_wallet::fault::lift(f.clone()));
            if [eravon_wallet::gasless::E_GL_LOW, eravon_wallet::gasless::E_GL_FEE].contains(&said.name.as_str()) {
                self.gl_quote = Some((QuoteKey { chain, pay: ask.pay.clone(), get: None, amount: asked }, Err(said)));
            }
        }
        self.landed_out(s, data, me, got, crate::house::i18n::Key::GlPlacedSaid);
    }

    pub fn gasless_cancel(&mut self, s: &eravon_vault::session::Session, data: &str, me: &str, id: &str, send: bool, now: u64) {
        if !self.me.eq_ignore_ascii_case(me) {
            return self.key_changed(me);
        }
        let k = eravon_wallet::tx::Keep { data, writer: crate::house::seam::WRITER, owner: me };
        let wires = crate::house::flows::wires(data.to_string(), me.to_string());
        let got = eravon_wallet::gasless::cancel_out(&k, &wires, s, me, id, send, now);
        self.landed_out(s, data, me, got, crate::house::i18n::Key::GlCancelledSaid);
    }

    pub fn swap_all_on(&mut self, data: &str, me: &str, chain: u64, pay: Option<String>, get: Option<String>, seller: bool) {
        let got = (|| -> Result<String, Said> {
            let w = crate::house::orders::wire_on(data, me, chain)?;
            let held = held_on(data, me, chain, pay.as_deref(), seller)?;
            sw::all_of(&w, me, pay.as_deref(), get.as_deref(), &held).map(|v| v.to_dec()).map_err(|f| crate::house::wallet::bad(eravon_wallet::fault::lift(f)))
        })();
        self.swap_all = Some((chain, pay, got));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn swap_send(&mut self, s: &eravon_vault::session::Session, data: &str, me: &str, chain: u64, ask: &Ask, seller: bool, now: u64, still: &dyn Fn() -> bool) {
        if !self.me.eq_ignore_ascii_case(me) {
            return self.key_changed(me);
        }
        let k = eravon_wallet::tx::Keep { data, writer: crate::house::seam::WRITER, owner: me };
        let route = sw::route(chain, ask.pay.as_deref(), ask.get.as_deref());
        let wire = || crate::house::wallet::wire_once(data, me, chain, &ask.flags);
        let got = match route {
            sw::Route::Wrap | sw::Route::Unwrap => wire().and_then(|w| sw::wrap_out(&k, &w, s, me, &ask.flags, route == sw::Route::Unwrap, still).map(|d| (d, route))),
            _ => wire().and_then(|w| {
                let held = held_on(data, me, chain, ask.pay.as_deref(), seller).map_err(|e| eravon_cli::fault::Fault::Down { layer: "P9", token: e.name.clone(), why: e.detail.clone() })?;
                let a = sw::SwapAsk { flags: &ask.flags, pay: ask.pay.clone(), get: ask.get.clone(), slippage: ask.slippage, minutes: ask.minutes, via_table: ask.via_table, seen: ask.seen.clone(), held };
                sw::swap_out(&k, &w, s, me, &a, now, still).map(|(d, _)| (d, route))
            }),
        };
        let said = match route {
            sw::Route::Wrap => crate::house::i18n::Key::WlWrappedSaid,
            sw::Route::Unwrap => crate::house::i18n::Key::WlUnwrappedSaid,
            _ => crate::house::i18n::Key::WlSwappedSaid,
        };
        let failed = got.as_ref().err().map(|f| eravon_wallet::fault::lift(f.clone()).token);
        self.landed_out(s, data, me, got.map(|(d, _)| d), said);
        if let (Some(name), sw::Route::Pool) = (failed, route) {
            self.quote_on(data, me, chain, ask.pay.clone(), ask.get.clone(), &ask.flags, crate::house::desk::wall_now());
            if name == sw::E_SWAP_NO_PERMIT {
                if let Some(QuoteRead { got: Ok(q), .. }) = self.quote.as_mut() {
                    if q.way == sw::Way::Permit {
                        q.way = sw::Way::Approve { reset: !q.allowance.is_zero() };
                    }
                }
            }
        }
    }

    pub fn revoke_send(&mut self, s: &eravon_vault::session::Session, data: &str, me: &str, chain: u64, take: &sw::Take<'_>, flags: &eravon_cli::shared::Flags, still: &dyn Fn() -> bool) {
        if !self.me.eq_ignore_ascii_case(me) {
            return self.key_changed(me);
        }
        let k = eravon_wallet::tx::Keep { data, writer: crate::house::seam::WRITER, owner: me };
        let got = crate::house::wallet::wire_once(data, me, chain, flags).and_then(|w| sw::revoke_out(&k, &w, s, me, flags, take, still));
        self.landed_out(s, data, me, got, crate::house::i18n::Key::WlRevokedSaid);
    }

    fn key_changed(&mut self, me: &str) {
        let e = Said::bad("E_APP_KEY_CHANGED", crate::fill!(crate::house::i18n::Key::WlKeyChanged; me.to_string(), self.me));
        self.sent_out = Some(Err(eravon_cli::fault::Fault::Down { layer: "desk", token: e.name.clone(), why: e.detail.clone() }));
        self.said = Some(e);
    }

    fn landed_out(&mut self, s: &eravon_vault::session::Session, data: &str, me: &str, got: eravon_cli::fault::R<eravon_wallet::send::Done>, said: crate::house::i18n::Key) {
        match got {
            Ok(done) => {
                self.sent_out = Some(Ok(eravon_cli::answer::ok(done.rows)));
                let Some(x) = done.sent else { return };
                self.said = Some(match done.unkept {
                    Some(e) => Said::bad("E_P7_KEEP", crate::fill!(crate::house::i18n::Key::P7KeepSaid; x.tx.clone(), e.token.clone(), e.detail.clone())),
                    None => Said::ok(format!("{} · {}", crate::house::i18n::t(said), x.tx)),
                });
                self.quote = None;
                self.reload(s, data, me);
            }
            Err(f) => {
                self.said = Some(crate::house::wallet::bad(eravon_wallet::fault::lift(f.clone())));
                self.sent_out = Some(Err(f));
            }
        }
    }
}

pub(crate) fn held_on(data: &str, me: &str, chain: u64, pay: Option<&str>, seller: bool) -> Result<U256, Said> {
    let Some(token) = pay else { return Ok(U256::ZERO) };
    if !seller || !crate::house::wallet::own_vault(data, me) {
        return Ok(U256::ZERO);
    }
    let v = crate::house::wallet::vault_read(data, me, chain)?;
    match v.in_flight {
        Some(Ok(rows)) => Ok(rows.iter().filter(|(t, _)| t.eq_ignore_ascii_case(token)).fold(U256::ZERO, |a, (_, x)| a.overflowing_add(x).0)),
        Some(Err(e)) => Err(e),
        None => Ok(U256::ZERO),
    }
}

pub struct Ask {
    pub gasless: bool,
    pub flags: eravon_cli::shared::Flags,
    pub pay: Option<String>,
    pub get: Option<String>,
    pub slippage: u32,
    pub minutes: u32,
    pub via_table: bool,
    pub seen: sw::Seen,
}

pub(crate) fn run(sh: &mut Shell, a: &Act) -> Option<crate::house::act::Said> {
    Some(match a.step {
        Step::WlSwapForm => form(sh, a),
        Step::WlQuote => quote(sh, a),
        Step::WlSwap | Step::WlWrap | Step::WlUnwrap => swap(sh, a),
        Step::WlRevoke => revoke(sh, a),
        Step::WlSwapCancel => cancel(sh, a),
        _ => return None,
    })
}

fn me_of(sh: &mut Shell) -> Result<String, String> {
    let me = crate::house::shell::current_key(&sh.desk.data, sh.desk.seat()).unwrap_or_default();
    if me.is_empty() {
        return Err("E_APP_NO_KEY:这一席还没有钥".to_string());
    }
    if sh.desk.sh.wallet.is_none() {
        sh.desk.sh.wallet = Some(Wallet { me: me.to_ascii_lowercase(), ..Default::default() });
    }
    Ok(me)
}

fn form(sh: &mut Shell, a: &Act) -> crate::house::act::Said {
    if a.opt("open") == Some("false") {
        sh.desk.swap_form = None;
        if let Some(w) = sh.desk.sh.wallet.as_mut() {
            w.quote = None;
            w.swap_all = None;
            if w.said.as_ref().is_some_and(|s| s.tone == Tone::Bad) {
                w.said = None;
            }
        }
        sh.desk.tr.push(Step::WlSwapForm, eravon_literals::trace::Feature::P9, "close".to_string());
        return Ok("close".to_string());
    }
    me_of(sh)?;
    let opening = a.opt("open") == Some("true") || sh.desk.swap_form.is_none();
    if a.opt("open") == Some("true") && sh.desk.sh.seller.page() != Some(crate::house::seller::Page::Wallet) && !sh.go_page_now(Some(crate::house::seller::Page::Wallet)) {
        return Err(crate::house::i18n::t(crate::house::i18n::Key::GoodsAskSave));
    }
    if opening {
        let f = open_form(sh, a)?;
        sh.desk.open_swap(f);
        if let Some(w) = sh.desk.sh.wallet.as_mut() {
            w.quote = None;
            w.swap_all = None;
            if w.said.as_ref().is_some_and(|s| s.tone == Tone::Bad) {
                w.said = None;
            }
        }
    }
    let w = sh.desk.sh.wallet.clone().unwrap_or_default();
    let mut f = sh.desk.swap_form.clone().ok_or_else(|| "先打开兑换单".to_string())?;
    if !opening {
        if let Some(c) = whole(a, "chain")? {
            if c != f.chain {
                if !home_of(sh).contains(&c) {
                    return Err(format!("{}:{c}", eravon_cli::deskops::chain::E_CHAIN_NOT_ADDED));
                }
                f = SwapForm { chain: c, pay: None, get: default_get(&w, c, None), amount: String::new(), ..f };
            }
        }
        if a.opt("from-token").is_some() {
            f.pay = coin_arg(a, "from-token")?;
            if f.pay == f.get {
                f.get = None;
            }
        }
        if a.opt("to-token").is_some() {
            f.get = coin_arg(a, "to-token")?;
        }
        if a.opt("flip") == Some("true") {
            std::mem::swap(&mut f.pay, &mut f.get);
            f.amount.clear();
        }
        if let Some(x) = a.opt("amount") {
            f.amount = x.trim().to_string();
        }
        if let Some(g) = a.opt("gasless") {
            f.gasless = Some(g == "true");
        }
    }
    if !eravon_wallet::gasless::offered(f.chain, f.pay.as_deref(), f.get.as_deref()) {
        f.gasless = None;
    }
    if let Some(b) = whole(a, "slippage-bps")? {
        f.slippage = tier(sw::slippage_of(Some(b)))?;
    }
    if let Some(m) = whole(a, "deadline-mins")? {
        f.minutes = tier(sw::minutes_of(Some(m)))?;
    }
    let all = a.opt("all") == Some("true");
    sh.desk.swap_form = Some(f.clone());
    if all {
        let seller = sh.desk.seat() == crate::house::shell::Seat::Seller;
        let (chain, pay, get) = (f.chain, f.pay.clone(), f.get.clone());
        let go = sh.spawn_wallet_at(Site::Sheet(SWAP_ALL), crate::house::flow::Ask::Asked, move |_s, data, me, mut w, _t| {
            w.swap_all_on(data, me, chain, pay, get, seller);
            w
        });
        sh.started(go)?;
    } else {
        requote(sh);
    }
    let said = format!("{} {} → {} {}", f.chain, sw::coin_key(f.pay.as_deref()), sw::coin_key(f.get.as_deref()), f.amount);
    sh.desk.tr.push(Step::WlSwapForm, eravon_literals::trace::Feature::P9, said.clone());
    Ok(said)
}

fn open_form(sh: &Shell, a: &Act) -> Result<SwapForm, String> {
    let w = sh.desk.sh.wallet.clone().unwrap_or_default();
    if let Some(id) = a.opt("flow") {
        let r = swaps(sh).into_iter().find(|r| r.flow.id == id).ok_or_else(|| format!("{}:没有这一笔兑换记录 {id}", sw::E_SWAP_IN_FLIGHT))?;
        let pay = sw::coin_back(&r.flow.coin);
        let get = r.flow.kept(eravon_wallet::flows::KEEP_GET).and_then(sw::coin_back);
        let d = decimals(&w, r.flow.from, pay.as_deref()).unwrap_or(k7::NATIVE_DECIMALS);
        let amount = eravon_literals::units::units_text(&r.flow.amount, d, false);
        return Ok(SwapForm { chain: r.flow.from, pay, get, amount, slippage: k7::SLIPPAGE_DEFAULT_BPS, minutes: k7::DEADLINE_DEFAULT_MINS, gasless: None });
    }
    let chain = match whole(a, "chain")? {
        Some(c) => c,
        None => first_chain(sh).or_else(|| home_of(sh).first().copied()).ok_or_else(|| format!("{}:家里还没有链", sw::E_SWAP_NO_CONTRACT))?,
    };
    let pay = coin_arg(a, "from-token")?;
    let get = match a.opt("to-token") {
        Some(_) => coin_arg(a, "to-token")?,
        None => default_get(&w, chain, pay.as_deref()),
    };
    Ok(SwapForm { chain, pay, get, amount: String::new(), slippage: k7::SLIPPAGE_DEFAULT_BPS, minutes: k7::DEADLINE_DEFAULT_MINS, gasless: a.opt("gasless").map(|g| g == "true") })
}

pub fn gasless_on(w: &Wallet, f: &SwapForm) -> bool {
    if !eravon_wallet::gasless::offered(f.chain, f.pay.as_deref(), f.get.as_deref()) {
        return false;
    }
    f.gasless.unwrap_or_else(|| {
        let native = w.purse(f.chain).and_then(|p| p.balances.as_ref().ok()).and_then(|b| b.native.as_ref().ok()).and_then(|n| U256::from_dec(n));
        let need = w.quote.as_ref().filter(|q| q.key.chain == f.chain).and_then(|q| q.got.as_ref().ok()).and_then(|q| q.fee_need.as_ref().ok().copied());
        match (native, need) {
            (Some(n), Some(f)) => n.cmp_u(&f) == std::cmp::Ordering::Less,
            (Some(n), None) => n.is_zero(),
            (None, _) => false,
        }
    })
}

pub(crate) fn requote(sh: &mut Shell) {
    let Some(f) = sh.desk.swap_form.clone() else { return };
    let Some(w) = sh.desk.sh.wallet.as_ref() else { return };
    let Some(key) = key_of(w, &f) else { return };
    if gasless_on(w, &f) {
        if w.gl_quote.as_ref().is_some_and(|(k, _)| *k == QuoteKey { get: None, ..key.clone() }) || sh.act_in_flight(crate::task::Kind::Wallet, Step::WlQuote) {
            return;
        }
        let a = Act::with(Step::WlQuote, &[("chain", &key.chain.to_string()), ("from-token", &sw::coin_key(key.pay.as_deref())), ("to-token", k7::FLOW_COIN_NATIVE), ("units", &key.amount), ("gasless", "true"), ("slippage-bps", &f.slippage.to_string())]);
        let _ = quote(sh, &a);
        return;
    }
    if sw::route(f.chain, f.pay.as_deref(), f.get.as_deref()).refusal().is_some() {
        return;
    }
    let now = crate::house::desk::wall_now();
    if w.quote.as_ref().is_some_and(|q| q.fresh(&key, now)) {
        return;
    }
    if sh.act_in_flight(crate::task::Kind::Wallet, Step::WlQuote) {
        return;
    }
    let a = Act::with(Step::WlQuote, &[("chain", &key.chain.to_string()), ("from-token", &sw::coin_key(key.pay.as_deref())), ("to-token", &sw::coin_key(key.get.as_deref())), ("units", &key.amount)]);
    let _ = spawn_quote(sh, &a, key.chain, key.pay, key.get);
}

fn spawn_quote(sh: &mut Shell, a: &Act, chain: u64, pay: Option<String>, get: Option<String>) -> crate::house::act::Said {
    let flags = flags(a)?;
    let now = crate::house::desk::wall_now();
    let go = sh.spawn_wallet_at(Site::Sheet(SWAP_QUOTE), crate::house::flow::Ask::Asked, move |_s, data, me, mut w, _t| {
        if w.me.is_empty() {
            w.me = me.to_ascii_lowercase();
        }
        w.quote_on(data, me, chain, pay, get, &flags, now);
        w
    });
    sh.started(go)?;
    Ok("quote".to_string())
}

fn quote(sh: &mut Shell, a: &Act) -> crate::house::act::Said {
    me_of(sh)?;
    let chain = chain_given(sh, a)?;
    let (pay, get) = (coin_arg(a, "from-token")?, coin_arg(a, "to-token")?);
    if let Some(l) = lack(sh, chain, pay.as_deref(), get.as_deref()).filter(|l| l.name != "E_APP_WRITE" && l.name != sw::E_SWAP_IN_FLIGHT) {
        return Err(l.refusal());
    }
    let said = format!("{chain} {} → {}", sw::coin_key(pay.as_deref()), sw::coin_key(get.as_deref()));
    if gasless_of(a)? {
        if !eravon_wallet::gasless::offered(chain, pay.as_deref(), get.as_deref()) {
            return Err(format!("{}:the gas-free swap only sells USDC for ETH on Ethereum or Base", eravon_wallet::gasless::E_GL_CHAIN));
        }
        let flags = flags(a)?;
        let slippage = tier(sw::slippage_of(whole(a, "slippage-bps")?))?;
        let go = sh.spawn_wallet_at(Site::Sheet(SWAP_QUOTE), crate::house::flow::Ask::Asked, move |_s, data, me, mut w, _t| {
            if w.me.is_empty() {
                w.me = me.to_ascii_lowercase();
            }
            w.gasless_quote_on(data, me, chain, pay, &flags, slippage);
            w
        });
        sh.started(go)?;
        sh.desk.tr.push(Step::WlQuote, eravon_literals::trace::Feature::P9, said.clone());
        return Ok(said);
    }
    spawn_quote(sh, a, chain, pay, get)?;
    sh.desk.tr.push(Step::WlQuote, eravon_literals::trace::Feature::P9, said.clone());
    Ok(said)
}

fn gasless_of(a: &Act) -> Result<bool, String> {
    match a.opt("gasless").map(str::trim) {
        None | Some("") | Some("false") => Ok(false),
        Some("true") => Ok(true),
        Some(x) => Err(format!("E_ARG:--gasless takes true or false: {x:?}")),
    }
}

fn cancel(sh: &mut Shell, a: &Act) -> crate::house::act::Said {
    me_of(sh)?;
    let id = a.opt("flow").map(str::trim).filter(|x| !x.is_empty()).ok_or_else(|| "E_ARG:--flow is needed".to_string())?.to_string();
    let fl = flags(a)?;
    let send = eravon_cli::send::asked(&fl);
    let now = sh.desk.pace_now();
    let said = format!("cancel {id}");
    let i2 = id.clone();
    sh.spawn_wallet_at(Site::Page, true, move |s, data, me, mut w, _t| {
        if w.me.is_empty() {
            w.me = me.to_ascii_lowercase();
        }
        w.gasless_cancel(s, data, me, &i2, send, now);
        w
    });
    sh.desk.tr.push(Step::WlSwapCancel, eravon_literals::trace::Feature::P9, said.clone());
    Ok(said)
}

fn swap(sh: &mut Shell, a: &Act) -> crate::house::act::Said {
    me_of(sh)?;
    let window = a.opt("send").is_none();
    let chain = chain_given(sh, a)?;
    let (mut pay, mut get) = (coin_arg(a, "from-token")?, coin_arg(a, "to-token")?);
    if matches!(a.step, Step::WlWrap | Step::WlUnwrap) {
        match sw::wrap_pair(chain, a.step == Step::WlUnwrap) {
            Ok(p) => (pay, get) = p,
            Err(r) => return Err(unadded(sh, chain).unwrap_or_else(|| Lack::named(r.refusal().unwrap_or_default())).refusal()),
        }
    }
    let fl = flags(a)?;
    let sending = eravon_cli::send::asked(&fl);
    if let Some(l) = lack(sh, chain, pay.as_deref(), get.as_deref()).filter(|l| sending || l.name != "E_APP_WRITE") {
        return Err(l.refusal());
    }
    let slippage = tier(sw::slippage_of(whole(a, "slippage-bps")?))?;
    let minutes = tier(sw::minutes_of(whole(a, "deadline-mins")?))?;
    let via_table = match a.opt("via").map(str::trim) {
        None | Some("") => false,
        Some(sw::VIA_TABLE) => true,
        Some(x) => return Err(format!("E_ARG:--via 只收 {},给的是 {x:?}", sw::VIA_TABLE)),
    };
    let seen = sw::Seen { min_out: a.opt("min").and_then(U256::from_dec), legs: whole(a, "legs")?.map(|n| n as usize) };
    let seller = sh.desk.seat() == crate::house::shell::Seat::Seller;
    let gasless = gasless_of(a)?;
    if gasless && !eravon_wallet::gasless::offered(chain, pay.as_deref(), get.as_deref()) {
        return Err(format!("{}:the gas-free swap only sells USDC for ETH on Ethereum or Base", eravon_wallet::gasless::E_GL_CHAIN));
    }
    let ask = Ask { gasless, flags: fl, pay, get, slippage, minutes, via_table, seen };
    if window {
        sh.desk.retry_on(crate::task::Kind::Wallet, a.clone());
    }
    let now = sh.desk.pace_now();
    let step = a.step;
    sh.spawn_wallet_at(Site::Sheet(SWAP_SHEET), true, move |s, data, me, mut w, t| {
        let t = *t;
        if w.me.is_empty() {
            w.me = me.to_ascii_lowercase();
        }
        if ask.gasless {
            w.gasless_send(s, data, me, chain, &ask, seller, now, &move || t.live());
        } else {
            w.swap_send(s, data, me, chain, &ask, seller, now, &move || t.live());
        }
        w
    });
    let said = format!("{} {chain} {}", step.name(), a.opt("units").or(a.opt("amount")).unwrap_or("all"));
    sh.desk.tr.push(step, eravon_literals::trace::Feature::P9, said.clone());
    Ok(said)
}

fn revoke(sh: &mut Shell, a: &Act) -> crate::house::act::Said {
    let me = me_of(sh)?;
    let flow = match a.opt("flow").map(str::trim).filter(|x| !x.is_empty()) {
        None => None,
        Some(id) => Some(eravon_wallet::flows::read(&sh.desk.data, &me).map_err(|(n, d)| format!("{n}:{d}"))?.into_iter().find(|f| f.id == id).ok_or_else(|| format!("{}:没有这一条在途记录 {id}", eravon_wallet::cross::E_FLOW_NO_FLOW))?),
    };
    let (chain, token, spender, signer) = match &flow {
        Some(f) => {
            let token = eravon_wallet::flows::coin_of(f).map(str::to_string).ok_or_else(|| format!("{}:这一条记录没有授权可收回", eravon_wallet::cross::E_FLOW_NOTHING_NEXT))?;
            let spender = f.kept(eravon_wallet::flows::KEEP_SPENDER).map(str::to_string);
            if spender.as_deref().is_some_and(|x| !k7::spender_known(f.from, x)) {
                return Err(format!("{}:{} 不在链 {} 能被授权的合约之列", sw::E_SWAP_NO_CONTRACT, spender.unwrap_or_default(), f.from));
            }
            (f.from, token, spender, (!f.key.is_empty()).then(|| f.key.clone()))
        }
        None => (chain_given(sh, a)?, coin_arg(a, "token")?.ok_or_else(|| "E_ARG:要 --token(付出的那一枚币)".to_string())?, None, None),
    };
    let fl = flags(a)?;
    if eravon_cli::send::asked(&fl) {
        if let Some(w) = sh.send_why(chain) {
            return Err(format!("E_APP_WRITE:{w}"));
        }
    }
    if spender.is_none() && k7::protocol(chain, k7::Protocol::UniRouter).is_none() {
        return Err(Lack::named(sw::E_SWAP_NO_CONTRACT).refusal());
    }
    let said = format!("{chain} {token}");
    let t2 = token.clone();
    sh.spawn_wallet_at(Site::Page, true, move |s, data, me, mut w, t| {
        let t = *t;
        if w.me.is_empty() {
            w.me = me.to_ascii_lowercase();
        }
        let take = sw::Take { token: &t2, spender: spender.as_deref(), signer: signer.as_deref() };
        w.revoke_send(s, data, me, chain, &take, &fl, &move || t.live());
        w
    });
    sh.desk.tr.push(Step::WlRevoke, eravon_literals::trace::Feature::P9, said.clone());
    Ok(said)
}

pub fn quote_out(w: &Wallet, bps: u32) -> Result<Out, Said> {
    match w.quote.as_ref().map(|q| &q.got) {
        Some(Ok(q)) => Ok(q.out(bps)),
        Some(Err(e)) => Err(e.clone()),
        None => Err(Said::bad("E_OUTCOME_LOST", "wallet-quote")),
    }
}

pub fn flow_words(lang: crate::lang::Lang, w: Option<&Wallet>, r: &eravon_wallet::flows::Row) -> (String, String) {
    use crate::house::i18n::{filln_in, get, Key};
    let f = &r.flow;
    let chain = f.from;
    let name = |c: Option<&str>| match c {
        None => crate::house::coin::native_name(chain, lang),
        Some(t) => crate::house::coin::name(chain, lang, t),
    };
    let pay = sw::coin_back(&f.coin);
    let got = f.kept(eravon_wallet::flows::KEEP_GET).and_then(sw::coin_back);
    let d = w.and_then(|w| decimals(w, chain, pay.as_deref()).map(u64::from));
    let amount = match pay.as_deref() {
        None => crate::house::coin::native_shown(chain, lang, &f.amount),
        Some(t) => crate::house::coin::pair(chain, lang, &f.amount, d, t).0,
    };
    let head = filln_in(lang, Key::WlFlowSwapHead, &[&name(pay.as_deref()), &name(got.as_deref()), &amount]);
    let sub = match (&r.state, &r.unread) {
        (_, Some((n, dd))) => crate::house::refusal::line(lang, n, dd),
        (eravon_wallet::flows::State::Sent, _) if eravon_wallet::flows::step(f, eravon_wallet::flows::STEP_SWAP).is_some_and(|s| s.state == eravon_wallet::flows::SENT) => get(lang, Key::WlFlowSwapSent).0,
        (eravon_wallet::flows::State::Sent, _) => get(lang, Key::WlFlowApproveSent).0,
        (eravon_wallet::flows::State::Approved, _) => filln_in(lang, Key::WlFlowApproved, &[&amount]),
        (eravon_wallet::flows::State::Failed, _) if eravon_wallet::flows::step(f, eravon_wallet::flows::STEP_APPROVE).is_some_and(|s| s.state == eravon_wallet::flows::LANDED) => filln_in(lang, Key::WlFlowApproved, &[&amount]),
        (eravon_wallet::flows::State::Failed, _) => get(lang, Key::WlFlowStepFailed).0,
        _ => get(lang, Key::FlowSigning).0,
    };
    (head, sub)
}

pub fn flows_out(sh: &Shell, lang: crate::lang::Lang) -> Out {
    crate::house::cross::flows_out(sh, lang)
}

pub(crate) fn all_landed(sh: &mut Shell) {
    let (Some(f), Some(w)) = (sh.desk.swap_form.as_mut(), sh.desk.sh.wallet.as_ref()) else { return };
    let Some((c, p, Ok(raw))) = w.swap_all.as_ref() else { return };
    if *c != f.chain || *p != f.pay {
        return;
    }
    let Some(d) = decimals(w, f.chain, f.pay.as_deref()) else { return };
    f.amount = eravon_literals::units::units_text(raw, d, false);
    requote(sh);
}

pub fn add_back_url(chain: u64) -> Option<String> {
    let host = k7::swap_at(chain)?.private?;
    eravon_literals::factory::row_of(chain)?.nodes.iter().find(|u| eravon_chain::seam::parse_url(u).is_ok_and(|x| x.host.eq_ignore_ascii_case(host))).map(|u| (*u).to_string())
}

#[cfg(test)]
mod flow_words_tests {
    use eravon_literals::constants as k7;
    use eravon_wallet::flows as wf;

    fn row(state: wf::State, approve: &str, swap: &str) -> wf::Row {
        let step = |name: &str, s: &str| eravon_store::settings::FlowStep { step: name.into(), chain: 10, state: s.into(), tx: "0x01".into() };
        let flow = eravon_store::settings::Flow { id: "s1".into(), kind: k7::FLOW_SWAP.into(), from: 10, to: 10, coin: "0x94b008aa00579c1307b0ef2c499ad98a8ce58e58".into(), amount: "30000000".into(), steps: vec![step(wf::STEP_APPROVE, approve), step(wf::STEP_SWAP, swap)], ..Default::default() };
        wf::Row { flow, state, ..wf::Row::default() }
    }

    #[test]
    fn an_approval_left_on_chain_after_a_failed_swap_is_written_as_approved_not_swapped() {
        let lang = crate::lang::Lang::Zh;
        let (_, sub) = super::flow_words(lang, None, &row(wf::State::Failed, wf::LANDED, wf::FAILED));
        assert!(sub.starts_with("已授权 ") && sub.ends_with(" · 尚未兑换"), "victim: a person told the last transaction failed while an approval of this amount still sits on chain: {sub}");
        let (_, sub) = super::flow_words(lang, None, &row(wf::State::Failed, wf::FAILED, wf::SIGNING));
        assert_eq!(sub, crate::house::i18n::get(lang, crate::house::i18n::Key::WlFlowStepFailed).0, "the approval itself failed: nothing is approved");
    }
}
