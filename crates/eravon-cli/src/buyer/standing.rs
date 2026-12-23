use super::*;

pub type Why = (String, String);

pub struct Standing {
    pub book: Result<(), Why>,
    pub place: Result<(), Why>,
    pub revoked: Result<(), Why>,
    pub may_open: Vec<(usize, bool, String)>,
}

pub enum Money<'a> {
    None,
    Held,
    Ask(&'a dyn Fn() -> bool),
}

pub fn standing(w: &eravon_watch::Wire<'_>, listing: &[u8], p: &k3::listing::Listing, buyer: &str, money: &Money<'_>) -> Standing {
    let a1w = |f: a1::fault::Fault| (f.name().to_string(), f.detail());
    let office = office(w, &p.order.seller_key, money);
    let book = eravon_scan::records::book(w.t, w.table, std::slice::from_ref(&p.order.seller_key))
        .map_err(|f| (f.name().to_string(), f.detail()))
        .and_then(|_| office.clone().map(|_| ()));
    let revoked = a1::order::b32_of("termsHash", &p.terms_hash)
        .and_then(|th| a1::chain::revoked(w.t, w.table, &p.logic, &p.order.seller_key, &th))
        .map_err(a1w)
        .and_then(|r| match r.value {
            true => Err((E_REVOKED.to_string(), format!("卖家已在逻辑合约上撤下文书 {}", p.terms_hash))),
            false => Ok(()),
        });
    Standing { book, place: place(w, listing), revoked, may_open: may_open(w, p, buyer, &office) }
}

impl Standing {
    pub fn out(&self) -> Out {
        let step = |r: &Result<(), Why>| match r {
            Ok(()) => Out::O(vec![("ok", Out::B(true))]),
            Err((n, d)) => Out::O(vec![("detail", Out::S(d.clone())), ("name", Out::S(n.clone())), ("ok", Out::B(false))]),
        };
        Out::O(vec![
            ("book", step(&self.book)),
            ("mayOpen", Out::A(self.may_open.iter().map(|(i, ok, why)| Out::O(vec![("candidate", Out::N(*i as u64)), ("ok", Out::B(*ok)), ("why", Out::S(why.clone()))])).collect())),
            ("place", step(&self.place)),
            ("revoked", step(&self.revoked)),
        ])
    }
}

pub fn stands(w: &eravon_watch::Wire<'_>, listing: &[u8], p: &k3::listing::Listing, buyer: &str, n: u64, money: &Money<'_>) -> R<()> {
    let s = standing(w, listing, p, buyer, money);
    let down = |(token, why): Why| Fault::Down { layer: "P3", token, why };
    s.book.map_err(down)?;
    s.place.map_err(down)?;
    s.revoked.map_err(down)?;
    match s.may_open.into_iter().find(|(i, _, _)| *i as u64 == n) {
        Some((_, false, why)) => Err(down(named(&why))),
        _ => Ok(()),
    }
}

pub fn sign_gate(w: &crate::shared::Wire, listing: &[u8], p: &k3::listing::Listing, buyer: &str, n: u64) -> R<()> {
    super::actions::must_pass(&super::candidate_gate(Some(w), p), n)?;
    let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    stands(&sw, listing, p, buyer, n, &Money::None)
}

pub fn named(note: &str) -> Why {
    match note.split_once(" \u{b7} ") {
        Some((name, why)) if name.starts_with("E_") => (name.to_string(), why.to_string()),
        _ => (E_OFFER_RETIRED.to_string(), note.to_string()),
    }
}

fn office(w: &eravon_watch::Wire<'_>, seller_key: &str, money: &Money<'_>) -> Result<String, Why> {
    let now = a1::chain::current(w.t, w.table, seller_key).map_err(|f| (f.name().to_string(), f.detail()))?.value;
    let begun = now.eq_ignore_ascii_case(seller_key) || match money {
        Money::None => false,
        Money::Held => true,
        Money::Ask(held) => held(),
    };
    if begun { Ok(now) } else { Err((E_OFFER_RETIRED.to_string(), format!("卖家钥 {seller_key} 已换成 {now},换钥之前发出的链接不再下新单"))) }
}

fn holds_money(w: &eravon_watch::Wire<'_>, o: &a1::order::Order) -> Result<bool, Why> {
    let bad = |f: a1::fault::Fault| (f.name().to_string(), f.detail());
    let at = o.derive(w.chain_id, w.logic).map_err(bad)?.instance;
    if a1::chain::erc20_balance(w.t, w.table, &o.offer.token, &at).map_err(bad)?.value != [0u8; 32] {
        return Ok(true);
    }
    case_at(w, &at).map(|c| c != Case::Unopened).map_err(|f| match f {
        Fault::Down { token, why, .. } => (token, why),
        f => (f.name().to_string(), f.detail()),
    })
}

