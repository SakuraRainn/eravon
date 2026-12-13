use eravon_literals::json::Out;

use super::face::{obj, opt, pairs, s, said_opt};
use crate::house::export::Tab;
use crate::house::i18n::{get, Key, Lang};

fn w(lang: Lang, k: Key) -> String {
    get(lang, k).0
}

pub fn pick_cols(p: &eravon_export::pick::Pick, buyer_seat: bool, lang: crate::lang::Lang) -> (String, String, String) {
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    let r = &p.row;
    let no = r.number.clone();
    let product = if r.product.is_empty() { t(crate::house::i18n::Key::ExNoProduct) } else { r.product.clone() };
    let party = if !r.party.is_empty() { &r.party } else if buyer_seat { &r.label } else { &r.buyer };
    let at = if r.placed == 0 { t(crate::house::i18n::Key::OrdersStateUnread) } else { eravon_orders::when::when(r.placed) };
    (no, format!("{product} · {}", eravon_orders::table::short(party)), at)
}

pub fn pick_lines(p: &eravon_export::pick::Pick, buyer_seat: bool, lang: crate::lang::Lang) -> (String, String) {
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    let r = &p.row;
    let no = r.number.clone();
    let product = if r.product.is_empty() { t(crate::house::i18n::Key::ExNoProduct) } else { r.product.clone() };
    let party = if !r.party.is_empty() { &r.party } else if buyer_seat { &r.label } else { &r.buyer };
    let head = format!("{no} · {product} · {}", eravon_orders::table::short(party));
    let state = r.status.as_ref().map(|s| crate::house::i18n::order_word(lang, s.word)).unwrap_or_else(|e| super::order::unread_say(lang, e).0);
    (head, format!("{state} · {}", eravon_orders::when::day(r.placed)))
}

pub fn shares(split: Option<&[String; 4]>) -> [(crate::house::i18n::Key, Option<&str>); 4] {
    use crate::house::i18n::Key;
    let at = |i: usize| split.map(|m| m[i].as_str());
    [(Key::OrdersSplitBuyer, at(0)), (Key::OrdersSplitSeller, at(1)), (Key::OrdersSplitJudge, at(2)), (Key::OrdersSplitBond, at(3))]
}

pub fn item_said(lang: crate::lang::Lang, item: eravon_recheck::report::Name, row: Option<&(usize, String)>) -> String {
    let named = crate::house::i18n::get_named(lang, &format!("ex.item.{}", item.word())).0;
    match row {
        Some((i, kind)) => {
            let place = crate::house::i18n::fill_phrase(&named, &[&(i + 1).to_string()]);
            match crate::house::i18n::get_named(lang, &format!("ex.kind.{kind}")) {
                (k, true) => format!("{place} · {k}"),
                _ => place,
            }
        }
        None => named,
    }
}

pub fn search_hint(buyer_seat: bool, lang: Lang) -> String {
    w(lang, if buyer_seat { Key::BoSearchHint } else { Key::OrdersSearchHint })
}

pub fn statement_rows(o: &crate::house::export::Outcome, e: &crate::house::export::Export, lang: Lang) -> Vec<(String, String, bool)> {
    let mut v: Vec<(String, String, bool)> = Vec::new();
    if let Some(st) = &o.statement {
        let p = e.pick(&st.instance);
        let money = |a: &str| crate::house::coin::amount(p.map_or(eravon_literals::constants::default_network().chain_id, |p| p.row.chain_id), lang, a, p.and_then(|p| p.row.decimals), &st.token, crate::house::coin::Form::Full);
        let state = crate::house::transcript::terminal_word(lang, &st.state);
        let open = state == w(lang, Key::ExNoTerminal);
        v.push((w(lang, Key::ExTerminal), state, open));
        v.push((w(lang, Key::ExPrice), money(&st.price), false));
        if !st.judge_fee.is_empty() {
            v.push((w(lang, Key::CandsQPremium), money(&st.judge_fee), false));
        }
        if !st.deposit.is_empty() {
            v.push((w(lang, Key::OrdersKvBond), money(&st.deposit), false));
        }
        v.push((w(lang, Key::OrdersKvLf), money(&st.lf), false));
        v.push((w(lang, Key::ExLfFrom), w(lang, if st.lf_source == "Priced" { Key::ExLfFromPriced } else { Key::ExLfFromQuoted }), true));
        for (k, x) in shares(st.split.as_ref()) {
            match x {
                Some(x) => v.push((w(lang, k), money(x), false)),
                None => v.push((w(lang, k), w(lang, Key::OrdersSplitLater), true)),
            }
        }
        v.push((w(lang, Key::ExRows), crate::house::i18n::filln_in(lang, Key::BoTxs, &[&st.rows.len().to_string()]), false));
    }
    match &o.compliance {
        Some(Ok(_)) => v.push((w(lang, Key::ExCompliance), w(lang, Key::ExHas), false)),
        Some(Err(x)) => v.push((w(lang, Key::ExCompliance), crate::house::refusal::line(lang, &x.name, &x.detail), true)),
        None => {}
    }
    v
}

