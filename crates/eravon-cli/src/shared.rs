use eravon_literals::misuse::Misuse;
use eravon_chain::endpoints::Table;
use eravon_chain::transport::Auto;
use eravon_literals::json::Out;
use eravon_standard::call::Call;
use eravon_standard::order::Order;
use eravon_store::vault::Seat;
use eravon_terms as k2;
use eravon_dispute::seal::Held;
use eravon_link as k3;

use crate::fault::{Fault, R};
use crate::home::{self, Ctx, Source};
use crate::answer;

#[derive(Clone)]
pub struct Flags {
    pairs: Vec<(String, String)>,
    pub own_chain: bool,
    pub pick: crate::schema::Pick,
    pub all_kinds: bool,
    pub lays_seat: bool,
    pub web: bool,
}

impl Flags {
    pub fn pairs(&self) -> &[(String, String)] {
        &self.pairs
    }

    pub fn read(args: &[String]) -> Result<Flags, Misuse> {
        Ok(Flags { pairs: eravon_literals::schema::read_pairs(args)?, own_chain: false, pick: crate::schema::Pick::Free, all_kinds: false, lays_seat: false, web: false })
    }

    pub fn clone_with(&self, set: &[(&str, &str)]) -> Flags {
        let mut out = self.clone();
        for (k, v) in set {
            out.pairs.retain(|(a, _)| a != k);
            out.pairs.push((k.to_string(), v.to_string()));
        }
        out
    }

    pub fn drop_key(&mut self, k: &str) {
        self.pairs.retain(|(a, _)| a != k);
    }

    pub fn named(pairs: &[(&str, &str)]) -> Flags {
        let pairs = pairs.iter().map(|(k, v)| (format!("{}{k}", "-".repeat(2)), v.to_string())).collect();
        Flags { pairs, own_chain: false, pick: crate::schema::Pick::Free, all_kinds: false, lays_seat: false, web: false }
    }

    pub fn one(&self, k: &str) -> Option<&str> {
        self.pairs.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
    }
    pub fn many(&self, k: &str) -> Vec<String> {
        self.pairs.iter().filter(|(a, _)| a == k).map(|(_, v)| v.clone()).collect()
    }
    pub fn opt(&self, k: &str) -> Option<String> {
        self.one(k).map(str::to_string)
    }
    pub fn need(&self, k: &str) -> Result<String, Misuse> {
        self.opt(k).ok_or_else(|| Misuse::missing(k))
    }
    pub fn int(&self, k: &str) -> Result<u64, Misuse> {
        let v = self.one(k).ok_or_else(|| Misuse::missing(k))?;
        v.parse().map_err(|_| Misuse::not_int(k, v))
    }
    pub fn int_or(&self, k: &str, d: u64) -> Result<u64, Misuse> {
        match self.one(k) {
            None => Ok(d),
            Some(s) => s.parse().map_err(|_| Misuse::not_int(k, s)),
        }
    }

    pub fn opt_int(&self, k: &str) -> R<Option<u64>> {
        match self.one(k) {
            None => Ok(None),
            Some(v) => v
                .parse()
                .map(Some)
                .map_err(|_| Fault::Arg(format!("{k} 要是十进制整数,给的是 {v:?}"))),
        }
    }
    pub fn flag(&self, k: &str) -> bool {
        self.one(k) == Some("true")
    }
}

pub const CTX_REQUIRED: &[&str] = &["--data", "--now"];

pub fn ctx_musts() -> &'static [&'static str] {
    CTX_REQUIRED
}

pub const E_CHAIN_PICK: &str = crate::deskops::chain::E_CHAIN_PICK;

pub const E_UNCHECKED: &str = "E_UNCHECKED";

pub fn unread_said(chains: &[u64]) -> String {
    format!("这几条链没读成:{}", listed(chains))
}

fn listed(chains: &[u64]) -> String {
    chains.iter().map(u64::to_string).collect::<Vec<_>>().join("、")
}

fn object_chains(c: &Ctx, f: &Flags) -> Vec<u64> {
    let Ok(who) = c.who(f.one("--address")) else { return Vec::new() };
    let Some(instance) = f.one("--instance") else {
        if let Some(text) = f.one("--pack") {
            return home::read_bounded(text).ok().and_then(|b| k3::pack::pack(&b).ok()).map(|pk| vec![pk.chain_id]).unwrap_or_default();
        }
        let Some(id) = f.one("--id") else { return Vec::new() };
        return match c.seat {
            Seat::Buyer => crate::buyer::pack_chain_of_id(c, &who, id).into_iter().collect(),
            Seat::Seller => eravon_watch::order::load(&c.data, &who, id).map(|o| vec![eravon_watch::poll::order_chain(&c.data, &who, &o)]).unwrap_or_default(),
        };
    };
    match c.seat {
        Seat::Buyer => crate::buyer::pack_chains(c, &who, instance),
        Seat::Seller => {
            let mut on = Vec::new();
            for o in eravon_watch::order::all(&c.data, &who).unwrap_or_default().iter().filter(|o| o.instance.eq_ignore_ascii_case(instance)) {
                let ch = eravon_watch::poll::order_chain(&c.data, &who, o);
                if !on.contains(&ch) {
                    on.push(ch);
                }
            }
            on
        }
    }
}

fn stray_token(token: &str, set: &[u64]) -> Fault {
    Fault::Down { layer: "desk", token: E_CHAIN_PICK.into(), why: format!("这枚币 {token} 不在这个家任何一条链的币表里:{};用 --chain 指一条", listed(set)) }
}

fn token_chains(c: &Ctx, token: &str) -> Vec<u64> {
    let rows = eravon_vault::tokens::list(&c.data);
    c.chains.iter().copied().filter(|ch| eravon_vault::tokens::find(&rows, *ch, token).is_some()).collect()
}

fn link_chain(text: &str) -> R<u64> {
    let bytes = match home::read_bounded(text) {
        Ok(b) => match k3::settle::settle(&b) {
            Ok(st) => return Ok(st.chain_id),
            Err(_) => b,
        },
        Err(_) => k3::transport::decode_link(crate::deskops::launch::split(text.trim()).link.as_bytes()).map_err(Fault::from)?.0,
    };
    Ok(k3::link::link(&bytes).map_err(Fault::from)?.chain_id)
}

pub fn wallet_closed(home: &eravon_vault::settings::Settings, chain: u64) -> R<()> {
    if !eravon_vault::chains::is_wallet(home, chain) {
        return Ok(());
    }
    Err(wallet_said(chain))
}

pub fn wallet_said(chain: u64) -> Fault {
    let said = eravon_literals::constants::network_of(chain).map_or_else(|| format!("链 {chain}"), |n| format!("{} (链 {chain})", n.name));
    Fault::Down { layer: "desk", token: crate::deskops::chain::E_WALLET_CHAIN.into(), why: format!("{said}是钱包链:钱包链只有钱包功能,不能发布商品与下单") }
}

