use std::path::Path;

use eravon_galeed as k1;
use eravon_recheck::report::{Item, Name, State};
use eravon_terms::form;

use super::flow::{self, Bit, Cell, Flow, Para, Row, Style};
use super::pdf::mm;
use super::{coin, kind_word, money, ratio, seat_said, sha_shown, short, terminal_word, utc, w, wf, Facts};
use crate::house::i18n::{Key, Lang};

fn s_of(v: &k1::Value, k: &str) -> String {
    v.get(k).and_then(k1::Value::as_str).unwrap_or_default().to_string()
}

fn n_of(v: &k1::Value, k: &str) -> u64 {
    v.get(k).and_then(form::as_int).unwrap_or_default()
}

fn same(a: &str, b: &str) -> bool {
    a.trim_start_matches("0x").eq_ignore_ascii_case(b.trim_start_matches("0x"))
}

pub struct Read {
    pub finger: String,
    pub idx: eravon_dossier::index::Index,
    pub v: k1::Value,
    pub listing: eravon_link::listing::Listing,
    pub receipt: eravon_link::receipt::Receipt,
    pub whole: Option<eravon_dossier::files::Whole>,
    pub entry: Option<(bool, String)>,
    pub goods: String,
    pub files: Vec<(String, String, Key)>,
}

pub fn read(dir: &Path) -> Result<Read, String> {
    let index = std::fs::read(dir.join(eravon_literals::literals::DOSSIER_INDEX_FILE)).map_err(|e| format!("{} 读不出:{e}", eravon_literals::literals::DOSSIER_INDEX_FILE))?;
    let finger = k1::hash::hex_encode(&k1::hash::sha256(&index));
    let idx = eravon_dossier::index::index(&index).map_err(|f| String::from_utf8_lossy(&k1::schema::answer_bytes(&f.to_value(true))).into_owned())?;
    let v = k1::canon::accept(&index).map_err(|e| format!("{e:?}"))?;
    let file_of = |key: &str| idx.files.iter().find(|(k, _)| *k == key).map(|(_, r)| r.clone());
    let bytes_of = |r: &eravon_dossier::index::FileRef| std::fs::read(dir.join(&r.name)).map_err(|e| format!("{} 读不出:{e}", r.name));
    let lr = file_of("listing").ok_or("总目里没有清单")?;
    let rr = file_of("receipt").ok_or("总目里没有回执")?;
    let listing = eravon_link::listing::listing(&bytes_of(&lr)?).map_err(|f| format!("{:?}", f.to_value(true)))?;
    let receipt = eravon_link::receipt::receipt(&bytes_of(&rr)?).map_err(|f| format!("{:?}", f.to_value(true)))?;
    let whole = eravon_dossier::files::files(dir, &idx).ok();
    let er = file_of("entry");
    let entry = match &er {
        Some(r) => {
            let e = k1::entry::accept(&bytes_of(r)?).map_err(|t| format!("{t:?}"))?;
            let kind = e.value.get(k1::entry::KEYS[1]).and_then(k1::Value::as_str).unwrap_or_default().to_string();
            let body = e.value.get(k1::entry::KEYS[5]);
            let judgment = kind == "judgment";
            let text = body.map(|b| s_of(b, if judgment { "verdict_md" } else { "statement_md" })).unwrap_or_default();
            Some((judgment, text))
        }
        None => None,
    };
    let block = &listing.terms.block;
    let goods_hash = block.get("goodsHash").and_then(form::as_str).unwrap_or_default().to_string();
    let delivery_hash = block.get("deliveryHash").and_then(form::as_str).unwrap_or_default().to_string();
    let mut goods = block.get("goods_md").and_then(form::as_str).unwrap_or_default().to_string();
    let mut files = vec![(eravon_literals::literals::DOSSIER_INDEX_FILE.to_string(), finger.clone(), Key::TrIndexFile), (lr.name.clone(), lr.sha256.clone(), Key::TrListingFile), (rr.name.clone(), rr.sha256.clone(), Key::TrReceiptFile)];
    if let Some(r) = &er {
        files.push((r.name.clone(), r.sha256.clone(), Key::OrdersEntryRuling));
    }
    for r in &idx.attachments {
        let what = if !goods_hash.is_empty() && same(&r.sha256, &goods_hash) {
            if goods.is_empty() {
                goods = String::from_utf8_lossy(&bytes_of(r)?).into_owned();
            }
            Key::PlSegGoods
        } else if !delivery_hash.is_empty() && same(&r.sha256, &delivery_hash) {
            Key::GoodsDeliveryNote
        } else {
            Key::ExAttachments
        };
        files.push((r.name.clone(), r.sha256.clone(), what));
    }
    Ok(Read { finger, idx, v, listing, receipt, whole, entry, goods, files })
}