pub fn dossier_out(o: &crate::house::export::Outcome, lang: Lang) -> Out {
    use eravon_recheck::report::State;
    let open: Vec<&eravon_recheck::report::Item> = match &o.report {
        Some(Ok(items)) => items.iter().filter(|x| x.state != State::Pass).collect(),
        _ => Vec::new(),
    };
    let clean = matches!(&o.report, Some(Ok(_))) && open.is_empty();
    let counts = match &o.report {
        Some(Ok(items)) => {
            let n = |st: State| items.iter().filter(|x| x.state == st).count().to_string();
            crate::house::i18n::filln_in(lang, Key::ExCounts, &[&n(State::Pass), &n(State::Mismatch), &n(State::Unread)])
        }
        _ => String::new(),
    };
    let mut rows: Vec<(String, String, bool)> = Vec::new();
    if let Some(eravon_cli::deskops::export::Shape { rows: n, terminal: term, entry, compliance: cmp, posted, attachments, .. }) = &o.shape {
        rows.push((w(lang, Key::ExResTerms), w(lang, Key::ExHas), false));
        rows.push((w(lang, Key::ExRows), crate::house::i18n::filln_in(lang, Key::BoTxs, &[&n.to_string()]), false));
        match term {
            Some(x) => rows.push((w(lang, Key::ExTerminal), crate::house::transcript::terminal_word(lang, x), false)),
            None => rows.push((w(lang, Key::ExTerminal), w(lang, Key::ExNoTerminal), true)),
        }
        if !posted.0.is_empty() {
            rows.push((w(lang, Key::CaseBoardTx), posted.0.clone(), false));
        }
        rows.push((w(lang, Key::ExAttachments), crate::house::i18n::filln_in(lang, Key::ExFilesN, &[&attachments.to_string()]), false));
        rows.push((w(lang, Key::OrdersEntryRuling), w(lang, if *entry { Key::ExHas } else { Key::ExResEntryNone }), !*entry));
        rows.push((w(lang, Key::ExCompliance), w(lang, if *cmp { Key::ExHas } else { Key::ExResCompNone }), !*cmp));
    }
    let chain = match &o.report {
        Some(Ok(items)) => {
            let mismatch = items.iter().any(|x| x.state == State::Mismatch);
            let (p, tone) = if clean { (w(lang, Key::PlPass), "ok") } else if mismatch { (w(lang, Key::ExMismatch), "bad") } else { (w(lang, Key::ExUnread), "warn") };
            obj(vec![("say", s(p)), ("shade", s(tone))])
        }
        Some(Err(x)) => obj(vec![("say", s(w(lang, Key::ExUnread))), ("shade", s("warn")), ("why", s(crate::house::refusal::line(lang, &x.name, &x.detail)))]),
        None => Out::Null,
    };
    let items: Vec<Out> = open
        .iter()
        .map(|x| {
            let why = x.why.clone().unwrap_or_default();
            let read = crate::house::i18n::library(lang, &x.read);
            let detail = if why.is_empty() { read } else { format!("{read} · {}", crate::house::i18n::library(lang, &why)) };
            let (p, tone) = if x.state == State::Mismatch { (w(lang, Key::ExMismatch), "bad") } else { (w(lang, Key::ExUnread), "warn") };
            obj(vec![("detail", s(detail)), ("say", s(p)), ("shade", s(tone)), ("title", s(item_said(lang, x.item, x.row.as_ref())))])
        })
        .collect();
    obj(vec![
        ("chain", chain),
        ("chainWord", s(w(lang, Key::ExChain))),
        ("clean", Out::B(clean)),
        ("counts", s(counts)),
        ("items", Out::A(items)),
        ("rows", rows_out(&rows)),
        ("selfcheck", if o.selfcheck.is_some() { s(w(lang, Key::PlPass)) } else { Out::Null }),
        ("title", s(w(lang, if clean { Key::ExDoneDossier } else { Key::ExDoneDossierDiff }))),
    ])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub label: String,
    pub at: Result<String, String>,
    pub mime: &'static str,
}