pub fn trade_closed(c: &Ctx, chain: u64) -> R<()> {
    if c.chains.contains(&chain) && !c.trade.contains(&chain) {
        return Err(wallet_said(chain));
    }
    Ok(())
}

pub fn link_closed(chain: u64, closed: eravon_vault::chains::Closed) -> Fault {
    let said = match eravon_literals::constants::network_of(chain) {
        Some(n) => format!("{} (链 {chain})", n.name),
        None => format!("链 {chain}"),
    };
    match closed {
        eravon_vault::chains::Closed::NotAdded(_) => Fault::Down { layer: "desk", token: crate::deskops::chain::E_CHAIN_NOT_ADDED.into(), why: format!("这条链接在{said},这个家没添过它:先用 chain-add 添这条链") },
        eravon_vault::chains::Closed::TestMode(_) => Fault::Down { layer: "desk", token: crate::deskops::chain::E_TEST_MODE_FIXED.into(), why: format!("这条链接在{said},是正式网络,测试模式的家不能添加正式网络") },
    }
}

fn link_pick(c: &mut Ctx, f: &Flags) -> R<()> {
    let Some(text) = f.one("--link").or_else(|| f.one("--settle")) else { return Ok(()) };
    if f.web {
        return Ok(());
    }
    crate::deskops::launch::not_order(text)?;
    crate::deskops::web::not_web(text)?;
    let Ok(chain) = link_chain(text) else { return Ok(()) };
    if let Some(a) = c.asked.filter(|a| *a != chain) {
        return Err(Fault::Down { layer: "desk", token: E_CHAIN_PICK.into(), why: format!("这条链接在链 {chain},--chain 给的是 {a}") });
    }
    if let Some(home) = c.who(f.one("--address")).ok().and_then(|w| eravon_vault::store::home_settings(&c.data, &w).ok().flatten()) {
        wallet_closed(&home, chain)?;
        eravon_vault::chains::open_on(&home, chain).map_err(|x| link_closed(chain, x))?;
    }
    c.stand_on(chain);
    Ok(())
}

pub fn picked(c: &mut Ctx, f: &Flags) -> R<Option<Vec<u64>>> {
    if let Some(a) = c.asked.filter(|_| !f.all_kinds && f.pick != crate::schema::Pick::Free) {
        trade_closed(c, a)?;
    }
    if f.pick == crate::schema::Pick::Link {
        link_pick(c, f)?;
        return Ok(None);
    }
    if f.pick == crate::schema::Pick::Object {
        if let Some(a) = c.asked {
            let on = object_chains(c, f);
            if !on.is_empty() && !on.contains(&a) {
                return Err(Fault::Down { layer: "desk", token: E_CHAIN_PICK.into(), why: format!("这一单在链 {},--chain 给的是 {a}", listed(&on)) });
            }
        }
    }
    let set: Vec<u64> = if f.all_kinds { c.chains.clone() } else { c.trade.clone() };
    if c.asked.is_some() || set.len() < 2 {
        if c.asked.is_none() {
            if let [one] = set.as_slice() {
                c.stand_on(*one);
            }
        }
        return Ok(None);
    }
    match f.pick {
        crate::schema::Pick::Free | crate::schema::Pick::Link => Ok(None),
        crate::schema::Pick::Whole => match f.one("--token") {
            Some(token) if !token_chains(c, token).iter().any(|x| set.contains(x)) => Err(stray_token(token, &set)),
            _ => Ok(None),
        },
        crate::schema::Pick::List => match f.one("--token") {
            None => Ok(Some(set)),
            Some(token) => match token_chains(c, token).into_iter().filter(|x| set.contains(x)).collect::<Vec<_>>().as_slice() {
                [] => Err(stray_token(token, &set)),
                [one] => {
                    c.stand_on(*one);
                    Ok(None)
                }
                many => Ok(Some(many.to_vec())),
            },
        },
        crate::schema::Pick::Write => Err(Fault::Down { layer: "desk", token: E_CHAIN_PICK.into(), why: format!("这个家有几条链:{};用 --chain 指一条", listed(&set)) }),
        crate::schema::Pick::Object => match object_chains(c, f).as_slice() {
            [] => Ok(None),
            [one] => {
                c.stand_on(*one);
                Ok(None)
            }
            many => Err(Fault::Down { layer: "desk", token: E_CHAIN_PICK.into(), why: format!("这一单在几条链上都有记录:{};用 --chain 指一条", listed(many)) }),
        },
    }
}

pub fn unadded(seat: Seat, f: &Flags, asked: Option<u64>, here: &[u64]) -> Option<Fault> {
    let asked = asked?;
    if f.own_chain || f.lays_seat || here.is_empty() || here.contains(&asked) || asked == eravon_chain::seam::BENCH_CHAIN_ID || !f.many("--endpoint").is_empty() || f.one("--table").is_some() {
        return None;
    }
    let seat = match seat {
        Seat::Buyer => crate::seam::SEAT_BUYER,
        Seat::Seller => crate::seam::SEAT_SELLER,
    };
    Some(crate::deskwire::not_added(seat, asked, here))
}

pub fn per_chain(c: &mut Ctx, f: &Flags, g: impl Fn(&Ctx, &Flags) -> R<Out>) -> Out {
    let said = |c: &Ctx, r: R<Out>| r.unwrap_or_else(|e| answer::refuse(&c.why_locked(e)));
    if let Some(e) = unadded(c.seat, f, c.asked, &c.chains) {
        return said(c, Err(e));
    }
    let chains = match picked(c, f) {
        Err(e) => return said(c, Err(e)),
        Ok(None) => return said(c, g(c, f)),
        Ok(Some(chains)) => chains,
    };
    let answers = chains
        .into_iter()
        .map(|ch| {
            c.stand_on(ch);
            (ch, said(c, g(c, f)))
        })
        .collect();
    chains_said(answers)
}

pub fn read_per_chain(c: &mut Ctx, f: &Flags, g: fn(&Ctx, &Flags) -> R<Out>) -> Out {
    let chains = match unadded(c.seat, f, c.asked, &c.chains) {
        Some(_) => None,
        None => picked(c, f).ok().flatten().filter(|p| p.len() > 1),
    };
    let Some(each) = chains.and_then(|p| p.into_iter().map(|ch| c.beside(ch)).collect::<Option<Vec<Ctx>>>()) else { return per_chain(c, f, g) };
    let f = f.clone();
    chains_said(eravon_chain::read::side_by_side(each, move |c| (c.chain, g(&c, &f).unwrap_or_else(|e| answer::refuse(&c.why_locked(e))))))
}

fn chains_said(answers: Vec<(u64, Out)>) -> Out {
    let mut rows = Vec::new();
    let mut unread = Vec::new();
    for (ch, v) in answers {
        if !matches!(&v, Out::O(m) if m.iter().any(|(k, x)| *k == "ok" && matches!(x, Out::B(true)))) {
            unread.push(ch);
        }
        rows.push(Out::O(vec![("answer", v), ("chainId", Out::N(ch))]));
    }
    let m = vec![("chains", Out::A(rows))];
    if unread.is_empty() {
        return answer::ok(m);
    }
    answer::refused(E_UNCHECKED, unread_said(&unread), m)
}

