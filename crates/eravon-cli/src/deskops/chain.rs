use super::No;
use eravon_chain::endpoints::Table;
use eravon_chain::transport::Transport;
use eravon_literals::json::Out;
use eravon_orders::status::Word;
use eravon_scan::scan::Side;
use eravon_standard::present::{Contract, Lack, Presence, Verdict};
use eravon_store::settings::TokenRow;
use eravon_vault::chains::{self as cs, Asked, Kept, Left, Refused};
use eravon_vault::chainx::Checked;
use eravon_vault::settings::Settings;

pub const E_CHAIN_NOT_ADDED: &str = "E_CHAIN_NOT_ADDED";
pub const E_WALLET_CHAIN: &str = "E_WALLET_CHAIN";
pub const E_TEST_MODE_FIXED: &str = "E_TEST_MODE_FIXED";
pub const E_CHAIN_KEPT: &str = "E_CHAIN_KEPT";
pub const E_CONTRACT_CHECK: &str = "E_CONTRACT_CHECK";
pub const E_NETWORK_LISTED: &str = "E_NETWORK_LISTED";
pub const E_CHAIN_PICK: &str = "E_CHAIN_PICK";
pub const E_CHAIN_CELL: &str = "E_CHAIN_CELL";
pub const E_CHAIN_PRESET: &str = "E_CHAIN_PRESET";

pub fn cell_word(i: usize) -> &'static str {
    match i {
        cs::CELL_NAME => "label",
        cs::CELL_CHAIN => "chain",
        cs::CELL_FROM => "from-block",
        cs::CELL_NODES => "nodes",
        cs::CELL_REST => "rest",
        cs::CELL_INDEXES => "log-index",
        i => Contract::ALL.get(i.wrapping_sub(cs::CELL_CONTRACTS)).map_or("cell", |c| c.word()),
    }
}

pub fn no_of(r: &Refused) -> No {
    match r {
        Refused::Missing(v) => No::new(E_CHAIN_CELL, v.iter().map(|i| format!("{} missing", cell_word(*i))).collect()),
        Refused::Whole(i) => No::new(E_CHAIN_CELL, vec![format!("{} is not a whole number", cell_word(*i))]),
        Refused::Address(i) => No::new(E_CHAIN_CELL, vec![format!("{} is not an address", cell_word(*i))]),
        Refused::Fixed(i) => No::new(E_CHAIN_CELL, vec![format!("{} stands at a fixed address", cell_word(*i))]),
        Refused::Node(u) => No::new(E_CHAIN_CELL, vec![format!("node {u}")]),
        Refused::Index(u) => No::new(E_CHAIN_CELL, vec![format!("log index {u}")]),
        Refused::Rest(b) => No::new(E_CHAIN_CELL, vec![format!("rest {b}")]),
        Refused::TestMode => No::new(E_TEST_MODE_FIXED, Vec::new()),
        Refused::Listed(c) => No::new(E_NETWORK_LISTED, vec![c.to_string()]),
        Refused::Preset(c) => No::new(E_CHAIN_PRESET, vec![preset_said(*c)]),
    }
}

pub fn preset_said(chain: u64) -> String {
    let Some(n) = eravon_literals::constants::network_of(chain) else { return chain.to_string() };
    let by_preset = n.kind != eravon_literals::constants::PresetKind::Test;
    let zh = crate::out::lang() == crate::out::Lang::Zh;
    let (what, way) = match (zh, n.kind.trades(), by_preset) {
        (true, true, _) => ("预置交易链", "不带 --chain-kind 添加"),
        (true, false, _) => ("预置钱包链", "不带 --chain-kind 添加"),
        (false, true, _) => ("a preset trade chain", "add it without --chain-kind"),
        (false, false, _) => ("a preset wallet chain", "add it without --chain-kind"),
    };
    match (zh, by_preset) {
        (true, true) => format!("{} 是{what}:请用 --preset {} 添加,或{way}", n.name, n.name),
        (true, false) => format!("{} 是{what}:请{way}", n.name),
        (false, true) => format!("{} is {what}: add it with --preset {}, or {way}", n.name, n.name),
        (false, false) => format!("{} is {what}: {way}", n.name),
    }
}

pub fn unhomed_no(u: eravon_vault::chains::Unhomed) -> No {
    use eravon_vault::chains::Unhomed;
    match u {
        Unhomed::TestMode => No::new(E_TEST_MODE_FIXED, Vec::new()),
        Unhomed::NotAdded(c) => No::new(E_CHAIN_NOT_ADDED, vec![c.to_string()]),
        Unhomed::Wallet(c) => No::new(E_WALLET_CHAIN, vec![c.to_string()]),
    }
}

pub fn kept_no(chain: u64, k: Kept) -> No {
    match k {
        Kept::NotAdded => No::new(E_CHAIN_NOT_ADDED, vec![chain.to_string()]),
        Kept::TestMode => No::new(E_TEST_MODE_FIXED, vec![chain.to_string()]),
        Kept::Orders(n) | Kept::Selling(n) => No::new(E_CHAIN_KEPT, vec![k.word().to_string(), n.to_string()]),
        k => No::new(E_CHAIN_KEPT, vec![k.word().to_string()]),
    }
}

