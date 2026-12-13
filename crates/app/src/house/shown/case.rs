use crate::house::i18n::{get, t, Key};

pub fn seg_state(s: &crate::house::case::Segment) -> String {
    t(match (s.on_board, s.text.is_some()) {
        (true, _) => Key::GoodsTextOnBoard,
        (false, true) => Key::PlSegHeld,
        (false, false) => Key::PlSegMissing,
    })
}

pub fn seg_name(lang: crate::lang::Lang, seg: &str) -> String {
    get(lang, if seg == "goods" { Key::PlSegGoods } else { Key::GoodsDeliveryNote }).0
}

pub fn step_why(lang: crate::lang::Lang, step: &str, name: &str, detail: &str, held: Option<(u64, &str)>) -> String {
    let words = crate::house::refusal::line(lang, name, detail);
    match held.filter(|_| step == crate::house::seam::PL_STEP_SERIES) {
        Some((chain, i)) => format!("{words} · {}", eravon_literals::constants::order_number(chain, i)),
        None => words,
    }
}

pub fn lapse_word(l: eravon_cands::lapse::Lapse) -> String {
    use eravon_cands::lapse::Lapse;
    t(match l {
        Lapse::FullRefund => Key::LapseFullRefund,
        Lapse::Half => Key::LapseHalf,
        Lapse::ToSeller => Key::LapseToSeller,
    })
}

pub fn board_word(on_board: bool) -> String {
    t(if on_board { Key::GoodsTextOnBoard } else { Key::GoodsTextDigestOnly })
}

pub fn rung_say(lang: crate::lang::Lang, buyer_bps: u64, seller_bps: u64, bearer: u64) -> String {
    let w = |k: Key| get(lang, k).0;
    let bearer = w(match bearer {
        0 => Key::PlBearerBuyer,
        1 => Key::PlBearerSeller,
        _ => Key::PlBearerSplit,
    });
    format!("{} {} · {} {} · {bearer}", w(Key::PlToBuyer), super::figure::pct(buyer_bps), w(Key::PlToSeller), super::figure::pct(seller_bps))
}

pub fn cand_fees(o: &crate::house::paylink::Opened, c: &crate::house::paylink::Cand, lang: crate::lang::Lang, whole: bool) -> String {
    let w = |k: Key| get(lang, k).0;
    let m = |v: &str| {
        let (shown, full) = crate::house::coin::pair(o.chain_id, lang, v, o.decimals, &o.token);
        if whole { full } else { shown }
    };
    if c.lf.is_empty() {
        let why = if c.priced_why.0.is_empty() { String::new() } else { format!(" · {}", crate::house::refusal::line(lang, &c.priced_why.0, &c.priced_why.1)) };
        format!("{} {} · {}{why}", w(Key::CandsQPremium), m(&c.premium), w(Key::CasePricedAtOpen))
    } else {
        let at_open = if c.priced_at_open { format!(" · {}", w(Key::CasePricedAtOpen)) } else { String::new() };
        format!("{} {} · {} · {}{at_open}", w(Key::CandsQPremium), m(&c.premium), crate::house::i18n::filln_in(lang, Key::PlFeeLfPrepay, &[&m(&c.lf)]), crate::house::i18n::filln_in(lang, Key::PlSellerDepositPaid, &[&m(&c.deposit)]))
    }
}

pub fn undecided_word(lang: crate::lang::Lang, u: &eravon_cands::judge::Undecided) -> String {
    use eravon_cands::judge::Undecided;
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    match u {
        Undecided::Unadded(cs) => format!("{} · {}", t(crate::house::i18n::Key::LedgerUnadded), cs.iter().map(|c| crate::house::coin::chain_name_in(lang, *c, None)).collect::<Vec<_>>().join(&t(crate::house::i18n::Key::ListJoin))),
        Undecided::Unread(cs) => format!("{} · {}", t(crate::house::i18n::Key::LedgerUnread), cs.iter().map(|c| crate::house::coin::chain_name_in(lang, *c, None)).collect::<Vec<_>>().join(&t(crate::house::i18n::Key::ListJoin))),
        Undecided::Unproved(n) => crate::house::i18n::filln_in(lang, crate::house::i18n::Key::LedgerUnproved, &[&n.to_string()]),
        Undecided::Stopped(n) => crate::house::i18n::filln_in(lang, crate::house::i18n::Key::LedgerStopped, &[&n.to_string()]),
        Undecided::Absent => t(crate::house::i18n::Key::LedgerAbsent),
    }
}

