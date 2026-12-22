use eravon_cands::view::Brief;
use eravon_terms::u256::U256;

use crate::house::i18n::{get, Key, Lang};
use crate::house::seller::GoodsEdit;

pub type Pair = (String, String);

pub fn estimate(chain: u64, lang: Lang, price: &str, token: &str, quote: Option<&eravon_terms::quote::Quote>) -> [Pair; 3] {
    let dash = || ("—".to_string(), "—".to_string());
    let rows = crate::house::coin::rows();
    let figured = (|| {
        let q = quote?;
        let d = eravon_vault::tokens::decimals_of(&rows, chain, token, None)?;
        let raw = eravon_literals::units::units_of(price.trim(), d).ok()?;
        let amount = U256::from_dec(&raw)?;
        let f = eravon_terms::fee::fee(q, &amount).ok()?;
        Some((d, f))
    })();
    let Some((d, f)) = figured else { return [dash(), dash(), dash()] };
    let m = |v: &U256| crate::house::coin::pair(chain, lang, &v.to_dec(), Some(u64::from(d)), token);
    match f.lf {
        Some(lf) => {
            let (deposit, over) = f.premium.overflowing_add(&lf);
            [m(&f.premium), m(&lf), if over { dash() } else { m(&deposit) }]
        }
        None => {
            let p = get(lang, Key::CasePricedAtOpen).0;
            [m(&f.premium), (p.clone(), p.clone()), (p.clone(), p)]
        }
    }
}

pub type Said = Result<[Pair; 3], String>;

pub struct PickRow {
    pub brief: Option<usize>,
    pub address: String,
    pub said: Said,
    pub on: bool,
}

pub struct ChainPick {
    pub chain: u64,
    pub judges: Vec<PickRow>,
    pub guilds: Vec<PickRow>,
}

fn why(lang: Lang, name: &str, detail: &str) -> String {
    crate::house::refusal::line(lang, name, detail)
}

fn saved_fee<'a>(e: &'a GoodsEdit, chain: u64, address: &str) -> Option<&'a eravon_goods::resolve::Fee> {
    match e.saved_on(chain) {
        Some(Ok(sv)) => sv.resolved.fees.iter().find(|f| tail(&f.candidate) == tail(address)),
        _ => None,
    }
}

fn priced_pairs(chain: u64, lang: Lang, f: &eravon_goods::resolve::Fee, q: &eravon_standard::precheck::Quoted) -> [Pair; 3] {
    let m = |v: &U256| crate::house::coin::pair(chain, lang, &v.to_dec(), f.decimals, &f.token);
    [m(&q.premium), m(&q.lf), m(&q.deposit)]
}

pub fn said(e: &GoodsEdit, chain: u64, lang: Lang, price: &str, token: &str, address: &str, brief: Option<&Brief>) -> Said {
    if let Some(Ok(sv)) = e.saved_on(chain) {
        if let Some(x) = sv.resolved.excluded.iter().find(|x| x.address.eq_ignore_ascii_case(address)) {
            return Err(why(lang, &x.name, &x.detail));
        }
        if let Some((n, d)) = sv.resolved.fees.iter().find(|f| f.candidate.eq_ignore_ascii_case(address)).and_then(|f| f.priced.as_ref().err()) {
            return Err(why(lang, n, d));
        }
    }
    if let Some(f) = saved_fee(e, chain, address) {
        if let Ok(q) = &f.priced {
            if q.rate.is_none() {
                return Ok(priced_pairs(chain, lang, f, q));
            }
        }
    }
    let Some(b) = brief else { return Err(why(lang, "E_GOODS_NOT_IN_TABLE", "")) };
    let rows: Vec<&eravon_cands::quote::Row> = b.on.iter().filter(|o| o.chain == chain).flat_map(|o| o.quotes.iter()).filter(|r| r.token.eq_ignore_ascii_case(token)).collect();
    if rows.is_empty() {
        return Err(why(lang, if b.row.kind == "guild" { "E_POOL_NO_QUOTE" } else { "E_GOODS_NO_QUOTE" }, ""));
    }
    match b.quote_on(chain, token) {
        Some(q) => Ok(estimate(chain, lang, price, token, Some(q))),
        None => Err(why(lang, "E_GOODS_QUOTE_UNREAD", "")),
    }
}