pub fn nodes_for(home: &Settings, c: &eravon_seal::ground::Chain) -> Vec<String> {
    let g = eravon_seal::ground::Ground { list: vec![c.clone()], rest_on: home.rest_on, log_asks: home.log_asks };
    eravon_vault::chainx::chain_nodes(&g, c.chain_id)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WalletCheck {
    pub chain: u64,
    pub nodes: usize,
    pub reached: usize,
    pub other: Option<u64>,
    pub agreed: bool,
    pub base_fee: Option<bool>,
    pub coins: Vec<(String, Option<u8>)>,
    pub block_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WalletRow {
    Reach,
    Chain,
    Agree,
    BaseFee,
    Coins,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Judged {
    Passed,
    Partly,
    Failed,
    Unjudged,
}

impl Judged {
    pub const fn word(self) -> &'static str {
        match self {
            Judged::Passed => "ok",
            Judged::Partly => "warn",
            Judged::Failed => "bad",
            Judged::Unjudged => "todo",
        }
    }
}

impl WalletRow {
    pub const ALL: [WalletRow; 5] = [WalletRow::Reach, WalletRow::Chain, WalletRow::Agree, WalletRow::BaseFee, WalletRow::Coins];

    pub const fn word(self) -> &'static str {
        match self {
            WalletRow::Reach => "reach",
            WalletRow::Chain => "chainId",
            WalletRow::Agree => "agree",
            WalletRow::BaseFee => "baseFee",
            WalletRow::Coins => "decimals",
        }
    }
}

impl WalletCheck {
    pub fn passes(&self, row: WalletRow) -> bool {
        match row {
            WalletRow::Reach => self.reached > 0,
            WalletRow::Chain => self.reached > 0 && self.other.is_none(),
            WalletRow::Agree => self.agreed,
            WalletRow::BaseFee => self.base_fee == Some(true),
            WalletRow::Coins => !self.coins.is_empty() && self.coins.iter().all(|(_, d)| d.is_some()),
        }
    }

    pub fn passed(&self) -> bool {
        WalletRow::ALL.iter().all(|r| self.passes(*r))
    }

    pub fn first_failed(&self) -> Option<WalletRow> {
        [WalletRow::Chain, WalletRow::Reach, WalletRow::Agree, WalletRow::BaseFee, WalletRow::Coins].into_iter().find(|r| match r {
            WalletRow::Chain => self.other.is_some(),
            r => !self.passes(*r),
        })
    }

    pub fn judged(&self, row: WalletRow) -> Judged {
        let at = |r: WalletRow| WalletRow::ALL.iter().position(|x| *x == r);
        match self.first_failed() {
            Some(f) if f == row => Judged::Failed,
            Some(f) if at(row) > at(f) => Judged::Unjudged,
            _ if row == WalletRow::Reach && self.reached < self.nodes => Judged::Partly,
            _ => Judged::Passed,
        }
    }

    pub fn unread_coins(&self) -> Vec<String> {
        self.coins.iter().filter(|(_, d)| d.is_none()).map(|(a, _)| a.clone()).collect()
    }

    pub fn decimals(&self) -> Vec<(String, u8)> {
        self.coins.iter().filter_map(|(a, d)| d.map(|d| (a.clone(), d))).collect()
    }

    pub fn out(&self) -> Out {
        let rows = WalletRow::ALL.iter().map(|r| Out::O(vec![("judged", Out::S(self.judged(*r).word().to_string())), ("ok", Out::B(self.passes(*r))), ("row", Out::S(r.word().to_string()))])).collect();
        Out::O(vec![
            ("agreed", Out::B(self.agreed)),
            ("baseFee", self.base_fee.map_or(Out::Null, Out::B)),
            ("blockMs", self.block_ms.map_or(Out::Null, Out::N)),
            ("chainId", Out::N(self.chain)),
            ("coins", Out::A(self.coins.iter().map(|(a, d)| Out::O(vec![("address", Out::S(a.clone())), ("decimals", d.map_or(Out::Null, |d| Out::N(u64::from(d))))])).collect())),
            ("nodes", Out::N(self.nodes as u64)),
            ("otherChain", self.other.map_or(Out::Null, Out::N)),
            ("passed", Out::B(self.passed())),
            ("reached", Out::N(self.reached as u64)),
            ("rows", Out::A(rows)),
        ])
    }
}

fn served_chain(said: &str) -> Option<u64> {
    said.split_once("节点在链 ").and_then(|(_, n)| n.split(|c: char| !c.is_ascii_digit()).next()).and_then(|n| n.parse().ok())
}

pub fn wallet_check(chain: u64, nodes: Vec<String>, coins: &[String], done: &dyn Fn(usize)) -> WalletCheck {
    let mut w = WalletCheck { chain, nodes: nodes.len(), coins: coins.iter().map(|c| (c.to_ascii_lowercase(), None)).collect(), ..WalletCheck::default() };
    let Ok(t) = eravon_chain::transport::Auto::web_roots() else { return w };
    for n in &nodes {
        let Ok(one) = Table::new(chain, vec![n.clone()]) else { continue };
        match eravon_chain::read::height(&t, &one) {
            Ok(_) => w.reached += 1,
            Err(eravon_chain::fault::Fault::WrongChain(said)) => {
                w.reached += 1;
                w.other = w.other.or(served_chain(&said)).or(Some(0));
            }
            Err(_) => {}
        }
    }
    done(1);
    if w.reached == 0 || w.other.is_some() {
        return w;
    }
    let Ok(table) = Table::new(chain, nodes) else { return w };
    let Ok((head, r)) = eravon_chain::read::height(&t, &table) else { return w };
    w.agreed = r.endpoints >= 2 && eravon_chain::endpoints::distinct_places(table.list.iter().map(String::as_str)) >= 2;
    done(2);
    w.base_fee = eravon_chain::read::block_by_number(&t, &table, head).ok().map(|(b, _)| b.get("baseFeePerGas").is_some_and(|x| !matches!(x, eravon_literals::json::In::Null)));
    done(3);
    for (at, d) in w.coins.iter_mut() {
        if let eravon_standard::chain::TokenProbe::Decimals { decimals, .. } = eravon_standard::chain::token_probe(&t, &table, at) {
            *d = Some(decimals);
        }
    }
    done(4);
    w.block_ms = eravon_standard::present::block_ms(&t, &table);
    done(5);
    w
}

pub fn wallet_measured(w: &WalletCheck) -> cs::Measured {
    cs::Measured { guild_lane: Some(false), block_ms: w.block_ms, wallet: true }
}

pub fn wallet_token_rows(a: &Asked, w: &WalletCheck) -> Vec<TokenRow> {
    let chain = a.chain.chain_id;
    match eravon_literals::constants::network_of(chain) {
        Some(n) => n.tokens.iter().map(|t| TokenRow { chain, address: t.address.to_ascii_lowercase(), label: t.symbol.to_string(), decimals: Some(t.decimals), source: eravon_vault::tokens::FROM_FACTORY.to_string() }).collect(),
        None => a
            .coins
            .iter()
            .map(|c| {
                let decimals = w.coins.iter().find(|(x, _)| x.eq_ignore_ascii_case(c)).and_then(|(_, d)| *d);
                TokenRow { chain, address: c.to_ascii_lowercase(), label: eravon_literals::units::short(c), decimals, source: if decimals.is_some() { eravon_vault::tokens::FROM_CHAIN.to_string() } else { eravon_vault::tokens::FROM_PENDING.to_string() } }
            })
            .collect(),
    }
}

pub fn presence(chain: u64, nodes: Vec<String>, token: &str) -> Presence {
    presence_each(chain, nodes, token, &|_| {})
}

pub fn presence_each(chain: u64, nodes: Vec<String>, token: &str, done: &dyn Fn(usize)) -> Presence {
    let down = || Presence {
        verdicts: Contract::ALL.iter().map(|c| Verdict { contract: *c, at: c.at().map(str::to_ascii_lowercase).unwrap_or_else(|| token.to_string()), checked: Checked::Down(Vec::new()), lack: Some(Lack::Down) }).collect(),
        guild_lane: None,
        block_ms: None,
        decimals: Vec::new(),
    };
    let Ok(table) = Table::new(chain, nodes) else { return down() };
    let Ok(t) = eravon_chain::transport::Auto::web_roots() else { return down() };
    eravon_standard::present::check_each(&t, &table, &[token.to_string()], done)
}

pub fn passed(p: &Presence) -> bool {
    p.passed()
}


pub fn measured(p: &Presence) -> cs::Measured {
    cs::Measured { guild_lane: Some(p.guild_lane == Some(true)), block_ms: p.block_ms, wallet: false }
}

pub fn token_rows(a: &Asked, p: &Presence) -> Vec<TokenRow> {
    let chain = a.chain.chain_id;
    match eravon_literals::constants::network_of(chain) {
        Some(n) => n.tokens.iter().map(|t| TokenRow { chain, address: t.address.to_ascii_lowercase(), label: t.symbol.to_string(), decimals: Some(t.decimals), source: eravon_vault::tokens::FROM_FACTORY.to_string() }).collect(),
        None => {
            let decimals = p.decimals.iter().find(|(x, _)| x.eq_ignore_ascii_case(&a.token)).map(|(_, d)| *d);
            vec![TokenRow {
                chain,
                address: a.token.clone(),
                label: eravon_literals::units::short(&a.token),
                decimals,
                source: if decimals.is_some() { eravon_vault::tokens::FROM_CHAIN.to_string() } else { eravon_vault::tokens::FROM_PENDING.to_string() },
            }]
        }
    }
}

pub fn judge_word(c: &Checked) -> &'static str {
    match c {
        Checked::Pass(_) => "pass",
        Checked::NoContract => "noContract",
        Checked::NotPinned => "notPinned",
        Checked::OtherChain(_) => "otherChain",
        Checked::Down(_) => "down",
    }
}