pub fn pieces(o: &crate::house::export::Outcome, lang: Lang) -> Vec<Piece> {
    use crate::house::transcript::Ext;
    let mut v: Vec<Piece> = Vec::new();
    for (ext, got) in crate::house::export::pieces(o) {
        let label = w(lang, match ext {
            Ext::Pdf => Key::TrPiecePdf,
            Ext::Zip => Key::TrPieceZip,
            Ext::Csv => Key::TrPieceCsv,
        });
        match got {
            Some(Ok(p)) => v.push(Piece { label, at: Ok(p.clone()), mime: ext.mime() }),
            Some(Err(e)) => v.push(Piece { label, at: Err(crate::house::refusal::line(lang, &e.name, &e.detail)), mime: ext.mime() }),
            None => {}
        }
    }
    for f in &o.files {
        let dir = std::path::Path::new(f).is_dir();
        v.push(Piece { label: w(lang, Key::TrPieceOriginal), at: Ok(f.clone()), mime: if dir { "inode/directory" } else { "application/json" } });
    }
    v
}

pub fn hand(o: &crate::house::export::Outcome) -> Vec<(String, &'static str)> {
    crate::house::export::pieces(o).into_iter().filter_map(|(ext, got)| got.and_then(|r| r.as_ref().ok()).map(|p| (p.clone(), ext.mime()))).collect()
}

fn rows_out(rows: &[(String, String, bool)]) -> Out {
    Out::A(rows.iter().map(|(k, v, quiet)| obj(vec![("k", s(k.clone())), ("quiet", Out::B(*quiet)), ("v", s(v.clone()))])).collect())
}