pub fn pick(e: &GoodsEdit, data: &str, cands: &[Brief], lang: Lang) -> Vec<ChainPick> {
    let price = e.draft.get("price").unwrap_or_default().to_string();
    e.chains
        .iter()
        .map(|chain| {
            let token = e.token_on(data, *chain);
            let picked = e.cands_on(*chain);
            let is_on = |a: &str| picked.iter().any(|x| x.eq_ignore_ascii_case(a));
            let found = |a: &str| cands.iter().position(|b| b.row.address.eq_ignore_ascii_case(a));
            let row = |brief: Option<usize>, address: &str| PickRow { brief, address: address.to_string(), said: said(e, *chain, lang, &price, &token, address, brief.map(|i| &cands[i])), on: is_on(address) };
            let listed = |side: &str| -> Vec<PickRow> {
                let mut out: Vec<PickRow> = cands.iter().enumerate().filter(|(_, b)| b.row.kind == side && (b.practices(*chain) || is_on(&b.row.address))).map(|(i, b)| row(Some(i), &b.row.address)).collect();
                if side == "judge" {
                    out.extend(picked.iter().filter(|a| found(a).is_none()).map(|a| row(None, a)));
                }
                out
            };
            ChainPick { chain: *chain, judges: listed("judge"), guilds: listed("guild") }
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub candidate: String,
    pub quote: Option<String>,
    pub said: Option<[Pair; 3]>,
}

fn tail(a: &str) -> String {
    a.rsplit(':').next().unwrap_or(a).to_ascii_lowercase()
}

pub fn screen(e: &GoodsEdit, data: &str, cands: &[Brief], lang: Lang) -> Vec<(u64, Vec<Shown>)> {
    chosen(e, data, cands, lang)
        .into_iter()
        .map(|c| {
            let token = e.token_on(data, c.chain);
            let rows = c
                .judges
                .iter()
                .chain(c.guilds.iter())
                .map(|r| {
                    let read = r.brief.and_then(|i| cands[i].on.iter().find(|o| o.chain == c.chain)).and_then(|o| o.quotes.iter().find(|q| q.usable && q.token.eq_ignore_ascii_case(&token))).map(|q| q.spelling.clone());
                    let quote = saved_fee(e, c.chain, &r.address).map(|f| f.quote.clone()).or_else(|| read.filter(|_| r.said.is_ok()));
                    Shown { candidate: r.address.clone(), quote, said: r.said.as_ref().ok().cloned() }
                })
                .collect();
            (c.chain, rows)
        })
        .collect()
}

pub fn moved(screen: &[(u64, Vec<Shown>)], signing: &[(u64, Vec<eravon_goods::resolve::Fee>)]) -> Vec<(u64, Vec<Shown>)> {
    signing
        .iter()
        .filter(|(_, fees)| !fees.is_empty())
        .filter_map(|(chain, fees)| {
            let seen: Vec<Shown> = screen.iter().find(|(c, _)| c == chain).map(|(_, v)| v.clone()).unwrap_or_default();
            let mut a: Vec<(String, String)> = fees.iter().map(|f| (tail(&f.candidate), f.quote.clone())).collect();
            let mut b: Vec<(String, String)> = seen.iter().filter_map(|s| s.quote.clone().map(|q| (tail(&s.candidate), q))).collect();
            a.sort();
            b.sort();
            (a != b).then_some((*chain, seen))
        })
        .collect()
}

pub fn was_of(moved: &[(u64, Vec<Shown>)], chain: u64, candidate: &str) -> Option<[Pair; 3]> {
    moved.iter().find(|(c, _)| *c == chain).and_then(|(_, v)| v.iter().find(|s| tail(&s.candidate) == tail(candidate))).and_then(|s| s.said.clone())
}

pub fn chosen(e: &GoodsEdit, data: &str, cands: &[Brief], lang: Lang) -> Vec<ChainPick> {
    pick(e, data, cands, lang)
        .into_iter()
        .map(|mut c| {
            c.judges.retain(|r| r.on);
            c.guilds.retain(|r| r.on);
            c
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_publish_signs_only_the_fees_the_page_showed() {
        let fee = |cand: &str, q: &str| eravon_goods::resolve::Fee { candidate: cand.into(), quote: q.into(), token: "0xt".into(), decimals: Some(6), amount: U256::ZERO, priced: Err(("E_X".into(), String::new())) };
        let shown = |cand: &str, q: Option<&str>| super::Shown { candidate: cand.into(), quote: q.map(str::to_string), said: None };
        let screen = vec![(10, vec![shown("0x00000000000000000000000000000000000000d1", Some("q1")), shown("0x00000000000000000000000000000000000000a9", Some("g1"))])];
        let same = vec![(10, vec![fee("0x00000000000000000000000000000000000000D1", "q1"), fee("galeed:guild:10:0x00000000000000000000000000000000000000a9", "g1")])];
        assert!(super::moved(&screen, &same).is_empty(), "the fees on the page are the ones signed");
        let raised = vec![(10, vec![fee("0x00000000000000000000000000000000000000d1", "q2"), fee("galeed:guild:10:0x00000000000000000000000000000000000000a9", "g1")])];
        assert_eq!(super::moved(&screen, &raised).len(), 1, "victim: a seller whose terms are signed with a quote that changed after the page showed the old one");
        let unseen = vec![(10, vec![shown("0x00000000000000000000000000000000000000d1", None)])];
        let moved = super::moved(&unseen, &same);
        assert!(moved.len() == 1 && moved[0].1.iter().all(|s| s.quote.is_none()), "fees never shown stop the publish too");
        assert!(super::moved(&screen, &[(10, Vec::new())]).is_empty(), "a piece with nothing to sign is not stopped");
        let never = super::moved(&[], &same);
        assert!(never.len() == 1 && never[0].1.is_empty(), "victim: a seller whose page never read the candidates, so never showed a fee, and whose publish signed them anyway");
    }

    use eravon_terms::quote::Quote;
    use eravon_terms::u256::U256;

    const OP_USDC: &str = "0x0b2c639c533813f4aa9d7837caf62653d097ff85";

    pub(crate) fn quote() -> Quote {
        let zero = format!("0x{}", "00".repeat(20));
        Quote {
            token: OP_USDC.into(),
            premium_bps: 100,
            fee_unit: zero.clone(),
            feed_token: zero.clone(),
            feed_unit: zero,
            max_stale: 0,
            fee_fixed: U256::ZERO,
            fee_bps: 200,
            fee_min: U256::ZERO,
            fee_max: U256::ZERO,
            amount_cap: U256::ZERO,
            ruling_window: 30 * 86_400,
            offer_window: 86_400,
            lapse_default: 0,
            auto_accept: true,
            bytes: Vec::new(),
        }
    }

    fn edit_on(chains: &[u64]) -> crate::house::seller::GoodsEdit {
        let mut g = crate::house::seller::Goods::blank("0x00000000000000000000000000000000000000aa");
        g.new_one(chains[0]);
        let mut e = g.edit.expect("open");
        e.chains = chains.to_vec();
        e.draft.set("price", "100");
        e.draft.set("token", OP_USDC);
        e
    }

    fn brief(on: &[u64]) -> eravon_cands::view::Brief {
        let row = eravon_store::record::Candidate { kind: "judge".into(), address: "0x00000000000000000000000000000000000000b1".into(), label: "甲".into(), added_at: 0, seen: String::new(), from: None };
        let quotes = |chain: u64| vec![eravon_cands::quote::Row { token: OP_USDC.into(), spelling: String::new(), quote: Ok(quote()), usable: true, paced: true, laned: true, chain }];
        eravon_cands::view::Brief { row, state: Err(eravon_cands::fault::Absent::NoDocument), warn: None, flaw: None, on: on.iter().map(|c| eravon_cands::view::On { chain: *c, quotes: quotes(*c) }).collect() }
    }

    #[test]
    fn the_judge_step_and_the_confirm_step_figure_from_the_editing_page_on_every_chain() {
        let lang = crate::house::i18n::Lang::Zh;
        let data = std::env::temp_dir().join(format!("ev-fees-{}", std::process::id())).display().to_string();
        let mut e = edit_on(&[10]);
        let cands = vec![brief(&[10])];
        let first = super::pick(&e, &data, &cands, lang);
        assert_eq!(first[0].judges[0].said.as_ref().expect("figured")[0].0, "1 USDC", "a product just opened again, never saved in this editing, still shows its fees");
        e.draft.set("price", "300");
        assert_eq!(super::pick(&e, &data, &cands, lang)[0].judges[0].said.as_ref().expect("figured")[0].0, "3 USDC", "the price changed on the first page");
        e.draft.set("token", "0x00000000000000000000000000000000000000ee");
        assert_eq!(super::pick(&e, &data, &cands, lang)[0].judges[0].said.as_ref().err(), Some(&crate::house::refusal::line(lang, "E_GOODS_NO_QUOTE", "")), "a coin the judge does not quote: the row says so, not three dashes");
        let mut two = edit_on(&[10, 1]);
        two.draft.set("price", "100");
        let picks = super::pick(&two, &data, &[brief(&[10])], lang);
        assert_eq!((picks.len(), picks[0].judges.len(), picks[1].judges.len()), (2, 1, 0), "a chain the judge does not practise on lists it not");
        assert!(super::chosen(&two, &data, &[brief(&[10])], lang)[0].judges.is_empty(), "nothing picked yet: the confirm step lists none");
        two.toggle_on(Some(10), "0x00000000000000000000000000000000000000b1");
        let c = super::chosen(&two, &data, &[brief(&[10])], lang);
        assert_eq!((c[0].judges.len(), c[1].judges.len()), (1, 0), "picked on its chain only");
        assert_eq!(c[0].judges[0].said.as_ref().expect("figured")[2].0, "3 USDC", "the deposit is the judge's fee and the litigation fee");
    }

    #[test]
    fn every_picked_candidate_has_a_row_on_the_confirm_step_with_its_fees_or_why_not() {
        let lang = crate::house::i18n::Lang::Zh;
        let data = std::env::temp_dir().join(format!("ev-fees-why-{}", std::process::id())).display().to_string();
        let line = |n: &str| crate::house::refusal::line(lang, n, "");
        let mut e = edit_on(&[10, 1]);
        e.toggle_on(Some(10), "0x00000000000000000000000000000000000000b1");
        e.toggle_on(Some(1), "0x00000000000000000000000000000000000000b1");
        e.toggle_on(Some(10), "0x00000000000000000000000000000000000000c9");
        let c = super::chosen(&e, &data, &[brief(&[10])], lang);
        let on10: Vec<(&str, Result<&str, &str>)> = c[0].judges.iter().map(|r| (r.address.as_str(), r.said.as_ref().map(|s| s[0].0.as_str()).map_err(String::as_str))).collect();
        assert_eq!(on10, vec![("0x00000000000000000000000000000000000000b1", Ok("1 USDC")), ("0x00000000000000000000000000000000000000c9", Err(line("E_GOODS_NOT_IN_TABLE").as_str()))], "victim: a seller who picked a candidate since removed from the table and sees no row for it");
        assert_eq!(c[1].judges.len(), 1, "a picked judge that is not read on this chain still has its row");
        assert_eq!(c[1].judges[0].said.as_ref().err(), Some(&line("E_GOODS_NO_QUOTE")), "and the row says it takes no quote in this coin here");

        let mut unread = brief(&[10]);
        unread.on[0].quotes[0].quote = Err("bad".into());
        unread.on[0].quotes[0].usable = false;
        let one = super::chosen(&e, &data, &[unread], lang);
        assert_eq!(one[0].judges[0].said.as_ref().err(), Some(&line("E_GOODS_QUOTE_UNREAD")), "a quote in this coin that does not read is said so");

        let mut resolved = eravon_goods::resolve::Resolved::default();
        resolved.excluded.push(eravon_goods::resolve::Excluded { address: "0x00000000000000000000000000000000000000B1".into(), name: "E_GOODS_NOT_ACCEPTING".into(), detail: "暂停接单".into() });
        let saved = eravon_goods::goods::Saved { id: "p1".into(), chain: 10, draft: true, version: 1, terms_hash: None, verdict: eravon_goods::verdict::Verdict { missing: Vec::new() }, resolved, link: None, link_state: None, company_refused: None, pending: Vec::new() };
        e.pieces = vec![(10, Ok(saved))];
        e.dirty = false;
        let after = super::chosen(&e, &data, &[brief(&[10])], lang);
        assert_eq!(after[0].judges[0].said.as_ref().err(), Some(&crate::house::refusal::line(lang, "E_GOODS_NOT_ACCEPTING", "暂停接单")), "victim: a seller whose save left a judge out and who sees fees for it as if it were in");
        e.dirty = true;
        assert!(super::chosen(&e, &data, &[brief(&[10])], lang)[0].judges[0].said.is_ok(), "an edit since the save: the save's verdict no longer stands and the fees are figured now");
    }

    fn cells(price: &str, chain: u64, token: &str) -> [super::Pair; 3] {
        super::estimate(chain, crate::house::i18n::Lang::Zh, price, token, Some(&quote()))
    }

    #[test]
    fn the_three_fees_follow_the_price_and_coin_on_the_page_now() {
        let at_100 = cells("100", 10, OP_USDC);
        assert_eq!([at_100[0].0.as_str(), at_100[1].0.as_str(), at_100[2].0.as_str()], ["1 USDC", "2 USDC", "3 USDC"], "victim: a seller who reads fees that are not the price on the page");
        let at_250 = cells("250", 10, OP_USDC);
        assert_eq!(at_250[0].0, "2.5 USDC", "a changed price changes the fees at once, without a save");
        assert_eq!(cells("", 10, OP_USDC)[0].0, "—", "no price yet: a dash");
        let main_usdc = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";
        assert_eq!(cells("100", 1, main_usdc)[0].0, "1 USDC", "another coin on another chain is figured in that coin");
        assert_eq!(super::estimate(10, crate::house::i18n::Lang::Zh, "100", OP_USDC, None)[0].0, "—", "no quote in this coin: a dash");
    }

    #[test]
    fn a_fee_priced_by_reference_is_said_to_be_priced_when_the_case_opens() {
        let mut q = quote();
        q.fee_unit = "0x00000000000000000000000000000000000000ab".into();
        let c = super::estimate(10, crate::house::i18n::Lang::Zh, "100", OP_USDC, Some(&q));
        assert_eq!(c[0].0, "1 USDC");
        assert_eq!(c[1].0, crate::house::i18n::get(crate::house::i18n::Lang::Zh, crate::house::i18n::Key::CasePricedAtOpen).0);
    }
}
