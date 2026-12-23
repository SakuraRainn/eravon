use eravon_link as k3;
use eravon_standard as a1;
use eravon_terms as k2;

use crate::check::{self, Chain};
use crate::fault::{Fault, R};

pub struct PayIn<'a> {
    pub c: &'a Chain,
    pub s: &'a eravon_vault::session::Session,
    pub link: &'a [u8],
    pub listing: &'a [u8],
    pub p: &'a k3::listing::Listing,
    pub candidate: usize,
    pub payout: &'a str,
    pub writer: &'a str,
    pub attachments: &'a [String],
    pub stop: &'a dyn Fn() -> bool,
    pub at: &'a dyn Fn(u8),
    pub taken: Option<&'a Taken>,
    pub back: Option<&'a str>,
}

#[derive(Clone, Debug)]
pub struct Taken {
    pub candidate: usize,
    pub payout: String,
    pub buyer_key: String,
    pub bumped: bool,
    pub open_by: u64,
    pub prev: String,
    pub signed: eravon_cli::buyer::Signed,
    pub sent: String,
}

#[derive(Clone, Debug)]
pub enum Stop {
    Short { address: String, gap: String, decimals: Option<u64> },
    FeeShort(Fault),
    Stale(Fault),
    Revoked(Fault),
    DepositShort(Fault),
    AwaitSeller { pay_tx: String },
    AwaitStage { pay_tx: String, prev: String },
    Opened { pay_tx: String, open_tx: String },
    Locked { pay_tx: String, funded: bool },
    OpenMissed { pay_tx: String, fault: Fault },
    Unsure(Fault),
}

#[derive(Clone, Debug)]
pub struct Paid {
    pub buyer_key: String,
    pub bumped: bool,
    pub instance: String,
    pub case_id: String,
    pub sig: String,
    pub id: String,
    pub stop: Stop,
}