pub fn ctx(f: &Flags, seat: Seat) -> Result<Ctx, Misuse> {
    let (data, now) = ctx_shape(f)?;
    let mut c = home::open_ctx(data, now, f.opt("--writer").unwrap_or_else(|| "eravon".to_string()), seat, f.one("--passcode"));
    let who = c.who(f.one("--address")).ok();
    c.settle_chain(f.opt_int("--chain").ok().flatten(), f.own_chain, who.as_deref());
    Ok(c)
}

pub fn ctx_shape(f: &Flags) -> Result<(String, u64), Misuse> {
    Ok((f.need(CTX_REQUIRED[0])?, f.int(CTX_REQUIRED[1])?))
}


#[derive(Clone)]
pub struct Wire {
    pub t: Auto,
    pub table: Table,
    pub source: Source,
    pub chain_id: u64,
    pub logic: String,
    pub registries: Vec<String>,
}

impl Wire {
    pub fn rows(&self) -> Vec<(&'static str, Out)> {
        vec![
            ("endpointCount", Out::N(self.table.list.len() as u64)),
            ("endpointSource", Out::S(self.source.word().to_string())),
        ]
    }
}

pub fn route(f: &Flags, ctx: &Ctx, who: Option<&str>) -> eravon_goods::company::Route {
    wire(f, ctx, who).map(|w| (w.t, w.table)).map_err(|e| (e.name().to_string(), e.detail()))
}

pub fn route_on(f: &Flags, ctx: &Ctx, who: Option<&str>, chain: u64) -> eravon_goods::company::Route {
    wire_on(f, ctx, who, chain).map(|w| (w.t, w.table)).map_err(|e| (e.name().to_string(), e.detail()))
}

pub fn payout_flag(f: &Flags, default: &str) -> R<String> {
    match f.opt("--payout") {
        Some(x) => eravon_vault::payout::accept(x.trim()).map_err(home::down),
        None => Ok(default.to_string()),
    }
}

pub fn send_plan(token: Option<&str>, amount: Option<&str>, to: &str) -> Result<String, (String, String)> {
    let v = |e: eravon_vault::vfault::Fault| (e.name().to_string(), e.detail());
    let to = eravon_vault::payout::accept(to.trim()).map_err(v)?;
    if let Some(t) = token {
        eravon_vault::payout::accept(t.trim()).map_err(v)?;
    }
    if let Some(x) = amount {
        match eravon_literals::units::units_of(x, 0) {
            Ok(_) | Err(eravon_literals::units::AMOUNT_TOO_PRECISE) => {}
            Err(name) => return Err((name.to_string(), format!("金额 {x:?} 的形不合"))),
        }
    }
    Ok(to)
}

pub fn send_amount(v: &k2::u256::U256, shown: &str) -> Result<(), (String, String)> {
    if v.is_zero() {
        return Err(("E_P7_AMOUNT".into(), format!("金额 {shown:?} 是零,没有可转的")));
    }
    Ok(())
}

pub fn advance_gate(f: &Flags, c: &Ctx, instance: &str, case_id: &[u8; 32], seat: u64) -> R<()> {
    let down = |token: &str, why: String| Fault::Down { layer: "watch", token: token.to_string(), why };
    let who = c.who(f.one("--address"))?;
    let w = wire(f, c, Some(&who))?;
    let ww = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    let due = eravon_watch::pool::advance_due(&ww, instance, case_id, seat).map_err(|(n, d)| down(&n, d))?;
    if !due.moves() {
        return Err(down(eravon_watch::pool::ADVANCE_NOT_DUE, eravon_watch::pool::ADVANCE_NOT_DUE_SAYS.to_string()));
    }
    Ok(())
}

