use eravon_literals::json::Out;

use super::face::{obj, opt, pairs, refusal_box, s, said, said_opt};
use crate::house::i18n::{filln, filln_in, get, get_named, library, Key, Lang};
use crate::house::paylink::{Cand, Opened, PayLink, State};
use crate::house::seller::Said;

fn w(lang: Lang, k: Key) -> String {
    get(lang, k).0
}

pub fn money(o: &Opened, lang: Lang, v: &str) -> String {
    crate::house::coin::amount(o.chain_id, lang, v, o.decimals, &o.token, crate::house::coin::Form::Full)
}

pub struct StepRow {
    pub name: &'static str,
    pub title: String,
    pub word: String,
    pub pass: bool,
    pub due: bool,
    pub code: String,
    pub why: String,
}

pub fn step_rows(o: &Opened, lang: Lang) -> Vec<StepRow> {
    o.steps
        .iter()
        .map(|(name, st)| {
            let title = get_named(lang, &format!("pl.step.{name}")).0;
            match st {
                State::Pass => StepRow { name, title, word: w(lang, Key::PlPass), pass: true, due: false, code: String::new(), why: String::new() },
                State::Due => StepRow { name, title, word: w(lang, Key::PlDue), pass: false, due: true, code: String::new(), why: String::new() },
                State::Fail(n, d) => StepRow { name, title, word: w(lang, Key::PlFail), pass: false, due: false, code: super::said::raw_of(n, d), why: super::case::step_why(lang, name, n, d, o.series_held.as_deref().map(|h| (o.chain_id, h))) },
            }
        })
        .collect()
}

pub fn steps_summary(o: &Opened, lang: Lang) -> String {
    w(lang, match crate::house::paylink::checks_of(&o.steps) {
        crate::house::paylink::Checks::Pass => Key::PlAllPass,
        crate::house::paylink::Checks::Due => Key::PlDue,
        crate::house::paylink::Checks::Fail => Key::PlNotPass,
    })
}

pub fn gap_line(o: &Opened, lang: Lang, gap: &str, chain: u64, source: &str) -> String {
    let m = crate::house::coin::amount(chain, lang, gap, o.decimals, &o.token, crate::house::coin::Form::Full);
    if crate::house::i18n::is_phone() { filln_in(lang, Key::PhoneGapShort, &[&m]) } else { format!("{} {} · {} {m}", w(lang, Key::PlGapTo), source, w(lang, Key::PlGapShort)) }
}

pub fn rung_rows(o: &Opened, lang: Lang) -> Vec<(String, String)> {
    o.rungs.iter().enumerate().map(|(i, (b, s_, fb))| (filln(Key::PlRungN, &[&crate::house::buyer_orders::rung_shown(i as u64)]), super::case::rung_say(lang, *b, *s_, *fb))).collect()
}

pub fn cand_who(names: &[(String, String)], lang: Lang, c: &Cand) -> String {
    format!("{} · {}", w(lang, if c.kind == "guild" { Key::CandsGuild } else { Key::PlCands }), super::order::label_of(names, &c.address, Some(c.name.clone())))
}

pub struct CandNote {
    pub note: String,
    pub tip: Option<String>,
    pub unadded: Vec<u64>,
}

pub fn cand_note(o: &Opened, c: &Cand, lang: Lang) -> CandNote {
    let fees_in = |whole: bool| super::case::cand_fees(o, c, lang, whole);
    let (fees, fees_whole) = (fees_in(false), fees_in(true));
    let ruling = format!("{} {}", w(lang, Key::CandsQRuling), super::figure::span_text(c.ruling_window));
    let mut note = if c.note.is_empty() { format!("{ruling} · {fees}") } else { crate::house::paylink::cand_why(c, lang) };
    let note_whole = if c.note.is_empty() { format!("{ruling} · {fees_whole}") } else { note.clone() };
    let short = o.deposit_short.iter().find(|(n, ..)| *n == c.n);
    if let Some((_, name, why)) = short {
        let gap = match crate::house::paylink::deposit_gap(why) {
            Some((vault, have, need)) => filln(Key::PlDepositGap, &[&super::figure::short(&vault), &have, &need]),
            None => crate::house::refusal::line(lang, name, why),
        };
        note = crate::house::i18n::joined(&w(lang, Key::PlDepositShort), &gap);
    }
    let undecided = (c.refusal == eravon_cands::judge::E_LEDGER_UNDECIDED).then(|| eravon_cands::judge::Undecided::of_said(&c.note)).flatten();
    if let Some(u) = &undecided {
        note = crate::house::i18n::joined(&crate::house::refusal::line(lang, &c.refusal, &c.note), &super::case::undecided_word(lang, u));
    } else if !c.unadded.is_empty() {
        note = crate::house::i18n::joined(&note, &super::case::undecided_word(lang, &eravon_cands::judge::Undecided::Unadded(c.unadded.clone())));
    }
    let unadded = match &undecided {
        Some(eravon_cands::judge::Undecided::Unadded(cs)) => cs.clone(),
        _ => Vec::new(),
    };
    let tip = (note != note_whole && c.note.is_empty() && undecided.is_none() && c.unadded.is_empty() && short.is_none()).then_some(note_whole);
    CandNote { note, tip, unadded }
}

pub fn cand_cells(o: &Opened, c: &Cand, lang: Lang) -> Vec<(String, String)> {
    let m = |v: &str| crate::house::coin::pair(o.chain_id, lang, v, o.decimals, &o.token).0;
    let mut v = vec![(w(lang, Key::CandsQRuling), super::figure::span_text(c.ruling_window)), (w(lang, Key::CandsQPremium), m(&c.premium))];
    if c.lf.is_empty() {
        v.push((w(lang, Key::OrdersKvLf), w(lang, Key::CasePricedAtOpen)));
    } else {
        v.push((w(lang, Key::OrdersKvLf), m(&c.lf)));
        v.push((w(lang, Key::PlSellerDeposit), m(&c.deposit)));
    }
    v
}

