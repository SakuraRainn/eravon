use eravon::json::Value;
use eravon_literals::constants::{self as k7, Facts, Network};
use eravon_seal::ground::{Chain, Standing};

use crate::settings::Settings;

pub const OWN: &str = "eravonChains";
pub const GUILD_LANE: &str = "guildLane";
pub const BLOCK_MS: &str = "blockMs";
pub const KIND: &str = "kind";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Trade,
    Wallet,
}

impl Kind {
    pub const fn word(self) -> &'static str {
        match self {
            Kind::Trade => "trade",
            Kind::Wallet => "wallet",
        }
    }

    pub const fn of_preset(n: &Network) -> Kind {
        if n.kind.trades() { Kind::Trade } else { Kind::Wallet }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Measured {
    pub guild_lane: Option<bool>,
    pub block_ms: Option<u64>,
    pub wallet: bool,
}

#[derive(Clone, Debug)]
pub struct Record {
    pub chain: Chain,
    pub preset: Option<Network>,
    pub measured: Measured,
}

impl Record {
    pub fn id(&self) -> u64 {
        self.chain.chain_id
    }

    pub fn floor(&self) -> u64 {
        self.preset.map_or(self.chain.from_block, |n| n.records_first_block)
    }

    pub fn guild_lane(&self) -> bool {
        match self.preset {
            Some(n) => n.guild_lane,
            None => self.measured.guild_lane == Some(true),
        }
    }

    pub fn block_ms(&self) -> Option<u64> {
        match self.preset {
            Some(n) => Some(n.block_ms),
            None => self.measured.block_ms,
        }
    }

    pub fn pace_ms(&self) -> Option<u64> {
        self.block_ms().filter(|_| self.guild_lane())
    }

    pub fn facts(&self) -> Facts {
        Facts { floor: self.floor(), pace_ms: self.pace_ms(), block_ms: self.block_ms() }
    }

    pub fn kind(&self) -> Kind {
        match self.preset {
            Some(n) => Kind::of_preset(&n),
            None if self.measured.wallet => Kind::Wallet,
            None => Kind::Trade,
        }
    }
}

pub fn kind_of(s: &Settings, chain: u64) -> Kind {
    match k7::network_of(chain) {
        Some(n) => Kind::of_preset(&n),
        None if measured_of(s, chain).wallet => Kind::Wallet,
        None => Kind::Trade,
    }
}


pub const CAN_ORDERS: &str = "orders";
pub const CAN_SWAP: &str = "swap";
pub const CAN_USDC: &str = "usdc";
pub const CAN_ETH_IN: &str = "ethIn";
pub const WHY_WALLET: &str = "wallet-chain";
pub const WHY_NO_SWAP: &str = "no-swap-contracts";
pub const WHY_NO_LANE: &str = "no-usdc-lane";
pub const WHY_NO_BRIDGE: &str = "no-bridge";

pub fn abilities(s: &Settings, chain: u64) -> Vec<(&'static str, Option<&'static str>)> {
    let orders = (kind_of(s, chain) == Kind::Wallet).then_some(WHY_WALLET);
    let swap = k7::swap_at(chain).is_none().then_some(WHY_NO_SWAP);
    let usdc = k7::cctp_at(chain).is_none().then_some(WHY_NO_LANE);
    let eth_in = (!k7::LANES.iter().any(|l| l.to == chain && l.coin.is_none() && l.way != k7::Way::Withdraw)).then_some(WHY_NO_BRIDGE);
    vec![(CAN_ETH_IN, eth_in), (CAN_ORDERS, orders), (CAN_SWAP, swap), (CAN_USDC, usdc)]
}

pub fn all_chains(s: &Settings) -> Vec<u64> {
    s.chains.iter().map(|c| c.chain_id).collect()
}

pub fn trade_chains(s: &Settings) -> Vec<u64> {
    s.chains.iter().map(|c| c.chain_id).filter(|c| kind_of(s, *c) == Kind::Trade).collect()
}

pub fn wallet_chains(s: &Settings) -> Vec<u64> {
    s.chains.iter().map(|c| c.chain_id).filter(|c| kind_of(s, *c) == Kind::Wallet).collect()
}

pub fn of_kind(s: &Settings, kind: Option<Kind>) -> Vec<u64> {
    match kind {
        None => all_chains(s),
        Some(Kind::Trade) => trade_chains(s),
        Some(Kind::Wallet) => wallet_chains(s),
    }
}

pub fn record(s: &Settings, chain: u64) -> Option<Record> {
    let c = s.chain(chain)?.clone();
    let preset = k7::network_of(chain);
    let measured = if preset.is_some() { Measured::default() } else { measured_of(s, chain) };
    Some(Record { chain: c, preset, measured })
}

pub fn home_chain(s: &Settings) -> u64 {
    home_record(s).map_or(k7::default_network().chain_id, |c| c.chain_id)
}


pub fn publish_chain(s: &Settings) -> u64 {
    let w = if s.test_mode() { k7::TEST_WRITE_DEFAULT.chain_id } else { k7::WRITE_DEFAULT.chain_id };
    if s.chain(w).is_some() { w } else { home_chain(s) }
}

pub fn presets_left(s: &Settings) -> Vec<Network> {
    left_of(s, k7::PresetKind::Factory)
}

pub fn wallet_presets_left(s: &Settings) -> Vec<Network> {
    left_of(s, k7::PresetKind::Wallet)
}

fn left_of(s: &Settings, kind: k7::PresetKind) -> Vec<Network> {
    let kind = match (s.test_mode(), kind) {
        (true, k7::PresetKind::Factory) => k7::PresetKind::Test,
        (true, _) => return Vec::new(),
        (false, kind) => kind,
    };
    k7::presets_of(kind).filter(|n| s.chain(n.chain_id).is_none()).collect()
}

pub fn main_preset(chain: u64) -> bool {
    k7::network_of(chain).is_some_and(|n| n.kind != k7::PresetKind::Test)
}

pub fn home_record(s: &Settings) -> Option<&Chain> {
    s.chains.iter().find(|c| kind_of(s, c.chain_id) == Kind::Trade)
}


fn own(s: &Settings) -> Option<&Value> {
    s.extra.iter().find(|(k, _)| k == OWN).map(|(_, v)| v)
}

fn measured_of(s: &Settings, chain: u64) -> Measured {
    let Some(cells) = own(s).and_then(|v| v.member(&chain.to_string())) else { return Measured::default() };
    Measured {
        guild_lane: match cells.member(GUILD_LANE) {
            Some(Value::Bool(b)) => Some(*b),
            _ => None,
        },
        block_ms: match cells.member(BLOCK_MS) {
            Some(Value::Int(n)) if *n > 0 => Some(*n),
            _ => None,
        },
        wallet: matches!(cells.member(KIND), Some(Value::Str(k)) if k == Kind::Wallet.word()),
    }
}

fn cells_of(m: Measured) -> Option<Value> {
    let mut v = Vec::new();
    if let Some(ms) = m.block_ms {
        v.push((BLOCK_MS.to_string(), Value::Int(ms)));
    }
    if let Some(b) = m.guild_lane {
        v.push((GUILD_LANE.to_string(), Value::Bool(b)));
    }
    if m.wallet {
        v.push((KIND.to_string(), Value::Str(Kind::Wallet.word().to_string())));
    }
    (!v.is_empty()).then_some(Value::Obj(v))
}

fn settle(s: &mut Settings, mut map: std::collections::BTreeMap<u64, Measured>) {
    for c in s.chains.iter_mut() {
        crate::own::seed_log_indexes(c);
    }
    map.retain(|chain, _| s.chains.iter().any(|c| c.chain_id == *chain));
    let members: Vec<(String, Value)> = map.into_iter().filter_map(|(chain, m)| Some((chain.to_string(), cells_of(m)?))).collect();
    s.extra.retain(|(k, _)| k != OWN);
    if !members.is_empty() {
        s.extra.push((OWN.to_string(), Value::Obj(members)));
    }
}

fn kept(s: &Settings) -> std::collections::BTreeMap<u64, Measured> {
    s.chains.iter().filter(|c| k7::network_of(c.chain_id).is_none()).map(|c| (c.chain_id, measured_of(s, c.chain_id))).collect()
}

pub fn put(s: &mut Settings, c: Chain, m: Measured) {
    let id = c.chain_id;
    let mut map = kept(s);
    s.put_chain(c);
    if k7::network_of(id).is_none() {
        map.insert(id, m);
    }
    settle(s, map);
}

pub fn settle_one(s: &mut Settings, chain: u64, m: Measured) {
    let mut map = kept(s);
    if k7::network_of(chain).is_none() {
        map.insert(chain, m);
    }
    settle(s, map);
}

pub fn remove(s: &mut Settings, chain: u64) {
    let map = kept(s);
    s.chains.retain(|c| c.chain_id != chain);
    settle(s, map);
}

pub fn none(s: &mut Settings) {
    let map = kept(s);
    s.chains.clear();
    settle(s, map);
}

pub fn only(s: &mut Settings, c: Chain) {
    let map = kept(s);
    s.chains = vec![c];
    settle(s, map);
}

pub fn copy_from(to: &mut Settings, from: &Settings) {
    let map = kept(from);
    to.chains = from.chains.clone();
    settle(to, map);
}

pub fn of_preset(n: &Network) -> Chain {
    let logic = eravon::hexfmt::decode(k7::STANDARD_TABLE.logic).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()).unwrap_or([0; 20]);
    Chain::new(n.chain_id, Standing::Earlier, logic, n.lowest_block())
}

