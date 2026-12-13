use eravon_galeed as k1;
use eravon_terms::form;

use super::flow::{self, Cell, Flow, Para, Row};
use super::pdf::mm;
use super::{coin, kind_word, money, plain, ratio, seat_said, sha_shown, short, terminal_word, times, utc, w, wf, Coin, Facts};
use crate::house::i18n::Key;

fn s_of(v: &k1::Value, k: &str) -> String {
    v.get(k).and_then(k1::Value::as_str).unwrap_or_default().to_string()
}

fn n_of(v: &k1::Value, k: &str) -> u64 {
    v.get(k).and_then(form::as_int).unwrap_or_default()
}

#[derive(Clone, Debug)]
pub struct Tx {
    pub at: u64,
    pub kind: String,
    pub amount: Option<String>,
    pub unread: bool,
    pub block: u64,
    pub tx: String,
}

#[derive(Clone, Debug)]
pub struct Conv {
    pub at: u64,
    pub tx: String,
    pub num: String,
    pub den: String,
    pub rate: String,
    pub source: String,
}

#[derive(Clone, Debug)]
pub struct Read {
    pub finger: String,
    pub instance: String,
    pub state: String,
    pub token: Coin,
    pub price: String,
    pub deposit: String,
    pub judge_fee: String,
    pub lf: String,
    pub lf_priced: bool,
    pub split: Option<[String; 4]>,
    pub judge: String,
    pub rows: Vec<Tx>,
    pub conv: Vec<(Conv, Coin)>,
}

pub fn read(file: &str, compliance: Option<&str>, f: &Facts) -> Result<Read, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{file} 读不出:{e}"))?;
    let finger = k1::hash::hex_encode(&k1::hash::sha256(&bytes));
    let v = k1::canon::accept(&bytes).map_err(|e| format!("{file}:{e:?}"))?;
    if s_of(&v, "v") != eravon_statement::V_STATEMENT {
        return Err(format!("{file} 不是 {}", eravon_statement::V_STATEMENT));
    }
    let token = s_of(&v, "token");
    let rows = v
        .get("transactions")
        .and_then(form::as_arr)
        .unwrap_or_default()
        .iter()
        .map(|r| Tx { at: n_of(r, "timestamp"), kind: s_of(r, "kind"), amount: r.get("amount").and_then(k1::Value::as_str).map(str::to_string), unread: r.get("amountRead").and_then(form::as_bool) == Some(false), block: n_of(r, "block"), tx: s_of(r, "tx") })
        .collect();
    let split = v.get("split").map(|x| [s_of(x, "buyerPaid"), s_of(x, "sellerPaid"), s_of(x, "judgePaid"), s_of(x, "bondToBuyer")]);
    let judge = v.get("received").and_then(form::as_arr).unwrap_or_default().iter().find(|x| s_of(x, "role") == "judge").map(|x| s_of(x, "address")).unwrap_or_default();
    let mut conv = Vec::new();
    if let Some(c) = compliance {
        let cb = std::fs::read(c).map_err(|e| format!("{c} 读不出:{e}"))?;
        let cv = k1::canon::accept(&cb).map_err(|e| format!("{c}:{e:?}"))?;
        for x in cv.get("conversions").and_then(form::as_arr).unwrap_or_default() {
            let rate = s_of(x, "rate");
            let (num, den) = rate.split_once('/').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or_default();
            let unit = s_of(x, "unit");
            let uc = if unit.len() == 42 && unit.starts_with("0x") && unit[2..].bytes().all(|b| b.is_ascii_hexdigit()) { coin(f.chain, f.lang, &unit) } else { Coin { name: unit, decimals: None } };
            conv.push((Conv { at: n_of(x, "at"), tx: s_of(x, "tx"), num, den, rate, source: s_of(x, "source") }, uc));
        }
    }
    Ok(Read {
        finger,
        instance: s_of(&v, "instance"),
        state: s_of(&v, "state"),
        token: coin(f.chain, f.lang, &token),
        price: s_of(&v, "price"),
        deposit: s_of(&v, "deposit"),
        judge_fee: s_of(&v, "judgeFee"),
        lf: s_of(&v, "lf"),
        lf_priced: s_of(&v, "lfSource") == "Priced",
        split,
        judge,
        rows,
        conv,
    })
}

fn add3(a: &str, b: &str, c: &str) -> String {
    let u = |x: &str| eravon_terms::u256::U256::from_dec(x);
    match (u(a), u(b), u(c)) {
        (Some(x), Some(y), Some(z)) => {
            let (s, o1) = x.overflowing_add(&y);
            let (s, o2) = s.overflowing_add(&z);
            if o1 || o2 { String::new() } else { s.to_dec() }
        }
        _ => String::new(),
    }
}