pub fn pay(i: &PayIn<'_>, took: &mut Option<Taken>) -> R<Paid> {
    crate::mark::mark(crate::mark::FEATURE);
    (i.at)(0);
    let (c, p) = (i.c, i.p);
    let n = i.candidate;
    let me = c.buyer.clone();
    let terms = p.terms_text.as_bytes();
    let again = again_of(i.taken, n, i.payout);
    let mut fresh: Option<eravon_cli::buyer::Pick> = None;
    let (buyer_key, bumped, open_by, prev) = match again {
        Some(t) => (t.buyer_key.clone(), t.bumped, t.open_by, t.prev.clone()),
        None => {
            let open_by = eravon_cli::shared::open_by_at(p.order.expiry, p.order.open_window, c.now)?;
            let prev = eravon_cli::buyer::series_prev(i.s.data(), &me, &me, p, &eravon_cli::buyer::live_on(&c.w, c.now))?;
            let pick = eravon_cli::buyer::key_pick(i.s, &me, &c.w, p, n, i.payout, open_by, Some(c.now), &prev)?;
            eravon_cli::buyer::sign_gate(&c.w, i.listing, p, &pick.address, n as u64)?;
            let got = (pick.address.clone(), pick.bumped, pick.open_by, prev);
            fresh = Some(pick);
            got
        }
    };
    if let Some(t) = again.filter(|_| c.now >= open_by) {
        *took = Some(t.clone());
        let id = t.signed.case_id[2..18].to_string();
        let late = Fault::from(eravon_cli::fault::Fault::State(format!("这张单({id})的开案期限 {open_by} 已过,不再续做")));
        let at = k2::u256::U256::from_be(&a1::chain::erc20_balance(&c.w.t, &c.w.table, &p.token, &t.signed.instance)?.value);
        if at.is_zero() {
            return Err(late);
        }
        let s = &t.signed;
        return Ok(Paid { buyer_key, bumped, instance: s.instance.clone(), case_id: s.case_id.clone(), sig: s.sig.clone(), id, stop: Stop::OpenMissed { pay_tx: String::new(), fault: late } });
    }
    let o = eravon_cli::shared::order_of(terms, n as u64, &buyer_key, i.payout, open_by, &prev)?;
    let sw = eravon_watch::Wire { t: &c.w.t, table: &c.w.table, chain_id: c.w.chain_id, logic: &c.w.logic, registries: &c.w.registries };
    let (gate, seat) = eravon_cli::buyer::pay_gate_seat(&sw, &o);
    let unsigned = |stop: Stop| -> R<Paid> {
        let d = o.derive(c.w.chain_id, &p.logic)?;
        Ok(Paid { buyer_key: buyer_key.clone(), bumped, instance: d.instance.clone(), case_id: eravon_cli::answer::hex(&d.salt), sig: String::new(), id: String::new(), stop })
    };
    match &gate {
        eravon_cli::buyer::Gate::Revoked(r) => return unsigned(Stop::Revoked(Fault::new(r.name.clone(), r.why.clone()))),
        eravon_cli::buyer::Gate::Stale(r) => return unsigned(Stop::Stale(Fault::new(r.name.clone(), r.why.clone()))),
        eravon_cli::buyer::Gate::Refused(r) => return Err(Fault::new(r.name.clone(), format!("{}:{}", r.gate, r.why))),
        _ => {}
    }
    let mut ahead: Option<(k2::u256::U256, check::Balance)> = None;
    let mut pinned = Pinned::default();
    if fresh.is_some() {
        let d = o.derive(c.w.chain_id, &p.logic)?;
        let (owe, bal) = owed(c, p, &d.instance)?;
        if let Some(g) = check::gap(&owe, &bal.have) {
            return unsigned(Stop::Short { address: me, gap: g.to_dec(), decimals: bal.decimals });
        }
        let opens = p.order.buyer_may_open && !matches!(gate, eravon_cli::buyer::Gate::AwaitStage(..) | eravon_cli::buyer::Gate::DepositShort(..));
        if !owe.is_zero() || opens {
            use eravon_cli::send::Leg;
            let transfer = (!owe.is_zero()).then(|| a1::call::erc20_transfer(&p.token, &d.instance, &owe.to_be())).transpose()?;
            let bare = opens && eravon_chain::read::code(&c.w.t, &c.w.table, &d.instance, eravon_chain::seam::TAG_LATEST)?.0.is_empty();
            let deploy_call = bare.then(|| a1::call::deploy_instance(&d.salt, &p.logic)).transpose()?;
            let init = a1::call::Call { to: d.instance.clone(), data: a1::sol::INIT.selector().to_vec() };
            let mut legs: Vec<Leg<'_>> = transfer.iter().map(Leg::Call).collect();
            legs.extend(open_legs(deploy_call.as_ref(), opens.then_some(&init), open_work(seat.as_ref())));
            let plan = eravon_cli::send::plan(&c.w, &me, &legs, &eravon_cli::send::Opts::default()).map_err(Fault::from)?;
            pinned = Pinned::of(&plan, transfer.is_some(), deploy_call.is_some(), opens);
            if let Err(f) = fees_afford(c, &plan) {
                let f: Fault = f.into();
                if eravon_cli::send::fee_gap(&f.detail).is_none() {
                    return Err(f);
                }
                return unsigned(Stop::FeeShort(f));
            }
        }
        ahead = Some((owe, bal));
    }
    let sd = match (again, &fresh) {
        (Some(t), _) => t.signed.clone(),
        (None, Some(pick)) => {
            let mut key = eravon_cli::buyer::signing_key(i.s, &me, pick)?;
            let seq = eravon_cli::buyer::pool_seq_on(&c.w, p, n as u64)?;
            let signed = eravon_cli::buyer::sign_order(&eravon_cli::buyer::SignIn {
                key: &key,
                buyer: &buyer_key,
                payout: i.payout,
                link: i.link,
                listing: i.listing,
                p,
                candidate: n as u64,
                seq,
                open_by,
                prev: &prev,
                attachments: i.attachments,
            });
            for b in key.iter_mut() {
                *b = 0;
            }
            let _ = std::hint::black_box(&key);
            let sd = signed?;
            let decimals = a1::chain::erc20_decimals(&c.w.t, &c.w.table, &p.token);
            let store = eravon_vault::store::open_write(i.s.data(), i.writer, c.now)?;
            eravon_cli::buyer::keep_order(&store, &me, &sd.case_id[2..18], &sd, decimals, c.now, i.back)?;
            drop(store);
            sd
        }
        (None, None) => return Err(Fault::new(UNCONFIRMED, "付款页没有可续做的订单")),
    };
    (i.at)(1);
    let id = sd.case_id[2..18].to_string();
    *took = Some(Taken {
        candidate: n,
        payout: i.payout.to_ascii_lowercase(),
        buyer_key: buyer_key.clone(),
        bumped,
        open_by,
        prev: prev.clone(),
        signed: sd.clone(),
        sent: again.map(|t| t.sent.clone()).unwrap_or_default(),
    });
    let paid = |stop: Stop| Paid {
        buyer_key: buyer_key.clone(),
        bumped,
        instance: sd.instance.clone(),
        case_id: sd.case_id.clone(),
        sig: sd.sig.clone(),
        id: id.clone(),
        stop,
    };
    let case = eravon_cli::buyer::case_at(&sw, &sd.instance)?;
    if let eravon_cli::buyer::Case::Live(_) = case {
        return Ok(paid(Stop::Opened { pay_tx: String::new(), open_tx: String::new() }));
    }
    if let Some(f) = eravon_cli::buyer::paid_already(&case) {
        return Err(f.into());
    }
    let waits = match gate {
        eravon_cli::buyer::Gate::DepositShort(r, _) => return Ok(paid(Stop::DepositShort(Fault::new(r.name, r.why)))),
        eravon_cli::buyer::Gate::AwaitStage(..) => true,
        _ => false,
    };
    let (owe, bal) = match ahead {
        Some(x) => x,
        None => owed(c, p, &sd.instance)?,
    };
    let sent = took.as_ref().map(|t| t.sent.clone()).unwrap_or_default();
    if !owe.is_zero() && !sent.is_empty() {
        match eravon_chain::sending::receipt(&c.w.t, &c.w.table, &sent) {
            Ok(None) => return Ok(paid(Stop::Unsure(Fault::new(UNCONFIRMED, format!("{sent} 还在路上,等它落定;不发第二笔"))))),
            Ok(Some(r)) => eravon_cli::send::landed(&c.w, r.block),
            Err(f) => return Ok(paid(Stop::Unsure(f.into()))),
        }
    }
    if let Some(g) = check::gap(&owe, &bal.have) {
        return Ok(paid(Stop::Short { address: me, gap: g.to_dec(), decimals: bal.decimals }));
    }
    if (i.stop)() {
        return Ok(paid(Stop::Locked { pay_tx: String::new(), funded: owe.is_zero() }));
    }
    (i.at)(2);
    let pay_tx = if owe.is_zero() {
        String::new()
    } else {
        let transfer = a1::call::erc20_transfer(&p.token, &sd.instance, &owe.to_be())?;
        let head = c.w.table.list.iter().filter_map(|n| eravon_chain::action::head_of(n)).max();
        let r = send(i, &me, &transfer, &eravon_wallet::tx::Tag::moving(eravon_wallet::tx::Kind::Pay, &sd.instance, &p.token, &owe.to_dec()), &pinned.transfer);
        if let Some(t) = took.as_mut() {
            t.sent = match &r {
                Err(f) if f.token == UNCONFIRMED => sent_hash(&f.detail),
                _ => String::new(),
            };
        }
        match r {
            Ok(tx) => tx,
            Err(f) if eravon_cli::send::fee_gap(&f.detail).is_some() => return Ok(paid(Stop::FeeShort(f))),
            Err(f) => match landed_after(c, p, &sd.instance, &f, head) {
                Landed::Yes => String::new(),
                Landed::No => return Err(f),
                Landed::Maybe => return Ok(paid(Stop::Unsure(f))),
            },
        }
    };
    if waits {
        return Ok(paid(Stop::AwaitStage { pay_tx, prev }));
    }
    if !p.order.buyer_may_open {
        return Ok(paid(Stop::AwaitSeller { pay_tx }));
    }
    if (i.stop)() {
        return Ok(paid(Stop::Locked { pay_tx, funded: true }));
    }
    (i.at)(3);
    let open_tx = match deploy(i, &buyer_key, &sd.sig, open_by, &prev, &pinned) {
        Ok(tx) => tx,
        Err(f) if f.token == eravon_cli::seller::E_OPEN_OPENED => String::new(),
        Err(f) => return Ok(paid(missed(&sd.instance, &pay_tx, f))),
    };
    Ok(paid(Stop::Opened { pay_tx, open_tx }))
}

