use super::Shade;

pub fn state_shade(r: &eravon_orders::table::Row) -> Shade {
    use eravon_watch::order::State as L;
    match &r.status {
        Err(e) if crate::house::shell::not_read_yet(&e.0) => Shade::Grey,
        Err(_) => Shade::Bad,
        Ok(s) if s.word.done() => Shade::Grey,
        Ok(s) if matches!(s.word, eravon_orders::status::Word::Disputed | eravon_orders::status::Word::AwaitRedraw) || overdue(s.word) => Shade::Warn,
        Ok(s) if matches!(s.word, eravon_orders::status::Word::Reading | eravon_orders::status::Word::AwaitPay) => Shade::Grey,
        Ok(s) if s.word == eravon_orders::status::Word::Opening => Shade::Blue,
        Ok(_) if !opened(r) => match r.local {
            Some(L::Blocked) => Shade::Bad,
            Some(L::PriceStale | L::DepositShort | L::PendingConsent | L::AwaitPrev) => Shade::Warn,
            Some(L::Ready) if r.note == eravon_watch::send::OPEN_OFF_NOTE => Shade::Blue,
            Some(L::Ready) if r.note == eravon_watch::limit::LIMIT_FULL_SAYS => Shade::Warn,
            _ => Shade::Ok,
        },
        Ok(_) => Shade::Ok,
    }
}

pub fn outcome(r: &eravon_orders::table::Row, terms: &eravon_orders::detail::Terms, lang: crate::lang::Lang) -> Option<String> {
    let v = r.chain.as_ref()?;
    let last = |n: &str| v.events.iter().rev().find(|e| e.name == n);
    let bps: u64 = match (last("Settled").or_else(|| last("Lapsed")), last("Ruled")) {
        (Some(e), _) => e.args.first()?.parse().ok()?,
        (None, Some(e)) => {
            let rung: usize = e.args.first()?.parse().ok()?;
            let eravon_orders::detail::Terms::Ok(t) = terms else { return None };
            u64::from(eravon_terms::doc::terms(t.as_bytes()).ok()?.ladder.get(rung)?.buyer_bps)
        }
        (None, None) => return None,
    };
    let (buyer, seller, _, _) = eravon_orders::detail::fee(r).split?;
    let money = |x: &str| crate::house::coin::amount(r.chain_id, lang, x, r.decimals, &r.token, crate::house::coin::Form::Full);
    Some(crate::house::i18n::filln_in(lang, crate::house::i18n::Key::OrdersOutcome, &[&super::figure::pct(bps), &money(&buyer), &money(&seller)]))
}

pub fn product_name(r: &eravon_orders::table::Row, lang: crate::lang::Lang) -> String {
    if r.product.is_empty() { crate::house::i18n::get(lang, crate::house::i18n::Key::OrdersAwaitReceipt).0 } else { r.product.clone() }
}

pub fn opened(r: &eravon_orders::table::Row) -> bool {
    r.chain.as_ref().is_some_and(|v| v.phase != 0)
}

pub fn state_busy(r: &eravon_orders::table::Row) -> bool {
    !r.past && r.status.as_ref().is_ok_and(|s| s.word.busy())
}

pub fn state_head(r: &eravon_orders::table::Row, lang: crate::lang::Lang) -> String {
    use eravon_orders::status::Word;
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    match r.status.as_ref().map(|s| s.word) {
        Ok(Word::Reading) => t(crate::house::i18n::Key::OrdersHeadReading),
        Ok(Word::Opening) => t(crate::house::i18n::Key::OrdersHeadOpening),
        _ => state_say(r, lang),
    }
}

pub fn state_say(r: &eravon_orders::table::Row, lang: crate::lang::Lang) -> String {
    match &r.status {
        Ok(s) => crate::house::i18n::order_word(lang, s.word),
        Err(e) => unread_say(lang, e).0,
    }
}

pub fn unread_say(lang: crate::lang::Lang, e: &(String, String)) -> (String, Shade) {
    if crate::house::shell::not_read_yet(&e.0) {
        (crate::house::i18n::get(lang, crate::house::i18n::Key::SyncNotYet).0, Shade::Grey)
    } else {
        (crate::house::i18n::get(lang, crate::house::i18n::Key::OrdersStateUnread).0, Shade::Bad)
    }
}