fn row_for<'a>(s: &'a Read, tx: &str) -> Option<&'a Tx> {
    let same: Vec<&Tx> = s.rows.iter().filter(|r| r.tx.eq_ignore_ascii_case(tx)).collect();
    same.iter().find(|r| r.amount.is_some()).or(same.first()).copied()
}

fn value(s: &Read, c: &Conv) -> Option<String> {
    let r = row_for(s, &c.tx)?;
    times(r.amount.as_deref()?, s.token.decimals, &c.num, &c.den)
}

pub fn render(s: &Read, f: &Facts) -> Result<Vec<u8>, String> {
    let (doc, title) = compose(s, f)?;
    doc.finish(&title)
}

pub fn compose(s: &Read, f: &Facts) -> Result<(super::pdf::Doc, String), String> {
    let lang = f.lang;
    let t = |k: Key| w(lang, k);
    let fig = |raw: &str| if raw.is_empty() { String::new() } else { money(raw, s.token.decimals, lang) };
    let amount_head = format!("{} \u{b7} {}", t(Key::OrdersAmount), s.token.name);
    let mut fl = Flow::new()?;
    let title = t(Key::ExTabStatement);
    fl.masthead(&title, &[seat_said(lang, f.buyer, f.now)]);

    fl.section(1, &t(Key::TrSecOrder), true);
    let mut rows = vec![(t(Key::OrdersColNo), Cell::mono(&eravon_literals::constants::order_number(f.chain, &s.instance))), (t(Key::TrOrderAddr), Cell::mono(&s.instance))];
    if !s.judge.is_empty() {
        rows.push((t(Key::OrdersKvJudgeAddr), Cell::mono(&s.judge)));
    }
    rows.push((t(Key::ExTerminal), Cell::text(&terminal_word(lang, &s.state))));
    fl.kv(rows);

    fl.section(2, &t(Key::TrSecAmounts), false);
    let head = [(t(Key::OrdersColItem), false), (t(Key::ExLfFrom), false), (amount_head.clone(), true)];
    let mut rows = vec![Row::of(vec![Cell::label(&t(Key::ExPrice)), Cell::empty(), Cell::figure(&fig(&s.price))])];
    if !s.deposit.is_empty() {
        rows.push(Row::of(vec![Cell::label(&t(Key::OrdersKvBond)), Cell::empty(), Cell::figure(&fig(&s.deposit))]));
    }
    if !s.judge_fee.is_empty() {
        rows.push(Row::of(vec![Cell::label(&t(Key::CandsQPremium)), Cell::empty(), Cell::figure(&fig(&s.judge_fee))]));
    }
    rows.push(Row::of(vec![Cell::label(&t(Key::OrdersKvLf)), Cell::text(&t(if s.lf_priced { Key::ExLfFromPriced } else { Key::ExLfFromQuoted })), Cell::figure(&fig(&s.lf))]));
    fl.table(&[flow::label_w(), 0.0, mm(40.0)], Some(&head), &rows);

    fl.section(3, &t(Key::TrSecShares), false);
    match &s.split {
        Some([b, se, j, bond]) => {
            let mut buyer = Cell::label(&t(Key::OrdersSplitBuyer));
            if !bond.is_empty() && bond != "0" {
                buyer = buyer.note(&format!("{} {}", t(Key::OrdersSplitBond), fig(bond)));
            }
            let head = [(t(Key::TrParty), false), (String::new(), false), (amount_head.clone(), true)];
            fl.table(
                &[flow::label_w(), 0.0, mm(40.0)],
                Some(&head),
                &[
                    Row::of(vec![buyer, Cell::empty(), Cell::figure(&fig(b))]),
                    Row::of(vec![Cell::label(&t(Key::OrdersSplitSeller)), Cell::empty(), Cell::figure(&fig(se))]),
                    Row::of(vec![Cell::label(&t(Key::OrdersSplitJudge)), Cell::empty(), Cell::figure(&fig(j))]),
                    Row::total(vec![Cell::text(&t(Key::TrTotal)).strong(), Cell::empty(), Cell::figure(&fig(&add3(b, se, j))).strong()]),
                ],
            );
        }
        None => {
            fl.gap(mm(2.4));
            fl.para(&Para::faint(&t(Key::OrdersSplitLater)), flow::left(), flow::width());
        }
    }

    fl.section(4, &t(Key::ExRows), false);
    let head = [(format!("{} \u{b7} UTC", t(Key::WlColTime)), false), (t(Key::BoEvent), false), (amount_head.clone(), true), (t(Key::SyncBlock), true)];
    let rows: Vec<Row> = s.rows.iter().map(|r| Row::of(vec![Cell::text(&utc(r.at)), Cell::text(&kind_word(lang, &r.kind)), Cell::figure(&if r.unread { t(Key::SetNotRead) } else { r.amount.as_deref().map(fig).unwrap_or_default() }), Cell::figure(&r.block.to_string())]).hashed(&r.tx)).collect();
    fl.table(&[flow::label_w(), 0.0, mm(40.0), mm(28.0)], Some(&head), &rows);

    if !s.conv.is_empty() {
        fl.section(5, &t(Key::TrSecFiat), false);
        let units: Vec<&str> = s.conv.iter().map(|(_, c)| c.name.as_str()).collect();
        let one = units.windows(2).all(|p| p[0] == p[1]);
        let vhead = if one { format!("{} \u{b7} {}", t(Key::TrValue), units[0]) } else { t(Key::TrValue) };
        let head = [(format!("{} \u{b7} UTC", t(Key::TrMoment)), false), (t(Key::BoEvent), false), (t(Key::TrSource), false), (amount_head.clone(), true), (t(Key::TrRate), true), (vhead, true)];
        let rows: Vec<Row> = s
            .conv
            .iter()
            .map(|(c, u)| {
                let r = row_for(s, &c.tx);
                let shown_rate = ratio(&c.num, &c.den, 8).unwrap_or_else(|| c.rate.clone());
                let val = value(s, c).map(|v| if one { v } else { format!("{v} {}", u.name) }).unwrap_or_default();
                Row::of(vec![
                    Cell::text(&utc(c.at)),
                    Cell::text(&r.map(|x| kind_word(lang, &x.kind)).unwrap_or_default()),
                    Cell::of(Para { bits: vec![flow::Bit::Text(c.source.clone(), flow::Style { size: 6.8, ..flow::Style::mono() })], lh: flow::BODY_LH }),
                    Cell::figure(&r.and_then(|x| x.amount.as_deref()).map(fig).unwrap_or_default()),
                    Cell::figure(&shown_rate),
                    Cell::figure(&val),
                ])
            })
            .collect();
        fl.table(&[flow::label_w() - mm(8.0), mm(18.0), 0.0, mm(26.0), mm(18.0), mm(24.0)], Some(&head), &rows);
        fl.note(&t(Key::TrFiatNoteStatement));
    }

    let running = format!("{title} \u{b7} {}", short(&s.instance));
    let foot = wf(lang, Key::TrFootStatement, &[&sha_shown(&s.finger), &utc(f.now)]);
    Ok((fl.close(&running, &foot), title))
}

