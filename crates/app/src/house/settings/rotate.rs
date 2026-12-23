use super::*;

#[derive(Clone, Debug, Default)]
pub struct RotView {
    pub chains: Vec<(String, u64, &'static str, String, eravon_store::vault::Seat)>,
    pub by_chain: Option<Out>,
    pub counts: Vec<eravon_cli::vaultverbs::rotateverb::ChainCount>,
    pub stops_on: Vec<(u64, eravon_store::vault::Seat, String, String)>,
    pub former_on: Vec<(u64, String)>,
    pub txs: u64,
    pub txs_most: u64,
    pub owed: Vec<eravon_store::settings::HandOn>,
    pub owed_other: usize,
    pub cases: usize,
    pub cases_unread: Vec<(u64, String, String)>,
    pub orders: usize,
    pub offers: usize,
    pub deposits: usize,
    pub refunds: Vec<String>,
    pub handed: usize,
    pub order_ids: Vec<String>,
    pub product_ids: Vec<String>,
    pub series_short: Vec<(String, u64, u64)>,
    pub new: String,
    pub phrase: Vec<eravon_ui::secret::Secret>,
    pub phrase_open: bool,
    pub sent: usize,
    pub left: Vec<String>,
    pub stops: Vec<eravon_cli::vaultverbs::rotate::Left>,
    pub swept: Vec<eravon_cli::vaultverbs::rotate::Swept>,
    pub unswept: Vec<u64>,
    pub stranded: Vec<(String, u64)>,
    pub refused: Vec<(eravon_store::vault::Seat, String, String)>,
    pub unfinished: bool,
    pub backup_again: bool,
    pub left_on: Vec<String>,
    pub local: Vec<eravon_store::vault::Seat>,
    pub used: Vec<eravon_store::vault::Seat>,
    pub vaults: Vec<(u64, String)>,
    pub goods_left: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    Text(String),
    Figure(String),
    Mono(String),
}

impl Cell {
    pub fn text(&self) -> &str {
        match self {
            Cell::Text(s) | Cell::Figure(s) | Cell::Mono(s) => s,
        }
    }
}

pub fn unread_why(lang: crate::house::i18n::Lang, state: &str, detail: &str) -> Option<String> {
    if state != "unread" || detail.is_empty() {
        return None;
    }
    match detail.split_once(':') {
        Some((name, rest)) if name.starts_with("E_") => Some(crate::house::refusal::line(lang, name, rest)),
        _ if lang == crate::house::i18n::Lang::Zh => Some(detail.to_string()),
        _ => None,
    }
}

impl RotView {
    fn chains_of(cs: &[eravon_cli::vaultverbs::rotate::OnChain]) -> Vec<(String, u64, &'static str, String, eravon_store::vault::Seat)> {
        cs.iter()
            .map(|c| {
                let detail = match &c.seg {
                    eravon_cli::vaultverbs::rotate::Seg::Claim(k) | eravon_cli::vaultverbs::rotate::Seg::Moved(k) => k.clone(),
                    eravon_cli::vaultverbs::rotate::Seg::Unread(w) => w.clone(),
                    _ => String::new(),
                };
                (c.name.clone(), c.chain, c.seg.word(), detail, c.seat)
            })
            .collect()
    }

    fn stops_of(cs: &[eravon_cli::vaultverbs::rotate::OnChain]) -> Vec<(u64, eravon_store::vault::Seat, String, String)> {
        cs.iter().filter_map(|c| c.stop.as_ref().map(|(step, why)| (c.chain, c.seat, step.clone(), why.clone()))).collect()
    }

    pub fn awaiting(&self) -> bool {
        self.unfinished || self.chains.iter().any(|c| c.2 == "awaitingAccession") || !self.unswept.is_empty() || !self.owed.is_empty() || self.owed_other > 0
    }

    pub fn blocked(&self) -> bool {
        self.refused.iter().any(|(_, n, _)| n == eravon_cli::vaultverbs::rotate::E_ROTATE_DESKTOP)
    }