pub fn state_why(r: &eravon_orders::table::Row, lang: crate::lang::Lang) -> Option<String> {
    use crate::house::i18n::Key as K;
    use eravon_watch::order::State as L;
    let t = |k: K| crate::house::i18n::get(lang, k).0;
    if opened(r) {
        if let Some(e) = r.chain.as_ref().and_then(eravon_orders::status::ended) {
            return Some(t(ended_key(e)));
        }
        return r.status.as_ref().ok().filter(|s| !s.reason.is_empty()).map(|s| crate::house::i18n::library(lang, &s.reason));
    }
    let before = r.series.as_ref().filter(|x| x.stage > 1).map(|x| (x.stage - 1).to_string());
    Some(match r.local? {
        L::PriceStale => t(K::OrdersWhyPrice),
        L::DepositShort => t(K::OrdersWhyDeposit),
        _ if r.status.as_ref().is_ok_and(|s| s.word.busy()) => return None,
        L::PendingConsent => t(K::OrdersWhyConsent),
        L::AwaitPrev => before.map_or_else(|| t(K::OrdersWhyPrevAny), |n| crate::house::i18n::filln_in(lang, K::OrdersWhyPrev, &[&n])),
        L::Blocked if r.note.contains(eravon_watch::poll::STAGE_LAPSED) => before.map_or_else(|| t(K::OrdersStateBlocked), |n| crate::house::i18n::filln_in(lang, K::OrdersWhyStageLapsed, &[&n])),
        L::Blocked => match (stage_share(&r.note), before) {
            (Some(10_000), Some(n)) => crate::house::i18n::filln_in(lang, K::OrdersWhyStageRefunded, &[&n]),
            (Some(bps), Some(n)) => crate::house::i18n::filln_in(lang, K::OrdersWhyStageShare, &[&n, &crate::house::shown::figure::pct(bps)]),
            (Some(_), None) => t(K::OrdersWhyStageOff),
            (None, _) => named_in(&r.note).and_then(|n| crate::house::refusal::what(lang, n)).unwrap_or_else(|| t(K::OrdersStateBlocked)),
        },
        L::Ready if r.note == eravon_watch::send::OPEN_OFF_NOTE => t(K::OrdersWhyOpenOff),
        L::Ready if r.note == eravon_watch::limit::LIMIT_FULL_SAYS => t(K::OrdersLimitFull),
        _ => return None,
    })
}

pub fn ended_key(e: eravon_orders::status::Ended) -> crate::house::i18n::Key {
    use crate::house::i18n::Key as K;
    use eravon_orders::status::Ended as E;
    match e {
        E::DeliveryLate => K::OrdersEndDeliveryLate,
        E::NotAccepted => K::OrdersEndNotAccepted,
        E::SellerRefund => K::OrdersEndSellerRefund,
        E::Declined => K::OrdersEndDeclined,
        E::Resigned => K::OrdersEndResigned,
        E::NoneDrawn => K::OrdersEndNoneDrawn,
        E::ResignedInDispute => K::OrdersEndResignedInDispute,
        E::DisputedAfterResign => K::OrdersEndDisputedAfterResign,
        E::JudgeLate => K::OrdersEndJudgeLate,
    }
}

pub fn stage_share(note: &str) -> Option<u64> {
    let head = note.split(STAGE_BPS).next().filter(|h| h.len() < note.len())?;
    let digits: String = head.trim_end().chars().rev().take_while(char::is_ascii_digit).collect::<Vec<_>>().into_iter().rev().collect();
    digits.parse().ok()
}

pub const STAGE_BPS: &str = " 基点:";

