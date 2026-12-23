use super::*;

pub(super) fn product_save(c: &Ctx, f: &Flags) -> R<Out> {
    store(c, f, false)
}

pub(super) fn product_publish(c: &Ctx, f: &Flags) -> R<Out> {
    if let Some(fp) = f.opt("--bundle") {
        return super::bundle::bundle_publish(c, f, &fp);
    }
    store(c, f, true)
}

pub(super) struct KeySend<'a> {
    pub c: &'a Ctx,
    pub f: &'a Flags,
    pub w: &'a shared::Wire,
    pub who: &'a str,
    pub rows: Vec<Out>,
    pub held: Option<a1::call::Call>,
    pub last: Option<String>,
}

impl eravon_goods::goods::Sender for KeySend<'_> {
    fn send(&mut self, call: &a1::call::Call) -> Result<String, (String, String)> {
        if !crate::send::asked(self.f) {
            self.held = Some(call.clone());
            return Err((NOT_SENT.into(), "没给 --send true,故只把这一笔的字节交出来".into()));
        }
        let d = crate::send::deliver(self.c, self.f, self.w, self.who, call, "0").map_err(|e| (e.name().to_string(), e.detail()))?;
        self.rows.push(Out::O(d.rows()));
        self.last = Some(d.tx_hash.clone());
        d.outcome()
    }

    fn sent(&self) -> Option<String> {
        self.last.clone()
    }
}

fn held_rows(held: &Option<a1::call::Call>) -> Vec<(&'static str, Out)> {
    match held {
        Some(c) => {
            let mut v = shared::tx_rows(c, "0");
            v.push(("sent", Out::B(false)));
            v.push(("why", Out::S("没给 --send true,故只把这一笔的字节交出来".into())));
            v
        }
        None => Vec::new(),
    }
}

pub(super) fn product_post(c: &Ctx, f: &Flags) -> R<Out> {
    sent_each(c, f, Sending::Post)
}