    pub fn seat_groups(&self, lang: crate::house::i18n::Lang, keep: bool) -> Vec<(u64, String, Vec<(String, Cell)>)> {
        if !keep {
            return Vec::new();
        }
        self.groups(lang, self.new.is_empty())
    }

    pub fn groups(&self, lang: crate::house::i18n::Lang, listing: bool) -> Vec<(u64, String, Vec<(String, Cell)>)> {
        use crate::house::i18n::Key;
        let t = |k: Key| crate::house::i18n::get(lang, k).0;
        let st = |w: &str| crate::house::i18n::get_named(lang, &format!("id.rotSt.{w}")).0;
        let mut order: Vec<(u64, String)> = Vec::new();
        for (n, c, ..) in &self.chains {
            if !order.iter().any(|(x, _)| x == c) {
                order.push((*c, crate::house::coin::chain_name_in(lang, *c, Some(n))));
            }
        }
        for (c, _) in &self.former_on {
            if !order.iter().any(|(x, _)| x == c) {
                order.push((*c, crate::house::coin::chain_name_in(lang, *c, None)));
            }
        }
        order
            .into_iter()
            .map(|(chain, name)| {
                let mut rows: Vec<(String, Cell)> = Vec::new();
                for (_, _, w, d, seat) in self.chains.iter().filter(|x| x.1 == chain) {
                    let mut said = st(w);
                    if let Some(why) = unread_why(lang, w, d) {
                        said = format!("{said} \u{b7} {why}");
                    }
                    if let Some((_, _, step, why)) = self.stops_on.iter().find(|x| x.0 == chain && x.1 == *seat) {
                        let at = match step.as_str() {
                            eravon_cli::vaultverbs::rotate::STEP_READ => t(Key::IdRotateStepRead),
                            eravon_cli::vaultverbs::rotate::STEP_DECLARE => t(Key::IdRotateStepDeclare),
                            _ => t(Key::IdRotateStepAccede),
                        };
                        said = format!("{said} \u{b7} {}", crate::house::i18n::filln_in(lang, Key::IdRotateStopAt, &[&at]));
                        if let Some((n, rest)) = why.split_once(':') {
                            said = format!("{said} \u{b7} {}", crate::house::refusal::line(lang, n, rest));
                        }
                    }
                    rows.push((seat_word(lang, *seat), Cell::Text(said)));
                }
                if listing {
                    if let Some(n) = self.counts.iter().find(|x| x.chain == chain) {
                        rows.push((t(Key::IdRotateOrders), Cell::Figure(n.orders.to_string())));
                        rows.push((t(Key::IdRotateOffers), Cell::Figure(n.offers.to_string())));
                        rows.push((t(Key::IdRotateDeposits), Cell::Figure(n.deposits.to_string())));
                        rows.push((t(Key::IdRotateCases), Cell::Figure(n.cases.to_string())));
                        if n.handed > 0 {
                            rows.push((t(Key::IdRotateHanded), Cell::Figure(n.handed.to_string())));
                        }
                    }
                }
                if let Some((_, k)) = self.former_on.iter().find(|x| x.0 == chain) {
                    rows.push((t(Key::IdRotateFormerOn), Cell::Mono(k.clone())));
                }
                (chain, name, rows)
            })
            .collect()
    }

    pub fn refused_lines(&self, lang: crate::house::i18n::Lang) -> Vec<String> {
        self.refused.iter().map(|(seat, name, why)| format!("{} \u{b7} {}", seat_word(lang, *seat), refused_line(lang, name, why))).collect()
    }

    pub fn local_lines(&self, lang: crate::house::i18n::Lang) -> Vec<String> {
        use crate::house::i18n::Key;
        self.local.iter().map(|s| crate::house::i18n::get(lang, if *s == eravon_store::vault::Seat::Seller { Key::IdRotateLocal } else { Key::IdRotateLocalBuyer }).0).collect()
    }