pub fn lack_word(l: Lack) -> &'static str {
    match l {
        Lack::NoCode => "no-code",
        Lack::NotPinned => "not-pinned",
        Lack::NotToken => "not-token",
        Lack::NoDecimals => "no-decimals",
        Lack::OtherChain => "other-chain",
        Lack::Down => "down",
    }
}

pub fn verdicts_out(p: &Presence) -> Out {
    Out::A(
        p.verdicts
            .iter()
            .map(|v| {
                let mut m = vec![("at", Out::S(v.at.clone())), ("contract", Out::S(v.contract.word().to_string())), ("judge", Out::S(judge_word(&v.checked).to_string()))];
                if let Some(l) = v.lack {
                    m.push(("lack", Out::S(lack_word(l).to_string())));
                }
                Out::O(m)
            })
            .collect(),
    )
}

pub fn unreached(p: &Presence) -> bool {
    let mut failed = p.verdicts.iter().filter(|v| !v.checked.passed()).peekable();
    failed.peek().is_some() && failed.all(|v| matches!(v.checked, Checked::Down(_) | Checked::OtherChain(_)))
}

pub fn failed_words(p: &Presence) -> Vec<String> {
    p.verdicts.iter().filter(|v| !v.checked.passed()).map(|v| format!("{}: {}", v.contract.word(), v.lack.map_or("failed", lack_word))).collect()
}