pub(super) fn product_revoke(c: &Ctx, f: &Flags) -> R<Out> {
    sent_each(c, f, Sending::Revoke)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sending {
    Post,
    Revoke,
}

pub(super) fn vault_said(c: &Ctx, w: &crate::shared::Wire, who: &str) -> Option<(&'static str, Out)> {
    let fund = eravon_goods::fund::elsewhere(&c.data, who)?;
    Some(("vaultRegistered", eravon_goods::fund::registered(&w.t, &w.table, &w.logic, who, &fund).map_or(Out::Null, Out::B)))
}

fn sent_each(c: &Ctx, f: &Flags, how: Sending) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let id = f.opt("--id").ok_or_else(|| Fault::Arg("要 --id".into()))?;
    let pieces = group_pieces(c, &who, &id)?;
    let chosen: Vec<eravon_goods::goods::Row> = match c.asked {
        Some(ch) => vec![on_chain(&pieces, ch)?],
        None => pieces.iter().filter(|r| match how {
            Sending::Post => !r.draft && !r.revoked && (r.pending.iter().any(|p| p == eravon_goods::goods::POST) || r.fault.as_ref().is_some_and(|x| x.kind == eravon_goods::goods::Sent::Post) || r.id == id),
            Sending::Revoke => !r.draft && !r.revoked,
        }).cloned().collect(),
    };
    if chosen.is_empty() && crate::send::asked(f) {
        let named = match pieces.iter().find(|r| r.id == id) {
            Some(r) if r.revoked => "已撤下",
            Some(r) if r.draft => "是草稿",
            _ => "不待上板",
        };
        let rest = if pieces.len() > 1 { ",同组其余各件也没有待办的" } else { "" };
        let why = match how {
            Sending::Post => format!("{id} {named}{rest},没有一件可上板;草稿照存"),
            Sending::Revoke => format!("{id} {named}{rest},没有一件可撤下"),
        };
        return Err(goods_down(eravon_goods::goods::Fault::Nothing(why)));
    }
    let signer = eravon_goods::sign::Signer::of(None, &who);
    let registries = f.many("--registry");
    let mut each: Vec<(eravon_goods::goods::Row, R<Vec<(&'static str, Out)>>)> = Vec::new();
    let mut gone: Vec<Option<String>> = Vec::new();
    for r in chosen {
        let mut out = None;
        let got = (|| -> R<Vec<(&'static str, Out)>> {
            let w = shared::wire_on(f, c, Some(&who), r.chain)?;
            let g = goods_ctx_on(c, f, &who, &signer, &registries, r.chain);
            let mut s = KeySend { c, f, w: &w, who: &who, rows: Vec::new(), held: None, last: None };
            let mut rows: Vec<(&'static str, Out)> = Vec::new();
            let r2 = match how {
                Sending::Post => eravon_goods::goods::post(&g, &r.id, &mut s).map(|p| vec![("expiry", Out::N(p.expiry)), ("link", Out::S(p.link)), ("postedHash", Out::S(p.hash)), ("postedTx", Out::S(p.tx)), ("sent", Out::B(true))]),
                Sending::Revoke => eravon_goods::goods::revoke(&g, &r.id, &mut s).map(|tx| vec![("revoked", Out::S(tx)), ("sent", Out::B(true))]),
            };
            match r2 {
                Ok(x) => rows.extend(x),
                Err(eravon_goods::goods::Fault::Unsent { name, .. }) if name == NOT_SENT => rows.extend(held_rows(&s.held)),
                Err(e) => {
                    out = s.last.clone();
                    return Err(goods_down(e));
                }
            }
            rows.push(("txs", Out::A(s.rows)));
            if how == Sending::Post {
                rows.extend(vault_said(c, &w, &who));
            }
            rows.extend(w.rows());
            Ok(rows)
        })();
        each.push((r, got));
        gone.push(out);
    }
    let lead = each.iter().position(|(r, _)| r.id == id).or(if each.is_empty() { None } else { Some(0) });
    let chains: Vec<Out> = each.iter().zip(&gone).map(|((r, got), tx)| piece_answer(r, got, tx.as_deref())).collect();
    if let Some((_, Err(e))) = each.iter().find(|(r, g)| r.id == id && g.is_err()).or_else(|| each.iter().find(|(_, g)| g.is_err())) {
        return Err(Fault::Group { stop: Box::new(e.clone()), chains: crate::fault::Rows(chains) });
    }
    let mut rows = vec![("id", Out::S(id.clone()))];
    if let Some((_, Ok(x))) = lead.and_then(|i| each.get(i)) {
        rows.extend(x.iter().cloned());
    }
    rows.push(("chains", Out::A(chains)));
    Ok(ok(rows))
}

fn sent_why(e: &Fault, tx: Option<&str>) -> Vec<(&'static str, Out)> {
    let mut m = vec![("sent", Out::B(tx.is_some())), ("why", Out::O(e.extra().into_iter().chain([("detail", Out::S(e.detail()))]).collect::<Vec<_>>()))];
    m.extend(tx.map(|t| ("tx", Out::S(t.to_string()))));
    m
}

fn piece_answer(r: &eravon_goods::goods::Row, got: &R<Vec<(&'static str, Out)>>, tx: Option<&str>) -> Out {
    let mut m: Vec<(&'static str, Out)> = vec![("chainId", Out::N(r.chain)), ("id", Out::S(r.id.clone()))];
    match got {
        Ok(rows) => m.extend(rows.iter().filter(|(k, _)| *k != "txs" && *k != "endpointCount" && *k != "endpointSource").cloned()),
        Err(e) => m.extend(sent_why(e, tx)),
    }
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

pub(super) fn group_pieces(c: &Ctx, who: &str, id: &str) -> R<Vec<eravon_goods::goods::Row>> {
    eravon_goods::goods::pieces_of(&c.data, who, id).map_err(record_down)
}

fn chains_said(pieces: &[eravon_goods::goods::Row]) -> String {
    pieces.iter().map(|r| r.chain.to_string()).collect::<Vec<_>>().join("、")
}

pub(super) fn on_chain(pieces: &[eravon_goods::goods::Row], chain: u64) -> R<eravon_goods::goods::Row> {
    pieces.iter().find(|r| r.chain == chain).cloned().ok_or_else(|| Fault::Arg(format!("这件商品在 --chain {chain} 上没有一件;它在这几条链上:{}", chains_said(pieces))))
}

pub(super) fn one_piece(c: &Ctx, who: &str, id: &str) -> R<eravon_goods::goods::Row> {
    let pieces = group_pieces(c, who, id)?;
    match (c.asked, pieces.as_slice()) {
        (Some(ch), _) => on_chain(&pieces, ch),
        (None, [one]) => Ok(one.clone()),
        (None, _) => Err(Fault::Arg(format!("这件商品在几条链上:{};用 --chain 指一条", chains_said(&pieces)))),
    }
}

pub(super) fn goods_ctx_on<'a>(c: &'a Ctx, f: &Flags, who: &'a str, signer: &'a eravon_goods::sign::Signer, registries: &'a [String], chain: u64) -> eravon_goods::goods::Ctx<'a> {
    eravon_goods::goods::Ctx { data: &c.data, writer: &c.writer, now: c.now, me: who, registries, signer, route: shared::route_on(f, c, Some(who), chain), chain, mark: None }
}

fn chains_asked(c: &Ctx, f: &Flags, id: Option<&str>, who: &str) -> R<(Vec<u64>, bool)> {
    let given: Vec<u64> = f.many("--publish-chain").iter().map(|x| x.trim().parse::<u64>().map_err(|_| Fault::Arg(format!("--publish-chain 要链号,给的是 {x:?}")))).collect::<R<_>>()?;
    let every = match f.one("--every-chain") {
        None => None,
        Some("true") => Some(true),
        Some("false") => Some(false),
        Some(v) => return Err(Fault::Arg(format!("--every-chain 只收 true 或 false,给的是 {v:?}"))),
    };
    if !given.is_empty() && every.is_some() {
        return Err(Fault::Arg("--publish-chain 与 --every-chain 只给一个:开了在所有链同时上架,发布链即这个家的全部链".into()));
    }
    let home: Vec<u64> = if c.trade.is_empty() { vec![c.chain] } else { c.trade.clone() };
    let pieces = match id {
        Some(i) => match eravon_goods::goods::pieces_of(&c.data, who, i) {
            Ok(x) => x,
            Err(eravon_goods::goods::Fault::Missing(_)) => Vec::new(),
            Err(e) => return Err(goods_down(e)),
        },
        None => Vec::new(),
    };
    let was_every = pieces.iter().any(|r| r.every);
    let every = every.unwrap_or(was_every);
    let chains = if every {
        home.clone()
    } else if !given.is_empty() {
        given
    } else if !pieces.is_empty() {
        let live: Vec<u64> = pieces.iter().filter(|r| !r.revoked).map(|r| r.chain).collect();
        if live.is_empty() { pieces.iter().map(|r| r.chain).collect() } else { live }
    } else {
        vec![c.asked.unwrap_or_else(|| eravon_vault::store::home_settings(&c.data, who).ok().flatten().filter(|s| !s.chains.is_empty()).map_or(c.chain, |s| eravon_vault::chains::publish_chain(&s)))]
    };
    for x in &chains {
        crate::shared::trade_closed(c, *x)?;
    }
    if let Some(x) = chains.iter().find(|x| !home.contains(x)) {
        return Err(Fault::Down { layer: "desk", token: crate::deskops::chain::E_CHAIN_NOT_ADDED.into(), why: format!("这个家没添过链 {x}:先用 chain-add 添它") });
    }
    Ok((chains, every))
}

fn chain_tokens(f: &Flags) -> R<Vec<(u64, String)>> {
    f.many("--chain-token")
        .iter()
        .map(|x| {
            let (ch, t) = x.split_once('=').ok_or_else(|| Fault::Arg(format!("--chain-token 要「链号=币」,给的是 {x:?}")))?;
            let ch = ch.trim().parse::<u64>().map_err(|_| Fault::Arg(format!("--chain-token 要「链号=币」,链号不是整数:{x:?}")))?;
            Ok((ch, t.trim().to_string()))
        })
        .collect()
}

fn store(c: &Ctx, f: &Flags, publish: bool) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let id = f.opt("--id");
    let (chains, every) = chains_asked(c, f, id.as_deref(), &who)?;
    let from = match &id {
        Some(i) => match eravon_goods::goods::piece_chain(&c.data, &who, i) {
            Ok(on) => on,
            Err(eravon_goods::goods::Fault::Missing(_)) => chains.first().copied().unwrap_or(c.chain),
            Err(e) => return Err(goods_down(e)),
        },
        None => chains.first().copied().unwrap_or(c.chain),
    };
    let mut d = match (f.opt("--draft-file"), &id) {
        (Some(p), _) => {
            let b = home::read_bounded(&p)?;
            eravon_goods::draft::Draft::open(&b, from).ok_or_else(|| Fault::Arg(format!("{p} 不是一份读得回的商品稿")))?
        }
        (None, Some(i)) => match eravon_goods::goods::load_edit(&c.data, &who, i) {
            Ok(d) => d,
            Err(eravon_goods::goods::Fault::Missing(_)) => eravon_goods::draft::Draft::default(),
            Err(e) => return Err(goods_down(e)),
        },
        (None, None) => eravon_goods::draft::Draft::default(),
    };
    let session = c.session(f.one("--passcode"))?;
    if let Some(v) = f.one("--series-id") {
        let known = eravon_goods::series::known(&eravon_goods::series::stages(&c.data, &who), id.as_deref());
        eravon_goods::series::pick(&mut d, v, &known).map_err(|n| Fault::Down { layer: "S1", token: n.name().to_string(), why: n.detail() })?;
    }
    for (k, cell) in [("--title", "name"), ("--price", "price"), ("--note", "description"), ("--t1", "t1"), ("--t1h", "t1h"), ("--t1m", "t1m"), ("--t2", "t2"), ("--t2h", "t2h"), ("--t2m", "t2m"), ("--stage", "stage"), ("--stages", "stages")] {
        if let Some(v) = f.one(k) {
            d.set(cell, v);
        }
    }
    for (k, cell) in [("--auto-open", eravon_goods::draft::AUTO_OPEN), ("--auto-relist", eravon_goods::draft::AUTO_RELIST)] {
        let Some(v) = f.one(k) else { continue };
        if !d.set(cell, v) || v.is_empty() {
            return Err(Fault::Arg(format!("{k} takes true or false, not {v:?}")));
        }
        if let Some(i) = id.as_deref().filter(|i| eravon_goods::goods::on_disk(&c.data, &who, i)) {
            let on = Some(v == "true");
            let set: fn(&str, &str, &str, u64, &str, Option<bool>) -> Result<usize, eravon_goods::goods::Fault> = if cell == eravon_goods::draft::AUTO_OPEN { eravon_goods::opening::set_auto_open } else { eravon_goods::opening::set_auto_relist };
            set(&c.data, &c.writer, &who, c.now, i, on).map_err(goods_down)?;
        }
    }
    let limit_down = |(token, why): eravon_watch::Why| Fault::Down { layer: "S1", token, why };
    if let Some(v) = f.one("--limit-orders") {
        if !d.set(eravon_goods::draft::LIMIT_ORDERS, v) {
            return Err(Fault::Arg(format!("--limit-orders 只收 true 或 false,给的是 {v:?}")));
        }
        if d.limit_orders && f.one("--max-orders").is_none() {
            if let Some(cap) = eravon_watch::limit::turned_on(&c.data, &c.writer, &who, c.now, id.as_deref()).map_err(limit_down)? {
                d.max_orders = Some(cap);
            }
        }
    }
    if let Some(v) = f.one("--max-orders") {
        let cap = eravon_watch::limit::set(&c.data, &c.writer, &who, c.now, id.as_deref(), v).map_err(limit_down)?;
        d.max_orders = Some(cap);
    }
    if publish {
        eravon_watch::limit::publishable(&c.data, &who, id.as_deref(), &d).map_err(limit_down)?;
    }
    let signer = eravon_goods::sign::Signer::of(Some(&session), &who);
    let registries = f.many("--registry");
    let make = |chain: u64| goods_ctx_on(c, f, &who, &signer, &registries, chain);
    let act = if publish { eravon_goods::goods::Act::Publish } else { eravon_goods::goods::Act::Save };
    let set = chain_tokens(f)?;
    let own = id.as_deref().and_then(|i| {
        let pieces = eravon_goods::goods::pieces_of(&c.data, &who, i).ok()?;
        let lead = eravon_goods::goods::load_edit(&c.data, &who, i).ok()?;
        Some(eravon_goods::goods::own_cands(&c.data, &who, &pieces, i, &lead.cands))
    });
    let (done, plan) = eravon_goods::goods::save_group(&make, id.as_deref(), &d, from, &chains, every, &set, own.as_deref().unwrap_or_default(), act).map_err(goods_down)?;
    let mut each: Vec<(u64, R<(eravon_goods::goods::Saved, Vec<(&'static str, Out)>)>)> = Vec::new();
    let sending = publish && crate::send::asked(f);
    let mut gone: std::collections::BTreeMap<u64, String> = std::collections::BTreeMap::new();
    for x in done {
        let mut proposed = false;
        let got = match x.got {
            Err(e) => Err(goods_down(e)),
            Ok(mut sv) => {
                if let Some(m) = sv.verdict.missing.iter().find(|m| m.name.starts_with(eravon_goods::series::E_SERIES)) {
                    Err(Fault::Down { layer: "S1", token: m.name.clone(), why: format!("{}({})", m.detail, m.cell) })
                } else {
                    let mut post_rows: Vec<(&'static str, Out)> = Vec::new();
                    let posted = if publish && sv.pending.iter().any(|p| p == eravon_goods::goods::POST) {
                        (|| -> R<()> {
                            let w = shared::wire_on(f, c, Some(&who), x.chain)?;
                            let g = make(x.chain);
                            let mut s = KeySend { c, f, w: &w, who: &who, rows: Vec::new(), held: None, last: None };
                            let r = eravon_goods::goods::post(&g, &sv.id, &mut s);
                            let mut out = Ok(());
                            match r {
                                Ok(p) => {
                                    sv.link = Some(p.link);
                                    sv.link_state = None;
                                    sv.pending.retain(|q| q != eravon_goods::goods::POST);
                                    post_rows.extend([("postedHash", Out::S(p.hash)), ("postedTx", Out::S(p.tx))]);
                                }
                                Err(eravon_goods::goods::Fault::Unsent { name, .. }) if name == NOT_SENT => post_rows.extend(held_rows(&s.held)),
                                Err(eravon_goods::goods::Fault::Proposes(_)) => proposed = true,
                                Err(e) => {
                                    gone.extend(s.last.clone().map(|tx| (x.chain, tx)));
                                    out = Err(goods_down(e));
                                }
                            }
                            post_rows.push(("txs", Out::A(s.rows)));
                            post_rows.extend(vault_said(c, &w, &who));
                            out
                        })()
                    } else {
                        Ok(())
                    };
                    let refused_company = sv.company_refused.as_ref().is_some_and(|(n, _)| !n.is_empty());
                    posted.and_then(|()| match unsent(&sv, &post_rows, sending && (!proposed || refused_company)) {
                        Some(e) => Err(e),
                        None => Ok((sv, post_rows)),
                    })
                }
            }
        };
        each.push((x.chain, got));
    }
    let pieces_now = match each.iter().find_map(|(_, g)| g.as_ref().ok().map(|(sv, _)| sv.id.clone())).or(id.clone()) {
        Some(any) => eravon_goods::goods::pieces_of(&c.data, &who, &any).unwrap_or_default(),
        None => Vec::new(),
    };
    let group = pieces_now.first().map(|r| r.group.clone()).unwrap_or_default();
    let covers: Vec<(u64, Vec<(&'static str, Out)>)> = each.iter().filter_map(|(ch, g)| g.as_ref().ok().map(|(sv, _)| (*ch, cover_rows(eravon_goods::fund::cover(&make(*ch), sv))))).collect();
    let cover_on = |ch: u64| covers.iter().find(|(x, _)| *x == ch).map(|(_, r)| r.clone()).unwrap_or_default();
    let chains_out: Vec<Out> = each
        .iter()
        .map(|(ch, got)| match got {
            Ok((sv, post_rows)) => {
                let mut m = saved_rows(sv, &d);
                m.push(("chainId", Out::N(*ch)));
                m.extend(sent_cells(post_rows));
                m.extend(cover_on(*ch));
                m.sort_by(|a, b| a.0.cmp(b.0));
                Out::O(m)
            }
            Err(e) => {
                let mut m = vec![("chainId", Out::N(*ch))];
                m.extend(sent_why(e, gone.get(ch).map(String::as_str)));
                if let Some(r) = pieces_now.iter().find(|r| r.chain == *ch) {
                    m.push(("id", Out::S(r.id.clone())));
                }
                m.sort_by(|a, b| a.0.cmp(b.0));
                Out::O(m)
            }
        })
        .chain(plan.drop_drafts.iter().map(|(ch, i)| Out::O(vec![("chainId", Out::N(*ch)), ("id", Out::S(i.clone())), ("removed", Out::B(true))])))
        .chain(plan.drop_live.iter().map(|(ch, i)| Out::O(vec![("chainId", Out::N(*ch)), ("id", Out::S(i.clone())), ("revokeWith", Out::S("seller-product-revoke".into()))])))
        .collect();
    let lead_id = id.clone().or_else(|| each.iter().find(|(ch, _)| *ch == from).and_then(|(_, g)| g.as_ref().ok().map(|(sv, _)| sv.id.clone())));
    let failed = each.iter().find(|(ch, g)| g.is_err() && pieces_now.iter().any(|r| r.chain == *ch && Some(&r.id) == lead_id.as_ref())).or_else(|| each.iter().find(|(_, g)| g.is_err()));
    if let Some((_, Err(e))) = failed {
        return Err(Fault::Group { stop: Box::new(e.clone()), chains: crate::fault::Rows(chains_out) });
    }
    let (sv, post_rows) = each.iter().find(|(ch, _)| pieces_now.iter().any(|r| r.chain == *ch && Some(&r.id) == lead_id.as_ref())).or_else(|| each.first()).and_then(|(_, g)| g.as_ref().ok()).ok_or_else(|| Fault::Arg("没有一条发布链".into()))?;
    let r = eravon_goods::goods::record(&c.data, &who, &sv.id).map_err(goods_down)?;
    let mut rows = saved_rows(sv, &d);
    rows.push(("createdAt", Out::N(r.created)));
    rows.push(("updatedAt", Out::N(r.updated)));
    rows.push(("chainId", Out::N(sv.chain)));
    rows.extend(cover_on(sv.chain));
    rows.push(("group", Out::S(group)));
    rows.push(("everyChain", Out::B(every)));
    rows.push(("chains", Out::A(chains_out)));
    rows.extend(post_rows.iter().cloned());
    Ok(ok(rows))
}

fn unsent(sv: &eravon_goods::goods::Saved, post_rows: &[(&'static str, Out)], asked: bool) -> Option<Fault> {
    if !asked || sv.link.is_some() || post_rows.iter().any(|(k, _)| *k == "postedTx") {
        return None;
    }
    if let Some((n, d)) = sv.company_refused.as_ref().filter(|(n, _)| !n.is_empty()) {
        return Some(Fault::Down { layer: "S1", token: n.clone(), why: format!("没有上板,草稿照存:{d}") });
    }
    if let Some(m) = sv.verdict.missing.first() {
        let out: Vec<String> = sv.resolved.excluded.iter().map(|x| format!("{} {}", x.address, x.name)).collect();
        let why = if out.is_empty() { String::new() } else { format!(";排除的候选:{}", out.join(",")) };
        return Some(Fault::Down { layer: "S1", token: m.name.clone(), why: format!("没有上板,草稿照存:{}({}){why}", m.detail, m.cell) });
    }
    if let Some((n, d)) = &sv.link_state {
        return Some(Fault::Down { layer: "S1", token: n.clone(), why: format!("没有上板,草稿照存:{d}") });
    }
    Some(Fault::Down { layer: "S1", token: eravon_goods::link::E_GOODS_LINK_UNPOSTED.to_string(), why: format!("{} 没有上板,草稿照存", sv.id) })
}

fn cover_rows(got: Option<eravon_goods::fund::Cover>) -> Vec<(&'static str, Out)> {
    match got {
        None => Vec::new(),
        Some(eravon_goods::fund::Cover::Short { deposit, token, decimals, fund, allowance, balance }) => {
            let mut m = vec![("allowance", Out::S(allowance.to_dec())), ("balance", Out::S(balance.to_dec())), ("deposit", Out::S(deposit.to_dec())), ("fund", Out::S(fund)), ("token", Out::S(token))];
            if let Some(n) = decimals {
                m.push(("decimals", Out::N(n)));
            }
            m.sort_by(|a, b| a.0.cmp(b.0));
            vec![("depositShort", Out::O(m))]
        }
        Some(eravon_goods::fund::Cover::Unread((name, detail))) => vec![("depositUnread", Out::O(vec![("detail", Out::S(detail)), ("name", Out::S(name))]))],
    }
}

fn sent_cells(post_rows: &[(&'static str, Out)]) -> Vec<(&'static str, Out)> {
    let mut m = vec![("sent", Out::B(post_rows.iter().any(|(k, _)| *k == "postedTx")))];
    m.extend(post_rows.iter().filter(|(k, _)| *k != "txs" && *k != "sent").cloned());
    m
}

fn saved_rows(sv: &eravon_goods::goods::Saved, d: &eravon_goods::draft::Draft) -> Vec<(&'static str, Out)> {
    let (state, state_detail) = sv.link_state.clone().unwrap_or_default();
    let (refused, refused_detail) = sv.company_refused.clone().unwrap_or_default();
    vec![
        ("companyRefused", Out::S(refused)),
        ("companyRefusedDetail", Out::S(refused_detail)),
        ("draft", Out::B(sv.draft)),
        ("excluded", Out::A(sv.resolved.excluded.iter().map(|x| Out::O(vec![("address", Out::S(x.address.clone())), ("detail", Out::S(x.detail.clone())), ("name", Out::S(x.name.clone()))])).collect())),
        ("fees", Out::A(sv.resolved.fees.iter().map(fee_out).collect())),
        ("id", Out::S(sv.id.clone())),
        ("link", Out::S(sv.link.clone().unwrap_or_default())),
        ("linkState", Out::S(state)),
        ("linkStateDetail", Out::S(state_detail)),
        ("missing", Out::A(sv.verdict.missing.iter().map(|m| Out::S(m.cell.clone())).collect())),
        ("pending", Out::A(sv.pending.iter().map(|p| Out::S(p.clone())).collect())),
        ("series", Out::O(match eravon_goods::series::cells(d) {
            Ok(Some(s)) => vec![("id", Out::S(s.id)), ("stage", Out::N(s.stage)), ("stages", Out::N(s.stages))],
            _ => Vec::new(),
        })),
        ("termsHash", Out::S(sv.terms_hash.clone().unwrap_or_default())),
        ("version", Out::N(sv.version)),
    ]
}

pub(super) fn fee_out(f: &eravon_goods::resolve::Fee) -> Out {
    let mut r = vec![("amount", Out::S(f.amount.to_dec())), ("candidate", Out::S(f.candidate.clone())), ("token", Out::S(f.token.clone()))];
    match &f.priced {
        Ok(q) => {
            r.push(("deposit", Out::S(q.deposit.to_dec())));
            r.push(("lf", Out::S(q.lf.to_dec())));
            r.push(("premium", Out::S(q.premium.to_dec())));
            r.push(("pricedAtOpen", Out::B(q.rate.is_some())));
            if let Some(x) = &q.rate {
                r.push(("rateAt", Out::N(x.rate_at)));
            }
        }
        Err((n, d)) => r.push(("why", Out::O(vec![("detail", Out::S(d.clone())), ("name", Out::S(n.clone()))]))),
    }
    r.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(r)
}

pub(super) fn goods_down(e: eravon_goods::goods::Fault) -> Fault {
    let (token, why) = e.said();
    Fault::Down { layer: "S1", token, why }
}

pub(super) fn product_qr(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let asked = f.opt("--id").ok_or_else(|| Fault::Arg("要 --id".into()))?;
    let out = f.opt("--out").ok_or_else(|| Fault::Arg("要 --out".into()))?;
    let piece = one_piece(c, &who, &asked)?;
    let id = piece.id.clone();
    let v = eravon_goods::goods::view(&c.data, &who, &id, c.now).map_err(goods_down)?;
    let Some(link) = v.current_link() else {
        let (name, why) = if v.row.draft {
            ("E_GOODS_DRAFT", "草稿没有链接".to_string())
        } else if !v.row.listed {
            ("E_GOODS_UNLISTED", "已下架,本端不出链接".to_string())
        } else if v.ended_with_the_key() {
            (eravon_goods::goods::E_GOODS_KEY_HANDED_ON, "旧链接已随换钥失效:用新钥重新发布".to_string())
        } else {
            ("E_GOODS_NO_LINK", format!("这一版没有现行链接:{} · 待办 {}", v.link_state, v.pending.join(",")))
        };
        return Err(Fault::Down { layer: "S1", token: name.to_string(), why });
    };
    let side = eravon_goods::link::qr_png(&link.link, &out)
        .map_err(|(n, d)| Fault::Down { layer: "S1", token: n, why: d })?;
    Ok(ok(vec![
        ("bytes", Out::N(link.link.len() as u64)),
        ("budget", Out::N(eravon_literals::constants::QR_BYTE_BUDGET as u64)),
        ("chainId", Out::N(piece.chain)),
        ("id", Out::S(id)),
        ("out", Out::S(out)),
        ("px", Out::N(side as u64)),
        ("version", Out::N(link.version)),
    ]))
}

pub(super) fn product_list(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let mut recs = eravon_goods::goods::records(&c.data, &who).map_err(record_down)?;
    eravon_goods::goods::listed_order(&mut recs);
    let rows = eravon_goods::goods::list(&c.data, &who, "").map_err(record_down)?;
    let want = f.one("--draft");
    let on = c.asked;
    let list: Vec<Out> = recs
        .iter()
        .map(|(_, r)| r)
        .filter(|r| r.kind == Kind::Product)
        .filter(|r| want.is_none_or(|w| r.field("draft").unwrap_or("false") == w))
        .filter_map(|r| rows.iter().find(|x| x.id == r.id).map(|x| (r, x)))
        .filter(|(_, x)| on.is_none_or(|ch| x.chain == ch))
        .map(|(r, x)| piece_row(r, x))
        .collect();
    let order = home_order(c);
    let groups: Vec<Out> = eravon_goods::goods::groups(rows.into_iter().filter(|x| on.is_none_or(|ch| x.chain == ch)).collect(), &order).iter().map(group_out).collect();
    Ok(ok(vec![("count", Out::N(list.len() as u64)), ("groups", Out::A(groups)), ("products", Out::A(list))]))
}

fn home_order(c: &Ctx) -> Vec<u64> {
    if c.chains.is_empty() { vec![c.chain] } else { c.chains.clone() }
}

fn piece_row(r: &eravon_store::record::Record, x: &eravon_goods::goods::Row) -> Out {
    let Out::O(mut m) = r.row() else { return r.row() };
    m.push(("chainId", Out::N(x.chain)));
    m.push(("group", Out::S(x.group.clone())));
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

fn group_out(g: &eravon_goods::goods::Group) -> Out {
    let lead = g.lead_row();
    let mut chains: Vec<Out> = g.pieces.iter().map(|p| Out::O(vec![("chainId", Out::N(p.row.chain)), ("id", Out::S(p.row.id.clone())), ("state", Out::S(p.state.word().into()))])).collect();
    chains.extend(g.waiting.iter().map(|ch| Out::O(vec![("chainId", Out::N(*ch)), ("state", Out::S(eravon_goods::goods::PieceState::Waiting.word().into()))])));
    Out::O(vec![
        ("chains", Out::A(chains)),
        ("count", Out::N(g.count as u64)),
        ("everyChain", Out::B(g.every)),
        ("group", Out::S(g.id.clone())),
        ("lead", Out::S(lead.id.clone())),
        ("name", Out::S(lead.name.clone())),
        ("state", Out::S(g.state.word().into())),
    ])
}

pub(super) fn product_show(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let asked = f.opt("--id").ok_or_else(|| Fault::Arg("要 --id".into()))?;
    let id = match c.asked {
        Some(ch) => on_chain(&group_pieces(c, &who, &asked)?, ch)?.id,
        None => asked,
    };
    let r = eravon_goods::goods::record(&c.data, &who, &id).map_err(record_down)?;
    let pieces = eravon_goods::goods::pieces_of(&c.data, &who, &id).map_err(record_down)?;
    let me = pieces.iter().find(|x| x.id == id).cloned();
    let order = home_order(c);
    let group = eravon_goods::goods::groups(pieces, &order).into_iter().next();
    let mut rows = vec![("product", match &me {
        Some(x) => piece_row(&r, x),
        None => r.row(),
    })];
    if let Some(g) = &group {
        let pieces: Vec<Out> = g
            .pieces
            .iter()
            .map(|p| {
                let x = &p.row;
                let mut m = vec![
                    ("chainId", Out::N(x.chain)),
                    ("draft", Out::B(x.draft)),
                    ("id", Out::S(x.id.clone())),
                    ("listed", Out::B(x.listed)),
                    ("pending", strs(&x.pending)),
                    ("revoked", Out::B(x.revoked)),
                    ("state", Out::S(p.state.word().into())),
                    ("version", Out::N(x.version)),
                ];
                if let Some(fault) = &x.fault {
                    m.push(("sendFault", Out::O(vec![("detail", Out::S(fault.detail.clone())), ("kind", Out::S(fault.kind.word().into())), ("name", Out::S(fault.name.clone()))])));
                }
                if let Ok(v) = eravon_goods::goods::view(&c.data, &who, &x.id, c.now) {
                    m.push(("link", Out::S(v.current_link().map(|l| l.link.clone()).unwrap_or_default())));
                    m.push(("linkState", Out::S(v.link_state.clone())));
                    m.push(("linksEnded", Out::N(v.rekeyed as u64)));
                }
                m.sort_by(|a, b| a.0.cmp(b.0));
                Out::O(m)
            })
            .chain(g.waiting.iter().map(|ch| Out::O(vec![("chainId", Out::N(*ch)), ("state", Out::S(eravon_goods::goods::PieceState::Waiting.word().into()))])))
            .collect();
        rows.push(("group", Out::O(vec![("everyChain", Out::B(g.every)), ("id", Out::S(g.id.clone())), ("pieces", Out::A(pieces)), ("state", Out::S(g.state.word().into()))])));
    }
    rows.extend(left_rows(eravon_watch::limit::left_of(&c.data, &who, &id)));
    Ok(ok(rows))
}

fn left_rows(l: Option<eravon_watch::limit::Left>) -> Vec<(&'static str, Out)> {
    l.map(|l| ("ordersLeft", shared::orders_left(l))).into_iter().collect()
}

pub(super) fn product_left(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let asked = f.opt("--id").ok_or_else(|| Fault::Arg("要 --id".into()))?;
    let entered = f.opt("--orders-left").ok_or_else(|| Fault::Arg("要 --orders-left".into()))?;
    let id = match c.asked {
        Some(ch) => on_chain(&group_pieces(c, &who, &asked)?, ch)?.id,
        None => asked,
    };
    let _session = c.session(f.one("--passcode"))?;
    let cap = eravon_watch::limit::set_on_page(&c.data, &c.writer, &who, c.now, &id, &entered).map_err(|(token, why)| Fault::Down { layer: "S1", token, why })?;
    let mut rows = vec![("id", Out::S(id.clone())), ("maxOrders", Out::N(cap))];
    rows.extend(left_rows(eravon_watch::limit::left_of(&c.data, &who, &id)));
    Ok(ok(rows))
}

fn record_down(e: eravon_goods::goods::Fault) -> Fault {
    match e {
        eravon_goods::goods::Fault::Missing(m) => Fault::from(eravon_store::fault::Fault::Missing(m)),
        eravon_goods::goods::Fault::Store { name, detail } => crate::fault::store_down(name, detail),
        other => goods_down(other),
    }
}

pub(super) fn product_live(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let asked = f.opt("--id").ok_or_else(|| Fault::Arg("要 --id".into()))?;
    let piece = one_piece(c, &who, &asked)?;
    let id = piece.id.clone();
    let b = eravon_goods::goods::live_bytes(&c.data, &who, &id).map_err(goods_down)?;
    let d = eravon_goods::draft::Draft::open(&b, piece.chain).ok_or_else(|| goods_down(eravon_goods::goods::Fault::Form(id.clone())))?;
    let text = String::from_utf8(b).map_err(|_| goods_down(eravon_goods::goods::Fault::Form(id.clone())))?;
    let ladder = d.ladder.iter().map(|t| Out::O(vec![("name", Out::S(t.name.clone())), ("pct", Out::S(t.pct.clone()))])).collect();
    Ok(ok(vec![
        ("cands", strs(&d.cands)),
        ("chainId", Out::N(piece.chain)),
        ("deliveryNote", Out::S(d.delivery_note)),
        ("deliveryPrivate", Out::B(d.delivery_private)),
        ("description", Out::S(d.description)),
        ("draft", Out::S(text)),
        ("goodsPrivate", Out::B(d.goods_private)),
        ("id", Out::S(id)),
        ("ladder", Out::A(ladder)),
        ("name", Out::S(d.name)),
        ("price", Out::S(d.price)),
        ("t1", Out::S(d.t1)),
        ("t1h", Out::S(d.t1h)),
        ("t1m", Out::S(d.t1m)),
        ("t2", Out::S(d.t2)),
        ("t2h", Out::S(d.t2h)),
        ("t2m", Out::S(d.t2m)),
        ("token", Out::S(d.token)),
    ]))
}

pub(super) fn product_link(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let terms = home::read_bounded(&f.opt("--terms").ok_or_else(|| Fault::Arg("要 --terms".into()))?)?;
    let t = k2::doc::terms(&terms).map_err(Fault::from)?;
    let sigs = f.many("--judge-sig");
    let guild_sigs = f.many("--guild-sig");
    if sigs.len() != t.judges.len() || guild_sigs.len() != t.guilds.len() {
        return Err(Fault::Arg(format!(
            "要 {} 枚 --judge-sig 与 {} 枚 --guild-sig,给了 {} 与 {}",
            t.judges.len(),
            t.guilds.len(),
            sigs.len(),
            guild_sigs.len()
        )));
    }
    let panels = f.many("--guild-panel");
    let seqs = f.many("--guild-seq").iter().map(|v| v.trim().parse::<u64>().map_err(|_| Fault::Arg(format!("--guild-seq 要是十进制整数:{v}")))).collect::<R<Vec<u64>>>()?;
    for (flag, n) in [("--guild-panel", panels.len()), ("--guild-seq", seqs.len())] {
        if n != t.guilds.len() && !(flag == "--guild-seq" && n == 0) {
            return Err(Fault::Arg(format!("要 {} 枚 {flag}(条款里每家行会各一,按条款的次序),给了 {n}", t.guilds.len())));
        }
    }
    let now: Vec<eravon_goods::resolve::GuildEl> = t
        .guilds
        .iter()
        .enumerate()
        .map(|(i, g)| eravon_goods::resolve::GuildEl {
            pointer: g.address.clone(),
            amanah_hash: g.amanah_hash.clone(),
            quote: String::new(),
            seq: seqs.get(i).copied().unwrap_or(0),
            panel_hash: panels[i].clone(),
            text: String::new(),
        })
        .collect();
    let all_sigs: Vec<String> = sigs.into_iter().chain(guild_sigs).collect();
    let bytes = eravon_goods::link::listing(&terms, &all_sigs, &now).map_err(|(n, d)| Fault::Down { layer: "S1", token: n, why: d })?;
    let id = record_id(Kind::Payload, f.opt("--id"), &hex(&t.terms_hash)[2..18]);
    crate::write::free(&f.one("--out").map(|p| (p, bytes.as_slice())).into_iter().collect::<Vec<_>>())?;
    let s = c.write()?;
    s.put(&who, Kind::Payload, &id, &[("termsHash".into(), hex(&t.terms_hash))], &[(eravon_goods::goods::PART_LISTING.into(), bytes.clone())], c.now)?;
    if let Some(p) = f.one("--out") {
        crate::write::land(p, &bytes)?;
    }
    Ok(ok(vec![("bytes", Out::N(bytes.len() as u64)), ("id", Out::S(id)), ("termsHash", Out::S(hex(&t.terms_hash)))]))
}

pub(super) fn product_resign(c: &Ctx, f: &Flags) -> R<Out> {
    let (doc, a) = terms_built(c, f)?;
    let b = offer_signed(c, f, &doc, &f.opt("--out").unwrap_or_default())?;
    Ok(ok(vec![("offers", b), ("terms", a)]))
}

pub(crate) fn record_id(kind: Kind, given: Option<String>, fallback: &str) -> String {
    let base = given.unwrap_or_else(|| fallback.to_string());
    let tag = match kind {
        Kind::TermsDocument => "terms-",
        Kind::OfferSignature => "sig-",
        Kind::Payload => "listing-",
        _ => "",
    };
    format!("{tag}{base}")
}

#[cfg(test)]
mod tests {
    fn member(rows: &[(&'static str, eravon_literals::json::Out)]) -> String {
        String::from_utf8(eravon_literals::json::write(&eravon_literals::json::Out::O(rows.to_vec()))).unwrap_or_default()
    }

    #[test]
    fn the_product_answer_carries_the_orders_left_in_each_state_and_none_with_the_limit_off() {
        use eravon_watch::limit::Left;
        assert_eq!(member(&super::left_rows(Some(Left::Cap(2)))), r#"{"ordersLeft":{"n":2,"state":"cap"}}"#, "never published: the cap");
        assert_eq!(member(&super::left_rows(Some(Left::Left(1)))), r#"{"ordersLeft":{"n":1,"state":"left"}}"#, "victim: a seller selling from the command line who cannot read how many orders are left");
        assert_eq!(member(&super::left_rows(Some(Left::Revoked))), r#"{"ordersLeft":{"n":0,"state":"revoked"}}"#, "taken down");
        assert!(super::left_rows(None).is_empty(), "limit off: no member");
    }

    #[test]
    fn a_save_answer_names_a_short_deposit_or_an_unread_one_and_says_nothing_when_enough() {
        use eravon_goods::fund::Cover;
        use eravon_terms::u256::U256;
        assert!(super::cover_rows(None).is_empty(), "enough: nothing");
        let short = Cover::Short { deposit: U256::from_u64(300), token: "0xc2".into(), decimals: Some(6), fund: "0xc4".into(), allowance: U256::from_u64(100), balance: U256::from_u64(500) };
        assert_eq!(member(&super::cover_rows(Some(short))), r#"{"depositShort":{"allowance":"100","balance":"500","decimals":6,"deposit":"300","fund":"0xc4","token":"0xc2"}}"#, "victim: a seller saving from the command line, told only at a buyer's precheck that the vault cannot cover the deposit");
        assert_eq!(member(&super::cover_rows(Some(Cover::Unread(("E_CHAIN_TRANSPORT".into(), "节点不答".into()))))), r#"{"depositUnread":{"detail":"节点不答","name":"E_CHAIN_TRANSPORT"}}"#, "not read: said so, not left out as if enough");
    }

    #[test]
    fn a_locked_record_read_answers_as_a_locked_store_read() {
        let straight = crate::fault::Fault::from(eravon_store::fault::Fault::NoKey("锁着".into()));
        let through = super::record_down(eravon_goods::goods::Fault::from(eravon_store::fault::Fault::NoKey("锁着".into())));
        let token = |f: &crate::fault::Fault| match f {
            crate::fault::Fault::Down { token, .. } => token.clone(),
            other => other.name().to_string(),
        };
        assert_eq!(token(&through), token(&straight));
        assert_eq!(token(&through), "E_VAULT_LOCKED");
        let other = super::record_down(eravon_goods::goods::Fault::from(eravon_store::fault::Fault::Io("盘读不成".into())));
        assert_eq!(token(&other), "E_STORE_IO");
    }

    #[test]
    fn a_post_that_went_out_and_was_not_read_back_is_told_as_sent_with_its_transaction() {
        let e = crate::fault::Fault::Down { layer: "S1", token: "E_GOODS_CHAIN".into(), why: "eth_getTransactionReceipt".into() };
        let said = |tx: Option<&str>| {
            let mut m = super::sent_why(&e, tx);
            m.sort_by(|a, b| a.0.cmp(b.0));
            String::from_utf8(eravon_literals::json::write(&eravon_literals::json::Out::O(m))).unwrap_or_default()
        };
        assert!(said(Some("0xaa")).contains(r#""sent":true,"tx":"0xaa""#), "victim: a seller told a product was not sent, who posts it again and pays twice: {}", said(Some("0xaa")));
        assert!(said(None).contains(r#""sent":false"#) && !said(None).contains(r#""tx""#), "{}", said(None));
    }

    #[test]
    fn a_piece_of_a_publish_names_sent_once_whether_the_post_was_held_or_sent() {
        use eravon_literals::json::Out;
        let call = eravon_standard::call::Call { to: "0x00000000000000000000000000000000000000b0".into(), data: vec![1, 2] };
        let held = super::held_rows(&Some(call));
        let posted: Vec<(&'static str, Out)> = vec![("postedHash", Out::S("0xaa".into())), ("postedTx", Out::S("0xbb".into())), ("txs", Out::A(Vec::new()))];
        for (rows, sent) in [(held, false), (posted, true)] {
            let mut m = vec![("chainId", Out::N(1))];
            m.extend(super::sent_cells(&rows));
            m.sort_by(|a, b| a.0.cmp(b.0));
            let bytes = eravon_literals::json::write(&Out::O(m));
            let v = eravon::json::parse_tests_1_3(&bytes).unwrap_or_else(|e| panic!("victim: a script that reads a publish answer strictly: {e:?} {}", String::from_utf8_lossy(&bytes)));
            assert_eq!(v.member("sent"), Some(&eravon::json::Value::Bool(sent)), "{}", String::from_utf8_lossy(&bytes));
            assert!(v.member("txs").is_none(), "{}", String::from_utf8_lossy(&bytes));
        }
    }
}
