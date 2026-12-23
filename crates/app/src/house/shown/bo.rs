use eravon_literals::json::Out;

use super::face::{amount, key_row, obj, opt, pairs, refusal_box, s, said, said_opt};
use super::order::{pick, pre_state, state_say, state_shade, state_why};
use super::Shade;
use crate::house::buyer_orders::{BOrders, BRow, Open};
use crate::house::i18n::{filln, get, get_named, Key, Lang};
use crate::house::seller::Said;

fn w(lang: Lang, k: Key) -> String {
    get(lang, k).0
}

pub fn goods(r: &BRow, lang: Lang) -> String {
    if r.product.is_empty() { w(lang, Key::BoUntitled) } else { r.product.clone() }
}

pub fn list_name(r: &BRow, lang: Lang) -> String {
    let mut name = if r.product.is_empty() { super::figure::short(&r.row.instance) } else { r.product.clone() };
    if let Some(x) = &r.row.series {
        name = crate::fill_in!(lang, Key::OrdersSeriesStage; name, x.stage.to_string(), x.stages.to_string());
    }
    if r.access == eravon_after::act::Access::ByCall {
        name = format!("{name} · {}", w(lang, Key::BoReadOnly));
    }
    name
}

pub fn money(r: &BRow, lang: Lang, v: &str) -> String {
    super::figure::money_or(r.row.chain_id, lang, v, r.row.decimals, &r.row.token)
}

pub fn money_short(r: &BRow, lang: Lang, v: &str) -> String {
    super::figure::money_short_or(r.row.chain_id, lang, v, r.row.decimals, &r.row.token)
}

pub fn pair(r: &BRow, lang: Lang, v: &str) -> (String, String) {
    crate::house::coin::pair(r.row.chain_id, lang, v, r.row.decimals, &r.row.token)
}

pub struct HeadCells {
    pub number: String,
    pub amount: String,
    pub placed: String,
    pub why: Option<String>,
}

pub fn head_cells(r: &BRow, lang: Lang) -> HeadCells {
    let why = if r.row.chain.as_ref().is_some_and(|v| v.phase != 0) { state_why(&r.row, lang) } else { None };
    HeadCells { number: r.row.number.clone(), amount: pair(r, lang, &r.row.amount).0, placed: format!("{} {}", w(lang, Key::BoKvPlaced), super::figure::day_or(r.row.placed)), why }
}

pub fn head(r: &BRow, lang: Lang) -> (String, String, String, Shade) {
    let c = head_cells(r, lang);
    let sub = [Some(c.number), Some(c.amount), Some(c.placed), c.why].into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let (say, shade) = pre_state(r, lang).unwrap_or_else(|| (state_say(&r.row, lang), state_shade(&r.row)));
    (goods(r, lang), sub, say, shade)
}

pub fn judge_say(r: &BRow, d: &Out, named: &str, lang: Lang) -> String {
    let judge_state = pick(d, &["overview", "judgeState"]);
    match (r.row.chain.as_ref().is_some_and(|v| v.phase != 0), judge_state.is_empty()) {
        (false, _) => w(lang, Key::BoJudgeAtOpen),
        (true, true) => named.to_string(),
        (true, false) => crate::house::i18n::judge_state(lang, &judge_state),
    }
}

pub struct Acts {
    pub all: Vec<&'static str>,
    pub main: Vec<&'static str>,
    pub lead: Option<&'static str>,
}

pub fn overview_acts(r: &BRow, advance: Option<&Result<eravon_after::act::AdvanceCard, Said>>, sweepable: Option<&Result<Vec<crate::house::buyer_orders::Owing>, Said>>) -> Acts {
    let redraw = r.row.status.as_ref().is_ok_and(|s| s.word == eravon_orders::status::Word::AwaitRedraw);
    let ran_out = r.row.status.as_ref().is_ok_and(|s| s.ran_out.is_some());
    let due_now = advance.is_some_and(|c| c.as_ref().is_ok_and(|c| c.due.ran_out()));
    let ruled = r.row.status.as_ref().ok().and_then(|s| s.buyer_lead(r.access == eravon_after::act::Access::Company));
    let stamp = redraw || ran_out || advance.is_some_and(|c| c.as_ref().map_or(true, |c| c.due.moves()));
    let nothing = sweepable.is_some_and(|s| s.as_ref().is_ok_and(Vec::is_empty));
    let acts: Vec<&'static str> = crate::house::buyer_orders::shown_acts(r).iter().copied().filter(|a| (*a != "advance" || stamp) && !(nothing && *a == "sweep")).collect();
    let has = |a: &str| acts.contains(&a);
    let main: Vec<&'static str> = if r.budget.is_some() {
        Vec::new()
    } else if eravon_orders::table::done(&r.row) {
        vec!["export"]
    } else if let Some(a) = ruled.filter(|a| has(a)) {
        vec![a]
    } else if due_now && has("advance") {
        vec!["advance"]
    } else if has("commit") {
        vec!["commit"]
    } else if has("dispute") && has("confirm") {
        vec!["dispute", "confirm"]
    } else if has("confirm") {
        vec!["confirm"]
    } else {
        Vec::new()
    };
    let lead = main.iter().copied().find(|a| *a == "confirm").or_else(|| main.first().copied());
    Acts { all: acts, main, lead }
}

pub fn act_label(lang: Lang, a: &str) -> String {
    if a == "export" { w(lang, Key::IdExportGroup) } else { get_named(lang, &format!("bo.act.{a}")).0 }
}

pub fn deadline_line(r: &BRow, lang: Lang) -> String {
    if let Some(x) = super::order::overdue_line(&r.row, false, lang) {
        return x;
    }
    if r.row.deadline == 0 { String::new() } else { format!("{} {}", w(lang, Key::OrdersColDeadline), super::figure::day_or(r.row.deadline)) }
}

pub fn goods_doc_say(r: &BRow, lang: Lang) -> String {
    w(lang, if r.budget.is_some() { Key::BoTermsSaved } else { Key::CaseFrozen })
}

pub fn lf_gap_line(r: &BRow, lang: Lang) -> Option<(String, bool)> {
    match &r.lf_gap {
        Some(Ok(g)) => Some((crate::house::coin::amount(r.row.chain_id, lang, g, r.row.decimals, &r.row.token, crate::house::coin::Form::Full), false)),
        Some(Err(e)) => Some((crate::house::refusal::line(lang, &e.name, &e.detail), true)),
        None => None,
    }
}

pub fn open_by(lang: Lang, until: u64) -> String {
    crate::house::i18n::filln_in(lang, Key::BoOpenByLapse, &[&super::figure::short_at(until)])
}