pub fn redraw_lists(f: &Flags, w: &Wire, instance: &str) -> R<(Vec<String>, Vec<[u8; 32]>)> {
    let down = |token: &str, why: String| Fault::Down { layer: "watch", token: token.to_string(), why };
    let ww = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    let (members, hashes) = eravon_watch::pool::draw_lists(&ww, instance)
        .map_err(|(n, d)| down(&n, d))?
        .ok_or_else(|| down("E_DISPUTE_DRAW_NOT_DUE", format!("{instance} 没有待抽的签,或抽签那一块还没过")))?;
    let given_members = f.many("--member");
    let given_hashes = f.many("--amanah");
    if given_members.is_empty() && given_hashes.is_empty() {
        return Ok((members, hashes));
    }
    let mut typed = Vec::new();
    for h in &given_hashes {
        typed.push(eravon_standard::order::b32_of("--amanah", h)?);
    }
    let same_members = given_members.len() == members.len() && given_members.iter().zip(&members).all(|(a, b)| a.eq_ignore_ascii_case(b));
    if !same_members || typed != hashes {
        return Err(down("E_DISPUTE_DRAW_GIVEN", format!("给的 --member/--amanah 不是这一单冻结的名单({} 人)", members.len())));
    }
    Ok((members, hashes))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leaves {
    Can,
    Cannot,
    Unread,
}

pub fn former_leaves<E>(w: &Wire, token: Option<&str>, held: &Result<String, E>) -> Leaves {
    match held {
        Err(_) => Leaves::Unread,
        Ok(x) if x == "0" => Leaves::Cannot,
        Ok(_) if token.is_some() => Leaves::Can,
        Ok(x) => match more_than_dust(w, x) {
            Some(true) => Leaves::Can,
            Some(false) => Leaves::Cannot,
            None => Leaves::Unread,
        },
    }
}

const PLAIN_TRANSFER_GAS: u64 = 21_000;

const NOWHERE: &str = "0x0000000000000000000000000000000000000001";

fn more_than_dust(w: &Wire, have: &str) -> Option<bool> {
    let base = eravon_chain::clock::base_fee(&w.t, &w.table);
    let widest = k2::u256::U256::from_u64(u64::MAX).to_be();
    let amount = k2::u256::U256::from_dec(&u128::MAX.to_string())?.to_be();
    let gas = eravon_chain::send::limit_for(PLAIN_TRANSFER_GAS);
    let l1 = crate::send::l1_draft(w.chain_id, &widest, &widest, gas, NOWHERE, &amount, &[]).and_then(|d| crate::send::l1_fee(w, eravon_chain::seam::TAG_LATEST, &d));
    let fees = eravon_chain::gas::Fees::of(Some(u128::from(base?)), None);
    let wide = k2::u256::U256::from_dec(&fees.cap)?.mul_wide(&k2::u256::U256::from_u64(gas));
    let (fee, over) = k2::u256::U256([wide.0[0], wide.0[1], wide.0[2], wide.0[3]]).overflowing_add(&k2::u256::U256::from_be(&l1.ok()?));
    Some(!over && k2::u256::U256::from_dec(have)?.cmp_u(&fee) == std::cmp::Ordering::Greater)
}

pub fn wire(f: &Flags, ctx: &Ctx, who: Option<&str>) -> R<Wire> {
    wire_at(f, ctx, who, ctx.nodes_on, ctx.chain)
}

pub fn no_nodes(f: &Flags, ctx: &Ctx, who: &str) -> R<bool> {
    if !f.many("--endpoint").is_empty() || f.one("--table").is_some() {
        return Ok(false);
    }
    Ok(crate::home::or_missing(eravon_vault::store::endpoints(&ctx.data, who, ctx.nodes_on).map_err(Fault::from))?.is_empty())
}

pub fn no_nodes_said(chain: u64) -> crate::deskops::said::Said {
    let detail = crate::out::pick(format!("链 {chain} 没有节点,列的是本机已有的单"), format!("Chain {chain} has no nodes; the orders listed are the ones on this machine"));
    crate::deskops::said::Said::bad(eravon_watch::E_NO_ENDPOINT, detail)
}

pub fn unread_wire() -> Vec<(&'static str, Out)> {
    vec![("endpointCount", Out::N(0)), ("endpointSource", Out::S(crate::home::Source::Identity.word().to_string()))]
}

pub fn wire_on(f: &Flags, ctx: &Ctx, who: Option<&str>, chain: u64) -> R<Wire> {
    wire_at(f, ctx, who, chain, chain)
}

pub fn log_indexes_given(f: &Flags, chain: u64) -> R<eravon_chain::table::Indexes> {
    let mut nodes: Vec<(u64, String)> = Vec::new();
    for given in f.many("--log-index") {
        let (c, url) = match given.split_once('=') {
            Some((c, u)) if c.trim().parse::<u64>().is_ok() => (c.trim().parse::<u64>().unwrap_or(chain), u.trim().to_string()),
            _ => (chain, given.trim().to_string()),
        };
        if eravon_chain::seam::parse_url(&url).is_err() || eravon_chain::rest::of_lane(&url).is_some() {
            return Err(Fault::Arg(format!("--log-index 要是一个节点地址(给了 {} 字节)", url.len())));
        }
        if !nodes.iter().any(|(x, u)| *x == c && *u == url) {
            nodes.push((c, url));
        }
    }
    Ok(eravon_chain::table::Indexes { nodes, seeded: Vec::new() })
}

pub fn nodes_given(f: &Flags) -> (Vec<String>, Option<&str>) {
    (f.many("--endpoint"), f.one("--table"))
}

fn wire_at(f: &Flags, ctx: &Ctx, who: Option<&str>, nodes_on: u64, chain_id: u64) -> R<Wire> {
    let (inline, file) = nodes_given(f);
    let nodes = match who {
        Some(a) if inline.is_empty() && file.is_none() => Some(crate::home::or_missing(eravon_vault::store::endpoints(&ctx.data, a, nodes_on).map_err(Fault::from))?),
        _ => None,
    };
    let pinned = ctx.asked.filter(|c| *c == chain_id && eravon_literals::constants::network_of(*c).is_some());
    let (table, source) = home::table(nodes_on, pinned, &inline, file, nodes.as_deref())?;
    if let Some(a) = who {
        let kept = eravon_vault::store::indexes(&ctx.data, a);
        eravon_send::node::read_index_table_by_default(eravon_send::node::IndexTable { nodes: kept.nodes, seeded: kept.seeded });
    }
    let table = match (source, who) {
        (home::Source::Identity, Some(a)) => table.with_facts(crate::home::or_missing(eravon_vault::store::reach(&ctx.data, a, nodes_on).map(|x| x.1).map_err(Fault::from))?).with_kin(eravon_vault::store::kin(&ctx.data, a)).with_indexes(eravon_vault::store::indexes(&ctx.data, a)),
        (_, Some(a)) => table.with_kin(eravon_vault::store::kin(&ctx.data, a)).with_indexes(eravon_vault::store::indexes(&ctx.data, a)),
        _ => table,
    };
    let table = table.and_indexes(log_indexes_given(f, chain_id)?);
    home::keep_bare_reads(&ctx.data);
    let t = home::transport(f.one("--roots"), f.one("--proxy"), source == home::Source::Identity)?;
    if source == home::Source::Identity && f.opt_int("--chain")?.is_some_and(|c| eravon_literals::constants::network_of(c).is_none()) {
        eravon_chain::read::chain_guard(&t, &table, chain_id)?;
    }
    Ok(Wire { t, table, source, chain_id, logic: home::logic(f.one("--logic")), registries: f.many("--registry") })
}

pub fn evidence_built(c: &Ctx, f: &Flags, who: &str, party: &str, instance: &str, case_id: &str, w: &Wire) -> R<Option<eravon_dispute::evidence::Evidence>> {
    let (drop, kit) = (f.opt("--manifest-dir"), f.opt("--kit"));
    if drop.is_none() && kit.is_none() {
        return Ok(None);
    }
    if f.opt("--manifest").is_some() || f.opt("--manifest-file").is_some() {
        return Err(Fault::Arg("证据清单要么由 --manifest-dir/--kit 现建,要么由 --manifest/--manifest-file 给现成的,只取一种".into()));
    }
    let (home, machine) = evidence_places(c, f, who, kit.is_some())?;
    let drop = drop.map(|p| whole_place(&p));
    let s6 = |(token, why): (String, String)| Fault::Down { layer: "S6", token, why };
    let (items, origins) = eravon_dispute::evidence::items(&home, machine.as_deref(), kit.as_deref(), drop.as_deref()).map_err(s6)?;
    let note = f.opt("--note").filter(|n| !n.trim().is_empty());
    eravon_dispute::evidence::sheet_for(items, origins, &party.to_ascii_lowercase(), &instance.to_ascii_lowercase(), &case_id.to_ascii_lowercase(), w.chain_id, &w.logic, note).map(Some).map_err(s6)
}

fn judge_pick_of(c: &Ctx, f: &Flags, who: &str, judge: &str) -> Result<eravon_dispute::seal::Pick, (String, String)> {
    let w = wire(f, c, Some(who)).map_err(|e| (e.name().to_string(), e.detail()))?;
    let cw = eravon_cands::wire::Wire::on(&route(f, c, Some(who)), &w.registries, c.now).map_err(|a| (a.name().to_string(), a.detail()))?;
    Ok(crate::deskops::seal::read(&cw, judge, "", true).map_err(|n| (n.name.to_string(), n.detail()))?.pick.unwrap_or(eravon_dispute::seal::Pick::Unread))
}

fn judge_pick_here(c: &Ctx, f: &Flags, who: &str, instance: &str, case_id: &str) -> Option<eravon_dispute::seal::Pick> {
    let w = wire(f, c, Some(who)).ok()?;
    let dw = eravon_dispute::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    let view = eravon_dispute::view::case(&dw, instance, case_id, 0).ok()?;
    judge_pick_of(c, f, who, &view.judge).ok()
}

fn deliver_now(c: &Ctx, f: &Flags, who: &str, staged: &mut eravon_dispute::outbox::Staged) -> Option<()> {
    let set = eravon_vault::store::read_global(&c.data).ok()?.post.filter(|p| p.on)?;
    let at = eravon_dispute::outbox::stations(set.inbox, set.files);
    let session = c.session(None).ok()?;
    let keys = eravon_dispute::outbox::keys_of(&session);
    let w = wire(f, c, Some(who)).ok()?;
    let dw = eravon_dispute::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    let mine = eravon_vault::store::keys_of(&c.data, who).unwrap_or_else(|_| vec![who.to_ascii_lowercase()]);
    let pick = |j: &str| judge_pick_of(c, f, who, j);
    eravon_dispute::outbox::tick_one(&c.data, &c.writer, c.now, who, &keys, &dw, &at, staged, &mine, &pick).ok()
}

pub fn evidence_staged(c: &Ctx, f: &Flags, w: &Wire, l: &Lodge<'_>, tx: Option<&str>, held: &Result<Held, eravon_dispute::Why>) -> (&'static str, Out) {
    let (who, messages, case_id) = (l.who, l.messages, eravon_standard::order::hex_of(&l.case_id));
    let mut s = held.as_ref().map_err(Clone::clone).and_then(|h| {
        let pick = judge_pick_here(c, f, who, l.instance, &case_id);
        let kept = eravon_dispute::outbox::submit(&c.data, &c.writer, c.now, who, l.instance, w.chain_id, &case_id, h, pick.as_ref().map(std::slice::from_ref));
        match tx {
            Some(tx) => eravon_dispute::outbox::after_send(tx, kept),
            None => kept,
        }
    });
    if messages > 0
        && let Ok(st) = s.as_mut()
        && eravon_dispute::outbox::counted(&c.data, &c.writer, c.now, who, &st.id, messages).is_ok()
    {
        st.messages = messages;
    }
    if f.opt_int("--wait").ok().flatten().is_some_and(|n| n > 0)
        && let Ok(st) = s.as_mut()
    {
        let _ = deliver_now(c, f, who, st);
    }
    ("outbox", eravon_dispute::outbox::rows(&s))
}

pub fn staged_answer(layer: &'static str, mut m: Vec<(&'static str, Out)>) -> Out {
    m.retain(|(k, _)| *k != "ok");
    let member = |o: &Out, k: &str| match o {
        Out::O(f) => f.iter().find(|(x, _)| *x == k).map(|(_, v)| v.clone()),
        _ => None,
    };
    let text = |o: Option<Out>| match o {
        Some(Out::S(s)) => s,
        _ => String::new(),
    };
    let refused = m.iter().find(|(k, _)| *k == "outbox").and_then(|(_, o)| member(o, "refused")).map(|r| (text(member(&r, "name")), text(member(&r, "detail"))));
    match refused {
        Some((name, detail)) => answer::undone(layer, &[("outbox".to_string(), name, detail)], m),
        None => answer::ok(m),
    }
}

