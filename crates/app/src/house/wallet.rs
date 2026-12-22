use eravon_literals::json::Out;
use eravon_wallet::balance::Balances;
use eravon_wallet::send::Amount;
use eravon_wallet::tx::Tx;

use crate::house::seller::Said;

#[derive(Clone, Debug)]
pub struct Purse {
    pub chain: u64,
    pub balances: Result<Balances, Said>,
    pub formers: Vec<Balances>,
}

#[derive(Clone, Debug, Default)]
pub struct Wallet {
    pub me: String,
    pub purses: Vec<Purse>,
    pub balances: Option<Result<Balances, Said>>,
    pub txs: Option<Result<Vec<Tx>, Said>>,
    pub filled: usize,
    pub qr: Option<(usize, Vec<bool>)>,
    pub open_tx: Option<String>,
    pub sheet: bool,
    pub said: Option<Said>,
    pub fill_said: Option<Said>,
    pub copied: Option<String>,
    pub all: Option<(u64, Option<String>, Result<String, Said>)>,
    pub vault: Option<Result<Vault, Said>>,
    pub vaults: Vec<(u64, Result<Vault, Said>)>,
    pub vault_set: Option<VaultSet>,
    pub orders_in: Vec<(u64, String)>,
    pub formers: Vec<eravon_wallet::balance::Balances>,
    pub sent_out: Option<Result<Out, eravon_cli::fault::Fault>>,
    pub bridge: Option<(crate::house::desk::BridgeKey, String, Result<BridgeDry, Said>)>,
    pub quote: Option<crate::house::swap::QuoteRead>,
    pub gl_quote: Option<(crate::house::swap::QuoteKey, Result<eravon_wallet::gasless::Offer, Said>)>,
    pub swap_all: Option<(u64, Option<String>, Result<String, Said>)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BridgeDry {
    pub available: String,
    pub balance: String,
    pub fee: String,
    pub fee_unread: Option<(String, String)>,
    pub covered: bool,
    pub kind: String,
    pub legs: Vec<String>,
    pub claim_fee: Option<Result<String, (String, String)>>,
    pub claim_have: Option<Result<String, (String, String)>>,
    pub l1_need: Option<String>,
    pub l1_have: Option<String>,
    pub wait: Option<u64>,
}

fn dry_of(rows: &[(&'static str, Out)]) -> BridgeDry {
    let at = |k: &str| rows.iter().find(|(n, _)| *n == k).and_then(|(_, v)| match v {
        Out::S(s) => Some(s.clone()),
        _ => None,
    }).unwrap_or_default();
    let get = |k: &str| rows.iter().find(|(n, _)| *n == k).map(|(_, v)| v);
    let pair = |k: &str| -> Option<Result<String, (String, String)>> {
        match get(k)? {
            Out::S(s) => Some(Ok(s.clone())),
            Out::O(m) => {
                let f = |n: &str| m.iter().find(|(x, _)| *x == n).and_then(|(_, v)| if let Out::S(s) = v { Some(s.clone()) } else { None }).unwrap_or_default();
                Some(Err((f("name"), f("detail"))))
            }
            _ => None,
        }
    };
    let legs: Vec<String> = match get("calls") {
        Some(Out::A(calls)) => calls.iter().filter_map(|c| if let Out::O(m) = c { m.iter().find(|(n, _)| *n == "kind").and_then(|(_, v)| if let Out::S(s) = v { Some(s.clone()) } else { None }) } else { None }).collect(),
        _ => vec![eravon_wallet::flows::STEP_DEPOSIT.to_string()],
    };
    let fee = if at("fee").is_empty() { at("feeKept") } else { at("fee") };
    let covered = match get("feeCovered") {
        Some(Out::B(b)) => *b,
        _ => !fee.is_empty(),
    };
    BridgeDry { available: at("available"), balance: at("balance"), fee, fee_unread: pair("feeUnread").and_then(Result::err), covered, kind: at("kind"), legs, claim_fee: pair("claimFee"), claim_have: pair("claimHave"), l1_need: Some(at("l1Need")).filter(|x| !x.is_empty()), l1_have: Some(at("l1Have")).filter(|x| !x.is_empty()), wait: match get("claimAfter") {
        Some(Out::N(n)) => Some(*n),
        _ => None,
    } }
}

pub fn order_tokens(s: &eravon_vault::session::Session, data: &str, me: &str, seller: bool) -> Vec<(u64, String)> {
    let rows: Vec<(u64, String)> = if seller {
        let o = crate::house::orders::Orders::table_only(data, me);
        o.table.iter().flatten().flatten().map(|r| (r.chain_id, r.token.clone())).collect()
    } else {
        let b = crate::house::buyer_orders::BOrders::load(s, data, me);
        b.rows.iter().flatten().flatten().map(|r| (r.row.chain_id, r.row.token.clone())).collect()
    };
    let mut out: Vec<(u64, String)> = Vec::new();
    for (c, t) in rows {
        let t = t.to_ascii_lowercase();
        if !t.is_empty() && !out.contains(&(c, t.clone())) {
            out.push((c, t));
        }
    }
    out
}

pub fn tokens_on(pairs: &[(u64, String)], chain: u64) -> Vec<String> {
    pairs.iter().filter(|(c, _)| *c == chain).map(|(_, t)| t.clone()).collect()
}

pub fn tokens_in<'a>(tokens: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in tokens.map(str::to_ascii_lowercase).filter(|t| !t.is_empty()) {
        if !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

pub const VAULT_SHEET: &str = "wl-vault";
pub const BRIDGE_SHEET: &str = "wallet-bridge";

#[derive(Clone, Debug)]
pub struct VaultSet {
    pub chain: u64,
    pub token: String,
    pub amount: String,
    pub calls: Result<Setup, Said>,
}

#[derive(Clone, Debug)]
pub enum Setup {
    Calls(Vec<eravon_standard::call::Call>),
    Proposals(Vec<(String, Vec<String>)>),
    Sent(Vec<String>),
}

pub const VAULT_SEND: &str = "wl-vault-send";

pub const E_WL_AGAIN: &str = eravon_cli::seller::E_P7_AGAIN;

pub fn wire_once(data: &str, me: &str, chain: u64, f: &eravon_cli::shared::Flags) -> eravon_cli::fault::R<eravon_cli::shared::Wire> {
    let (inline, file) = eravon_cli::shared::nodes_given(f);
    if inline.is_empty() && file.is_none() {
        return crate::house::orders::wire_on(data, me, chain).map_err(|e| eravon_cli::fault::Fault::Down { layer: "A2", token: e.name, why: e.detail });
    }
    let (table, source) = eravon_cli::home::table(chain, None, &inline, file, None)?;
    let table = table.with_indexes(eravon_vault::store::indexes(data, me)).and_indexes(eravon_cli::shared::log_indexes_given(f, chain)?);
    let t = eravon_cli::home::transport(None, None, false)?;
    eravon_scan::floor::seed_here();
    Ok(eravon_cli::shared::Wire { t, table, source, chain_id: chain, logic: eravon_cli::home::logic(None), registries: crate::house::orders::injected() })
}

#[derive(Clone, Debug, Default)]
pub struct Vault {
    pub chain: u64,
    pub fund: String,
    pub own: bool,
    pub company: String,
    pub logic: String,
    pub rows: Vec<(String, Result<eravon_goods::fund::State, Said>)>,
    pub hints: Vec<eravon_goods::fund::Hint>,
    pub waiting: Vec<Waiting>,
    pub decimals: std::collections::BTreeMap<String, Option<u64>>,
    pub in_flight: Option<Result<Vec<(String, eravon_terms::u256::U256)>, Said>>,
    pub worth: Vec<(String, eravon_wallet::worth::Worth)>,
    pub held_worth: Vec<(String, eravon_wallet::worth::Worth)>,
    pub in_flight_worth: Vec<(String, eravon_wallet::worth::Worth)>,
}

#[derive(Clone, Debug)]
pub struct Waiting {
    pub id: String,
    pub token: String,
    pub deposit: Result<eravon_terms::u256::U256, Said>,
}

impl Vault {
    pub fn stands(&self, token: &str, available: &eravon_terms::u256::U256) -> (usize, usize) {
        let on: Vec<&Waiting> = self.waiting.iter().filter(|w| w.token.eq_ignore_ascii_case(token)).collect();
        let ds: Vec<eravon_terms::u256::U256> = on.iter().map_while(|w| w.deposit.as_ref().ok().copied()).collect();
        (eravon_goods::fund::stands(available, &ds), on.len())
    }
}

fn waits(s: eravon_watch::order::State) -> bool {
    use eravon_watch::order::State as S;
    !matches!(s, S::Deployed | S::Expired | S::Revoked | S::Cancelled)
}

pub(crate) fn bad(f: eravon_wallet::fault::Fault) -> Said {
    Said::bad(&f.token, f.detail)
}

pub(crate) fn own_vault(data: &str, me: &str) -> bool {
    crate::house::orders::company_mode(data, me).is_none() && eravon_payways::ways::read(data, me).is_ok_and(|w| w.fund.eq_ignore_ascii_case(me))
}

#[allow(clippy::too_many_arguments)]
fn sign_own(s: &eravon_vault::session::Session, data: &str, me: &str, w: &eravon_cli::shared::Wire, token: &str, units: &eravon_terms::u256::U256, calls: &[eravon_standard::call::Call], still: &dyn Fn() -> bool) -> Result<Vec<String>, Said> {
    let key = || s.own_key(me, me).map_err(|e| eravon_cli::fault::Fault::Arg(format!("{}:{}", e.name(), e.detail())));
    let k = eravon_wallet::tx::Keep { data, writer: crate::house::seam::WRITER, owner: me };
    let last = calls.len().saturating_sub(1);
    let mut done: Vec<String> = Vec::new();
    for (i, call) in calls.iter().enumerate() {
        if !still() {
            return Err(Said::bad("E_APP_STALE", crate::house::i18n::t(crate::house::i18n::Key::ErrESTORESTALE)));
        }
        let amount = if i == last { units.to_dec() } else { "0".to_string() };
        let tag = eravon_wallet::tx::Tag::moving(eravon_wallet::tx::Kind::Approve, "", token, &amount);
        match eravon_wallet::tx::post(&k, w, me, &key, &eravon_cli::send::Opts::default(), call, "0", &tag) {
            Ok(tx) => done.push(tx),
            Err(f) => {
                let mut e = bad(f);
                if !done.is_empty() {
                    e.detail = format!("{};前面 {} 笔已上链:{}", e.detail, done.len(), done.join("、"));
                }
                return Err(e);
            }
        }
    }
    Ok(done)
}

fn doc_logic(data: &str, me: &str, id: &str) -> Option<String> {
    let b = eravon_goods::goods::terms_of(data, me, id).ok()??;
    eravon_terms::doc::terms(&b).ok().map(|t| t.logic)
}

impl Wallet {
    pub fn open(s: &eravon_vault::session::Session, data: &str, me: &str, seller: bool) -> Wallet {
        crate::house::mark::mark(eravon_wallet::mark::FEATURE);
        let mut w = Wallet { me: me.to_ascii_lowercase(), qr: eravon_wallet::balance::receive_qr(me), ..Wallet::default() };
        w.reread(s, data, me, seller);
        w
    }

    pub fn chains(&self) -> Vec<u64> {
        self.purses.iter().map(|p| p.chain).collect()
    }

    pub fn purse(&self, chain: u64) -> Option<&Purse> {
        self.purses.iter().find(|p| p.chain == chain)
    }

    pub fn chain_of(&self, asked: Option<u64>) -> Result<u64, Said> {
        match (asked, self.purses.as_slice()) {
            (Some(c), _) if self.purses.iter().any(|p| p.chain == c) || self.purses.is_empty() => Ok(c),
            (Some(c), _) => Err(Said::bad(eravon_cli::deskops::chain::E_CHAIN_NOT_ADDED, c.to_string())),
            (None, [one]) => Ok(one.chain),
            (None, _) => Err(Said::bad(eravon_cli::deskops::chain::E_CHAIN_PICK, self.chains().iter().map(u64::to_string).collect::<Vec<_>>().join("、"))),
        }
    }

    pub fn reread(&mut self, s: &eravon_vault::session::Session, data: &str, me: &str, seller: bool) {
        self.orders_in = order_tokens(s, data, me, seller);
        self.reload(s, data, me);
    }

    pub fn reload(&mut self, s: &eravon_vault::session::Session, data: &str, me: &str) {
        if !self.me.eq_ignore_ascii_case(me) {
            self.me = me.to_ascii_lowercase();
            self.qr = eravon_wallet::balance::receive_qr(me);
            self.open_tx = None;
            self.copied = None;
            self.orders_in.clear();
        }
        if let Err(e) = eravon_vault::session::need_open(s) {
            let x = crate::house::said_of(&e);
            self.balances = Some(Err(x.clone()));
            self.txs = Some(Err(x));
            self.purses.clear();
            return;
        }
        let k = eravon_wallet::tx::Keep { data, writer: crate::house::seam::WRITER, owner: me };
        let (mut filled, mut fill_said) = (0, None);
        let mut purses = Vec::new();
        let mut lost: Vec<String> = Vec::new();
        for chain in crate::house::sync::chains_of(data, me, crate::house::sync::ALL) {
            match crate::house::orders::wire_on(data, me, chain) {
                Ok(wire) => {
                    crate::house::gasusd::read_on(&wire, crate::house::desk::wall_now());
                    match eravon_wallet::tx::fill(&k, &wire) {
                        Ok((n, refused)) => {
                            filled += n;
                            fill_said = fill_said.or(refused.map(bad));
                        }
                        Err(f) => fill_said = fill_said.or(Some(bad(f))),
                    }
                    for t in eravon_wallet::tx::list_on(data, me, chain).unwrap_or_default().into_iter().filter(|t| t.status.is_empty()) {
                        if eravon_cli::deskops::direct::lost(&wire, &t.hash) == Ok(true) {
                            lost.push(t.hash);
                        }
                    }
                    let extra = tokens_on(&self.orders_in, chain);
                    purses.push(Purse { chain, balances: Ok(eravon_wallet::balance::read_at(&wire, data, me, &extra, Some(crate::house::desk::wall_now()))), formers: eravon_wallet::balance::formers(&wire, data, me, &extra) });
                }
                Err(e) => purses.push(Purse { chain, balances: Err(e), formers: Vec::new() }),
            }
        }
        (self.filled, self.fill_said) = (filled, fill_said);
        self.balances = purses.first().map(|p| p.balances.clone());
        self.formers = purses.first().map(|p| p.formers.clone()).unwrap_or_default();
        self.purses = purses;
        self.txs = Some(eravon_wallet::tx::list(data, me).map_err(bad).map(|mut v| {
            for t in v.iter_mut().filter(|t| lost.iter().any(|h| h.eq_ignore_ascii_case(&t.hash))) {
                t.status = eravon_cli::deskops::receipts::LOST.to_string();
            }
            v
        }));
    }

    pub fn send_plan(&self, me: &str, token: Option<&str>, amount: &Amount, to: &str, again: Option<&str>) -> Result<(), Said> {
        if !self.me.eq_ignore_ascii_case(me) {
            return Err(Said::bad("E_APP_KEY_CHANGED", crate::fill!(crate::house::i18n::Key::WlKeyChanged; me.to_string(), self.me)));
        }
        if again.is_some_and(|a| !eravon_addrbook::same(a, to)) {
            return Err(Said::bad(E_WL_AGAIN, crate::house::i18n::t(crate::house::i18n::Key::ErrEP7AGAIN)));
        }
        eravon_wallet::send::plan(token, amount, to).map_err(bad)
    }

    pub fn read_vault(&mut self, data: &str, me: &str) {
        self.vaults = crate::house::sync::chains_of(data, me, crate::house::sync::TRADE).into_iter().map(|c| (c, vault_read(data, me, c))).collect();
        self.vault = self.vaults.first().map(|(_, v)| v.clone());
    }

    pub fn vault_on(&self, chain: u64) -> Option<&Result<Vault, Said>> {
        self.vaults.iter().find(|(c, _)| *c == chain).map(|(_, v)| v)
    }
}

fn richer(a: Option<&eravon_terms::u256::U256>, b: Option<&eravon_terms::u256::U256>) -> std::cmp::Ordering {
    match (a, b) {
        (Some(x), Some(y)) => y.cmp_u(x),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

fn answered(f: &eravon_standard::fault::Fault) -> bool {
    matches!(f, eravon_standard::fault::Fault::Abi(_) | eravon_standard::fault::Fault::Form(_)) || f.name() == eravon_chain::fault::Fault::Execution(String::new()).name()
}

fn held_in(w: &eravon_cli::shared::Wire, fund: &str, tokens: Vec<String>) -> Result<Vec<(String, eravon_terms::u256::U256)>, Said> {
    let asks: Vec<(String, String)> = tokens.iter().map(|t| (t.clone(), fund.to_string())).collect();
    eravon_chain::read::together(&w.t, &w.table, || eravon_standard::chain::ahead_erc20_balances(&w.t, &w.table, &asks));
    let mut held = Vec::new();
    for t in tokens {
        match eravon_standard::chain::erc20_balance(&w.t, &w.table, &t, fund) {
            Ok(r) => {
                let b = eravon_terms::u256::U256::from_be(&r.value);
                if !b.is_zero() {
                    held.push((t, b));
                }
            }
            Err(f) if answered(&f) => {}
            Err(f) => return Err(Said::bad(&f.name(), f.detail())),
        }
    }
    Ok(held)
}

pub(crate) fn vault_read(data: &str, me: &str, chain: u64) -> Result<Vault, Said> {
        let got = (|| -> Result<Vault, Said> {
            let w = crate::house::orders::wire_on(data, me, chain)?;
            let (seller, fund, company, own) = match crate::house::orders::company_mode(data, me) {
                Some((c, _)) => {
                    let co = crate::house::orders::open_company(&w, &c)?;
                    (co.address.clone(), co.views.wallet.clone(), co.address, false)
                }
                None => {
                    let ways = eravon_payways::ways::read(data, me).map_err(|e| Said::bad(e.name(), e.detail()))?;
                    (me.to_string(), ways.fund, String::new(), ways.own)
                }
            };
            let mut v = Vault { chain, fund: fund.clone(), own, company, logic: w.logic.clone(), ..Vault::default() };
            let rows = eravon_goods::goods::list(data, me, "").map_err(|e| Said::bad(e.name(), e.detail()))?;
            let mut tokens: Vec<String> = eravon_wallet::balance::settlement(data, chain).into_iter().map(|(_, a, _)| a.to_ascii_lowercase()).collect();
            for r in rows.iter().filter(|r| !r.draft && r.chain == chain) {
                if let Some(t) = crate::house::coin::cell(r.chain, &r.token).map(|a| a.to_ascii_lowercase()) {
                    if !tokens.contains(&t) {
                        tokens.push(t);
                    }
                }
                if let Some(h) = doc_logic(data, me, &r.id).and_then(|l| eravon_goods::fund::new_standard(&l)) {
                    if !v.hints.contains(&h) {
                        v.hints.push(h);
                    }
                }
            }
            if !fund.is_empty() {
                let now = crate::house::desk::wall_now();
                let held = held_in(&w, &fund, tokens)?;
                let tokens: Vec<String> = held.iter().map(|(t, _)| t.clone()).collect();
                eravon_chain::read::together(&w.t, &w.table, || eravon_standard::worth::ahead(&w.t, &w.table, &tokens));
                for (t, balance) in held {
                    let st = eravon_goods::fund::state(&w.t, &w.table, &w.logic, &seller, &fund, &t).map_err(|(n, d)| Said::bad(&n, d));
                    let d = crate::house::coin::decimals_read(&w, &t);
                    if let Ok(x) = &st {
                        v.worth.push((t.clone(), eravon_standard::worth::on(&w.t, &w.table, &t, &x.available.to_dec(), d, now)));
                    }
                    v.held_worth.push((t.clone(), eravon_standard::worth::on(&w.t, &w.table, &t, &balance.to_dec(), d, now)));
                    v.decimals.insert(t.clone(), d);
                    v.rows.push((t, st));
                }
                let cents = |t: &str| v.held_worth.iter().find(|(x, _)| x == t).and_then(|(_, w)| w.cents().cloned());
                v.rows.sort_by(|a, b| richer(cents(&a.0).as_ref(), cents(&b.0).as_ref()));
                if own && v.company.is_empty() {
                    let o = crate::house::orders::Orders::table_only_on(data, me, chain);
                    v.in_flight = Some(match o.complete_table() {
                        Some(Ok(rows)) => Ok(eravon_orders::table::in_flight(&rows, &fund)),
                        Some(Err(e)) => Err(e),
                        None => Ok(Vec::new()),
                    });
                    if let Some(Ok(rows)) = &v.in_flight {
                        for (t, amount) in rows.iter().filter(|(_, a)| !a.is_zero()) {
                            let d = v.decimals.get(t).copied().flatten().or_else(|| crate::house::coin::decimals_read(&w, t));
                            v.in_flight_worth.push((t.clone(), eravon_standard::worth::on(&w.t, &w.table, t, &amount.to_dec(), d, now)));
                        }
                    }
                }
                let sw = crate::house::orders::sw(&w);
                let mut orders = eravon_watch::order::all(data, me).map_err(|(n, d)| Said::bad(&n, d))?;
                orders.retain(|o| waits(o.state) && eravon_watch::poll::order_chain(data, me, o) == chain);
                orders.reverse();
                for o in orders {
                    let deposit = eravon_watch::poll::deal(data, me, &o, &sw).map_err(|(n, d)| Said::bad(&n, d)).and_then(|d| {
                        let p = eravon_chain::recall::outside(|| eravon_watch::act::priced(&sw, &d.o)).map_err(|r| Said::bad(&r.name, format!("{}:{}", r.gate, r.why)))?;
                        if let Some(h) = eravon_goods::fund::large_deposit(&p.deposit, &d.o.offer.amount, d.o.offer.buyer_may_open) {
                            if !v.hints.contains(&h) {
                                v.hints.push(h);
                            }
                        }
                        Ok(p.deposit)
                    });
                    v.waiting.push(Waiting { id: o.id.clone(), token: o.token.to_ascii_lowercase(), deposit });
                }
            }
            Ok(v)
        })();
        got
}

impl Wallet {
    #[allow(clippy::too_many_arguments)]
    pub fn vault_setup(&mut self, s: &eravon_vault::session::Session, data: &str, me: &str, dir: &str, now: u64, chain: u64, token: &str, amount: &str, still: &dyn Fn() -> bool) {
        let mut set_to: Option<eravon_terms::u256::U256> = None;
        let calls = (|| -> Result<Setup, Said> {
            let units = |w: &eravon_cli::shared::Wire| -> Result<eravon_terms::u256::U256, Said> {
                let rows = eravon_vault::tokens::current();
                let d = eravon_standard::chain::amount_decimals(&w.t, &w.table, &rows, token).ok_or_else(|| Said::bad("E_P7_DECIMALS", crate::fill!(crate::house::i18n::Key::P7DecimalsUnread; token.to_string())))?;
                eravon_wallet::send::amount_of(amount, d).map_err(|e| Said::bad(&e.token, e.detail))
            };
            if let Some((c, time_on)) = crate::house::orders::company_mode(data, me) {
                if dir.is_empty() {
                    return Err(Said::bad("E_ORDERS_EXPORT_DIR", crate::house::i18n::t(crate::house::i18n::Key::OrdersExportDirPick)));
                }
                let w = crate::house::orders::wire_on(data, me, chain)?;
                let units = units(&w)?;
                let co = crate::house::orders::open_company(&w, &c)?;
                let set = eravon_cli::seller::company_setup(&w, &co, token, &units).map_err(|f| Said::bad(f.name(), f.detail()))?;
                let at = std::path::Path::new(&crate::house::seam::order_proposal_dir(dir, &token.to_ascii_lowercase(), set.allow.verb)).join("proposal.json").display().to_string();
                let mut out = Vec::new();
                let mut write = |path: &str, e: eravon_cli::company::Export| -> Result<(), Said> {
                    let rows = eravon_cli::company::write(now, &w, &co, path, time_on, true, e).map_err(|f| Said::bad(f.name(), f.detail()))?;
                    out.push((path.to_string(), eravon_cli::company::face_of(&rows)));
                    Ok(())
                };
                write(&at, set.allow)?;
                if let Some(bind) = set.bind {
                    write(&eravon_cli::seller::bind_path(&at).map_err(|f| Said::bad(f.name(), f.detail()))?, bind)?;
                }
                return Ok(Setup::Proposals(out));
            }
            let fund = eravon_payways::ways::read(data, me).map_err(|e| Said::bad(e.name(), e.detail()))?.fund;
            if fund.is_empty() {
                return Err(Said::bad(eravon_goods::goods::E_GOODS_FUND_UNSET, crate::house::i18n::t(crate::house::i18n::Key::WlVaultUnset)));
            }
            let w = crate::house::orders::wire_on(data, me, chain)?;
            let units = units(&w)?;
            set_to = Some(units);
            let st = eravon_goods::fund::state(&w.t, &w.table, &w.logic, me, &fund, token).map_err(|(n, d)| Said::bad(&n, d))?;
            let calls = eravon_goods::fund::setup(&w.logic, token, me, &fund, &units, &st.allowance, st.bound, &fund).map_err(|(n, d)| Said::bad(&n, d))?;
            if !own_vault(data, me) || calls.is_empty() {
                return Ok(Setup::Calls(calls));
            }
            sign_own(s, data, me, &w, token, &units, &calls, still).map(Setup::Sent)
        })();
        let sent = matches!(calls, Ok(Setup::Sent(_)));
        if let (true, Some(units)) = (sent, set_to) {
            self.read_vault(data, me);
            self.allowance_landed(chain, token, &units);
        }
        if sent {
            let coin = crate::house::coin::name(chain, crate::lang::lang(), token);
            self.said = Some(Said::ok(crate::house::i18n::filln(crate::house::i18n::Key::WlAllowanceNow, &[amount.trim(), &coin])));
        } else if let (Err(e), true) = (&calls, own_vault(data, me)) {
            self.said = Some(e.clone());
        }
        self.vault_set = Some(VaultSet { chain, token: token.to_ascii_lowercase(), amount: amount.to_string(), calls });
    }

    fn allowance_landed(&mut self, chain: u64, token: &str, units: &eravon_terms::u256::U256) {
        let lift = |v: &mut Vault| {
            for (t, st) in v.rows.iter_mut() {
                if let (true, Ok(x)) = (t.eq_ignore_ascii_case(token), st.as_mut()) {
                    if x.allowance.cmp_u(units) == std::cmp::Ordering::Less {
                        x.allowance = *units;
                        x.available = if x.balance.cmp_u(units) == std::cmp::Ordering::Less { x.balance } else { *units };
                    }
                }
            }
        };
        for (c, v) in self.vaults.iter_mut() {
            if let (true, Ok(v)) = (*c == chain, v.as_mut()) {
                lift(v);
            }
        }
        if let Some(Ok(v)) = self.vault.as_mut().filter(|v| v.as_ref().is_ok_and(|v| v.chain == chain)) {
            lift(v);
        }
    }

    pub fn read_all(&mut self, data: &str, me: &str, chain: u64, token: Option<&str>, to: &str, seller: bool) {
        let got = crate::house::orders::wire_on(data, me, chain).and_then(|w| {
            crate::house::gasusd::read_on(&w, crate::house::desk::wall_now());
            let held = crate::house::swap::held_on(data, me, chain, token, seller)?;
            eravon_wallet::send::sendable(&w, me, token, to, &held).map(|v| v.to_dec()).map_err(bad)
        });
        self.all = Some((chain, token.map(str::to_string), got));
    }

    pub fn decimals_of(&self, chain: u64, token: &str) -> Option<u64> {
        self.purse(chain)?.balances.as_ref().ok()?.coin(token)?.decimals
    }

    #[allow(clippy::too_many_arguments)]
    pub fn transfer(&mut self, s: &eravon_vault::session::Session, data: &str, me: &str, chain: u64, flags: &eravon_cli::shared::Flags, seller: bool, vouched: bool, still: &dyn Fn() -> bool) {
        if !self.me.eq_ignore_ascii_case(me) {
            let e = Said::bad("E_APP_KEY_CHANGED", crate::fill!(crate::house::i18n::Key::WlKeyChanged; me.to_string(), self.me));
            self.sent_out = Some(Err(eravon_cli::fault::Fault::Down { layer: "desk", token: e.name.clone(), why: e.detail.clone() }));
            self.said = Some(e);
            return;
        }
        let token = eravon_wallet::send::token_of(flags).map(|t| t.trim().to_ascii_lowercase());
        let k = eravon_wallet::tx::Keep { data, writer: crate::house::seam::WRITER, owner: me };
        let got = eravon_wallet::send::send_out(&k, &|| wire_once(data, me, chain, flags), s, me, &eravon_wallet::send::Ask { flags, seller, vouched }, still);
        match got {
            Ok(done) => {
                self.sent_out = Some(Ok(eravon_cli::answer::ok(done.rows)));
                let Some(x) = done.sent else { return };
                let lang = crate::lang::lang();
                let word = match token.as_deref() {
                    Some(t) => crate::house::coin::pair(chain, lang, &x.amount, self.decimals_of(chain, t), t).0,
                    None => crate::house::coin::native_shown(chain, lang, &x.amount),
                };
                self.said = Some(match done.unkept {
                    Some(e) => Said::bad("E_P7_KEEP", crate::fill!(crate::house::i18n::Key::P7KeepSaid; x.tx.clone(), e.token.clone(), e.detail.clone())),
                    None => Said::ok(format!("{} · {word} · {}", crate::house::i18n::t(crate::house::i18n::Key::WlSentSaid), x.tx)),
                });
                self.sheet = false;
                self.reload(s, data, me);
            }
            Err(f) => {
                self.said = Some(bad(eravon_wallet::fault::lift(f.clone())));
                self.sent_out = Some(Err(f));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn next(&mut self, s: &eravon_vault::session::Session, data: &str, me: &str, id: &str, flags: &eravon_cli::shared::Flags, now: u64, still: &dyn Fn() -> bool) {
        if !self.me.eq_ignore_ascii_case(me) {
            let e = Said::bad("E_APP_KEY_CHANGED", crate::fill!(crate::house::i18n::Key::WlKeyChanged; me.to_string(), self.me));
            self.sent_out = Some(Err(eravon_cli::fault::Fault::Down { layer: "desk", token: e.name.clone(), why: e.detail.clone() }));
            self.said = Some(e);
            return;
        }
        let k = eravon_wallet::tx::Keep { data, writer: crate::house::seam::WRITER, owner: me };
        let wires = crate::house::flows::wires(data.to_string(), me.to_string());
        match eravon_wallet::cross::next_out(&k, &wires, &eravon_wallet::flows::ask_circle, s, me, id, flags, now, still) {
            Ok(done) => {
                let arrived = done.rows.iter().any(|(n, v)| *n == "arrived" && matches!(v, Out::B(true)));
                self.sent_out = Some(Ok(eravon_cli::answer::ok(done.rows)));
                if arrived && eravon_cli::send::asked(flags) {
                    self.said = Some(Said::ok(crate::house::i18n::t(crate::house::i18n::Key::XArrivedSaid)));
                    self.reload(s, data, me);
                    return;
                }
                let Some(x) = done.sent else { return };
                self.said = Some(Said::ok(format!("{} · {}", crate::house::i18n::t(crate::house::i18n::Key::PhoneOrdersNoteSentWaiting), x.tx)));
                self.reload(s, data, me);
            }
            Err(f) => {
                if eravon_cli::send::asked(flags) {
                    self.said = Some(bad(eravon_wallet::fault::lift(f.clone())));
                }
                self.sent_out = Some(Err(f));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn deposit(&mut self, s: &eravon_vault::session::Session, data: &str, me: &str, key: crate::house::desk::BridgeKey, seller: bool, flags: &eravon_cli::shared::Flags, now: u64, still: &dyn Fn() -> bool) {
        let (from, to) = (key.from, key.to);
        if !self.me.eq_ignore_ascii_case(me) {
            let e = Said::bad("E_APP_KEY_CHANGED", crate::fill!(crate::house::i18n::Key::WlKeyChanged; me.to_string(), self.me));
            self.sent_out = Some(Err(eravon_cli::fault::Fault::Down { layer: "desk", token: e.name.clone(), why: e.detail.clone() }));
            self.said = Some(e);
            return;
        }
        let k = eravon_wallet::tx::Keep { data, writer: crate::house::seam::WRITER, owner: me };
        let dry = !eravon_cli::send::asked(flags);
        let asked = eravon_wallet::send::amount_asked(flags).unwrap_or_default();
        let wd_wires = crate::house::flows::wires(data.to_string(), me.to_string());
        let got = match key.coin.clone() {
            _ if eravon_wallet::withdraw::goes_back(key.coin.as_deref(), from, to) => eravon_wallet::withdraw::withdraw_out(&k, &wd_wires, s, me, from, to, key.coin.as_deref(), flags, now, still),
            None => eravon_wallet::send::deposit_out(&k, &|| wire_once(data, me, from, flags), s, me, to, flags, now, still),
            Some(coin) => wire_once(data, me, from, flags).and_then(|w| {
                let held = crate::house::swap::held_on(data, me, from, Some(&coin), seller).map_err(|e| eravon_cli::fault::Fault::Down { layer: "P9", token: e.name.clone(), why: e.detail.clone() })?;
                let wires = crate::house::flows::wires(data.to_string(), me.to_string());
                let a = eravon_wallet::cross::BridgeAsk { flags, coin, to, held };
                eravon_wallet::cross::bridge_out(&k, &w, &wires, &eravon_wallet::flows::ask_circle, s, me, &a, now, still)
            }),
        };
        match got {
            Ok(done) => {
                if dry {
                    self.bridge = Some((key.clone(), asked.clone(), Ok(dry_of(&done.rows))));
                }
                self.sent_out = Some(Ok(eravon_cli::answer::ok(done.rows)));
                let Some(x) = done.sent else { return };
                let lang = crate::lang::lang();
                let (word, said) = match key.coin.as_deref() {
                    None => (crate::house::coin::native_shown(from, lang, &x.amount), crate::house::i18n::Key::FlowDepositedSaid),
                    Some(c) => (crate::house::coin::pair(from, lang, &x.amount, None, c).0, if eravon_literals::constants::lane(Some(c), from, to).is_some_and(|l| l.way == eravon_literals::constants::Way::Cctp) { crate::house::i18n::Key::XBurnedSaid } else { crate::house::i18n::Key::FlowDepositedSaid }),
                };
                self.said = Some(match done.unkept {
                    Some(e) => Said::bad("E_P7_KEEP", crate::fill!(crate::house::i18n::Key::P7KeepSaid; x.tx.clone(), e.token.clone(), e.detail.clone())),
                    None => Said::ok(format!("{} · {word} · {}", crate::house::i18n::t(said), x.tx)),
                });
                self.reload(s, data, me);
            }
            Err(f) => {
                let said = bad(eravon_wallet::fault::lift(f.clone()));
                if dry {
                    self.bridge = Some((key, asked, Err(said.clone())));
                } else {
                    self.said = Some(said);
                }
                self.sent_out = Some(Err(f));
            }
        }
    }

    pub fn move_former(&mut self, s: &eravon_vault::session::Session, data: &str, me: &str, chain: u64, from: &str, still: &dyn Fn() -> bool) {
        let Some(b) = self.purse(chain).and_then(|p| p.formers.iter().find(|b| b.address.eq_ignore_ascii_case(from))).cloned() else {
            self.said = Some(Said::bad("E_APP_STALE", crate::house::i18n::t(crate::house::i18n::Key::ErrESTORESTALE)));
            return;
        };
        let got = crate::house::orders::wire_on(data, from, chain).and_then(|w| {
            let k = eravon_wallet::tx::Keep { data, writer: crate::house::seam::WRITER, owner: me };
            let m = eravon_wallet::send::move_former(&k, &w, s, from, me, &b, still).map_err(bad)?;
            let lift = |e: eravon_cli::fault::Fault| bad(eravon_wallet::fault::lift(e));
            match m.stop {
                None => Ok(m.moved.len()),
                Some(eravon_cli::former::Stop::Eth(e)) if !m.moved.is_empty() => {
                    self.fill_said = Some(lift(e));
                    Ok(m.moved.len())
                }
                Some(eravon_cli::former::Stop::Token(e) | eravon_cli::former::Stop::Eth(e)) => Err(lift(e)),
            }
        });
        match got {
            Ok(n) => self.said = Some(Said::ok(crate::house::i18n::filln(crate::house::i18n::Key::WlFormerMoved, &[&n.to_string()]))),
            Err(e) => self.said = Some(e),
        }
        self.reload(s, data, me);
    }

    pub fn sums(&self) -> Sums {
        sums(self.purses.iter().map(|p| (p.chain, p.balances.as_ref().ok())))
    }

    pub fn vault_sums(&self) -> Sums {
        let held = |v: &Vault, t: &str| v.rows.iter().any(|(x, st)| x.eq_ignore_ascii_case(t) && st.as_ref().is_ok_and(|s| !s.available.is_zero()));
        let mut sums = sums_of(self.vaults.iter().map(|(c, v)| (*c, v.as_ref().map(|v| v.worth.iter().filter(|(t, _)| held(v, t)).map(|(_, w)| w).collect()).unwrap_or_default())));
        let order = sums_of(self.vaults.iter().map(|(c, v)| (*c, v.as_ref().map(|v| v.held_worth.iter().map(|(_, w)| w).collect()).unwrap_or_default()))).chains;
        sums.chains.sort_by_key(|(c, _, _)| order.iter().position(|(x, _, _)| x == c));
        sums
    }

    pub fn in_flight_sums(&self) -> Sums {
        sums_of(self.vaults.iter().map(|(c, v)| (*c, v.as_ref().map(|v| v.in_flight_worth.iter().map(|(_, w)| w).collect()).unwrap_or_default())))
    }

    pub fn tx(&self, hash: &str) -> Option<&Tx> {
        self.txs.as_ref()?.as_ref().ok()?.iter().find(|t| t.hash.eq_ignore_ascii_case(hash))
    }

    pub fn rows(&self) -> Out {
        let s = |x: &str| Out::S(x.to_string());
        let mut m: Vec<(&'static str, Out)> = vec![("filled", Out::N(self.filled as u64)), ("me", s(&self.me)), ("qr", Out::B(self.qr.is_some())), ("sheet", Out::B(self.sheet))];
        let one = |r: &Result<String, eravon_wallet::fault::Fault>| match r {
            Ok(v) => Out::S(v.clone()),
            Err(f) => Said::bad(&f.token, f.detail.clone()).out(),
        };
        let coins_of = |chain: u64, b: &Balances| {
            Out::A(
                b.coins
                    .iter()
                    .map(|c| {
                        let mut v = vec![("have", one(&c.have)), ("symbol", s(&c.symbol)), ("token", s(&c.token))];
                        if let Ok(h) = &c.have {
                            v.push(("haveText", listed_text(chain, h, &c.token)));
                        }
                        if let Some(d) = c.decimals {
                            v.push(("decimals", Out::N(d)));
                        }
                        v.extend(worth_rows(c));
                        v.sort_by(|a, b| a.0.cmp(b.0));
                        Out::O(v)
                    })
                    .collect(),
            )
        };
        let formers_of = |list: &[Balances]| {
            Out::A(
                list.iter()
                    .map(|b| {
                        let coins = b.coins.iter().filter(|c| c.have.as_ref().map_or(true, |x| x != "0")).map(|c| Out::O(vec![("have", one(&c.have)), ("token", s(&c.token))])).collect();
                        Out::O(vec![("address", s(&b.address)), ("coins", Out::A(coins)), ("native", one(&b.native))])
                    })
                    .collect(),
            )
        };
        if let Some(p) = self.purses.first() {
            match &p.balances {
                Ok(b) => {
                    m.push(("native", one(&b.native)));
                    if let Ok(w) = &b.native {
                        m.push(("nativeText", s(&text_of(w, Some(eravon_literals::constants::NATIVE_DECIMALS)))));
                    }
                    m.push(("coins", coins_of(p.chain, b)));
                }
                Err(e) => m.push(("native", e.out())),
            }
        } else if let Some(Err(e)) = &self.balances {
            m.push(("native", e.out()));
        }
        m.push(("formers", formers_of(self.purses.first().map(|p| p.formers.as_slice()).unwrap_or_default())));
        let sums = self.sums();
        m.push(("worth", sums.out()));
        let order: Vec<&Purse> = sums.chains.iter().filter_map(|(c, ..)| self.purse(*c)).collect();
        m.push((
            "chains",
            Out::A(
                order
                    .into_iter()
                    .map(|p| {
                        let mut x = vec![("chainId", Out::N(p.chain)), ("formers", formers_of(&p.formers)), ("nativeName", s(&crate::house::coin::native_name(p.chain, crate::house::i18n::Lang::En)))];
                        if let Some((_, priced, left)) = sums.chains.iter().find(|c| c.0 == p.chain) {
                            x.push(("unpriced", Out::N(*left as u64)));
                            x.push(("usd", priced.as_ref().map_or(Out::Null, |c| Out::S(eravon_wallet::worth::usd_text(c)))));
                        }
                        match &p.balances {
                            Ok(b) => {
                                x.push(("coins", coins_of(p.chain, b)));
                                x.push(("native", one(&b.native)));
                            }
                            Err(e) => x.push(("native", e.out())),
                        }
                        x.sort_by(|a, b| a.0.cmp(b.0));
                        Out::O(x)
                    })
                    .collect(),
            ),
        ));
        if let Some(x) = self.txs_out(false) {
            m.push(("txs", x));
        }
        if let Some(Ok(v)) = &self.txs {
            m.push(("txsMore", Out::B(txs_more(v))));
        }
        if let Some(h) = &self.open_tx {
            m.push(("openTx", self.tx(h).map(|t| tx_out(t.chain, t)).unwrap_or_else(|| Said::bad("E_APP_SCRIPT", crate::fill!(crate::house::i18n::Key::WlNoTx; h.to_string())).out())));
        }
        if let Some(x) = &self.said {
            m.push(("said", x.out()));
        }
        if let Some(x) = &self.fill_said {
            m.push(("fillSaid", x.out()));
        }
        if let Some((chain, token, got)) = &self.all {
            let mut v = vec![("chainId", Out::N(*chain)), ("token", s(token.as_deref().unwrap_or_default()))];
            match got {
                Ok(raw) => v.push(("amount", s(raw))),
                Err(e) => {
                    let (said, next) = crate::house::shown::wallet::all_refused(crate::lang::lang(), e);
                    v.extend([("name", s(&e.name)), ("next", s(&next)), ("said", s(&said))]);
                }
            }
            v.sort_by(|a, b| a.0.cmp(b.0));
            m.push(("all", Out::O(v)));
        }
        if let Some(c) = &self.copied {
            m.push(("copied", s(c)));
        }
        if !self.vaults.is_empty() {
            m.push(("vaults", Out::A(self.vaults.iter().map(|(c, v)| match v {
                Ok(v) => Out::O(vec![("chainId", Out::N(*c)), ("fund", s(&v.fund)), ("inFlight", in_flight_out(&v.in_flight)), ("own", Out::B(v.own)), ("rows", Out::N(v.rows.len() as u64))]),
                Err(e) => Out::O(vec![("chainId", Out::N(*c)), ("said", e.out())]),
            }).collect())));
            m.push(("vaultWorth", self.vault_sums().out()));
            m.push(("vaultInFlightWorth", self.in_flight_sums().out()));
        }
        match &self.vault {
            Some(Ok(v)) => {
                let rows = v
                    .rows
                    .iter()
                    .map(|(token, st)| match st {
                        Ok(x) => {
                            let mut r = vec![("allowance", s(&x.allowance.to_dec())), ("available", s(&x.available.to_dec())), ("balance", s(&x.balance.to_dec())), ("bound", Out::B(x.bound)), ("token", s(token))];
                            if let Some((_, w)) = v.worth.iter().find(|(t, _)| t.eq_ignore_ascii_case(token)) {
                                r.extend(worth_of(w));
                            }
                            Out::O(r)
                        }
                        Err(e) => Out::O(vec![("said", e.out()), ("token", s(token))]),
                    })
                    .collect();
                m.push(("vault", Out::O(vec![("company", s(&v.company)), ("fund", s(&v.fund)), ("inFlight", in_flight_out(&v.in_flight)), ("own", Out::B(v.own)), ("rows", Out::A(rows))])));
            }
            Some(Err(e)) => m.push(("vault", e.out())),
            None => {}
        }
        if let Some(v) = &self.vault_set {
            let calls = match &v.calls {
                Ok(Setup::Calls(c)) => Out::O(vec![("calls", Out::N(c.len() as u64))]),
                Ok(Setup::Proposals(p)) => Out::O(vec![("proposals", Out::N(p.len() as u64))]),
                Ok(Setup::Sent(t)) => Out::O(vec![("sent", Out::A(t.iter().map(|x| s(x)).collect()))]),
                Err(e) => e.out(),
            };
            m.push(("vaultSet", Out::O(vec![("amount", s(&v.amount)), ("chainId", Out::N(v.chain)), ("formed", calls), ("token", s(&v.token))])));
        }
        m.sort_by(|a, b| a.0.cmp(b.0));
        Out::O(m)
    }
}

pub fn fee_partial(t: &Tx) -> bool {
    match t.fee_whole {
        Some(w) => !w,
        None => !t.fee.is_empty() && eravon_wallet::tx::op_family_known(t.chain) == Some(true),
    }
}

pub fn tx_out(chain: u64, t: &Tx) -> Out {
    let s = |x: &str| Out::S(x.to_string());
    Out::O(vec![
        ("amount", s(&t.amount)),
        ("chainId", Out::N(t.chain)),
        ("amountText", if t.token.is_empty() { s(&text_of(&t.amount, Some(eravon_literals::constants::NATIVE_DECIMALS))) } else { listed_text(chain, &t.amount, &t.token) }),
        ("at", Out::N(t.at)),
        ("block", s(&t.block)),
        ("fee", s(&t.fee)),
        ("feePartial", Out::B(fee_partial(t))),
        ("feeText", s(&text_of(&t.fee, Some(eravon_literals::constants::NATIVE_DECIMALS)))),
        ("from", s(&t.from)),
        ("hash", s(&t.hash)),
        ("kind", s(&t.kind)),
        ("l1Fee", s(&t.l1_fee)),
        ("order", s(&t.order)),
        ("status", s(&t.status)),
        ("to", s(&t.to)),
        ("token", s(&t.token)),
    ])
}

pub fn kind_key(k: eravon_wallet::tx::Kind) -> crate::house::i18n::Key {
    use crate::house::i18n::Key;
    use eravon_wallet::tx::Kind;
    match k {
        Kind::Pay => Key::WlKindPay,
        Kind::Open => Key::WlKindOpen,
        Kind::Fee => Key::OrdersKvLf,
        Kind::Approve => Key::WlKindApprove,
        Kind::Dispute => Key::BoActDispute,
        Kind::Confirm => Key::BoActConfirm,
        Kind::Commit => Key::WlKindCommit,
        Kind::Advance => Key::BoActAdvance,
        Kind::Settle => Key::WlKindSettle,
        Kind::Expire => Key::BoActExpire,
        Kind::Sweep => Key::BoActSweep,
        Kind::Send => Key::WlSend,
        Kind::Cancel => Key::BoActCancel,
        Kind::Deposit => Key::WlKindDeposit,
        Kind::Wrap => Key::WlKindWrap,
        Kind::Unwrap => Key::WlKindUnwrap,
        Kind::Swap => Key::WlSwap,
        Kind::Revoke => Key::WlRevoke,
        Kind::Gasless => Key::WlKindGasless,
        Kind::Prove => Key::WlKindProve,
        Kind::Finalize => Key::WlKindFinalize,
        Kind::Withdraw => Key::WlKindWithdraw,
    }
}

pub fn kind_words(lang: crate::house::i18n::Lang, kind: &str) -> String {
    eravon_wallet::tx::Kind::of(kind).map(|k| crate::house::i18n::get(lang, kind_key(k)).0).unwrap_or_else(|| kind.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sums {
    pub total: eravon_terms::u256::U256,
    pub unpriced: usize,
    pub chains: Vec<(u64, Option<eravon_terms::u256::U256>, usize)>,
    pub top: Vec<u64>,
}

pub const TOP_CHAINS: usize = 3;

fn held(c: &eravon_wallet::balance::Coin) -> bool {
    c.have.as_ref().is_ok_and(|h| h != "0")
}

pub fn sums<'a>(parts: impl IntoIterator<Item = (u64, Option<&'a Balances>)>) -> Sums {
    sums_of(parts.into_iter().map(|(chain, b)| (chain, b.map(|b| b.coins.iter().filter(|c| held(c)).filter_map(|c| c.worth.as_ref()).collect()).unwrap_or_default())))
}

pub fn sums_of<'a>(parts: impl IntoIterator<Item = (u64, Vec<&'a eravon_wallet::worth::Worth>)>) -> Sums {
    let mut chains: Vec<(u64, Option<eravon_terms::u256::U256>, usize)> = Vec::new();
    let (mut total, mut unpriced) = (eravon_terms::u256::U256::ZERO, 0usize);
    for (chain, worths) in parts {
        let (sum, left) = eravon_wallet::worth::total(worths.iter().copied());
        let priced = worths.iter().any(|w| w.cents().is_some()).then_some(sum);
        total = total.overflowing_add(&sum).0;
        unpriced += left;
        chains.push((chain, priced, left));
    }
    chains.sort_by(|a, b| match (&a.1, &b.1) {
        (Some(x), Some(y)) => y.cmp_u(x),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    let top = chains.iter().filter(|c| c.1.is_some()).take(TOP_CHAINS).map(|c| c.0).collect();
    Sums { total, unpriced, chains, top }
}

impl Sums {
    pub fn out(&self) -> Out {
        let usd = |c: &eravon_terms::u256::U256| Out::S(eravon_wallet::worth::usd_text(c));
        Out::O(vec![
            ("byChain", Out::A(self.chains.iter().map(|(c, p, n)| Out::O(vec![("chainId", Out::N(*c)), ("unpriced", Out::N(*n as u64)), ("usd", p.as_ref().map_or(Out::Null, usd))])).collect())),
            ("top", Out::A(self.top.iter().map(|c| Out::N(*c)).collect())),
            ("unpriced", Out::N(self.unpriced as u64)),
            ("usd", usd(&self.total)),
        ])
    }
}

pub fn worth_rows(c: &eravon_wallet::balance::Coin) -> Vec<(&'static str, Out)> {
    c.worth.as_ref().map(worth_of).unwrap_or_default()
}

pub fn worth_of(w: &eravon_wallet::worth::Worth) -> Vec<(&'static str, Out)> {
    match (w.usd(), w.why()) {
        (Some(u), _) => vec![("usd", Out::S(u))],
        (None, Some(why)) => vec![("unpriced", Out::S(why.to_string()))],
        _ => Vec::new(),
    }
}

fn in_flight_out(v: &Option<Result<Vec<(String, eravon_terms::u256::U256)>, Said>>) -> Out {
    match v {
        None => Out::Null,
        Some(Ok(rows)) => Out::A(rows.iter().map(|(t, a)| Out::O(vec![("amount", Out::S(a.to_dec())), ("token", Out::S(t.clone()))])).collect()),
        Some(Err(e)) => e.out(),
    }
}

fn text_of(raw: &str, decimals: Option<u8>) -> String {
    match decimals {
        Some(d) if !raw.is_empty() && raw.bytes().all(|c| c.is_ascii_digit()) => eravon_vault::tokens::figure(raw, Some(d), eravon_vault::tokens::Form::Plain, &eravon_vault::tokens::ZH),
        _ => String::new(),
    }
}

fn listed_text(chain: u64, raw: &str, token: &str) -> Out {
    match eravon_vault::tokens::decimals_of(&crate::house::coin::rows(), chain, token, None) {
        Some(d) if !raw.is_empty() && raw.bytes().all(|c| c.is_ascii_digit()) => Out::S(eravon_vault::tokens::figure(raw, Some(d), eravon_vault::tokens::Form::Plain, &eravon_vault::tokens::ZH)),
        _ => Out::Null,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_wallet_record_has_its_words_in_both_languages() {
        for k in eravon_wallet::tx::Kind::ALL {
            for lang in [crate::house::i18n::Lang::Zh, crate::house::i18n::Lang::En] {
                let w = kind_words(lang, k.word());
                assert!(!w.is_empty() && !w.starts_with('?') && !w.starts_with('\u{27e6}') && w != k.word(), "{k:?} {lang:?}: {w}");
            }
        }
    }

    #[test]
    fn the_vault_counts_the_waiting_orders_it_stands_each_by_its_own_deposit() {
        let u = eravon_terms::u256::U256::from_u64;
        let w = |id: &str, token: &str, d: Result<u64, ()>| Waiting { id: id.into(), token: token.into(), deposit: d.map(u).map_err(|_| Said::bad("E_ACT_QUOTE", String::new())) };
        let mut v = Vault { waiting: vec![w("a", "0xaa", Ok(150)), w("b", "0xbb", Ok(1)), w("c", "0xaa", Ok(200)), w("d", "0xaa", Ok(150))], ..Vault::default() };
        assert_eq!(v.stands("0xAA", &u(500)), (3, 3));
        assert_eq!(v.stands("0xaa", &u(349)), (1, 3));
        assert_eq!(v.stands("0xcc", &u(500)), (0, 0), "这枚币上没有待开案的单:不报够押几单");
        v.waiting[2].deposit = Err(Said::bad("E_ACT_QUOTE", String::new()));
        assert_eq!(v.stands("0xaa", &u(500)), (1, 3), "定不出价的那一单把数停在它前面");
    }

    #[test]
    fn another_key_is_refused_and_sends_nothing() {
        let (shown, other, to) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000b2", "0x00000000000000000000000000000000000000c3");
        let amount = Amount::Of("1".to_string());
        let mut w = Wallet { me: shown.to_string(), sheet: true, ..Wallet::default() };
        assert_eq!(w.send_plan(other, None, &amount, to, None).map_err(|s| s.name), Err("E_APP_KEY_CHANGED".to_string()));
        let root = std::env::temp_dir().join("eravon-wallet-key-changed-never-made");
        let data = root.to_string_lossy().to_string();
        let flags = crate::house::exec::wallet::flags_of(&crate::house::act::Act::with(crate::house::action::Action::WlSend, &[("to", to), ("amount", "1")])).expect("flags");
        w.transfer(&eravon_vault::session::Session::locked(&data), &data, other, 1, &flags, false, false, &|| true);
        assert_eq!(w.said.as_ref().map(|s| s.name.as_str()), Some("E_APP_KEY_CHANGED"));
        assert!(w.sheet && w.balances.is_none() && w.txs.is_none());
        assert!(!root.exists());
    }

    #[test]
    fn a_seller_transfer_takes_the_address_twice_and_two_that_differ_send_nothing() {
        let (me, to) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000c3");
        let amount = Amount::Of("1".to_string());
        let mut w = Wallet { me: me.to_string(), sheet: true, ..Wallet::default() };
        assert_eq!(w.send_plan(me, None, &amount, to, Some("0x00000000000000000000000000000000000000c4")).map_err(|s| s.name), Err(E_WL_AGAIN.to_string()));
        assert_eq!(w.send_plan(me, None, &amount, to, Some("")).map_err(|s| s.name), Err(E_WL_AGAIN.to_string()));
        assert!(w.send_plan(me, None, &amount, to, Some(&to.to_ascii_uppercase().replace("0X", "0x"))).is_ok());
        assert!(w.send_plan(me, None, &amount, to, None).is_ok());
        let root = std::env::temp_dir().join("eravon-wallet-again-never-made");
        let data = root.to_string_lossy().to_string();
        let flags = crate::house::exec::wallet::flags_of(&crate::house::act::Act::with(crate::house::action::Action::WlSend, &[("to", to), ("to-again", "0x00000000000000000000000000000000000000c4"), ("amount", "1")])).expect("flags");
        w.transfer(&eravon_vault::session::Session::locked(&data), &data, me, 1, &flags, true, false, &|| true);
        assert_eq!(w.said.as_ref().map(|s| s.name.as_str()), Some(E_WL_AGAIN));
        assert!(w.sheet && w.balances.is_none() && !root.exists());
    }
}

#[cfg(test)]
mod order_token_tests {
    #[test]
    fn each_order_token_once() {
        let rows = ["0xDC64a140Aa3E981100a9becA4E685f962f0cF6C9", "", "0xdc64a140aa3e981100a9beca4e685f962f0cf6c9", "0x00000000000000000000000000000000000000a4"];
        assert_eq!(super::tokens_in(rows.into_iter()), vec!["0xdc64a140aa3e981100a9beca4e685f962f0cf6c9".to_string(), "0x00000000000000000000000000000000000000a4".to_string()]);
    }
}

impl Wallet {
    pub(crate) fn drop_data(&mut self) {
        *self = Wallet { me: std::mem::take(&mut self.me), open_tx: self.open_tx.take(), sheet: std::mem::take(&mut self.sheet), ..Wallet::default() };
    }
}

crate::house::merge::lands!(Wallet {
    whole: [me],
    data: [purses, balances, txs, filled, qr, fill_said, copied, all, vault, vaults, vault_set, orders_in, formers, bridge, quote, gl_quote, swap_all],
    page: [open_tx, sheet],
    keyed(|_: &Wallet| ()): [],
    nested: [],
    said: [said, sent_out],
});

#[cfg(test)]
mod order_coin_tests {
    #[test]
    fn a_chain_reads_only_its_own_orders_coins() {
        let pairs = vec![(1, "0xa".to_string()), (10, "0xb".to_string()), (1, "0xc".to_string())];
        assert_eq!(super::tokens_on(&pairs, 1), vec!["0xa".to_string(), "0xc".to_string()], "victim: a buyer told one chain cannot read another chain's coin");
        assert_eq!(super::tokens_on(&pairs, 10), vec!["0xb".to_string()]);
    }
}

#[cfg(test)]
mod allowance_tests {
    use eravon_terms::u256::U256;

    #[test]
    fn an_allowance_that_landed_shows_on_the_vault_row_without_another_refresh() {
        let token = "0x00000000000000000000000000000000000000c1";
        let st = eravon_goods::fund::State { fund: String::new(), bound: true, balance: U256::from_u64(7), allowance: U256::ZERO, available: U256::ZERO, agreement: "agreed" };
        let v = super::Vault { chain: 1, rows: vec![(token.to_string(), Ok(st))], ..Default::default() };
        let mut w = super::Wallet { vaults: vec![(1, Ok(v.clone()))], vault: Some(Ok(v)), ..Default::default() };
        w.allowance_landed(1, &token.to_ascii_uppercase().replace("0X", "0x"), &U256::from_u64(5));
        let row = |v: &super::Vault| v.rows[0].1.as_ref().map(|x| (x.allowance, x.available)).ok();
        assert_eq!(w.vault.as_ref().and_then(|v| v.as_ref().ok()).and_then(row), Some((U256::from_u64(5), U256::from_u64(5))), "victim: a seller who set the allowance and still reads 0");
        assert_eq!(w.vaults[0].1.as_ref().ok().and_then(row), Some((U256::from_u64(5), U256::from_u64(5))));
        w.allowance_landed(1, token, &U256::from_u64(9));
        assert_eq!(w.vault.as_ref().and_then(|v| v.as_ref().ok()).and_then(row), Some((U256::from_u64(9), U256::from_u64(7))), "available is the smaller of balance and allowance");
    }
}

pub const TXS_SHOWN: usize = 20;

pub fn txs_top(v: &[eravon_wallet::tx::Tx]) -> &[eravon_wallet::tx::Tx] {
    &v[..v.len().min(TXS_SHOWN)]
}

pub fn txs_more(v: &[eravon_wallet::tx::Tx]) -> bool {
    v.len() > TXS_SHOWN
}

impl Wallet {
    pub fn txs_out(&self, whole: bool) -> Option<Out> {
        match &self.txs {
            Some(Ok(v)) => Some(Out::A((if whole { &v[..] } else { txs_top(v) }).iter().map(|t| tx_out(t.chain, t)).collect())),
            Some(Err(e)) => Some(e.out()),
            None => None,
        }
    }
}

pub fn txs_found<'a>(lang: crate::house::i18n::Lang, v: &'a [eravon_wallet::tx::Tx], f: &crate::house::home::Find) -> Result<Vec<&'a eravon_wallet::tx::Tx>, Said> {
    let (from, to) = crate::house::home::bounds(f)?;
    let q = f.q.trim().to_lowercase();
    let hit = |x: &eravon_wallet::tx::Tx| {
        let order = if x.order.is_empty() { String::new() } else { eravon_literals::constants::order_number(x.chain, &x.order) };
        q.is_empty() || [x.hash.clone(), order, kind_words(lang, &x.kind)].iter().any(|w| w.to_lowercase().contains(&q))
    };
    Ok(v.iter().filter(|x| hit(x) && eravon_orders::when::within(x.at, from.as_deref(), to.as_deref())).collect())
}

#[cfg(test)]
mod txs_tests {
    use super::*;

    fn tx(at: u64, hash: &str) -> eravon_wallet::tx::Tx {
        let e = String::new;
        eravon_wallet::tx::Tx { id: e(), hash: hash.to_string(), from: e(), to: e(), kind: e(), order: e(), token: e(), amount: e(), block: e(), status: "1".into(), gas_used: e(), gas_price: e(), fee: e(), at, chain: 1, tx_index: None, l1_fee: e(), fee_whole: None, service_fee: e(), bought: e() }
    }

    #[test]
    fn the_wallet_lists_the_latest_twenty_and_the_rest_are_found_by_word_and_by_day() {
        let v: Vec<eravon_wallet::tx::Tx> = (0..25).map(|i| tx(1_700_000_000 + i * 86_400, &format!("0x{i:02x}"))).collect();
        assert_eq!(txs_top(&v).len(), 20, "victim: a wallet page that grows without end");
        assert!(txs_more(&v));
        assert!(!txs_more(&v[..20]), "twenty or fewer show no more row");
        let lang = crate::house::i18n::Lang::Zh;
        let all = crate::house::home::Find::default();
        assert_eq!(txs_found(lang, &v, &all).map(|x| x.len()), Ok(25), "the sheet reaches every record, past the twenty");
        let one = crate::house::home::Find { q: "0x18".into(), ..Default::default() };
        assert_eq!(txs_found(lang, &v, &one).map(|x| x.iter().map(|t| t.hash.clone()).collect::<Vec<_>>()), Ok(vec!["0x18".to_string()]));
        let week = crate::house::home::Find::week(1_700_000_000 + 24 * 86_400);
        assert_eq!(txs_found(lang, &v, &week).map(|x| x.len()), Ok(7), "the default range is the last week");
    }

    #[test]
    fn the_page_holds_twenty_and_the_tx_verb_answers_every_record() {
        let v: Vec<eravon_wallet::tx::Tx> = (0..24).map(|i| tx(1_700_000_000 + i, &format!("0x{i:02x}"))).collect();
        let w = Wallet { txs: Some(Ok(v)), ..Default::default() };
        let len = |o: Option<Out>| match o {
            Some(Out::A(a)) => a.len(),
            _ => 0,
        };
        assert_eq!(len(w.txs_out(false)), 20, "the page cell stops at twenty");
        assert_eq!(len(w.txs_out(true)), 24, "victim: an agent reading wallet-tx that never learns of the four older records");
        let row = w.rows();
        assert!(matches!(&row, Out::O(m) if m.iter().any(|(k, v)| *k == "txsMore" && matches!(v, Out::B(true)))), "the page says there is more");
        assert!(Wallet::default().txs_out(true).is_none(), "nothing read yet answers nothing");
    }
}
