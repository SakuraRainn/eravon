use eravon_literals::json::Out;
use eravon_wallet::balance::Balances;
use eravon_wallet::tx::Tx;

use super::face::{obj, opt, pairs, s, said_opt};
use crate::house::coin::Form;
use crate::house::i18n::{filln, get, Key, Lang};
use crate::house::wallet::Wallet;

fn w(lang: Lang, k: Key) -> String {
    get(lang, k).0
}

pub fn status_word(lang: Lang, status: &str) -> String {
    w(
        lang,
        match status {
            "1" => Key::WlMined,
            "0" => Key::WlReverted,
            eravon_cli::deskops::receipts::LOST => Key::LostHead,
            _ => Key::OrdersWordAwaitConfirm,
        },
    )
}

pub fn status_shade(status: &str) -> super::Shade {
    match status {
        "1" => super::Shade::Ok,
        "0" | eravon_cli::deskops::receipts::LOST => super::Shade::Warn,
        _ => super::Shade::Grey,
    }
}

pub fn tx_amount(wl: &Wallet, x: &Tx, lang: Lang) -> String {
    if x.amount.is_empty() {
        "—".to_string()
    } else if x.token.is_empty() {
        crate::house::coin::native(x.chain, lang, &x.amount, Form::Full)
    } else {
        crate::house::coin::amount(x.chain, lang, &x.amount, wl.decimals_of(x.chain, &x.token), &x.token, Form::Full)
    }
}

pub fn gasless(x: &Tx) -> bool {
    x.kind == eravon_wallet::tx::Kind::Gasless.word()
}

pub fn service_fee(wl: &Wallet, x: &Tx, lang: Lang) -> String {
    if x.service_fee.is_empty() || x.token.is_empty() {
        "—".to_string()
    } else {
        crate::house::coin::amount(x.chain, lang, &x.service_fee, wl.decimals_of(x.chain, &x.token), &x.token, Form::Full)
    }
}

pub fn tx_pairs(wl: &Wallet, x: &Tx, lang: Lang) -> (Vec<(String, String)>, Vec<(String, String)>) {
    let amount = (w(lang, Key::OrdersAmount), tx_amount(wl, x, lang));
    let state = (w(lang, Key::SetZkState), status_word(lang, &x.status));
    let hash = (w(lang, Key::WlHash), x.hash.clone());
    if gasless(x) {
        let got = (w(lang, Key::WlGet), if x.bought.is_empty() { "—".to_string() } else { crate::house::coin::native_shown(x.chain, lang, &x.bought) });
        (vec![amount, got, (w(lang, Key::GlServiceFee), service_fee(wl, x, lang)), state, (w(lang, Key::FlowRoute), w(lang, Key::GlVia))], vec![hash])
    } else {
        (vec![amount, (w(lang, Key::WlFee), tx_fee(x, lang)), state], vec![hash, (w(lang, Key::WlFrom), x.from.clone())])
    }
}

pub fn tx_amount_cell(wl: &Wallet, x: &Tx, lang: Lang) -> eravon_ui::layer::Amount {
    if x.amount.is_empty() {
        eravon_ui::layer::Amount::new("—", "—")
    } else if x.token.is_empty() {
        crate::house::coin::native_tip(x.chain, lang, &x.amount)
    } else {
        crate::house::coin::amount_tip(x.chain, lang, &x.amount, wl.decimals_of(x.chain, &x.token), &x.token)
    }
}

pub fn tx_fee(x: &Tx, lang: Lang) -> String {
    if x.lost() {
        "—".to_string()
    } else if x.fee.is_empty() {
        w(lang, Key::OrdersWordAwaitConfirm)
    } else if crate::house::wallet::fee_partial(x) {
        crate::fill!(Key::WlFeePartial; crate::house::gasusd::fee(x.chain, lang, &x.fee).shown)
    } else {
        crate::house::gasusd::fee(x.chain, lang, &x.fee).shown
    }
}

fn tx_row(sh: &crate::shell::Shell, wl: &Wallet, x: &Tx, lang: Lang) -> Out {
    let sub = if wl.purses.len() > 1 { format!("{} · {}", chain_said(sh, x.chain), super::figure::short_at(x.at)) } else { super::figure::short_at(x.at) };
    let sub = if x.status == "1" { sub } else { format!("{sub} · {}", status_word(lang, &x.status)) };
    obj(vec![("amount", s(tx_amount(wl, x, lang))), ("hash", s(x.hash.clone())), ("sub", s(sub)), ("title", s(tx_title(x, lang)))])
}