pub fn csv(s: &Read, f: &Facts) -> Vec<u8> {
    super::pack::csv(&table(s, f))
}


fn table(s: &Read, f: &Facts) -> Vec<Vec<String>> {
    let lang = f.lang;
    let t = |k: Key| w(lang, k);
    let mut rows: Vec<Vec<String>> = vec![vec![
        t(Key::TrCsvTime),
        t(Key::BoEvent),
        t(Key::OrdersAmount),
        t(Key::SetSecTokens),
        t(Key::SyncBlock),
        t(Key::SendTx),
        t(Key::TrFiatUnit),
        t(Key::TrRate),
        t(Key::TrValue),
        t(Key::TrRateSource),
    ]];
    let mut taken: Vec<usize> = Vec::new();
    let pick = |c: &Conv, taken: &[usize]| -> Option<usize> {
        let same: Vec<usize> = s.rows.iter().enumerate().filter(|(i, r)| r.tx.eq_ignore_ascii_case(&c.tx) && !taken.contains(i)).map(|(i, _)| i).collect();
        same.iter().copied().find(|i| s.rows[*i].amount.is_some()).or(same.first().copied())
    };
    let mut at: Vec<Option<&(Conv, Coin)>> = vec![None; s.rows.len()];
    for cv in &s.conv {
        if let Some(i) = pick(&cv.0, &taken) {
            taken.push(i);
            at[i] = Some(cv);
        }
    }
    for (i, r) in s.rows.iter().enumerate() {
        let amount = if r.unread { w(lang, Key::SetNotRead) } else { r.amount.as_deref().map(|a| plain(a, s.token.decimals)).unwrap_or_default() };
        let token = if r.amount.is_some() { s.token.name.clone() } else { String::new() };
        let (unit, rate, val, src) = match at[i] {
            Some((c, u)) => (
                u.name.clone(),
                ratio(&c.num, &c.den, 8).unwrap_or_else(|| c.rate.clone()),
                r.amount.as_deref().and_then(|a| times(a, s.token.decimals, &c.num, &c.den)).map(|v| v.replace(',', "")).unwrap_or_default(),
                c.source.clone(),
            ),
            None => Default::default(),
        };
        rows.push(vec![utc(r.at), kind_word(lang, &r.kind), amount, token, r.block.to_string(), r.tx.clone(), unit, rate, val, src]);
    }
    rows
}