pub fn audit_state_word(lang: crate::lang::Lang, key: &crate::chainx::audit::Key, now: &crate::house::audits::Now) -> Option<String> {
    use crate::chainx::audit::State;
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    let reached = |r: &crate::house::audits::Audit| r.reached.iter().map(|(_, b)| *b).max().map(|b| crate::house::i18n::filln_in(lang, crate::house::i18n::Key::AuditReached, &[&b.to_string()]));
    match now {
        State::Unaudited | State::Before(_) => None,
        State::Auditing => Some(t(crate::house::i18n::Key::AuditRunning)),
        State::Partial(r) => Some(reached(r).map_or_else(|| t(crate::house::i18n::Key::AuditRunning), |b| format!("{} · {b}", t(crate::house::i18n::Key::AuditRunning)))),
        State::Done(r) => {
            let head = audit_say(&r.label, lang).unwrap_or_else(|| t(crate::house::i18n::Key::AuditComplete));
            let mut x = crate::house::i18n::filln_in(lang, crate::house::i18n::Key::AuditDone, &[&head, &r.entries.to_string(), &r.discarded.to_string(), &r.unchecked.to_string()]);
            if let Some(b) = reached(r) {
                x = format!("{x} · {b}");
            }
            if let Some(u) = crate::house::audits::unkept(key) {
                x = format!("{x} · {}", crate::house::i18n::filln_in(lang, crate::house::i18n::Key::AuditUnkeptSaid, &[&u]));
            }
            Some(x)
        }
        State::Failed(f) => {
            let (name, detail) = f.split_once(':').unwrap_or((f.as_str(), ""));
            Some(crate::house::i18n::filln_in(lang, crate::house::i18n::Key::AuditFailed, &[&crate::house::refusal::line(lang, name, detail)]))
        }
    }
}

pub fn audit_say(label: &str, lang: crate::lang::Lang) -> Option<String> {
    use crate::house::i18n::Key as K;
    use eravon::tokens::{Label, Verdict};
    let k = match label {
        x if x == Label::Complete.as_str() => return None,
        x if x == Label::Gaps.as_str() => K::CandsAuditGaps,
        x if x == Verdict::Unproven.as_str() => K::CandsAuditUnproven,
        x if x == Label::BrokenChain.as_str() => K::CandsAuditBroken,
        _ => K::CandsAuditNone,
    };
    Some(crate::house::i18n::get(lang, k).0)
}

pub fn lapse_who(name: &str, guild: bool) -> String {
    use crate::house::i18n::{t, Key};
    format!("{} · {name}", t(if guild { Key::CandsGuild } else { Key::PlCands }))
}

pub fn lapse_windows(ck: &eravon_cands::lapse::Clocks) -> String {
    use crate::house::i18n::{filln, Key};
    format!("{} · {}", filln(Key::LapseOfferWindow, &[&super::figure::span_text(ck.offer_window)]), filln(Key::LapseRulingWindow, &[&super::figure::span_text(ck.ruling_window)]))
}

pub fn outcome_word(o: eravon_cands::lapse::Outcome) -> String {
    use crate::house::i18n::{t, Key};
    use eravon_cands::lapse::Outcome;
    match o {
        Outcome::Refund => t(Key::LapseFullRefund),
        Outcome::Redraw => t(Key::LapseRedraw),
        Outcome::ConfirmAsUsual => t(Key::LapseGoesOn),
        Outcome::Lapse(l) => lapse_word(l),
    }
}