pub const KIND_WALLET: &str = "wallet";
pub const KIND_TRADE: &str = "trade";

#[allow(clippy::too_many_arguments)]
pub fn cells_of(preset: Option<&str>, kind: Option<&str>, chain: Option<u64>, label: Option<&str>, from: Option<u64>, nodes: &[String], token: Option<&str>, coins: &[String]) -> Result<Vec<String>, No> {
    use eravon_literals::constants::PresetKind;
    let named = match preset {
        Some(name) => Some(eravon_literals::constants::preset_named(name.trim()).filter(|n| n.kind != PresetKind::Test).ok_or_else(|| No::new(E_CHAIN_PRESET, vec![name.to_string()]))?),
        None => None,
    };
    let named = chain.and_then(eravon_literals::constants::network_of).or(named);
    let wallet = match (kind.map(str::trim), named) {
        (Some(KIND_WALLET), Some(n)) if n.kind.trades() => return Err(No::new(E_CHAIN_PRESET, vec![preset_said(n.chain_id)])),
        (Some(KIND_TRADE), Some(n)) if !n.kind.trades() => return Err(No::new(E_CHAIN_PRESET, vec![preset_said(n.chain_id)])),
        (Some(KIND_WALLET), _) => true,
        (Some(KIND_TRADE) | None, Some(n)) => !n.kind.trades(),
        (Some(KIND_TRADE) | None, None) => false,
        (Some(other), _) => return Err(No::new(E_CHAIN_CELL, vec![format!("kind {other} is neither trade nor wallet")])),
    };
    if wallet {
        if from.is_some() {
            return Err(No::new(E_CHAIN_CELL, vec!["from-block is not asked for a wallet chain".into()]));
        }
        if token.is_some() {
            return Err(No::new(E_CHAIN_CELL, vec!["token is not asked for a wallet chain: give --coins".into()]));
        }
        if let (Some(n), false) = (named.as_ref(), coins.is_empty()) {
            return Err(No::new(E_CHAIN_CELL, vec![format!("the coins of {} are its preset table: give no --coins", n.name)]));
        }
        let mut cells = named.as_ref().map_or_else(cs::blank_wallet_cells, cs::of_wallet_cells);
        if let Some(c) = chain {
            cells[cs::CELL_CHAIN] = c.to_string();
        }
        if let Some(l) = label {
            cells[cs::CELL_NAME] = l.to_string();
        }
        if !nodes.is_empty() {
            cells[cs::CELL_NODES] = nodes.join("\n");
        }
        if !coins.is_empty() {
            cells[cs::CELL_COINS] = coins.join("\n");
        }
        return Ok(cells);
    }
    if !coins.is_empty() {
        return Err(No::new(E_CHAIN_CELL, vec!["coin is asked for a wallet chain only: give --token".into()]));
    }
    let mut cells = named.as_ref().map_or_else(cs::blank_cells, cs::of_preset_cells);
    if let Some(c) = chain {
        cells[cs::CELL_CHAIN] = c.to_string();
    }
    if let Some(l) = label {
        cells[cs::CELL_NAME] = l.to_string();
    }
    if let Some(b) = from {
        cells[cs::CELL_FROM] = b.to_string();
    }
    if !nodes.is_empty() {
        cells[cs::CELL_NODES] = nodes.join("\n");
    }
    if let Some(t) = token {
        cells[cs::CELL_TOKEN] = t.to_string();
    }
    cs::index_follows(&mut cells);
    Ok(cells)
}

pub fn open_word(w: Word) -> bool {
    !(w.done() || w == Word::Revoked)
}

fn nonzero(w: &[u8; 32]) -> bool {
    w.iter().any(|b| *b != 0)
}

pub fn stamp_first(data: &str, writer: &str, now: u64, me: &str) -> Result<usize, No> {
    let home = eravon_vault::store::home_settings(data, me).map_err(No::store)?.unwrap_or_default();
    if cs::trade_chains(&home).len() != 1 {
        return Ok(0);
    }
    let chain = cs::home_chain(&home);
    let goods = eravon_goods::goods::stamp_chain(data, writer, now, me, chain).map_err(|e| No::new(e.name(), vec![e.detail()]))?;
    let orders = eravon_watch::order::stamp_chain(data, writer, now, me, chain).map_err(|(n, d)| No::new(&n, vec![d]))?;
    Ok(goods + orders)
}