pub fn shown(sh: &crate::shell::Shell) -> Vec<(&'static str, Out)> {
    let lang = crate::lang::lang();
    let buyer = sh.desk.sh.seat() == crate::house::shell::Seat::Buyer;
    let Some(e) = sh.desk.sh.export.as_ref().filter(|e| e.buyer == buyer) else { return vec![("state", s("loading"))] };
    let mut m: Vec<(&'static str, Out)> = vec![("state", s("ok")), ("search", s(search_hint(buyer, lang)))];
    m.push(("filter", obj(vec![("from", s(e.from.clone())), ("q", s(e.q.clone())), ("range", s(super::figure::range_said(lang, &e.from, &e.to))), ("to", s(e.to.clone()))])));
    let busy = sh.key_busy(crate::task::Kind::Export, crate::house::action::Action::ExRun);
    let reading = sh.page_in_flight(crate::task::Kind::Export) && !sh.page_acting(crate::task::Kind::Export);
    m.push(("busy", Out::B(busy)));
    m.push(("runnable", Out::B(!busy && !reading && e.sel.is_some())));
    m.push(("short", opt(super::home::chains_short(sh, &e.short))));
    match &e.picks {
        Some(Ok(p)) if p.is_empty() => m.push(("picks", obj(vec![("empty", s(w(lang, Key::ExNoOrders)))]))),
        Some(Err(x)) => m.push(("picks", obj(vec![("box", super::face::err_box(lang, Key::SyncNever, Key::HomeUnsyncedNext, x))]))),
        None => m.push(("picks", obj(vec![("loading", Out::B(true))]))),
        Some(Ok(picks)) => {
            let kept = e.shown.as_ref().and_then(|r| r.as_ref().ok()).cloned().unwrap_or_else(|| (0..picks.len()).collect());
            let rows: Vec<Out> = kept
                .iter()
                .filter_map(|i| picks.get(*i))
                .map(|p| {
                    let (no, name, at) = pick_cols(p, buyer, lang);
                    let why = (!p.ready()).then(|| format!("{} {}", w(lang, Key::ExMissing), p.missing.iter().map(|x| crate::house::i18n::library(lang, x)).collect::<Vec<_>>().join(&w(lang, Key::ListJoin))));
                    let on = e.sel.as_deref().is_some_and(|x| x.eq_ignore_ascii_case(&p.row.instance)) && e.sel_chain.is_none_or(|c| c == p.row.chain_id);
                    obj(vec![("at", s(at)), ("chainId", Out::N(p.row.chain_id)), ("instance", s(p.row.instance.clone())), ("missing", opt(why)), ("name", s(name)), ("no", s(no)), ("on", Out::B(on))])
                })
                .collect();
            m.push(("picks", obj(vec![("rows", Out::A(rows)), ("noMatch", s(w(lang, Key::ExNoMatch))), ("searchSaid", match &e.shown {
                Some(Err(x)) => s(crate::house::refusal::line(lang, &x.name, &x.detail)),
                _ => Out::Null,
            })])));
        }
    }
    let sel = e.sel.as_deref().and_then(|i| e.pick_on(e.sel_chain, i)).map(|p| pick_lines(p, buyer, lang));
    m.push(("sel", sel.map_or(Out::Null, |(head, sub)| obj(vec![("head", s(head)), ("sub", s(sub))]))));
    m.push((
        "done",
        match &e.done {
            None => Out::Null,
            Some(Err(x)) => obj(vec![("box", obj(vec![("head", s(crate::house::refusal::line(lang, &x.name, &x.detail))), ("next", s(w(lang, Key::SaidNext))), ("raw", s(super::said::raw_of(&x.name, &x.detail))), ("rawTitle", s(w(lang, Key::U3RawError)))]))]),
            Some(Ok(o)) => {
                let body = match o.tab {
                    Tab::Dossier => dossier_out(o, lang),
                    Tab::Statement => obj(vec![("rows", rows_out(&statement_rows(o, e, lang))), ("title", s(w(lang, Key::ExDoneStatement))), ("clean", Out::B(true))]),
                };
                let shown = pieces(o, lang);
                let name = |p: &str| std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                obj(vec![
                    ("body", body),
                    ("faults", Out::A(shown.iter().filter_map(|p| p.at.as_ref().err().map(|e| s(format!("{} \u{b7} {e}", p.label)))).collect())),
                    ("files", Out::A(o.files.iter().map(|f| s(f.clone())).collect())),
                    ("hand", Out::A(hand(o).into_iter().map(|(p, m)| obj(vec![("mime", s(m)), ("path", s(p))])).collect())),
                    ("pieces", Out::A(shown.iter().filter_map(|p| p.at.as_ref().ok().map(|a| obj(vec![("k", s(p.label.clone())), ("v", s(name(a)))]))).collect())),
                    ("tab", s(o.tab.name())),
                    ("wroteWord", s(w(lang, Key::ExWrote))),
                ])
            }
        },
    ));
    m.push(("said", said_opt(lang, e.said.as_ref())));
    m.push(("tab", s(e.tab.name())));
    m.push(("tabs", pairs(&[(Tab::Dossier.name().to_string(), w(lang, Key::ExTabDossier)), (Tab::Statement.name().to_string(), w(lang, Key::ExTabStatement))])));
    m.sort_by(|a, b| a.0.cmp(b.0));
    m
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_phone_hands_over_the_transcripts_with_their_own_types_and_names_a_failed_one() {
        use crate::house::export::{Outcome, Tab};
        let o = Outcome {
            tab: Tab::Dossier,
            files: vec!["/o/dossier-a-1".into()],
            report: None,
            selfcheck: None,
            shape: None,
            statement: None,
            compliance: None,
            pdf: Some(Ok("/o/dossier-a-1.pdf".into())),
            zip: Some(Ok("/o/dossier-a-1.zip".into())),
            csv: None,
        };
        assert_eq!(super::hand(&o), vec![("/o/dossier-a-1.pdf".to_string(), "application/pdf"), ("/o/dossier-a-1.zip".to_string(), "application/zip")], "victim: a buyer saving a PDF the phone files as raw bytes");
        let failed = Outcome { zip: Some(Err(crate::house::seller::Said::bad(crate::house::transcript::E_TRANSCRIPT, "盘满"))), ..o };
        assert_eq!(super::hand(&failed).len(), 1);
        let shown = super::pieces(&failed, crate::house::i18n::Lang::Zh);
        assert!(shown.iter().any(|p| p.at.is_err()), "the failed pack is shown, not dropped");
        assert_eq!(shown.last().map(|p| p.at.clone()), Some(Ok("/o/dossier-a-1".to_string())), "the original stays listed");
    }

    #[test]
    fn the_result_card_words_the_terminal_as_the_pdf_does() {
        use crate::house::export::{Outcome, Tab};
        use crate::house::i18n::Lang;
        for (raw, lang) in [("Released", Lang::Zh), ("Refunded", Lang::Zh), ("Ruled", Lang::Zh)] {
            let o = Outcome {
                tab: Tab::Dossier,
                files: vec![],
                report: None,
                selfcheck: None,
                shape: Some(eravon_cli::deskops::export::Shape { rows: 1, kinds: vec![], terminal: Some(raw.to_string()), entry: false, compliance: false, posted: (String::new(), String::new()), attachments: 0 }),
                statement: None,
                compliance: None,
                pdf: None,
                zip: None,
                csv: None,
            };
            let said = String::from_utf8(eravon_literals::json::write(&super::dossier_out(&o, lang))).unwrap();
            let word = crate::house::transcript::terminal_word(lang, raw);
            assert_ne!(word, raw, "the table words {raw}");
            assert!(said.contains(&word), "victim: a reader seeing the contract word {raw} beside a PDF that says {word}: {said}");
        }
    }

    #[test]
    fn the_statement_card_words_the_terminal_of_its_own_run_as_the_pdf_does() {
        use crate::house::export::{Export, Outcome, Tab};
        use crate::house::i18n::{get, Key, Lang};
        let instance = format!("0x{:040x}", 9);
        let picked = |word: eravon_orders::status::Word| {
            let row = eravon_orders::table::Row {
                chain_id: 1,
                instance: instance.clone(),
                case_id: String::new(),
                record: String::new(),
                number: String::new(),
                buyer: String::new(),
                party: String::new(),
                label: String::new(),
                product: String::new(),
                amount: String::new(),
                token: String::new(),
                status: Ok(eravon_orders::status::Status { word, reason: String::new() }),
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
                past: false,
                logic: String::new(),
                series: None,
            };
            Export { picks: Some(Ok(vec![eravon_export::pick::Pick { row, missing: Vec::new() }])), ..Export::default() }
        };
        let exports = [Export::default(), picked(eravon_orders::status::Word::AwaitDelivery), picked(eravon_orders::status::Word::Refunded)];
        for raw in ["Refunded", "Released", "Settled", "Ruled", "Resigned", "Lapsed", "expired", "open"] {
            let o = Outcome {
                tab: Tab::Statement,
                files: vec![],
                report: None,
                selfcheck: None,
                shape: None,
                statement: Some(eravon_statement::Statement {
                    case_id: String::new(),
                    instance: instance.clone(),
                    state: raw.into(),
                    cause: None,
                    token: String::new(),
                    price: "1".into(),
                    premium: String::new(),
                    deposit: String::new(),
                    lf: "0".into(),
                    lf_source: "Quoted",
                    judge_fee: String::new(),
                    split: None,
                    received: Vec::new(),
                    rows: Vec::new(),
                }),
                compliance: None,
                pdf: None,
                zip: None,
                csv: None,
            };
            for lang in [Lang::Zh, Lang::En] {
                let word = crate::house::transcript::terminal_word(lang, raw);
                if lang == Lang::Zh {
                    assert_ne!(word, raw, "the table words {raw}");
                }
                for e in &exports {
                    let rows = super::statement_rows(&o, e, lang);
                    let cell = rows.iter().find(|(k, _, _)| *k == get(lang, Key::ExTerminal).0).expect("the card has a terminal cell");
                    assert_eq!(cell.1, word, "victim: an accountant handed a statement PDF saying {word} beside a result card saying {}", cell.1);
                    assert_eq!(cell.2, raw == "open", "an unfinished case shows no terminal as the dossier card does");
                }
            }
        }
    }

    #[test]
    fn the_order_search_on_the_buyer_seat_names_the_seller() {
        for lang in [crate::house::i18n::Lang::Zh, crate::house::i18n::Lang::En] {
            let buyer = super::search_hint(true, lang);
            assert_eq!(buyer, crate::house::i18n::get(lang, crate::house::i18n::Key::BoSearchHint).0, "victim: a buyer told to search by buyer");
            assert_ne!(buyer, super::search_hint(false, lang));
        }
    }
}