pub fn lapse_rows(ck: &eravon_cands::lapse::Clocks, guild: bool) -> Vec<(String, String, String)> {
    use crate::house::i18n::{filln, t, Key as K};
    use eravon_cands::lapse::Case;
    let span = super::figure::span_text;
    let to = lapse_word(ck.lapse);
    Case::ALL
        .into_iter()
        .map(|k| {
            let (title, sub) = match k {
                Case::NotTaken => (filln(K::LapseNotTaken, &[&span(ck.offer_window)]), t(if guild { K::LapseNotTakenGuildSub } else { K::LapseNotTakenSub })),
                Case::ResignBeforeDelivery => (t(K::LapseBeforeDelivery), if guild { format!("{} · {}", t(K::LapseDepositBack), t(K::LapseNoRedraw)) } else { t(K::LapseDepositBack) }),
                Case::ResignAfterDelivery => (t(K::LapseAfterDelivery), filln(K::LapseAfterDeliverySub, &[&to])),
                Case::ResignInDispute => (t(K::LapseInDispute), t(K::LapseInDisputeSub)),
                Case::NoRuling => (filln(K::LapseNoRuling, &[&span(ck.ruling_window)]), t(K::LapseNoRulingSub)),
            };
            (title, sub, outcome_word(k.outcome(ck.lapse, guild)))
        })
        .collect()
}

pub fn bench_head(lang: crate::lang::Lang, bench: Option<&Result<crate::house::case::Bench, crate::house::seller::Said>>, card: Option<&Result<crate::house::judge_card::Card, crate::house::seller::Said>>, guild_name: Option<&str>, view: Option<&eravon_dispute::view::CaseView>) -> (String, String, String, super::Shade, Option<String>, Option<String>) {
    use crate::house::case::Track;
    let w = |k: Key| get(lang, k).0;
    let seated = card.and_then(|c| c.as_ref().ok());
    let sat = Some(view.map_or("", |v| v.judge.as_str())).filter(|a| a.trim_start_matches("0x").chars().any(|x| x != '0'));
    let guild = bench.and_then(|b| b.as_ref().ok()).and_then(|b| match &b.track {
        Track::Guild(g) => Some(g.clone()),
        Track::Named(_) => None,
    });
    let gname = guild.as_ref().map(|g| guild_name.map(str::to_string).unwrap_or_else(|| eravon_orders::table::short(g)));
    let name = seated.map(|c| c.name.clone().unwrap_or_else(|| eravon_orders::table::short(&c.address))).or_else(|| sat.map(eravon_orders::table::short));
    let (seat_pill, seat_shade) = seat_pill(view);
    let (title, sub, pill, shade) = match (&name, &gname) {
        (Some(n), Some(g)) => (n.clone(), crate::house::i18n::filln_in(lang, Key::CaseJudgeBy, &[g]), w(seat_pill), seat_shade),
        (Some(n), None) => (n.clone(), w(Key::CaseJudgeTitle), w(seat_pill), seat_shade),
        (None, Some(g)) => (g.clone(), crate::house::i18n::filln_in(lang, Key::CaseNotDrawn, &[g]), w(Key::OrdersFacePendingRedraw), super::Shade::Warn),
        (None, None) => (w(Key::CaseJudgeTitle), String::new(), w(Key::OrdersFacePendingRedraw), super::Shade::Warn),
    };
    (title, sub, pill, shade, name, gname)
}

fn seat_pill(view: Option<&eravon_dispute::view::CaseView>) -> (Key, super::Shade) {
    use eravon_orders::status::Seat;
    let seat = view.map_or(Seat::Accepted, eravon_orders::status::seat);
    let shade = match seat {
        Seat::Accepted => super::Shade::Ok,
        Seat::NotAccepted => super::Shade::Grey,
        Seat::Redraw | Seat::AwaitAccept => super::Shade::Warn,
    };
    (crate::house::i18n::seat_key(seat), shade)
}

