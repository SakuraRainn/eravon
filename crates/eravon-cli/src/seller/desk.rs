use super::*;

fn order_at(c: &Ctx, who: &str, instance: &str) -> R<eravon_watch::order::Order> {
    let all = eravon_watch::order::all(&c.data, who).map_err(|(token, why)| Fault::Down { layer: "S4", token, why })?;
    all.into_iter().find(|o| o.instance.eq_ignore_ascii_case(instance)).ok_or_else(|| Fault::Missing(format!("没有实例为 {instance} 的订单")))
}

fn watch_down((token, why): eravon_watch::Why) -> Fault {
    Fault::Down { layer: "S4", token, why }
}

pub(super) fn payways_set(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let flag = |k: &str| -> R<Option<bool>> {
        match f.one(k) {
            None => Ok(None),
            Some("true") => Ok(Some(true)),
            Some("false") => Ok(Some(false)),
            Some(v) => Err(Fault::Arg(format!("{k} 只收 true 或 false,给的是 {v:?}"))),
        }
    };
    let e = eravon_payways::ways::Edit { auto_open: flag("--auto-open")?, open_window: f.opt_int("--open-window")?, buyer_may_open: flag("--buyer-may-open")?, fund: f.opt("--fund"), own: flag("--fund-own")?, auto_relist: flag("--auto-relist")? };
    let saved = crate::deskops::payways::save(&c.data, &c.writer, c.now, &who, &e).map_err(|n| n.fault())?;
    let mut rows = vec![("address", Out::S(who.clone())), ("saved", Out::O(eravon_payways::ways::rows(&saved.ways)))];
    if let Some(n) = saved.pending {
        rows.push(("relist", crate::deskops::relist::moved_by(&c.data, &who, eravon_goods::resign::Reason::Fund, c.now).out()));
        rows.push(("resignsPending", Out::B(n > 0)));
    }
    Ok(ok(rows))
}

pub(super) fn candidate_rename(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let at = f.opt("--candidate").ok_or_else(|| Fault::Arg("要 --candidate".into()))?;
    let label = f.opt("--label").unwrap_or_default();
    eravon_cands::table::rename(&c.data, &c.writer, c.now, &who, &at.to_ascii_lowercase(), &label).map_err(cands_fault)?;
    Ok(ok(vec![("candidate", Out::S(at.to_ascii_lowercase())), ("label", Out::S(label))]))
}

pub(super) fn product_listed(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let id = f.opt("--id").ok_or_else(|| Fault::Arg("要 --id".into()))?;
    let on = match f.one("--on") {
        Some("true") => true,
        Some("false") => false,
        x => return Err(Fault::Arg(format!("--on 只收 true 或 false,给的是 {x:?}"))),
    };
    let pieces = super::goods::group_pieces(c, &who, &id)?;
    let chosen = match c.asked {
        Some(ch) => vec![super::goods::on_chain(&pieces, ch)?],
        None => {
            let live: Vec<eravon_goods::goods::Row> = pieces.iter().filter(|r| !r.draft).cloned().collect();
            if live.is_empty() { pieces.into_iter().filter(|r| r.id == id).collect() } else { live }
        }
    };
    let k = eravon_goods::sign::Signer::locked();
    let mut chains: Vec<Out> = Vec::new();
    let mut stop: Option<Fault> = None;
    for r in &chosen {
        let g = super::goods::goods_ctx_on(c, f, &who, &k, &[], r.chain);
        match eravon_goods::goods::set_listed(&g, &r.id, on) {
            Ok(()) => chains.push(Out::O(vec![("chainId", Out::N(r.chain)), ("id", Out::S(r.id.clone())), ("listed", Out::B(on))])),
            Err(e) => {
                let e = goods_down(e);
                chains.push(Out::O(vec![("chainId", Out::N(r.chain)), ("id", Out::S(r.id.clone())), ("listed", Out::B(!on)), ("why", Out::O(e.extra().into_iter().chain([("detail", Out::S(e.detail()))]).collect::<Vec<_>>()))]));
                if stop.is_none() || r.id == id {
                    stop = Some(e);
                }
            }
        }
    }
    if let Some(e) = stop {
        return Err(Fault::Group { stop: Box::new(e), chains: crate::fault::Rows(chains) });
    }
    Ok(ok(vec![("chains", Out::A(chains)), ("id", Out::S(id)), ("listed", Out::B(on))]))
}

