use super::*;
use crate::deskops::relist as rl;

struct CliChains<'a> {
    c: &'a Ctx,
    f: &'a Flags,
    who: &'a str,
}

impl rl::Chains for CliChains<'_> {
    fn wire(&self, chain: u64) -> Result<shared::Wire, (String, String)> {
        shared::wire_on(self.f, self.c, Some(self.who), chain).map_err(|e| (e.name().to_string(), e.detail()))
    }

    fn send(&self, _chain: u64, w: &shared::Wire, call: &a1::call::Call) -> Result<String, (String, String)> {
        crate::send::deliver(self.c, self.f, w, self.who, call, "0").map_err(|e| (e.name().to_string(), e.detail()))?.outcome()
    }

    fn ready(&self) -> Result<(), (String, String)> {
        Ok(())
    }
}

fn filter_of(f: &Flags) -> R<rl::Filter> {
    let reason = f.opt("--reason");
    if let Some(r) = &reason
        && !rl::REASONS.contains(&r.as_str())
    {
        return Err(Fault::Arg(format!("--reason takes one of {}, not {r:?}", rl::REASONS.join(", "))));
    }
    Ok(rl::Filter { candidate: f.many("--candidate").into_iter().next(), reason, ids: f.many("--id") })
}

fn item_out(i: &rl::Item) -> Out {
    Out::O(vec![
        ("auto", Out::B(i.auto)),
        ("chainId", Out::N(i.chain)),
        ("fault", i.fault.as_ref().map_or(Out::Null, |(n, w)| Out::O(vec![("detail", Out::S(w.clone())), ("token", Out::S(n.clone()))]))),
        ("feesNew", Out::A(i.fees_new.iter().map(fee_out).collect())),
        ("feesOld", Out::A(i.fees_old.iter().map(fee_out).collect())),
        ("id", Out::S(i.id.clone())),
        ("name", Out::S(i.name.clone())),
        ("reasons", Out::A(i.reasons.iter().map(|r| Out::S(r.clone())).collect())),
        ("state", Out::S(i.state.word().into())),
        ("version", Out::N(i.version)),
    ])
}

pub(crate) fn line_out(l: &rl::Line) -> Out {
    Out::O(vec![("candidate", l.cand.clone().map_or(Out::Null, Out::S)), ("done", Out::N(l.done as u64)), ("reason", Out::S(l.reason.clone())), ("waiting", Out::N(l.waiting as u64))])
}

pub fn gas_out(g: &rl::Gas) -> Out {
    let mut m = vec![("chainId", Out::N(g.chain)), ("enough", Out::B(g.enough)), ("have", Out::S(g.have.clone())), ("need", Out::S(g.need.clone())), ("next", Out::B(g.next)), ("posts", Out::N(g.posts)), ("revokes", Out::N(g.revokes)), ("sends", Out::N(g.sends()))];
    if let Some((n, d)) = &g.unread {
        m.push(("unread", Out::O(vec![("detail", Out::S(d.clone())), ("token", Out::S(n.clone()))])));
    }
    Out::O(m)
}