fn row_state(items: &[Item], row: usize) -> Option<State> {
    let mine: Vec<&Item> = items.iter().filter(|x| x.row.as_ref().is_some_and(|(i, _)| *i == row)).collect();
    if mine.is_empty() {
        return None;
    }
    Some(if mine.iter().any(|x| x.state == State::Mismatch) {
        State::Mismatch
    } else if mine.iter().all(|x| x.state == State::Pass) {
        State::Pass
    } else {
        State::Unread
    })
}

fn state_cell(lang: Lang, st: State, pass: Key) -> Cell {
    match st {
        State::Pass => Cell::of(Para::checked(&w(lang, pass))),
        State::Mismatch => Cell::text(&w(lang, Key::ExMismatch)),
        State::Unread => Cell::text(&w(lang, Key::ExUnread)),
    }
}

fn span(lang: Lang, secs: u64, days: Key, hours: Key) -> String {
    if secs % 86_400 == 0 {
        wf(lang, days, &[&(secs / 86_400).to_string()])
    } else {
        let h = secs as f64 / 3600.0;
        let t = if secs % 3600 == 0 { (secs / 3600).to_string() } else { format!("{h:.1}") };
        wf(lang, hours, &[&t])
    }
}

fn rung(lang: Lang, bps: u64) -> String {
    match bps {
        10_000 => w(lang, Key::LapseFullRefund),
        0 => w(lang, Key::TrRungNone),
        b => {
            let pct = if b % 100 == 0 { (b / 100).to_string() } else { format!("{}.{:02}", b / 100, b % 100).trim_end_matches('0').to_string() };
            wf(lang, Key::TrRungPart, &[&pct])
        }
    }
}

fn add(a: &str, b: &str) -> String {
    match (eravon_terms::u256::U256::from_dec(a), eravon_terms::u256::U256::from_dec(b)) {
        (Some(x), Some(y)) => {
            let (s, over) = x.overflowing_add(&y);
            if over { String::new() } else { s.to_dec() }
        }
        _ => String::new(),
    }
}

pub fn render(dir: &Path, f: &Facts, zip_file: &str) -> Result<Vec<u8>, String> {
    let (doc, title) = compose(dir, f, zip_file)?;
    doc.finish(&title)
}