pub fn add_chain_label(lang: Lang, chain: u64) -> String {
    filln_in(lang, Key::LedgerAddChain, &[&crate::house::coin::chain_name_in(lang, chain, None)])
}

pub fn covenant_rows(o: &Opened, c: &Cand, lang: Lang) -> Option<Vec<(String, String)>> {
    let q = o.quotes.get(c.n)?.as_ref()?;
    let x = eravon_cands::quote::cells(o.chain_id, q, &o.token, &[(o.token.clone(), o.decimals)], lang);
    Some(vec![
        (w(lang, Key::CandsQPremium), x.premium),
        (w(lang, Key::OrdersKvLf), x.lawsuit),
        (w(lang, Key::CandsQRuling), x.ruling_days),
        (w(lang, Key::CandsQLapse), x.lapse),
        (w(lang, Key::CandsQCap), x.cap),
        (w(lang, Key::CandsQAccept), x.accept),
    ])
}

pub fn covenant_unread(lang: Lang, why: &str) -> String {
    format!("{} · {}", w(lang, Key::PlCovenantUnread), library(lang, why))
}

pub fn payout_why(pl: &PayLink, lang: Lang) -> Option<String> {
    pl.payout_said.as_ref().map(|s| super::said::said_line(&s.name, &crate::house::refusal::line(lang, &s.name, &s.detail)))
}

pub fn pay_word(pl: &PayLink) -> Key {
    if pl.opens_only() { Key::BoActOpenCase } else { Key::PlTabPay }
}

pub fn pay_why(pl: &PayLink, lang: Lang) -> String {
    match pl.pay_key() {
        Err(why) => library(lang, why),
        Ok(()) if pl.again().is_some() => w(lang, Key::PlAgainWhy),
        Ok(()) => String::new(),
    }
}

pub fn chosen(pl: &PayLink, o: &Opened) -> Option<Cand> {
    pl.pick.and_then(|n| o.cands.iter().find(|c| c.n == n)).cloned()
}

pub fn lapse_of(pl: &PayLink, c: &Cand) -> String {
    pl.lapses()
        .iter()
        .find(|(a, _, _)| a.eq_ignore_ascii_case(&c.address))
        .map(|(_, _, ck)| match ck {
            Ok(k) => super::case::lapse_word(k.lapse),
            Err(e) => e.clone(),
        })
        .unwrap_or_default()
}

pub fn missing_segments(pl: &PayLink, o: &Opened, lang: Lang) -> Vec<String> {
    let held: Vec<&'static str> = pl.held.iter().map(|(s, _)| *s).collect();
    o.segments.iter().filter(|(s, _)| !held.contains(s)).map(|(s, _)| super::case::seg_name(lang, s)).collect()
}

pub fn fee_rows(o: &Opened, c: &Cand, lang: Lang) -> Vec<(String, (String, String))> {
    let tip = |v: &str| crate::house::coin::pair(o.chain_id, lang, v, o.decimals, &o.token);
    let said_tip = |k: Key, v: &str| {
        let (shown, whole) = tip(v);
        (filln(k, &[&shown]), filln(k, &[&whole]))
    };
    let premium = {
        let (shown, whole) = tip(&c.premium);
        (super::figure::by_seller(lang, &shown), super::figure::by_seller(lang, &whole))
    };
    if c.lf.is_empty() {
        let p = w(lang, Key::PlPricedAtOpen);
        return vec![(w(lang, Key::CandsQPremium), premium), (w(lang, Key::OrdersKvLf), (p.clone(), p))];
    }
    let lf = said_tip(Key::PlFeeLfNote, &c.lf);
    let at_open = |x: String| if c.priced_at_open { format!("{x} · {}", w(lang, Key::PlPricedAtOpen)) } else { x };
    vec![(w(lang, Key::CandsQPremium), premium), (w(lang, Key::OrdersKvLf), (at_open(lf.0), at_open(lf.1))), (w(lang, Key::PlSellerDeposit), said_tip(Key::PlDepositSay, &c.deposit))]
}

pub fn term_line(o: &Opened, lang: Lang) -> String {
    format!("{} · {} {}", super::figure::span_text(o.t1), w(lang, Key::GoodsT2), super::figure::span_text(o.t2))
}

pub enum Paid {
    Ok(String),
    Hint(String, bool),
    GoOrder(String, String),
    Said(Said),
    Quiet,
}

pub fn paid_line(p: &crate::house::paylink::PaidView, o: &Opened, lang: Lang) -> Paid {
    let why_of = |s: &Option<Said>| s.as_ref().map(|s| crate::house::refusal::line(lang, &s.name, &s.detail)).unwrap_or_default();
    match p.stop {
        "opened" => Paid::Ok(w(lang, Key::PlPaidOpened)),
        "awaitSeller" => Paid::Hint(w(lang, Key::PlPaidAwaitSeller), false),
        "awaitStage" => Paid::Hint(w(lang, Key::PlPaidStage), false),
        "openMissed" | "unsure" => {
            let head = w(lang, if p.stop == "openMissed" { Key::PlPaidOpenMissed } else { Key::PlPaidUnsure });
            Paid::GoOrder(crate::house::i18n::joined(&head, &why_of(&p.stale)), p.instance.clone())
        }
        "revoked" => Paid::Hint(w(lang, Key::PlRevoked), true),
        "short" | "feeShort" | "depositShort" => {
            let line = match p.stop {
                "short" => gap_line(o, lang, &p.gap, o.chain_id, &p.short_address),
                "depositShort" => crate::house::i18n::joined(&w(lang, Key::PlDepositShort), &why_of(&p.stale)),
                _ => why_of(&p.stale),
            };
            if p.id.is_empty() {
                Paid::Hint(line, true)
            } else {
                Paid::GoOrder(crate::house::i18n::joined(&w(lang, Key::PlSignedUnpaid), &line), p.instance.clone())
            }
        }
        "locked" => match &p.stale {
            Some(x) => Paid::Said(x.clone()),
            None => Paid::Quiet,
        },
        _ => match &p.stale {
            Some(x) => Paid::Hint(crate::house::i18n::joined(&w(lang, Key::PlPaidStale), &crate::house::refusal::line(lang, &x.name, &x.detail)), true),
            None => Paid::Quiet,
        },
    }
}