pub fn done_out(d: &rl::Done) -> Out {
    let mut m = vec![("chainId", Out::N(d.chain)), ("id", Out::S(d.id.clone()))];
    match &d.got {
        Ok(x) => {
            m.push(("done", Out::B(x.done)));
            m.push(("held", Out::A(x.held.iter().map(|h| Out::S(h.clone())).collect())));
            m.push(("link", x.link.clone().map_or(Out::Null, Out::S)));
            m.push(("nextTx", x.next_tx.clone().map_or(Out::Null, Out::S)));
            m.push(("ok", Out::B(true)));
            m.push(("revoked", Out::A(x.revoked.iter().map(|t| Out::S(t.clone())).collect())));
            if let Some(held) = x.vault {
                m.push(("vaultRegistered", held.map_or(Out::Null, Out::B)));
            }
        }
        Err((n, w)) => {
            m.push(("ok", Out::B(false)));
            m.push(("why", Out::O(vec![("detail", Out::S(w.clone())), ("token", Out::S(n.clone()))])));
        }
    }
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

fn read(c: &Ctx, f: &Flags, who: &str) -> R<(Vec<rl::Item>, Vec<(&'static str, Out)>)> {
    let filter = filter_of(f)?;
    let swept = eravon_payways::ways::read(&c.data, who).ok().and_then(|w| w.swept_at);
    let all = rl::items(&c.data, who)?;
    let picked: Vec<rl::Item> = all.iter().filter(|i| filter.takes(i)).cloned().collect();
    let refs: Vec<&rl::Item> = picked.iter().collect();
    let chains = CliChains { c, f, who };
    let mut on: Vec<u64> = refs.iter().filter(|i| i.owes()).map(|i| i.chain).collect();
    on.sort_unstable();
    on.dedup();
    let gas: Vec<Out> = on.iter().map(|ch| gas_out(&rl::gas(&c.data, who, *ch, &refs, &chains))).collect();
    let rows = vec![
        ("feesDigest", Out::S(rl::fees_digest(&refs))),
        ("gas", Out::A(gas)),
        ("items", Out::A(picked.iter().map(item_out).collect())),
        ("lines", Out::A(rl::lines(&all).iter().map(line_out).collect())),
        ("sweptAt", swept.map_or(Out::Null, Out::N)),
    ];
    Ok((picked, rows))
}

pub(super) fn product_updates(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let (_, rows) = read(c, f, &who)?;
    Ok(ok(rows))
}

pub(super) fn product_refresh(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let session = c.session(f.one("--passcode"))?;
    let signer = eravon_goods::sign::Signer::of(Some(&session), &who);
    let registries = f.many("--registry");
    let make = |chain: u64| goods_ctx_on(c, f, &who, &signer, &registries, chain);
    sweep_all(c, &who, &make);
    let (picked, mut rows) = read(c, f, &who)?;
    if !crate::send::asked(f) {
        rows.push(("sent", Out::B(false)));
        rows.sort_by(|a, b| a.0.cmp(b.0));
        return Ok(ok(rows));
    }
    let refs: Vec<&rl::Item> = picked.iter().filter(|i| i.owes()).collect();
    if refs.is_empty() {
        return Err(Fault::Down { layer: "S1", token: rl::E_RELIST_NONE.into(), why: "no product is waiting for an update".into() });
    }
    let digest = rl::fees_digest(&refs);
    let seen = f.opt("--fees-seen").is_some_and(|d| d.eq_ignore_ascii_case(&digest));
    if refs.iter().any(|i| i.fees_moved()) && !seen {
        return Err(Fault::Down { layer: "S1", token: rl::E_RELIST_FEES_UNSEEN.into(), why: format!("fees changed for some products; read them with seller-product-updates and pass --fees-seen {digest}") });
    }
    let chains = CliChains { c, f, who: &who };
    let held = rl::held_by_orders(&c.data, &who);
    let shown = if seen { rl::fees_shown(&refs) } else { Vec::new() };
    let rep = rl::run(&rl::Run { data: &c.data, me: &who, make: &make, chains: &chains, fees_seen: &shown, held: &held }, &refs);
    rows.retain(|(k, _)| *k != "gas");
    rows.push(("gas", Out::A(rep.gas.iter().map(gas_out).collect())));
    rows.push(("done", Out::A(rep.done.iter().map(done_out).collect())));
    rows.push(("allDone", Out::B(rep.all_done())));
    rows.push(("sent", Out::B(true)));
    let undone = undone_of(&rep);
    if !undone.is_empty() {
        return Ok(crate::answer::undone("S1", &undone, rows));
    }
    rows.sort_by(|a, b| a.0.cmp(b.0));
    Ok(ok(rows))
}

fn sweep_all<'a>(c: &Ctx, who: &str, make: &dyn Fn(u64) -> eravon_goods::goods::Ctx<'a>) {
    let mut on: Vec<u64> = eravon_goods::goods::list(&c.data, who, "").map(|rows| rows.iter().filter(|r| eravon_goods::goods::row_on_sale(r)).map(|r| r.chain).collect()).unwrap_or_default();
    on.sort_unstable();
    on.dedup();
    for chain in on {
        let _ = eravon_goods::goods::sweep(&make(chain));
    }
    let _ = eravon_payways::ways::mark_swept(&c.data, &c.writer, c.now, who);
}

pub(super) fn watch_round(c: &Ctx, f: &Flags, who: &str) -> Option<(Out, Vec<(String, String, String)>)> {
    let session = c.session(f.one("--passcode")).ok()?;
    let signer = eravon_goods::sign::Signer::of(Some(&session), who);
    let registries = f.many("--registry");
    let make = |chain: u64| goods_ctx_on(c, f, who, &signer, &registries, chain);
    sweep_all(c, who, &make);
    let items = rl::items(&c.data, who).ok()?;
    let picked = rl::clear_of_orders(&c.data, who, rl::auto_picked(&items));
    if picked.is_empty() {
        return None;
    }
    let chains = CliChains { c, f, who };
    let held = rl::held_by_orders(&c.data, who);
    let rep = rl::run(&rl::Run { data: &c.data, me: who, make: &make, chains: &chains, fees_seen: &[], held: &held }, &picked);
    Some((Out::A(rep.done.iter().map(done_out).collect()), undone_of(&rep)))
}

fn undone_of(rep: &rl::Report) -> Vec<(String, String, String)> {
    rep.done.iter().filter_map(|d| d.got.as_ref().err().map(|(n, w)| (d.id.clone(), n.clone(), w.clone()))).collect()
}

#[cfg(test)]
mod tests {
    use crate::deskops::relist as rl;

    #[test]
    fn a_product_the_update_could_not_send_counts_as_not_done_and_one_held_by_orders_does_not() {
        let moved = |done: bool| rl::Moved { link: None, next_tx: None, revoked: Vec::new(), held: Vec::new(), done, vault: None };
        let rep = rl::Report {
            done: vec![
                rl::Done { id: "p1".into(), chain: 1, got: Ok(moved(true)) },
                rl::Done { id: "p2".into(), chain: 1, got: Ok(moved(false)) },
                rl::Done { id: "p3".into(), chain: 10, got: Err(("E_RELIST_GAS".into(), "no gas".into())) },
            ],
            gas: Vec::new(),
        };
        assert_eq!(super::undone_of(&rep), vec![("p3".to_string(), "E_RELIST_GAS".to_string(), "no gas".to_string())], "victim: a seller told the products were updated while one was never sent; one still held by open orders waits and is not a failure");
        let s = String::from_utf8(eravon_literals::json::write(&crate::answer::undone("S1", &super::undone_of(&rep), Vec::new()))).unwrap_or_default();
        let posted = rl::Done { id: "p4".into(), chain: 10, got: Ok(rl::Moved { vault: Some(Some(false)), ..moved(true) }) };
        let line = |d: &rl::Done| String::from_utf8(eravon_literals::json::write(&super::done_out(d))).unwrap_or_default();
        assert!(line(&posted).contains(r#""vaultRegistered":false"#), "victim: a seller whose product was put up again for a vault that cannot take the deposit");
        assert!(!line(&rep.done[0]).contains("vaultRegistered"), "the seller's own key is the vault: nothing to register");
        assert_eq!(rl::Report { done: vec![posted, rep.done[0].clone()], gas: Vec::new() }.vaults(), vec![(10, Some(false))]);
        assert!(s.contains(r#""downToken":"E_RELIST_GAS""#) && s.contains(r#""layer":"S1""#), "{s}");
    }
}