const UNCONFIRMED: &str = "E_V_UNCONFIRMED";

pub const E_CANDIDATE: &str = "E_P3_QUOTE";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Afford {
    pub each: k2::u256::U256,
    pub have: k2::u256::U256,
    pub decimals: Option<u64>,
    pub fee_each: k2::u256::U256,
    pub native: k2::u256::U256,
    pub by_token: u64,
    pub by_fee: u64,
}

impl Afford {
    pub fn covers(&self) -> u64 {
        self.by_token.min(self.by_fee)
    }
}


fn fits(each: &k2::u256::U256, have: &k2::u256::U256, n: u64) -> u64 {
    if each.is_zero() {
        return n;
    }
    let mut sum = k2::u256::U256::ZERO;
    for k in 0..n {
        let (next, over) = sum.overflowing_add(each);
        if over || next.cmp_u(have) == std::cmp::Ordering::Greater {
            return k;
        }
        sum = next;
    }
    n
}

pub fn times(each: &k2::u256::U256, n: u64) -> k2::u256::U256 {
    (0..n).fold(k2::u256::U256::ZERO, |s, _| s.overflowing_add(each).0)
}

pub fn afford(i: &PayIn<'_>, n: u64) -> R<Afford> {
    let (c, p) = (i.c, i.p);
    let me = c.buyer.clone();
    let open_by = eravon_cli::shared::open_by_at(p.order.expiry, p.order.open_window, c.now)?;
    let prev = eravon_cli::buyer::series_prev(i.s.data(), &me, &me, p, &eravon_cli::buyer::live_on(&c.w, c.now))?;
    let pick = eravon_cli::buyer::key_pick(i.s, &me, &c.w, p, i.candidate, i.payout, open_by, Some(c.now), &prev)?;
    let o = eravon_cli::shared::order_of(p.terms_text.as_bytes(), i.candidate as u64, &pick.address, i.payout, pick.open_by, &prev)?;
    let d = o.derive(c.w.chain_id, &p.logic)?;
    let each = p.order.amount;
    let bal = check::balance(c, &p.token)?;
    use eravon_cli::send::Leg;
    let transfer = a1::call::erc20_transfer(&p.token, &d.instance, &each.to_be())?;
    let opens = p.order.buyer_may_open;
    let work = if opens && i.candidate >= p.judges.len() {
        let sw = eravon_watch::Wire { t: &c.w.t, table: &c.w.table, chain_id: c.w.chain_id, logic: &c.w.logic, registries: &c.w.registries };
        eravon_watch::act::check(&sw, &o).map_or_else(|_| eravon_cands::gas::open_cost(0, true), |x| open_work(Some(&x.seat)))
    } else {
        open_work(None)
    };
    let deploy_call = opens.then(|| a1::call::deploy_instance(&d.salt, &p.logic)).transpose()?;
    let init = a1::call::Call { to: d.instance.clone(), data: a1::sol::INIT.selector().to_vec() };
    let mut legs: Vec<Leg<'_>> = vec![transfer_leg(&transfer, &each, &bal.have)];
    legs.extend(open_legs(deploy_call.as_ref(), opens.then_some(&init), work));
    let plan = eravon_cli::send::plan(&c.w, &me, &legs, &eravon_cli::send::Opts::default()).map_err(Fault::from)?;
    let fee_each = k2::u256::U256::from_dec(&plan.cost.need).unwrap_or(k2::u256::U256::ZERO);
    let native = k2::u256::U256::from_dec(&plan.cost.balance).unwrap_or(k2::u256::U256::ZERO);
    Ok(Afford { by_token: fits(&each, &bal.have, n), by_fee: fits(&fee_each, &native, n), each, have: bal.have, decimals: bal.decimals, fee_each, native })
}

fn open_work(seat: Option<&eravon_cands::act::Seat>) -> u64 {
    match seat {
        Some(eravon_cands::act::Seat::Guild { pool, routed, .. }) => eravon_cands::gas::open_cost(*pool as u64, *routed),
        _ => eravon_cands::gas::open_cost(1, false),
    }
}