pub(super) fn product_delete(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let id = f.opt("--id").ok_or_else(|| Fault::Arg("要 --id".into()))?;
    let pieces = super::goods::group_pieces(c, &who, &id)?;
    if let Some(live) = pieces.iter().find(|r| !r.draft) {
        return Err(goods_down(eravon_goods::goods::Fault::NotDraft(live.id.clone())));
    }
    let k = eravon_goods::sign::Signer::locked();
    for r in &pieces {
        eravon_goods::goods::delete(&super::goods::goods_ctx_on(c, f, &who, &k, &[], r.chain), &r.id).map_err(goods_down)?;
    }
    Ok(ok(vec![("removed", Out::S(id)), ("removedAll", strs(pieces.iter().map(|r| r.id.clone())))]))
}

pub(super) fn product_export_proposal(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let asked = f.opt("--id").ok_or_else(|| Fault::Arg("要 --id".into()))?;
    let id = super::goods::one_piece(c, &who, &asked)?.id;
    let dir = f.opt("--out").ok_or_else(|| Fault::Arg("要 --out".into()))?;
    let short = eravon_goods::goods::proposal_time(&c.data, &who, &id).map_err(goods_down)?;
    let path = eravon_goods::goods::export_proposal(&c.data, &who, &id, &dir).map_err(goods_down)?;
    let mut m = vec![("file", Out::S(path)), ("id", Out::S(id))];
    if let Some((bound, short)) = short {
        m.push(("timeShort", Out::S(crate::company::ask_say(bound, &short))));
    }
    Ok(ok(m))
}

pub(super) fn pending_bump(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let o = order_at(c, &who, &f.opt("--instance").ok_or_else(|| Fault::Arg("要 --instance".into()))?)?;
    let w = shared::wire(f, c, Some(&who))?;
    let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    let mut p = watch::ActPost::new(c, f, &w, &who);
    let t = eravon_watch::send::bump(&c.data, &c.writer, c.now, &who, &sw, &o.id, &mut p);
    let refused = t.as_ref().ok().and_then(|t| t.refused.clone());
    let r = t.map(|t| t.order.note);
    let mut rows = p.finish("S4", r.clone())?;
    rows.push(("instance", Out::S(o.instance)));
    rows.push(("note", Out::S(r.unwrap_or_default())));
    match refused {
        Some(e) => Ok(super::watch::not_sent(rows, &e)),
        None => Ok(ok(rows)),
    }
}

pub(super) fn pending_void(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let o = order_at(c, &who, &f.opt("--instance").ok_or_else(|| Fault::Arg("要 --instance".into()))?)?;
    let w = shared::wire(f, c, Some(&who))?;
    let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
    let done = eravon_watch::send::void(&c.data, &c.writer, c.now, &who, &who, &sw, &o.id).map_err(watch_down)?;
    Ok(ok(vec![("instance", Out::S(done.instance)), ("note", Out::S(done.note))]))
}

pub(super) fn deliver_save(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let o = order_at(c, &who, &f.opt("--instance").ok_or_else(|| Fault::Arg("要 --instance".into()))?)?;
    let dir = f.opt("--out").ok_or_else(|| Fault::Arg("要 --out".into()))?;
    let d = eravon_deliver::deliver::delivery(&c.data, &who, &o).ok_or_else(|| Fault::Down { layer: "S5", token: "E_DELIVER_ORIGINAL".into(), why: o.instance.clone() })?;
    let paths = eravon_deliver::deliver::save_originals(&d, &dir).map_err(|(token, why)| Fault::Down { layer: "S5", token, why })?;
    Ok(ok(vec![("files", Out::A(paths.into_iter().map(Out::S).collect())), ("instance", Out::S(o.instance))]))
}