pub fn bench_out(lang: crate::lang::Lang, tab: u8, o: &crate::house::buyer_orders::Open, r: &crate::house::buyer_orders::BRow, coin: &dyn Fn(&str) -> String) -> eravon_literals::json::Out {
    use super::face::{obj, opt, pairs, refusal_box, s};
    use eravon_literals::json::Out;
    let w = |k: Key| get(lang, k).0;
    let fee = eravon_orders::detail::fee(&r.row);
    let guild_short = o.bench.as_ref().and_then(|b| b.as_ref().ok()).and_then(|b| match &b.track {
        crate::house::case::Track::Guild(g) => Some(eravon_orders::table::short(g)),
        crate::house::case::Track::Named(_) => None,
    });
    let sat_raw = r.row.chain.as_ref().map_or("", |v| v.judge.as_str());
    let (title, sub, pill, shade, name, gname) = bench_head(lang, o.bench.as_ref(), o.judge.as_ref(), guild_short.as_deref(), r.row.chain.as_ref());
    let seated = o.judge.as_ref().and_then(|c| c.as_ref().ok());
    let sat = Some(sat_raw).filter(|a| a.trim_start_matches("0x").chars().any(|x| x != '0'));
    let mut m = vec![("pill", s(pill)), ("shade", s(shade.word())), ("sub", s(sub)), ("title", s(title)), ("tabs", Out::A(vec![s(w(Key::CandsTabOverview)), s(w(Key::CandsLaw)), s(w(Key::CandsTabQuotes))]))];
    let body = match tab {
        0 => {
            let mut rows: Vec<Out> = Vec::new();
            let row = |k: String, v: String, kind: &str| obj(vec![("k", s(k)), ("kind", s(kind)), ("v", s(v))]);
            match seated {
                Some(c) => {
                    rows.push(row(w(Key::GoodsName), name.clone().unwrap_or_default(), "text"));
                    rows.push(row(w(Key::OrdersKvJudgeAddr), c.address.clone(), "copy"));
                    if let Some(h) = &c.home {
                        rows.push(row(w(Key::CandsHome), h.clone(), "link"));
                    }
                    if let Some(g) = &gname {
                        rows.push(row(w(Key::CandsGuild), g.clone(), "text"));
                    }
                    if let Some(p) = crate::house::judge_card::pick_said(c) {
                        rows.push(row(w(Key::JudgeRecipient), p, "text"));
                    }
                }
                None if sat.is_some() => {
                    rows.push(row(w(Key::OrdersKvJudgeAddr), sat.unwrap_or_default().to_string(), "copy"));
                    if let Some(g) = &gname {
                        rows.push(row(w(Key::CandsGuild), g.clone(), "text"));
                    }
                    rows.push(row(w(Key::GoodsName), w(Key::CaseJudgeCardUnread), "quiet"));
                }
                None => {
                    if let Some(g) = &gname {
                        rows.push(row(w(Key::CandsGuild), g.clone(), "text"));
                    }
                    let why = o.judge.as_ref().and_then(|c| c.as_ref().err()).map(|e| crate::house::refusal::line(lang, &e.name, &e.detail)).unwrap_or_else(|| w(Key::ErrEJUDGENONE));
                    rows.push(row(w(Key::PlCands), why, "quiet"));
                }
            }
            obj(vec![("note", opt(seated.and_then(|c| c.note()).map(str::to_string))), ("noteHead", s(w(Key::JudgeNote))), ("rows", Out::A(rows))])
        }
        1 => match o.bench.as_ref() {
            None => obj(vec![("loading", Out::B(true))]),
            Some(Err(e)) | Some(Ok(crate::house::case::Bench { covenant: Err(e), .. })) => obj(vec![("box", refusal_box(lang, &super::face::line_of(lang, e), e))]),
            Some(Ok(b)) => match &b.covenant {
                Ok(cv) => obj(vec![
                    ("details", pairs(&[(w(Key::CaseCovenantWord), cv.word.clone()), (w(Key::Version), cv.version.map(|v| v.to_string()).unwrap_or_default()), (w(Key::CasePublisher), cv.publisher.clone())])),
                    ("head", s(format!("{} · {}", w(if gname.is_some() { Key::CandsGuildLaw } else { Key::CaseJudgeCovenant }), w(Key::CaseBound)))),
                    ("text", s(cv.text.clone())),
                ]),
                Err(_) => obj(vec![]),
            },
        },
        _ => match o.bench.as_ref().map(|b| b.as_ref().map(|b| &b.quote)) {
            None => obj(vec![("loading", Out::B(true))]),
            Some(Err(e)) | Some(Ok(Err(e))) => obj(vec![("box", refusal_box(lang, &super::face::line_of(lang, e), e))]),
            Some(Ok(Ok(q))) => obj(vec![
                ("details", pairs(&[(w(Key::CaseQuoteHash), q.hash.clone())])),
                ("head", s(format!("{} · {}", w(Key::CandsTabQuotes), w(Key::CasePricedAtOpen)))),
                ("lapse", obj(vec![("k", s(w(Key::CandsQLapse))), ("v", s(lapse_word(q.clocks.lapse)))])),
                ("rows", pairs(&[
                    (w(Key::CandsQPremium), coin(&fee.judge_fee)),
                    (w(Key::OrdersKvLf), coin(&fee.lf.0)),
                    (w(Key::PlSellerDeposit), coin(&fee.deposit)),
                    (w(Key::LapseOfferWindowName), super::figure::span_text(q.clocks.offer_window)),
                    (w(Key::CandsQRuling), super::figure::span_text(q.clocks.ruling_window)),
                ])),
            ]),
        },
    };
    m.push(("body", body));
    obj(m)
}