fn open_legs<'a>(deploy: Option<&'a a1::call::Call>, init: Option<&'a a1::call::Call>, work: u64) -> Vec<eravon_cli::send::Leg<'a>> {
    use eravon_cli::send::Leg;
    deploy.map(Leg::Call).into_iter().chain(init.map(|c| Leg::Later(c, work))).collect()
}

fn missed(instance: &str, pay_tx: &str, f: Fault) -> Stop {
    let note = if pay_tx.is_empty() { "已足额转入" } else { pay_tx };
    let fault = Fault::new(f.token, format!("已转账到 {instance}({note}),开案那一笔没发:{}", f.detail));
    Stop::OpenMissed { pay_tx: pay_tx.to_string(), fault }
}

fn transfer_leg<'a>(transfer: &'a a1::call::Call, each: &k2::u256::U256, have: &k2::u256::U256) -> eravon_cli::send::Leg<'a> {
    match check::gap(each, have) {
        Some(_) => eravon_cli::send::Leg::Capped(transfer, eravon_literals::constants::TOKEN_TRANSFER_GAS),
        None => eravon_cli::send::Leg::Call(transfer),
    }
}

pub fn taken_of(pk: &k3::pack::Pack, bytes: &[u8]) -> R<Taken> {
    let rc = &pk.receipt;
    let candidate = usize::try_from(rc.candidate).map_err(|_| Fault::new(E_CANDIDATE, "订单档的候选号读不成"))?;
    let sig = eravon_watch::poll::sig_bytes(&rc.sig).map_err(|(n, d)| Fault::new(&n, d))?;
    let signed = eravon_cli::buyer::Signed { instance: pk.instance.clone(), case_id: pk.case_id.clone(), order_digest: String::new(), sig: eravon_cli::answer::hex(&sig), receipt: rc.bytes.clone(), pack: bytes.to_vec() };
    Ok(Taken { candidate, payout: rc.buyer_payout.to_ascii_lowercase(), buyer_key: rc.buyer_key.to_ascii_lowercase(), bumped: false, open_by: rc.open_by, prev: rc.prev.clone(), signed, sent: String::new() })
}

struct Offer<'a> {
    terms: &'a str,
    chain: u64,
    seller: &'a str,
    buyer: &'a str,
}

fn same_hex(a: &str, b: &str) -> bool {
    a.trim_start_matches("0x").eq_ignore_ascii_case(b.trim_start_matches("0x"))
}

fn still_mine(have: &Offer, want: &Offer, open_by: u64, now: u64) -> bool {
    same_hex(have.terms, want.terms) && have.chain == want.chain && same_hex(have.seller, want.seller) && same_hex(have.buyer, want.buyer) && open_by > now
}

pub fn held(c: &Chain, p: &k3::listing::Listing) -> R<Option<Taken>> {
    Ok(open_orders(c, p)?.into_iter().find(|(_, full)| !full).map(|(t, _)| t))
}

pub fn begun(c: &eravon_cli::deskops::paypage::PayChain, p: &k3::listing::Listing) -> bool {
    let sw = eravon_watch::Wire { t: &c.w.t, table: &c.w.table, chain_id: c.w.chain_id, logic: &c.w.logic, registries: &c.w.registries };
    unpaid_on(&sw, c.data, c.buyer, c.now, p).is_ok_and(|v| v.iter().any(|(_, at)| !at.is_zero()))
}

pub fn unsettled(c: &Chain, p: &k3::listing::Listing) -> R<Option<(Taken, bool)>> {
    Ok(open_orders(c, p)?.into_iter().next())
}

fn open_orders(c: &Chain, p: &k3::listing::Listing) -> R<Vec<(Taken, bool)>> {
    let sw = eravon_watch::Wire { t: &c.w.t, table: &c.w.table, chain_id: c.w.chain_id, logic: &c.w.logic, registries: &c.w.registries };
    Ok(unpaid_on(&sw, &c.data, &c.buyer, c.now, p)?.into_iter().map(|(t, at)| (t, at.cmp_u(&p.order.amount) != std::cmp::Ordering::Less)).collect())
}

fn unpaid_on(w: &eravon_watch::Wire<'_>, data: &str, buyer: &str, now: u64, p: &k3::listing::Listing) -> R<Vec<(Taken, k2::u256::U256)>> {
    let s = eravon_vault::store::open_read(data)?;
    let want = Offer { terms: &p.terms_hash, chain: p.chain_id, seller: &p.order.seller_key, buyer };
    let mut found: Vec<Taken> = Vec::new();
    for owner in eravon_vault::store::archive_of(data, buyer)? {
        let rows = match s.list(&owner, eravon_store::seam::Box_::Packs) {
            Ok(r) => r,
            Err(eravon_store::fault::Fault::Missing(_)) => continue,
            Err(e) => return Err(e.into()),
        };
        for r in rows.into_iter().filter(|r| r.kind == eravon_store::record::Kind::OrderFile) {
            let unread = |name: &str, detail: String| Fault::new(name, format!("{} · {detail}", r.id));
            let b = s.part(&owner, eravon_store::seam::Box_::Packs, &r.id, "pack.json").map_err(|e| unread(e.name(), e.detail()))?;
            let pk = k3::pack::pack(&b).map_err(|e| unread(e.token.name(), format!("{e:?}")))?;
            let t = taken_of(&pk, &b).map_err(|e| unread(e.name(), e.detail()))?;
            let have = Offer { terms: &pk.receipt.terms_hash, chain: pk.listing.chain_id, seller: &pk.listing.order.seller_key, buyer: &t.buyer_key };
            if t.signed.sig.len() > 2 && still_mine(&have, &want, t.open_by, now) {
                found.push(t);
            }
        }
    }
    found.sort_by(|a, b| b.open_by.cmp(&a.open_by));
    let mut out = Vec::new();
    for t in found {
        if !matches!(eravon_cli::buyer::case_at(w, &t.signed.instance)?, eravon_cli::buyer::Case::Unopened) {
            continue;
        }
        let at = k2::u256::U256::from_be(&a1::chain::erc20_balance(w.t, w.table, &p.token, &t.signed.instance)?.value);
        out.push((t, at));
    }
    Ok(out)
}

