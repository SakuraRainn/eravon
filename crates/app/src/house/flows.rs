use crate::house::action::Action as Step;
use crate::house::i18n::{filln_in, get, Key, Lang};
use crate::house::seller::Said;
use eravon_literals::constants as k7;
use eravon_literals::json::Out;
use eravon_wallet::flows as wf;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flows {
    pub me: String,
    pub rows: Option<Result<Vec<wf::Row>, Said>>,
    pub scanned: Option<Result<Vec<wf::Scanned>, Said>>,
    pub codes: Vec<(u64, String, bool)>,
    pub unheld: Vec<String>,
    pub found: Option<(u64, String, Result<String, Said>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    AddTo(u64),
    NoBridge(u64),
    InFlight,
    NoLane,
    Usdt0,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bridge {
    pub from: u64,
    pub to: u64,
    pub coin: Option<String>,
    pub why: Option<Why>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Network,
    Wallet,
}

pub fn page_of(kind: &str) -> Page {
    if wf::on_network_page(kind) { Page::Network } else { Page::Wallet }
}

impl Flows {
    pub fn live(&self) -> &[wf::Row] {
        match &self.rows {
            Some(Ok(r)) => r,
            _ => &[],
        }
    }

    pub fn mine(&self, me: &str) -> &[wf::Row] {
        if self.me.eq_ignore_ascii_case(me) { self.live() } else { &[] }
    }

    pub fn on(&self, me: &str, chain: u64) -> Vec<&wf::Row> {
        self.mine(me).iter().filter(|r| r.flow.from == chain && page_of(&r.flow.kind) == Page::Network).collect()
    }

    pub fn wallet(&self, me: &str) -> Vec<&wf::Row> {
        self.mine(me).iter().filter(|r| page_of(&r.flow.kind) == Page::Wallet).collect()
    }

    pub fn rows(&self) -> Out {
        let said = |s: &Said| Out::O(vec![("detail", Out::S(s.detail.clone())), ("name", Out::S(s.name.clone()))]);
        let mut m = vec![("me", Out::S(self.me.clone()))];
        m.push((
            "flows",
            match &self.rows {
                None => Out::Null,
                Some(Ok(r)) => Out::A(r.iter().map(wf::Row::out).collect()),
                Some(Err(s)) => said(s),
            },
        ));
        m.push((
            "scanned",
            match &self.scanned {
                None => Out::Null,
                Some(Ok(s)) => Out::A(s.iter().map(wf::Scanned::out).collect()),
                Some(Err(s)) => said(s),
            },
        ));
        Out::O(m)
    }
}

pub fn spender_of(coin: Option<&str>, from: u64, to: u64) -> Option<&'static str> {
    eravon_wallet::cross::route_of(coin, from, to).ok().map(|r| r.spender)
}

pub fn lane_why(home: &[u64], flows: Option<&Flows>, coin: Option<&str>, from: u64, to: u64) -> Option<Why> {
    if eravon_wallet::withdraw::goes_back(coin, from, to) {
        return withdraw_why(home, coin, from, to);
    }
    let Some(l) = k7::lane(coin, from, to) else { return Some(Why::NoLane) };
    if l.way == k7::Way::Withdraw {
        return withdraw_why(home, coin, from, to);
    }
    if !home.contains(&to) {
        return Some(Why::AddTo(to));
    }
    let spender = spender_of(coin, from, to)?;
    if flows.is_some_and(|f| f.codes.iter().any(|(c, at, has)| *c == from && at.eq_ignore_ascii_case(spender) && !has)) {
        return Some(Why::NoBridge(from));
    }
    let live: Vec<eravon_store::settings::Flow> = flows.map(|f| f.live().iter().map(|r| r.flow.clone()).collect()).unwrap_or_default();
    let busy = match coin {
        None => wf::in_flight_between(&live, from, to, k7::FLOW_ETH_DEPOSIT),
        Some(c) => live.iter().any(|f| wf::segment_open(f, from, c, spender)),
    };
    busy.then_some(Why::InFlight)
}


fn withdraw_why(home: &[u64], coin: Option<&str>, from: u64, to: u64) -> Option<Why> {
    let lane = eravon_literals::ethbridge::withdraw_lane(from, to)?;
    match coin {
        Some(c) if from == eravon_literals::ethbridge::OP_WITHDRAW.from && c.eq_ignore_ascii_case(k7::OP_USDT0) => return Some(Why::Usdt0),
        Some(c) if !lane.takes(c) => return Some(Why::NoLane),
        _ => {}
    }
    (!home.contains(&to)).then_some(Why::AddTo(to))
}

pub fn bridge_from(home: &[u64], flows: Option<&Flows>, coin: Option<&str>, from: u64, to: u64) -> Bridge {
    Bridge { from, to, coin: coin.map(str::to_ascii_lowercase), why: lane_why(home, flows, coin, from, to) }
}

pub fn eth_targets(home: &[u64], from: u64) -> Vec<u64> {
    let mut v = crate::ethbridge::targets(home, from);
    v.extend(eravon_literals::ethbridge::withdraw_targets(from).into_iter().filter(|t| home.contains(t)));
    v
}

pub fn to_word(home: &[u64], from: u64) -> Key {
    if !eravon_literals::ethbridge::withdraw_targets(from).is_empty() {
        Key::WdToMain
    } else if crate::ethbridge::to_op_only(home, from) {
        Key::FlowToOp
    } else {
        Key::FlowToL2
    }
}

pub fn sheet_key(home: &[u64], from: u64) -> Key {
    if to_word(home, from) == Key::WdToMain { Key::WdKey } else { Key::FlowDepositKey }
}

pub fn sheet_foot(home: &[u64], from: u64) -> Option<Key> {
    (to_word(home, from) == Key::WdToMain).then_some(Key::WdFoot)
}

pub fn sheet_title(home: &[u64], from: u64) -> Key {
    match to_word(home, from) {
        Key::WdToMain => Key::WdSheetTitle,
        Key::FlowToOp => Key::FlowSheetTitle,
        _ => Key::FlowSheetTitleL2,
    }
}

pub fn eth_to(home: &[u64], from: u64) -> Option<u64> {
    crate::ethbridge::to_of(home, from)
}

pub fn home_of(sh: &crate::shell::Shell) -> Vec<u64> {
    sh.settings.chains.iter().map(|c| c.chain_id).collect()
}

pub fn eth_pick(home: &[u64], flows: Option<&Flows>, from: u64, fixed: bool) -> Option<Bridge> {
    if let Some(b) = eth_targets(home, from).into_iter().map(|to| bridge_from(home, flows, None, from, to)).find(|b| b.why.is_none()) {
        return Some(b);
    }
    let to = eth_to(home, from)?;
    if fixed && !home.contains(&to) {
        return None;
    }
    Some(bridge_from(home, flows, None, from, to))
}

pub fn eth_default(sh: &crate::shell::Shell, home: &[u64], from: u64) -> Option<Bridge> {
    eth_pick(home, sh.desk.sh.flows.as_ref(), from, sh.settings.test_mode())
}

pub fn bridge_at(sh: &crate::shell::Shell, from: u64) -> Option<Bridge> {
    let home = home_of(sh);
    if !home.contains(&from) {
        return None;
    }
    eth_default(sh, &home, from)
}

pub fn why_words_in(lang: Lang, w: &Why, coin: Option<&str>) -> String {
    match w {
        Why::AddTo(c) => filln_in(lang, Key::FlowAddTo, &[&crate::house::coin::chain_name_in(lang, *c, None)]),
        Why::NoBridge(_) => get(lang, Key::FlowNoBridge).0,
        Why::InFlight if coin.is_some() => get(lang, Key::XInFlight).0,
        Why::InFlight => get(lang, Key::FlowInFlight).0,
        Why::NoLane => get(lang, Key::XNoLane).0,
        Why::Usdt0 => get(lang, Key::ErrEFLOWUSDT0).0,
    }
}

pub fn why_words(w: &Why) -> String {
    why_words_in(crate::lang::lang(), w, None)
}

pub fn why_word(w: &Why) -> &'static str {
    match w {
        Why::AddTo(_) => "add-to",
        Why::NoBridge(_) => "no-bridge",
        Why::InFlight => "in-flight",
        Why::NoLane => "no-lane",
        Why::Usdt0 => "usdt0",
    }
}

