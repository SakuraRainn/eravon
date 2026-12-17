use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::desk::{BridgeForm, BridgeKey, Entry, Site};
use crate::house::i18n::{filln_in, get, Key, Lang};
use crate::shell::Shell;
use eravon_literals::constants as k7;
use eravon_literals::json::Out;
use eravon_terms::u256::U256;
use eravon_wallet::flows as wf;

pub const X_SHEET: &str = "wallet-cross";

fn coin_arg(a: &Act, k: &str) -> Result<Option<String>, String> {
    match a.opt(k).map(str::trim).filter(|x| !x.is_empty()) {
        None => Ok(None),
        Some(x) => eravon_standard::order::addr_norm(&format!("--{k}"), x).map(Some).map_err(|e| format!("E_ARG:{}", e.detail())),
    }
}

fn num(a: &Act, k: &str) -> Result<Option<u64>, String> {
    a.opt(k).map(str::trim).filter(|x| !x.is_empty()).map(|x| x.parse::<u64>().map_err(|_| format!("E_ARG:--{k} 要链号,给的是 {x:?}"))).transpose()
}

fn named(sh: &Shell, lang: Lang, c: u64) -> String {
    crate::house::coin::chain_name_in(lang, c, sh.settings.chain(c).and_then(|x| x.name.as_deref()))
}

fn same_coin(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
        _ => false,
    }
}

pub fn coins_on(sh: &Shell, from: u64) -> Vec<String> {
    let mut out: Vec<String> = k7::lane_coins(from).into_iter().map(str::to_ascii_lowercase).collect();
    if let Some(Ok(b)) = sh.desk.sh.wallet.as_ref().and_then(|w| w.purse(from)).map(|p| &p.balances) {
        for c in &b.coins {
            let held = c.have.as_ref().ok().and_then(|h| U256::from_dec(h)).is_some_and(|h| !h.is_zero());
            if held && !out.iter().any(|x| x.eq_ignore_ascii_case(&c.token)) {
                out.push(c.token.to_ascii_lowercase());
            }
        }
    }
    out
}

fn counterpart(coin: Option<&str>, from: u64, to: u64) -> Option<String> {
    let c = coin?;
    if let Some(l) = k7::lane(Some(c), from, to) {
        return l.get.map(str::to_ascii_lowercase);
    }
    let back = k7::LANES.iter().find(|l| l.from == to && l.to == from && l.get.is_some_and(|g| g.eq_ignore_ascii_case(c)));
    back.and_then(|l| l.coin).map(str::to_ascii_lowercase)
}

pub fn amount_shown(f: &BridgeForm, all: Option<&str>) -> String {
    match (all, f.fill) {
        (Some(a), true) => a.to_string(),
        _ => f.amount.clone(),
    }
}

fn default_form(sh: &Shell) -> Option<BridgeForm> {
    let home = crate::house::flows::home_of(sh);
    for from in &home {
        for coin in k7::lane_coins(*from) {
            for to in &home {
                if let Some(l) = k7::lane(Some(coin), *from, *to).filter(|l| l.way != k7::Way::Withdraw) {
                    return Some(BridgeForm { from: *from, to: *to, amount: String::new(), fill: false, token: l.coin.map(str::to_ascii_lowercase), entry: Entry::Wallet });
                }
            }
        }
    }
    let from = *home.first()?;
    let to = home.iter().copied().find(|c| *c != from).unwrap_or(from);
    Some(BridgeForm { from, to, amount: String::new(), fill: false, token: coins_on(sh, from).into_iter().next(), entry: Entry::Wallet })
}

pub fn flip(f: &mut BridgeForm) {
    let token = counterpart(f.token.as_deref(), f.from, f.to).or_else(|| f.token.clone());
    std::mem::swap(&mut f.from, &mut f.to);
    f.token = token;
}

fn edit(sh: &Shell, f: &mut BridgeForm, a: &Act) -> Result<(), String> {
    let home = crate::house::flows::home_of(sh);
    if let Some(c) = num(a, "from-chain")? {
        if !home.contains(&c) {
            return Err(format!("{}:{c}", eravon_cli::deskops::chain::E_CHAIN_NOT_ADDED));
        }
        if c == f.to {
            flip(f);
        } else if c != f.from {
            let name = f.token.as_deref().map(|t| crate::house::coin::name(f.from, crate::lang::lang(), t));
            f.from = c;
            let list = coins_on(sh, c);
            f.token = list.iter().find(|t| name.as_deref() == Some(crate::house::coin::name(c, crate::lang::lang(), t).as_str())).cloned().or_else(|| list.first().cloned());
            f.amount.clear();
        }
    }
    if let Some(c) = num(a, "to-chain")? {
        if !home.contains(&c) {
            return Err(format!("{}:{c}", eravon_cli::deskops::chain::E_CHAIN_NOT_ADDED));
        }
        if c == f.from {
            flip(f);
        } else {
            f.to = c;
        }
    }
    if a.opt("token").is_some() {
        let t = coin_arg(a, "token")?;
        if !same_coin(t.as_deref(), f.token.as_deref()) {
            f.token = t;
            f.amount.clear();
        }
    }
    if a.opt("flip") == Some("true") {
        flip(f);
        f.amount.clear();
    }
    if let Some(x) = a.opt("amount") {
        f.amount = x.trim().to_string();
        f.fill = false;
    }
    if a.opt("all") == Some("true") {
        f.fill = true;
    }
    Ok(())
}