pub fn compose(dir: &Path, f: &Facts, zip_file: &str) -> Result<(super::pdf::Doc, String), String> {
    let r = read(dir)?;
    let lang = f.lang;
    let t = |k: Key| w(lang, k);
    let token = r.listing.token.to_ascii_lowercase();
    let c = coin(r.idx.chain_id, lang, &token);
    let amount = |raw: &str| format!("{} {}", money(raw, c.decimals, lang), c.name);
    let mut fl = Flow::new()?;
    let title = t(Key::ExTabDossier);
    let product = eravon_goods::terms::name_of(&r.goods);
    fl.masthead(&title, &[product.clone(), seat_said(lang, f.buyer, f.now)]);

    fl.section(1, &t(Key::TrSecCase), true);
    let mut rows = vec![
        (t(Key::OrdersKvCase), Cell::mono(&r.idx.case_id)),
        (t(Key::OrdersColNo), Cell::mono(&eravon_literals::constants::order_number(r.idx.chain_id, &r.idx.instance))),
        (t(Key::TrOrderAddr), Cell::mono(&r.idx.instance)),
        (t(Key::SetNetwork), Cell::text(&wf(lang, Key::TrNetworkIs, &[&crate::house::coin::chain_name_in(lang, r.idx.chain_id, None), &r.idx.chain_id.to_string()]))),
        (t(Key::ExTerminal), Cell::text(&terminal_word(lang, r.idx.terminal.as_deref().unwrap_or_default()))),
    ];
    match &f.report {
        Some(Ok(items)) => {
            let n = |s: State| items.iter().filter(|x| x.state == s).count().to_string();
            let counts = wf(lang, Key::ExCounts, &[&n(State::Pass), &n(State::Mismatch), &n(State::Unread)]);
            let head = if items.iter().any(|x| x.state == State::Mismatch) {
                Cell::text(&t(Key::ExMismatch))
            } else if items.iter().all(|x| x.state == State::Pass) {
                Cell::of(Para::checked(&t(Key::TrChainAll)))
            } else {
                Cell::text(&t(Key::ExUnread))
            };
            rows.push((t(Key::ExChain), head.note(&counts)));
        }
        Some(Err(e)) => rows.push((t(Key::ExChain), Cell::text(&t(Key::ExUnread)).note(&crate::house::refusal::line(lang, &e.name, &e.detail)))),
        None => {}
    }
    rows.push((t(Key::TrFingerprint), Cell::mono(&sha_shown(&r.finger)).note(&t(Key::TrFingerprintNote))));
    fl.kv(rows);

    fl.section(2, &t(Key::TrSecParties), false);
    let judge = r.idx.seat.judge.clone().unwrap_or_default();
    fl.kv(vec![
        (t(Key::IdSeatGrantee), Cell::mono(&r.receipt.buyer_key.to_ascii_lowercase()).note(&format!("{} {}", t(Key::PlPayout), r.receipt.buyer_payout.to_ascii_lowercase()))),
        (t(Key::IdSeatAuthor), Cell::mono(&r.listing.order.seller_key.to_ascii_lowercase()).note(&format!("{} {}", t(Key::SetPayout), r.listing.order.seller_payout.to_ascii_lowercase()))),
        (t(Key::PlCands), if judge.is_empty() { Cell::text("—") } else { Cell::mono(&judge) }.note(&wf(lang, Key::TrSeatNo, &[&r.idx.seat.seat.to_string()]))),
    ]);

    fl.section(3, &t(Key::TrSecTerms), false);
    let o = &r.listing.order;
    let mut rows = Vec::new();
    if !product.is_empty() {
        rows.push((t(Key::PlTitle), Cell::text(&product)));
    }
    rows.push((t(Key::ExPrice), Cell::text(&amount(&o.amount.to_dec()))));
    rows.push((t(Key::GoodsT1), Cell::text(&span(lang, o.delivery_window, Key::TrDeliverDays, Key::TrDeliverHours))));
    rows.push((t(Key::TrConfirm), Cell::text(&span(lang, o.confirm_window, Key::TrConfirmDays, Key::TrConfirmHours))));
    rows.push((t(Key::TrRungs), Cell::text(&o.ladder.iter().map(|x| rung(lang, x.buyer_bps)).collect::<Vec<_>>().join(" \u{b7} "))));
    rows.push((t(Key::TrTermsHash), Cell::mono(&r.listing.terms_hash.to_ascii_lowercase())));
    rows.push((t(Key::CaseBoardTx), Cell::mono(&r.idx.posted.tx)));
    fl.kv(rows);
    if !r.goods.trim().is_empty() {
        fl.sub(&t(Key::TrGoodsFrozen));
        fl.gap(mm(2.4));
        fl.prose(&r.goods, flow::BODY, flow::BODY_LH, mm(1.6));
    }

    fl.section(4, &t(Key::TrSecConsents), false);
    let mut sigs = false;
    let consent = |form: Option<eravon_terms::sig::Form>, sigs: &mut bool, signed_at: String| -> (Cell, Cell) {
        match form {
            Some(eravon_terms::sig::Form::Call) => (Cell::text(&t(Key::TrByCall)), Cell::text(&t(Key::TrCallSeen))),
            Some(_) => {
                *sigs = true;
                (Cell::of(Para::body(&format!("{} \u{b7} ", t(Key::TrSigned))).with(Bit::Check(flow::accent(), mm(2.6))).with(Bit::Text(t(Key::CandsAvailOk), Style::ok()))), Cell::text(&signed_at))
            }
            None => (Cell::text(&t(Key::TrSigned)), Cell::text(&signed_at)),
        }
    };
    let cand = r.whole.as_ref().map_or(r.receipt.candidate, |x| x.candidate);
    let (sf, se) = consent(r.whole.as_ref().map(|x| x.seller_consent), &mut sigs, wf(lang, Key::TrInListing, &[&(cand + 1).to_string()]));
    let (bf, be) = consent(r.whole.as_ref().map(|x| x.buyer_consent), &mut sigs, t(Key::TrInReceipt));
    let head = [(t(Key::TrParty), false), (t(Key::CandsWay), false), (t(Key::TrProof), false)];
    fl.table(&[flow::label_w(), mm(45.0), 0.0], Some(&head), &[Row::of(vec![Cell::label(&t(Key::IdSeatAuthor)), sf, se]), Row::of(vec![Cell::label(&t(Key::IdSeatGrantee)), bf, be])]);
    if sigs {
        fl.note(&t(Key::TrSigsOffline));
    }

    fl.section(5, &t(Key::ExRows), false);
    let txs = r.v.get("transactions").and_then(form::as_arr).unwrap_or_default();
    let items: &[Item] = match &f.report {
        Some(Ok(i)) => i,
        _ => &[],
    };
    let head = [(format!("{} \u{b7} UTC", t(Key::WlColTime)), false), (t(Key::BoEvent), false), (t(Key::SyncBlock), true), (t(Key::ExChain), true)];
    let rows: Vec<Row> = txs
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let check = row_state(items, i).map_or_else(Cell::empty, |s| state_cell(lang, s, Key::ExMatch)).right();
            Row::of(vec![Cell::text(&utc(n_of(x, "timestamp"))), Cell::text(&kind_word(lang, &s_of(x, "kind"))), Cell::figure(&n_of(x, "block").to_string()), check]).hashed(&s_of(x, "tx"))
        })
        .collect();
    fl.table(&[flow::label_w(), 0.0, mm(32.0), mm(28.0)], Some(&head), &rows);

    fl.section(6, &t(Key::TrSecRuling), false);
    match (&r.entry, &r.idx.seat.entry_id) {
        (Some((_, text)), Some(id)) => {
            let mut rows = vec![(t(Key::TrRulingId), Cell::mono(id))];
            if let Some(st) = items.iter().find(|x| x.item == Name::EntryJudge).map(|x| x.state) {
                let cell = match st {
                    State::Pass => Cell::of(Para::checked(&t(Key::CandsAvailOk)).with(Bit::Text(format!(" {}", t(Key::TrSigJudge)), Style::body()))),
                    other => state_cell(lang, other, Key::CandsAvailOk),
                };
                rows.push((t(Key::TrRulingSig), cell));
            }
            fl.kv(rows);
            if !text.trim().is_empty() {
                fl.sub(&t(Key::TrRulingText));
                fl.gap(mm(2.4));
                fl.prose(text, 9.6, 9.6 * 1.8, mm(2.0));
            }
        }
        _ => {
            fl.gap(mm(2.4));
            fl.para(&Para::faint(&t(Key::ExResEntryNone)), flow::left(), flow::width());
        }
    }

    fl.section(7, &t(Key::TrSecOutcome), false);
    fl.kv(vec![(t(Key::ExTerminal), Cell::text(&terminal_word(lang, r.idx.terminal.as_deref().unwrap_or_default())))]);
    if let Some(term) = r.v.get("terminal") {
        let (b, s, j, bond) = (s_of(term, "buyerPaid"), s_of(term, "sellerPaid"), s_of(term, "judgePaid"), s_of(term, "bondToBuyer"));
        let fig = |raw: &str| money(raw, c.decimals, lang);
        let mut buyer = Cell::label(&t(Key::OrdersSplitBuyer));
        if !bond.is_empty() && bond != "0" {
            buyer = buyer.note(&format!("{} {}", t(Key::OrdersSplitBond), fig(&bond)));
        }
        let total = add(&add(&b, &s), &j);
        let head = [(t(Key::TrParty), false), (String::new(), false), (format!("{} \u{b7} {}", t(Key::OrdersAmount), c.name), true)];
        fl.table(
            &[flow::label_w(), 0.0, mm(40.0)],
            Some(&head),
            &[
                Row::of(vec![buyer, Cell::empty(), Cell::figure(&fig(&b))]),
                Row::of(vec![Cell::label(&t(Key::OrdersSplitSeller)), Cell::empty(), Cell::figure(&fig(&s))]),
                Row::of(vec![Cell::label(&t(Key::OrdersSplitJudge)), Cell::empty(), Cell::figure(&fig(&j))]),
                Row::total(vec![Cell::text(&t(Key::TrTotal)).strong(), Cell::empty(), Cell::figure(&fig(&total)).strong()]),
            ],
        );
    }

    fl.section(8, &t(Key::ExCompliance), false);
    match r.v.get("compliance") {
        Some(cmp) => {
            let mut rows = Vec::new();
            for (k, key) in [("buyer_md", Key::TrBuyerId), ("seller_md", Key::TrSellerId)] {
                let s = s_of(cmp, k);
                if !s.is_empty() {
                    rows.push((t(key), Cell::text(&s)));
                }
            }
            let serial = s_of(cmp, "serial");
            if !serial.is_empty() {
                rows.push((t(Key::TrSerial), Cell::text(&serial)));
            }
            if !rows.is_empty() {
                fl.kv(rows);
            }
            let conv = cmp.get("conversions").and_then(form::as_arr).unwrap_or_default();
            if !conv.is_empty() {
                fl.sub(&t(Key::TrSecFiat));
                let head = [(format!("{} \u{b7} UTC", t(Key::TrMoment)), false), (t(Key::TrSource), false), (t(Key::TrRate), true)];
                let rows: Vec<Row> = conv
                    .iter()
                    .map(|x| {
                        let rate = s_of(x, "rate");
                        let shown = rate.split_once('/').and_then(|(a, b)| ratio(a, b, 8)).unwrap_or(rate);
                        Row::of(vec![Cell::text(&utc(n_of(x, "at"))), Cell::mono(&s_of(x, "source")), Cell::figure(&shown)]).hashed(&s_of(x, "tx"))
                    })
                    .collect();
                fl.table(&[flow::label_w(), 0.0, mm(30.0)], Some(&head), &rows);
            }
            fl.note(&t(Key::TrFiatNoteDossier));
        }
        None => {
            fl.gap(mm(2.4));
            fl.para(&Para::faint(&t(Key::ExResCompNone)), flow::left(), flow::width());
        }
    }

    fl.section(9, &t(Key::TrSecFiles), false);
    fl.note(&wf(lang, Key::TrPackNote, &[zip_file]));
    let head = [(t(Key::OrdersFileSheet), false), (t(Key::DataContent), false), ("sha256".to_string(), false)];
    let rows: Vec<Row> = r
        .files
        .iter()
        .map(|(name, sha, what)| {
            Row::of(vec![Cell::of(Para { bits: vec![Bit::Text(name.clone(), Style { size: 7.6, ..Style::mono() })], lh: flow::BODY_LH }), Cell::text(&t(*what)), Cell::of(Para { bits: vec![Bit::Text(sha_shown(sha), Style::hash())], lh: flow::BODY_LH })])
        })
        .collect();
    fl.table(&[flow::label_w(), mm(30.0), 0.0], Some(&head), &rows);

    fl.section(10, &t(Key::TrSecVerify), false);
    fl.list(&[t(Key::TrVerifyStep)]);
    fl.note(&t(Key::TrNoSecrets));

    let running = format!("{title} \u{b7} {}", short(&r.idx.case_id));
    let foot = wf(lang, Key::TrFootDossier, &[&sha_shown(&r.finger)]);
    Ok((fl.close(&running, &foot), title))
}