pub struct Lodge<'a> {
    pub who: &'a str,
    pub instance: &'a str,
    pub case_id: [u8; 32],
    pub ev: &'a eravon_dispute::evidence::Evidence,
    pub messages: u64,
}

pub type Sender<'a> = &'a mut dyn FnMut(&Call) -> Result<String, (String, String)>;

pub enum Via<'a> {
    Cli,
    Given(Sender<'a>),
}

pub fn evidence_commit(c: &Ctx, f: &Flags, w: &Wire, l: &Lodge<'_>, via: Via<'_>) -> R<Out> {
    let given = matches!(via, Via::Given(_));
    let held = eravon_dispute::seal::held(&l.ev.origins, &l.ev.bytes);
    if (given || crate::send::asked(f)) && crate::company::asked(f).is_none() {
        if let Some(done) = lodged_before(c, f, w, l, &held)? {
            return Ok(done);
        }
    }
    let held = held.map_err(|(token, why)| Fault::Down { layer: "S6", token, why })?;
    match (via, c.seat) {
        (Via::Cli, Seat::Buyer) => crate::buyer::commit_lodged(c, f, w, l, held),
        (Via::Cli, Seat::Seller) => crate::seller::commit_lodged(c, f, w, l, held),
        (Via::Given(send), seat) => commit_given(c, f, w, l, held, seat, send),
    }
}

pub const E_LOCAL_AFTER_SEND: &str = "E_LOCAL_AFTER_SEND";

pub fn evidence_kept_name(tx: &str) -> String {
    format!("evidence-{}.json", &tx.trim_start_matches("0x")[..8.min(tx.len().saturating_sub(2))])
}

struct GivenPost<'a, 'b> {
    send: &'b mut Sender<'a>,
    from: &'b str,
}

impl eravon_watch::send::Post for GivenPost<'_, '_> {
    fn from(&self) -> Option<String> {
        Some(self.from.to_string())
    }
    fn post(&mut self, call: &Call) -> Result<String, eravon_watch::Why> {
        (self.send)(call)
    }
    fn broadcast(&self) -> Option<(String, eravon_watch::order::Broadcast)> {
        None
    }
    fn resend(&mut self, call: &Call, _at: &eravon_watch::order::Broadcast) -> Result<String, eravon_watch::Why> {
        (self.send)(call)
    }
}

fn commit_given(c: &Ctx, f: &Flags, w: &Wire, l: &Lodge<'_>, held: Held, seat: eravon_store::vault::Seat, mut send: Sender<'_>) -> R<Out> {
    let s6 = |(token, why): (String, String)| Fault::Down { layer: "S6", token, why };
    let case = eravon_standard::order::hex_of(&l.case_id);
    let tx = match seat {
        Seat::Buyer => {
            eravon_standard::chain::code_matches(&w.t, &w.table, l.instance, &w.logic)?;
            let call = eravon_standard::call::Action::Commit { case_id: l.case_id, manifest: l.ev.manifest }.call(l.instance)?;
            let tx = send(&call).map_err(s6)?;
            let kept = crate::buyer::keep_evidence(c, l.who, l.instance, &case, &evidence_kept_name(&tx), l.ev.bytes.clone());
            eravon_watch::send::after_send(tx, kept.map_err(|e| (e.name().to_string(), e.detail()))).map_err(s6)?
        }
        Seat::Seller => {
            let o = crate::seller::order_at(c, l.who, l.instance, None, &case)?;
            let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
            let mut p = GivenPost { send: &mut send, from: l.who };
            eravon_dispute::evidence::commit(&c.data, &c.writer, c.now, l.who, &sw, &o, l.ev, &mut p).map_err(s6)?
        }
    };
    let staged = evidence_staged(c, f, w, l, Some(&tx), &Ok(held));
    let mut m = vec![("action", Out::S("commit".into())), ("instance", Out::S(l.instance.to_string())), ("txHash", Out::S(tx)), staged];
    m.extend(evidence_rows(l.ev));
    Ok(staged_answer("S6", m))
}