pub fn papers_out(lang: crate::lang::Lang, tab: u8, p: Option<&crate::house::case::Papers>, item: &str, number: &str, coin: &dyn Fn(&str) -> String) -> eravon_literals::json::Out {
    use super::face::{obj, opt, pairs, s};
    use eravon_literals::json::Out;
    let w = |k: Key| get(lang, k).0;
    let names = |a: &str| eravon_orders::table::short(a.rsplit(':').next().unwrap_or(a));
    let mut m = vec![("sub", s(format!("{number} · {}", w(Key::CaseDocsTitle)))), ("title", s(item)), ("tabs", Out::A(vec![s(w(Key::PlStepTerms)), s(w(Key::PlSegGoods)), s(w(Key::GoodsDeliveryNote)), s(w(Key::CaseDigests))]))];
    let Some(p) = p else {
        m.push(("body", obj(vec![("loading", Out::B(true))])));
        return obj(m);
    };
    let bad = |head: String, raw: String| obj(vec![("box", obj(vec![("head", s(head)), ("next", s(String::new())), ("raw", s(raw)), ("rawTitle", s(w(Key::U3RawError)))]))]);
    let body = match tab {
        0 => match (&p.terms, &p.points) {
            (eravon_orders::detail::Terms::Ok(text), Some(x)) => {
                let ladder: Vec<String> = x.ladder.iter().map(|r| format!("{} {}%", r.name, super::figure::pct(r.buyer_bps).trim_end_matches('%'))).collect();
                let cands: Vec<String> = x.judges.iter().chain(x.guilds.iter()).map(|a| names(a)).collect();
                obj(vec![
                    ("head", s(w(Key::CaseKeyTerms))),
                    ("rows", pairs(&[
                        (w(Key::OrdersAmount), coin(&x.amount)),
                        (w(Key::GoodsT1), super::figure::span_text(x.delivery_window)),
                        (w(Key::GoodsT2), super::figure::span_text(x.confirm_window)),
                        (w(Key::SetOpenWindow), super::figure::span_text(x.open_window)),
                        (w(Key::CaseBuyerMayOpen), w(if x.buyer_may_open { Key::Yes } else { Key::CaseNo })),
                        (w(Key::GoodsLadder), ladder.join(" · ")),
                        (w(Key::CandsJudges), cands.join(&w(Key::ListJoin))),
                        (w(Key::IdSeatAuthor), x.seller_key.clone()),
                        (w(Key::SetPayout), x.seller_payout.clone()),
                    ])),
                    ("text", s(text.clone())),
                    ("textHead", s(w(Key::PlTerms))),
                ])
            }
            (eravon_orders::detail::Terms::Missing, _) => obj(vec![("missing", s(w(Key::BoTermsMissing)))]),
            (eravon_orders::detail::Terms::Unreadable(n, d), _) => bad(w(Key::OrdersTermsUnread), format!("{n} · {d}")),
            (eravon_orders::detail::Terms::Mismatch(want, got), _) => bad(w(Key::OrdersTermsBad), format!("{} {want} · {got}", w(Key::OrdersTerms))),
            (eravon_orders::detail::Terms::Ok(_), None) => bad(w(Key::OrdersTermsUnread), "E_TERMS".to_string()),
        },
        1 | 2 => {
            let goods = tab == 1;
            let seg = if goods { &p.goods } else { &p.delivery };
            match seg {
                None => obj(vec![("missing", s(w(Key::BoTermsMissing)))]),
                Some(sg) => {
                    let digest = pairs(&[(w(if goods { Key::CaseGoodsDigest } else { Key::CaseDeliveryDigest }), sg.hash.clone())]);
                    match &sg.text {
                        None => obj(vec![("details", digest), ("missing", s(w(Key::GoodsTextNotHeld)))]),
                        Some(t) => {
                            let read = eravon_goods::refs::read(t);
                            obj(vec![
                                ("body", s(if goods { read.body.clone() } else { t.clone() })),
                                ("details", digest),
                                ("head", s(format!("{} · {}", w(if goods { Key::PlSegGoods } else { Key::GoodsDeliveryNote }), board_word(sg.on_board)))),
                                ("images", if goods { Out::A(read.refs.images.iter().map(|im| obj(vec![("name", s(im.name.clone())), ("sha256", s(im.sha256.clone()))])).collect()) } else { Out::A(Vec::new()) }),
                                ("page", if goods { opt(read.refs.page.clone()) } else { Out::Null }),
                            ])
                        }
                    }
                }
            }
        }
        _ => {
            let d = &p.digests;
            let cell = |c: &crate::house::case::Cell| match c {
                Ok(v) if v.is_empty() => w(Key::CaseByCall),
                Ok(v) => v.clone(),
                Err(e) => crate::house::refusal::line(lang, &e.name, &e.detail),
            };
            obj(vec![
                ("export", s(w(Key::CaseExportAll))),
                ("rows", pairs(&[
                    (w(Key::OrdersTerms), cell(&d.terms)),
                    (w(Key::CaseGoodsDigest), cell(&d.goods)),
                    (w(Key::CaseDeliveryDigest), cell(&d.delivery)),
                    (w(Key::CaseCovenantPrint), cell(&d.amanah)),
                    (w(Key::CaseOfferSig), cell(&d.offer_sig)),
                    (w(Key::CaseBoardTx), cell(&d.posted_tx)),
                    (w(Key::OrdersKvCase), d.case_id.clone()),
                    (w(Key::SetContractAddr), d.instance.clone()),
                ])),
            ])
        }
    };
    m.push(("body", body));
    obj(m)
}