pub fn named_in(note: &str) -> Option<&str> {
    note.split(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')).find(|w| w.starts_with("E_") && w.len() > 2)
}

pub fn drew_tx(note: &str) -> Option<&str> {
    note.strip_prefix(DREW).filter(|tx| tx.starts_with("0x"))
}

pub const DREW: &str = "已抽签:";

pub fn note_say(r: &eravon_orders::table::Row, note: &str, lang: crate::lang::Lang) -> String {
    if let Some(w) = state_why(r, lang).filter(|_| !opened(r)) {
        return w;
    }
    if let Some((name, detail)) = eravon_watch::send::missed_parts(note) {
        return crate::house::refusal::line(lang, name, detail);
    }
    if let Some(w) = named_in(note).and_then(|n| crate::house::refusal::what(lang, n)) {
        return w;
    }
    without_hex(&crate::house::shown::said::split_raw(&crate::house::i18n::library(lang, note)).0)
}

pub fn without_hex(s: &str) -> String {
    let b: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == '0' && b.get(i + 1) == Some(&'x') {
            let n = b[i + 2..].iter().take_while(|c| c.is_ascii_hexdigit()).count();
            if n >= 20 {
                i += 2 + n;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out.replace("()", "").replace("\u{ff08}\u{ff09}", "").replace("  ", " ").trim().to_string()
}

pub fn state_raw(r: &eravon_orders::table::Row) -> Option<String> {
    r.status.as_ref().err().map(|(n, d)| format!("{n} · {d}"))
}

pub fn past_pill(r: &eravon_orders::table::Row, lang: crate::lang::Lang) -> Option<String> {
    r.past.then(|| crate::house::i18n::get(lang, crate::house::i18n::Key::OrdersPastPill).0)
}

pub fn past_locked(past: bool) -> bool {
    past && !eravon_literals::constants::past_switch()
}

pub fn lacks_why(past: bool, lang: crate::lang::Lang) -> String {
    if past { crate::house::i18n::get(lang, crate::house::i18n::Key::ErrEP6PASTLACKS).0 } else { String::new() }
}

pub fn past_why(past: bool, lang: crate::lang::Lang) -> String {
    if past { crate::house::i18n::get_named(lang, "err.E_A1_PAST_CONTRACT").0 } else { String::new() }
}

pub fn state_pill(r: &eravon_orders::table::Row, lang: crate::lang::Lang) -> (String, Shade) {
    match past_pill(r, lang) {
        Some(p) => (p, Shade::Grey),
        None => (state_say(r, lang), state_shade(r)),
    }
}

pub fn pick(o: &eravon_literals::json::Out, path: &[&str]) -> String {
    use eravon_literals::json::Out;
    let mut cur = o;
    for k in path {
        match cur {
            Out::O(m) => match m.iter().find(|(n, _)| n == k) {
                Some((_, v)) => cur = v,
                None => return String::new(),
            },
            _ => return String::new(),
        }
    }
    match cur {
        Out::S(s) => s.clone(),
        Out::N(n) => n.to_string(),
        Out::B(b) => b.to_string(),
        Out::O(m) if m.iter().any(|(n, _)| *n == "tone") => {
            let at = |k: &str| m.iter().find(|(n, _)| *n == k).and_then(|(_, v)| if let Out::S(s) = v { Some(s.clone()) } else { None }).unwrap_or_default();
            let (name, detail) = (at("name"), at("detail"));
            crate::house::shown::said::said_line(&name, &crate::house::refusal::line(crate::lang::lang(), &name, &detail))
        }
        _ => String::new(),
    }
}

pub fn pre_state(r: &crate::house::buyer_orders::BRow, lang: crate::lang::Lang) -> Option<(String, Shade)> {
    use eravon_cli::deskops::buyerpage::Pre;
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    Some(match eravon_cli::deskops::buyerpage::pre_state(r)? {
        Pre::RevokedOpen => (t(crate::house::i18n::Key::BoStateRevokedOpen), Shade::Warn),
        Pre::Ended(w) => (crate::house::i18n::order_word(lang, w), Shade::Grey),
        Pre::LapsedOpen => (t(crate::house::i18n::Key::BoStateLapsedOpen), Shade::Warn),
        Pre::AwaitOpen => (t(crate::house::i18n::Key::BoStateAwaitOpen), Shade::Warn),
        Pre::AwaitPay => (crate::house::i18n::order_word(lang, eravon_orders::status::Word::AwaitPay), Shade::Blue),
    })
}

pub fn label_of(names: &[(String, String)], addr: &str, given: Option<String>) -> String {
    eravon_goods::goods::name_of(names, addr)
        .or_else(|| given.filter(|n| !n.trim().is_empty()))
        .unwrap_or_else(|| eravon_orders::table::short(addr.rsplit(':').next().unwrap_or(addr)))
}

pub fn judge_named(names: &[(String, String)], o: &crate::house::buyer_orders::Open, addr: &str) -> String {
    let card = o.judge.as_ref().and_then(|c| c.as_ref().ok()).filter(|c| addr.is_empty() || c.address.eq_ignore_ascii_case(addr));
    let at = if addr.is_empty() { card.map(|c| c.address.clone()).unwrap_or_default() } else { addr.to_string() };
    label_of(names, &at, card.and_then(|c| c.name.clone()))
}

pub fn word_shade(w: eravon_orders::status::Word) -> Shade {
    use eravon_orders::status::Word;
    match w {
        _ if w.done() => Shade::Grey,
        Word::Disputed | Word::AwaitRedraw => Shade::Warn,
        _ if overdue(w) => Shade::Warn,
        _ => Shade::Ok,
    }
}

pub fn terms_exportable(r: &eravon_orders::table::Row) -> bool {
    r.chain.as_ref().is_some_and(|v| v.phase != 0) && !r.instance.is_empty()
}

pub fn overdue(w: eravon_orders::status::Word) -> bool {
    use eravon_orders::status::Word;
    matches!(w, Word::DeliveryOverdue | Word::AcceptOverdue | Word::ConfirmPassed | Word::JudgeOverdue)
}

pub fn overdue_line(r: &eravon_orders::table::Row, seller: bool, lang: crate::lang::Lang) -> Option<String> {
    use crate::house::i18n::Key as K;
    use eravon_orders::status::Word;
    let word = r.status.as_ref().ok()?.word;
    let guild = r.chain.as_ref().is_some_and(eravon_orders::status::guild);
    let day = super::figure::day_or(r.deadline);
    let fill = |k: K| crate::house::i18n::filln_in(lang, k, &[&day]);
    Some(match (word, seller, guild) {
        (Word::DeliveryOverdue, true, _) => fill(K::OrdersHeadDeliveryOverdue),
        (Word::DeliveryOverdue, false, _) => fill(K::BoHeadDeliveryOverdue),
        (Word::AcceptOverdue, _, true) => fill(K::HeadAcceptOverdueGuild),
        (Word::AcceptOverdue, true, false) => fill(K::OrdersHeadAcceptOverdue),
        (Word::AcceptOverdue, false, false) => fill(K::BoHeadAcceptOverdue),
        (Word::ConfirmPassed, true, _) => fill(K::OrdersHeadConfirmPassed),
        (Word::ConfirmPassed, false, _) => fill(K::BoHeadConfirmPassed),
        (Word::JudgeOverdue, _, _) => fill(K::HeadJudgeOverdue),
        _ => return None,
    })
}

pub fn turn_word(w: eravon_orders::status::Word, lang: crate::lang::Lang) -> String {
    use eravon_orders::status::Word;
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    match w {
        Word::AwaitConfirm | Word::ConfirmPassed => t(crate::house::i18n::Key::BoTurnYou),
        Word::AwaitDelivery | Word::AwaitAccept => t(crate::house::i18n::Key::IdSeatAuthor),
        Word::Disputed => t(crate::house::i18n::Key::PlCands),
        Word::AwaitRedraw => t(crate::house::i18n::Key::BoTurnAnyone),
        _ if overdue(w) => t(crate::house::i18n::Key::BoTurnAnyone),
        _ => String::new(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Past {
    Said,
    Unsaid,
}

pub fn row_pill(r: &crate::house::buyer_orders::BRow, lang: crate::lang::Lang, past: Past) -> (String, Shade) {
    match (pre_state(r, lang), r.row.status.as_ref()) {
        _ if past == Past::Said && r.row.past => (past_pill(&r.row, lang).unwrap_or_default(), Shade::Grey),
        (Some(x), _) => x,
        (None, Ok(st)) => (crate::house::i18n::order_word(lang, st.word), word_shade(st.word)),
        (None, Err(e)) => unread_say(lang, e),
    }
}

pub fn counts(rows: &[crate::house::buyer_orders::BRow]) -> (usize, usize) {
    let all: Vec<eravon_orders::table::Row> = rows.iter().map(|r| r.row.clone()).collect();
    let done = rows.iter().filter(|r| eravon_orders::table::done_in(&all, &r.row)).count();
    (rows.len() - done, done)
}

pub fn title(sh: &crate::house::shell::Shell, route: &crate::nav::Route, lang: crate::lang::Lang) -> String {
    use crate::nav::{Detail, Place, Route};
    if let Route::House(Detail::Inner(u, _)) = route {
        return title(sh, &Route::House((**u).clone()), lang);
    }
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    let d = sh;
    let updating = d.seller.goods.as_ref().is_some_and(|g| g.updates.is_some() && g.edit.is_none());
    match route {
        Route::Root(Place::View(crate::nav::View::Goods, _)) | Route::House(Detail::Goods(_)) if updating => t(crate::house::i18n::Key::RelistTitle),
        Route::Root(Place::Home) | Route::Root(Place::Page(_)) => t(crate::house::i18n::Key::NavHome),
        Route::Root(Place::View(v, _)) => crate::lang::t(v.key()).to_string(),
        Route::House(Detail::PayLink) => crate::lang::t(crate::nav::View::PayLink.key()).to_string(),
        Route::House(Detail::Order(sel)) => match d.seller.orders.as_ref().and_then(|o| o.table.as_ref()?.as_ref().ok()?.iter().find(|r| r.instance.eq_ignore_ascii_case(sel)).cloned()) {
            Some(r) => format!("{} {}", t(crate::house::i18n::Key::OrdersOrder), r.number),
            None => t(crate::house::i18n::Key::NavOrders),
        },
        Route::House(Detail::BuyerOrder(i)) => match d.buyer_orders.as_ref().and_then(|b| b.rows.as_ref()?.as_ref().ok()?.iter().find(|x| x.row.instance == *i).cloned()) {
            Some(r) => {
                if r.product.is_empty() {
                    t(crate::house::i18n::Key::BoUntitled)
                } else {
                    r.product.clone()
                }
            }
            None => t(crate::house::i18n::Key::NavOrders),
        },
        Route::House(Detail::Goods(_)) => match d.seller.goods.as_ref() {
            Some(g) => match (&g.edit, &g.shown) {
                (Some(e), _) if !e.draft.name.trim().is_empty() => e.draft.name.clone(),
                (Some(_), _) => t(crate::house::i18n::Key::GoodsNew),
                (None, Some(s)) => match s.view.as_ref().map(|v| v.row.name.clone()) {
                    Ok(n) if !n.trim().is_empty() => n,
                    _ => t(crate::house::i18n::Key::GoodsUnnamed),
                },
                (None, None) => t(crate::house::i18n::Key::NavGoods),
            },
            None => t(crate::house::i18n::Key::NavGoods),
        },
        Route::House(Detail::Cand(_)) => match d.seller.cands.as_ref().and_then(|c| c.detail.as_ref()) {
            Some((row, _, _)) => format!("{} · {}", t(if row.kind == "guild" { crate::house::i18n::Key::CandsGuild } else { crate::house::i18n::Key::PlCands }), row.label),
            None => t(crate::house::i18n::Key::NavCands),
        },
        _ => String::new(),
    }
}

pub fn home_count(v: &Option<Result<u64, crate::house::seller::Said>>, lang: crate::lang::Lang) -> String {
    match v {
        Some(Ok(n)) => n.to_string(),
        Some(Err(e)) if unread(&e.name) => crate::house::i18n::get(lang, crate::house::i18n::Key::HomeNoFigure).0,
        _ => crate::house::i18n::get(lang, crate::house::i18n::Key::SyncNever).0,
    }
}

pub fn home_balance(h: &crate::house::buyer_home::BHome, syncing: bool, lang: crate::lang::Lang) -> (Vec<(String, String)>, String) {
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    let read_any = h.balances.iter().any(|(_, b)| b.as_ref().is_some_and(|r| r.is_ok())) || h.balance.as_ref().is_some_and(|r| r.is_ok());
    if read_any {
        let sums = h.sums();
        let sub = if sums.unpriced > 0 { crate::house::i18n::filln_in(lang, crate::house::i18n::Key::WlUnpricedN, &[&sums.unpriced.to_string()]) } else { String::new() };
        return (vec![(crate::house::coin::usd(&sums.total), "USD".to_string())], sub);
    }
    match &h.balance {
        Some(Err(e)) if unread(&e.name) => (vec![(t(crate::house::i18n::Key::HomeNoFigure), String::new())], unread_word(syncing)),
        _ => (vec![(t(crate::house::i18n::Key::SyncNever), String::new())], String::new()),
    }
}

pub fn unread(name: &str) -> bool {
    name == eravon_chain::fault::Fault::Unread(String::new()).name()
}

pub fn unread_word(syncing: bool) -> String {
    crate::house::i18n::t(if syncing { crate::house::i18n::Key::SyncSyncing } else { crate::house::i18n::Key::SyncNotYet })
}

#[cfg(test)]
mod why_tests {
    use super::*;
    use crate::lang::Lang;
    use eravon_watch::order::State as L;

    fn row(local: Option<L>, note: &str, stage: Option<u64>) -> eravon_orders::table::Row {
        eravon_orders::table::Row {
            chain_id: 1,
            instance: "0x00000000000000000000000000000000000000c1".into(),
            case_id: String::new(),
            record: "r".into(),
            number: String::new(),
            buyer: String::new(),
            party: String::new(),
            label: String::new(),
            product: String::new(),
            amount: "0".into(),
            token: String::new(),
            status: eravon_orders::status::judge_noted(local, None, false, note),
            deadline: 0,
            placed: 0,
            block: None,
            chain: None,
            local,
            handed: false,
            note: note.into(),
            seen: Default::default(),
            terms_hash: String::new(),
            decimals: None,
            past: false,
            logic: String::new(),
            series: stage.map(|s| eravon_terms::doc::Series { id: "0x01".into(), stage: s, stages: 3 }),
        }
    }

    fn stage_note(ended: bool, bps: u16) -> (L, String) {
        let st = eravon_standard::chain::Stage { seller_key: String::new(), buyer_key: String::new(), ended, buyer_bps: bps, series_judge: String::new(), case_id: [0; 32], past: false, logic: String::new() };
        eravon_watch::poll::stage_waits(&Some(("0x00000000000000000000000000000000000000d1".into(), Ok(st))), false).expect("a later stage waits")
    }

    fn machine(s: &str) -> bool {
        s.contains("0x") || s.contains("E_") || s.contains("基点") || s.contains(':') || s.contains("RateStale")
    }

    #[test]
    fn each_held_state_says_its_own_sentence_and_is_never_green() {
        let (prev, prev_note) = stage_note(false, 0);
        let (full, full_note) = stage_note(true, 10_000);
        let (half, half_note) = stage_note(true, 5_000);
        assert_eq!((prev, full, half), (L::AwaitPrev, L::Blocked, L::Blocked));
        assert_eq!(stage_share(&full_note), Some(10_000));
        assert_eq!(stage_share(&half_note), Some(5_000));
        assert_eq!(stage_share(&prev_note), None);
        let cases = [
            (row(Some(L::PriceStale), "price:RateStale:feed 0x00000000000000000000000000000000000000e1;恢复后再发", None), crate::house::i18n::Key::OrdersWhyPrice),
            (row(Some(L::DepositShort), "卖家押金不足,开不了案:E_ACT_BOND:差 3", None), crate::house::i18n::Key::OrdersWhyDeposit),
            (row(Some(L::PendingConsent), "等待买家同意:unread", None), crate::house::i18n::Key::OrdersWhyConsent),
            (row(Some(L::Ready), eravon_watch::send::OPEN_OFF_NOTE, None), crate::house::i18n::Key::OrdersWhyOpenOff),
            (row(Some(L::Ready), eravon_watch::limit::LIMIT_FULL_SAYS, None), crate::house::i18n::Key::OrdersLimitFull),
            (row(Some(L::AwaitPrev), &prev_note, None), crate::house::i18n::Key::OrdersWhyPrevAny),
            (row(Some(L::Blocked), &half_note, None), crate::house::i18n::Key::OrdersWhyStageOff),
        ];
        for lang in [Lang::Zh, Lang::En] {
            for (r, k) in &cases {
                let w = state_why(r, lang).expect("a held state has its sentence");
                assert_eq!(w, crate::house::i18n::get(lang, *k).0, "{:?}", r.local);
                assert!(!machine(&w), "{w}");
                let word = if r.local == Some(L::DepositShort) { eravon_orders::status::Word::PaidAwaitOpen } else { eravon_orders::status::Word::AwaitDeploy };
                assert_eq!(state_say(r, lang), crate::house::i18n::order_word(lang, word), "the pill is the word alone");
            }
            let w = state_why(&row(Some(L::AwaitPrev), &prev_note, Some(3)), lang).unwrap();
            assert_eq!(w, crate::house::i18n::filln_in(lang, crate::house::i18n::Key::OrdersWhyPrev, &["2"]));
            let w = state_why(&row(Some(L::Blocked), &full_note, Some(2)), lang).unwrap();
            assert_eq!(w, crate::house::i18n::filln_in(lang, crate::house::i18n::Key::OrdersWhyStageRefunded, &["1"]));
            let w = state_why(&row(Some(L::Blocked), &half_note, Some(2)), lang).unwrap();
            assert_eq!(w, crate::house::i18n::filln_in(lang, crate::house::i18n::Key::OrdersWhyStageShare, &["1", "50%"]));
            assert!(!machine(&w), "{w}");
            let w = state_why(&row(Some(L::Blocked), "开案前核不过:judge:E_ACT_JUDGE_PAUSED:0x00000000000000000000000000000000000000f1 暂停接单", None), lang).unwrap();
            assert_eq!(w, crate::house::refusal::what(lang, "E_ACT_JUDGE_PAUSED").unwrap());
            assert!(state_why(&row(Some(L::Ready), "", None), lang).is_none(), "a plain ready order says its word alone");
        }
        assert_eq!(state_shade(&row(Some(L::Blocked), &half_note, None)), Shade::Bad);
        for l in [L::PriceStale, L::DepositShort, L::PendingConsent, L::AwaitPrev] {
            assert_eq!(state_shade(&row(Some(l), "x", None)), Shade::Warn, "{l:?}");
        }
        assert_eq!(state_shade(&row(Some(L::Ready), eravon_watch::send::OPEN_OFF_NOTE, None)), Shade::Blue);
        assert_eq!(state_shade(&row(Some(L::Ready), eravon_watch::limit::LIMIT_FULL_SAYS, None)), Shade::Warn, "victim: a buyer whose order the cap shut out, shown green as if about to open");
        assert_eq!(state_shade(&row(Some(L::Ready), "", None)), Shade::Ok);
    }

    #[test]
    fn a_draw_is_said_with_its_transaction_and_a_note_never_raw() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../eravon-watch/src/send.rs")).expect("the writer's source");
        assert!(src.contains(&format!("format!(\"{DREW}{{tx}}\")")), "the draw's note is written as {DREW}{{tx}}");
        let tx = "0x8c42ed5cb5009606594223c1e123785923ca64a4d238f9201e65c44b4636c966";
        assert_eq!(drew_tx(&format!("{DREW}{tx}")), Some(tx));
        assert_eq!(drew_tx("抽签未发:E_V_DOWN:x"), None);
        let r = row(Some(L::Deployed), "", None);
        for lang in [Lang::Zh, Lang::En] {
            assert_eq!(note_say(&r, "抽签未发:E_POOL_GAS:差 0x00000000000000000000000000000000000000ab", lang), crate::house::refusal::what(lang, "E_POOL_GAS").unwrap());
            let w = note_say(&r, &format!("实例已部署({tx}),下一轮发 init"), Lang::Zh);
            assert!(!w.contains("0x"), "{w}");
        }
    }
}

#[cfg(test)]
pub(crate) fn tests_row(past: bool) -> eravon_orders::table::Row {
    past_tests::row(past)
}

#[cfg(test)]
mod past_tests {
    use super::*;

    pub(super) fn row(past: bool) -> eravon_orders::table::Row {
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
            amount: "0".into(),
            token: String::new(),
            status: Ok(eravon_orders::status::Status::of(eravon_orders::status::Word::AwaitConfirm)),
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
            past,
            logic: String::new(),
            series: None,
        }
    }

    #[test]
    fn a_case_on_an_older_contract_is_marked_read_only_and_its_keys_say_why() {
        for lang in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
            let pill = crate::house::i18n::get(lang, crate::house::i18n::Key::OrdersPastPill).0;
            assert_eq!(past_pill(&row(true), lang).as_deref(), Some(pill.as_str()));
            assert!(past_pill(&row(false), lang).is_none());
            assert_eq!(state_pill(&row(true), lang), (pill.clone(), Shade::Grey));
            assert_eq!(state_pill(&row(false), lang).0, state_say(&row(false), lang));
            assert!(past_why(false, lang).is_empty());
        }
        for lang in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
            let switch = crate::house::i18n::get(lang, crate::house::i18n::Key::SetPastCases).0;
            assert!(past_why(true, lang).contains(switch.as_str()), "{lang:?}: {} names {switch}", past_why(true, lang));
        }
        assert!(crate::house::orders::acts(&row(true)).is_empty());
        assert_eq!(crate::house::orders::shown_acts(&row(true)), crate::house::orders::acts(&row(false)));
        assert_eq!(crate::house::i18n::get(crate::lang::Lang::Zh, crate::house::i18n::Key::OrdersPastPill).0, "往代合约");
    }
}

#[cfg(test)]
mod unread_tests {
    #[test]
    fn not_read_yet_is_no_failed_read() {
        assert!(super::unread(eravon_chain::fault::Fault::Unread("x".into()).name()));
        assert!(!super::unread("E_WATCH_NO_ENDPOINT"));
        assert!(!super::unread(eravon_chain::fault::Fault::Disagree("x".into()).name()));
        assert_ne!(super::unread_word(true), super::unread_word(false));
        assert_eq!(super::unread_word(true), crate::house::i18n::t(crate::house::i18n::Key::SyncSyncing));
    }
}

#[cfg(test)]
mod count_tests {
    use eravon_orders::status::{Status, Word};

    fn stage(n: u64, word: Word) -> crate::house::buyer_orders::BRow {
        crate::house::buyer_orders::BRow {
            row: eravon_orders::table::Row {
                chain_id: 1,
                instance: format!("0x{:040x}", n),
                case_id: String::new(),
                record: String::new(),
                number: n.to_string(),
                buyer: String::new(),
                party: String::new(),
                label: String::new(),
                product: "月订".into(),
                amount: "1".into(),
                token: String::new(),
                status: Ok(Status::of(word)),
                deadline: 0,
                placed: n,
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
                series: Some(eravon_terms::doc::Series { id: format!("0x{}", "5e".repeat(32)), stage: n, stages: 3 }),
            },
            owner: String::new(),
            record: String::new(),
            access: eravon_after::act::Access::Key,
            pack: None,
            seller: String::new(),
            product: "月订".into(),
            lf_gap: None,
            budget: None,
            receipt: None,
        }
    }

    #[test]
    fn the_counts_on_the_tabs_are_the_rows_each_tab_lists() {
        let rows = vec![stage(1, Word::Completed), stage(2, Word::AwaitConfirm)];
        let listed = |done: bool| eravon_cli::deskops::buyerpage::shown_of(&rows, Some(done), "", "", "").0.len();
        assert_eq!(super::counts(&rows), (listed(false), listed(true)), "victim: a buyer with a series part way done reads one count on the tab and finds another number of rows under it");
    }
}

#[cfg(test)]
mod outcome_tests {
    use eravon_dispute::view::{CaseView, Ev};
    use eravon_terms::u256::U256;

    fn ev(name: &str, args: &[&str]) -> Ev {
        Ev { name: name.into(), block: 1, log_index: 0, tx: String::new(), args: args.iter().map(|x| x.to_string()).collect() }
    }

    fn ended(events: Vec<Ev>) -> eravon_orders::table::Row {
        let mut r = super::past_tests::row(false);
        r.amount = "15".into();
        r.chain = Some(CaseView {
            phase: 5,
            seats: 1,
            premium: U256::ZERO,
            deposit: U256::ZERO,
            lf_held: U256::ZERO,
            pending_redraw: false,
            redraw_deadline: 0,
            judge: String::new(),
            accepted: 0,
            window_end: 0,
            seat_state: None,
            amount: U256::ZERO,
            token: String::new(),
            buyer_payout: String::new(),
            seller_fund: String::new(),
            seller_payout: String::new(),
            lf: U256::ZERO,
            events,
            past: false,
            logic: String::new(),
        });
        r
    }

    #[test]
    fn a_settled_or_ruled_order_says_what_each_side_got_and_an_open_one_says_nothing() {
        let lang = crate::lang::Lang::Zh;
        let closed = ev("Closed", &["0", "13", "2", "1", "0"]);
        let settled = ended(vec![ev("Settled", &["8750"]), closed.clone()]);
        let said = super::outcome(&settled, &eravon_orders::detail::Terms::Missing, lang).expect("victim: a buyer who sees Settled and not what it came to");
        assert!(said.contains("87.5%") && said.contains("13") && said.contains('2'), "{said}");
        let ruled = ended(vec![ev("Ruled", &["1", "0x00"]), closed.clone()]);
        assert_eq!(super::outcome(&ruled, &eravon_orders::detail::Terms::Missing, lang), None, "a ruling whose ladder is not held says no share rather than a made-up one");
        assert_eq!(super::outcome(&ended(vec![ev("Settled", &["8750"])]), &eravon_orders::detail::Terms::Missing, lang), None, "not closed yet: no split to tell");
        assert_eq!(super::outcome(&super::past_tests::row(false), &eravon_orders::detail::Terms::Missing, lang), None);
    }

    #[test]
    fn a_seller_without_the_receipt_reads_the_products_name_or_waits_for_the_receipt() {
        let lang = crate::lang::Lang::Zh;
        let mut r = super::past_tests::row(false);
        assert_eq!(super::product_name(&r, lang), "等待买家回执", "victim: a seller reading his own product as \"terms not saved\"");
        r.product = "海报".into();
        assert_eq!(super::product_name(&r, lang), "海报");
    }

    #[test]
    fn a_judge_reads_by_its_note_name_then_the_given_name_then_the_address() {
        let a = "0x9d0d000000000000000000000000000000002044";
        let names = vec![(a.to_string(), "甲".to_string())];
        assert_eq!(super::label_of(&names, a, Some("某判官".into())), "甲", "victim: a seller who saw 甲 on one order and an address on the next");
        assert_eq!(super::label_of(&[], a, Some("某判官".into())), "某判官");
        assert_eq!(super::label_of(&[], a, Some(" ".into())), eravon_orders::table::short(a));
        assert_eq!(super::label_of(&names, &format!("galeed:guild:1:{a}"), None), "甲");
    }
}