pub fn listing_of_pack(pack: &[u8]) -> R<(Vec<u8>, k3::listing::Listing, u64)> {
    let pk = k3::pack::pack(pack).map_err(Fault::from)?;
    let v = eravon_galeed::canon::accept(pack).map_err(|t| Fault::Arg(format!("订单文件读不成:{t:?}")))?;
    let bytes = v.get("listing").and_then(|l| eravon_galeed::canon::canonical(l).ok()).ok_or_else(|| Fault::Arg("订单文件里没有清单".into()))?;
    Ok((bytes, pk.listing, pk.receipt.candidate))
}

pub const E_OFFER_RETIRED: &str = "E_P3_OFFER_RETIRED";

pub const E_REVOKED: &str = "E_A1_REVOKED";

pub fn place(w: &eravon_watch::Wire<'_>, listing: &[u8]) -> Result<(), Why> {
    let refuse = |token: String, why: &str| (token, why.to_string());
    match eravon_scan::records::pay_check(w.t, w.table, w.chain_id, listing).map_err(|e| (e.name().to_string(), e.detail()))? {
        Ok(eravon_link::identity::Pay::Payable) => Ok(()),
        Ok(v) => Err(refuse(v.word().to_string(), match v {
            eravon_link::identity::Pay::Unplaced => "卖家没有自己把这份清单登上公告板",
            _ => "这份清单是卖家钥交出记录之后才登的板",
        })),
        Err(v) => Err(refuse(v.name.to_string(), "清单不合 eravon.link/1 §2.5")),
    }
}


fn may_open(w: &eravon_watch::Wire<'_>, p: &k3::listing::Listing, buyer: &str, office: &Result<String, Why>) -> Vec<(usize, bool, String)> {
    let n = p.candidate_count();
    let every = |ok: bool, why: String| (0..n).map(|i| (i, ok, why.clone())).collect::<Vec<_>>();
    let now = match office {
        Ok(now) if p.order.buyer_may_open => now.clone(),
        Ok(_) => return every(true, String::new()),
        Err((name, why)) => return every(false, format!("{name} \u{b7} {why}")),
    };
    let unfit = if now.eq_ignore_ascii_case(&p.order.seller_key) { format!("E_A1_PRECHECK \u{b7} {}:", a1::precheck::GATE_SIG) } else { format!("{E_OFFER_RETIRED} \u{b7} ") };
    let terms = p.terms_text.as_bytes();
    (0..n)
        .map(|i| {
            let o = match shared::order_of(terms, i as u64, buyer, buyer, 0, a1::order::NO_PREV) {
                Ok(o) => o,
                Err(f) => return (i, false, format!("{} · {}", f.name(), f.detail())),
            };
            let digest = o.offer.offer_digest(w.chain_id, &p.logic);
            let sig = a1::order::bytes_of("要约签名", p.candidate_sig(i)).unwrap_or_default();
            if !a1::consent::fit(&now, &digest, &sig).is_empty() {
                return (i, true, String::new());
            }
            let r = a1::consent::registered(w.t, w.table, &p.logic, &p.order.seller_key, &digest);
            match r.state {
                a1::consent::Registration::Held => (i, true, String::new()),
                a1::consent::Registration::NotHeld => (i, false, format!("{unfit}要约不是卖家的现行钥签的,登记簿也没有它:开不了案")),
                a1::consent::Registration::Unverified => (i, false, format!("{unfit}要约不是卖家的现行钥签的,登记簿上有没有它核不实:{}", r.why)),
            }
        })
        .collect()
}

#[derive(Clone, Debug)]
pub enum Gate {
    Go { unadded: Vec<u64> },
    AwaitStage(eravon_cands::act::Refused, Vec<u64>),
    Revoked(eravon_cands::act::Refused),
    DepositShort(eravon_cands::act::Refused, Vec<u64>),
    Stale(eravon_cands::act::Refused),
    Refused(eravon_cands::act::Refused),
}

impl Gate {
    pub fn signs(&self) -> bool {
        matches!(self, Gate::Go { .. } | Gate::AwaitStage(..) | Gate::DepositShort(..))
    }

    pub fn pays(&self) -> bool {
        matches!(self, Gate::Go { .. } | Gate::AwaitStage(..))
    }

    pub fn refusal(&self) -> Option<&eravon_cands::act::Refused> {
        match self {
            Gate::Go { .. } => None,
            Gate::AwaitStage(r, _) | Gate::Revoked(r) | Gate::DepositShort(r, _) | Gate::Stale(r) | Gate::Refused(r) => Some(r),
        }
    }