pub fn txs_sheet_out(sh: &crate::shell::Shell, lang: Lang) -> Out {
    let (Some(f), Some(wl)) = (sh.desk.wl_txs.as_ref(), sh.desk.sh.wallet.as_ref()) else { return Out::Null };
    let all: &[Tx] = match &wl.txs {
        Some(Ok(v)) => v,
        _ => &[],
    };
    let (rows, said) = match crate::house::wallet::txs_found(lang, all, f) {
        Ok(v) => (v.into_iter().map(|x| tx_row(sh, wl, x, lang)).collect(), Out::Null),
        Err(e) => (Vec::new(), super::face::said(lang, &e)),
    };
    obj(vec![
        ("from", s(f.from.clone())),
        ("hint", s(w(lang, Key::WlTxHint))),
        ("q", s(f.q.clone())),
        ("range", s(super::figure::range_said(lang, &f.from, &f.to))),
        ("rows", Out::A(rows)),
        ("said", said),
        ("title", s(w(lang, Key::WlTxMore))),
        ("to", s(f.to.clone())),
    ])
}

pub fn tx_title(x: &Tx, lang: Lang) -> String {
    let kind = crate::house::wallet::kind_words(lang, &x.kind);
    if x.order.is_empty() { kind } else { format!("{kind} · {}", eravon_literals::constants::order_number(x.chain, &x.order)) }
}

pub fn former_held(chain: u64, b: &Balances, lang: Lang) -> (String, String) {
    let unread = |name: String, f: &eravon_wallet::fault::Fault| format!("{name} {}", crate::house::refusal::line(lang, &f.token, &f.detail));
    let mut held: Vec<(String, String)> = b
        .coins
        .iter()
        .filter_map(|c| match &c.have {
            Ok(x) if x == "0" => None,
            Ok(x) => Some(crate::house::coin::pair(chain, lang, x, c.decimals, &c.token)),
            Err(f) => {
                let line = unread(crate::house::coin::name(chain, lang, &c.token), f);
                Some((line.clone(), line))
            }
        })
        .collect();
    match &b.native {
        Ok(x) if x == "0" => {}
        Ok(x) => {
            let a = crate::house::coin::native_tip(chain, lang, x);
            held.push((a.shown, a.whole));
        }
        Err(f) => {
            let line = unread(crate::house::coin::native_name(chain, lang), f);
            held.push((line.clone(), line));
        }
    }
    let join = w(lang, Key::ListJoin);
    (held.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>().join(&join), held.iter().map(|(_, w)| w.as_str()).collect::<Vec<_>>().join(&join))
}

pub fn all_refused(lang: Lang, e: &crate::house::seller::Said) -> (String, String) {
    (crate::house::refusal::line(lang, &e.name, &e.detail), crate::house::refusal::next(lang, &e.name).unwrap_or_default())
}

pub fn sheet_kept(have: Option<&str>, all: Option<&str>) -> Option<String> {
    let a = eravon_terms::u256::U256::from_dec(have?)?;
    let b = eravon_terms::u256::U256::from_dec(all?)?;
    Some(a.overflowing_sub(&b).0.to_dec())
}

fn chain_said(sh: &crate::shell::Shell, chain: u64) -> String {
    crate::house::coin::chain_name(chain, sh.settings.chain(chain).and_then(|c| c.name.as_deref()))
}