pub fn history_rows(lang: Lang, h: &crate::house::history::Hist) -> Option<Result<Vec<(String, String, bool)>, Said>> {
    match h.as_ref()? {
        Ok((who, rs)) => {
            let x = eravon_link::identity::history(rs, who);
            let pending = crate::house::history::pending_of(rs, &x.keys);
            let cases = x.cases.len() + x.documents.iter().map(|d| d.opened.len()).sum::<usize>();
            let mut v = vec![(w(lang, Key::PlHistoryKeys), x.keys.join(" → "), false)];
            if let Some(p) = pending {
                v.push((w(lang, Key::IdRotStClaim), p, true));
            }
            v.push((w(lang, Key::PlHistoryDocs), x.documents.len().to_string(), false));
            v.push((w(lang, Key::PlHistoryAttempts), x.attempts().count().to_string(), false));
            v.push((w(lang, Key::PlHistoryCases), cases.to_string(), false));
            Some(Ok(v))
        }
        Err(e) => Some(Err(e.clone())),
    }
}

pub fn history_title(lang: Lang, who: &str) -> String {
    format!("{} · {}", w(lang, Key::PlHistory), eravon_orders::table::short(who))
}

pub fn history_note(lang: Lang, candidate: bool) -> String {
    if candidate { w(lang, Key::PlHistoryParty) } else { String::new() }
}

pub fn history_out(lang: Lang, who: &str, h: &crate::house::history::Hist, reading: bool, candidate: bool) -> Out {
    let body = match history_rows(lang, h) {
        Some(Ok(v)) => obj(vec![("rows", pairs(&v.into_iter().map(|(k, x, _)| (k, x)).collect::<Vec<_>>())), ("state", s("ok"))]),
        Some(Err(e)) => obj(vec![("box", refusal_box(lang, &super::face::line_of(lang, &e), &e)), ("state", s("error"))]),
        None if reading => obj(vec![("state", s("loading"))]),
        None => obj(vec![("state", s("none"))]),
    };
    obj(vec![("body", body), ("note", if candidate { s(history_note(lang, true)) } else { Out::Null }), ("title", s(history_title(lang, who)))])
}

pub fn text_out(lang: Lang, title: &str, sub: &str, goods: bool, seg: Option<&crate::house::case::Segment>, checked: Option<&Result<String, Said>>, picks: bool) -> Out {
    let text = seg.and_then(|s| s.text.clone());
    let digest = seg.filter(|s| !s.on_board).map(|s| s.hash.clone());
    let mut m = vec![("goods", Out::B(goods)), ("sub", s(sub)), ("title", s(title))];
    match &text {
        None => m.push(("missing", s(w(lang, Key::GoodsTextNotHeld)))),
        Some(t) => {
            let read = eravon_goods::refs::read(t);
            m.push(("body", s(if goods { read.body.clone() } else { t.clone() })));
            m.push(("head", s(w(lang, if goods { Key::PlSegGoods } else { Key::GoodsDeliveryNote }))));
            if goods {
                m.push(("images", Out::A(read.refs.images.iter().map(|im| obj(vec![("name", s(im.name.clone())), ("sha256", s(im.sha256.clone()))])).collect())));
                m.push(("page", opt(read.refs.page.clone())));
                m.push(("checked", match checked {
                    Some(Ok(n)) => obj(vec![("line", s(filln(Key::GoodsImageSame, &[n]))), ("ok", Out::B(true))]),
                    Some(Err(x)) => obj(vec![("line", s(x.detail.clone())), ("ok", Out::B(false))]),
                    None => Out::Null,
                }));
            }
        }
    }
    m.push(("digest", match digest {
        Some(d) => obj(vec![("k", s(w(lang, if goods { Key::CaseGoodsDigest } else { Key::CaseDeliveryDigest }))), ("v", s(d))]),
        None => Out::Null,
    }));
    m.push(("pick", Out::B(picks && text.is_none())));
    obj(m)
}

fn amount_pair(o: &Opened, lang: Lang, v: &str) -> Out {
    super::face::amount(&crate::house::coin::pair(o.chain_id, lang, v, o.decimals, &o.token))
}