pub fn custom(chain: u64, from_block: u64) -> Chain {
    let logic = eravon::hexfmt::decode(k7::STANDARD_TABLE.logic).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()).unwrap_or([0; 20]);
    Chain::new(chain, Standing::Earlier, logic, from_block)
}

pub fn factory(n: &Network) -> Chain {
    Chain { nodes: k7::factory_of(n).iter().map(|u| (*u).to_string()).collect(), ..of_preset(n) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Factory,
    On(u64),
}

impl Ground {
    pub fn of(asked: Option<u64>) -> Ground {
        asked.map_or(Ground::Factory, Ground::On)
    }
}

pub fn factory_ids(testing: bool) -> Vec<u64> {
    k7::factory_set(testing).iter().map(|n| n.chain_id).collect()
}

fn trade_ids(testing: bool) -> Vec<u64> {
    k7::factory_set(testing).iter().filter(|n| n.kind.trades()).map(|n| n.chain_id).collect()
}

pub fn lay_factory(s: &mut Settings, testing: bool) {
    let fresh = s.testing || !s.chains.iter().any(|c| !c.nodes.is_empty() || !c.rest.is_empty());
    let map = kept(s);
    let rows = k7::factory_set(testing).iter().filter(|n| fresh || n.kind.trades());
    let mut records: Vec<Chain> = rows.map(|n| kept_columns(s, factory(n))).collect();
    if !testing {
        let kept_wallets: Vec<Chain> = s.chains.iter().filter(|c| kind_of(s, c.chain_id) == Kind::Wallet && !records.iter().any(|r| r.chain_id == c.chain_id)).cloned().collect();
        records.extend(kept_wallets);
    }
    s.chains = records;
    settle(s, map);
    s.testing = testing;
}

pub fn fill_log_indexes(s: &mut Settings) -> bool {
    let mut changed = false;
    for c in s.chains.iter_mut() {
        changed |= crate::own::seed_log_indexes(c);
        changed |= crate::own::seed_nodes(c);
        let floor = k7::network_of(c.chain_id).filter(|_| eravon_chain::deploy::preset_registry(c.chain_id, &c.registry)).map_or(0, |n| n.lowest_block());
        if c.from_block == 0 && floor > 0 {
            c.from_block = floor;
            changed = true;
        }
    }
    changed
}

fn kept_columns(s: &Settings, fresh: Chain) -> Chain {
    match s.chain(fresh.chain_id) {
        Some(c) => Chain { rest: c.rest.clone(), log_indexes: c.log_indexes.clone(), log_indexes_seeded: c.log_indexes_seeded.clone(), nodes_seeded: c.nodes_seeded.clone(), ..fresh },
        None => fresh,
    }
}

pub fn lay(s: &mut Settings, ground: Ground, testing: bool) {
    let Ground::On(id) = ground else { return lay_factory(s, testing) };
    if testing {
        return lay_factory(s, true);
    }
    if let Some(n) = k7::trade_network_of(id) {
        let rest = home_record(s).map(|c| c.rest.clone()).unwrap_or_default();
        let c = s.chain(id).cloned().unwrap_or(Chain { rest, ..factory(&n) });
        only(s, c);
    }
    s.testing = testing;
}

pub fn fill_test_set(s: &mut Settings) -> bool {
    if !s.testing || s.chains.is_empty() || !s.chains.iter().all(|c| k7::factory_set(true).iter().any(|n| n.chain_id == c.chain_id)) {
        return false;
    }
    let missing: Vec<Network> = k7::factory_set(true).iter().filter(|n| s.chain(n.chain_id).is_none()).copied().collect();
    for n in &missing {
        put(s, factory(n), Measured::default());
    }
    !missing.is_empty()
}

pub fn is_factory_set(s: &Settings, testing: bool) -> bool {
    let trades = trade_chains(s);
    let have: std::collections::BTreeSet<u64> = trades.iter().copied().collect();
    let wallets_fit = if testing { trades.len() == s.chains.len() } else { true };
    s.testing == testing && wallets_fit && have.len() == trades.len() && have == trade_ids(testing).into_iter().collect()
}

pub const CELL_NAME: usize = 0;
pub const CELL_CHAIN: usize = 1;
pub const CELL_FROM: usize = 2;
pub const CELL_NODES: usize = 3;
pub const CELL_REST: usize = 4;
pub const CELL_INDEXES: usize = 5;
pub const CELL_CONTRACTS: usize = 6;
pub const CELL_TOKEN: usize = CELL_CONTRACTS + 8;
pub const CELLS: usize = CELL_TOKEN + 1;
pub const CELL_INDEX_TAKEN: usize = CELLS;
pub const CELL_INDEX_OWN: usize = CELLS + 1;
pub const CELL_COINS: usize = CELL_CONTRACTS;
pub const WALLET_CELLS: usize = CELL_COINS + 1;

pub fn fixed() -> [&'static str; 8] {
    [k7::PUBLIC_DEPLOYER, k7::MULTICALL3.get().copied().unwrap_or_default(), k7::STANDARD_TABLE.logic, k7::PANEL, k7::VERIFIER, k7::BOARD, k7::SUCCESSION_BOOK, k7::judge_registry()]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    Missing(Vec<usize>),
    Whole(usize),
    Address(usize),
    Fixed(usize),
    Node(String),
    Rest(String),
    Index(String),
    TestMode,
    Listed(u64),
    Preset(u64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub chain: Chain,
    pub token: String,
    pub kind: Kind,
    pub coins: Vec<String>,
}

pub fn sheet_kind(cells: &[String]) -> Kind {
    match cell(cells, CELL_CHAIN).parse::<u64>().ok().and_then(k7::network_of) {
        Some(n) => Kind::of_preset(&n),
        None if cells.len() == WALLET_CELLS => Kind::Wallet,
        None => Kind::Trade,
    }
}

fn cell(cells: &[String], i: usize) -> &str {
    cells.get(i).map_or("", |c| c.trim())
}

fn address_ok(a: &str) -> bool {
    a.len() == 42 && a.starts_with("0x") && a[2..].bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn wanted(cells: &[String]) -> Vec<usize> {
    let want = match sheet_kind(cells) {
        Kind::Wallet if cell(cells, CELL_CHAIN).parse::<u64>().ok().and_then(k7::network_of).is_some() => vec![CELL_CHAIN, CELL_NODES],
        Kind::Wallet => vec![CELL_CHAIN, CELL_NODES, CELL_COINS],
        Kind::Trade => {
            let mut want = vec![CELL_CHAIN, CELL_FROM, CELL_NODES];
            want.extend(CELL_CONTRACTS..CELLS);
            want
        }
    };
    want.into_iter().filter(|i| cell(cells, *i).is_empty()).collect()
}

pub fn of_wallet_cells(n: &Network) -> Vec<String> {
    let mut cells = vec![String::new(), n.chain_id.to_string(), String::new(), k7::factory_of(n).join("\n"), String::new(), String::new()];
    cells.push(n.tokens.iter().map(|t| t.address.to_string()).collect::<Vec<_>>().join("\n"));
    cells
}

pub fn blank_wallet_cells() -> Vec<String> {
    vec![String::new(); WALLET_CELLS]
}

pub fn of_preset_cells(n: &Network) -> Vec<String> {
    let mut cells = vec![String::new(), n.chain_id.to_string(), n.lowest_block().to_string(), k7::factory_of(n).join("\n"), String::new(), n.log_indexes.join(" ")];
    cells.extend(fixed().iter().map(|a| (*a).to_string()));
    cells.push(n.tokens.iter().find(|t| t.symbol == k7::SHEET_TOKEN).or(n.tokens.first()).map(|t| t.address.to_string()).unwrap_or_default());
    cells
}

pub fn blank_cells() -> Vec<String> {
    let mut cells = vec![String::new(); CELL_CONTRACTS];
    cells.extend(fixed().iter().map(|a| (*a).to_string()));
    cells.push(String::new());
    cells
}

pub fn index_prefilled(cells: &[String]) -> String {
    let Some(n) = cell(cells, CELL_CHAIN).parse::<u64>().ok().and_then(k7::network_of) else { return String::new() };
    let nodes: Vec<String> = cell(cells, CELL_NODES).split_whitespace().filter(|u| eravon_net::parse(u).is_some()).map(str::to_string).collect();
    if !nodes.is_empty() && !eravon_chain::deploy::keeps_its_nodes(n.chain_id, &eravon_chain::deploy::registry(), &nodes) {
        return String::new();
    }
    n.log_indexes.join(" ")
}

fn presets_in(cells: &[String], text: &str) -> Vec<&'static str> {
    let Some(n) = cell(cells, CELL_CHAIN).parse::<u64>().ok().and_then(k7::network_of) else { return Vec::new() };
    n.log_indexes.iter().copied().filter(|p| text.split_whitespace().any(|u| crate::own::same_index(n.chain_id, u, p))).collect()
}

fn index_taken(cells: &[String]) -> Vec<&str> {
    cell(cells, CELL_INDEX_TAKEN).split_whitespace().collect()
}

fn index_filled(cells: &[String]) -> String {
    let taken = index_taken(cells);
    index_prefilled(cells).split_whitespace().filter(|u| !taken.contains(u)).collect::<Vec<_>>().join(" ")
}

const TYPED: &str = "own";

pub fn index_by_hand(cells: &mut Vec<String>, before: &str) -> bool {
    if cells.len() == WALLET_CELLS || cells.len() <= CELL_INDEXES {
        return false;
    }
    let now = cells[CELL_INDEXES].clone();
    let (had, has) = (presets_in(cells, before), presets_in(cells, &now));
    let mut taken: Vec<String> = index_taken(cells).into_iter().filter(|u| !has.contains(u)).map(str::to_string).collect();
    for u in had.iter().filter(|u| !has.contains(u)) {
        if !taken.iter().any(|x| x == u) {
            taken.push(u.to_string());
        }
    }
    if cells.len() <= CELL_INDEX_OWN {
        cells.resize(CELL_INDEX_OWN + 1, String::new());
    }
    cells[CELL_INDEX_TAKEN] = taken.join(" ");
    let own = !now.trim().is_empty() && now.trim() != index_filled(cells);
    cells[CELL_INDEX_OWN] = if own { TYPED } else { "" }.to_string();
    own
}

pub fn index_follows(cells: &mut Vec<String>) -> bool {
    let own = cell(cells, CELL_INDEX_OWN) == TYPED;
    if !own && cells.len() != WALLET_CELLS {
        let filled = index_filled(cells);
        if let Some(x) = cells.get_mut(CELL_INDEXES) {
            *x = filled;
        }
    }
    own
}

pub fn typed_in(mut cells: Vec<String>, at: usize, value: String) -> Vec<String> {
    let Some(x) = cells.get_mut(at) else { return cells };
    let before = std::mem::replace(x, value);
    if at == CELL_INDEXES {
        index_by_hand(&mut cells, &before);
    } else {
        index_follows(&mut cells);
    }
    cells
}

fn log_indexes_in(cells: &[String], chain_id: u64) -> Result<Vec<String>, Refused> {
    let mut out: Vec<String> = Vec::new();
    for u in cell(cells, CELL_INDEXES).split_whitespace() {
        let refused = || Refused::Index(u.to_string());
        if eravon_chain::rest::of_lane(u).is_some() {
            return Err(refused());
        }
        let url = crate::chainx::typed(&format!("{chain_id}={u}")).map_err(|_| refused())?.url.for_transport().to_string();
        if !out.contains(&url) {
            out.push(url);
        }
    }
    Ok(out)
}

fn nodes_of(cells: &[String]) -> Result<Vec<String>, Refused> {
    let mut nodes: Vec<String> = Vec::new();
    for u in cell(cells, CELL_NODES).split_whitespace() {
        if eravon_net::parse(u).is_none() {
            return Err(Refused::Node(u.to_string()));
        }
        if !nodes.iter().any(|x| x == u) {
            nodes.push(u.to_string());
        }
    }
    Ok(nodes)
}

fn wallet_asked(cells: &[String], chain_id: u64) -> Result<Asked, Refused> {
    let nodes = nodes_of(cells)?;
    let (name, coins, base) = match k7::network_of(chain_id) {
        Some(n) => (None, n.tokens.iter().map(|t| t.address.to_ascii_lowercase()).collect(), of_preset(&n)),
        None => {
            let mut coins: Vec<String> = Vec::new();
            for c in cell(cells, CELL_COINS).split(|ch: char| ch.is_whitespace() || ch == ',') .filter(|c| !c.is_empty()) {
                let c = c.to_ascii_lowercase();
                if !address_ok(&c) {
                    return Err(Refused::Address(CELL_COINS));
                }
                if !coins.contains(&c) {
                    coins.push(c);
                }
            }
            (Some(cell(cells, CELL_NAME).to_string()).filter(|n| !n.is_empty()), coins, of_logic(chain_id, 0))
        }
    };
    Ok(Asked { chain: Chain { name, nodes, rest: Vec::new(), ..base }, token: coins.first().cloned().unwrap_or_default(), kind: Kind::Wallet, coins })
}

pub fn asked_of(cells: &[String]) -> Result<Asked, Refused> {
    if let Some(n) = cell(cells, CELL_CHAIN).parse::<u64>().ok().and_then(k7::network_of) {
        let form = if cells.len() == WALLET_CELLS { Kind::Wallet } else { Kind::Trade };
        if Kind::of_preset(&n) != form {
            return Err(Refused::Preset(n.chain_id));
        }
    }
    let missing = wanted(cells);
    if !missing.is_empty() {
        return Err(Refused::Missing(missing));
    }
    let whole = |i: usize| cell(cells, i).parse::<u64>().map_err(|_| Refused::Whole(i));
    let chain_id = whole(CELL_CHAIN).and_then(|c| if c == 0 { Err(Refused::Whole(CELL_CHAIN)) } else { Ok(c) })?;
    if sheet_kind(cells) == Kind::Wallet {
        return wallet_asked(cells, chain_id);
    }
    let from_block = whole(CELL_FROM)?;
    for (i, at) in fixed().iter().enumerate() {
        let typed = cell(cells, CELL_CONTRACTS + i);
        if !address_ok(typed) {
            return Err(Refused::Address(CELL_CONTRACTS + i));
        }
        if !typed.eq_ignore_ascii_case(at) {
            return Err(Refused::Fixed(CELL_CONTRACTS + i));
        }
    }
    let token = cell(cells, CELL_TOKEN).to_ascii_lowercase();
    if !address_ok(&token) {
        return Err(Refused::Address(CELL_TOKEN));
    }
    let nodes = nodes_of(cells)?;
    let mut rest: Vec<String> = Vec::new();
    for b in cell(cells, CELL_REST).split_whitespace() {
        let target = eravon_chain::rest::base_of(b).map_err(|_| Refused::Rest(b.to_string()))?;
        let service = target.authority();
        if !rest.iter().any(|x| eravon_chain::rest::service_key(x).is_some_and(|s| s == service)) {
            rest.push(target.url());
        }
    }
    let log_indexes = log_indexes_in(cells, chain_id)?;
    let name = match k7::network_of(chain_id) {
        Some(_) => None,
        None => Some(cell(cells, CELL_NAME).to_string()).filter(|n| !n.is_empty()),
    };
    let preset = k7::network_of(chain_id);
    let from_block = preset.map_or(from_block, |n| n.lowest_block());
    let base = preset.map_or_else(|| of_logic(chain_id, from_block), |n| of_preset(&n));
    let mut chain = Chain { name, nodes, rest, log_indexes, ..base };
    crate::own::index_offered(&mut chain, &index_taken(cells));
    Ok(Asked { chain, token, kind: Kind::Trade, coins: Vec::new() })
}

fn of_logic(chain_id: u64, from_block: u64) -> Chain {
    let logic = eravon::hexfmt::decode(k7::STANDARD_TABLE.logic).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()).unwrap_or([0; 20]);
    Chain::new(chain_id, Standing::Earlier, logic, from_block)
}

pub fn may_add(s: &Settings, chain: u64) -> Result<(), Refused> {
    if s.test_mode() && main_preset(chain) {
        return Err(Refused::TestMode);
    }
    if s.chain(chain).is_some() {
        return Err(Refused::Listed(chain));
    }
    Ok(())
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closed {
    NotAdded(u64),
    TestMode(u64),
}

pub fn is_wallet(s: &Settings, chain: u64) -> bool {
    kind_of(s, chain) == Kind::Wallet
}

pub fn open_on(s: &Settings, chain: u64) -> Result<(), Closed> {
    if s.chain(chain).is_some() {
        return Ok(());
    }
    if s.test_mode() && main_preset(chain) { Err(Closed::TestMode(chain)) } else { Err(Closed::NotAdded(chain)) }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Left {
    pub orders: usize,
    pub selling: usize,
    pub owed: Option<bool>,
    pub rotating: bool,
}

fn identities_of(data: &str, me: &str) -> Vec<Result<Option<eravon_store::settings::Identity>, ()>> {
    let mut keys = vec![me.to_string()];
    keys.extend(crate::accounts::next_of(data, me));
    keys.iter()
        .map(|k| match crate::store::read_identity(data, k) {
            Ok(t) => Ok(Some(t)),
            Err(eravon_store::fault::Fault::Missing(_)) => Ok(None),
            Err(_) => Err(()),
        })
        .collect()
}

pub fn rotating_on(data: &str, me: &str, chain: u64) -> bool {
    identities_of(data, me).iter().any(|t| match t {
        Ok(Some(t)) => t.rotation.iter().any(|p| p.chain == chain && !p.done),
        Ok(None) => false,
        Err(()) => true,
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Here {
    pub flowing: bool,
    pub unread: bool,
    pub approved: bool,
}

pub fn here_on(data: &str, me: &str, chain: u64) -> Here {
    let mut h = Here::default();
    for t in identities_of(data, me) {
        match t {
            Ok(Some(t)) => {
                let on: Vec<_> = t.live_flows().filter(|f| f.from == chain || f.to == chain).collect();
                let swap = |f: &&&eravon_store::settings::Flow| eravon_literals::constants::FlowKind::of(&f.kind) == Some(eravon_literals::constants::FlowKind::Swap);
                h.approved |= on.iter().any(|f| swap(&f));
                h.flowing |= on.iter().any(|f| !swap(&f));
            }
            Ok(None) => {}
            Err(()) => h.unread = true,
        }
    }
    h
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    NotAdded,
    TestMode,
    Only,
    Orders(usize),
    Selling(usize),
    Owed,
    Unread,
    Rotating,
    Records,
    Flowing,
    Approved,
}

impl Kept {
    pub const fn word(self) -> &'static str {
        match self {
            Kept::NotAdded => "not-added",
            Kept::TestMode => "test-mode",
            Kept::Only => "only-chain",
            Kept::Orders(_) => "orders",
            Kept::Selling(_) => "selling",
            Kept::Owed => "owed",
            Kept::Unread => "unread",
            Kept::Rotating => "rotating",
            Kept::Records => "records-unread",
            Kept::Flowing => "flowing",
            Kept::Approved => "approved",
        }
    }
}

pub fn removable(s: &Settings, chain: u64, here: Here, left: Option<Left>) -> Result<(), Kept> {
    if s.test_mode() && k7::network_of(chain).is_some_and(|n| n.kind == k7::PresetKind::Test) {
        return Err(Kept::TestMode);
    }
    if s.chain(chain).is_none() {
        return Err(Kept::NotAdded);
    }
    let wallet = kind_of(s, chain) == Kind::Wallet;
    if !wallet && trade_chains(s).len() < 2 {
        return Err(Kept::Only);
    }
    if here.unread {
        return Err(Kept::Records);
    }
    if here.flowing {
        return Err(Kept::Flowing);
    }
    if here.approved {
        return Err(Kept::Approved);
    }
    if wallet {
        return Ok(());
    }
    let Some(l) = left else { return Err(Kept::Unread) };
    if l.rotating {
        return Err(Kept::Rotating);
    }
    if l.orders > 0 {
        return Err(Kept::Orders(l.orders));
    }
    if l.selling > 0 {
        return Err(Kept::Selling(l.selling));
    }
    match l.owed {
        None => Err(Kept::Unread),
        Some(true) => Err(Kept::Owed),
        Some(false) => Ok(()),
    }
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unhomed {
    TestMode,
    NotAdded(u64),
    Wallet(u64),
}

pub fn set_home(s: &mut Settings, chain: u64) -> Result<bool, Unhomed> {
    if s.test_mode() {
        return Err(Unhomed::TestMode);
    }
    let Some(from) = s.chains.iter().position(|c| c.chain_id == chain) else { return Err(Unhomed::NotAdded(chain)) };
    if is_wallet(s, chain) {
        return Err(Unhomed::Wallet(chain));
    }
    let at = s.chains.iter().position(|c| kind_of(s, c.chain_id) == Kind::Trade).unwrap_or(from);
    if at == from {
        return Ok(false);
    }
    let map = kept(s);
    let c = s.chains.remove(from);
    s.chains.insert(at, c);
    settle(s, map);
    Ok(true)
}


pub fn take_out(s: &mut Settings, chain: u64) -> Vec<String> {
    let services: Vec<String> = s.chain(chain).map(|c| c.rest.iter().filter_map(|b| eravon_chain::rest::service_key(b)).collect()).unwrap_or_default();
    remove(s, chain);
    services
}

pub fn set_nodes(s: &mut Settings, chain: u64, nodes: Vec<String>) -> bool {
    match s.chain_mut(chain) {
        Some(c) => {
            c.nodes = nodes;
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn custom(id: u64) -> Chain {
        Chain { nodes: vec![format!("http://127.0.0.1:{}", 30_000 + id % 1000)], ..Chain::new(id, Standing::Earlier, [7; 20], 40) }
    }

    #[test]
    fn a_known_chain_reads_its_preset_cells_and_one_not_known_reads_what_was_measured() {
        let mut s = Settings::default();
        only(&mut s, factory(&k7::NETWORK_MAINNET));
        let main = record(&s, 1).expect("the home's chain");
        assert_eq!((main.floor(), main.guild_lane(), main.block_ms(), main.pace_ms()), (k7::NETWORK_MAINNET.records_first_block, true, Some(12_000), Some(12_000)));
        assert_eq!(main.chain.from_block, k7::NETWORK_MAINNET.lowest_block(), "the record starts at the chain's lowest block");
        assert!(record(&s, 10).is_none(), "a chain not in the set has no record");
        put(&mut s, custom(7_453), Measured { guild_lane: Some(true), block_ms: Some(2_000), wallet: false });
        put(&mut s, custom(4_161), Measured::default());
        let base = record(&s, 7_453).expect("added");
        assert_eq!((base.floor(), base.guild_lane(), base.pace_ms()), (40, true, Some(2_000)));
        let arb = record(&s, 4_161).expect("added");
        assert_eq!((arb.guild_lane(), arb.block_ms(), arb.pace_ms()), (false, None, None), "nothing measured reads as not measured: no lane, no pace");
        s.extra.push(("other".to_string(), Value::Bool(true)));
        put(&mut s, factory(&k7::NETWORK_SEPOLIA), Measured { guild_lane: Some(false), block_ms: Some(1), wallet: true });
        let sep = record(&s, 11_155_111).expect("added");
        assert_eq!((sep.floor(), sep.guild_lane(), sep.block_ms()), (11_998_635, true, Some(12_000)), "a known chain never reads the member");
        assert!(own(&s).and_then(|v| v.member("11155111")).is_none(), "a known chain's cells are not written");
        remove(&mut s, 7_453);
        assert!(own(&s).and_then(|v| v.member("7453")).is_none(), "a removed chain's cells go with it");
        put(&mut s, Chain { from_block: 41, ..custom(7_453) }, Measured::default());
        assert!(!record(&s, 7_453).expect("added again").guild_lane(), "added again, the old lane does not come back");
        assert!(s.extra.iter().any(|(k, _)| k == "other"), "the home's other members stay");
    }

    fn sheet() -> Vec<String> {
        let mut c = blank_cells();
        c[CELL_CHAIN] = "4242".into();
        c[CELL_FROM] = "7".into();
        c[CELL_NODES] = "http://127.0.0.1:1 http://127.0.0.1:1".into();
        c[CELL_REST] = "https://api.example.org/v2/api https://api.example.org/v2/api".into();
        c[CELL_TOKEN] = "0x00000000000000000000000000000000000000AA".into();
        c
    }

    #[test]
    fn a_sheet_is_refused_at_the_cell_that_is_wrong_and_a_whole_one_is_an_earlier_chain_of_the_standard() {
        let a = asked_of(&sheet()).expect("a whole sheet");
        assert_eq!((a.chain.chain_id, a.chain.from_block, a.chain.standing, a.chain.nodes.len(), a.chain.rest.len()), (4242, 7, Standing::Earlier, 1, 1), "victim: a seller whose added chain is read as another role or with a node twice");
        assert_eq!(eravon::hexfmt::encode(&a.chain.registry).to_ascii_lowercase(), k7::STANDARD_TABLE.logic.to_ascii_lowercase(), "the record's contract cell is the standard's");
        assert_eq!(a.token, "0x00000000000000000000000000000000000000aa");
        let with = |i: usize, v: &str| {
            let mut c = sheet();
            c[i] = v.to_string();
            asked_of(&c)
        };
        let mut c = sheet();
        c[CELL_NODES].clear();
        c[CELL_TOKEN].clear();
        assert_eq!(asked_of(&c), Err(Refused::Missing(vec![CELL_NODES, CELL_TOKEN])), "every empty cell named, the name cell is not wanted");
        assert_eq!(with(CELL_CHAIN, "0"), Err(Refused::Whole(CELL_CHAIN)));
        assert_eq!(with(CELL_CHAIN, "18446744073709551616"), Err(Refused::Whole(CELL_CHAIN)), "past the widest chain number");
        assert_eq!(with(CELL_FROM, "x"), Err(Refused::Whole(CELL_FROM)));
        for i in 0..8 {
            assert_eq!(with(CELL_CONTRACTS + i, "0x1111111111111111111111111111111111111111"), Err(Refused::Fixed(CELL_CONTRACTS + i)), "victim: one who adds a chain whose contract {i} is not the one the product calls");
        }
        assert_eq!(with(CELL_CONTRACTS + 2, "0x12"), Err(Refused::Address(CELL_CONTRACTS + 2)));
        assert_eq!(with(CELL_TOKEN, "usdc"), Err(Refused::Address(CELL_TOKEN)));
        assert!(matches!(with(CELL_NODES, "not-a-node"), Err(Refused::Node(_))));
        assert!(matches!(with(CELL_REST, "http://api.example.org/v2/api"), Err(Refused::Rest(_))), "a REST row is https");
        let op = with(CELL_CHAIN, "10").expect("the OP row by number");
        assert_eq!((op.chain.from_block, op.chain.name.clone()), (k7::NETWORK_OP.lowest_block(), None), "a known chain keeps its own start and name whatever is typed");
    }

    #[test]
    fn the_log_index_cell_follows_the_chain_and_the_nodes_and_an_index_that_is_no_address_is_refused_there() {
        let given = k7::NETWORK_OP.log_indexes.join(" ");
        assert!(!given.is_empty());
        let filled = |chain: &str, nodes: &str| {
            let mut c = sheet();
            c[CELL_CHAIN] = chain.into();
            c[CELL_NODES] = nodes.into();
            index_prefilled(&c)
        };
        assert_eq!(of_preset_cells(&k7::NETWORK_OP)[CELL_INDEXES], given);
        for (chain, nodes, want) in [
            ("10", "", given.as_str()),
            ("10", "https://own.example", given.as_str()),
            ("10", "http://127.0.0.1:1 https://own.example", given.as_str()),
            ("10", "http://127.0.0.1:1", ""),
            ("10", "http://192.168.1.7:8545", ""),
            ("4242", "https://own.example", ""),
            ("", "https://own.example", ""),
        ] {
            assert_eq!(filled(chain, nodes), want, "victim: one on a fork at a known chain number whose logs would come from the real chain: {chain} {nodes}");
        }
        let mut c = of_preset_cells(&k7::NETWORK_OP);
        assert!(!index_by_hand(&mut c, &given));
        c = typed_in(c, CELL_INDEXES, String::new());
        assert!(asked_of(&c).expect("cleared").chain.log_indexes.is_empty(), "victim: one who cleared the index and is still read by it");
        c[CELL_INDEXES] = "https://logs.example/a https://logs.example/a".into();
        assert_eq!(asked_of(&c).expect("one's own").chain.log_indexes, vec!["https://logs.example/a".to_string()]);
        for bad in ["not-a-node", "http://logs.example/a b"] {
            c[CELL_INDEXES] = bad.into();
            assert!(matches!(asked_of(&c), Err(Refused::Index(_))), "{bad}");
        }
    }

    const MINE: &str = "https://logs.mine.example/x";
    const NEAR: &str = "http://127.0.0.1:8545";
    const PUBLIC: &str = "https://own.example";

    fn on_public() -> Vec<String> {
        typed_in(of_preset_cells(&k7::NETWORK_OP), CELL_NODES, PUBLIC.into())
    }

    fn index_typed(cells: Vec<String>, v: &str) -> Vec<String> {
        typed_in(cells, CELL_INDEXES, v.into())
    }

    fn nodes_typed(cells: Vec<String>, v: &str) -> Vec<String> {
        typed_in(cells, CELL_NODES, v.into())
    }

    fn landed(cells: Vec<String>) -> Chain {
        let mut s = Settings::default();
        only(&mut s, factory(&k7::NETWORK_MAINNET));
        put(&mut s, asked_of(&cells).expect("a whole sheet").chain, Measured::default());
        s.chain(10).cloned().expect("added")
    }

    fn later(c: Chain) -> Vec<String> {
        let mut s = Settings::default();
        only(&mut s, Chain { nodes: vec![PUBLIC.to_string()], ..c });
        fill_log_indexes(&mut s);
        s.chain(10).cloned().expect("there").log_indexes
    }

    #[test]
    fn a_preset_index_is_marked_as_one_by_its_address_and_an_empty_cell_says_whether_a_person_emptied_it() {
        let given = k7::NETWORK_OP.log_indexes[0].to_string();
        let on = |c: &Chain, u: &str| crate::chainx::log_index_in_use(c, u);
        let both = landed(nodes_typed(index_typed(on_public(), &format!("{given} {MINE}")), NEAR));
        assert_eq!(both.log_indexes, vec![given.clone(), MINE.to_string()]);
        assert_eq!((both.log_indexes_seeded.clone(), on(&both, &given), on(&both, MINE)), (vec![given.clone()], false, true), "victim: one on a local fork who added an index of their own beside the preset one, the fork's logs asked of the real chain");
        let slashed = landed(index_typed(on_public(), &format!("{given}/")));
        assert_eq!((slashed.log_indexes, slashed.log_indexes_seeded), (vec![given.clone()], vec![given.clone()]), "the same address written with a slash is the preset one");
        let emptied = landed(nodes_typed(index_typed(on_public(), ""), NEAR));
        assert_eq!((emptied.log_indexes.clone(), later(emptied)), (Vec::new(), Vec::new()), "victim: one who cleared the index, whose clearing is undone once the chain reads a public node");
        let followed = landed(nodes_typed(on_public(), NEAR));
        assert_eq!((followed.log_indexes.clone(), followed.log_indexes_seeded.clone()), (Vec::new(), Vec::new()), "nobody cleared it: nothing is noted as given");
        assert_eq!(later(followed), vec![given.clone()], "and it comes back with a public node");
        let cleared = landed(index_typed(on_public(), ""));
        assert_eq!((cleared.log_indexes.clone(), later(cleared)), (Vec::new(), Vec::new()), "one cleared stays cleared");
        let back = index_typed(index_typed(on_public(), ""), &given);
        assert_eq!(nodes_typed(back, NEAR)[CELL_INDEXES], "", "put back as it was, it follows the nodes again");
        let wallet = typed_in(blank_wallet_cells(), CELL_CHAIN, "10".into());
        assert_eq!((wallet.len(), wallet[CELL_INDEXES].as_str()), (WALLET_CELLS, ""), "a wallet sheet has no index");
    }

    #[test]
    fn an_index_of_ones_own_added_where_the_nodes_took_the_preset_one_away_does_not_count_as_clearing_it() {
        let given = k7::NETWORK_OP.log_indexes[0].to_string();
        let mine = landed(index_typed(nodes_typed(on_public(), NEAR), MINE));
        assert_eq!((mine.log_indexes.clone(), mine.log_indexes_seeded.clone()), (vec![MINE.to_string()], Vec::new()));
        assert_eq!(later(mine), vec![MINE.to_string(), given.clone()], "victim: one on a local fork who added an index of their own, whose chain never gets the preset one back on a public node");
        assert_eq!(later(landed(index_typed(index_typed(nodes_typed(on_public(), NEAR), MINE), ""))), vec![given], "a word typed and wiped where nothing was cleared clears nothing");
    }

    #[test]
    fn a_clearing_is_not_forgotten_by_a_word_typed_and_wiped_afterwards() {
        let gone = landed(index_typed(index_typed(nodes_typed(index_typed(on_public(), ""), NEAR), MINE), ""));
        assert_eq!((gone.log_indexes.clone(), later(gone)), (Vec::new(), Vec::new()), "victim: one who cleared the index, whose clearing is undone once the chain reads a public node");
    }

    #[test]
    fn a_clearing_counts_for_the_chain_it_was_made_on() {
        let other = typed_in(index_typed(on_public(), ""), CELL_CHAIN, "1".into());
        assert_eq!(other[CELL_INDEXES], k7::NETWORK_MAINNET.log_indexes[0], "victim: one who corrected the chain number after clearing, the other chain left with no index in sight");
        assert_eq!(typed_in(other, CELL_CHAIN, "10".into())[CELL_INDEXES], "", "the one cleared stays cleared");
    }

    #[test]
    fn a_test_mode_home_adds_a_custom_chain_and_no_main_network_and_a_chain_is_added_once() {
        let mut s = Settings::default();
        only(&mut s, factory(&k7::NETWORK_SEPOLIA));
        assert_eq!(may_add(&s, 4242), Ok(()), "a home on Sepolia made by custom is a home like any");
        assert_eq!(may_add(&s, 11_155_111), Err(Refused::Listed(11_155_111)));
        s.testing = true;
        assert_eq!(may_add(&s, 4242), Ok(()), "victim: one testing on a chain beside the preset test chains, refused for test mode");
        assert_eq!(may_add(&s, 11_155_420), Ok(()), "a preset test chain not yet there is added");
        for c in [1, 10, 8453, 42_161] {
            assert_eq!(may_add(&s, c), Err(Refused::TestMode), "victim: a test home that would send real money on a main network: {c}");
        }
        assert_eq!(may_add(&s, 11_155_111), Err(Refused::Listed(11_155_111)));
    }

    #[test]
    fn a_chain_is_removed_only_when_nothing_holds_it_and_the_reason_is_named() {
        let mut s = Settings::default();
        only(&mut s, factory(&k7::NETWORK_MAINNET));
        let free = Some(Left { orders: 0, selling: 0, owed: Some(false), rotating: false });
        assert_eq!(removable(&s, 1, Here::default(), free), Err(Kept::Only), "the home's one chain is kept, mainnet or not");
        assert_eq!(removable(&s, 4242, Here::default(), free), Err(Kept::NotAdded));
        only(&mut s, custom(4242));
        assert_eq!(removable(&s, 4242, Here::default(), free), Err(Kept::Only), "the home's one chain is kept");
        put(&mut s, factory(&k7::NETWORK_MAINNET), Measured::default());
        assert_eq!(removable(&s, 4242, Here::default(), Some(Left { orders: 2, ..free.unwrap_or_default() })), Err(Kept::Orders(2)), "victim: a buyer with an order not ended on it");
        assert_eq!(removable(&s, 4242, Here::default(), Some(Left { selling: 1, ..free.unwrap_or_default() })), Err(Kept::Selling(1)), "victim: a seller whose link still sells on it");
        assert_eq!(removable(&s, 4242, Here::default(), Some(Left { owed: Some(true), ..free.unwrap_or_default() })), Err(Kept::Owed), "victim: one with money still to claim on it");
        assert_eq!(removable(&s, 4242, Here::default(), Some(Left { owed: None, ..free.unwrap_or_default() })), Err(Kept::Unread), "money not read: cannot be judged");
        assert_eq!(removable(&s, 4242, Here::default(), None), Err(Kept::Unread), "nothing read: cannot be judged");
        assert_eq!(removable(&s, 4242, Here::default(), Some(Left { rotating: true, ..free.unwrap_or_default() })), Err(Kept::Rotating), "victim: one who removes a chain a key rotation stopped on, and then can neither finish it nor name the chain");
        assert_eq!(removable(&s, 4242, Here { flowing: false, unread: false, approved: true }, None), Err(Kept::Approved), "victim: one who removes the chain where an approval to the router is still out, and loses the row that takes it back");
        assert_eq!(removable(&s, 4242, Here { flowing: true, unread: false, approved: false }, None), Err(Kept::Flowing), "victim: one who removes the chain a deposit is still moving to or from, and loses the way to see it arrive; local, so it is said even with the chain unread");
        assert_eq!(removable(&s, 4242, Here { flowing: false, unread: true, approved: false }, free), Err(Kept::Records), "victim: one whose identity settings are on disk but unreadable, with a move or rotation in flight he cannot see");
        assert_eq!(removable(&s, 4242, Here::default(), free), Ok(()));
        assert_eq!(removable(&s, 1, Here::default(), free), Ok(()), "victim: one who added OP and wants the mainnet gone");
        remove(&mut s, 1);
        assert_eq!(home_chain(&s), 4242, "the next chain moves up as the home chain");
        put(&mut s, factory(&k7::NETWORK_MAINNET), Measured::default());
        assert_eq!(s.chains.iter().map(|c| c.chain_id).collect::<Vec<_>>(), vec![4242, 1], "added back, it goes last");
    }

    #[test]
    fn a_home_laid_out_by_the_factory_stands_on_mainnet_then_op_or_on_the_test_chains_when_testing() {
        let mut s = Settings::default();
        only(&mut s, custom(4242));
        assert!(!is_factory_set(&s, false));
        lay_factory(&mut s, false);
        assert_eq!(s.chains.iter().map(|c| (c.chain_id, c.nodes.len())).collect::<Vec<_>>(), vec![(1, 3), (10, 3), (8453, 3)], "a home that already had its own chain is laid trade chains only: no wallet chain added on a second run");
        let mut fresh = Settings::default();
        lay_factory(&mut fresh, false);
        assert_eq!(fresh.chains.iter().map(|c| (c.chain_id, c.nodes.len())).collect::<Vec<_>>(), vec![(1, 3), (10, 3), (8453, 3)], "victim: a new home whose routes land on different chains, or that lacks Base");
        assert_eq!(home_chain(&fresh), 1);
        assert!(is_factory_set(&s, false) && !is_factory_set(&s, true), "the test bit is half of the set");
        assert_eq!(home_chain(&s), 1);
        remove(&mut s, 1);
        put(&mut s, factory(&k7::NETWORK_MAINNET), Measured::default());
        assert!(is_factory_set(&s, false), "victim: one who removed the mainnet and added it back, whose home a second wizard run would turn round");
        lay_factory(&mut s, true);
        assert_eq!(s.chains.iter().map(|c| c.chain_id).collect::<Vec<_>>(), vec![11_155_111, 11_155_420, 84_532]);
        assert!(s.testing && is_factory_set(&s, true));
        for asked in [11_155_111, 11_155_420] {
            let mut t = Settings::default();
            lay(&mut t, Ground::On(asked), true);
            assert_eq!((all_chains(&t), t.testing), (vec![11_155_111, 11_155_420, 84_532], true), "victim: one who named either test chain and got a test home on one of them");
        }
        assert_eq!((Ground::of(None), Ground::of(Some(10))), (Ground::Factory, Ground::On(10)));
    }

    #[test]
    fn a_second_wizard_run_changes_the_trade_chains_only_and_keeps_the_wallet_chains_as_they_stand() {
        let mut s = Settings::default();
        lay_factory(&mut s, false);
        put(&mut s, factory(&k7::NETWORK_ARBITRUM), Measured::default());
        put(&mut s, custom(59_144), Measured { wallet: true, ..Measured::default() });
        assert!(is_factory_set(&s, false), "victim: one who added Arbitrum, whose home a second run would turn round");
        lay_factory(&mut s, false);
        assert_eq!(all_chains(&s), vec![1, 10, 8453, 42_161, 59_144], "victim: one whose own wallet chains are thrown out on a second run");
        lay(&mut s, Ground::On(42_161), false);
        assert_eq!(all_chains(&s), vec![1, 10, 8453, 42_161, 59_144], "a wallet chain is never a home alone");
        lay_factory(&mut s, true);
        assert_eq!(all_chains(&s), vec![11_155_111, 11_155_420, 84_532], "a test home stands on Sepolia, OP Sepolia and Base Sepolia");
    }

    #[test]
    fn the_kind_of_a_chain_is_its_preset_kind_or_the_cell_a_custom_wallet_chain_wrote() {
        let mut s = Settings::default();
        lay_factory(&mut s, false);
        put(&mut s, custom(59_144), Measured { wallet: true, block_ms: Some(2_000), guild_lane: None });
        put(&mut s, custom(4_242), Measured::default());
        assert_eq!((kind_of(&s, 1), kind_of(&s, 10), kind_of(&s, 8453), kind_of(&s, 42_161)), (Kind::Trade, Kind::Trade, Kind::Trade, Kind::Wallet), "the preset rows carry their kind");
        assert_eq!((kind_of(&s, 59_144), kind_of(&s, 4_242)), (Kind::Wallet, Kind::Trade), "a custom chain is a trade chain unless its own cell says wallet");
        assert_eq!((trade_chains(&s), wallet_chains(&s)), (vec![1, 10, 8453, 4_242], vec![59_144]));
        assert_eq!(record(&s, 59_144).map(|r| (r.kind(), r.block_ms(), r.guild_lane())), Some((Kind::Wallet, Some(2_000), false)));
        let mut w = Settings::default();
        only(&mut w, custom(4_242));
        put(&mut w, factory(&k7::NETWORK_ARBITRUM), Measured::default());
        remove(&mut w, 4_242);
        put(&mut w, factory(&k7::NETWORK_OP), Measured::default());
        assert_eq!((all_chains(&w), home_chain(&w)), (vec![42_161, 10], 10), "victim: one whose first trade chain is gone and whose home chain would be Arbitrum");
        assert_eq!(removable(&w, 10, Here::default(), Some(Left { owed: Some(false), ..Left::default() })), Err(Kept::Only), "victim: one left with Arbitrum alone, a home with no chain to sell or buy on");
        assert_eq!(removable(&w, 42_161, Here::default(), None), Ok(()), "a wallet chain is removed with nothing read of orders, sales or money owed");
        assert_eq!(removable(&w, 42_161, Here { flowing: true, ..Here::default() }, None), Err(Kept::Flowing));
        assert_eq!(removable(&w, 42_161, Here { approved: true, ..Here::default() }, None), Err(Kept::Approved));
        assert_eq!(removable(&w, 42_161, Here { unread: true, ..Here::default() }, None), Err(Kept::Records));
        assert!(is_wallet(&w, 42_161) && !is_wallet(&w, 10) && !is_wallet(&w, 8453));
        assert_eq!((wallet_presets_left(&w).iter().map(|n| n.chain_id).collect::<Vec<_>>(), presets_left(&w).iter().map(|n| n.chain_id).collect::<Vec<_>>()), (vec![], vec![1, 8453]), "each sheet offers its own kind not yet added");
        w.testing = true;
        assert!(wallet_presets_left(&w).is_empty() && presets_left(&w).iter().all(|n| n.kind == k7::PresetKind::Test), "a test home is offered no main network");
    }

    #[test]
    fn a_wallet_sheet_wants_no_contracts_and_no_start_block_and_reads_its_coins() {
        let arb = of_wallet_cells(&k7::NETWORK_ARBITRUM);
        assert_eq!(sheet_kind(&arb), Kind::Wallet);
        let a = asked_of(&arb).expect("the Arbitrum sheet");
        assert_eq!((a.kind, a.chain.chain_id, a.chain.nodes.len()), (Kind::Wallet, 42_161, 3), "Arbitrum with its three nodes and its preset coins");
        let mut c = blank_wallet_cells();
        c[CELL_CHAIN] = "59144".into();
        c[CELL_NAME] = "Linea".into();
        assert_eq!(asked_of(&c), Err(Refused::Missing(vec![CELL_NODES, CELL_COINS])), "a custom wallet sheet wants nodes and coins, nothing else");
        c[CELL_NODES] = "http://127.0.0.1:1\nhttp://127.0.0.1:2".into();
        c[CELL_COINS] = "0x00000000000000000000000000000000000000AA\n0x00000000000000000000000000000000000000aa,0x00000000000000000000000000000000000000bb".into();
        let a = asked_of(&c).expect("a whole wallet sheet");
        assert_eq!((a.kind, a.chain.name.clone(), a.coins.len(), a.chain.from_block), (Kind::Wallet, Some("Linea".to_string()), 2, 0), "each coin once");
        c[CELL_COINS] = "usdc".into();
        assert_eq!(asked_of(&c), Err(Refused::Address(CELL_COINS)));
        assert_eq!(sheet_kind(&of_preset_cells(&k7::NETWORK_OP)), Kind::Trade, "the trade sheet stays as it was");
    }

    #[test]
    fn publishing_goes_to_op_when_the_home_has_it_and_the_sheet_offers_the_factory_chains_not_added() {
        let mut s = Settings::default();
        only(&mut s, factory(&k7::NETWORK_MAINNET));
        assert_eq!(publish_chain(&s), 1, "no OP in the home: publish on the home chain");
        assert_eq!(presets_left(&s).iter().map(|n| n.chain_id).collect::<Vec<_>>(), vec![10, 8453], "victim: a home made before OP that cannot add it from a preset");
        put(&mut s, factory(&k7::NETWORK_OP), Measured::default());
        assert_eq!((home_chain(&s), publish_chain(&s)), (1, 10), "victim: a seller whose new goods land on the mainnet's gas when OP is there");
        put(&mut s, factory(&k7::NETWORK_BASE), Measured::default());
        assert!(presets_left(&s).is_empty(), "all three there: the sheet offers custom alone");
        remove(&mut s, 1);
        assert_eq!(presets_left(&s).iter().map(|n| n.chain_id).collect::<Vec<_>>(), vec![1], "victim: one who removed the mainnet and wants it back");
        let mut t = Settings::default();
        lay_factory(&mut t, true);
        assert_eq!((home_chain(&t), publish_chain(&t)), (11_155_111, 11_155_420), "victim: a test seller whose goods go to Sepolia's gas, where a home publishes to the L2");
        assert!(presets_left(&t).is_empty(), "a test home is offered no factory chain");
    }

    #[test]
    fn a_removed_chain_takes_its_cells_and_names_its_rest_services_and_nodes_change_any_chain_of_the_set() {
        let mut s = Settings::default();
        only(&mut s, factory(&k7::NETWORK_MAINNET));
        put(&mut s, Chain { rest: vec!["https://api.example.org/v2/api".into()], ..custom(4242) }, Measured { guild_lane: Some(true), block_ms: Some(2_000), wallet: false });
        assert!(set_nodes(&mut s, 4242, vec!["http://127.0.0.1:9".into()]), "an added chain's nodes change");
        assert!(set_nodes(&mut s, 1, vec!["http://127.0.0.1:8".into()]), "and the home's first chain's");
        assert!(!set_nodes(&mut s, 77, vec!["http://127.0.0.1:7".into()]), "a chain not added is not written");
        let c = s.chain(4242).cloned().expect("added");
        assert_eq!((c.chain_id, c.from_block, c.nodes.clone()), (4242, 40, vec!["http://127.0.0.1:9".to_string()]), "nodes change; the number and the start stay as made");
        let services = take_out(&mut s, 4242);
        assert!(services.len() == 1 && services[0].contains("api.example.org"), "the REST service whose key goes with it: {services:?}");
        assert!(s.chain(4242).is_none() && own(&s).and_then(|v| v.member("4242")).is_none(), "the record and its cells both gone");
        assert!(s.chain(1).is_some(), "the other chain stays");
    }

    #[test]
    fn a_link_opens_on_its_own_chain_only_when_the_home_added_it() {
        let mut s = Settings::default();
        only(&mut s, factory(&k7::NETWORK_MAINNET));
        put(&mut s, factory(&k7::NETWORK_OP), Measured::default());
        assert_eq!((open_on(&s, 1), open_on(&s, 10)), (Ok(()), Ok(())), "a link on any chain of the set opens on that chain");
        assert_eq!(open_on(&s, 11_155_111), Err(Closed::NotAdded(11_155_111)), "victim: a buyer whose link names a chain this home never added");
        let mut t = Settings::default();
        only(&mut t, factory(&k7::NETWORK_SEPOLIA));
        t.testing = true;
        assert_eq!(open_on(&t, 11_155_111), Ok(()));
        assert_eq!(open_on(&t, 1), Err(Closed::TestMode(1)), "a test home stays off the main networks");
        assert_eq!(open_on(&t, 4242), Err(Closed::NotAdded(4242)), "a custom chain not added is named as not added, which a test home may now do");
    }

    #[test]
    fn a_test_home_keeps_its_test_chains_and_its_home_and_names_test_mode_each_time() {
        let mut t = Settings::default();
        lay_factory(&mut t, true);
        let free = Some(Left { orders: 0, selling: 0, owed: Some(false), rotating: false });
        for c in [11_155_111, 11_155_420] {
            assert_eq!(removable(&t, c, Here::default(), free), Err(Kept::TestMode), "victim: one whose test home would lose a chain it can never add back");
            assert_eq!(set_home(&mut t.clone(), c), Err(Unhomed::TestMode));
        }
        assert_eq!(may_add(&t, 1), Err(Refused::TestMode));
        assert_eq!(Kept::TestMode.word(), "test-mode");
        assert_eq!(may_add(&t, 4242), Ok(()));
        put(&mut t, custom(4242), Measured::default());
        assert_eq!(removable(&t, 4242, Here::default(), free), Ok(()), "victim: one who added a custom chain to a test home and cannot take it off");
        assert_eq!(set_home(&mut t.clone(), 4242), Err(Unhomed::TestMode), "the home chain stays a test chain");
        remove(&mut t, 4242);
        assert_eq!(all_chains(&t), vec![11_155_111, 11_155_420, 84_532]);
    }

    #[test]
    fn the_home_chain_is_set_to_a_trade_chain_in_its_place_and_wallet_rows_stay_where_they_were() {
        let mut s = Settings::default();
        lay_factory(&mut s, false);
        assert_eq!(set_home(&mut s, 1), Ok(false), "already the home chain: said done, nothing moves");
        assert_eq!(set_home(&mut s, 10), Ok(true));
        assert_eq!((all_chains(&s), home_chain(&s), publish_chain(&s)), (vec![10, 1, 8453], 10, 10), "victim: one who set OP as home and still had the command line write to the mainnet");
        let mut w = Settings::default();
        only(&mut w, factory(&k7::NETWORK_ARBITRUM));
        put(&mut w, factory(&k7::NETWORK_MAINNET), Measured::default());
        put(&mut w, custom(4242), Measured::default());
        assert_eq!(set_home(&mut w, 4242), Ok(true));
        assert_eq!((all_chains(&w), home_chain(&w)), (vec![42_161, 4242, 1], 4242), "the wallet row keeps its place; the trade chain takes the first trade place");
        assert_eq!(record(&w, 4242).map(|r| r.chain.from_block), Some(40), "a custom chain keeps its cells when it moves");
        assert_eq!(set_home(&mut w, 42_161), Err(Unhomed::Wallet(42_161)), "victim: one whose home chain would be a wallet chain he cannot order on");
        assert_eq!(set_home(&mut w, 77), Err(Unhomed::NotAdded(77)));
        assert_eq!(publish_chain(&w), 4242, "no OP in this home: publishing follows the home chain, as before");
    }

    #[test]
    fn an_old_test_home_on_sepolia_alone_is_filled_with_op_sepolia_and_keeps_its_own_rows() {
        let mut old = Settings::default();
        only(&mut old, Chain { nodes: vec!["http://127.0.0.1:8545".into()], ..factory(&k7::NETWORK_SEPOLIA) });
        old.testing = true;
        assert!(fill_test_set(&mut old), "victim: an old test home that stays on one chain and can never add the second");
        assert_eq!(all_chains(&old), vec![11_155_111, 11_155_420, 84_532]);
        assert_eq!(old.chain(11_155_111).map(|c| c.nodes.clone()), Some(vec!["http://127.0.0.1:8545".to_string()]), "victim: a driver whose Sepolia row points at its own node, flushed back to the factory");
        assert_eq!(old.chain(11_155_420).map(|c| c.nodes.len()), Some(3), "the row filled is the factory's");
        assert!(!fill_test_set(&mut old), "filled once");
        let mut plain = Settings::default();
        only(&mut plain, factory(&k7::NETWORK_SEPOLIA));
        assert!(!fill_test_set(&mut plain) && all_chains(&plain) == vec![11_155_111], "a home on Sepolia not in test mode is not a test home");
        let mut local = Settings::default();
        only(&mut local, custom(31_337));
        local.testing = true;
        assert!(!fill_test_set(&mut local), "victim: a driver's test home on a local chain reading public OP Sepolia nodes");
    }

    #[test]
    fn a_home_still_on_the_nodes_it_was_shipped_with_gains_the_one_that_keeps_old_receipts_once_and_no_other_does() {
        let home = |c: Chain| {
            let mut s = Settings::default();
            only(&mut s, c);
            let _ = fill_log_indexes(&mut s);
            s
        };
        let on = |chain: u64| k7::network_of(chain).expect("a preset");
        for a in eravon_literals::shipped::ADDED {
            assert!(k7::factory_of(&on(a.chain_id)).contains(&a.node), "{}: a new home has it too", a.chain_id);
            let with = |nodes: Vec<&str>| Chain { nodes: nodes.into_iter().map(str::to_string).collect(), ..factory(&on(a.chain_id)) };
            let nodes = |s: &Settings| s.chain(a.chain_id).map(|c| c.nodes.clone()).unwrap_or_default();
            for shipped in a.shipped {
                let mut s = home(with(shipped.to_vec()));
                let mut want: Vec<String> = shipped.iter().map(|x| x.to_string()).collect();
                want.push(a.node.to_string());
                assert_eq!(nodes(&s), want, "victim: one whose home was made before and whose past payments only one node still answers for");
                let kept = s.clone();
                assert!(!fill_log_indexes(&mut s) && format!("{s:?}") == format!("{kept:?}"), "opened again, nothing changes");
                s.chains.iter_mut().for_each(|c| c.nodes.retain(|n| n != a.node));
                assert!(!fill_log_indexes(&mut s) && nodes(&s) == *shipped, "victim: one who removed it and finds it back at each opening");
                let own = "https://own.example/v2/key";
                let mut turned = shipped.to_vec();
                turned.rotate_left(1);
                for changed in [shipped[1..].to_vec(), turned, [shipped.to_vec(), vec![own]].concat(), vec![own]] {
                    if a.shipped.iter().any(|x| **x == changed[..]) {
                        continue;
                    }
                    let s = home(with(changed.clone()));
                    assert_eq!(nodes(&s), changed, "victim: one who chose their own nodes and whose questions go to one they never chose");
                }
                let elsewhere = home(Chain { registry: [0x11; 20], ..with(shipped.to_vec()) });
                assert_eq!(nodes(&elsewhere), *shipped, "a chain on a registry of the owner's own is let be");
            }
        }
    }

    #[test]
    fn a_known_chain_on_the_owners_own_nodes_takes_the_preset_log_index_when_added_and_an_old_home_at_its_next_opening() {
        let index = k7::NETWORK_OP.log_indexes[0].to_string();
        let own = |url: &str| Chain { nodes: vec![url.into()], ..factory(&k7::NETWORK_OP) };
        let indexes = |s: &Settings| s.chain(10).map(|c| c.log_indexes.clone()).unwrap_or_default();
        let added = |url: &str| {
            let mut s = Settings::default();
            only(&mut s, factory(&k7::NETWORK_MAINNET));
            put(&mut s, own(url), Measured::default());
            s
        };
        assert_eq!(indexes(&added("https://own.example/v2/key")), [index.clone()], "victim: one who added a chain by their own node and reads its logs a piece at a time");
        for near in ["http://127.0.0.1:8545", "http://192.168.1.7:8545"] {
            assert!(indexes(&added(near)).is_empty(), "{near}");
        }
        let mut old = added("https://own.example/v2/key");
        for c in old.chains.iter_mut() {
            c.log_indexes.clear();
            c.log_indexes_seeded.clear();
        }
        assert!(fill_log_indexes(&mut old));
        assert_eq!(indexes(&old), [index.clone()], "victim: one whose home was made before this and reads as slowly as it did");
        assert!(!fill_log_indexes(&mut old), "once");
        old.chains.iter_mut().for_each(|c| c.log_indexes.clear());
        assert!(!fill_log_indexes(&mut old) && indexes(&old).is_empty(), "victim: one who removed it and finds it back at each opening");
        let again = old.chain(10).cloned().expect("kept");
        put(&mut old, again, Measured::default());
        assert!(indexes(&old).is_empty(), "nor when the chain is written again");
    }
}