pub fn refusal_of(w: &Why) -> &'static str {
    match w {
        Why::AddTo(_) | Why::NoBridge(_) => eravon_wallet::send::E_FLOW_NO_BRIDGE,
        Why::InFlight => eravon_wallet::send::E_FLOW_IN_FLIGHT,
        Why::NoLane => eravon_wallet::cross::E_FLOW_NO_LANE,
        Why::Usdt0 => eravon_wallet::withdraw::E_FLOW_USDT0,
    }
}

pub fn bridge_out(b: &Bridge) -> Out {
    Out::O(vec![
        ("from", Out::N(b.from)),
        ("ok", Out::B(b.why.is_none())),
        ("to", Out::N(b.to)),
        ("why", b.why.as_ref().map_or(Out::Null, |w| Out::S(why_word(w).to_string()))),
        ("whySay", b.why.as_ref().map_or(Out::Null, |w| Out::S(why_words_in(crate::lang::lang(), w, b.coin.as_deref())))),
    ])
}

pub fn cross_key_why(sh: &crate::shell::Shell, lang: Lang) -> Option<String> {
    let home = home_of(sh);
    let any = home.iter().any(|from| home.iter().any(|to| k7::lane_coins(*from).into_iter().any(|c| k7::lane(Some(c), *from, *to).is_some())));
    if any {
        return None;
    }
    Some(get(lang, if sh.settings.test_mode() { Key::XTestMode } else { Key::XOneChain }).0)
}

pub fn sheet_rows(lang: Lang, from: u64, to: u64, wait: Option<u64>) -> Vec<(String, String)> {
    crate::ethbridge::sheet(from, to).into_iter().map(|r| sheet_row(lang, r, wait)).collect()
}

pub struct WithdrawSheet {
    pub rows: Vec<(String, String)>,
    pub key: Key,
    pub foot: Key,
}

pub fn withdraw_sheet(lang: Lang, from: u64, to: u64, dry: Option<&crate::house::wallet::BridgeDry>) -> Option<WithdrawSheet> {
    use crate::ethbridge::SheetRow;
    eravon_literals::ethbridge::withdraw_lane(from, to)?;
    let wait = dry.and_then(|d| d.wait);
    let rows = crate::ethbridge::sheet(from, to).into_iter().filter(|r| !matches!(r, SheetRow::From(_) | SheetRow::To(_))).map(|r| sheet_row(lang, r, wait)).chain(l1_row(lang, to, dry)).collect();
    Some(WithdrawSheet { rows, key: Key::WdKey, foot: Key::WdFoot })
}

fn sheet_row(lang: Lang, r: crate::ethbridge::SheetRow, wait: Option<u64>) -> (String, String) {
    use crate::ethbridge::SheetRow;
    let t = |k: Key| get(lang, k).0;
    let name = |c: u64| crate::house::coin::chain_name_in(lang, c, None);
    match r {
        SheetRow::From(c) => (t(Key::FlowFrom), name(c)),
        SheetRow::To(c) => (t(Key::FlowTo), name(c)),
        SheetRow::Route(c) => (t(Key::FlowRoute), filln_in(lang, Key::FlowRouteOf, &[&eravon_literals::constants::order_prefix(c)])),
        SheetRow::Arrive { arb } => (t(Key::FlowArrive), t(if arb { Key::FlowArriveArb } else { Key::FlowArriveOp })),
        SheetRow::Txs(c) => (t(Key::FlowTxs), filln_in(lang, Key::FlowTxsOne, &[&name(c)])),
        SheetRow::Wait => (t(Key::FlowArrive), wait.map_or_else(|| t(Key::WdProvenWhy), |s| filln_in(lang, Key::WdArriveDays, &[&s.div_ceil(86_400).to_string()]))),
        SheetRow::TwoMore { from, to } => (t(Key::FlowTxs), filln_in(lang, Key::WdTxs, &[&name(from), &name(to)])),
    }
}