pub fn left<T: Transport>(t: &T, table: &Table, data: &str, me: &str, side: Side, rows: Result<eravon_orders::table::Table, eravon_watch::Why>, chain_time: u64) -> Left {
    let selling = match side {
        Side::Seller => eravon_goods::goods::selling_on(data, me, table.on, chain_time).unwrap_or(0),
        Side::Buyer => 0,
    };
    let rows = match rows {
        Ok(x) if x.unscanned.is_none() => x.rows,
        _ => return Left { orders: 0, selling, owed: None, rotating: cs::rotating_on(data, me, table.on) },
    };
    let orders = rows.iter().filter(|r| r.status.as_ref().map_or(true, |s| open_word(s.word))).count();
    let rotating = cs::rotating_on(data, me, table.on);
    let decides = orders == 0 && selling == 0 && !rotating;
    Left { orders, selling, owed: if decides { owed(t, table, data, me, side, &rows) } else { None }, rotating }
}

fn owed<T: Transport>(t: &T, table: &Table, data: &str, me: &str, side: Side, rows: &[eravon_orders::table::Row]) -> Option<bool> {
    let ended: Vec<&eravon_orders::table::Row> = rows.iter().filter(|r| r.status.as_ref().is_ok_and(|s| !open_word(s.word)) && !r.instance.is_empty() && !r.token.is_empty()).collect();
    eravon_standard::chain::ahead_owed(t, table, me, &ended.iter().map(|r| (r.instance.clone(), r.token.clone())).collect::<Vec<_>>());
    for r in ended {
        let (_, claimable) = eravon_standard::chain::account_of(t, table, &r.instance, me, &r.token).ok()?.value;
        if nonzero(&claimable) || nonzero(&eravon_standard::chain::owed(t, table, &r.instance, me, &r.token).ok()?.value) {
            return Some(true);
        }
    }
    if side == Side::Seller {
        let ways = eravon_payways::ways::read(data, me).ok()?;
        let fund = ways.fund.trim();
        if !fund.is_empty() && !fund.eq_ignore_ascii_case(me) {
            for tok in eravon_vault::tokens::on_chain(&eravon_vault::tokens::list(data), table.on) {
                if nonzero(&eravon_standard::chain::erc20_balance(t, table, &tok.address, fund).ok()?.value) {
                    return Some(true);
                }
            }
        }
    }
    Some(false)
}

pub fn left_live(data: &str, me: &str, side: Side, chain: u64) -> Left {
    let unread = Left { orders: 0, selling: 0, owed: None, rotating: cs::rotating_on(data, me, chain) };
    let Ok((t, table)) = eravon_watch::wire_parts(data, me, chain) else { return unread };
    let logic = eravon_literals::constants::STANDARD_TABLE.logic;
    let w = eravon_watch::Wire { t: &t, table: &table, chain_id: chain, logic, registries: &[] };
    let Ok(now) = eravon_home::chain_now(&w) else { return unread };
    let rows = eravon_orders::table::table_at(data, me, side, &w, now.0);
    left(&t, &table, data, me, side, rows, now.0)
}