fn lodged_before(c: &Ctx, f: &Flags, w: &Wire, l: &Lodge<'_>, held: &Result<Held, eravon_dispute::Why>) -> R<Option<Out>> {
    let manifest = eravon_standard::order::hex_of(&l.ev.manifest);
    let dw = eravon_dispute::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    let mine = eravon_vault::store::keys_of(&c.data, l.who).unwrap_or_else(|_| vec![l.who.to_ascii_lowercase()]);
    let Some(tx) = eravon_dispute::view::committed_by(&dw, l.instance, &manifest, &mine).map_err(|(token, why)| Fault::Down { layer: "S6", token, why })? else { return Ok(None) };
    Ok(Some(evidence_already(c, f, w, l, tx, held)))
}

pub fn evidence_already(c: &Ctx, f: &Flags, w: &Wire, l: &Lodge<'_>, tx: String, held: &Result<Held, eravon_dispute::Why>) -> Out {
    let id = eravon_dispute::outbox::record_id(l.instance, &eravon_standard::order::hex_of(&l.ev.manifest));
    let there = eravon_dispute::outbox::list(&c.data, l.who).ok().and_then(|v| v.into_iter().find(|s| s.id == id && matches!(s.state.as_str(), eravon_dispute::outbox::DELIVERED | eravon_dispute::outbox::RECEIVED)));
    let staged = match there {
        Some(s) => ("outbox", eravon_dispute::outbox::rows(&Ok(s))),
        None => evidence_staged(c, f, w, l, Some(&tx), held),
    };
    let mut m = vec![("action", Out::S("commit".into())), ("already", Out::B(true)), ("instance", Out::S(l.instance.to_string())), ("txHash", Out::S(tx)), staged];
    m.extend(evidence_rows(l.ev));
    staged_answer("S6", m)
}

pub fn commit_in_flight(w: &Wire, who: &str, secret: &[u8; 32], instance: &str, case_id: &[u8; 32], wanted: &dyn Fn(&str) -> bool) -> R<Option<(String, String)>> {
    use crate::deskops::direct::{self, Checked};
    let no = |n: crate::deskops::No| Fault::Down { layer: "S4", token: n.name.to_string(), why: n.detail() };
    let machine = eravon_store::writer::machine_dir().map_err(|e| Fault::Io(e.detail()))?;
    for d in direct::open(who, secret).map_err(no)? {
        let Some(call) = direct::call_of(&machine, std::path::Path::new(&d.dir)).filter(|x| direct::judges_on(&d, w.chain_id, false) && x.to.eq_ignore_ascii_case(instance)) else { continue };
        let Some(manifest) = call.data.len().checked_sub(32).and_then(|i| <[u8; 32]>::try_from(&call.data[i..]).ok()) else { continue };
        let named = eravon_standard::order::hex_of(&manifest);
        let ours = eravon_standard::call::Action::Commit { case_id: *case_id, manifest }.call(instance)?;
        if !wanted(&named) || ours.data != call.data {
            continue;
        }
        if let Checked::Pending(tx) | Checked::Done { tx, status: 1, .. } = direct::check(w, &d, secret, false).map_err(no)? {
            return Ok(Some((named, tx)));
        }
    }
    Ok(None)
}

pub fn evidence_places(c: &Ctx, f: &Flags, who: &str, kit: bool) -> R<(String, Option<String>)> {
    if !kit {
        return Ok((String::new(), None));
    }
    let (linked, dir) = crate::deskops::network::zikaron_of(&c.data, who)?;
    if !linked {
        return Err(Fault::Down { layer: "S9", token: crate::deskops::network::ZK_OFF.to_string(), why: "这一身份的设置里关了「连接 ZIKARON」,不探".into() });
    }
    let home = f.opt("--home").ok_or_else(|| Fault::Arg("要 --home".into()))?;
    let machine = f.opt("--machine").or(Some(dir).filter(|d| !d.trim().is_empty()));
    Ok((home, machine))
}

pub fn evidence_rows(ev: &eravon_dispute::evidence::Evidence) -> Vec<(&'static str, Out)> {
    vec![("files", Out::A(ev.files.iter().map(|(n, _)| Out::S(n.clone())).collect())), ("manifest", Out::S(eravon_standard::order::hex_of(&ev.manifest)))]
}

pub fn whole_place(p: &str) -> String {
    match std::fs::canonicalize(p) {
        Ok(x) => x.display().to_string(),
        Err(_) => std::path::absolute(p).map(|x| x.display().to_string()).unwrap_or_else(|_| p.to_string()),
    }
}

pub fn evidence_arg(f: &Flags) -> R<([u8; 32], Option<Vec<u8>>)> {
    let given = f.opt("--manifest").map(|m| eravon_standard::order::b32_of("--manifest", &m)).transpose()?;
    let Some(path) = f.opt("--manifest-file") else {
        return Ok((given.ok_or_else(|| Fault::Arg("要 --manifest 或 --manifest-file".into()))?, None));
    };
    let bytes = home::read_bounded(&path)?;
    let at = eravon_evidence::sheet::manifest(&bytes).map_err(|e| Fault::Arg(format!("--manifest-file 那一份不是正典的证据清单:{e:?}")))?;
    if let Some(m) = given.filter(|m| *m != at) {
        return Err(Fault::Arg(format!(
            "--manifest {} 与 --manifest-file 现算的清单哈希 {} 不同:随附的原文对不上承诺的哈希",
            eravon_standard::order::hex_of(&m),
            eravon_standard::order::hex_of(&at)
        )));
    }
    Ok((at, Some(bytes)))
}


pub fn tx_rows(c: &Call, value: &str) -> Vec<(&'static str, Out)> {
    let q = crate::send::word(value)
        .map(|w| crate::send::quantity(&w))
        .unwrap_or_else(|_| value.to_string());
    vec![(
        "tx",
        Out::O(vec![
            ("data", Out::S(c.hex())),
            ("to", Out::S(c.to.clone())),
            ("value", Out::S(q)),
        ]),
    )]
}

pub fn deliver_rows(
    c: &Ctx,
    f: &Flags,
    w: &Wire,
    who: &str,
    call: &Call,
    value: &str,
) -> R<Vec<(&'static str, Out)>> {
    let mut rows = tx_rows(call, value);
    if !crate::send::asked(f) {
        rows.push(("sent", Out::B(false)));
        rows.push(("why", Out::S("没给 --send true,故只把这一笔的字节交出来".into())));
        return Ok(rows);
    }
    let d = crate::send::deliver(c, f, w, who, call, value)?;
    let verdict = d.verdict();
    rows.extend(d.rows());
    if let crate::send::Verdict::Reverted = verdict {
        return Err(Fault::Reverted { tx_hash: d.tx_hash.clone() });
    }
    if let Err(e) = &d.receipt {
        return Err(e.clone());
    }
    Ok(rows)
}