pub fn sheet_out(sh: &crate::shell::Shell, lang: Lang, from: u64) -> Out {
    let Some(form) = sh.desk.bridge_form.as_ref().filter(|f| f.from == from && f.entry == crate::house::desk::Entry::Network) else { return Out::Null };
    let Some(b) = bridge_at(sh, from).map(|b| bridge_from(&home_of(sh), sh.desk.sh.flows.as_ref(), None, b.from, form.to)) else { return Out::Null };
    let home = home_of(sh);
    let targets: Vec<Out> = eth_targets(&home, from)
        .into_iter()
        .map(|c| {
            let name = crate::house::coin::chain_name_in(lang, c, sh.settings.chain(c).and_then(|x| x.name.as_deref()));
            Out::O(vec![("chainId", Out::N(c)), ("name", Out::S(name)), ("on", Out::B(c == form.to)), ("sub", Out::S(target_sub(sh, lang, c)))])
        })
        .collect();
    let busy = sh.key_busy(crate::task::Kind::Wallet, Step::FlowDeposit);
    let w = sh.desk.sh.wallet.as_ref();
    let dry = w.and_then(|w| w.bridge.as_ref()).filter(|(k, _, _)| *k == form.key()).map(|(_, _, d)| d);
    let mut rows: Vec<Out> = sheet_rows(lang, b.from, b.to, dry.and_then(|d| d.as_ref().ok()).and_then(|d| d.wait)).into_iter().chain(l1_row(lang, b.to, dry.and_then(|d| d.as_ref().ok()))).map(|(k, v)| Out::A(vec![Out::S(k), Out::S(v)])).collect();
    let mut m = vec![("amount", Out::S(form.amount.clone())), ("busy", Out::B(busy)), ("foot", sheet_foot(&home, from).map_or(Out::Null, |k| Out::S(get(lang, k).0))), ("from", Out::N(b.from)), ("key", Out::S(get(lang, sheet_key(&home, from)).0)), ("targets", Out::A(targets)), ("title", Out::S(get(lang, sheet_title(&home, from)).0)), ("to", Out::N(b.to))];
    match dry {
        Some(Ok(d)) => {
            if !d.fee.is_empty() {
                rows.push(Out::A(vec![Out::S(get(lang, Key::WlFee).0), Out::S(crate::house::coin::native_shown(from, lang, &d.fee))]));
            }
            if !d.available.is_empty() {
                m.push(("all", Out::S(eravon_literals::units::units_text(&d.available, k7::NATIVE_DECIMALS, false))));
            }
            if !d.balance.is_empty() {
                m.push(("have", Out::S(format!("{} {}", get(lang, Key::WlHave).0, crate::house::coin::native_shown(from, lang, &d.balance)))));
            }
        }
        Some(Err(e)) => m.push(("dryBad", Out::S(crate::house::refusal::line(lang, &e.name, &e.detail)))),
        None => {}
    }
    if let Some(s) = w.and_then(|w| w.said.as_ref()) {
        m.push(("said", Out::O(vec![("bad", Out::B(s.tone != crate::house::seller::Tone::Ok)), ("head", Out::S(crate::house::refusal::line(lang, &s.name, &s.detail)))])));
    }
    let refused = dry.and_then(|d| d.as_ref().err()).map(|e| e.name.as_str()).into_iter().chain(w.and_then(|w| w.said.as_ref()).map(|s| s.name.as_str()));
    m.push(("ethWay", l1_way(sh, lang, b.to, refused).map_or(Out::Null, |v| eth_way_out(v.chain, &v))));
    m.push(("rows", Out::A(rows)));
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

pub fn l1_way<'a>(sh: &crate::shell::Shell, lang: Lang, to: u64, mut refused: impl Iterator<Item = &'a str>) -> Option<EthWayView> {
    refused.any(|n| n == eravon_wallet::withdraw::E_FLOW_L1_SHORT).then(|| eth_way_view(sh, lang, to)).flatten()
}

pub fn l1_row(lang: Lang, to: u64, dry: Option<&crate::house::wallet::BridgeDry>) -> Option<(String, String)> {
    let d = dry?;
    let (have, need) = (d.l1_have.as_ref()?, d.l1_need.as_ref()?);
    let coin = |v: &str| crate::house::coin::native_shown(to, lang, v);
    Some((filln_in(lang, Key::WdL1, &[&crate::house::coin::chain_name_in(lang, to, None)]), filln_in(lang, Key::WdL1Value, &[&coin(have), &coin(need)])))
}

pub fn target_sub(sh: &crate::shell::Shell, lang: Lang, chain: u64) -> String {
    let n = filln_in(lang, Key::ChainNumbered, &[&chain.to_string()]);
    if eravon_vault::chains::is_wallet(&sh.settings, chain) { format!("{n} \u{b7} {}", get(lang, Key::ChainTagWallet).0) } else { n }
}

pub fn decimals_of(f: &eravon_store::settings::Flow) -> Option<u64> {
    if wf::coin_of(f).is_none() {
        return Some(u64::from(k7::NATIVE_DECIMALS));
    }
    f.kept(wf::KEEP_DECIMALS).and_then(|d| d.parse::<u64>().ok())
}