#[cfg(test)]
mod step_tests {
    #[test]
    fn a_failed_check_says_the_tables_words_and_the_orders_short_name() {
        let held = "0x5e1e5000000000000000000000000000000000b7";
        let detail = format!("这个系列的第 2 段已有订单 {held}:接着办那一单,不另付一单");
        for lang in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
            let why = super::step_why(lang, crate::house::seam::PL_STEP_SERIES, eravon_cli::buyer::E_SERIES_SAME, &detail, Some((10, held)));
            assert!(why.starts_with(&crate::house::refusal::line(lang, eravon_cli::buyer::E_SERIES_SAME, &detail)), "{lang:?}: {why}");
            assert!(why.ends_with(&eravon_literals::constants::order_number(10, held)) && why.ends_with("OP \u{b7} 0x5e1e5000\u{2026}00b7"), "{lang:?}: {why}");
            if lang == crate::lang::Lang::En {
                assert!(!why.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)), "{why}");
            }
        }
        let book = super::step_why(crate::lang::Lang::En, crate::house::seam::PL_STEP_BOOK, "E_V_DOWN", "底层服务拒绝了请求", None);
        assert!(!book.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)), "{book}");
    }
}

#[cfg(test)]
mod bench_pill_tests {
    fn view(pending_redraw: bool, accepted: u64) -> eravon_dispute::view::CaseView {
        let z = eravon_terms::u256::U256::ZERO;
        eravon_dispute::view::CaseView { phase: 1, seats: 1, premium: z, deposit: z, lf_held: z, pending_redraw, redraw_deadline: 0, judge: format!("0x{}", "ab".repeat(20)), accepted, window_end: 0, seat_state: None, amount: z, token: String::new(), buyer_payout: String::new(), seller_fund: String::new(), seller_payout: String::new(), lf: z, events: Vec::new(), past: false, logic: String::new() }
    }