    pub fn unadded(&self) -> &[u64] {
        match self {
            Gate::Go { unadded } | Gate::AwaitStage(_, unadded) | Gate::DepositShort(_, unadded) => unadded,
            Gate::Revoked(_) | Gate::Stale(_) | Gate::Refused(_) => &[],
        }
    }
}

pub fn must_pay(w: &eravon_watch::Wire<'_>, o: &a1::order::Order) -> R<()> {
    let gate = pay_gate(w, o);
    match gate.refusal() {
        Some(r) if !gate.pays() => return Err(Fault::Down { layer: "V2", token: r.name.clone(), why: format!("{}:{}", r.gate, r.why) }),
        _ => {}
    }
    let d = o.derive(w.chain_id, w.logic)?;
    match paid_already(&case_at(w, &d.instance)?) {
        Some(f) => Err(f),
        None => Ok(()),
    }
}

pub use a1::precheck::{case_stage as case_of, CaseStage as Case};

pub fn case_at(w: &eravon_watch::Wire<'_>, instance: &str) -> R<Case> {
    let (phase, _) = eravon_watch::poll::phase(w, instance).map_err(|(token, why)| Fault::Down { layer: "S4", token, why })?;
    Ok(case_of(phase))
}


pub fn paid_already(c: &Case) -> Option<Fault> {
    match c {
        Case::Unopened => None,
        Case::Live(p) => Some(Fault::State(format!("这张单已开案(阶段 {p}),钱已在预算地址,不再付款"))),
        Case::Ended(p) => Some(Fault::State(format!("这张单已了结(阶段 {p}),钱已离开预算地址,不再付款"))),
    }
}

pub fn pay_gate(w: &eravon_watch::Wire<'_>, o: &a1::order::Order) -> Gate {
    pay_gate_seat(w, o).0
}

pub fn pay_gate_seat(w: &eravon_watch::Wire<'_>, o: &a1::order::Order) -> (Gate, Option<eravon_cands::act::Seat>) {
    let refused = |(name, why): Why| (Gate::Refused(eravon_cands::act::Refused { gate: GATE_OFFICE, name, why }), None);
    if let Err(why) = office(w, &o.offer.seller_key, &Money::None) {
        if why.0 != E_OFFER_RETIRED {
            return refused(why);
        }
        match holds_money(w, o) {
            Ok(true) => {}
            Ok(false) => return refused(why),
            Err(unread) => return refused(unread),
        }
    }
    act_gate(w, o)
}

pub const GATE_OFFICE: &str = "seller";

pub fn act_gate(w: &eravon_watch::Wire<'_>, o: &a1::order::Order) -> (Gate, Option<eravon_cands::act::Seat>) {
    if let Err(f) = a1::precheck::not_revoked(w.t, w.table, o, w.logic) {
        return (Gate::Revoked(eravon_cands::act::Refused { gate: a1::precheck::GATE_REVOKED, name: f.name(), why: f.detail() }), None);
    }
    let (unadded, checked) = eravon_watch::act::check_seated(w, o);
    let mut seat = None;
    let gate = match checked {
        Ok(p) => {
            seat = Some(p.seat);
            Gate::Go { unadded }
        }
        Err(r) if stage_gate(&r) => Gate::AwaitStage(r, unadded),
        Err(r) if r.gate == a1::precheck::GATE_REVOKED => Gate::Revoked(r),
        Err(r) if deposit_gate(&r) => Gate::DepositShort(r, unadded),
        Err(r) if r.gate == a1::precheck::GATE_PRICE => Gate::Stale(r),
        Err(r) => Gate::Refused(r),
    };
    (gate, seat)
}

#[cfg(test)]
mod case_tests {
    use super::*;

    #[test]
    fn money_goes_to_the_budget_address_only_while_no_case_stands_there() {
        assert_eq!(case_of(0), Case::Unopened);
        assert!(paid_already(&case_of(0)).is_none(), "no case yet: paying goes on");
        for p in 1..a1::precheck::PHASE_FIRST_TERMINAL {
            assert_eq!(case_of(p), Case::Live(p));
            assert!(paid_already(&case_of(p)).is_some_and(|f| f.name() == "E_V_STATE"), "an opened case holds the money already: phase {p}");
        }
        for p in [a1::precheck::PHASE_FIRST_TERMINAL, 5, 6, 9] {
            assert_eq!(case_of(p), Case::Ended(p));
            let f = paid_already(&case_of(p)).expect("refused");
            assert!(f.name() == "E_V_STATE" && f.detail().contains(&p.to_string()), "victim: a buyer whose settled order is paid a second time into a budget address the money has left: {}", f.detail());
        }
    }
}