pub fn shown(sh: &crate::shell::Shell) -> Vec<(&'static str, Out)> {
    let lang = crate::lang::lang();
    let me = sh.desk.addr.clone();
    let Some(wl) = sh.desk.sh.wallet.as_ref().filter(|x| x.me.eq_ignore_ascii_case(&me)) else { return vec![("state", s("loading"))] };
    let syncing = sh.house_in_flight(crate::task::Kind::Sync);
    let busy = |step| sh.key_busy(crate::task::Kind::Wallet, step);
    let open: Vec<u64> = sh.chains_open(&wl.chains());
    let can = sh.write_said_each(&sh.chains_to_write(&wl.chains()));
    let mut m: Vec<(&'static str, Out)> = vec![("state", s("ok")), ("write", opt(can))];
    let key_name = sh.identities.as_ref().and_then(|r| r.now().map(|(x, _)| x.label.clone())).filter(|l| !l.trim().is_empty()).unwrap_or_else(|| eravon_orders::table::short(&wl.me));
    let sums = wl.sums();
    let facts: Vec<(String, String)> = sums.top.iter().filter_map(|c| sums.chains.iter().find(|x| x.0 == *c).and_then(|x| x.1.as_ref()).map(|u| (chain_said(sh, *c), crate::house::coin::usd(u)))).collect();
    m.push((
        "balance",
        obj(vec![
            ("facts", pairs(&facts)),
            ("perChain", Out::A(sums.chains.iter().filter_map(|(c, u, ..)| u.as_ref().map(|u| obj(vec![("chainId", Out::N(*c)), ("name", s(chain_said(sh, *c))), ("usd", s(crate::house::coin::usd(u)))]))).collect())),
            ("sub", s(format!("{} · {key_name}", w(lang, Key::WlCurrent)))),
            ("title", s(w(lang, Key::PlStepBalance))),
            ("total", s(crate::house::coin::usd(&sums.total))),
            ("totalWord", s(w(lang, Key::WlTokensTotal))),
            ("unpriced", if sums.unpriced > 0 { s(filln(Key::WlUnpricedN, &[&sums.unpriced.to_string()])) } else { Out::Null }),
        ]),
    ));
    if wl.purses.is_empty() {
        m.push(("purses", super::face::section(lang, &wl.balances.as_ref().map(|r| r.as_ref().map(|_| ()).map_err(Clone::clone)), syncing)));
    }
    let idle = !busy(crate::house::action::Action::WlSend);
    let factory = eravon_vault::tokens::factory();
    let chains: Vec<Out> = sums
        .chains
        .iter()
        .filter_map(|(c, ..)| wl.purse(*c))
        .map(|p| {
            let name = chain_said(sh, p.chain);
            match &p.balances {
                Ok(b) => {
                    let coins: Vec<Out> = b
                        .coins
                        .iter()
                        .filter(|c| c.have.as_ref().is_ok_and(|x| x != "0"))
                        .map(|c| {
                            let worth = match c.worth.as_ref().and_then(|x| x.cents()) {
                                Some(cents) => obj(vec![("text", s(crate::house::coin::usd(cents)))]),
                                None => obj(vec![("text", s(w(lang, Key::WlUnpriced))), ("unpriced", Out::B(true))]),
                            };
                            let builtin = factory.iter().any(|f| f.chain == p.chain && f.address.eq_ignore_ascii_case(&c.token));
                            obj(vec![("builtin", Out::B(builtin)), ("have", s(crate::house::coin::figure(lang, c.have.as_deref().unwrap_or("0"), c.decimals, Form::Full))), ("name", s(crate::house::coin::name(p.chain, lang, &c.token))), ("token", s(c.token.clone())), ("worth", worth)])
                        })
                        .collect();
                    let failed: Vec<String> = b.coins.iter().filter(|c| c.have.is_err()).map(|c| if c.symbol.is_empty() { eravon_orders::table::short(&c.token) } else { c.symbol.clone() }).collect();
                    let native = match &b.native {
                        Ok(wei) => obj(vec![("have", s(crate::house::coin::figure(lang, wei, Some(u64::from(eravon_literals::constants::NATIVE_DECIMALS)), Form::Full))), ("sendable", Out::B(idle && open.contains(&p.chain) && wei != "0"))]),
                        Err(e) => obj(vec![("unread", s(crate::house::refusal::line(lang, &e.token, &e.detail)))]),
                    };
                    obj(vec![
                        ("chainId", Out::N(p.chain)),
                        ("coins", Out::A(coins)),
                        ("name", s(name)),
                        ("native", native),
                        ("nativeName", s(crate::house::coin::native_name(p.chain, lang))),
                        ("sendable", Out::B(idle && open.contains(&p.chain))),
                        ("unread", if failed.is_empty() { Out::Null } else { s(format!("{} {}", w(lang, Key::WlUnread), failed.join(&w(lang, Key::ListJoin)))) }),
                    ])
                }
                Err(e) => obj(vec![("chainId", Out::N(p.chain)), ("name", s(name)), ("section", super::face::section(lang, &Some(Err::<(), _>(e.clone())), syncing))]),
            }
        })
        .collect();
    m.push(("chains", Out::A(chains)));
    let many = wl.purses.len() > 1;
    let formers: Vec<Out> = wl
        .purses
        .iter()
        .flat_map(|p| p.formers.iter().map(move |b| (p.chain, b)))
        .map(|(chain, b)| {
            let (held, whole) = former_held(chain, b, lang);
            let head = if many { format!("{} · {}", eravon_orders::table::short(&b.address), chain_said(sh, chain)) } else { eravon_orders::table::short(&b.address) };
            obj(vec![("address", s(b.address.clone())), ("chainId", Out::N(chain)), ("head", s(head)), ("held", s(held)), ("sendable", Out::B(idle && !b.fee_unread && open.contains(&chain))), ("whole", s(whole))])
        })
        .collect();
    m.push(("formers", Out::A(formers)));
    m.push(("formerBusy", Out::B(busy(crate::house::action::Action::WlFormerMove))));
    let txs = match &wl.txs {
        Some(Ok(v)) => Out::A(crate::house::wallet::txs_top(v).iter().map(|x| tx_row(sh, wl, x, lang)).collect()),
        _ => Out::Null,
    };
    m.push(("txs", txs));
    m.push(("txsMore", Out::B(matches!(&wl.txs, Some(Ok(v)) if crate::house::wallet::txs_more(v)))));
    m.push(("txsSheet", txs_sheet_out(sh, lang)));
    m.push(("txsSection", super::face::section(lang, &wl.txs.as_ref().map(|r| r.as_ref().map(|_| ()).map_err(Clone::clone)), syncing)));
    if let Some(x) = wl.open_tx.as_ref().and_then(|h| wl.tx(h)) {
        m.push((
            "openTx",
            obj(vec![
                ("at", s(eravon_orders::when::minute(x.at))),
                ("chain", s(chain_said(sh, x.chain))),
                ("hash", s(x.hash.clone())),
                ("mono", pairs(&tx_pairs(wl, x, lang).1)),
                ("rows", pairs(&tx_pairs(wl, x, lang).0)),
                ("detail", pairs(&crate::house::gasusd::raw_when_folded(x.chain, lang, &x.fee).filter(|_| !gasless(x)).map(|raw| (w(lang, Key::WlFee), raw)).into_iter().collect::<Vec<_>>())),
                ("shade", s(status_shade(&x.status).word())),
                ("title", s(tx_title(x, lang))),
            ]),
        ));
    }
    if wl.sheet {
        let (on, token) = sh.desk.wl_form.on.clone().unwrap_or_else(|| (wl.chains().first().copied().unwrap_or_default(), None));
        let decimals = match &token {
            None => Some(u64::from(eravon_literals::constants::NATIVE_DECIMALS)),
            Some(t) => wl.decimals_of(on, t),
        };
        let have = match (wl.purse(on).map(|p| &p.balances), &token) {
            (Some(Ok(b)), None) => b.native.as_ref().ok().cloned(),
            (Some(Ok(b)), Some(t)) => b.coin(t).and_then(|c| c.have.as_ref().ok().cloned()),
            _ => None,
        };
        let coin = match &token {
            None => crate::house::coin::native_name(on, lang),
            Some(t) => crate::house::coin::name(on, lang, t),
        };
        let fmt = |raw: &str| match &token {
            None => crate::house::coin::native(on, lang, raw, Form::Full),
            Some(t) => crate::house::coin::amount(on, lang, raw, decimals, t, Form::Full),
        };
        let all = wl.all.as_ref().filter(|(c, t, _)| *c == on && *t == token).map(|(_, _, got)| got.clone());
        let mut rows: Vec<Out> = Vec::new();
        if let Some(h) = &have {
            rows.push(Out::A(vec![s(w(lang, Key::WlHave)), s(fmt(h))]));
        }
        if token.is_none() {
            if let Some(k) = sheet_kept(have.as_deref(), all.as_ref().and_then(|r| r.as_ref().ok()).map(String::as_str)) {
                let mut row = vec![s(w(lang, Key::WlFeeKept)), s(crate::house::gasusd::fee(on, lang, &k).shown)];
                row.extend(crate::house::gasusd::raw_when_folded(on, lang, &k).map(s));
                rows.push(Out::A(row));
            }
        }
        let all_out = match &all {
            Some(Ok(raw)) => obj(vec![("fill", Out::B(sh.desk.wl_all_fill)), ("text", s(decimals.and_then(|d| u8::try_from(d).ok()).map(|d| eravon_literals::units::units_text(raw, d, false)).unwrap_or_default()))]),
            Some(Err(e)) => {
                let (said, next) = all_refused(lang, e);
                obj(vec![("next", s(next)), ("said", s(said))])
            }
            None => Out::Null,
        };
        let book = sh.desk.sh.addrbook.clone().unwrap_or_default();
        let pick = |address: &str, label: String| obj(vec![("address", s(address.to_string())), ("label", s(label))]);
        let picks = obj(vec![
            ("book", Out::A(book.list().iter().map(|e| pick(&e.address, e.label.clone())).collect())),
            ("bookWord", s(w(lang, Key::NavAddrbook))),
            ("seats", Out::A(book.others().iter().map(|h| pick(&h.address, seat_label(lang, &h.label, h.role))).collect())),
            ("seatsWord", s(w(lang, Key::WlSegSeats))),
        ]);
        m.push((
            "sheet",
            obj(vec![
                ("all", all_out),
                ("allBusy", Out::B(busy(crate::house::action::Action::WlAll))),
                ("busy", Out::B(busy(crate::house::action::Action::WlSend))),
                ("chainId", Out::N(on)),
                ("coin", s(coin.clone())),
                ("empty", Out::B(have.as_deref().is_none_or(|h| h == "0"))),
                ("picks", picks),
                ("rows", Out::A(rows)),
                ("sub", s(chain_said(sh, on))),
                ("title", s(filln(Key::WlSendCoin, &[&coin]))),
                ("token", s(token.clone().unwrap_or_default())),
            ]),
        ));
    }
    m.push(("swapKey", obj(vec![("lit", Out::B(crate::house::swap::first_chain(sh).is_some())), ("word", s(w(lang, Key::WlSwap)))])));
    m.push(("swap", crate::house::shown::swap::view(sh, lang).map_or(Out::Null, |v| v.out(lang))));
    m.push(("flows", crate::house::swap::flows_out(sh, lang)));
    m.push(("crossKey", crate::house::cross::key_out(sh, lang)));
    m.push(("more", crate::house::cross::more_out(sh, lang)));
    m.push(("cross", crate::house::cross::shown_out(sh, lang)));
    m.push(("litFlow", sh.desk.lit_flow.clone().map_or(Out::Null, Out::S)));
    m.push(("receive", obj(vec![("address", s(wl.me.clone())), ("code", s(format!("ethereum:{}", wl.me)))])));
    m.push(("said", said_opt(lang, wl.said.as_ref())));
    m.push(("fillSaid", said_opt(lang, wl.fill_said.as_ref())));
    m.sort_by(|a, b| a.0.cmp(b.0));
    m
}

pub fn seat_label(lang: Lang, label: &str, role: eravon_vault::roles::Role) -> String {
    let seat = w(lang, if role == eravon_vault::roles::Role::Author { Key::WizSeatSeller } else { Key::WizSeatBuyer });
    [label.trim(), seat.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}

#[cfg(test)]
mod seat_label_tests {
    #[test]
    fn an_unnamed_seat_reads_without_a_leading_dot() {
        use crate::house::i18n::Lang;
        let r = eravon_vault::roles::Role::Author;
        let bare = super::seat_label(Lang::Zh, "", r);
        assert!(!bare.starts_with(' ') && !bare.starts_with('\u{b7}') && !bare.contains(" \u{b7} ") , "victim: a person who never named an identity sees a dangling separator: {bare:?}");
        let named = super::seat_label(Lang::Zh, "Ada", r);
        assert!(named.starts_with("Ada \u{b7} "), "{named}");
    }
}

#[cfg(test)]
mod all_refused_tests {
    use crate::house::i18n::Lang;
    use eravon_terms::u256::U256;

    #[test]
    fn nothing_left_to_send_names_the_refusal_and_says_both_sentences_of_the_table() {
        let eth = eravon_wallet::send::all_left(U256::ZERO, false).map_err(crate::house::wallet::bad).unwrap_err();
        assert_eq!(eth.name, eravon_wallet::send::E_P7_NO_ETH);
        assert_eq!(super::all_refused(Lang::Zh, &eth), ("扣除手续费后没有可转出的 ETH".to_string(), "请先向该地址转入 ETH".to_string()), "victim: a holder with too little ETH presses All and the sheet says nothing about why");
        let token = eravon_wallet::send::all_left(U256::ZERO, true).map_err(crate::house::wallet::bad).unwrap_err();
        assert_eq!(token.name, eravon_wallet::send::E_P7_NO_TOKEN);
        assert_ne!(token.name, "E_P7_AMOUNT", "a zero balance is not a typed zero");
        let (said, next) = super::all_refused(Lang::En, &token);
        assert!(!said.is_empty() && !next.is_empty() && said != token.detail, "{said} / {next}");
        assert_eq!(eravon_wallet::send::all_left(U256::from_u64(5), true).ok(), Some(U256::from_u64(5)));
    }
}