fn dry_act(f: &BridgeForm) -> Act {
    let mut args: Vec<(String, String)> = vec![("send".into(), "false".into())];
    let amount = f.amount.trim();
    if !amount.is_empty() && !f.fill {
        args.push(("amount".into(), amount.to_string()));
    }
    if let Some(t) = &f.token {
        args.push(("token".into(), t.clone()));
    }
    Act { step: Step::FlowDeposit, args }
}

fn spawn_dry(sh: &mut Shell, f: &BridgeForm) -> Result<(), String> {
    let flags = crate::house::exec::wallet::flags_of(&dry_act(f))?;
    let key = f.key();
    let seller = sh.desk.seat() == crate::house::shell::Seat::Seller;
    let now = sh.desk.pace_now();
    let site = if f.entry == Entry::Wallet { Site::Sheet(X_SHEET) } else { Site::Sheet(crate::house::wallet::BRIDGE_SHEET) };
    sh.desk.bridge_sends = false;
    sh.spawn_wallet_at(site, true, move |s, data, me, mut w, t| {
        let t = *t;
        if w.me.is_empty() {
            w.me = me.to_ascii_lowercase();
        }
        w.deposit(s, data, me, key, seller, &flags, now, &move || t.live());
        w
    });
    Ok(())
}

pub(crate) fn redry(sh: &mut Shell) {
    let Some(f) = sh.desk.bridge_form.clone() else { return };
    if sh.act_in_flight(crate::task::Kind::Wallet, Step::FlowDeposit) {
        return;
    }
    let asked = if f.fill { String::new() } else { f.amount.trim().to_string() };
    let same = sh.desk.sh.wallet.as_ref().and_then(|w| w.bridge.as_ref()).is_some_and(|(k, a, _)| *k == f.key() && *a == asked);
    if !same {
        let _ = spawn_dry(sh, &f);
    }
}

fn me_of(sh: &mut Shell) -> Result<String, String> {
    let me = crate::house::shell::current_key(&sh.desk.data, sh.desk.seat()).unwrap_or_default();
    if me.is_empty() {
        return Err(format!("{}:这一席还没有钥", eravon_wallet::send::E_FLOW_NO_BRIDGE));
    }
    if sh.desk.sh.wallet.is_none() {
        sh.desk.sh.wallet = Some(crate::house::wallet::Wallet { me: me.to_ascii_lowercase(), ..Default::default() });
    }
    Ok(me)
}