fn owed(c: &Chain, p: &k3::listing::Listing, instance: &str) -> R<(k2::u256::U256, check::Balance)> {
    let at_instance = k2::u256::U256::from_be(&a1::chain::erc20_balance(&c.w.t, &c.w.table, &p.token, instance)?.value);
    let owe = if at_instance.cmp_u(&p.order.amount) == std::cmp::Ordering::Less { p.order.amount.overflowing_sub(&at_instance).0 } else { k2::u256::U256::ZERO };
    Ok((owe, check::balance(c, &p.token)?))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Pinned {
    transfer: eravon_cli::send::Opts,
    deploy: eravon_cli::send::Opts,
    init: eravon_cli::send::Opts,
}

impl Pinned {
    fn of(plan: &eravon_cli::send::Plan, transfer: bool, deploy: bool, opens: bool) -> Pinned {
        let mut at = 0;
        let mut next = |on: bool| {
            if !on {
                return eravon_cli::send::Opts::default();
            }
            at += 1;
            plan.leg(at - 1)
        };
        let transfer = next(transfer);
        let deploy = next(deploy && opens);
        let init = next(opens);
        Pinned { transfer, deploy, init }
    }
}

fn fees_afford(c: &Chain, plan: &eravon_cli::send::Plan) -> Result<(), eravon_cli::fault::Fault> {
    plan.afford(c.w.chain_id)
}


fn again_of<'a>(taken: Option<&'a Taken>, candidate: usize, payout: &str) -> Option<&'a Taken> {
    taken.filter(|t| t.candidate == candidate && t.payout.eq_ignore_ascii_case(payout))
}


fn sent_hash(detail: &str) -> String {
    detail.get(..66).filter(|h| h.starts_with("0x") && h[2..].bytes().all(|b| b.is_ascii_hexdigit())).map(str::to_string).unwrap_or_default()
}

#[derive(Debug, PartialEq, Eq)]
enum Landed {
    Yes,
    No,
    Maybe,
}

fn landed_after(c: &Chain, p: &k3::listing::Listing, instance: &str, f: &Fault, head: Option<u64>) -> Landed {
    let read = eravon_chain::action::within(Some(eravon_chain::action::fresh(None)), || {
        let unknown = f.token == UNCONFIRMED || f.detail.starts_with(eravon_chain::fault::Fault::Echo(String::new()).name());
        if let Some(h) = head.filter(|_| unknown) {
            c.w.table.list.iter().for_each(|n| eravon_chain::action::landed(n, h.saturating_add(1)));
        }
        a1::chain::erc20_balance(&c.w.t, &c.w.table, &p.token, instance)
    })
    .map(|b| k2::u256::U256::from_be(&b.value));
    landed_of(read.as_ref().ok(), &p.order.amount, &f.token)
}


fn landed_of(at: Option<&k2::u256::U256>, amount: &k2::u256::U256, token: &str) -> Landed {
    match at {
        Some(b) if b.cmp_u(amount) != std::cmp::Ordering::Less => Landed::Yes,
        Some(_) if token == UNCONFIRMED => Landed::Maybe,
        Some(_) => Landed::No,
        None => Landed::Maybe,
    }
}

#[cfg(test)]
mod held_tests {
    use super::{still_mine, Offer};

    #[test]
    fn an_order_on_disk_is_this_links_unpaid_one_only_for_the_same_terms_chain_seller_and_key_inside_its_window() {
        let want = Offer { terms: "0xAA", chain: 1, seller: "0xbb", buyer: "0xcc" };
        let have = |terms, chain, seller, buyer| Offer { terms, chain, seller, buyer };
        assert!(still_mine(&have("0xaa", 1, "0xBB", "0xCC"), &want, 11, 10), "victim: a buyer back on the link to pay the order already signed");
        assert!(!still_mine(&have("0xab", 1, "0xbb", "0xcc"), &want, 11, 10), "another version of the terms is another offer");
        assert!(!still_mine(&have("0xaa", 2, "0xbb", "0xcc"), &want, 11, 10), "another chain is another order");
        assert!(!still_mine(&have("0xaa", 1, "0xbd", "0xcc"), &want, 11, 10), "another seller is another order");
        assert!(!still_mine(&have("0xaa", 1, "0xbb", "0xcd"), &want, 11, 10), "victim: a buyer on another key offered an order this key cannot sign for");
        assert!(!still_mine(&have("0xaa", 1, "0xbb", "0xcc"), &want, 10, 10), "victim: a buyer offered an order whose opening window has closed");
    }
}

#[cfg(test)]
mod landed_tests {
    use super::{landed_of, Landed, UNCONFIRMED};
    use eravon_terms::u256::U256;