pub fn amount_of(lang: Lang, f: &eravon_store::settings::Flow) -> String {
    match wf::coin_of(f) {
        None => crate::house::coin::native_shown(f.from, lang, &f.amount),
        Some(t) => crate::house::coin::pair(f.from, lang, &f.amount, decimals_of(f), t).0,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyView {
    pub act: &'static str,
    pub word: String,
    pub step: Step,
    pub args: Vec<(&'static str, String)>,
    pub primary: bool,
    pub why: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowView {
    pub id: String,
    pub chain: u64,
    pub token: String,
    pub head: String,
    pub sub: String,
    pub mark: &'static str,
    pub keys: Vec<KeyView>,
    pub claim: Option<(bool, Option<&'static str>, String)>,
    pub why_line: Option<String>,
}

fn why_line(keys: &[KeyView], told: &[String]) -> Option<String> {
    keys.iter().filter_map(|k| k.why.clone()).find(|w| !w.is_empty() && !told.contains(w))
}

fn coin_name(lang: Lang, f: &eravon_store::settings::Flow) -> String {
    match wf::coin_of(f) {
        None => crate::house::coin::native_name(f.from, lang),
        Some(t) => crate::house::coin::name(f.from, lang, t),
    }
}

fn head_of(lang: Lang, r: &wf::Row) -> String {
    head_for(lang, &r.flow)
}

pub fn watch_of(lang: Lang, f: &eravon_store::settings::Flow, who: Option<&str>) -> Vec<crate::house::lookout::FlowWatch> {
    let head = head_for(lang, f);
    let title = match who {
        Some(w) => format!("{w} \u{b7} {head}"),
        None => head,
    };
    wf::rings(f)
        .into_iter()
        .map(|r| crate::house::lookout::FlowWatch { id: eravon_home::notes::claim_key(&f.id, r.step), at: r.at, title: title.clone(), rung: false, say: (r.soon != Key::NoteClaimSoon).then(|| get(lang, r.soon).0) })
        .collect()
}

pub fn claims_of(lang: Lang, flows: &[eravon_store::settings::Flow], now: u64) -> Vec<eravon_home::notes::Note> {
    let due = flows
        .iter()
        .flat_map(|f| wf::rings(f).into_iter().filter(move |r| r.firm && r.at <= now).map(move |r| eravon_home::notes::Due { flow: f.id.clone(), step: r.step.to_string(), say: filln_in(lang, r.say, &[&head_for(lang, f)]) }))
        .collect();
    eravon_home::notes::claims(due)
}

pub struct OtherDue {
    pub id: String,
    pub name: String,
    pub due: u64,
    pub watch: Vec<crate::house::lookout::FlowWatch>,
}

pub fn others_due_of(theirs: &[eravon_store::settings::Flow], at: u64) -> u64 {
    theirs.iter().flat_map(wf::rings).filter(|r| r.at <= at).count() as u64
}

pub fn others_due(s: &eravon_vault::session::Session, data: &str, me: &str, seat: eravon_store::vault::Seat, at: u64, lang: Lang) -> Vec<OtherDue> {
    let Ok(v) = s.vault() else { return Vec::new() };
    v.identities
        .iter()
        .filter(|i| i.seat == seat && !i.address.eq_ignore_ascii_case(me))
        .map(|i| {
            let name = if i.label.is_empty() { eravon_orders::table::short(&i.address) } else { i.label.clone() };
            let theirs = eravon_wallet::flows::read(data, &i.address).unwrap_or_default();
            let due = others_due_of(&theirs, at);
            let watch = theirs.iter().flat_map(|f| watch_of(lang, f, Some(&name))).collect();
            OtherDue { id: i.id.clone(), name, due, watch }
        })
        .collect()
}

pub fn half_on(sh: &crate::shell::Shell, lang: Lang, chain: u64, coin: Option<&str>, swap: bool) -> Option<String> {
    let me = sh.desk.addr.clone();
    let flows = sh.desk.sh.flows.as_ref()?;
    let paid = coin.unwrap_or(k7::FLOW_COIN_NATIVE);
    flows.wallet(&me).into_iter().find(|r| r.state == wf::State::Approved && r.flow.from == chain && (k7::FlowKind::of(&r.flow.kind) == Some(k7::FlowKind::Swap)) == swap && r.flow.coin.eq_ignore_ascii_case(paid)).map(|r| get(lang, wf::half_key(&r.flow.kind)).0)
}

pub fn head_for(lang: Lang, f: &eravon_store::settings::Flow) -> String {
    let to = crate::house::coin::chain_name_in(lang, f.to, None);
    let amount = amount_of(lang, f);
    match k7::FlowKind::of(&f.kind) {
        Some(k7::FlowKind::Cctp) => filln_in(lang, Key::FlowCrossHead, &[&coin_name(lang, f), &to, &amount]),
        Some(k7::FlowKind::TokenDeposit) => filln_in(lang, Key::FlowTokenHead, &[&coin_name(lang, f), &to, &amount]),
        Some(k7::FlowKind::EthDeposit | k7::FlowKind::Swap) => filln_in(lang, Key::FlowDepositHead, &[&amount, &to]),
        Some(k7::FlowKind::Gasless) => filln_in(lang, Key::GlHead, &[&amount]),
        Some(k7::FlowKind::EthWithdraw | k7::FlowKind::TokenWithdraw) => filln_in(lang, Key::FlowCrossHead, &[&coin_name(lang, f), &to, &amount]),
        None => filln_in(lang, Key::FlowUnknownHead, &[&amount]),
    }
}

fn claim_gas(sh: &crate::shell::Shell, chain: u64) -> Option<bool> {
    let w = sh.desk.sh.wallet.as_ref()?;
    let native = w.purse(chain)?.balances.as_ref().ok()?.native.as_ref().ok()?;
    Some(eravon_terms::u256::U256::from_dec(native).is_some_and(|n| !n.is_zero()))
}

pub fn row_view(sh: &crate::shell::Shell, lang: Lang, r: &wf::Row) -> RowView {
    use wf::State as S;
    let f = &r.flow;
    match k7::FlowKind::of(&f.kind) {
        Some(k7::FlowKind::Swap) => return swap_view(sh, lang, r),
        Some(k7::FlowKind::Gasless) => return gasless_view(sh, lang, r),
        Some(k7::FlowKind::EthWithdraw | k7::FlowKind::TokenWithdraw) => return withdraw_view(sh, lang, r),
        Some(k7::FlowKind::EthDeposit | k7::FlowKind::TokenDeposit | k7::FlowKind::Cctp) | None => {}
    }
    let t = |k: Key| get(lang, k).0;
    let to = crate::house::coin::chain_name_in(lang, f.to, None);
    let amount = amount_of(lang, f);
    let busy = sh.act_in_flight(crate::task::Kind::Wallet, Step::FlowNext) || sh.act_in_flight(crate::task::Kind::Wallet, Step::WlRevoke);
    let unheld = sh.desk.sh.flows.as_ref().is_some_and(|x| x.unheld.iter().any(|k| k.eq_ignore_ascii_case(&f.key)));
    let gate = |chain: u64| -> Option<String> {
        if unheld {
            return Some(filln_in(lang, Key::FlowNotHeld, &[&crate::house::shown::figure::short(&f.key)]));
        }
        if let Some(w) = sh.send_why(chain) {
            return Some(w);
        }
        busy.then(String::new)
    };
    let next = |word: Key, primary: bool, why: Option<String>| KeyView { act: "next", word: t(word), step: Step::FlowNext, args: vec![("flow", f.id.clone()), ("send", "true".into())], primary, why };
    let revoke = || KeyView { act: "revoke", word: t(Key::WlRevoke), step: Step::WlRevoke, args: vec![("flow", f.id.clone()), ("chain", f.from.to_string()), ("send", "true".into())], primary: false, why: gate(f.from) };
    let explorer = || KeyView { act: "explorer", word: t(Key::OrdersExplorer), step: Step::UrlOpen, args: vec![("k", crate::house::opens::FLOW_EXPLORER.into()), ("a", f.id.clone())], primary: false, why: None };
    let mut keys: Vec<KeyView> = Vec::new();
    let mut claim: Option<(bool, Option<&'static str>, String)> = None;
    let mut told: Vec<String> = Vec::new();
    let mut claim_key = |why: Option<(&'static str, String)>, keys: &mut Vec<KeyView>, said: bool, told: &mut Vec<String>| {
        let shown = why.as_ref().map(|(_, s)| s.clone());
        if said {
            told.extend(shown.clone());
        }
        claim = Some((why.is_none(), why.as_ref().map(|(n, _)| *n), shown.clone().unwrap_or_default()));
        keys.push(next(Key::FlowClaim, true, shown));
    };
    let (mut sub, mark) = match (&r.state, &r.unread) {
        (S::AttestDown, _) => {
            keys.push(KeyView { act: "retry", word: t(Key::FlowRetry), step: Step::FlowList, args: Vec::new(), primary: false, why: busy.then(String::new) });
            (t(Key::FlowAttestDown), "warn")
        }
        (_, Some((n, d))) => (crate::house::refusal::line(lang, n, d), "warn"),
        (S::Signing, _) => (t(Key::FlowSigning), "busy"),
        (S::Sent, _) => (t(Key::OrdersSentAny), "busy"),
        (S::Arriving, _) if f.kind == k7::FLOW_TOKEN_DEPOSIT => (filln_in(lang, Key::FlowTokenArriving, &[&to]), "busy"),
        (S::Arriving, _) => (t(if crate::ethbridge::arb(f.from, f.to) { Key::FlowSentArb } else { Key::FlowSentOp }), "busy"),
        (S::Late, _) => {
            if r.explorer.is_some() {
                keys.push(explorer());
            }
            (t(Key::FlowLate), "busy")
        }
        (S::Unfinished, _) => {
            if r.explorer.is_some() {
                keys.push(explorer());
            }
            (filln_in(lang, Key::FlowUnfinished, &[&to]), "warn")
        }
        (S::Failed, _) => (filln_in(lang, Key::FlowFailed, &[&to]), "warn"),
        (S::Lost, _) => {
            keys.extend(lost_keys(lang, r, gate(f.from)));
            (lost_sub(lang, r), "warn")
        }
        (S::Approved, _) => {
            keys.push(revoke());
            let (word, key) = if f.kind == k7::FLOW_CCTP { (Key::FlowApprovedCross, Key::FlowGoOnCross) } else { (Key::FlowApprovedDep, Key::FlowGoOnDep) };
            if r.resume {
                keys.push(next(key, true, gate(f.from)));
            }
            (filln_in(lang, word, &[&amount]), "warn")
        }
        (S::AwaitProof, _) => {
            claim_key(Some((eravon_wallet::cross::E_FLOW_NOT_YET, t(Key::FlowAwaitWhy))), &mut keys, true, &mut told);
            (t(Key::FlowAwait), "busy")
        }
        (S::ProofLate, _) => {
            claim_key(Some((eravon_wallet::cross::E_FLOW_NOT_YET, t(Key::FlowProofLateWhy))), &mut keys, true, &mut told);
            (t(Key::FlowProofLate), "busy")
        }
        (S::ClaimSent, _) => {
            claim_key(Some((eravon_wallet::cross::E_FLOW_NOT_YET, t(Key::FlowClaimingWhy))), &mut keys, true, &mut told);
            (t(Key::FlowClaiming), "busy")
        }
        (S::Unknown | S::Unsubmitted | S::Open | S::Unconfirmed | S::Filled | S::Expired | S::CancelAsked | S::AwaitGame | S::Provable | S::Proven | S::Reprove | S::Finalizable, _) => (t(Key::OrdersSentAny), "busy"),
        (S::Claimable | S::ClaimFailed, _) => {
            if claim_gas(sh, f.to) == Some(false) {
                keys.push(KeyView { act: "to-net", word: t(Key::FlowToNet), step: Step::Page, args: vec![("to", crate::house::seam::PAGE_SETTINGS.into())], primary: false, why: None });
                claim_key(Some((eravon_cli::fault::GATE_FEE, filln_in(lang, Key::FlowNoGasWhy, &[&to]))), &mut keys, true, &mut told);
                (filln_in(lang, Key::FlowNoGas, &[&to]), "warn")
            } else {
                let why = gate(f.to).map(|w| ("E_APP_WRITE", w));
                claim_key(why, &mut keys, false, &mut told);
                if r.state == S::ClaimFailed { (t(Key::FlowClaimBad), "warn") } else { (filln_in(lang, Key::FlowReady, &[&to]), "ok") }
            }
        }
    };
    if !f.key.is_empty() && !f.key.eq_ignore_ascii_case(&sh.desk.addr) && f.kind == k7::FLOW_CCTP {
        sub = filln_in(lang, Key::FlowOldKey, &[&sub, &crate::house::shown::figure::short(&f.key)]);
    }
    let why_line = why_line(&keys, &told);
    RowView { id: f.id.clone(), chain: f.from, token: wf::coin_of(f).unwrap_or_default().to_string(), head: head_of(lang, r), sub, mark, keys, claim, why_line }
}

fn gasless_view(sh: &crate::shell::Shell, lang: Lang, r: &wf::Row) -> RowView {
    use wf::State as S;
    let f = &r.flow;
    let t = |k: Key| get(lang, k).0;
    let busy = sh.act_in_flight(crate::task::Kind::Wallet, Step::FlowNext) || sh.act_in_flight(crate::task::Kind::Wallet, Step::WlSwapCancel);
    let gate = sh.write_why(crate::house::shell::Write::Chain(f.from)).or_else(|| busy.then(String::new));
    let cancel = || KeyView { act: "cancel", word: t(Key::BoActCancel), step: Step::WlSwapCancel, args: vec![("flow", f.id.clone()), ("send", "true".into())], primary: false, why: gate.clone() };
    let resubmit = || KeyView { act: "next", word: t(Key::GlResubmit), step: Step::FlowNext, args: vec![("flow", f.id.clone()), ("send", "true".into())], primary: true, why: gate.clone() };
    let until = f.kept(eravon_wallet::gasless::KEEP_VALID_TO).and_then(|x| x.parse::<u64>().ok()).map(eravon_orders::when::short).unwrap_or_default();
    let bought = f.kept(eravon_wallet::gasless::KEEP_BOUGHT).map(|b| eravon_literals::units::pair(b, Some(k7::NATIVE_DECIMALS), Some("ETH"), crate::house::coin::words(lang)).0).unwrap_or_default();
    let mut keys = Vec::new();
    let (sub, mark) = match (&r.state, &r.unread) {
        (S::Unsubmitted, _) => {
            keys.push(cancel());
            keys.push(resubmit());
            (t(Key::GlUnsubmitted), "warn")
        }
        (_, Some((n, d))) => (crate::house::refusal::line(lang, n, d), "warn"),
        (S::Open, _) => {
            keys.push(cancel());
            (filln_in(lang, Key::GlOpen, &[&until]), "busy")
        }
        (S::Unconfirmed, _) => (t(Key::GlUnconfirmed), "busy"),
        (S::Filled, _) => (filln_in(lang, Key::GlFilled, &[&bought]), "ok"),
        (S::Expired, _) => (t(Key::GlExpired), "warn"),
        (S::CancelAsked, _) => (filln_in(lang, Key::GlCancelled, &[&until]), "busy"),
        _ => (t(Key::OrdersSentAny), "busy"),
    };
    let why_line = why_line(&keys, &[]);
    RowView { id: f.id.clone(), chain: f.from, token: wf::coin_of(f).unwrap_or_default().to_string(), head: head_of(lang, r), sub, mark, keys, claim: None, why_line }
}

fn withdraw_view(sh: &crate::shell::Shell, lang: Lang, r: &wf::Row) -> RowView {
    use wf::State as S;
    let f = &r.flow;
    let t = |k: Key| get(lang, k).0;
    let busy = sh.act_in_flight(crate::task::Kind::Wallet, Step::FlowNext);
    let unheld = sh.desk.sh.flows.as_ref().is_some_and(|x| x.unheld.iter().any(|k| k.eq_ignore_ascii_case(&f.key)));
    let gate = if unheld { Some(filln_in(lang, Key::FlowNotHeld, &[&crate::house::shown::figure::short(&f.key)])) } else { sh.send_why(f.to).or_else(|| busy.then(String::new)) };
    let key = |word: Key, primary: bool, why: Option<String>| KeyView { act: "next", word: t(word), step: Step::FlowNext, args: vec![("flow", f.id.clone()), ("send", "true".into())], primary, why };
    let explorer = KeyView { act: "explorer", word: t(Key::OrdersExplorer), step: Step::UrlOpen, args: vec![("k", crate::house::opens::FLOW_EXPLORER.into()), ("a", f.id.clone())], primary: false, why: None };
    let when = f.next_at.map(eravon_orders::when::short).unwrap_or_default();
    let mut keys = Vec::new();
    let no_gas = claim_gas(sh, f.to) == Some(false);
    let (sub, mark) = match (&r.state, &r.unread) {
        (_, Some((n, d))) => (crate::house::refusal::line(lang, n, d), "warn"),
        (S::Signing, _) => (t(Key::FlowSigning), "busy"),
        (S::Sent, _) | (S::ClaimSent, _) => (t(Key::OrdersSentAny), "busy"),
        (S::Failed, _) => (filln_in(lang, Key::FlowFailed, &[&crate::house::coin::chain_name_in(lang, f.from, None)]), "warn"),
        (S::AwaitGame, _) => {
            keys.push(key(Key::WdProveKey, false, Some(t(Key::WdAwaitWhy))));
            (t(Key::WdAwait), "busy")
        }
        (S::Provable | S::Reprove, _) if no_gas => {
            keys.push(KeyView { act: "to-net", word: t(Key::FlowToNet), step: Step::Page, args: vec![("to", crate::house::seam::PAGE_SETTINGS.into())], primary: false, why: None });
            keys.push(key(if r.state == S::Reprove { Key::WdReproveKey } else { Key::WdProveKey }, true, Some(filln_in(lang, Key::FlowNoGasWhy, &[&crate::house::coin::chain_name_in(lang, f.to, None)]))));
            (filln_in(lang, Key::FlowNoGas, &[&crate::house::coin::chain_name_in(lang, f.to, None)]), "warn")
        }
        (S::Provable, _) => {
            keys.push(key(Key::WdProveKey, true, gate.clone()));
            (t(Key::WdProvable), "ok")
        }
        (S::Reprove, _) => {
            keys.push(key(Key::WdReproveKey, true, gate.clone()));
            (t(Key::WdReprove), "warn")
        }
        (S::Proven, _) => {
            keys.push(key(Key::FlowClaim, false, Some(t(Key::WdProvenWhy))));
            (filln_in(lang, Key::WdProven, &[&when]), "busy")
        }
        (S::Finalizable, _) => {
            keys.push(key(Key::FlowClaim, true, gate.clone()));
            (t(Key::WdReady), "ok")
        }
        _ => {
            if r.explorer.is_some() {
                keys.push(explorer);
            }
            (t(Key::OrdersSentAny), "busy")
        }
    };
    let why_line = why_line(&keys, &[]);
    RowView { id: f.id.clone(), chain: f.from, token: wf::coin_of(f).unwrap_or_default().to_string(), head: head_of(lang, r), sub, mark, keys, claim: None, why_line }
}

fn swap_view(sh: &crate::shell::Shell, lang: Lang, r: &wf::Row) -> RowView {
    let w = sh.desk.sh.wallet.as_ref();
    let (head, sub) = crate::house::swap::flow_words(lang, w, r);
    let pending = r.state == wf::State::Sent;
    let write = sh.write_why(crate::house::shell::Write::Chain(r.flow.from));
    let busy = sh.act_in_flight(crate::task::Kind::Wallet, Step::WlRevoke) || sh.act_in_flight(crate::task::Kind::Wallet, Step::WlSwap);
    let wait = get(lang, Key::WlFlowWait).0;
    let pay = eravon_wallet::swap::coin_back(&r.flow.coin);
    let why = |lit: bool| if pending { Some(wait.clone()) } else if let Some(x) = &write { Some(x.clone()) } else if busy || !lit { Some(String::new()) } else { None };
    let mark = match r.state {
        wf::State::Sent | wf::State::Signing => "busy",
        _ => "warn",
    };
    if r.state == wf::State::Lost {
        let keys = lost_keys(lang, r, write.clone().or_else(|| busy.then(String::new)));
        let why_line = why_line(&keys, &[]);
        return RowView { id: r.flow.id.clone(), chain: r.flow.from, token: pay.unwrap_or_default(), head, sub: lost_sub(lang, r), mark, keys, claim: None, why_line };
    }
    let mut keys = Vec::new();
    if let Some(p) = pay.as_deref() {
        keys.push(KeyView { act: "revoke", word: get(lang, Key::WlRevoke).0, step: Step::WlRevoke, args: vec![("chain", r.flow.from.to_string()), ("token", p.to_string()), ("flow", r.flow.id.clone())], primary: false, why: why(true) });
    }
    keys.push(KeyView { act: "swap-go-on", word: get(lang, Key::WlGoOn).0, step: Step::WlSwapForm, args: vec![("open", "true".into()), ("flow", r.flow.id.clone())], primary: false, why: why(true) });
    let told = if pending { vec![wait] } else { Vec::new() };
    let why_line = why_line(&keys, &told);
    RowView { id: r.flow.id.clone(), chain: r.flow.from, token: pay.unwrap_or_default(), head, sub, mark, keys, claim: None, why_line }
}

fn lost_tx(r: &wf::Row) -> String {
    r.flow.steps.iter().rev().find(|s| s.state == wf::SENT && !s.tx.is_empty()).map(|s| s.tx.clone()).unwrap_or_default()
}

fn lost_sub(lang: Lang, r: &wf::Row) -> String {
    filln_in(lang, Key::LostSub, &[&crate::house::shown::figure::short(&lost_tx(r))])
}

fn lost_keys(lang: Lang, r: &wf::Row, why: Option<String>) -> Vec<KeyView> {
    let tx = lost_tx(r);
    vec![
        KeyView { act: "give-up", word: get(lang, Key::OrdersVoidKey).0, step: Step::QueueDirectGiveUp, args: vec![("tx", tx.clone())], primary: false, why: why.clone() },
        KeyView { act: "resend", word: get(lang, Key::GoodsResend).0, step: Step::QueueDirectResend, args: vec![("tx", tx)], primary: true, why },
    ]
}

pub fn wallet_views(sh: &crate::shell::Shell, lang: Lang) -> Vec<RowView> {
    let me = sh.desk.addr.clone();
    sh.desk.sh.flows.as_ref().map(|f| f.wallet(&me).into_iter().map(|r| row_view(sh, lang, r)).collect()).unwrap_or_default()
}

pub fn net_views(sh: &crate::shell::Shell, lang: Lang, chain: u64) -> Vec<RowView> {
    let me = sh.desk.addr.clone();
    sh.desk.sh.flows.as_ref().map(|f| f.on(&me, chain).into_iter().map(|r| row_view(sh, lang, r)).collect()).unwrap_or_default()
}

pub fn key_out(k: &KeyView) -> Out {
    Out::O(vec![
        ("act", Out::S(k.act.to_string())),
        ("args", Out::O(k.args.iter().map(|(n, v)| (*n, Out::S(v.clone()))).collect())),
        ("lit", Out::B(k.why.is_none())),
        ("primary", Out::B(k.primary)),
        ("step", Out::S(k.step.name().to_string())),
        ("why", Out::S(k.why.clone().unwrap_or_default())),
        ("word", Out::S(k.word.clone())),
    ])
}

pub fn claim_out(v: &RowView) -> Out {
    v.claim.as_ref().map_or(Out::Null, |(ok, why, say)| Out::O(vec![("ok", Out::B(*ok)), ("why", why.map_or(Out::Null, |w| Out::S(w.to_string()))), ("whySay", Out::S(say.clone()))]))
}

pub fn view_out(v: &RowView) -> Out {
    let claim = claim_out(v);
    Out::O(vec![
        ("chainId", Out::N(v.chain)),
        ("claim", claim),
        ("head", Out::S(v.head.clone())),
        ("id", Out::S(v.id.clone())),
        ("keys", Out::A(v.keys.iter().map(key_out).collect())),
        ("mark", Out::S(v.mark.to_string())),
        ("sub", Out::S(v.sub.clone())),
        ("token", Out::S(v.token.clone())),
        ("whyLine", v.why_line.clone().map_or(Out::Null, Out::S)),
    ])
}


pub fn wires(data: String, me: String) -> impl Fn(u64) -> Result<eravon_cli::shared::Wire, String> {
    move |chain| crate::house::orders::wire_on(&data, &me, chain).map_err(|e| format!("{}:{}", e.name, e.detail))
}

pub fn codes(data: &str, me: &str, home: &[u64]) -> Vec<(u64, String, bool)> {
    let w = wires(data.to_string(), me.to_string());
    let mut out: Vec<(u64, String, bool)> = Vec::new();
    for from in home {
        let Ok(wire) = w(*from) else { continue };
        for to in home {
            for coin in std::iter::once(None).chain(k7::lane_coins(*from).into_iter().map(Some)) {
                let Some(at) = spender_of(coin, *from, *to) else { continue };
                if out.iter().any(|(c, a, _)| c == from && a.eq_ignore_ascii_case(at)) {
                    continue;
                }
                if let Ok((code, _)) = eravon_chain::read::code(&wire.t, &wire.table, at, eravon_chain::seam::TAG_LATEST) {
                    out.push((*from, at.to_ascii_lowercase(), !code.is_empty()));
                }
            }
        }
    }
    out
}

pub fn find_from(sh: &crate::shell::Shell) -> Option<u64> {
    sh.settings.chains.iter().map(|c| c.chain_id).find(|c| eravon_literals::ethbridge::LANES.iter().any(|l| l.to == *c))
}

pub fn load(data: &str, me: &str, scan: bool, read_codes: bool, now: u64, from: Option<Flows>) -> Flows {
    load_finding(data, me, scan, read_codes, now, from, None)
}

pub fn load_finding(data: &str, me: &str, scan: bool, read_codes: bool, now: u64, from: Option<Flows>, find: Option<(u64, String)>) -> Flows {
    let mut f = from.filter(|f| f.me.eq_ignore_ascii_case(me)).unwrap_or_default();
    f.me = me.to_ascii_lowercase();
    let w = wires(data.to_string(), me.to_string());
    f.found = find.map(|(chain, tx)| {
        let got = wf::find_tx(data, me, &w, chain, &tx, now).map_err(|(n, d)| Said::bad(&n, d));
        (chain, tx, got)
    });
    if scan {
        f.scanned = Some(wf::scan(data, me, &w, now).map_err(|(n, d)| Said::bad(&n, d)));
    }
    f.rows = Some(wf::judge(data, me, &w, now).map_err(|(n, d)| Said::bad(&n, d)));
    let mut unheld: Vec<String> = Vec::new();
    for r in f.live() {
        let k = r.flow.key.to_ascii_lowercase();
        if !k.is_empty() && !k.eq_ignore_ascii_case(me) && !unheld.contains(&k) && !eravon_wallet::cross::held(data, &k) {
            unheld.push(k);
        }
    }
    f.unheld = unheld;
    if read_codes {
        let home = crate::house::sync::chains_of(data, me, crate::house::sync::ALL);
        f.codes = codes(data, me, &home);
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use eravon_store::settings::FlowClaim;

    const USDT_MAIN: &str = "0xdac17f958d2ee523a2206206994597c13d831ec7";
    const USDT_OP: &str = "0x94b008aa00579c1307b0ef2c499ad98a8ce58e58";
    const USDC_MAIN: &str = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";

    #[test]
    fn the_move_key_answers_lit_or_one_named_reason_by_coin_and_direction() {
        let why = |home: &[u64], f: Option<&Flows>, coin: Option<&str>, from: u64, to: u64| lane_why(home, f, coin, from, to);
        assert_eq!(why(&[1], None, None, 1, 10), Some(Why::AddTo(10)), "victim: one with only mainnet who would send ETH to a chain his home does not show");
        assert_eq!(why(&[1, 10], None, None, 1, 10), None, "codes not read yet: lit, the send checks the bridge again");
        let bridge = spender_of(None, 1, 10).unwrap_or_default().to_ascii_lowercase();
        let bare = Flows { codes: vec![(1, bridge.clone(), false)], ..Flows::default() };
        assert_eq!(why(&[1, 10], Some(&bare), None, 1, 10), Some(Why::NoBridge(1)), "victim: one who would send ETH to an address with no bridge on it");
        let row = wf::Row { flow: wf::deposit("f-1", 1, 10, "0xa", "1", 0), state: wf::State::Sent, ..wf::Row::default() };
        let moving = Flows { codes: vec![(1, bridge, true)], rows: Some(Ok(vec![row])), ..Flows::default() };
        assert_eq!(why(&[1, 10], Some(&moving), None, 1, 10), Some(Why::InFlight), "victim: one whose second deposit mixes with the first in one row");
        assert_eq!(why(&[1, 10], None, Some(USDT_OP), 10, 1), None, "the old USDT on OP goes back to mainnet over the official bridge");
        assert_eq!(why(&[1, 10], None, Some(k7::OP_USDT0), 10, 1), Some(Why::Usdt0), "victim: one who sends USD₮0 down a bridge that does not carry it");
        assert_eq!(why(&[10], None, None, 10, 1), Some(Why::AddTo(1)), "a home without mainnet is told to add it");
        assert_eq!(why(&[1, 10], None, Some("0x1111111111111111111111111111111111111111"), 1, 10), Some(Why::NoLane), "a coin with no lane is named, not sent");
        assert_eq!(why(&[1, 10], None, Some(USDT_MAIN), 1, 10), None, "USDT mainnet to OP has a lane");
        assert_eq!(why(&[1, 10], None, Some(USDC_MAIN), 1, 10), None, "USDC goes by CCTP");
        assert_eq!(why(&[11_155_111], None, None, 11_155_111, 11_155_111), Some(Why::NoLane), "a test-mode home has no lane");
        assert_eq!(eth_to(&[1, 10], 10), None, "no ETH lane starts on OP this round: no key there");
    }

    #[test]
    fn a_crossing_rings_when_its_proof_is_in_hand_or_its_time_is_known_and_never_before() {
        let mut f = wf::deposit("c-1", 1, 10, "0xa", "1", 0);
        f.kind = k7::FLOW_CCTP.into();
        assert!(watch_of(Lang::Zh, &f, None).is_empty(), "victim: one told the coins are ready to claim while the burn has not landed");
        let s = eravon_store::settings::Flow { next_at: None, ..f.clone() };
        let a = |at: u64| others_due_of(&[s.clone()], at);
        assert_eq!(a(u64::MAX), 0, "another identity with no known time is not counted");
        f.next_at = Some(1_000);
        assert_eq!(watch_of(Lang::Zh, &f, None).first().map(|w| w.at), Some(1_000), "a known time rings at that time");
        assert_eq!(others_due_of(&[f.clone()], 999), 0);
        assert_eq!(others_due_of(&[f.clone()], 1_000), 1);
        f.keep = vec![(k7::FLOW_KEEP_MESSAGE.into(), "0x01".into()), (k7::FLOW_KEEP_ATTESTATION.into(), "0x02".into())];
        assert_eq!(watch_of(Lang::Zh, &f, None).first().map(|w| w.at), Some(0), "a proof in hand rings now");
        assert!(f.claim_due(), "the front page shows it");
        f.steps.push(eravon_literals::ethbridge::FlowStep { step: k7::FLOW_STEP_CLAIM.into(), chain: 10, state: wf::SENT.into(), tx: "0xc".into() });
        assert!(watch_of(Lang::Zh, &f, None).is_empty(), "a claim sent rings no more");
        assert_eq!(others_due_of(&[f], 0), 0);
    }

    #[test]
    fn the_eth_key_greys_only_when_every_target_is_out_and_opens_on_a_free_one() {
        let home = [1, 10, 8453];
        let row = wf::Row { flow: wf::deposit("f-1", 1, 10, "0xa", "1", 0), state: wf::State::Sent, ..wf::Row::default() };
        let to_op = Flows { rows: Some(Ok(vec![row.clone()])), ..Flows::default() };
        let b = eth_pick(&home, Some(&to_op), 1, false).expect("a key");
        assert_eq!((b.to, b.why), (8453, None), "victim: one with a deposit to OP in flight whose lane to Base is free but greyed");
        let mut to_base = row.clone();
        to_base.flow = wf::deposit("f-2", 1, 8453, "0xa", "1", 0);
        let both = Flows { rows: Some(Ok(vec![row, to_base])), ..Flows::default() };
        assert_eq!(eth_pick(&home, Some(&both), 1, false).map(|b| b.why), Some(Some(Why::InFlight)), "every target busy greys the key");
        assert_eq!(eth_pick(&home, None, 1, false).map(|b| b.to), Some(10), "nothing in flight opens on the first target");
        assert_eq!(eth_pick(&[1], None, 1, false).map(|b| b.why), Some(Some(Why::AddTo(10))), "a home that may add a chain is told which");
        assert!(eth_pick(&[11_155_111], None, 11_155_111, true).is_none(), "victim: a test-mode user told to add a chain that test mode forbids");
    }

    #[test]
    fn a_record_shows_on_exactly_one_page_by_its_kind() {
        for kind in k7::FlowKind::ALL.iter().map(|k| k.word()).chain(["a-kind-from-a-newer-version"]) {
            let mut f = wf::deposit("f", 1, 10, "0xa", "1", 0);
            f.kind = kind.into();
            let flows = Flows { me: "0xa".into(), rows: Some(Ok(vec![wf::Row { flow: f, ..wf::Row::default() }])), ..Flows::default() };
            let shown = flows.on("0xa", 1).len() + flows.wallet("0xa").len();
            assert_eq!(shown, 1, "victim: a person who sees one move twice, or not at all: {kind}");
            assert_eq!(flows.on("0xb", 1).len() + flows.wallet("0xb").len(), 0, "another identity's rows are not shown: {kind}");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EthWay {
    Swap(u64),
    Route { swap_on: u64, to: u64 },
}

pub fn eth_way(home: &[u64], chain: u64) -> Option<EthWay> {
    let gasless_on = |c: u64| home.contains(&c) && eravon_wallet::gasless::usdc_on(c).is_some();
    if gasless_on(chain) {
        return Some(EthWay::Swap(chain));
    }
    k7::LANES.iter().filter(|l| l.coin.is_none() && l.to == chain && l.way != k7::Way::Withdraw).map(|l| l.from).find(|f| gasless_on(*f)).map(|f| EthWay::Route { swap_on: f, to: chain })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EthWayView {
    pub chain: u64,
    pub say: Option<String>,
    pub key: KeyView,
}

pub fn eth_way_view(sh: &crate::shell::Shell, lang: Lang, chain: u64) -> Option<EthWayView> {
    let way = eth_way(&home_of(sh), chain)?;
    let on = match way {
        EthWay::Swap(c) | EthWay::Route { swap_on: c, .. } => c,
    };
    let usdc = eravon_wallet::gasless::usdc_on(on)?;
    let key = KeyView { act: "gasless-eth", word: get(lang, Key::GlGetEth).0, step: Step::WlSwapForm, args: vec![("open", "true".into()), ("chain", on.to_string()), ("from-token", usdc.to_string()), ("to-token", k7::FLOW_COIN_NATIVE.into()), ("gasless", "true".into())], primary: false, why: None };
    let say = match way {
        EthWay::Swap(_) => None,
        EthWay::Route { swap_on, to } => Some(filln_in(lang, Key::GlEthRoute, &[&crate::house::coin::chain_name_in(lang, swap_on, None), &crate::house::coin::chain_name_in(lang, to, None)])),
    };
    Some(EthWayView { chain: on, say, key })
}

pub fn eth_way_for(sh: &crate::shell::Shell, lang: Lang, detail: &str) -> Out {
    eravon_cli::send::fee_gap(detail).and_then(|g| g.chain).and_then(|c| eth_way_view(sh, lang, c)).map_or(Out::Null, |v| eth_way_out(v.chain, &v))
}

pub fn eth_way_out(chain: u64, v: &EthWayView) -> Out {
    Out::O(vec![("chain", Out::N(chain)), ("key", key_out(&v.key)), ("say", v.say.clone().map_or(Out::Null, Out::S))])
}

#[cfg(test)]
mod eth_way_tests {
    use super::*;

    #[test]
    fn a_short_fee_gets_a_gas_free_swap_or_the_way_round_by_mainnet() {
        assert_eq!(eth_way(&[1, 10], 1), Some(EthWay::Swap(1)), "mainnet sells USDC for ETH gas-free in place");
        assert_eq!(eth_way(&[1, 10], 10), Some(EthWay::Route { swap_on: 1, to: 10 }), "victim: one short of ETH on OP, told only that it is short");
        assert_eq!(eth_way(&[10], 10), None, "no mainnet in the home: no way to offer");
        assert_eq!(eth_way(&[8453], 8453), Some(EthWay::Swap(8453)));
    }
}