    fn row(v: &eravon_dispute::view::CaseView) -> eravon_orders::table::Row {
        eravon_orders::table::Row {
            chain_id: 1,
            instance: String::new(),
            case_id: String::new(),
            record: String::new(),
            number: String::new(),
            buyer: String::new(),
            party: String::new(),
            label: String::new(),
            product: String::new(),
            amount: String::new(),
            token: String::new(),
            status: eravon_orders::status::judge(None, Some(v)),
            deadline: 0,
            placed: 0,
            block: None,
            chain: Some(v.clone()),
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
    fn the_pill_and_the_overview_line_give_one_word_for_a_seat_in_every_phase() {
        use crate::house::i18n::{get, Key, Lang};
        let ev = |name: &str, args: &[&str]| eravon_dispute::view::Ev { name: name.into(), block: 1, log_index: 0, tx: String::new(), args: args.iter().map(|a| a.to_string()).collect() };
        let at = |phase: u64, pending: bool, accepted: u64, events: Vec<eravon_dispute::view::Ev>| eravon_dispute::view::CaseView { phase, events, ..view(pending, accepted) };
        let forms = [
            (at(1, true, 0, vec![]), Key::OrdersFacePendingRedraw),
            (at(2, true, 1_758_412_800, vec![]), Key::OrdersFacePendingRedraw),
            (at(1, false, 0, vec![]), Key::OrdersWordAwaitAccept),
            (at(2, false, 1_758_412_800, vec![]), Key::OrdersJudgeAccepted),
            (at(4, false, 0, vec![ev("Refunded", &["1"])]), Key::OrdersJudgeNotAccepted),
            (at(8, false, 0, vec![ev("Resigned", &["0x00", "0"])]), Key::OrdersJudgeNotAccepted),
            (at(8, false, 1_758_412_800, vec![ev("Resigned", &["0x00", "1"])]), Key::OrdersJudgeAccepted),
        ];
        for (v, key) in forms {
            let line = eravon_orders::detail::overview("", "", &row(&v), None).judge.state;
            for lang in [Lang::Zh, Lang::En] {
                let (_, _, pill, _, _, _) = super::bench_head(lang, None, None, None, Some(&v));
                assert_eq!(pill, get(lang, key).0, "victim: a buyer or seller reading the judge card in phase {} with accepted {}", v.phase, v.accepted);
                assert_eq!(crate::house::i18n::judge_state(lang, line), pill, "victim: an order overview naming the judge's seat otherwise than the judge card beside it, phase {}", v.phase);
            }
        }
    }

    #[test]
    fn the_judge_card_pill_asks_the_seats_accepted_bit_as_the_order_page_does() {
        use crate::house::i18n::{get, Key, Lang};
        use eravon_orders::status::Word;
        for (v, key, word) in [(view(false, 0), Key::OrdersWordAwaitAccept, Word::AwaitAccept), (view(true, 0), Key::OrdersFacePendingRedraw, Word::AwaitRedraw), (view(false, 1_758_412_800), Key::OrdersJudgeAccepted, Word::AwaitDelivery)] {
            let (_, _, pill, _, name, _) = super::bench_head(Lang::Zh, None, None, None, Some(&v));
            assert!(name.is_some(), "a seated judge is named");
            assert_eq!(pill, get(Lang::Zh, key).0, "victim: a buyer or seller reading the judge card as accepted while the order page says the judge has not taken the case");
            let page = eravon_orders::status::judge_noted(None, Some(&v), false, "").expect("phase 1 reads");
            assert_eq!(page.word, word, "the order page answers from the same bit");
        }
    }
}