pub(crate) fn deposit(sh: &mut Shell, a: &Act) -> Said {
    if a.opt("sheet") == Some("close") {
        sh.desk.bridge_form = None;
        if let Some(w) = sh.desk.sh.wallet.as_mut() {
            w.bridge = None;
        }
        sh.desk.tr.push(Step::FlowDeposit, eravon_literals::trace::Feature::P9, "close".to_string());
        return Ok("close".to_string());
    }
    let me = me_of(sh)?;
    let home = crate::house::sync::chains_of(&sh.desk.data, &me, crate::house::sync::ALL);
    if a.opt("sheet") == Some("open") {
        let entry = if a.opt("entry") == Some("wallet") { Entry::Wallet } else { Entry::Network };
        let mut f = match entry {
            Entry::Wallet => default_form(sh).ok_or_else(|| format!("{}:{}", eravon_wallet::cross::E_FLOW_NO_LANE, eravon_wallet::cross::NO_LANE_SAY))?,
            Entry::Network => {
                let from = num(a, "from-chain")?.or_else(|| home.first().copied()).unwrap_or_default();
                let to = num(a, "to-chain")?.or_else(|| crate::house::flows::eth_default(sh, &home, from).map(|b| b.to)).ok_or_else(|| format!("{}:链 {from} 没有搬 ETH 的通道", eravon_wallet::cross::E_FLOW_NO_LANE))?;
                BridgeForm { from, to, entry, ..BridgeForm::default() }
            }
        };
        if entry == Entry::Wallet {
            edit(sh, &mut f, a)?;
        }
        if let Some(w) = sh.desk.sh.wallet.as_mut() {
            w.bridge = None;
            w.said = None;
        }
        sh.desk.open_cross(f.clone());
        spawn_dry(sh, &f)?;
        let said = format!("open {} {} → {}", f.token.as_deref().unwrap_or("eth"), f.from, f.to);
        sh.desk.tr.push(Step::FlowDeposit, eravon_literals::trace::Feature::P9, said.clone());
        return Ok(said);
    }
    if a.opt("sheet") == Some("edit") {
        let mut f = sh.desk.bridge_form.clone().ok_or_else(|| "先打开跨链单".to_string())?;
        edit(sh, &mut f, a)?;
        sh.desk.bridge_form = Some(f.clone());
        if let Some(w) = sh.desk.sh.wallet.as_mut() {
            if w.said.as_ref().is_some_and(|s| s.tone == crate::house::seller::Tone::Bad) {
                w.said = None;
            }
        }
        redry(sh);
        let said = format!("edit {} {} → {} {}", f.token.as_deref().unwrap_or("eth"), f.from, f.to, f.amount);
        sh.desk.tr.push(Step::FlowDeposit, eravon_literals::trace::Feature::P9, said.clone());
        return Ok(said);
    }
    let token = coin_arg(a, "token")?;
    let (from, to) = match (num(a, "from-chain")?, num(a, "to-chain")?, token.as_deref()) {
        (Some(f), Some(t), _) => (f, t),
        (_, _, Some(_)) => return Err("E_ARG:给了 --token 即要 --from-chain 与 --to-chain".to_string()),
        (Some(f), None, None) => (f, crate::house::flows::eth_default(sh, &home, f).map(|b| b.to).ok_or_else(|| format!("{}:链 {f} 没有搬 ETH 的通道", eravon_wallet::cross::E_FLOW_NO_LANE))?),
        (None, t, None) => {
            let from = k7::LANES.iter().filter(|l| l.coin.is_none() && l.way != k7::Way::Withdraw && t.is_none_or(|t| l.to == t)).map(|l| l.from).find(|c| home.contains(c)).ok_or_else(|| format!("{}:家里没有能搬出的链", eravon_wallet::send::E_FLOW_NO_BRIDGE))?;
            (from, t.or_else(|| crate::house::flows::eth_default(sh, &home, from).map(|b| b.to)).unwrap_or_default())
        }
    };
    if !home.contains(&from) {
        return Err(format!("{}:家里没有链 {from}", eravon_wallet::send::E_FLOW_NO_BRIDGE));
    }
    let b = crate::house::flows::bridge_from(&home, sh.desk.sh.flows.as_ref(), token.as_deref(), from, to);
    if let Some(w) = &b.why {
        let detail = match w {
            crate::house::flows::Why::NoLane => eravon_wallet::cross::NO_LANE_SAY.to_string(),
            _ => crate::house::flows::why_words_in(Lang::Zh, w, token.as_deref()),
        };
        return Err(format!("{}:{detail}", crate::house::flows::refusal_of(w)));
    }
    let flags = crate::house::exec::wallet::flags_of(a)?;
    if eravon_cli::send::asked(&flags) {
        if let Some(w) = sh.send_why(from) {
            return Err(format!("E_APP_WRITE:{w}"));
        }
    }
    let key = BridgeKey { from, to, coin: token };
    let seller = sh.desk.seat() == crate::house::shell::Seat::Seller;
    let now = sh.desk.pace_now();
    let entry = sh.desk.bridge_form.as_ref().map(|f| f.entry);
    let site = if entry == Some(Entry::Wallet) { Site::Sheet(X_SHEET) } else { Site::Sheet(crate::house::wallet::BRIDGE_SHEET) };
    let say = a.opt("units").or(a.opt("amount")).unwrap_or("all").to_string();
    sh.desk.bridge_sends = eravon_cli::send::asked(&flags);
    sh.spawn_wallet_at(site, true, move |s, data, me, mut w, t| {
        let t = *t;
        if w.me.is_empty() {
            w.me = me.to_ascii_lowercase();
        }
        w.deposit(s, data, me, key, seller, &flags, now, &move || t.live());
        w
    });
    sh.desk.tr.push(Step::FlowDeposit, eravon_literals::trace::Feature::P9, say.clone());
    Ok(say)
}