    #[test]
    fn after_a_transfer_that_answered_wrong_the_budget_address_says_where_the_money_is() {
        let price = U256::from_u64(100);
        assert_eq!(landed_of(Some(&U256::from_u64(100)), &price, "E_P7_KEEP"), Landed::Yes, "mined, the local record not kept: the money is there");
        assert_eq!(landed_of(Some(&U256::from_u64(150)), &price, UNCONFIRMED), Landed::Yes, "unconfirmed but already there");
        assert_eq!(landed_of(Some(&U256::from_u64(99)), &price, UNCONFIRMED), Landed::Maybe, "sent, not there yet, can still land");
        assert_eq!(landed_of(Some(&U256::ZERO), &price, "E_V_REVERTED"), Landed::No, "rolled back and not there: nothing moved");
        assert_eq!(landed_of(None, &price, "E_V_REVERTED"), Landed::Maybe, "the address unread: it may be there");
    }
}

fn deploy(i: &PayIn<'_>, buyer_key: &str, sig_buyer: &str, open_by: u64, prev: &str, pinned: &Pinned) -> R<String> {
    let (c, p, n) = (i.c, i.p, i.candidate);
    let o = eravon_cli::shared::order_of(p.terms_text.as_bytes(), n as u64, buyer_key, i.payout, open_by, prev)?;
    let sig_seller = a1::order::bytes_of("要约签名", p.candidate_sig(n)).unwrap_or_default();
    let sig_buyer = a1::order::bytes_of("买家签名", sig_buyer)?;
    let guild = n.checked_sub(p.judges.len()).and_then(|g| p.guilds.get(g)).map(|g| g.address.to_ascii_lowercase());
    let seq = eravon_cli::buyer::pool_seq_on(&c.w, p, n as u64)?;
    let opened = eravon_cli::seller::open_calls(&eravon_cli::seller::OpenIn {
        w: &c.w,
        o: &o,
        sig_seller: &sig_seller,
        sig_buyer: &sig_buyer,
        from: buyer_key,
        guild: guild.as_deref().map(|g| (g, seq.unwrap_or(0))),
        now: c.now,
    })
    .map_err(|f| match &f {
        eravon_cli::fault::Fault::Down { token, why, .. } if token == eravon_cli::seller::E_OPEN_OPENED => Fault::new(token.clone(), why.clone()),
        _ => Fault::from(f),
    })?;
    if let Some(dep) = &opened.deploy {
        send(i, &c.buyer, dep, &eravon_wallet::tx::Tag::of(eravon_wallet::tx::Kind::Open, &opened.instance), &pinned.deploy)?;
    }
    let tag = eravon_wallet::tx::Tag::of(eravon_wallet::tx::Kind::Open, &opened.instance);
    send(i, &c.buyer, &opened.init, &tag, &pinned.init)
}


fn send(i: &PayIn<'_>, who: &str, call: &a1::call::Call, tag: &eravon_wallet::tx::Tag, o: &eravon_cli::send::Opts) -> R<String> {
    let s = i.s;
    let k = eravon_wallet::tx::Keep { data: s.data(), writer: i.writer, owner: &i.c.buyer };
    let key = || s.own_key(&i.c.buyer, who).map_err(|e| eravon_cli::fault::Fault::Arg(format!("{}:{}", e.name(), e.detail())));
    eravon_wallet::tx::post(&k, &i.c.w, who, &key, o, call, "0", tag).map_err(|f| Fault::new(f.token, f.detail))
}

#[cfg(test)]
mod again_tests {
    use super::{again_of, sent_hash, Taken};

    fn taken() -> Taken {
        let signed = eravon_cli::buyer::Signed { instance: "0x00000000000000000000000000000000000000b1".into(), case_id: format!("0x{}", "ab".repeat(32)), order_digest: String::new(), sig: String::new(), receipt: Vec::new(), pack: Vec::new() };
        Taken { candidate: 1, payout: "0x00000000000000000000000000000000000000aa".into(), buyer_key: String::new(), bumped: false, open_by: 10, prev: String::new(), signed, sent: String::new() }
    }

    #[test]
    fn a_second_press_on_the_same_page_carries_on_the_order_signed_there_unless_the_pick_or_refund_address_changed() {
        let t = taken();
        assert!(again_of(Some(&t), 1, "0x00000000000000000000000000000000000000AA").is_some(), "victim: a buyer who presses Pay again on a slow network and is left with two orders");
        assert!(again_of(Some(&t), 0, "0x00000000000000000000000000000000000000aa").is_none(), "another candidate is another order");
        assert!(again_of(Some(&t), 1, "0x00000000000000000000000000000000000000bb").is_none(), "another refund address is another order");
        assert!(again_of(None, 1, "0x00000000000000000000000000000000000000aa").is_none(), "nothing signed on this page yet");
    }

    #[test]
    fn the_transfer_that_went_out_unconfirmed_is_named_by_its_hash() {
        let h = format!("0x{}", "1f".repeat(32));
        assert_eq!(sent_hash(&format!("{h} 发出去了而说不出成败:超时;别再发这一笔,先在链上核实")), h);
        assert_eq!(sent_hash("节点不通"), "", "no hash said: nothing to check before paying again");
    }
}