#[allow(clippy::type_complexity)]
pub fn deliver_two(c: &Ctx, f: &Flags, w: &Wire, who: &str, first: &Call, second: &Call, plan: Option<&crate::send::Plan>) -> R<(Vec<(&'static str, Out)>, Option<Vec<(&'static str, Out)>>)> {
    if !crate::send::asked(f) {
        return Ok((deliver_rows(c, f, w, who, first, "0")?, None));
    }
    for call in [first, second] {
        eravon_standard::gate::sender_current(&w.t, &w.table, who, call)?;
    }
    let mut each: Vec<Vec<(&'static str, Out)>> = Vec::new();
    let txs = crate::send::series([first, second], |call| {
        let d = match plan {
            Some(p) => crate::send::deliver_pinned(c, f, w, who, call, "0", &p.leg(each.len()))?,
            None => crate::send::deliver(c, f, w, who, call, "0")?,
        };
        let mut r = tx_rows(call, "0");
        r.extend(d.rows());
        each.push(r);
        Ok(d)
    })?;
    let mut one = each.remove(0);
    one.push(("txs", Out::A(txs.into_iter().map(Out::S).collect())));
    Ok((one, each.pop()))
}

pub fn upto(f: &Flags) -> R<eravon_chain::seam::Upto> {
    let to = match f.one("--to-block") {
        None => None,
        Some(_) => Some(f.int("--to-block").map_err(|_| Fault::Arg("--to-block 要是整数".into()))?),
    };
    eravon_chain::seam::Upto::of_range(0, to, None).map_err(|e| Fault::Arg(e.detail()))
}

pub fn gate_row(gates: &[(&'static str, bool)]) -> Out {
    Out::A(
        gates
            .iter()
            .map(|(g, ok)| {
                Out::O(vec![("gate", Out::S((*g).to_string())), ("passed", Out::B(*ok))])
            })
            .collect(),
    )
}

pub fn order_of(terms_bytes: &[u8], candidate: u64, buyer_key: &str, buyer_payout: &str, open_by: u64, prev: &str) -> R<Order> {
    let t = k2::doc::terms(terms_bytes).map_err(Fault::from)?;
    let offer = k2::derive::offer(&t, candidate).map_err(Fault::from)?;
    Ok(Order {
        offer,
        buyer_key: eravon_standard::order::addr_norm("买家签名钥", buyer_key)?,
        buyer_payout: eravon_standard::order::addr_norm("买家退款地址", buyer_payout)?,
        open_by,
        prev: eravon_standard::order::addr_norm("前段实例", prev)?,
    })
}

pub fn open_by_at(expiry: u64, open_window: u64, now: u64) -> R<u64> {
    let open_by = expiry.min(now.saturating_add(open_window));
    if open_by <= now {
        return Err(Fault::State(format!("要约已过期({expiry}),这一单的 openBy 落在签名之前,不签")));
    }
    Ok(open_by)
}

pub fn open_by_given(f: &Flags, expiry: u64, open_window: u64, now: u64) -> R<u64> {
    let most = open_by_at(expiry, open_window, now)?;
    match f.opt_int("--open-by")? {
        None => Ok(most),
        Some(n) if n > now && n <= most => Ok(n),
        Some(n) => Err(Fault::Arg(format!("--open-by {n} 要晚于现在 {now}、不晚于 min(expiry, 签字 + openWindow) = {most}"))),
    }
}

pub fn open_by_flag(f: &Flags) -> R<u64> {
    f.opt_int("--open-by")?.ok_or_else(|| Fault::Arg("要 --open-by(买家回执里的 openBy):它定预算地址".into()))
}

pub const COMPANY_OPEN_MARGIN: u64 = 12 * 12;

pub fn open_by_by_call(expiry: u64, open_window: u64, now: u64, bound: u64) -> R<(u64, u64)> {
    let e = now.saturating_add(bound).saturating_add(COMPANY_OPEN_MARGIN);
    let open_by = expiry.min(e.saturating_add(open_window));
    if open_by <= e {
        return Err(Fault::Down {
            layer: "V2",
            token: "E_ORDER_OPENBY_BYCALL".into(),
            why: format!("公司同意最迟落链于 {e}(导出时刻 + 日历上界 {bound} 秒 + 提前量 {COMPANY_OPEN_MARGIN} 秒),openBy {open_by} 不晚于它:这一单落了同意也开不了案,不导出"),
        });
    }
    Ok((e, open_by))
}

pub fn derive_rows(o: &Order, chain_id: u64, logic: &str) -> R<(String, String, [u8; 32])> {
    let d = o.derive(chain_id, logic)?;
    Ok((answer::hex(&d.salt), d.instance.clone(), d.order_digest))
}

pub fn sign(key: &[u8; 32], digest: &[u8; 32]) -> R<String> {
    k2::sig::sign_secp256k1(key, digest)
        .map(|(sig, _addr)| sig)
        .ok_or_else(|| Fault::State("这三十二字节不是一枚 secp256k1 私钥".into()))
}

pub fn address_of(key: &[u8; 32]) -> R<String> {
    k2::sig::sign_secp256k1(key, &[0u8; 32])
        .map(|(_sig, addr)| addr)
        .ok_or_else(|| Fault::State("这三十二字节不是一枚 secp256k1 私钥".into()))
}

pub const DECIMALS_UNREAD: &str = "token-decimals-unread";

pub fn decimals_for(data: &str, chain: u64, w: Option<&Wire>, token: &str) -> Option<u8> {
    let rows = eravon_vault::tokens::list(data);
    match w {
        Some(w) => eravon_standard::chain::amount_decimals(&w.t, &w.table, &rows, token),
        None => eravon_vault::tokens::decimals_of(&rows, chain, token, None),
    }
}

pub const AMOUNT_FLAG: &str = "--amount";

pub fn amount_given(f: &Flags, decimals: impl FnOnce() -> Option<u8>) -> R<Option<String>> {
    amount_flag(f, AMOUNT_FLAG, "--amount-text", decimals)
}

pub fn amount_flag(f: &Flags, raw: &str, text: &str, decimals: impl FnOnce() -> Option<u8>) -> R<Option<String>> {
    if let Some(v) = f.opt(raw) {
        return Ok(Some(v));
    }
    let Some(t) = f.opt(text) else { return Ok(None) };
    let d = decimals().ok_or_else(|| Fault::Down { layer: "K7", token: DECIMALS_UNREAD.to_string(), why: format!("{text} 要按币的小数位折成最小单位,小数位读不成;请改用 {raw}") })?;
    eravon_literals::units::units_of(&t, d).map(Some).map_err(|name| Fault::Down { layer: "K7", token: name.to_string(), why: format!("{text} {t:?} 折不成最小单位(至多 {d} 位小数)") })
}

pub fn units_asked(f: &Flags) -> bool {
    f.flag("--units-text")
}

pub fn units_rows(f: &Flags, x: &'static str, raw: &str, decimals: Option<u8>) -> Vec<(&'static str, Out)> {
    if !units_asked(f) {
        return Vec::new();
    }
    let Some((text, dec)) = units_names(x) else { return Vec::new() };
    match decimals {
        Some(d) if !raw.is_empty() && raw.bytes().all(|c| c.is_ascii_digit()) => vec![(text, Out::S(eravon_literals::units::units_text(raw, d, false))), (dec, Out::N(u64::from(d)))],
        _ => vec![(text, Out::Null), (dec, Out::Null)],
    }
}

pub fn units_names(x: &str) -> Option<(&'static str, &'static str)> {
    Some(match x {
        "amount" => ("amountText", "amountDecimals"),
        "balance" => ("balanceText", "balanceDecimals"),
        "judgeFee" => ("judgeFeeText", "judgeFeeDecimals"),
        "lf" => ("lfText", "lfDecimals"),
        "lfHeld" => ("lfHeldText", "lfHeldDecimals"),
        _ => return None,
    })
}

pub fn orders_left(l: eravon_watch::limit::Left) -> Out {
    Out::O(vec![("n", Out::N(l.n())), ("state", Out::S(l.word().into()))])
}

#[cfg(test)]
mod open_by_tests {
    use super::*;

    #[test]
    fn open_by_is_the_earlier_of_expiry_and_now_plus_the_window() {
        assert_eq!(open_by_at(2_000, 100, 1_000).unwrap(), 1_100);
        assert_eq!(open_by_at(1_050, 100, 1_000).unwrap(), 1_050);
    }

    #[test]
    fn an_open_by_at_or_before_signing_is_refused() {
        for (expiry, window) in [(999, 100), (1_000, 100), (2_000, 0)] {
            assert!(open_by_at(expiry, window, 1_000).is_err(), "expiry {expiry} window {window}");
        }
    }

    #[test]
    fn the_sum_saturates_at_the_top() {
        assert_eq!(open_by_at(u64::MAX, u64::MAX, 1).unwrap(), u64::MAX);
        assert_eq!(open_by_at(u64::MAX - 1, u64::MAX, u64::MAX - 2).unwrap(), u64::MAX - 1);
    }

    #[test]
    fn an_open_by_is_never_later_than_the_window() {
        let flags = |v: &[&str]| Flags::read(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>()).expect("旗");
        assert_eq!(open_by_given(&flags(&[]), 1_000, 100, 10).unwrap(), 110);
        assert_eq!(open_by_given(&flags(&["--open-by", "50"]), 1_000, 100, 10).unwrap(), 50);
        assert!(open_by_given(&flags(&["--open-by", "111"]), 1_000, 100, 10).is_err(), "晚于窗");
        assert!(open_by_given(&flags(&["--open-by", "10"]), 1_000, 100, 10).is_err(), "不晚于现在");
        assert!(open_by_flag(&flags(&[])).is_err());
        assert_eq!(open_by_flag(&flags(&["--open-by", "7"])).unwrap(), 7);
    }

    #[test]
    fn a_by_call_open_by_starts_at_e() {
        let m = COMPANY_OPEN_MARGIN;
        assert_eq!(open_by_by_call(u64::MAX, 100, 10, 50).unwrap(), (60 + m, 160 + m));
        assert_eq!(open_by_by_call(70 + m, 100, 10, 50).unwrap(), (60 + m, 70 + m), "expiry 先到");
        for expiry in [60 + m, 10] {
            match open_by_by_call(expiry, 100, 10, 50) {
                Err(Fault::Down { token, .. }) => assert_eq!(token, "E_ORDER_OPENBY_BYCALL"),
                other => panic!("不晚于 E 要具名拒,得的是 {other:?}"),
            }
        }
    }
}

#[cfg(test)]
mod launch_chain {
    #[test]
    fn a_call_form_stands_on_the_chain_of_the_link_it_carries() {
        let doc = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/link-corpus/links/l002_ok_other_chain.json")).expect("the corpus link");
        let e = eravon_terms::form::b64url_encode(&doc);
        let plain = format!("{}{e}", eravon_literals::literals::PREFIX_LINK_SCHEME);
        let call = format!("{}{e}{}{}", eravon_literals::literals::PREFIX_LAUNCH, eravon_literals::literals::LAUNCH_BACK, eravon_terms::form::b64url_encode(b"https://shop.example/"));
        assert_eq!(super::link_chain(&plain).ok(), Some(11_155_111));
        assert_eq!(super::link_chain(&call).ok(), Some(11_155_111), "victim: a home with several chains given a call form without --chain, which would stand on its first chain");
    }
}

#[cfg(test)]
mod manifest_file_tests {
    #[test]
    fn a_manifest_file_in_either_spec_literal_is_read_and_hashed() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/galeed-conformance");
        for (corpus, literal) in [("evidence-corpus", "courtevidence/1"), ("evidence-corpus2", "courtevidence/2")] {
            let file = base.join(corpus).join("manifests/m001_ok_full.json");
            let bytes = std::fs::read(&file).expect("读");
            assert!(String::from_utf8_lossy(&bytes).contains(&format!("\"spec\":\"{literal}\"")));
            let f = super::Flags::read(&["--manifest-file".to_string(), file.to_string_lossy().to_string()]).expect("旗");
            let (at, given) = super::evidence_arg(&f).unwrap_or_else(|e| panic!("victim: a party passing a {literal} manifest another tool wrote: {e:?}"));
            assert_eq!(given.as_deref(), Some(&bytes[..]));
            assert_eq!(at, eravon_evidence::sheet::manifest(&bytes).expect("摘要"));
        }
    }
}

#[cfg(test)]
mod staged_tests {
    use eravon_literals::json::Out;

    #[test]
    fn evidence_the_outbox_refused_makes_the_commit_a_refusal_and_keeps_the_rest() {
        let said = |v: &Out| String::from_utf8(eravon_literals::json::write(v)).unwrap_or_default();
        let refused = Out::O(vec![("refused", Out::O(vec![("detail", Out::S("no place".into())), ("name", Out::S("E_OUTBOX_PLACE".into()))]))]);
        let v = super::staged_answer("S6", vec![("ok", Out::B(true)), ("txHash", Out::S("0x1".into())), ("outbox", refused)]);
        let s = said(&v);
        assert!(s.contains(r#""ok":false"#) && s.contains(r#""downToken":"E_OUTBOX_PLACE""#) && s.contains(r#""txHash":"0x1""#), "victim: a party told its evidence went out while the outbox never took it: {s}");
        let kept = Out::O(vec![("id", Out::S("e1".into()))]);
        assert!(said(&super::staged_answer("S6", vec![("ok", Out::B(true)), ("outbox", kept)])).contains(r#""ok":true"#));
    }
}