pub fn detail_rows(r: &BRow, judge: &str, lang: Lang) -> Vec<(String, String)> {
    let mut rows = vec![(w(lang, if r.budget.is_some() { Key::BoPayAddr } else { Key::SetContractAddr }), r.row.instance.clone()), (w(lang, Key::IdAddress), r.owner.clone())];
    if !r.seller.is_empty() {
        rows.push((w(lang, Key::BoSellerAddr), r.seller.clone()));
    }
    if !judge.is_empty() {
        rows.push((w(lang, Key::OrdersKvJudgeAddr), judge.to_string()));
    }
    rows.push((w(lang, Key::PlToken), r.row.token.clone()));
    rows.push((w(lang, Key::OrdersAmount), crate::house::coin::amount(r.row.chain_id, lang, &r.row.amount, r.row.decimals, &r.row.token, crate::house::coin::Form::Full)));
    if let Some(x) = super::order::state_raw(&r.row) {
        rows.push((w(lang, Key::OrdersKvStateRaw), x));
    }
    rows
}

pub enum Budget {
    Lapsed { sub: String },
    Ended { title: String },
    Short { sub: String },
    Pay { sub: String, uri: String, waiting: String },
    Wait { sub: String, open: bool },
}

pub fn budget_of(r: &BRow, b: &eravon_cli::deskops::buyerpage::Budget, lang: Lang) -> Budget {
    let m = |v: &str| pair(r, lang, v).0;
    let until = super::figure::short_at(b.until);
    if b.lapsed {
        return Budget::Lapsed { sub: if b.revoked { w(lang, Key::BoRevokedTake) } else { filln(Key::BoNotOpenedBy, &[&until]) } };
    }
    if b.emptied.is_some() {
        return Budget::Ended { title: crate::house::i18n::order_word(lang, eravon_cli::deskops::buyerpage::ended_word(b)) };
    }
    if !b.paid() && b.deposit_short {
        return Budget::Short { sub: filln(Key::BhNoteDepositShort, &[&r.product]) };
    }
    if !b.paid() {
        return Budget::Pay { sub: m(&b.need), uri: b.pay_uri.clone(), waiting: filln(Key::BoWaitArrival, &[&m(&b.have), &m(&b.need)]) };
    }
    Budget::Wait { sub: filln(Key::BoWaitOpenBy, &[&until]), open: buyer_opens(b.buyer_may_open, r.access) }
}

pub fn buyer_opens(buyer_may_open: bool, access: eravon_after::act::Access) -> bool {
    buyer_may_open && matches!(access, eravon_after::act::Access::Key | eravon_after::act::Access::Company)
}

pub fn row_buyer_opens(r: &BRow) -> bool {
    let may = r.pack.as_ref().and_then(|b| eravon_link::pack::pack(b).ok()).is_some_and(|pk| pk.listing.order.buyer_may_open);
    buyer_opens(may, r.access)
}

pub fn cancel_key(b: &eravon_cli::deskops::buyerpage::Budget) -> Key {
    if b.paid() { Key::BoActCancelRefund } else { Key::BoActCancel }
}

pub fn delivery_rows(d: &Out, lang: Lang) -> (bool, Vec<(String, String)>) {
    let done = pick(d, &["delivery", "done"]) == "true";
    let mut rows = Vec::new();
    if done {
        let files = pick(d, &["delivery", "files"]);
        if !files.is_empty() {
            rows.push((w(lang, Key::OrdersFileSheet), filln(Key::BoFilesN, &[&files])));
        }
        let note = pick(d, &["delivery", "note"]);
        rows.push((w(lang, Key::BoNote), if note.is_empty() { "·".to_string() } else { note }));
    }
    (done, rows)
}

pub fn dispute_rows(r: Option<&BRow>, d: &Out, lang: Lang) -> Option<Vec<(String, String)>> {
    let deadline = pick(d, &["dispute", "deadline"]);
    if deadline.is_empty() {
        return None;
    }
    let lf = pick(d, &["dispute", "lf"]);
    Some(vec![
        (w(lang, Key::BoRuleBy), super::figure::day_or(deadline.parse::<u64>().unwrap_or(0))),
        (w(lang, Key::OrdersBuyerLf), r.map_or(lf.clone(), |r| money(r, lang, &lf))),
        (w(lang, Key::BoEvidence), pick(d, &["dispute", "evidence"])),
    ])
}