pub(crate) fn next(sh: &mut Shell, a: &Act) -> Said {
    let me = me_of(sh)?;
    let id = a.opt("flow").map(str::trim).filter(|x| !x.is_empty()).ok_or_else(|| "E_ARG:要 --flow(流程号)".to_string())?.to_string();
    let flags = crate::house::exec::wallet::flags_of(a)?;
    if eravon_cli::send::asked(&flags) {
        let rec = wf::read(&sh.desk.data, &me).ok().and_then(|l| l.into_iter().find(|f| f.id == id));
        if let Some(f) = rec {
            let chain = if wf::proof_kept(&f) { f.to } else { f.from };
            if let Some(w) = sh.send_why(chain) {
                return Err(format!("E_APP_WRITE:{w}"));
            }
        }
    }
    let now = sh.desk.pace_now();
    let i2 = id.clone();
    sh.spawn_wallet_at(Site::Page, true, move |s, data, me, mut w, t| {
        let t = *t;
        if w.me.is_empty() {
            w.me = me.to_ascii_lowercase();
        }
        w.next(s, data, me, &i2, &flags, now, &move || t.live());
        w
    });
    sh.desk.tr.push(Step::FlowNext, eravon_literals::trace::Feature::P9, id.clone());
    Ok(id)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub key: String,
    pub name: String,
    pub have: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Main {
    pub word: String,
    pub lit: bool,
    pub why: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetView {
    pub from: u64,
    pub to: u64,
    pub from_name: String,
    pub to_name: String,
    pub chains: Vec<(u64, String)>,
    pub subs: Vec<String>,
    pub coins: Vec<Choice>,
    pub coin: Choice,
    pub amount: String,
    pub all: Option<String>,
    pub have_said: Option<String>,
    pub rows: Vec<(String, String)>,
    pub boxed: Option<String>,
    pub strip: Option<String>,
    pub eth_in: Option<u64>,
    pub eth_line: bool,
    pub route_note: Option<String>,
    pub main: Main,
    pub busy: bool,
    pub sending: bool,
    pub said: Option<(bool, String)>,
    pub foot: Option<(bool, String)>,
    pub note: Option<String>,
    pub eth_way: Option<crate::house::flows::EthWayView>,
}

fn coin_have(sh: &Shell, chain: u64, token: &str) -> Option<(String, Option<u64>)> {
    let b = sh.desk.sh.wallet.as_ref()?.purse(chain)?.balances.as_ref().ok()?;
    let c = b.coin(token)?;
    Some((c.have.as_ref().ok()?.clone(), c.decimals))
}

fn leg_word(lang: Lang, n: &str) -> String {
    get(
        lang,
        match n {
            wf::STEP_APPROVE0 => Key::XLegReset,
            wf::STEP_APPROVE => Key::XLegApprove,
            wf::STEP_BURN => Key::XLegBurn,
            _ => Key::FlowDepositKey,
        },
    )
    .0
}

pub fn sheet_view(sh: &Shell, lang: Lang) -> Option<SheetView> {
    let f = sh.desk.bridge_form.as_ref().filter(|f| f.entry == Entry::Wallet)?;
    let t = |k: Key| get(lang, k).0;
    let home = crate::house::flows::home_of(sh);
    let (from_name, to_name) = (named(sh, lang, f.from), named(sh, lang, f.to));
    let coin_choice = |key: &str| {
        let have = coin_have(sh, f.from, key).map(|(h, d)| crate::house::coin::pair(f.from, lang, &h, d, key).0);
        Choice { key: key.to_string(), name: crate::house::coin::name(f.from, lang, key), have }
    };
    let coins: Vec<Choice> = coins_on(sh, f.from).iter().map(|k| coin_choice(k)).collect();
    let coin = f.token.as_deref().map(coin_choice).unwrap_or(Choice { key: String::new(), name: String::new(), have: None });
    let busy = sh.key_busy(crate::task::Kind::Wallet, Step::FlowDeposit);
    let decimals = f.token.as_deref().and_then(|t| coin_have(sh, f.from, t).and_then(|(_, d)| d)).or_else(|| f.token.as_deref().and_then(|t| eravon_cli::shared::decimals_for(&sh.desk.data, f.from, None, t)).map(u64::from));
    let w = sh.desk.sh.wallet.as_ref();
    let stored = w.and_then(|w| w.bridge.as_ref()).filter(|(k, _, _)| *k == f.key());
    let dry = stored.map(|(_, _, d)| d);
    let ok = dry.and_then(|d| d.as_ref().ok());
    let all = ok.and_then(|d| decimals.map(|dd| eravon_literals::units::units_text(&d.available, dd as u8, false)));
    let amount = amount_shown(f, all.as_deref());
    let why = crate::house::flows::lane_why(&home, sh.desk.sh.flows.as_ref(), f.token.as_deref(), f.from, f.to);
    let lane = k7::lane(f.token.as_deref(), f.from, f.to);
    let cctp = lane.is_some_and(|l| l.way == k7::Way::Cctp);
    let boxed = match &why {
        Some(w @ crate::house::flows::Why::NoLane) => Some(crate::house::flows::why_words_in(lang, w, f.token.as_deref())),
        _ => None,
    };
    let mut rows: Vec<(String, String)> = Vec::new();
    let mut strip = None;
    let mut eth_in = None;
    let withdraw = crate::house::flows::withdraw_sheet(lang, f.from, f.to, ok);
    if boxed.is_none() {
        let legs: Vec<String> = ok.map(|d| d.legs.clone()).unwrap_or_else(|| vec![if cctp { wf::STEP_BURN.into() } else { wf::STEP_DEPOSIT.into() }]);
        let names: Vec<String> = legs.iter().map(|n| leg_word(lang, n)).collect();
        if cctp {
            rows.push((t(Key::FlowRoute), t(Key::XRouteCctp)));
            rows.push((t(Key::FlowArrive), t(Key::XArriveCctp)));
            rows.push((t(Key::FlowTxs), filln_in(lang, Key::XTxsCctp, &[&from_name, &legs.len().to_string(), &names.join(&crate::house::i18n::get(lang, Key::ListJoin).0), &to_name])));
            rows.push((t(Key::FlowClaim), filln_in(lang, Key::XClaimGas, &[&to_name])));
        } else if let Some(wd) = &withdraw {
            rows.extend(wd.rows.iter().cloned());
        } else {
            rows.push((t(Key::FlowRoute), t(Key::FlowRouteOp)));
            rows.push((t(Key::FlowArrive), filln_in(lang, Key::XArriveDep, &[&to_name, &coin.name])));
            rows.push((t(Key::FlowTxs), filln_in(lang, Key::XTxsDep, &[&from_name, &legs.len().to_string(), &names.join(&crate::house::i18n::get(lang, Key::ListJoin).0)])));
        }
        if let Some(d) = ok {
            if !d.fee.is_empty() {
                let mut fee = format!("{}({from_name})", filln_in(lang, Key::WlAbout, &[&crate::house::gasusd::fee(f.from, lang, &d.fee).shown]));
                if let Some(Ok(c)) = &d.claim_fee {
                    fee = format!("{fee} + {}({to_name})", filln_in(lang, Key::WlAbout, &[&crate::house::gasusd::fee(f.to, lang, c).shown]));
                }
                rows.push((t(Key::WlFee), fee));
            }
            if cctp {
                let lack = match (&d.claim_fee, &d.claim_have) {
                    (_, Some(Err(_))) => Some(filln_in(lang, Key::XGasUnread, &[&to_name])),
                    (Some(Ok(need)), Some(Ok(have))) => {
                        let (n, h) = (U256::from_dec(need).unwrap_or(U256::ZERO), U256::from_dec(have).unwrap_or(U256::ZERO));
                        if h.is_zero() {
                            Some(filln_in(lang, Key::XGasNone, &[&to_name]))
                        } else if h.cmp_u(&n) == std::cmp::Ordering::Less {
                            Some(filln_in(lang, Key::XGasShort, &[&to_name]))
                        } else {
                            None
                        }
                    }
                    _ => None,
                };
                if lack.is_some() {
                    eth_in = k7::LANES.iter().find(|l| l.coin.is_none() && l.to == f.to && l.way != k7::Way::Withdraw && home.contains(&l.from)).map(|l| l.from);
                }
                strip = lack;
            }
        }
    }
    let typed = amount.trim();
    let wanted = decimals.and_then(|d| eravon_literals::units::units_of(typed, d as u8).ok()).and_then(|x| U256::from_dec(&x));
    let over = match (ok, &wanted) {
        (Some(d), Some(x)) => U256::from_dec(&d.available).is_some_and(|a| x.cmp_u(&a) == std::cmp::Ordering::Greater),
        _ => false,
    };
    let approve = ok.is_some_and(|d| d.legs.iter().any(|n| n == wf::STEP_APPROVE));
    let word = match (cctp, approve) {
        _ if boxed.is_some() => t(Key::XCross),
        _ if withdraw.is_some() => withdraw.as_ref().map(|wd| t(wd.key)).unwrap_or_default(),
        (true, true) => t(Key::XApproveCross),
        (true, false) => t(Key::XCross),
        (false, true) => t(Key::XApproveDeposit),
        (false, false) => filln_in(lang, Key::XDeposit, &[&to_name]),
    };
    let write = sh.send_why(f.from);
    let half = crate::house::flows::half_on(sh, lang, f.from, f.token.as_deref(), false);
    let unasked = typed.is_empty() && !f.fill;
    let main_why = match (&why, dry) {
        _ if half.is_some() => half.clone(),
        (Some(w), _) => Some(crate::house::flows::why_words_in(lang, w, f.token.as_deref())),
        (None, Some(Err(e))) if unasked && e.name == crate::cli_local::UNCARRIED => write.clone(),
        (None, Some(Err(e))) => Some(crate::house::refusal::line(lang, &e.name, &e.detail)),
        (None, Some(Ok(d))) if !d.covered && !d.fee.is_empty() => Some(crate::house::refusal::fee_gate(lang, k7::native_of(f.from).map(str::to_string))),
        _ if over => Some(crate::house::refusal::line(lang, "E_P7_OVER", "")),
        _ => write.clone(),
    };
    let lit = main_why.is_none() && ok.is_some() && wanted.is_some_and(|x| !x.is_zero()) && !busy && stored.is_some_and(|(_, a, _)| f.fill || a.trim() == typed);
    let said = w.and_then(|w| w.said.as_ref()).map(|s| (s.tone != crate::house::seller::Tone::Ok, crate::house::refusal::line(lang, &s.name, &s.detail)));
    let refused = dry.and_then(|d| d.as_ref().err()).map(|e| e.name.as_str()).into_iter().chain(w.and_then(|w| w.said.as_ref()).map(|s| s.name.as_str()));
    let eth_way = withdraw.as_ref().and_then(|_| crate::house::flows::l1_way(sh, lang, f.to, refused));
    let note = withdraw.as_ref().map(|wd| t(wd.foot));
    let foot = match (&half, &said) {
        (Some(h), _) => Some((true, h.clone())),
        (None, Some(s)) => Some(s.clone()),
        (None, None) if boxed.is_none() => main_why.clone().filter(|w| !w.is_empty()).map(|w| (true, w)),
        _ => None,
    };
    let eth_lane = k7::LANES.iter().any(|l| l.coin.is_none() && l.from == f.from) || !eravon_literals::ethbridge::withdraw_targets(f.from).is_empty();
    let route_note = route_note(lang, f.from, &from_name, eth_lane);
    Some(SheetView {
        from: f.from,
        to: f.to,
        from_name,
        to_name,
        chains: home.iter().map(|c| (*c, named(sh, lang, *c))).collect(),
        subs: home.iter().map(|c| crate::house::flows::target_sub(sh, lang, *c)).collect(),
        coins,
        have_said: coin.have.as_ref().map(|h| format!("{} {h}", t(Key::WlHave))),
        coin,
        amount,
        all,
        rows,
        boxed,
        strip,
        eth_in,
        eth_line: eth_lane,
        route_note,
        main: Main { word, lit, why: main_why },
        busy,
        sending: busy && sh.desk.bridge_sends,
        said,
        foot,
        note,
        eth_way,
    })
}

fn route_note(lang: Lang, from: u64, from_name: &str, eth_lane: bool) -> Option<String> {
    let lanes = k7::lane_coins(from);
    let others = k7::network_of(from).is_some_and(|n| n.tokens.iter().any(|t| !lanes.iter().any(|c| c.eq_ignore_ascii_case(t.address))));
    let head = match (eth_lane, others) {
        (true, false) => return None,
        (true, true) => filln_in(lang, Key::XOthersNoLane, &[from_name]),
        (false, false) => filln_in(lang, Key::XEthNoLane, &[from_name]),
        (false, true) => filln_in(lang, Key::XEthOthersNoLane, &[from_name]),
    };
    let via = (k7::cctp_at(from).is_some() && k7::swap_at(from).is_some()).then(|| get(lang, Key::XViaSwapUsdc).0);
    let gap = if lang == Lang::Zh { "" } else { " " };
    Some(via.map_or(head.clone(), |v| format!("{head}{gap}{v}")))
}

pub fn sheet_out(v: &SheetView) -> Out {
    let s = |x: &str| Out::S(x.to_string());
    let choice = |c: &Choice| Out::O(vec![("have", c.have.clone().map_or(Out::Null, Out::S)), ("key", s(&c.key)), ("name", s(&c.name))]);
    Out::O(vec![
        ("all", v.all.clone().map_or(Out::Null, Out::S)),
        ("amount", s(&v.amount)),
        ("boxed", v.boxed.clone().map_or(Out::Null, Out::S)),
        ("busy", Out::B(v.busy)),
        ("chains", Out::A(v.chains.iter().zip(&v.subs).map(|((c, n), sub)| Out::O(vec![("chainId", Out::N(*c)), ("name", s(n)), ("sub", s(sub))])).collect())),
        ("coin", choice(&v.coin)),
        ("coins", Out::A(v.coins.iter().map(choice).collect())),
        ("ethIn", v.eth_in.map_or(Out::Null, Out::N)),
        ("ethLine", Out::B(v.eth_line)),
        ("routeNote", v.route_note.clone().map_or(Out::Null, Out::S)),
        ("ethWay", v.eth_way.as_ref().map_or(Out::Null, |w| crate::house::flows::eth_way_out(w.chain, w))),
        ("foot", v.foot.as_ref().map_or(Out::Null, |(bad, text)| Out::O(vec![("bad", Out::B(*bad)), ("text", s(text))]))),
        ("from", Out::N(v.from)),
        ("fromName", s(&v.from_name)),
        ("have", v.have_said.clone().map_or(Out::Null, Out::S)),
        ("main", Out::O(vec![("lit", Out::B(v.main.lit)), ("why", v.main.why.clone().map_or(Out::Null, Out::S)), ("word", s(&v.main.word))])),
        ("note", v.note.clone().map_or(Out::Null, Out::S)),
        ("rows", Out::A(v.rows.iter().map(|(k, x)| Out::A(vec![s(k), s(x)])).collect())),
        ("said", v.said.as_ref().map_or(Out::Null, |(bad, head)| Out::O(vec![("bad", Out::B(*bad)), ("head", s(head))]))),
        ("strip", v.strip.clone().map_or(Out::Null, Out::S)),
        ("to", Out::N(v.to)),
        ("toName", s(&v.to_name)),
    ])
}

pub fn shown_out(sh: &Shell, lang: Lang) -> Out {
    sheet_view(sh, lang).as_ref().map_or(Out::Null, sheet_out)
}

pub fn key_out(sh: &Shell, lang: Lang) -> Out {
    let why = crate::house::flows::cross_key_why(sh, lang);
    Out::O(vec![("lit", Out::B(why.is_none())), ("why", why.map_or(Out::Null, Out::S)), ("word", Out::S(get(lang, Key::XCross).0))])
}

pub fn flows_out(sh: &Shell, lang: Lang) -> Out {
    let rows: Vec<Out> = crate::house::flows::wallet_views(sh, lang).iter().map(crate::house::flows::view_out).collect();
    if rows.is_empty() {
        return Out::Null;
    }
    Out::O(vec![("rows", Out::A(rows)), ("title", Out::S(get(lang, Key::WlFlowsHead).0))])
}

pub fn more_out(sh: &Shell, lang: Lang) -> Out {
    let find = find_out(sh, lang);
    if matches!(find, Out::Null) {
        return Out::Null;
    }
    Out::O(vec![("find", find), ("word", Out::S(get(lang, Key::WlMore).0))])
}

fn find_out(sh: &Shell, lang: Lang) -> Out {
    crate::house::flows::find_from(sh).map_or(Out::Null, |from| {
        let chains: Vec<Out> = crate::house::sync::chains_of(&sh.desk.data, &sh.desk.addr, crate::house::sync::ALL)
            .into_iter()
            .map(|c| {
                Out::O(vec![
                    ("chainId", Out::N(c)),
                    ("name", Out::S(crate::house::coin::chain_name_in(lang, c, sh.settings.chain(c).and_then(|x| x.name.as_deref())))),
                    ("sub", Out::S(crate::house::flows::target_sub(sh, lang, c))),
                ])
            })
            .collect();
        let found = sh.desk.sh.flows.as_ref().and_then(|f| f.found.as_ref()).map_or(Out::Null, |(c, t, r)| {
            Out::O(vec![
                ("chainId", Out::N(*c)),
                ("flow", r.as_ref().ok().map_or(Out::Null, |id| Out::S(id.clone()))),
                ("refused", r.as_ref().err().map_or(Out::Null, |e| Out::S(crate::house::shown::said::face(lang, e, "").head))),
                ("tx", Out::S(t.clone())),
            ])
        });
        Out::O(vec![
            ("chains", Out::A(chains)),
            ("found", found),
            ("from", Out::N(from)),
            ("go", Out::S(get(lang, Key::FindGo).0)),
            ("source", Out::S(get(lang, Key::FindSource).0)),
            ("sub", Out::S(get(lang, Key::FindSub).0)),
            ("title", Out::S(get(lang, Key::FindTitle).0)),
            ("txLabel", Out::S(get(lang, Key::WlHash).0)),
        ])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const USDC_MAIN: &str = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";
    const USDC_OP: &str = "0x0b2c639c533813f4aa9d7837caf62653d097ff85";
    const USDT_MAIN: &str = "0xdac17f958d2ee523a2206206994597c13d831ec7";
    const USDT_OP: &str = "0x94b008aa00579c1307b0ef2c499ad98a8ce58e58";

    #[test]
    fn flipping_the_sheet_swaps_the_chains_and_carries_the_coin_to_its_twin() {
        let mut f = BridgeForm { from: 1, to: 10, token: Some(USDC_MAIN.into()), entry: Entry::Wallet, ..BridgeForm::default() };
        flip(&mut f);
        assert_eq!((f.from, f.to, f.token.as_deref()), (10, 1, Some(USDC_OP)), "victim: a person who flips the sheet and is offered mainnet USDC on OP");
        let mut u = BridgeForm { from: 1, to: 10, token: Some(USDT_MAIN.into()), entry: Entry::Wallet, ..BridgeForm::default() };
        flip(&mut u);
        assert_eq!(u.token.as_deref(), Some(USDT_OP), "USDT flips to the OP coin, whose way back is named later");
        flip(&mut u);
        assert_eq!(u.token.as_deref(), Some(USDT_MAIN), "and back");
    }

    #[test]
    fn an_approval_left_on_chain_is_said_once_on_the_sheet_and_greys_the_main_key_with_the_same_words() {
        let me = "0x00000000000000000000000000000000000000a1";
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.desk.addr = me.into();
        sh.desk.sh.wallet = Some(crate::house::wallet::Wallet::default());
        let flow = eravon_store::settings::Flow { id: "f1".into(), kind: k7::FLOW_TOKEN_DEPOSIT.into(), from: 1, to: 10, coin: USDT_MAIN.into(), amount: "2000000".into(), key: me.into(), ..Default::default() };
        sh.desk.sh.flows = Some(crate::house::flows::Flows { me: me.into(), rows: Some(Ok(vec![wf::Row { flow, state: wf::State::Approved, ..Default::default() }])), scanned: None, codes: Vec::new(), unheld: Vec::new(), found: None });
        sh.desk.open_cross(BridgeForm { from: 1, to: 10, token: Some(USDT_MAIN.into()), entry: Entry::Wallet, ..BridgeForm::default() });
        let v = sheet_view(&sh, Lang::Zh).expect("the cross sheet is open");
        let half = get(Lang::Zh, Key::FlowHalfDeposit).0;
        assert_eq!(v.main.why.as_deref(), Some(half.as_str()), "victim: a person whose approval is already on chain and is told nothing happened");
        assert_eq!(v.foot, Some((true, half.clone())), "the same sentence once, at the foot");
        sh.desk.open_cross(BridgeForm { from: 1, to: 10, token: Some(USDC_MAIN.into()), entry: Entry::Wallet, ..BridgeForm::default() });
        let other = sheet_view(&sh, Lang::Zh).expect("the cross sheet is open");
        assert_ne!(other.main.why.as_deref(), Some(half.as_str()), "another coin's sheet does not borrow the USDT approval");
    }

    #[test]
    fn a_sheet_with_no_amount_yet_is_not_told_its_arguments_are_wrong() {
        let me = "0x00000000000000000000000000000000000000a1";
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.desk.addr = me.into();
        let f = BridgeForm { from: 1, to: 10, token: Some(USDC_MAIN.into()), entry: Entry::Wallet, ..BridgeForm::default() };
        let bad = crate::house::seller::Said::bad(crate::cli_local::UNCARRIED, "--amount (or --amount-text) is needed");
        sh.desk.sh.wallet = Some(crate::house::wallet::Wallet { bridge: Some((f.key(), String::new(), Err(bad.clone()))), ..Default::default() });
        sh.desk.open_cross(f.clone());
        let v = sheet_view(&sh, Lang::Zh).expect("the cross sheet is open");
        let line = crate::house::refusal::line(Lang::Zh, &bad.name, &bad.detail);
        assert_ne!(v.main.why.as_deref(), Some(line.as_str()), "victim: one told the arguments are wrong before typing anything");
        assert!(v.foot.as_ref().is_none_or(|(_, t)| *t != line), "no red foot saying the arguments are wrong on an untouched sheet: {:?}", v.foot);
        assert!(!v.main.lit, "the key stays off until an amount is typed");
        let typed = BridgeForm { amount: "x".into(), ..f.clone() };
        sh.desk.sh.wallet = Some(crate::house::wallet::Wallet { bridge: Some((typed.key(), "x".into(), Err(bad.clone()))), ..Default::default() });
        sh.desk.open_cross(typed);
        let v = sheet_view(&sh, Lang::Zh).expect("the cross sheet is open");
        assert!(v.main.why.is_some() && !v.main.lit, "a typed amount that does not read keeps the key off with a reason");
    }

    #[test]
    fn the_wallet_sheet_says_a_withdrawal_as_a_withdrawal_and_leaves_the_deposit_and_cctp_sheets_alone() {
        let me = "0x00000000000000000000000000000000000000a1";
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.desk.addr = me.into();
        sh.desk.sh.wallet = Some(crate::house::wallet::Wallet::default());
        let row = |v: &SheetView, k: Key| v.rows.iter().find(|(x, _)| *x == get(Lang::Zh, k).0).map(|(_, y)| y.clone()).unwrap_or_default();
        sh.desk.open_cross(BridgeForm { from: 10, to: 1, token: Some(USDT_OP.into()), entry: Entry::Wallet, ..BridgeForm::default() });
        let wd = sheet_view(&sh, Lang::Zh).expect("the cross sheet is open");
        assert_eq!(row(&wd, Key::FlowArrive), get(Lang::Zh, Key::WdProvenWhy).0, "victim: a person taking USDT back from OP who is told it arrives in minutes");
        assert!(row(&wd, Key::FlowTxs).contains("证明、领取"), "two more on mainnet: {:?}", wd.rows);
        assert_eq!(wd.main.word, get(Lang::Zh, Key::WdKey).0, "the main key withdraws");
        assert_eq!(wd.note.as_deref(), Some(get(Lang::Zh, Key::WdFoot).0.as_str()), "the reminder line, as on the network page");
        let net = crate::house::flows::withdraw_sheet(Lang::Zh, 10, 1, None).expect("the withdrawal lane");
        assert!(net.rows.iter().all(|r| wd.rows.contains(r)), "one model on both pages: {:?} · {:?}", net.rows, wd.rows);
        sh.desk.open_cross(BridgeForm { from: 1, to: 10, token: Some(USDT_MAIN.into()), entry: Entry::Wallet, ..BridgeForm::default() });
        let dep = sheet_view(&sh, Lang::Zh).expect("the cross sheet is open");
        assert!(row(&dep, Key::FlowArrive).starts_with("约数分钟"), "the deposit sheet is unchanged: {:?}", dep.rows);
        assert!(dep.note.is_none() && dep.main.word.starts_with("存入"), "{:?}", dep.main.word);
        sh.desk.open_cross(BridgeForm { from: 1, to: 10, token: Some(USDC_MAIN.into()), entry: Entry::Wallet, ..BridgeForm::default() });
        let cctp = sheet_view(&sh, Lang::Zh).expect("the cross sheet is open");
        assert_eq!(row(&cctp, Key::FlowArrive), get(Lang::Zh, Key::XArriveCctp).0, "the CCTP sheet is unchanged");
        assert!(cctp.note.is_none(), "no withdrawal reminder on CCTP");
    }

    #[test]
    fn the_no_lane_sentence_on_the_window_is_the_one_the_command_line_refuses_with() {
        assert_eq!(get(Lang::Zh, Key::XNoLane).0, eravon_wallet::cross::NO_LANE_SAY, "one sentence, two faces");
    }
}