#[cfg(test)]
mod afford_tests {
    use super::{missed, open_legs, transfer_leg, Pinned, Stop};
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};

    const TOKEN: &str = "0x00000000000000000000000000000000000000c0";
    const INSTANCE: &str = "0x00000000000000000000000000000000000000d1";
    const BUYER: &str = "0x00000000000000000000000000000000000000b0";
    const FACTORY: &str = "0x00000000000000000000000000000000000000f1";
    const KEY: [u8; 32] = [0x11; 32];

    #[derive(Clone)]
    struct Script {
        balance: u128,
        opens_at: Option<u64>,
        sent: Vec<String>,
    }

    fn node() -> (String, Arc<Mutex<Vec<String>>>) {
        node_by(|_, _| None)
    }

    fn node_by(over: impl Fn(&str, &str) -> Option<Result<String, String>> + Send + Sync + 'static) -> (String, Arc<Mutex<Vec<String>>>) {
        let over = Arc::new(over);
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let at = format!("http://{}", l.local_addr().expect("addr"));
        let asked: Arc<Mutex<Vec<String>>> = Arc::default();
        let log = asked.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let (log, over) = (log.clone(), over.clone());
                std::thread::spawn(move || {
                    let mut s = s;
                    let mut raw = Vec::new();
                    let mut buf = [0u8; 4096];
                    let body = loop {
                        match s.read(&mut buf) {
                            Ok(0) | Err(_) => return,
                            Ok(n) => raw.extend_from_slice(&buf[..n]),
                        }
                        let text = String::from_utf8_lossy(&raw).to_string();
                        if let Some(i) = text.find("\r\n\r\n") {
                            let len: usize = text[..i].lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse().ok())).unwrap_or(0);
                            if raw.len() >= i + 4 + len {
                                break text[i + 4..].to_string();
                            }
                        }
                    };
                    let id = body.split("\"id\":").nth(1).and_then(|x| x.split([',', '}']).next()).unwrap_or("1").trim().to_string();
                    let method = body.split("\"method\":\"").nth(1).and_then(|x| x.split('"').next()).unwrap_or("").to_string();
                    log.lock().unwrap_or_else(|e| e.into_inner()).push(method.clone());
                    let ok = |v: &str| format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"result\":{v}}}");
                    let err = |data: &str| format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"error\":{{\"code\":3,\"message\":\"execution reverted\",\"data\":\"{data}\"}}}}");
                    let scripted = over(&method, &body.to_ascii_lowercase());
                    let said = match method.as_str() {
                        _ if scripted.is_some() => scripted.map_or_else(String::new, |x| x.map_or_else(|e| err(&e), |v| ok(&v))),
                        "eth_chainId" => ok("\"0x7a69\""),
                        "eth_blockNumber" => ok("\"0x20\""),
                        "eth_getBlockByNumber" => ok("{\"number\":\"0x20\",\"baseFeePerGas\":\"0x1\"}"),
                        "eth_feeHistory" => ok("{\"reward\":[[\"0x1\"]]}"),
                        "eth_getBalance" => ok("\"0xde0b6b3a7640000\""),
                        "eth_getCode" | "eth_call" => ok("\"0x\""),
                        "eth_estimateGas" => format!("{{\"id\":{id},\"jsonrpc\":\"2.0\",\"error\":{{\"code\":3,\"message\":\"execution reverted\",\"data\":\"0x\"}}}}"),
                        _ => ok("null"),
                    };
                    let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}", said.len()).as_bytes());
                });
            }
        });
        (at, asked)
    }

    fn wire(at: &str) -> eravon_cli::shared::Wire {
        eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
        let t = eravon_chain::transport::Auto::web_roots().expect("a transport").with_timeout(std::time::Duration::from_secs(5));
        eravon_cli::shared::Wire { t, table: eravon_chain::endpoints::Table::new(31337, vec![at.to_string()]).expect("a table"), source: eravon_cli::home::Source::Inline, chain_id: 31337, logic: String::new(), registries: Vec::new() }
    }

    fn scripted(balance: u128, opens_at: Option<u64>) -> (String, Arc<Mutex<Script>>) {
        let st = Arc::new(Mutex::new(Script { balance, opens_at, sent: Vec::new() }));
        let held = st.clone();
        let (at, _) = node_by(move |m, body| {
            let s = held.lock().unwrap_or_else(|e| e.into_inner());
            let init = body.contains(&INSTANCE[2..]) && !body.contains(&TOKEN[2..]) && !body.contains(&FACTORY[2..]);
            match m {
                "eth_getBalance" => Some(Ok(format!("\"0x{:x}\"", s.balance))),
                "eth_estimateGas" if init && s.sent.len() < 2 => Some(Err("0x".into())),
                "eth_estimateGas" if init => Some(s.opens_at.map(|g| format!("\"0x{g:x}\"")).ok_or_else(|| "0x".to_string())),
                "eth_estimateGas" => Some(Ok("\"0x5208\"".into())),
                "eth_getTransactionCount" => Some(Ok(format!("\"0x{:x}\"", s.sent.len()))),
                "eth_sendRawTransaction" => Some(Ok(format!("\"{}\"", s.sent.last().cloned().unwrap_or_default()))),
                _ => None,
            }
        });
        (at, st)
    }

    type Went = Result<u64, eravon_cli::fault::Fault>;

    fn send(w: &eravon_cli::shared::Wire, st: &Arc<Mutex<Script>>, call: &super::a1::call::Call, o: &eravon_cli::send::Opts) -> Went {
        let who = eravon_cli::shared::address_of(&KEY).expect("an address");
        let mut gas = 0;
        let o = eravon_cli::send::Opts { wait: Some(0), ..o.clone() };
        eravon_cli::send::deliver_key_landed(&|| Ok(KEY), &o, w, &who, call, "0", &mut |_, tx, b| {
            let mut s = st.lock().unwrap_or_else(|e| e.into_inner());
            s.sent.push(tx.to_string());
            s.balance -= u128::from(b.gas_limit) * b.max_fee.parse::<u128>().expect("a fee");
            gas = b.gas_limit;
            Ok(())
        })
        .map(|_| gas)
    }

    fn calls() -> [super::a1::call::Call; 3] {
        let transfer = super::a1::call::erc20_transfer(TOKEN, INSTANCE, &amount("1000").to_be()).expect("a transfer");
        [transfer, super::a1::call::Call { to: FACTORY.into(), data: vec![0xcd; 4] }, super::a1::call::Call { to: INSTANCE.into(), data: vec![0xab; 4] }]
    }

    fn planned(w: &eravon_cli::shared::Wire, work: u64) -> (eravon_cli::send::Plan, Pinned) {
        let [transfer, deploy, init] = calls();
        let mut legs = vec![eravon_cli::send::Leg::Call(&transfer)];
        legs.extend(open_legs(Some(&deploy), Some(&init), work));
        let who = eravon_cli::shared::address_of(&KEY).expect("an address");
        let plan = eravon_cli::send::plan(w, &who, &legs, &eravon_cli::send::Opts::default()).expect("planned while no contract stands there");
        let pinned = Pinned::of(&plan, true, true, true);
        (plan, pinned)
    }

    const WORK: u64 = eravon_literals::constants::OPEN_GAS;

    #[test]
    fn the_opening_of_an_order_whose_contract_was_not_there_goes_out_with_what_the_chain_then_asks() {
        let (at, st) = scripted(u128::MAX / 4, Some(2_400_000));
        let w = wire(&at);
        let (_, p) = planned(&w, WORK);
        let [transfer, deploy, init] = calls();
        let went: Vec<u64> = [(&transfer, &p.transfer), (&deploy, &p.deploy), (&init, &p.init)].into_iter().map(|(c, o)| send(&w, &st, c, o).expect("sent")).collect();
        assert_eq!(went, vec![31_500, 31_500, 3_600_000], "victim: a buyer who paid, deployed, and whose opening rolls back for a limit fixed before the contract stood");
    }

    #[test]
    fn an_opening_the_balance_no_longer_covers_is_not_sent_says_what_is_missing_and_goes_out_once_topped_up() {
        let (at, st) = scripted(u128::MAX / 4, Some(9_000_000));
        let w = wire(&at);
        let (plan, p) = planned(&w, WORK);
        st.lock().expect("the script").balance = plan.cost.need.parse().expect("a sum");
        let [transfer, deploy, init] = calls();
        assert!(send(&w, &st, &transfer, &p.transfer).is_ok() && send(&w, &st, &deploy, &p.deploy).is_ok());
        let f: super::Fault = send(&w, &st, &init, &p.init).expect_err("the chain asks more than is left").into();
        assert_eq!(st.lock().expect("the script").sent.len(), 2, "victim: a buyer whose opening is sent short and burns its fee");
        let Stop::OpenMissed { pay_tx, fault } = missed(INSTANCE, "0xaa", f) else { panic!("paid and still to open") };
        let gap = eravon_cli::send::fee_gap(&fault.detail).expect("how much is missing");
        assert!(pay_tx == "0xaa" && gap.wei.parse::<u128>().is_ok_and(|x| x > 0), "{fault:?}");
        st.lock().expect("the script").balance = u128::MAX / 4;
        assert_eq!(send(&w, &st, &init, &eravon_cli::send::Opts::default()).expect("sent"), 13_500_000, "carried on, with what the chain asks now");
    }

    #[test]
    fn an_opening_the_chain_would_roll_back_is_not_sent_and_says_why() {
        let (at, st) = scripted(u128::MAX / 4, None);
        let w = wire(&at);
        let (_, p) = planned(&w, WORK);
        let [transfer, deploy, init] = calls();
        assert!(send(&w, &st, &transfer, &p.transfer).is_ok() && send(&w, &st, &deploy, &p.deploy).is_ok());
        let f = send(&w, &st, &init, &p.init).expect_err("refused before it is sent");
        assert!(f.detail().contains("reverted") || f.detail().contains("E_CHAIN_EXECUTION"), "{} {}", f.name(), f.detail());
        assert_eq!(st.lock().expect("the script").sent.len(), 2, "victim: a buyer who pays for an opening the node already said would fail");
    }

    fn amount(s: &str) -> super::k2::u256::U256 {
        super::k2::u256::U256::from_dec(s).expect("an amount")
    }

    #[test]
    fn a_buyer_short_of_one_order_is_quoted_the_fee_without_simulating_the_transfer_that_would_revert() {
        let (at, asked) = node();
        let w = wire(&at);
        let each = amount("100000000000000");
        let transfer = super::a1::call::erc20_transfer(TOKEN, INSTANCE, &each.to_be()).expect("a transfer");
        for have in ["0", "5000000000000", "99999999999999"] {
            asked.lock().unwrap_or_else(|e| e.into_inner()).clear();
            let plan = eravon_cli::send::plan(&w, BUYER, &[transfer_leg(&transfer, &each, &amount(have))], &eravon_cli::send::Opts::default());
            let plan = plan.unwrap_or_else(|e| panic!("victim: a buyer holding {have} of {} for one order, asked how many orders the balance covers and refused by a transfer the chain reverts: {e:?}", each.to_dec()));
            assert!(plan.cost.gas_limit >= eravon_literals::constants::TOKEN_TRANSFER_GAS, "the transfer is counted at its fixed cap: {}", plan.cost.gas_limit);
            assert!(!asked.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|m| m == "eth_estimateGas"), "holding {have}: nothing is simulated");
        }
        for have in ["100000000000000", "300000000000000"] {
            asked.lock().unwrap_or_else(|e| e.into_inner()).clear();
            let plan = eravon_cli::send::plan(&w, BUYER, &[transfer_leg(&transfer, &each, &amount(have))], &eravon_cli::send::Opts::default());
            assert!(plan.is_err(), "holding {have}: the transfer is simulated as before and this node's revert is said");
            assert!(asked.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|m| m == "eth_estimateGas"), "holding {have}: the fee comes from the simulated transfer, as before");
        }
    }
}