pub fn record_rows(d: &Out) -> (Vec<(String, String)>, String) {
    let marks: Vec<(String, String)> = match d {
        Out::O(m) => match m.iter().find(|(k, _)| *k == "record").map(|(_, v)| v) {
            Some(Out::A(v)) => v.iter().map(|x| (super::figure::short_at(pick(x, &["at"]).parse::<u64>().unwrap_or(0)), pick(x, &["say"]))).collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    (marks, pick(d, &["record", "detail"]))
}

pub fn fee_rows(r: Option<&BRow>, d: &Out, lang: Lang) -> (Vec<(String, String)>, Vec<(String, String)>) {
    let m = |v: &str| r.map_or(v.to_string(), |r| money(r, lang, v));
    let unread = pick(d, &["fee", "judgeFee", "name"]);
    let judge = if unread.is_empty() { super::figure::by_seller(lang, &m(&pick(d, &["fee", "judgeFee"]))) } else { crate::house::refusal::line(lang, &unread, &pick(d, &["fee", "judgeFee", "detail"])) };
    let mut v = vec![(w(lang, Key::ExPrice), m(&pick(d, &["fee", "amount"]))), (w(lang, Key::CandsQPremium), judge)];
    let mine = pick(d, &["fee", "mineFee"]);
    if !mine.is_empty() {
        let txs = pick(d, &["fee", "mineTxs"]);
        let chain = r.map_or(0, |r| r.row.chain_id);
        v.push((w(lang, Key::BoMineFee), if txs.is_empty() { mine } else { format!("{} · {}", crate::house::gasusd::fee(chain, lang, &mine).shown, filln(Key::BoTxs, &[&txs])) }));
    }
    let later = w(lang, Key::OrdersSplitLater);
    let part = |k: &str| {
        let x = pick(d, &["fee", "split", k]);
        if x.is_empty() { later.clone() } else { m(&x) }
    };
    let split = vec![(w(lang, Key::OrdersSplitBuyer), part("buyer")), (w(lang, Key::OrdersSplitSeller), part("seller")), (w(lang, Key::OrdersSplitJudge), part("judge")), (w(lang, Key::OrdersSplitBond), part("bondToBuyer"))];
    (v, split)
}

pub fn mine_fee_raw(d: &Out, lang: Lang) -> String {
    let mine = pick(d, &["fee", "mineFee"]);
    if mine.is_empty() || !pick(d, &["fee", "mineFee", "name"]).is_empty() { String::new() } else { crate::house::coin::eth(lang, &mine, crate::house::coin::Form::Full) }
}

pub fn confirm_rows(r: Option<&BRow>, c: &eravon_after::act::ConfirmCard, lang: Lang) -> (Vec<(String, String)>, Vec<(String, String)>) {
    let later = w(lang, Key::BoFeeLater);
    let short = |v: &str| r.map_or(v.to_string(), |r| money_short(r, lang, v));
    let raw = |v: Option<&str>| v.map_or_else(|| later.clone(), |v| format!("{} · {v}", r.map_or(v.to_string(), |r| money(r, lang, v))));
    let seller_pays = |v: Option<&str>, x: String| if v.is_some() { super::figure::by_seller(lang, &x) } else { x };
    (
        vec![(w(lang, Key::BoToSeller), c.to_seller.as_deref().map_or_else(|| later.clone(), short)), (w(lang, Key::CandsQPremium), seller_pays(c.judge_fee.as_deref(), c.judge_fee.as_deref().map_or_else(|| later.clone(), short)))],
        vec![(w(lang, Key::BoToSeller), raw(c.to_seller.as_deref())), (w(lang, Key::CandsQPremium), seller_pays(c.judge_fee.as_deref(), raw(c.judge_fee.as_deref())))],
    )
}

pub fn refund_rows(names: &[(String, String)], r: Option<&BRow>, o: &Open, d: &Out, rf: &eravon_after::act::Refund, lang: Lang) -> (Vec<(String, String)>, Vec<(String, String)>) {
    let short = |v: &str| r.map_or(v.to_string(), |r| money_short(r, lang, v));
    let judge = pick(d, &["overview", "judge"]);
    let range = rf.rungs.iter().map(|(b, _, _)| super::figure::pct(*b)).collect::<Vec<_>>().join(" · ");
    let by = r.and_then(|r| r.row.chain.as_ref()).map(|v| v.window_end).unwrap_or(0);
    let mut v = vec![(w(lang, Key::PlCands), if judge.is_empty() { "·".into() } else { super::order::judge_named(names, o, &judge) }), (w(lang, Key::BoLf), filln(Key::BoLfNow, &[&short(&rf.lf)]))];
    if !range.is_empty() {
        v.push((w(lang, Key::BoRulingRange), format!("{} {range}", w(lang, Key::PlToBuyer))));
    }
    v.push((w(lang, Key::BoLapse), match &rf.lapse {
        Ok((b, _, _)) => filln(Key::BoLapseSay, &[&format!("{} {}", w(lang, Key::PlToBuyer), super::figure::pct(*b))]),
        Err(e) => e.clone(),
    }));
    if by != 0 {
        v.push((w(lang, Key::BoApplyBy), filln(Key::BoApplyBySay, &[&super::figure::short_at(by)])));
    }
    let raw = |x: &str| format!("{} · {x}", r.map_or(x.to_string(), |r| money(r, lang, x)));
    (v, vec![(w(lang, Key::BoLf), raw(&rf.lf)), (w(lang, Key::BoStray), raw(&rf.stray)), (w(lang, Key::BoNeed), raw(&rf.need))])
}

pub fn offer_rows(of: &eravon_after::act::Offer, lang: Lang) -> Vec<(String, String)> {
    let seller = w(lang, if of.seller_by_call { Key::BoOfferSellerByCall } else { Key::BoOfferSellerSigned });
    vec![(w(lang, Key::BoBuyerBps), super::figure::pct(u64::from(of.st.buyer_bps))), (w(lang, Key::BoExpiry), super::figure::day_or(of.st.expiry)), (w(lang, Key::BoOfferSeller), seller)]
}

pub fn timeout_rows(r: &BRow, o: &Open, a: &str, lang: Lang) -> (Vec<(String, String)>, Shade) {
    let goods = if r.product.is_empty() { w(lang, Key::BoTermsMissing) } else { r.product.clone() };
    let (say, shade) = pre_state(r, lang).unwrap_or_else(|| (state_say(&r.row, lang), state_shade(&r.row)));
    let mut v = vec![(w(lang, Key::PlTitle), goods), (w(lang, Key::OrdersAmount), money(r, lang, &r.row.amount)), (w(lang, Key::SetZkState), say)];
    if let (Some(Ok(bg)), "cancel" | "expire") = (&r.budget, a) {
        v.push((w(lang, Key::BoArrived), money(r, lang, &bg.have)));
        v.push((w(lang, Key::BoRefundTo), bg.payout.clone()));
    }
    if let (Some(Ok(c)), "cancel") = (&o.gas, a) {
        let coin = coin_of(r.row.chain_id, lang);
        let now = eravon_literals::units::pair(&c.balance, Some(eravon_literals::constants::NATIVE_DECIMALS), Some(&coin), crate::house::coin::words(lang)).0;
        v.push((crate::house::i18n::filln_in(lang, Key::BoCoinNow, &[&coin]), now));
    }
    if let (Some(Ok(c)), "advance") = (&o.advance, a) {
        if let Some((b, s_, j)) = &c.shares {
            v.push((w(lang, Key::OrdersSplitBuyer), money(r, lang, b)));
            v.push((w(lang, Key::OrdersSplitSeller), money(r, lang, s_)));
            v.push((w(lang, Key::OrdersSplitJudge), money(r, lang, j)));
        }
    }
    (v, shade)
}

fn coin_of(chain: u64, lang: Lang) -> String {
    eravon_literals::constants::native_of(chain).map_or_else(|| w(lang, Key::WlNative), str::to_string)
}

pub fn cancel_line(r: &BRow, o: &Open, lang: Lang) -> (String, bool) {
    let chain = r.row.chain_id;
    let short = match &o.gas {
        Some(Ok(c)) if !c.covered() => crate::house::refusal::fee_line(lang, &eravon_cli::send::fee_short(chain, &c.balance, &c.need).detail()),
        _ => None,
    };
    match short {
        Some(l) => (l, true),
        None => (crate::house::i18n::filln_in(lang, Key::BoCancelNeedsCoin, &[&coin_of(chain, lang)]), false),
    }
}

pub fn sweep_tokens(sh: &crate::shell::Shell, r: Option<&BRow>, lang: Lang) -> Vec<(String, String)> {
    sweep_tokens_on(crate::house::coin::home(&sh.settings), r.map(|r| r.row.chain_id), lang)
}

pub fn sweep_tokens_on(home: u64, order_chain: Option<u64>, lang: Lang) -> Vec<(String, String)> {
    let chain = order_chain.unwrap_or(home);
    let mut v = vec![(String::new(), w(lang, Key::BoTokenOwn))];
    v.extend(eravon_vault::tokens::on_chain(&crate::house::coin::rows(), chain).into_iter().map(|t| (t.address.clone(), t.label.clone())));
    v
}

pub fn sweep_rows(r: Option<&BRow>, sweepable: Option<&Result<Vec<crate::house::buyer_orders::Owing>, Said>>, lang: Lang) -> Vec<(String, String)> {
    let Some(Ok(v)) = sweepable else { return Vec::new() };
    v.iter()
        .filter_map(|x| x.got.as_ref().ok())
        .map(|ow| {
            let own = r.filter(|r| r.row.token.eq_ignore_ascii_case(&ow.token));
            let amount = match own {
                Some(r) => money(r, lang, &ow.amount),
                None => crate::house::coin::amount(r.map_or(1, |r| r.row.chain_id), lang, &ow.amount, None, &ow.token, crate::house::coin::Form::Full),
            };
            (ow.token.clone(), amount)
        })
        .collect()
}

pub fn sweep_nothing(sweepable: Option<&Result<Vec<crate::house::buyer_orders::Owing>, Said>>, lang: Lang) -> Option<String> {
    matches!(sweepable, Some(Ok(v)) if v.is_empty()).then(|| w(lang, Key::ErrEP6NOTHING))
}

pub fn sweep_rereads(sweepable: Option<&Result<Vec<crate::house::buyer_orders::Owing>, Said>>) -> bool {
    match sweepable {
        Some(Err(_)) => true,
        Some(Ok(v)) => v.iter().any(|x| x.got.is_err()),
        None => false,
    }
}

pub fn sweep_unread(sweepable: Option<&Result<Vec<crate::house::buyer_orders::Owing>, Said>>, lang: Lang) -> Option<String> {
    let Some(Ok(v)) = sweepable else { return None };
    let names: Vec<&str> = v.iter().filter(|x| x.got.is_err()).map(|x| x.name.as_str()).collect();
    (!names.is_empty()).then(|| format!("{} {}", w(lang, Key::WlUnread), names.join(&w(lang, Key::ListJoin))))
}

pub fn owed_rows(r: Option<&BRow>, ow: &eravon_after::act::Owed, token: &str, lang: Lang) -> Vec<(String, String)> {
    let m = |v: &str| match (token.trim().is_empty(), r) {
        (true, Some(r)) => money(r, lang, v),
        (true, None) => v.to_string(),
        (false, r) => crate::house::coin::amount(r.map_or(1, |r| r.row.chain_id), lang, v, None, token.trim(), crate::house::coin::Form::Full),
    };
    vec![(w(lang, Key::BoOwed), m(&ow.amount)), (w(lang, Key::BoBalance), m(&ow.balance))]
}

pub fn seal_face(lang: Lang, judge: Option<&Result<crate::house::judge_card::Card, Said>>, sealable: bool) -> Out {
    let who = match judge {
        Some(Ok(c)) => c.name.clone().unwrap_or_else(|| eravon_orders::table::short(&c.address)),
        _ => w(lang, Key::PlCands),
    };
    let mut m = vec![("who", s(who)), ("sealable", Out::B(sealable)), ("exportLabel", s(w(lang, Key::SealExportKey)))];
    match judge {
        None => m.push(("read", s(w(lang, Key::JudgeReadKey)))),
        Some(Err(e)) => m.push(("sub", s(crate::house::refusal::line(lang, &e.name, &e.detail)))),
        Some(Ok(card)) => match crate::house::judge_card::pick_said(card) {
            Some(p) => {
                let one = crate::house::judge_card::may_seal(card);
                m.push(("sub", s(format!("{} · {p}", w(lang, Key::JudgeRecipient)))));
                m.push(("go", s(if one { "export" } else { "none" })));
            }
            None => {
                let now = card.audit();
                let running = matches!(now, crate::chainx::audit::State::Auditing | crate::chainx::audit::State::Partial(_));
                m.push(("sub", s(super::case::audit_state_word(lang, &card.key, &now).unwrap_or_default())));
                m.push(("go", s(if running { "none" } else { "audit" })));
                m.push(("address", s(card.address.clone())));
            }
        },
    }
    if !sealable {
        m.push(("nothing", s(w(lang, Key::SealNothing))));
    }
    obj(m)
}

fn rows_out(v: &[(String, String)]) -> Out {
    pairs(v)
}

fn list_row(r: &BRow, lang: Lang) -> Out {
    let (say, shade) = super::order::row_pill(r, lang, super::order::Past::Said);
    obj(vec![
        ("amount", amount(&pair(r, lang, &r.row.amount))),
        ("deadline", s(if r.row.deadline == 0 { String::new() } else { super::figure::day_or(r.row.deadline) })),
        ("instance", s(r.row.instance.clone())),
        ("number", s(r.row.number.clone())),
        ("lfGap", lf_gap_line(r, lang).map_or(Out::Null, |(x, _)| s(x))),
        ("name", s(list_name(r, lang))),
        ("say", s(say)),
        ("seller", s(if r.row.label.is_empty() { eravon_orders::table::short(&r.seller) } else { r.row.label.clone() })),
        ("shade", s(shade.word())),
    ])
}

fn keys(lang: Lang, tags: &[&'static str], can: bool, why: &str, lacks: &dyn Fn(&str) -> bool, lacks_why: &str) -> Out {
    Out::A(tags.iter().map(|a| {
        let on = *a == "export" || (can && !lacks(a));
        key_row(a, act_label(lang, a), on, if lacks(a) { lacks_why } else { why })
    }).collect())
}

fn budget_out(r: &BRow, lang: Lang, can: bool, why: &str) -> Out {
    let lacks = |a: &str| r.row.past && eravon_after::act::PAST_LACKS_ACTS.contains(&a);
    let lacks_why = super::order::lacks_why(true, lang);
    let b = match r.budget.as_ref() {
        None => return Out::Null,
        Some(Err(e)) => return obj(vec![("box", refusal_box(lang, &super::face::line_of(lang, e), e)), ("form", s("error"))]),
        Some(Ok(b)) => b,
    };
    let have = amount(&pair(r, lang, &b.have));
    let payout = s(super::figure::short(&b.payout));
    let cancel = key_row("cancel", w(lang, cancel_key(b)), can && !lacks("cancel"), if lacks("cancel") { &lacks_why } else { why });
    let one = |k: &str, v: Out| obj(vec![("k", s(k)), ("v", v)]);
    let mut m: Vec<(&'static str, Out)> = vec![("have", have.clone()), ("payout", payout.clone()), ("payoutFull", s(b.payout.clone()))];
    match budget_of(r, b, lang) {
        Budget::Lapsed { sub } => {
            m.push(("form", s("lapsed")));
            m.push(("title", s(w(lang, Key::BoActExpire))));
            m.push(("sub", s(sub)));
            m.push(("keys", keys(lang, &["expire"], can, why, &lacks, &lacks_why)));
            m.push(("facts", Out::A(vec![one(&w(lang, Key::BoArrived), have), one(&w(lang, Key::BoRefundTo), payout)])));
        }
        Budget::Ended { title } => {
            m.push(("form", s("ended")));
            m.push(("title", s(title)));
            m.push(("sub", s(w(lang, Key::BoNothingLeft))));
            m.push(("facts", Out::A(vec![one(&w(lang, Key::BoArrived), have), one(&w(lang, Key::BoRefundTo), payout)])));
        }
        Budget::Short { sub } => {
            m.push(("form", s("short")));
            m.push(("title", s(w(lang, Key::PlTabPay))));
            m.push(("sub", s(sub)));
            m.push(("facts", Out::A(vec![one(&w(lang, Key::BoArrived), have), one(&w(lang, Key::BoRefundTo), payout)])));
            m.push(("cancel", cancel));
        }
        Budget::Pay { sub, uri, waiting } => {
            m.push(("form", s("pay")));
            m.push(("title", s(w(lang, Key::PlTabPay))));
            m.push(("sub", s(sub)));
            m.push(("scan", s(w(lang, Key::BoPayScan))));
            m.push(("uri", s(uri)));
            m.push(("waiting", s(waiting)));
            let mut ks = Vec::new();
            if r.access == eravon_after::act::Access::Key {
                ks.push(key_row("pay", w(lang, Key::BoPayLocal), can && !r.row.past, if r.row.past { &lacks_why } else { why }));
            }
            ks.push(key_row("wallet", w(lang, Key::BoOpenInWallet), !r.row.past, &if r.row.past { get_named(lang, "err.E_A1_PAST_LISTING").0 } else { why.to_string() }));
            ks.push(key_row("copy", w(lang, Key::IdDoCopy), true, ""));
            ks.push(cancel);
            m.push(("keys", Out::A(ks)));
        }
        Budget::Wait { sub, open } => {
            m.push(("form", s("wait")));
            m.push(("title", s(w(lang, Key::WlKindOpen))));
            m.push(("sub", s(sub)));
            m.push(("keys", if open { keys(lang, &["openCase"], can, why, &lacks, &lacks_why) } else { Out::A(Vec::new()) }));
            m.push(("facts", Out::A(vec![one(&w(lang, Key::BoArrived), have), one(&w(lang, Key::SetOpenWindow), s(super::figure::short_at(b.until))), one(&w(lang, Key::BoRefundTo), payout)])));
            m.push(("cancel", cancel));
        }
    }
    obj(m)
}

pub fn back_host(data: &str, r: &BRow, detail: &Out) -> Option<String> {
    if !matches!(pick_out(detail, &["overview", "backPage"]), Some(Out::B(true))) {
        return None;
    }
    eravon_cli::deskops::buyerpage::back_page(data, r).and_then(|u| crate::house::platform::back_ok(&u).ok())
}

fn pick_out<'a>(o: &'a Out, path: &[&str]) -> Option<&'a Out> {
    path.iter().try_fold(o, |at, k| match at {
        Out::O(m) => m.iter().find(|(n, _)| n == k).map(|(_, v)| v),
        _ => None,
    })
}

pub fn open_out(sh: &crate::shell::Shell, b: &BOrders, o: &Open, lang: Lang) -> Out {
    let d = o.detail.clone().unwrap_or(Out::O(Vec::new()));
    let row = b.rows.as_ref().and_then(|x| x.as_ref().ok()).and_then(|x| x.iter().find(|x| x.row.instance == o.instance)).cloned();
    let r = row.as_ref();
    let co = r.is_some_and(|r| r.access == eravon_after::act::Access::Company);
    let judge = pick(&d, &["overview", "judge"]);
    let named = super::order::judge_named(&sh.desk.cand_names.2, o, &judge);
    let mut m: Vec<(&'static str, Out)> = vec![("instance", s(o.instance.clone())), ("tab", s(o.tab.word())), ("sheet", opt(sh.desk.bo_sheet.map(str::to_string)))];
    if let Some(r) = r {
        let (title, _, say, shade) = head(r, lang);
        let c = head_cells(r, lang);
        m.push(("head", obj(vec![("amount", s(c.amount)), ("number", s(c.number)), ("placed", s(c.placed)), ("say", s(say)), ("shade", s(shade.word())), ("title", s(title))])));
        let locked = super::order::past_locked(r.row.past);
        let cause = if locked { None } else { sh.write_cause(crate::house::shell::Write::order(co, r.row.chain_id)) };
        let can = !locked && cause.is_none();
        let why = match cause {
            Some(c) => super::said::write_why(lang, c),
            None => super::order::past_why(locked, lang),
        };
        let Acts { all: acts, main, lead } = overview_acts(r, o.advance.as_ref(), o.sweepable.as_ref());
        let jsay = judge_say(r, &d, &named, lang);
        m.push(("budget", budget_out(r, lang, can, &why)));
        if r.budget.is_none() {
            let (say, shade) = pre_state(r, lang).unwrap_or_else(|| (state_say(&r.row, lang), state_shade(&r.row)));
            let outcome = super::order::outcome(&r.row, &crate::house::case::pack_terms(r.pack.as_deref()), lang);
            m.push(("card", obj(vec![
                ("deadline", s(deadline_line(r, lang))),
                ("facts", pairs(&[(w(lang, Key::OrdersAmount), pair(r, lang, &r.row.amount).0), (w(lang, Key::PlCands), jsay.clone()), (w(lang, Key::BoKvPlaced), eravon_orders::when::day(r.row.placed))])),
                ("lead", opt(lead.map(str::to_string))),
                ("main", keys(lang, &main, can, &why, &|_| false, "")),
                ("past", opt(super::order::past_pill(&r.row, lang))),
                ("say", s(say)),
                ("shade", s(shade.word())),
                ("done", Out::B(eravon_orders::table::done(&r.row))),
            ].into_iter().chain(outcome.map(|x| ("outcome", s(x)))).collect())));
        }
        let used: Vec<&str> = if matches!(r.budget, Some(Ok(_))) { vec!["openCase", "cancel", "expire"] } else { main.clone() };
        let ops: Vec<&'static str> = acts.iter().copied().filter(|a| !used.contains(a)).collect();
        m.push(("ops", keys(lang, &ops, can, &why, &|_| false, "")));
        m.push(("basics", obj(vec![
            ("backHost", opt(back_host(&sh.desk.data, r, &d))),
            ("deadline", s(super::figure::day_or(r.row.deadline))),
            ("explorer", opt(eravon_literals::constants::explorer_of(r.row.chain_id, &r.row.instance))),
            ("chain", s(crate::house::coin::chain_name(r.row.chain_id, None))),
            ("instance", s(r.row.instance.clone())),
            ("number", s(r.row.number.clone())),
            ("goodsDoc", if r.pack.is_some() { s(goods_doc_say(r, lang)) } else { Out::Null }),
            ("goodsMissing", s(w(lang, Key::BoTermsMissing))),
            ("judge", s(jsay)),
            ("judgeGo", Out::B(r.row.chain.as_ref().is_some_and(|v| v.phase != 0))),
            ("lfGap", lf_gap_line(r, lang).map_or(Out::Null, |(x, bad)| obj(vec![("bad", Out::B(bad)), ("text", s(x))]))),
            ("openBy", match &r.budget {
                Some(Ok(bg)) => s(open_by(lang, bg.until)),
                _ => Out::Null,
            }),
            ("receipt", opt(r.receipt.clone())),
            ("refundTo", match &r.budget {
                Some(Ok(bg)) => s(bg.payout.clone()),
                _ => Out::Null,
            }),
            ("seller", s(r.seller.clone())),
            ("sellerLabel", s(r.row.label.clone())),
            ("sellerShort", s(if r.seller.is_empty() { "·".to_string() } else { eravon_orders::table::short(&r.seller) })),
        ])));
        m.push(("details", rows_out(&detail_rows(r, &judge, lang))));
        if let Some(a @ ("advance" | "expire" | "cancel" | "openCase" | "confirmHand")) = sh.desk.bo_sheet {
            let (rows, _) = timeout_rows(r, o, a, lang);
            let (line, short) = if a == "cancel" { let (l, sh) = cancel_line(r, o, lang); (Out::S(l), sh) } else { (Out::Null, false) };
            m.push(("timeout", obj(vec![("act", s(a)), ("line", line), ("rows", rows_out(&rows)), ("send", s(get_named(lang, &format!("bo.act.{a}")).0)), ("short", Out::B(short)), ("tag", s(match a {
                "advance" => "advanceSend",
                "cancel" => "cancelSend",
                "openCase" => "openSend",
                "confirmHand" => "confirmHandSend",
                _ => "expireSend",
            })), ("title", s(get_named(lang, &format!("bo.act.{a}")).0))])));
        }
    }
    let (done, drows) = delivery_rows(&d, lang);
    m.push(("delivery", obj(vec![("done", Out::B(done)), ("rows", rows_out(&drows)), ("state", s(w(lang, if done { Key::BoDelivered } else { Key::BoNotDelivered })))])));
    m.push(("dispute", match dispute_rows(r, &d, lang) {
        None => Out::Null,
        Some(v) => obj(vec![("rows", rows_out(&v)), ("seal", seal_face(lang, o.judge.as_ref(), o.sealable.is_some()))]),
    }));
    m.push(("sealed", match &o.sealed {
        Some(Ok(x)) => obj(vec![("dir", s(x.dir.clone())), ("files", Out::A(x.files.iter().map(|f| s(f.clone())).collect())), ("line", s(filln(Key::SealDone, &[&x.files.len().to_string()])))]),
        Some(Err(e)) => obj(vec![("said", said(lang, e))]),
        None => Out::Null,
    }));
    let (rec, failed) = record_rows(&d);
    m.push(("record", obj(vec![("empty", s(if failed.is_empty() { w(lang, Key::BoRecordNone) } else { failed })), ("rows", rows_out(&rec))])));
    let (fee, split) = fee_rows(r, &d, lang);
    let mine = pick(&d, &["fee", "mineFee"]);
    let mine_raw = if pick(&d, &["fee", "mineFee", "name"]).is_empty() { crate::house::gasusd::raw_when_folded(r.map_or(0, |r| r.row.chain_id), lang, &mine) } else { None };
    let mine_word = w(lang, Key::BoMineFee);
    let fee_out = Out::A(fee.iter().map(|(k, v)| match mine_raw.as_ref().filter(|_| *k == mine_word) {
        Some(raw) => Out::A(vec![s(k.clone()), s(v.clone()), s(raw.clone())]),
        None => Out::A(vec![s(k.clone()), s(v.clone())]),
    }).collect());
    m.push(("fee", obj(vec![("rows", fee_out), ("split", rows_out(&split))])));
    m.push(("confirm", match &o.card {
        Some(Ok(c)) => {
            let (rows, raw) = confirm_rows(r, c, lang);
            obj(vec![("raw", rows_out(&raw)), ("rows", rows_out(&rows)), ("send", s(w(lang, if co { Key::OrdersCompanyExportKey } else { Key::BoConfirmSend })))])
        }
        Some(Err(e)) => obj(vec![("said", said(lang, e))]),
        None => Out::Null,
    }));
    m.push(("refund", match &o.refund {
        Some(Ok(rf)) => {
            let (rows, raw) = refund_rows(&sh.desk.cand_names.2, r, o, &d, rf, lang);
            obj(vec![("raw", rows_out(&raw)), ("rows", rows_out(&rows)), ("send", s(w(lang, Key::BoPrepayApply)))])
        }
        Some(Err(e)) => obj(vec![("said", said(lang, e))]),
        None => Out::Null,
    }));
    m.push(("kits", match &o.kits {
        None => Out::Null,
        Some(Ok(ks)) => obj(vec![("list", Out::A(ks.iter().map(|(id, note, n)| obj(vec![("id", s(id.clone())), ("sub", s(format!("{note} · {n}")))])).collect())), ("none", s(w(lang, Key::BoKitsNone)))]),
        Some(Err(e)) => match crate::house::settings::zk_away(e) {
            Some(line) => obj(vec![("away", s(line))]),
            None => obj(vec![("said", said(lang, e))]),
        },
    }));
    let closed = r.is_some_and(|r| eravon_orders::table::done(&r.row));
    m.push(("settle", if sh.desk.bo_sheet == Some("settle") || (o.offer.is_some() && !closed) {
        match &o.offer {
            Some(Ok(of)) => obj(vec![("rows", rows_out(&offer_rows(of, lang))), ("company", Out::B(co))]),
            other => obj(vec![("said", said_opt(lang, other.as_ref().and_then(|x| x.as_ref().err())))]),
        }
    } else {
        Out::Null
    }));
    m.push(("handed", o.handed.as_ref().map_or(Out::Null, |h| obj(vec![("data", s(h.data.clone())), ("to", s(h.to.clone()))]))));
    m.push(("sweep", if sh.desk.bo_sheet == Some("sweep") {
        obj(vec![
            ("nothing", opt(sweep_nothing(o.sweepable.as_ref(), lang))),
            ("reading", s(if o.sweepable.is_none() { w(lang, Key::BoSweepReading) } else { String::new() })),
            ("reread", s(w(lang, Key::LeftRefresh))),
            ("rereads", Out::B(sweep_rereads(o.sweepable.as_ref()))),
            ("rows", Out::A(sweep_rows(r, o.sweepable.as_ref(), lang).into_iter().map(|(token, amount)| obj(vec![("amount", s(amount)), ("token", s(token))])).collect())),
            ("said", said_opt(lang, o.sweepable.as_ref().and_then(|x| x.as_ref().err()))),
            ("unread", opt(sweep_unread(o.sweepable.as_ref(), lang))),
        ])
    } else {
        Out::Null
    }));
    m.push(("said", said_opt(lang, b.said_here())));
    m.push(("canComplain", Out::B(r.is_some_and(|r| crate::house::complaint::buyer_may(r).is_ok()))));
    m.push(("complaint", o.complaint.as_ref().filter(|c| c.instance.eq_ignore_ascii_case(&o.instance)).map_or(Out::Null, |c| super::complaint::out(c, lang))));
    if let (Some(inner), Some(r)) = (o.inner, r) {
        m.push(("inner", inner_out(sh, o, r, inner, lang)));
    }
    obj(m)
}

fn inner_out(sh: &crate::shell::Shell, o: &Open, r: &BRow, inner: crate::house::orders::Inner, lang: Lang) -> Out {
    use crate::house::orders::Inner;
    let coin = |x: &str| if x.is_empty() { String::new() } else { crate::house::coin::amount(r.row.chain_id, lang, x, r.row.decimals, &r.row.token, crate::house::coin::Form::Full) };
    match inner {
        Inner::Judge(tab) => obj(vec![("bench", super::case::bench_out(lang, tab, o, r, &coin)), ("kind", s("judge")), ("tab", Out::N(u64::from(tab)))]),
        Inner::Docs(tab) => obj(vec![("docs", super::case::papers_out(lang, tab, o.papers.as_ref(), &goods(r, lang), &r.row.number, &coin)), ("kind", s("docs")), ("tab", Out::N(u64::from(tab)))]),
        Inner::History => obj(vec![("history", super::pay::history_out(lang, &r.seller, &o.history, sh.house_in_flight(crate::task::Kind::History), false)), ("kind", s("history"))]),
        Inner::Lapse => {
            let lapse = o.bench.as_ref().and_then(|b| b.as_ref().ok()).and_then(|b| {
                let q = b.quote.as_ref().ok()?;
                let (who, guild) = match &b.track {
                    crate::house::case::Track::Guild(g) => (eravon_orders::table::short(g), true),
                    crate::house::case::Track::Named(j) => (o.judge.as_ref().and_then(|c| c.as_ref().ok()).and_then(|c| c.name.clone()).unwrap_or_else(|| eravon_orders::table::short(j)), false),
                };
                Some(super::pay::lapse_out(lang, &who, guild, &q.clocks))
            });
            obj(vec![("kind", s("lapse")), ("lapse", lapse.unwrap_or(Out::Null))])
        }
    }
}

pub fn shown(sh: &crate::shell::Shell) -> Vec<(&'static str, Out)> {
    let lang = crate::lang::lang();
    if let Some((state, head, go)) = super::home::page_state(sh) {
        return vec![("state", s(state)), ("stateSay", obj(vec![("go", s(go)), ("head", s(head))]))];
    }
    let Some(b) = sh.desk.sh.buyer_orders.as_ref().filter(|b| b.fresh_for(&sh.desk.addr) && !sh.bo_waiting()) else { return vec![("state", s("loading"))] };
    let mut m: Vec<(&'static str, Out)> = vec![("state", s("ready")), ("doneTab", Out::B(b.done_tab))];
    match &b.rows {
        None => m.push(("list", obj(vec![("state", s("loading"))]))),
        Some(Err(e)) => m.push(("list", obj(vec![("box", super::face::err_box(lang, Key::BoListFailed, crate::house::sync::unsynced_next(e), e)), ("state", s("error"))]))),
        Some(Ok(rows)) => {
            let (going, done) = super::order::counts(rows);
            m.push(("going", Out::N(going as u64)));
            m.push(("done", Out::N(done as u64)));
            m.push(("list", obj(vec![("rows", Out::A(b.shown().into_iter().map(|r| list_row(r, lang)).collect())), ("state", s("ok"))])));
        }
    }
    m.push(("unscanned", match (&b.rows, &b.unscanned) {
        (Some(Ok(_)), Some(u)) => super::face::err_box(lang, Key::OrdersScanRefused, crate::house::sync::unsynced_next(u), u),
        _ => Out::Null,
    }));
    m.push(("search", obj(vec![("from", s(b.from.clone())), ("q", s(b.q.clone())), ("range", s(super::figure::range_said(lang, &b.from, &b.to))), ("said", said_opt(lang, b.search_said().as_ref())), ("to", s(b.to.clone()))])));
    m.push(("queued", opt(b.queued.and_then(|n| super::queue::waiting_line(lang, n)))));
    if let Some(o) = &b.open {
        m.push(("open", open_out(sh, b, o, lang)));
    } else {
        m.push(("said", said_opt(lang, b.said_here())));
    }
    m
}

#[cfg(test)]
pub(crate) mod tests {
    use eravon_orders::status::{Status, Word};

    pub(crate) fn row(word: Word, chain_id: u64) -> super::BRow {
        super::BRow {
            row: eravon_orders::table::Row {
                chain_id,
                instance: format!("0x{:040x}", 7),
                case_id: String::new(),
                record: "kept".into(),
                number: "7".into(),
                buyer: String::new(),
                party: String::new(),
                label: String::new(),
                product: String::new(),
                amount: "1".into(),
                token: String::new(),
                status: Ok(Status::of(word)),
                deadline: 0,
                placed: 1,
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
                series: None,
            },
            owner: String::new(),
            record: "kept".into(),
            access: eravon_after::act::Access::Key,
            pack: None,
            seller: String::new(),
            product: String::new(),
            lf_gap: None,
            budget: None,
            receipt: None,
        }
    }

    #[test]
    fn the_cancel_sheet_says_the_fee_once_and_only_the_shortfall_when_short() {
        use crate::house::i18n::Lang;
        let r = row(Word::AwaitPay, 1);
        let cost = |balance: &str, need: &str| eravon_cli::send::Cost { gas_limit: 21_000, max_fee: [0; 32], priority_fee: [0; 32], fee_source: "", balance: balance.into(), need: need.into(), l1_fee: [0; 32] };
        for lang in [Lang::Zh, Lang::En] {
            let mut o = super::Open::default();
            let (line, short) = super::cancel_line(&r, &o, lang);
            assert!(!short && line.contains("ETH"), "unread still tells the buyer cancelling needs ETH: {line}");
            assert!(!super::timeout_rows(&r, &o, "cancel", lang).0.iter().any(|(_, v)| v.contains("ETH")), "no balance row before the balance is read");
            o.gas = Some(Ok(cost("3000000000000000", "1000000000000000")));
            let (enough, short) = super::cancel_line(&r, &o, lang);
            assert_eq!((enough.as_str(), short), (line.as_str(), false));
            assert!(super::timeout_rows(&r, &o, "cancel", lang).0.iter().any(|(_, v)| v.contains("0.003") && v.contains("ETH")), "victim: a buyer who cannot see the ETH the cancel will spend from");
            assert!(!super::timeout_rows(&r, &o, "expire", lang).0.iter().any(|(_, v)| v.contains("0.003")), "only the cancel sheet reads the balance");
            o.gas = Some(Ok(cost("0", "2500000000000000")));
            let (gap, short) = super::cancel_line(&r, &o, lang);
            assert!(short && gap != line && gap.contains("0.0025"), "victim: a buyer sent to confirm a cancel the fee cannot cover: {gap}");
            o.gas = Some(Err(crate::house::seller::Said::bad("E_V_DOWN", "x")));
            assert_eq!(super::cancel_line(&r, &o, lang), (line.clone(), false), "an unread balance leaves the send-time check to judge");
        }
    }

    #[test]
    fn confirm_leads_the_main_keys_when_it_stands_with_refund() {
        let a = super::overview_acts(&row(Word::AwaitConfirm, 1), None, None);
        assert!(a.main.contains(&"confirm") && a.main.contains(&"dispute"), "{:?}", a.main);
        assert_eq!(a.lead, Some("confirm"), "victim: a buyer told to confirm the delivery sees refund pushed first");
        let one = super::overview_acts(&row(Word::Completed, 1), None, None);
        assert_eq!(one.lead, one.main.first().copied(), "one main key leads itself");
        let mut late = row(Word::ConfirmPassed, 1);
        late.row.status = Ok(eravon_orders::status::Status { word: Word::ConfirmPassed, reason: String::new(), ran_out: Some(eravon_standard::precheck::Clock::Confirm) });
        let a = super::overview_acts(&late, None, None);
        assert_eq!(a.main, vec!["confirm"], "victim: a buyer past the confirm window steered to settle at deadline before confirming receipt");
        assert!(a.all.contains(&"advance") && !a.all.contains(&"dispute"), "settle at deadline stays under the actions, a refund is gone: {:?}", a.all);
        let mut gone = row(Word::DeliveryOverdue, 1);
        gone.row.status = Ok(eravon_orders::status::Status { word: Word::DeliveryOverdue, reason: String::new(), ran_out: Some(eravon_standard::precheck::Clock::Delivery) });
        assert_eq!(super::overview_acts(&gone, None, None).main, vec!["advance"]);
    }

    #[test]
    fn take_back_is_shown_only_when_the_reading_finds_something_to_take() {
        let done = row(Word::Completed, 1);
        let owed = |a: &str| eravon_after::act::Owed { token: "0x00000000000000000000000000000000000000a1".into(), payout: "0x00000000000000000000000000000000000000b2".into(), amount: a.into(), balance: a.into() };
        let ok = |a: &str| crate::house::buyer_orders::Owing { token: "0x00000000000000000000000000000000000000a1".into(), name: "USDC".into(), got: Ok(owed(a)) };
        let bad = |name: &str| crate::house::buyer_orders::Owing { token: "0x00000000000000000000000000000000000000c3".into(), name: name.into(), got: Err(crate::house::seller::Said::bad("E_A1_ABI", "x")) };
        let empty = super::overview_acts(&done, None, Some(&Ok(Vec::new())));
        assert!(!empty.all.contains(&"sweep"), "victim: a buyer who confirmed delivery shown Take back as if money were still owed: {:?}", empty.all);
        let some = super::overview_acts(&done, None, Some(&Ok(vec![ok("5")])));
        assert!(some.all.contains(&"sweep"), "a coin left in the order: Take back is offered");
        let one_unread = super::overview_acts(&done, None, Some(&Ok(vec![bad("TKN")])));
        assert!(one_unread.all.contains(&"sweep"), "victim: a buyer whose one coin could not be read this time");
        let unread = super::overview_acts(&done, None, Some(&Err(crate::house::seller::Said::bad("E_X", "x"))));
        assert!(unread.all.contains(&"sweep"), "victim: a buyer with money truly left whose reading failed this time");
        let unasked = super::overview_acts(&done, None, None);
        assert!(unasked.all.contains(&"sweep"), "no reading yet leaves the list as the state says");
    }

    #[test]
    fn a_coin_that_could_not_be_read_is_named_and_the_coin_with_money_left_is_still_taken() {
        let done = row(Word::Completed, 1);
        let owed = eravon_after::act::Owed { token: "0x00000000000000000000000000000000000000a1".into(), payout: "0x00000000000000000000000000000000000000b2".into(), amount: "5".into(), balance: "5".into() };
        let mixed: Result<Vec<crate::house::buyer_orders::Owing>, crate::house::seller::Said> = Ok(vec![
            crate::house::buyer_orders::Owing { token: "0x00000000000000000000000000000000000000c3".into(), name: "TKN".into(), got: Err(crate::house::seller::Said::bad("E_A1_ABI", "x")) },
            crate::house::buyer_orders::Owing { token: owed.token.clone(), name: "USDC".into(), got: Ok(owed) },
        ]);
        assert!(super::overview_acts(&done, None, Some(&mixed)).all.contains(&"sweep"), "the entry stays");
        for lang in [crate::house::i18n::Lang::Zh, crate::house::i18n::Lang::En] {
            let rows = super::sweep_rows(Some(&done), Some(&mixed), lang);
            assert_eq!(rows.len(), 1, "victim: a buyer with money left in one coin who could take none of it because another coin did not answer: {rows:?}");
            assert_eq!(rows[0].0, "0x00000000000000000000000000000000000000a1", "the coin with money left has its row and its take back");
            let named = super::sweep_unread(Some(&mixed), lang).expect("the unread coin is said");
            assert!(named.contains("TKN") && !named.contains("USDC"), "the coin that could not be read is named, the other is not: {named}");
        }
        let all_read: Result<Vec<crate::house::buyer_orders::Owing>, crate::house::seller::Said> = Ok(Vec::new());
        assert_eq!(super::sweep_unread(Some(&all_read), crate::house::i18n::Lang::Zh), None);
        assert!(super::sweep_rereads(Some(&mixed)), "victim: a buyer whose one coin did not answer, left with no way to read it again");
        assert!(super::sweep_rereads(Some(&Err(crate::house::seller::Said::bad("E_X", "x")))));
        assert!(!super::sweep_rereads(Some(&all_read)) && !super::sweep_rereads(None));
        assert_eq!(super::sweep_nothing(Some(&mixed), crate::house::i18n::Lang::Zh), None);
        assert!(super::sweep_nothing(Some(&all_read), crate::house::i18n::Lang::Zh).is_some(), "victim: a buyer who opens Take back on an order already paid out and sees an empty sheet");
        assert_eq!(super::sweep_nothing(None, crate::house::i18n::Lang::Zh), None, "still reading is not nothing");
    }

    #[test]
    fn the_tokens_to_sweep_are_the_ones_listed_on_the_orders_chain() {
        let op_usdc = "0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85";
        let main_usdc = "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48";
        let on_op = super::sweep_tokens_on(1, Some(10), crate::house::i18n::Lang::Zh);
        let has = |v: &[(String, String)], a: &str| v.iter().any(|(x, _)| x.eq_ignore_ascii_case(a));
        assert!(has(&on_op, op_usdc) && !has(&on_op, main_usdc), "victim: a buyer with two chains sweeping an order on the second chain picks a coin of the first");
        let at_home = super::sweep_tokens_on(1, None, crate::house::i18n::Lang::Zh);
        assert!(has(&at_home, main_usdc) && !has(&at_home, op_usdc), "no order open: the home chain");
        assert_eq!(on_op[0].0, "", "own coin first");
    }
}

#[cfg(test)]
mod fee_by_seller_tests {
    use eravon_literals::json::Out;

    fn fee(judge: Out) -> Out {
        Out::O(vec![("fee", Out::O(vec![("amount", Out::S("100".into())), ("judgeFee", judge)]))])
    }

    #[test]
    fn the_buyers_judge_fee_row_says_the_seller_pays_it_before_and_after_the_case_opens() {
        use crate::house::i18n::Lang;
        let seller = |lang: Lang| crate::house::i18n::get(lang, crate::house::i18n::Key::FeeBySeller).0.replace("{0}", "").trim_start_matches(" · ").trim().to_string();
        for lang in [Lang::Zh, Lang::En] {
            let tail = seller(lang);
            let (rows, _) = super::fee_rows(None, &fee(Out::S("5".into())), lang);
            assert!(rows[1].1.starts_with('5') && rows[1].1.ends_with(&tail), "victim: a buyer who thinks the judge fee is still to pay: {:?}", rows[1]);
            let unread = Out::O(vec![("detail", Out::S("报价读不成".into())), ("name", Out::S("E_P3_QUOTE".into())), ("tone", Out::S("bad".into()))]);
            let (rows, _) = super::fee_rows(None, &fee(unread), lang);
            assert!(!rows[1].1.is_empty() && !rows[1].1.contains(&tail), "an unread quote is said as unread, not left empty: {:?}", rows[1]);
            let card = eravon_after::act::ConfirmCard { amount: "100".into(), earns: true, judge_fee: Some("5".into()), to_seller: Some("95".into()), to_fund: None };
            let (short, whole) = super::confirm_rows(None, &card, lang);
            assert!(short[1].1.ends_with(&tail) && whole[1].1.ends_with(&tail), "the confirm card says it too: {short:?} {whole:?}");
        }
    }
}