pub fn opened_out(sh: &crate::shell::Shell, pl: &PayLink, o: &Opened, lang: Lang) -> Out {
    let steps: Vec<Out> = step_rows(o, lang)
        .into_iter()
        .map(|r| obj(vec![("code", s(r.code)), ("name", s(r.name)), ("due", Out::B(r.due)), ("pass", Out::B(r.pass)), ("title", s(r.title)), ("why", s(r.why)), ("word", s(r.word))]))
        .collect();
    let goods = pl.segment(true);
    let delivery = pl.segment(false);
    let st = |x: &Option<crate::house::case::Segment>| x.as_ref().map(super::case::seg_state).unwrap_or_default();
    let page = goods.as_ref().and_then(|g| g.text.as_deref()).and_then(|x| eravon_goods::refs::read(x).refs.page);
    let described = if goods.is_some() || delivery.is_some() { obj(vec![("delivery", s(st(&delivery))), ("goods", s(st(&goods))), ("page", opt(page))]) } else { Out::Null };
    let cands: Vec<Out> = o
        .cands
        .iter()
        .map(|c| {
            let n = cand_note(o, c, lang);
            let plain = c.note.is_empty() && !o.deposit_short.iter().any(|(x, ..)| *x == c.n);
            obj(vec![
                ("address", s(c.address.clone())),
                ("addChains", Out::A(n.unadded.iter().map(|ch| obj(vec![("chain", Out::N(*ch)), ("label", s(if n.unadded.len() == 1 { w(lang, Key::PlAddChain) } else { add_chain_label(lang, *ch) }))])).collect())),
                ("cells", pairs(&cand_cells(o, c, lang))),
                ("choosable", Out::B(c.choosable)),
                ("guild", Out::B(c.kind == "guild")),
                ("label", s(c.label())),
                ("n", Out::N(c.n as u64)),
                ("note", s(if plain && n.unadded.is_empty() { String::new() } else { n.note })),
                ("on", Out::B(pl.pick == Some(c.n))),
                ("pricedAtOpen", Out::B(c.priced_at_open || c.lf.is_empty())),
                ("who", s(cand_who(&sh.desk.cand_names.2, lang, c))),
            ])
        })
        .collect();
    let picked = chosen(pl, o);
    let covenant = picked.as_ref().filter(|c| c.kind == "guild").map_or(Out::Null, |c| {
        obj(vec![
            ("rows", covenant_rows(o, c, lang).map_or(Out::Null, |v| pairs(&v))),
            ("text", match &c.covenant {
                Some(Ok(t)) => s(t.clone()),
                _ => Out::Null,
            }),
            ("unread", match &c.covenant {
                Some(Err(why)) => s(covenant_unread(lang, why)),
                _ => Out::Null,
            }),
            ("loading", Out::B(c.covenant.is_none())),
        ])
    });
    let lapses: Vec<Out> = pl
        .lapses()
        .into_iter()
        .map(|(a, guild, ck)| {
            let title = super::case::lapse_who(&pl.cand_label(&a), guild);
            match ck {
                Ok(k) => obj(vec![("key", s(a)), ("sub", s(super::case::lapse_windows(&k))), ("title", s(title)), ("word", s(super::case::lapse_word(k.lapse)))]),
                Err(e) => obj(vec![("err", s(e)), ("key", s(a)), ("title", s(title))]),
            }
        })
        .collect();
    let payout_value = sh.desk.pl_payout.clone().unwrap_or_else(|| pl.payout.clone());
    let key = pl.pay_key();
    let write = sh.write_cause(sh.pay_write()).map(|c| super::said::write_why(lang, c));
    let paid = match &pl.paid {
        Some(Ok(p)) => {
            let mut m = vec![("instance", s(p.instance.clone())), ("stop", s(p.stop)), ("openTx", s(p.open_tx.clone())), ("gen", Out::N(pl.paid_gen)), ("toOrder", Out::B(crate::house::paylink::after_pay(pl).is_some()))];
            match paid_line(p, o, lang) {
                Paid::Ok(l) => m.push(("line", obj(vec![("text", s(l)), ("tone", s("ok"))]))),
                Paid::Hint(l, bad) => m.push(("line", obj(vec![("text", s(l)), ("tone", s(if bad { "bad" } else { "wait" }))]))),
                Paid::GoOrder(l, i) => {
                    m.push(("line", obj(vec![("text", s(l)), ("tone", s("bad"))])));
                    m.push(("goOrder", obj(vec![("instance", s(i)), ("label", s(w(lang, Key::HomeGoOrder)))])));
                }
                Paid::Said(x) => {
                    m.push(("ethWay", crate::house::flows::eth_way_for(sh, lang, &x.detail)));
                    m.push(("said", said(lang, &x)));
                }
                Paid::Quiet => {}
            }
            m.push(("details", if p.stop == "opened" { pairs(&[(w(lang, Key::SetContractAddr), p.instance.clone()), (w(lang, Key::WlHash), p.open_tx.clone())]) } else { Out::A(Vec::new()) }));
            obj(m)
        }
        Some(Err(e)) => obj(vec![("box", err_box_said(lang, Key::PlPayFailed, e)), ("ethWay", crate::house::flows::eth_way_for(sh, lang, &e.detail)), ("gen", Out::N(pl.paid_gen)), ("stop", s("failed"))]),
        None => Out::Null,
    };
    let failed = pl.back_sent.as_ref().is_some_and(|b| b.went == crate::house::paylink::Went::Failed);
    let back = pl.back_key().map_or(Out::Null, |(shown, going)| {
        obj(vec![
            ("failed", Out::B(failed)),
            ("going", if going { s(filln(Key::PlBacking, &[shown])) } else { Out::Null }),
            ("key", s(filln(Key::PlBackKey, &[shown]))),
            ("shown", s(shown)),
        ])
    });
    let back_to = pl.back.as_ref().and_then(|b| b.to.as_ref().ok()).map(|b| b.shown.clone());
    let confirm = picked.as_ref().map_or(Out::Null, |c| {
        let n = if pl.one_only(sh.desk.now()).is_some() { pl.count_now().min(1) } else { pl.count_now() };
        let shown = |v: &str| crate::house::coin::pair(o.chain_id, lang, v, o.decimals, &o.token).0;
        let mut rows = vec![(w(lang, Key::PlTitle), o.title.clone())];
        if n > 1 {
            let total = eravon_pay::pay::times(&eravon_terms::u256::U256::from_dec(&o.amount).unwrap_or(eravon_terms::u256::U256::ZERO), n).to_dec();
            rows.extend([(w(lang, Key::PlQuantity), n.to_string()), (w(lang, Key::PlPerOrder), shown(&o.amount)), (w(lang, Key::TrTotal), shown(&total))]);
        } else {
            let due = if n == 0 { "0" } else { &o.amount };
            rows.push((w(lang, Key::OrdersAmount), shown(due)));
        }
        rows.extend([
            (w(lang, Key::GoodsT1), term_line(o, lang)),
            (w(lang, Key::PlPickedCand), cand_who(&sh.desk.cand_names.2, lang, c)),
            (w(lang, Key::CandsQLapse), lapse_of(pl, c)),
            (w(lang, Key::PlSource), eravon_orders::table::short(&o.source)),
        ]);
        let per = w(lang, Key::PlPerOrder);
        rows.extend(fee_rows(o, c, lang).into_iter().map(|(k, (v, _))| (if n > 1 { format!("{k} · {per}") } else { k }, v)));
        if let Some(to) = &back_to {
            rows.push((w(lang, if n > 1 { Key::PlBackAll } else { Key::PlBackRow }), to.clone()));
        }
        let mut raw = vec![(w(lang, Key::OrdersAmount), money(o, lang, &o.amount)), (w(lang, Key::AmtRaw), o.amount.clone()), (w(lang, Key::IdSeatAuthor), o.seller_key.clone()), (w(lang, Key::PlSource), o.source.clone())];
        if let Some(url) = pl.back.as_ref().and_then(|b| b.to.as_ref().ok()).map(|b| b.url.clone()) {
            raw.push((w(lang, Key::PlBackRow), url));
        }
        obj(vec![
            ("covenant", if c.kind == "guild" { Out::B(true) } else { Out::B(false) }),
            ("missing", Out::A(missing_segments(pl, o, lang).into_iter().map(|n| s(filln(Key::PlSegWithout, &[&n]))).collect())),
            ("separate", if pl.count_now() > 1 && pl.one_only(sh.desk.now()).is_none() { s(filln(Key::PlSeparateN, &[&pl.count_now().to_string()])) } else { Out::Null }),
            ("raw", pairs(&raw)),
            ("rows", pairs(&rows)),
        ])
    });
    obj(vec![
        ("again", pl.again().zip(pl.again_number()).map_or(Out::Null, |(t, number)| obj(vec![("enabled", Out::B(key.is_ok() && write.is_none())), ("head", s(filln_in(lang, Key::PlAgainHead, &[&number]))), ("instance", s(t.signed.instance.clone()))]))),
        ("amount", amount_pair(o, lang, &o.amount)),
        ("amountFull", s(money(o, lang, &o.amount))),
        ("back", back),
        ("backRefused", Out::B(pl.back.as_ref().is_some_and(|b| b.to.is_err()))),
        ("balance", opt(o.balance.as_deref().map(|b| money(o, lang, b)))),
        ("batch", batch_out(sh, pl, lang)),
        ("count", Out::N(pl.count_now())),
        ("payOrder", Out::N(sh.desk.pay_order.load(std::sync::atomic::Ordering::SeqCst) + 1)),
        ("payHalting", Out::B(sh.desk.pay_halt.load(std::sync::atomic::Ordering::SeqCst))),
        ("countBad", Out::B(pl.count_bad)),
        ("countMax", Out::N(if pl.one_only(sh.desk.now()).is_some() { 1 } else { eravon_literals::literals::COUNT_MAX })),
        ("total", s(money(o, lang, &eravon_pay::pay::times(&eravon_terms::u256::U256::from_dec(&o.amount).unwrap_or(eravon_terms::u256::U256::ZERO), pl.count_now()).to_dec()))),
        ("cands", Out::A(cands)),
        ("chainId", Out::N(o.chain_id)),
        ("company", Out::B(pl.company_on)),
        ("companyFiles", match &pl.company {
            Some(Ok(v)) => Out::A([v.path.clone(), v.order_file.clone()].into_iter().filter(|x| !x.is_empty()).map(s).collect()),
            Some(Err(e)) => obj(vec![("said", s(crate::house::refusal::line(lang, &e.name, &e.detail)))]),
            None => Out::Null,
        }),
        ("confirm", confirm),
        ("covenant", covenant),
        ("described", described),
        ("followed", opt(followed_line(o, lang))),
        ("oldHeld", opt(pl.old_held.as_ref().map(|(n, full)| filln_in(lang, if *full { Key::PlOldPaidFull } else { Key::PlOldHeld }, &[n])))),
        ("heldUnread", pl.held_said.as_ref().map_or(Out::Null, |e| obj(vec![("detail", s(crate::house::refusal::line(lang, &e.name, &e.detail))), ("head", s(w(lang, Key::PlHeldUnread)))]))),
        ("gap", opt(pl.gap_now(o, sh.desk.now()).map(|g| gap_line(o, lang, &g, o.chain_id, &eravon_orders::table::short(&o.source))))),
        ("histories", Out::A(o.cands.iter().map(|c| obj(vec![("address", s(c.address.clone())), ("label", s(c.label()))])).collect())),
        ("lapses", Out::A(lapses)),
        ("paid", paid),
        ("passed", Out::B(crate::house::paylink::checks_pass(&o.steps))),
        ("payKey", obj(vec![("enabled", Out::B(key.is_ok() && write.is_none() && pl.again().is_none())), ("why", s(pay_why(pl, lang))), ("word", s(w(lang, pay_word(pl))))])),
        ("payStep", Out::N(u64::from(sh.desk.pay_step.load(std::sync::atomic::Ordering::SeqCst)))),
        ("payout", obj(vec![("accepted", s(pl.payout.clone())), ("tried", s(pl.payout_tried.clone())), ("value", s(payout_value)), ("why", opt(payout_why(pl, lang)))])),
        ("rungs", pairs(&rung_rows(o, lang))),
        ("seller", s(o.seller_key.clone())),
        ("sellerShort", s(eravon_orders::table::short(&o.seller_key))),
        ("source", s(o.source.clone())),
        ("sourceShort", s(eravon_orders::table::short(&o.source))),
        ("steps", Out::A(steps)),
        ("stepsState", s(crate::house::paylink::checks_of(&o.steps).word().to_string())),
        ("stepsSummary", s(steps_summary(o, lang))),
        ("t1", s(super::figure::span_text(o.t1))),
        ("t2", s(super::figure::span_text(o.t2))),
        ("terms", o.terms_text.as_ref().map_or(Out::Null, |md| obj(vec![("human", s(crate::house::text::human(md))), ("text", s(md.clone()))]))),
        ("title", s(o.title.clone())),
        ("write", opt(write)),
    ])
}