    pub fn fee_line(&self, lang: crate::house::i18n::Lang) -> Option<String> {
        use crate::house::i18n::Key;
        match self.used.as_slice() {
            [] => None,
            [one] => Some(crate::house::i18n::filln_in(lang, Key::IdRotateUsed, &[&seat_word(lang, *one)])),
            _ => Some(crate::house::i18n::get(lang, Key::IdRotateUsedBoth).0),
        }
    }

    pub fn after_lines(&self, lang: crate::house::i18n::Lang, name: &dyn Fn(u64) -> String) -> Vec<String> {
        use crate::house::i18n::Key;
        let mut out: Vec<String> = Vec::new();
        let mut funds: Vec<&str> = self.vaults.iter().map(|(_, f)| f.as_str()).collect();
        funds.sort_unstable();
        funds.dedup();
        for f in funds {
            let on: Vec<String> = self.vaults.iter().filter(|(_, x)| x == f).map(|(c, _)| name(*c)).collect();
            out.push(crate::house::i18n::filln_in(lang, Key::IdRotateVault, &[&eravon_orders::table::short(f), &on.join(&crate::house::i18n::get(lang, Key::ListJoin).0)]));
        }
        if self.goods_left {
            out.push(crate::house::i18n::get(lang, Key::IdRotateGoods).0);
        }
        out
    }

    pub fn opens_on_resume(&self) -> bool {
        self.new.is_empty() && self.awaiting()
    }

    pub fn out(&self) -> Out {
        let s = |x: &str| Out::S(x.to_string());
        Out::O(vec![
            ("backupAgain", Out::B(self.backup_again)),
            ("cases", Out::N(self.cases as u64)),
            ("casesUnread", Out::A(self.cases_unread.iter().map(|(c, n, w)| Out::O(vec![("chainId", Out::N(*c)), ("name", Out::S(n.clone())), ("why", Out::S(w.clone()))])).collect())),
            ("byChain", self.by_chain.clone().unwrap_or(Out::A(Vec::new()))),
            ("chains", Out::A(self.chains.iter().map(|(n, c, st, d, _)| Out::O(vec![("chainId", Out::N(*c)), ("detail", s(d)), ("name", s(n)), ("state", s(st))])).collect())),
            ("deposits", Out::N(self.deposits as u64)),
            ("formerOn", Out::A(self.former_on.iter().map(|(c, k)| Out::O(vec![("chainId", Out::N(*c)), ("key", s(k))])).collect())),
            ("handed", Out::N(self.handed as u64)),
            ("left", Out::A(self.left.iter().map(|x| s(x)).collect())),
            ("leftOn", Out::A(self.left_on.iter().map(|x| s(x)).collect())),
            ("new", s(&self.new)),
            ("offers", Out::N(self.offers as u64)),
            ("productIds", Out::A(self.product_ids.iter().map(|x| s(x)).collect())),
            ("refunds", Out::A(self.refunds.iter().map(|x| s(x)).collect())),
            ("refused", Out::A(self.refused.iter().map(|(st, n, w)| Out::O(vec![("name", s(n)), ("seat", s(st.word())), ("why", s(w))])).collect())),
            ("seriesShort", Out::A(self.series_short.iter().map(|(id, have, all)| Out::O(vec![("id", s(id)), ("listed", Out::N(*have)), ("stages", Out::N(*all))])).collect())),
            ("orderIds", Out::A(self.order_ids.iter().map(|x| s(x)).collect())),
            ("orders", Out::N(self.orders as u64)),
            ("owed", Out::A(self.owed.iter().map(|h| Out::O(vec![("chainId", Out::N(h.chain)), ("how", s(&h.how)), ("id", s(&h.id)), ("kind", s(&h.kind))])).collect())),
            ("owedOther", Out::N(self.owed_other as u64)),
            ("phraseShown", Out::B(!self.phrase.is_empty())),
            ("sent", Out::N(self.sent as u64)),
            ("swept", Out::A(self.swept.iter().map(|x| {
                let mut m = vec![("chainId", Out::N(x.chain)), ("state", s(x.how.word()))];
                match &x.how {
                    eravon_cli::vaultverbs::rotate::Sweep::Moved { tx, amount } => m.extend([("amount", s(amount)), ("tx", s(tx))]),
                    eravon_cli::vaultverbs::rotate::Sweep::Short { balance, fee } => m.extend([("balance", s(balance)), ("fee", s(fee))]),
                }
                Out::O(m)
            }).collect())),
            ("txs", Out::N(self.txs)),
            ("unfinished", Out::B(self.unfinished)),
            ("txsAtMost", Out::N(self.txs_most)),
            ("stranded", Out::A(self.stranded.iter().map(|(k, c)| Out::O(vec![("chainId", Out::N(*c)), ("key", s(k))])).collect())),
            ("unswept", Out::A(self.unswept.iter().map(|c| Out::N(*c)).collect())),
        ])
    }
}

pub fn refused_line(lang: crate::house::i18n::Lang, name: &str, why: &str) -> String {
    let line = crate::house::refusal::line(lang, name, why);
    match crate::house::refusal::next(lang, name).filter(|_| [eravon_cli::vaultverbs::rotate::E_ROTATE_DESKTOP, eravon_cli::vaultverbs::rotate::E_ROTATE_UNSURE].contains(&name)) {
        Some(next) => format!("{line} \u{b7} {next}"),
        None => line,
    }
}

pub fn seat_word(lang: crate::house::i18n::Lang, seat: eravon_store::vault::Seat) -> String {
    crate::house::i18n::get(lang, if seat == eravon_store::vault::Seat::Seller { crate::house::i18n::Key::IdSeatAuthor } else { crate::house::i18n::Key::IdSeatGrantee }).0
}

fn ids<'a>(it: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for x in it {
        if !out.contains(x) {
            out.push(x.clone());
        }
    }
    out
}