pub fn list_out(home: &Settings, here_of: impl Fn(u64) -> cs::Here, left_of: impl Fn(u64) -> Option<Left>) -> Out {
    let rows = home
        .chains
        .iter()
        .map(|c| {
            let r = cs::record(home, c.chain_id);
            let mut m = vec![
                ("chainId", Out::N(c.chain_id)),
                ("fromBlock", Out::N(c.from_block)),
                ("home", Out::B(cs::home_record(home).is_some_and(|h| h.chain_id == c.chain_id))),
                ("nodes", Out::A(c.nodes.iter().map(|x| Out::S(x.clone())).collect())),
                ("logIndexes", Out::A(c.log_indexes.iter().map(|x| Out::S(x.clone())).collect())),
                ("logIndexesIdle", Out::A(c.log_indexes.iter().filter(|u| !eravon_send::node::log_index_in_use(c, u)).map(|x| Out::S(x.clone())).collect())),
                ("rest", Out::A(c.rest.iter().map(|x| Out::S(x.clone())).collect())),
                ("name", Out::S(c.name.clone().or_else(|| eravon_literals::constants::network_of(c.chain_id).map(|n| n.name.to_string())).unwrap_or_default())),
                ("guildLane", Out::B(r.as_ref().is_some_and(|r| r.guild_lane()))),
                ("blockMs", r.as_ref().and_then(|r| r.block_ms()).map_or(Out::Null, Out::N)),
                ("kind", Out::S(cs::kind_of(home, c.chain_id).word().to_string())),
                ("can", Out::O(cs::abilities(home, c.chain_id).into_iter().map(|(k, why)| (k, Out::O(vec![("ok", Out::B(why.is_none())), ("why", why.map_or(Out::Null, |w| Out::S(w.to_string())))]))).collect())),
            ];
            match cs::removable(home, c.chain_id, here_of(c.chain_id), left_of(c.chain_id)) {
                Ok(()) => m.push(("removable", Out::B(true))),
                Err(Kept::Unread) if left_of(c.chain_id).is_none() => {}
                Err(k) => {
                    m.push(("removable", Out::B(false)));
                    m.push(("kept", Out::S(k.word().to_string())));
                }
            }
            m.sort_by(|a, b| a.0.cmp(b.0));
            Out::O(m)
        })
        .collect();
    Out::O(vec![("chains", Out::A(rows)), ("testMode", Out::B(home.test_mode()))])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_order_holds_its_chain_until_it_ended_or_was_revoked_before_it_stood() {
        let open: Vec<Word> = Word::ALL.into_iter().filter(|w| open_word(*w)).collect();
        assert_eq!(open, vec![Word::Reading, Word::AwaitPay, Word::Opening, Word::PaidAwaitOpen, Word::AwaitDeploy, Word::AwaitAccept, Word::AwaitDelivery, Word::AwaitConfirm, Word::ConfirmHanded, Word::Disputed, Word::AwaitRedraw, Word::DeliveryOverdue, Word::AcceptOverdue, Word::ConfirmPassed, Word::JudgeOverdue], "victim: a buyer whose order still waits on a chain that would be removed");
        assert!(!open_word(Word::Revoked), "a listing revoked before it stood leaves nothing on the chain");
    }

    #[derive(Clone, Default)]
    struct Counted(std::sync::Arc<std::sync::Mutex<Vec<usize>>>);

    impl Transport for Counted {
        fn post(&self, _url: &eravon_chain::seam::Url, body: &[u8]) -> Result<eravon_chain::transport::Answer, eravon_chain::fault::Fault> {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).push(body.len());
            Err(eravon_chain::fault::Fault::Transport("no answer".into()))
        }
    }

    fn row(n: u64, word: Word) -> eravon_orders::table::Row {
        eravon_orders::table::Row {
            chain_id: 1,
            instance: format!("0x{n:040x}"),
            case_id: String::new(),
            record: String::new(),
            number: String::new(),
            buyer: String::new(),
            party: String::new(),
            label: String::new(),
            product: String::new(),
            amount: String::new(),
            token: format!("0x{:040x}", 0xc0),
            status: Ok(eravon_orders::status::Status::of(word)),
            deadline: 0,
            placed: 0,
            block: None,
            chain: None,
            local: None,
            handed: false,
            note: String::new(),
            seen: Default::default(),
            terms_hash: String::new(),
            decimals: None,
            past: false,
            logic: String::new(),
            series: None,
        }
    }

    #[test]
    fn the_op_preset_fills_every_cell_and_a_custom_sheet_takes_the_flags_given() {
        let op = cells_of(Some("op-mainnet"), None, None, None, None, &[], None, &[]).expect("the OP sheet");
        let a = cs::asked_of(&op).expect("a whole sheet");
        assert_eq!((a.chain.chain_id, a.chain.from_block), (10, eravon_literals::constants::OP_RECORDS_FIRST_BLOCK));
        assert_eq!(a.token, "0x0b2c639c533813f4aa9d7837caf62653d097ff85", "the ninth cell is OP's USDC");
        let main = cs::asked_of(&cells_of(Some("mainnet"), None, None, None, None, &[], None, &[]).expect("the mainnet sheet")).expect("a whole sheet");
        assert_eq!(main.chain.chain_id, 1, "victim: one who removed the mainnet and adds it back by name");
        assert_eq!(cells_of(Some("sepolia"), None, None, None, None, &[], None, &[]).map(|_| ()).map_err(|n| n.name), Err(E_CHAIN_PRESET.to_string()), "only the factory chains are offered");
        let base = cs::asked_of(&cells_of(Some("base"), None, None, None, None, &[], None, &[]).expect("the Base sheet")).expect("a whole trade sheet");
        assert_eq!((base.kind, base.chain.chain_id, base.chain.from_block), (cs::Kind::Trade, 8453, eravon_literals::constants::BASE_RECORDS_FIRST_BLOCK), "victim: one who adds Base by name from the command line");
        let arb = cs::asked_of(&cells_of(Some("arbitrum"), Some(KIND_WALLET), None, None, None, &[], None, &[]).expect("the Arbitrum sheet")).expect("a whole wallet sheet");
        assert_eq!((arb.kind, arb.chain.chain_id), (cs::Kind::Wallet, 42_161));
        assert_eq!(cells_of(Some("arbitrum"), Some(KIND_TRADE), None, None, None, &[], None, &[]).map(|_| ()).map_err(|n| n.name), Err(E_CHAIN_PRESET.to_string()), "Arbitrum is no trade chain");
        let coins = vec!["0x00000000000000000000000000000000000000aa".to_string()];
        let own = cs::asked_of(&cells_of(None, Some(KIND_WALLET), Some(59_144), Some("Linea"), None, &["http://127.0.0.1:5".to_string(), "http://127.0.0.2:5".to_string()], None, &coins).expect("cells")).expect("a whole wallet sheet");
        assert_eq!((own.kind, own.chain.chain_id, own.coins.clone()), (cs::Kind::Wallet, 59_144, coins.clone()));
        assert_eq!(cells_of(None, Some(KIND_WALLET), Some(59_144), None, Some(5), &[], None, &coins).map(|_| ()).map_err(|n| n.name), Err(E_CHAIN_CELL.to_string()), "a start block is not asked of a wallet chain");
        assert_eq!(cells_of(None, None, Some(4242), None, None, &[], None, &coins).map(|_| ()).map_err(|n| n.name), Err(E_CHAIN_CELL.to_string()), "coins belong to a wallet chain");
        assert_eq!(cells_of(None, Some("both"), Some(4242), None, None, &[], None, &[]).map(|_| ()).map_err(|n| n.name), Err(E_CHAIN_CELL.to_string()));
        assert_eq!(cells_of(Some("base"), None, None, None, None, &[], None, &coins).map(|_| ()).map_err(|n| n.name), Err(E_CHAIN_CELL.to_string()), "victim: a person who gives coins with a preset and sees them dropped without a word");
        let named = |kind: Option<&str>, chain: u64, from: Option<u64>, token: Option<&str>| cells_of(None, kind, Some(chain), None, from, &[], token, &[]).map(|_| ()).map_err(|n| n.name);
        assert_eq!(named(Some(KIND_WALLET), 11_155_420, None, None), Err(E_CHAIN_PRESET.to_string()), "victim: one adding OP Sepolia as a wallet chain, handed a list of trade-chain fields he never had to give");
        assert_eq!(named(Some(KIND_WALLET), 10, None, None), Err(E_CHAIN_PRESET.to_string()));
        assert_eq!(named(Some(KIND_TRADE), 42_161, Some(5), Some("0x00000000000000000000000000000000000000aa")), Err(E_CHAIN_PRESET.to_string()), "victim: one adding Arbitrum as a trade chain whose start block and token are dropped without a word");
        assert_eq!(named(None, 42_161, Some(5), None), Err(E_CHAIN_CELL.to_string()), "no kind given: the preset's kind stands and a trade cell is refused by name");
        let way = |chain: u64| cells_of(None, Some(KIND_WALLET), Some(chain), None, None, &[], None, &[]).map(|_| ()).map_err(|n| n.detail());
        assert!(way(10).is_err_and(|d| d.contains("--preset op-mainnet") && d.contains("--chain-kind")), "victim: one told OP is a trade chain and left to guess how to add it: {:?}", way(10));
        assert!(way(11_155_420).is_err_and(|d| d.contains("--chain-kind") && !d.contains("--preset")), "a test-set chain takes no --preset: {:?}", way(11_155_420));
        let wallet_form = cs::of_wallet_cells(&eravon_literals::constants::network_of(11_155_420).expect("OP Sepolia is a preset"));
        assert_eq!(cs::asked_of(&wallet_form).map(|_| ()), Err(cs::Refused::Preset(11_155_420)), "a wallet form of a preset trade chain is refused by name, not by missing cells");
        let nodes = vec!["http://127.0.0.1:5".to_string()];
        let mine = cells_of(None, None, Some(4242), Some("私链"), Some(9), &nodes, Some("0x00000000000000000000000000000000000000aa"), &[]).expect("cells");
        let a = cs::asked_of(&mine).expect("a whole custom sheet");
        assert_eq!((a.chain.chain_id, a.chain.from_block, a.chain.name.clone(), a.chain.nodes.clone()), (4242, 9, Some("私链".to_string()), nodes));
        let bare = cells_of(None, None, Some(4242), None, None, &[], None, &[]).expect("cells");
        assert_eq!(cs::asked_of(&bare).map_err(|r| no_of(&r).name), Err(E_CHAIN_CELL.to_string()), "a sheet missing cells is refused by its cells");
    }

    #[test]
    fn a_chain_given_on_the_command_line_takes_its_log_index_by_its_nodes() {
        let given = eravon_literals::constants::NETWORK_OP.log_indexes.join(" ");
        let index = |preset: Option<&str>, chain: Option<u64>, node: Option<&str>| {
            let nodes: Vec<String> = node.into_iter().map(str::to_string).collect();
            cells_of(preset, None, chain, None, None, &nodes, None, &[]).expect("cells")[cs::CELL_INDEXES].clone()
        };
        assert_eq!(index(Some("op-mainnet"), None, None), given, "a preset brings its log index");
        assert_eq!(index(Some("op-mainnet"), None, Some("http://127.0.0.1:1")), "", "none beside a node on this machine alone");
        assert_eq!(index(None, Some(10), Some("https://own.example")), given, "a known chain on the owner's own public node takes it");
        assert_eq!(index(None, Some(4242), Some("https://own.example")), "", "a chain off the table takes none");
        let bad = cs::Refused::Index("not-a-node".into());
        assert_eq!(no_of(&bad).name, E_CHAIN_CELL, "an index that is no address is refused by its cell");
    }

    #[test]
    fn the_rows_after_the_first_that_failed_stay_unjudged() {
        use Judged::{Failed as F, Partly as W, Passed as P, Unjudged as U};
        let w = |reached: usize, other: Option<u64>, agreed: bool, base_fee: Option<bool>, coins: &[Option<u8>]| WalletCheck {
            chain: 59_144,
            nodes: 2,
            reached,
            other,
            agreed,
            base_fee,
            coins: coins.iter().enumerate().map(|(i, d)| (format!("0x{i:040x}"), *d)).collect(),
            block_ms: None,
        };
        let marks = |c: &WalletCheck| WalletRow::ALL.map(|r| c.judged(r));
        assert_eq!(marks(&w(2, Some(59_141), false, None, &[None])), [P, F, U, U, U], "victim: one who typed a wrong chain ID and sees the node agreement and base fee crossed out though the nodes agree and the blocks carry a base fee");
        assert_eq!(marks(&w(0, None, false, None, &[None])), [F, U, U, U, U]);
        assert_eq!(marks(&w(1, None, false, Some(true), &[Some(6)])), [W, P, F, U, U]);
        assert_eq!(marks(&w(2, None, true, Some(false), &[Some(6)])), [P, P, P, F, U]);
        assert_eq!(marks(&w(2, None, true, Some(true), &[Some(6), None])), [P, P, P, P, F]);
        assert_eq!(marks(&w(2, None, true, Some(true), &[Some(6)])), [P; 5]);
        assert_eq!(w(2, None, true, Some(true), &[Some(6), None, Some(18), None]).unread_coins(), vec![format!("0x{:040x}", 1), format!("0x{:040x}", 3)], "the banner names the coins that were not read");
    }

    #[derive(Clone)]
    struct Node {
        word: u8,
    }

    impl Transport for Node {
        fn post(&self, _url: &eravon_chain::seam::Url, body: &[u8]) -> eravon_chain::fault::R<eravon_chain::transport::Answer> {
            eravon_chain::ask::each_question(body, |b| {
                let req = eravon_literals::json::read(b).expect("a JSON question");
                let id = match req.get("id") {
                    Some(eravon_literals::json::In::Int(n)) => n.to_string(),
                    Some(eravon_literals::json::In::Str(s)) => format!("\"{s}\""),
                    _ => "1".into(),
                };
                let result = match req.get("method").and_then(eravon_literals::json::In::as_str).unwrap_or_default() {
                    "eth_chainId" => "\"0xa\"".to_string(),
                    "eth_blockNumber" => "\"0x10\"".to_string(),
                    "eth_call" => format!("\"0x{}{:02x}\"", "00".repeat(31), self.word),
                    _ => "null".to_string(),
                };
                Ok(eravon_chain::transport::Answer { status: 200, location: None, body: format!(r#"{{"id":{id},"jsonrpc":"2.0","result":{result}}}"#).into_bytes() })
            })
        }
    }

    #[test]
    fn a_fund_still_holding_coin_on_a_chain_keeps_that_chain() {
        const NOW: u64 = 1_790_000_000;
        let data = eravon_vault::testing::fresh();
        let mut v = eravon_vault::vault::create("48261537", eravon_store::vault::Seat::Seller, "主钥", Some("test test test test test test test test test test test junk"), NOW).expect("a vault");
        v.write(&data).expect("written");
        let mut open = eravon_vault::session::Session::locked(&data);
        open.unlock("48261537").expect("open");
        let me = eravon_vault::accounts::who(&data, eravon_store::vault::Seat::Seller).expect("a key").to_ascii_lowercase();
        let s = eravon_vault::store::open_write(&data, "chain-test", NOW).expect("writable");
        s.init(&eravon_store::settings::Global::default()).expect("laid");
        s.init_identity(&me, NOW).expect("an identity");
        drop(s);
        eravon_vault::store::change_home(&data, &me, |h| {
            cs::only(h, cs::factory(&eravon_literals::constants::NETWORK_MAINNET));
            cs::put(h, cs::factory(&eravon_literals::constants::NETWORK_OP), cs::Measured::default());
        })
        .expect("two chains");
        let fund = format!("0x{}", "cd".repeat(20));
        eravon_payways::ways::save(&data, "chain-test", NOW, &me, &eravon_payways::ways::Edit { fund: Some(fund), ..Default::default() }).expect("a fund elsewhere");
        let table = Table::new(10, vec!["http://127.0.9.1:1".to_string(), "http://127.0.9.2:1".to_string()]).expect("a table");
        let full = owed(&Node { word: 7 }, &table, &data, &me, Side::Seller, &[]);
        let empty = owed(&Node { word: 0 }, &table, &data, &me, Side::Seller, &[]);
        assert_eq!((full, empty), (Some(true), Some(false)), "the fund's coin on that chain is read");
        let asked = |rows: Vec<eravon_orders::table::Row>| {
            let t = Counted::default();
            let l = left(&t, &table, &data, &me, Side::Buyer, Ok(eravon_orders::table::Table { rows, foreign: 0, agreement: String::new(), unscanned: None }), 1);
            let n = t.0.lock().unwrap_or_else(|e| e.into_inner()).len();
            (l.orders, l.rotating, l.owed, n)
        };
        let ended: Vec<eravon_orders::table::Row> = (1..=80).map(|n| row(n, Word::Completed)).collect();
        let mut rows = ended.clone();
        rows.push(row(99, Word::AwaitDelivery));
        assert_eq!(asked(rows), (1, false, None, 0), "victim: a buyer of many orders whose window, left alone, asks two questions for each ended one every minute");
        let (orders, rotating, owed, n) = asked(ended);
        assert!((orders, rotating, owed) == (0, false, None) && n > 0, "only ended orders left: what they owe decides whether the chain may go, so it is asked: {n}");
        let home = eravon_vault::store::home_settings(&data, &me).expect("read").expect("a home");
        assert_eq!(cs::removable(&home, 10, cs::Here { flowing: false, unread: false, approved: false }, Some(Left { orders: 0, selling: 0, owed: full, rotating: false })), Err(Kept::Owed), "victim: a seller who removes a chain while the fund there still holds coin");
        assert_eq!(cs::removable(&home, 10, cs::Here { flowing: false, unread: false, approved: false }, Some(Left { orders: 0, selling: 0, owed: empty, rotating: false })), Ok(()));
    }
}