fn err_box_said(lang: Lang, head: Key, e: &Said) -> Out {
    obj(vec![("head", s(w(lang, head))), ("next", s(super::face::line_of(lang, e))), ("raw", s(super::said::raw_of(&e.name, &e.detail))), ("rawTitle", s(w(lang, Key::U3RawError)))])
}

pub fn open_failed(lang: Lang, e: &Said) -> Out {
    err_box_said(lang, Key::PlOpenFailed, e)
}

pub fn shown(sh: &crate::shell::Shell) -> Vec<(&'static str, Out)> {
    let lang = crate::lang::lang();
    let Some(pl) = sh.desk.sh.paylink.as_ref() else { return Vec::new() };
    let mut m: Vec<(&'static str, Out)> = vec![("link", s(pl.link.clone())), ("tab", s(pl.tab.name())), ("opening", Out::B(sh.house_in_flight(crate::task::Kind::PayLink)))];
    let o = match pl.verified() {
        None => None,
        Some(Err(e)) => {
            let add = (e.name == eravon_cli::deskops::chain::E_CHAIN_NOT_ADDED).then_some(pl.chain).flatten();
            m.push(("failed", obj(vec![("addChain", add.map_or(Out::Null, Out::N)), ("addLabel", s(w(lang, Key::PlAddChain))), ("box", open_failed(lang, e))])));
            None
        }
        Some(Ok(o)) => Some(o.clone()),
    };
    if let Some(o) = &o {
        m.push(("opened", opened_out(sh, pl, o, lang)));
        if let Some(inner) = &pl.inner {
            let item = if o.title.is_empty() { w(lang, Key::BoUntitled) } else { o.title.clone() };
            let x = match inner {
                crate::house::paylink::PlInner::Doc(goods) => {
                    let seg = pl.segment(*goods);
                    let name = w(lang, if *goods { Key::PlSegGoods } else { Key::GoodsDeliveryNote });
                    let state = seg.as_ref().map(super::case::seg_state).unwrap_or_default();
                    obj(vec![("doc", text_out(lang, &item, &format!("{name} · {state}"), *goods, seg.as_ref(), pl.checked.as_ref(), true)), ("kind", s("doc"))])
                }
                crate::house::paylink::PlInner::Lapse(a) => match pl.lapses().into_iter().find(|(x, _, _)| x.eq_ignore_ascii_case(a)) {
                    Some((_, guild, Ok(ck))) => obj(vec![("kind", s("lapse")), ("lapse", lapse_out(lang, &pl.cand_label(a), guild, &ck))]),
                    _ => obj(vec![("kind", s("lapse"))]),
                },
                crate::house::paylink::PlInner::History(a) => obj(vec![("history", history_out(lang, a, &pl.history, sh.house_in_flight(crate::task::Kind::History), pl.is_candidate(a))), ("kind", s("history"))]),
            };
            m.push(("inner", x));
        }
    }
    m.push(("chainAdd", chain_add_out(sh, lang)));
    let i = &pl.import;
    m.push(("import", obj(vec![
        ("file", i.file.as_ref().map_or(Out::Null, |(p, bytes)| obj(vec![("name", s(eravon_ui::width::file_name(p))), ("size", s(super::figure::size_say(bytes.len() as u64)))]))),
        ("done", Out::B(i.done.is_some())),
        ("said", said_opt(lang, i.said.as_ref())),
    ])));
    m
}

pub fn lapse_out(lang: Lang, name: &str, guild: bool, ck: &eravon_cands::lapse::Clocks) -> Out {
    obj(vec![
        ("details", pairs(&[("offerWindow".to_string(), ck.offer_window.to_string()), ("rulingWindow".to_string(), ck.ruling_window.to_string()), ("lapseDefault".to_string(), ck.lapse.word().to_string())])),
        ("rows", Out::A(super::case::lapse_rows(ck, guild).into_iter().map(|(t, sub, word)| obj(vec![("sub", s(sub)), ("title", s(t)), ("word", s(word))])).collect())),
        ("sub", s(get(lang, Key::CandsQLapse).0)),
        ("title", s(super::case::lapse_who(name, guild))),
    ])
}


#[cfg(test)]
mod tests {
    fn opened(chain_id: u64, token: &str) -> super::Opened {
        super::Opened {
            steps: Vec::new(),
            title: String::new(),
            amount: "1000000".into(),
            token: token.into(),
            seller_key: String::new(),
            t1: 0,
            t2: 0,
            rungs: Vec::new(),
            terms_text: None,
            expiry: 0,
            cands: Vec::new(),
            quotes: Vec::new(),
            chain_id,
            logic: String::new(),
            open_window: 0,
            link: Vec::new(),
            listing: Vec::new(),
            source: String::new(),
            balance: None,
            decimals: None,
            gap: None,
            segments: Vec::new(),
            deposit_short: Vec::new(),
            stage_waits: false,
            series_held: None,
            followed: None,
            seeking: false,
            unfollowed: None,
        }
    }

    fn short(gap: &str) -> crate::house::paylink::PaidView {
        crate::house::paylink::PaidView {
            buyer_key: String::new(),
            bumped: false,
            instance: String::new(),
            case_id: String::new(),
            id: String::new(),
            stop: "short",
            pay_tx: String::new(),
            open_tx: String::new(),
            short_address: "0x00000000000000000000000000000000000000b1".into(),
            gap: gap.into(),
            decimals: None,
            stale: None,
            chain: 10,
            receipt: String::new(),
            funded: false,
        }
    }

    #[test]
    fn the_gap_on_a_link_of_the_second_chain_is_said_in_that_chains_coin() {
        let op_usdc = "0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85";
        let line = match super::paid_line(&short("2500000"), &opened(10, op_usdc), crate::house::i18n::Lang::Zh) {
            super::Paid::Hint(l, true) => l,
            _ => panic!("the short stop says a bad hint"),
        };
        assert!(line.contains("2.5 USDC"), "victim: a buyer paying a link on the second chain reads the gap in a coin of the first: {line}");
        assert!(line.contains("0x00000000000000000000000000000000000000b1"), "{line}");
    }

    #[test]
    fn a_stop_after_the_order_is_signed_names_the_order_and_one_before_it_does_not() {
        use crate::house::i18n::Lang;
        let o = opened(10, "0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85");
        let fee = crate::house::seller::Said::bad("E_V_PRECHECK", eravon_cli::fault::Fault::Precheck { gate: eravon_cli::fault::GATE_FEE.into(), why: format!("ETH 余额 0 wei 付不起这一笔最多要花的 {} wei", 25u128 * 10u128.pow(14)) }.detail());
        for stop in ["short", "feeShort", "depositShort"] {
            let mut v = short("2500000");
            v.stop = stop;
            v.stale = (stop != "short").then(|| fee.clone());
            assert!(matches!(super::paid_line(&v, &o, Lang::Zh), super::Paid::Hint(_, true)), "{stop}: nothing signed, said before signing");
            v.id = "abababababababab".into();
            v.instance = "0x00000000000000000000000000000000000000c1".into();
            match super::paid_line(&v, &o, Lang::Zh) {
                super::Paid::GoOrder(l, i) => {
                    assert!(l.starts_with(&crate::house::i18n::get(Lang::Zh, crate::house::i18n::Key::PlSignedUnpaid).0), "victim: a buyer who signed an order and is told only to top up: {l}");
                    assert!(l.contains(match stop { "short" => "2.5 USDC", "depositShort" => "押金", _ => "ETH" }), "{l}");
                    assert_eq!(i, v.instance, "the key goes to that order");
                }
                _ => panic!("{stop}: a signed order goes to the order"),
            }
        }
    }
}

pub fn fixed_out(lang: Lang) -> Out {
    let labels = eravon_standard::present::Contract::ALL.into_iter().map(|c| w(lang, crate::action::chain::label(c)));
    Out::A(labels.zip(eravon_vault::chains::fixed()).map(|(k, a)| Out::A(vec![s(k), s(a)])).collect())
}

pub fn wallet_add_out(sh: &crate::shell::Shell, lang: Lang) -> Out {
    use eravon_cli::deskops::chain::WalletRow as R;
    let presets: Vec<Out> = eravon_vault::chains::wallet_presets_left(&sh.settings)
        .into_iter()
        .map(|n| {
            let mut cells = eravon_vault::chains::of_wallet_cells(&n);
            let label = crate::house::coin::chain_name_in(lang, n.chain_id, None);
            cells[eravon_vault::chains::CELL_NAME] = label.clone();
            obj(vec![
                ("cells", Out::A(cells.into_iter().map(s).collect())),
                ("chainId", Out::N(n.chain_id)),
                ("coins", s(n.tokens.iter().map(|t| t.symbol).collect::<Vec<_>>().join("\u{3001}"))),
                ("label", s(label)),
                ("nodes", Out::A(eravon_literals::constants::factory_of(&n).iter().map(|u| s(*u)).collect())),
            ])
        })
        .collect();
    let check = sh.desk.wallet_check.as_ref().map_or(Out::Null, |(cells, c)| {
        let rows: Vec<Out> = [(R::Reach, Key::WcRowReach), (R::Chain, Key::WcRowChain), (R::Agree, Key::SyncAgreed), (R::BaseFee, Key::WcRowBaseFee), (R::Coins, Key::WcRowDecimals)]
            .into_iter()
            .map(|(r, k)| {
                let judged = c.judged(r);
                let tail = match r {
                    _ if judged == eravon_cli::deskops::chain::Judged::Unjudged => String::new(),
                    R::Reach => format!("{} / {}", c.reached, c.nodes),
                    R::Chain => c.other.map_or_else(|| c.chain.to_string(), |o| filln_in(lang, Key::WcChainAnswered, &[&o.to_string()])),
                    R::Coins if c.passes(r) => filln_in(lang, Key::WcCoinsN, &[&c.coins.len().to_string()]),
                    _ => String::new(),
                };
                obj(vec![("judged", s(judged.word())), ("ok", Out::B(c.passes(r))), ("tail", s(tail)), ("word", s(w(lang, k)))])
            })
            .collect();
        let banner = crate::action::chain::wallet_banner(lang, c);
        obj(vec![("banner", banner.map_or(Out::Null, s)), ("cells", Out::A(cells.iter().cloned().map(s).collect())), ("passed", Out::B(c.passed())), ("rows", Out::A(rows))])
    });
    obj(vec![
        ("blank", Out::A(eravon_vault::chains::blank_wallet_cells().into_iter().map(s).collect())),
        ("check", check),
        ("coinsAt", Out::N(eravon_vault::chains::CELL_COINS as u64)),
        ("listed", s(w(lang, Key::WcListed))),
        ("presets", Out::A(presets)),
        ("says", s(w(lang, Key::ErrEWALLETCHAIN))),
    ])
}

pub fn chain_add_out(sh: &crate::shell::Shell, lang: Lang) -> Out {
    let d = &sh.desk;
    let presets: Vec<Out> = eravon_vault::chains::presets_left(&sh.settings)
        .into_iter()
        .map(|n| {
            let mut cells = eravon_vault::chains::of_preset_cells(&n);
            if let Some(c) = cells.get_mut(eravon_vault::chains::CELL_NAME) {
                *c = n.name.to_string();
            }
            let token = cells.get(eravon_vault::chains::CELL_TOKEN).cloned().unwrap_or_default();
            let nodes = cells.get(eravon_vault::chains::CELL_NODES).cloned().unwrap_or_default();
            obj(vec![
                ("cells", Out::A(cells.into_iter().map(s).collect())),
                ("chainId", Out::N(n.chain_id)),
                ("label", s(crate::house::coin::chain_name_in(lang, n.chain_id, None))),
                ("name", s(n.name)),
                ("nodes", Out::A(nodes.lines().map(s).collect())),
                ("token", s(format!("{} {}", crate::house::coin::name(n.chain_id, lang, &token), eravon_orders::table::short(&token)))),
            ])
        })
        .collect();
    obj(vec![
        ("wallet", wallet_add_out(sh, lang)),
        ("testMode", Out::B(sh.settings.test_mode())),
        ("at", Out::N(d.chain_at.load(std::sync::atomic::Ordering::SeqCst) as u64)),
        ("checking", Out::B(sh.tasks.in_flight(crate::task::Kind::ChainCheck))),
        ("contracts", Out::A(eravon_standard::present::Contract::ALL.into_iter().map(|c| s(w(lang, crate::action::chain::label(c)))).collect())),
        ("fixed", fixed_out(lang)),
        ("presets", Out::A(presets)),
        ("refused", said_opt(lang, d.chain_saved.as_ref().and_then(|x| x.as_ref().err()))),
        ("said", d.chain_check.as_ref().and_then(|j| crate::action::chain::said_of(&j.each)).map_or(Out::Null, |(_, x)| s(x))),
        ("saved", match &d.chain_saved {
            Some(Ok(c)) => Out::N(*c),
            _ => Out::Null,
        }),
    ])
}

pub fn followed_line(o: &Opened, lang: Lang) -> Option<String> {
    if o.seeking {
        return Some(get(lang, Key::PlSeeking).0);
    }
    if o.unfollowed.is_some() {
        return Some(crate::house::i18n::joined(&get(lang, Key::ErrEFOLLOWUNREAD).0, &get(lang, Key::ErrEFOLLOWUNREADNext).0));
    }
    o.followed.as_ref().map(|f| filln_in(lang, Key::PlFollowed, &[&f.hops.to_string()]))
}

pub fn row_word(r: &crate::house::paylink::PaidView, lang: Lang) -> String {
    let why = || r.stale.as_ref().map(|x| crate::house::refusal::line(lang, &x.name, &x.detail)).unwrap_or_default();
    match r.stop {
        "opened" => w(lang, Key::OrdersSentDeploy),
        "awaitSeller" => w(lang, Key::PlPaidAwaitSeller),
        "awaitStage" => w(lang, Key::PlPaidStage),
        "openMissed" => crate::house::i18n::joined(&w(lang, Key::PlPaidOpenMissed), &why()),
        "unsure" => crate::house::i18n::joined(&w(lang, Key::PlPaidUnsure), &why()),
        _ => crate::house::i18n::joined(&w(lang, Key::PlPaidStale), &why()),
    }
}

pub fn batch_out(sh: &crate::shell::Shell, pl: &crate::house::paylink::PayLink, lang: Lang) -> Out {
    let Some(b) = pl.batch.as_ref().filter(|b| b.n > 1) else { return Out::Null };
    let rows: Vec<Out> = b.rows.iter().map(|r| obj(vec![("instance", s(r.instance.clone())), ("opened", Out::B(r.stop == "opened")), ("short", s(eravon_orders::table::short(&r.instance))), ("state", s(row_word(r, lang)))])).collect();
    obj(vec![
        ("backLong", Out::B(pl.back_sent.as_ref().is_some_and(|x| x.url.is_empty()))),
        ("done", Out::B(b.done())),
        ("n", Out::N(b.n)),
        ("order", Out::N((b.placed() + sh.desk.pay_order.load(std::sync::atomic::Ordering::SeqCst) + 1).min(b.n))),
        ("placed", Out::N(b.placed())),
        ("receipts", opt(b.receipts())),
        ("rows", Out::A(rows)),
        ("short", b.short.as_ref().map_or(Out::Null, |x| obj(vec![("covers", Out::N(x.covers)), ("fee", Out::B(x.fee)), ("gap", s(x.gap.clone())), ("need", s(x.need.clone()))]))),
        ("stopped", b.stopped.as_ref().map_or(Out::Null, |x| s(if x.name == "stopped" { w(lang, Key::PlBatchStopped) } else { crate::house::refusal::line(lang, &x.name, &x.detail) }))),
        ("stopping", Out::B(b.stopping)),
    ])
}