pub fn sends() -> &'static [eravon_store::vault::Seat] {
    if crate::house::i18n::is_phone() { &[eravon_store::vault::Seat::Buyer] } else { &eravon_cli::vaultverbs::rotate::BOTH_SEATS }
}

fn said(f: eravon_cli::fault::Fault) -> Said {
    match f {
        eravon_cli::fault::Fault::Down { token, why, .. } => bad(&token, why),
        other => bad(other.name(), other.detail()),
    }
}

impl Settings {
    pub fn rotate_list(&mut self, data: &str, s: &eravon_vault::session::Session, now: u64) {
        let i = eravon_cli::vaultverbs::rotate::In { data, s, reach: &eravon_cli::vaultverbs::rotate::Reach::default(), seat: self.seat.store(), old: &self.me, now, let_expire: &[], revoke: &[], coins: Some(&[]), sends: sends() };
        let me = self.me.clone();
        self.rotate = Some(eravon_cli::vaultverbs::rotate::listed(&i).and_then(|(from, n, l)| eravon_cli::vaultverbs::rotate::part_way(data, &me, &from, &l).map(|part| ((from, n, l), part))).map_err(said).map(|((_, _, l), part)| RotView {
            unfinished: part,
            chains: RotView::chains_of(&l.chains),
            by_chain: Some(eravon_cli::vaultverbs::rotateverb::by_chain(&l)),
            counts: eravon_cli::vaultverbs::rotateverb::chain_counts(&l),
            stops_on: RotView::stops_of(&l.chains),
            former_on: l.former_on.clone(),
            txs: l.txs,
            txs_most: l.txs_most,
            owed: l.owed.clone(),
            owed_other: l.owed_other,
            cases: l.cases.len(),
            cases_unread: l.cases_unread.iter().map(|(c, n, w, _)| (*c, n.clone(), w.clone())).collect(),
            orders: l.orders.len(),
            offers: l.offers.len(),
            deposits: l.deposits.len(),
            refunds: ids(l.refunds.iter().map(|r| &r.0)),
            handed: l.handed.len(),
            order_ids: ids(l.orders.iter().map(|o| &o.0)),
            product_ids: ids(l.terms.iter().map(|t| &t.0)),
            series_short: l.series_short.clone(),
            unswept: l.unswept.clone(),
            stranded: l.stranded.iter().map(|(k, c, _)| (k.clone(), *c)).collect(),
            refused: l.refused.clone(),
            local: l.local.clone(),
            used: l.judged.iter().map(|(seat, _)| *seat).collect(),
            vaults: l.vaults.clone(),
            goods_left: !l.terms.is_empty(),
            ..RotView::default()
        }));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn rotate_go(&mut self, data: &str, s: &eravon_vault::session::Session, keep: bool, let_expire: &[String], revoke: &[String], leave: bool, now: u64) {
        let reach = eravon_cli::vaultverbs::rotate::Reach::default();
        let i = eravon_cli::vaultverbs::rotate::In { data, s, reach: &reach, seat: self.seat.store(), old: &self.me, now, let_expire, revoke, coins: None, sends: sends() };
        let left_on = if leave && keep { eravon_cli::vaultverbs::rotate::held_on(&i) } else { Vec::new() };
        let goods_left = keep && matches!(&self.rotate, Some(Ok(v)) if v.goods_left);
        let none: [String; 0] = [];
        let i = if leave { eravon_cli::vaultverbs::rotate::In { coins: Some(&none), ..i } } else { i };
        let got = if keep { eravon_cli::vaultverbs::rotate::continue_on(&i, seam::WRITER) } else { eravon_cli::vaultverbs::rotate::fresh(&i, seam::WRITER) };
        self.rotate = Some(got.map_err(said).map(|d| RotView {
            chains: RotView::chains_of(&d.chains),
            stops_on: RotView::stops_of(&d.chains),
            unfinished: d.chains.iter().any(|c| c.stop.is_some()),
            new: d.new.clone(),
            phrase: d.phrase.as_deref().map(|p| p.split_whitespace().map(eravon_ui::secret::Secret::of).collect()).unwrap_or_default(),
            sent: d.sent.len(),
            left: d.left.iter().map(|l| l.chain.map_or_else(|| format!("{} · {}", l.what, l.why()), |c| format!("{} · {c} · {}", l.what, l.why()))).collect(),
            stops: d.left.clone(),
            swept: d.swept.clone(),
            unswept: d.unswept.clone(),
            owed: d.owed.clone(),
            owed_other: d.owed_other,
            backup_again: d.backup_again,
            left_on: left_on.clone(),
            vaults: d.funds.iter().map(|(c, f, _)| (*c, f.clone())).collect(),
            goods_left,
            ..RotView::default()
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::RotView;
    use eravon_store::vault::Seat;

    fn one_chain_took_the_other_did_not(unfinished: bool) -> RotView {
        RotView {
            chains: vec![("sepolia".into(), 11_155_111, "attempt", String::new(), Seat::Seller), ("sepolia".into(), 11_155_111, "attempt", String::new(), Seat::Buyer)],
            unfinished,
            ..RotView::default()
        }
    }

    #[test]
    fn a_vault_on_another_key_and_the_goods_on_sale_are_said_before_and_after_the_change() {
        use crate::house::i18n::Lang;
        let vault = "0x00000000000000000000000000000000000000f7";
        let v = RotView { vaults: vec![(1, vault.into()), (10, vault.into())], goods_left: true, ..RotView::default() };
        for lang in [Lang::Zh, Lang::En] {
            let said = v.after_lines(lang, &|c| format!("chain-{c}"));
            assert_eq!(said.len(), 2, "one line for the vault, whatever the chains, and one for the goods: {said:?}");
            assert!(said[0].contains("chain-1") && said[0].contains("chain-10") && said[0].contains(&eravon_orders::table::short(vault)), "victim: a seller whose new goods nobody can pay for and who is not told the vault has to register the new key: {said:?}");
        }
        assert!(RotView::default().after_lines(Lang::Zh, &|c| c.to_string()).is_empty(), "nothing to say, nothing said");
    }

    #[test]
    fn with_keeping_off_no_seat_row_is_listed_on_either_face() {
        use crate::house::i18n::Lang;
        let v = one_chain_took_the_other_did_not(false);
        for lang in [Lang::Zh, Lang::En] {
            assert!(v.seat_groups(lang, false).is_empty(), "victim: a desktop user making a fresh identity told a mainnet seat is still to do");
            assert_eq!(v.seat_groups(lang, true).len(), 1);
            assert_eq!(v.seat_groups(lang, true), v.groups(lang, true));
        }
        for (face, src) in [("desktop", include_str!("../../window/house/settings.rs")), ("phone", include_str!("../shown/settings.rs"))] {
            assert!(src.contains(".seat_groups(lang,"), "the {face} card asks the house whether to list seat rows");
            assert!(!src.contains(".groups(lang,"), "the {face} card lists seat rows by its own rule");
        }
    }

    #[test]
    fn a_change_left_part_way_opens_on_going_on_with_it() {
        let left = one_chain_took_the_other_did_not(true);
        assert!(left.awaiting() && left.opens_on_resume());
        let words_alone = one_chain_took_the_other_did_not(false);
        assert!(!words_alone.awaiting(), "the chains' words alone: nothing waits");
        let done = RotView { new: "0x00000000000000000000000000000000000000b2".into(), ..one_chain_took_the_other_did_not(true) };
        assert!(done.awaiting() && !done.opens_on_resume(), "after a run the card shows the run");
        let out = String::from_utf8(eravon_literals::json::write(&left.out())).expect("text");
        assert!(out.contains("\"unfinished\":true"), "{out}");
    }

    #[test]
    fn an_unread_network_says_why_and_a_read_one_says_its_state() {
        use crate::house::i18n::Lang;
        assert_eq!(super::unread_why(Lang::Zh, "unread", "没有这条链的节点").as_deref(), Some("没有这条链的节点"));
        assert_eq!(super::unread_why(Lang::En, "unread", "没有这条链的节点"), None);
        let named = super::unread_why(Lang::En, "unread", "E_CHAIN_WRONG:节点在链 1,所选的网在链 11155111").expect("named");
        assert!(!named.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)), "{named}");
        assert_eq!(super::unread_why(Lang::Zh, "attempt", ""), None);
    }

    #[test]
    fn each_chain_row_says_its_state_in_words_on_every_face() {
        use crate::house::i18n::Lang;
        let v = one_chain_took_the_other_did_not(false);
        for lang in [Lang::Zh, Lang::En] {
            let groups = v.groups(lang, true);
            assert_eq!(groups.len(), 1);
            for (k, c) in &groups[0].2 {
                assert!(!c.text().contains("attempt") && !k.is_empty(), "victim: a phone user reading an inner word on the rotation sheet: {k} {c:?}");
                assert_eq!(c.text(), crate::house::i18n::get_named(lang, "id.rotSt.attempt").0);
            }
        }
        assert_eq!(crate::house::i18n::get_named(Lang::Zh, "id.rotSt.attempt").0, "待办");
    }

    #[test]
    fn a_seat_this_end_does_not_send_for_blocks_the_run_and_is_said_by_seat() {
        use crate::house::i18n::Lang;
        let free = one_chain_took_the_other_did_not(false);
        assert!(!free.blocked());
        let held = RotView { refused: vec![(Seat::Seller, eravon_cli::vaultverbs::rotate::E_ROTATE_DESKTOP.to_string(), "seller 席用过(商品)".into())], ..one_chain_took_the_other_did_not(false) };
        assert!(held.blocked(), "victim: a phone buyer pressing a rotation that can only fail");
        for lang in [Lang::Zh, Lang::En] {
            let lines = held.refused_lines(lang);
            assert_eq!(lines.len(), 1);
            assert!(lines[0].starts_with(&super::seat_word(lang, Seat::Seller)), "{lines:?}");
            assert!(!lines[0].contains("E_V_"), "{lines:?}");
        }
    }
}
