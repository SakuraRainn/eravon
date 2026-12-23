use super::*;
use crate::house::shown::case::seg_state as text_state;
use crate::house::action::Action as Step;
use crate::house::paylink::Tab;

impl Win {
    pub(super) fn paylink_page(&mut self, ui: &mut egui::Ui) {
        let Some(pl) = self.shell.desk.sh.paylink.clone() else { return };
        if let Some(inner) = pl.inner.clone() {
            self.paylink_inner(ui, &pl, &inner);
            return;
        }
        match pl.tab {
            Tab::Pay => self.paylink_pay(ui, &pl),
            Tab::Import => self.paylink_import(ui, &pl),
        }
    }

    fn paylink_inner(&mut self, ui: &mut egui::Ui, pl: &crate::house::paylink::PayLink, inner: &crate::house::paylink::PlInner) {
        use super::casepages::Asked;
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(Ok(o)) = pl.verified() else { return };
        let item = if o.title.is_empty() { t(crate::house::i18n::Key::BoUntitled) } else { o.title.clone() };
        match inner {
            crate::house::paylink::PlInner::Doc(goods) => {
                let seg = pl.segment(*goods);
                let name = t(if *goods { crate::house::i18n::Key::PlSegGoods } else { crate::house::i18n::Key::GoodsDeliveryNote });
                let state = seg.as_ref().map(|s| text_state(s)).unwrap_or_default();
                let digest = seg.as_ref().filter(|s| !s.on_board).map(|s| s.hash.clone());
                let text = seg.as_ref().and_then(|s| s.text.clone());
                let asked = super::casepages::text_page(ui, &item, &format!("{name} · {state}"), *goods, text.as_deref(), digest.as_deref(), pl.checked.as_ref());
                let mut pick = false;
                if text.is_none() {
                    card::form(ui, |ui, f| {
                        pick = f.act(ui, &t(crate::house::i18n::Key::PlSegCheck), "", key::Key::new(&t(crate::house::i18n::Key::PickFile), Role::Secondary)).clicked();
                    });
                }
                let image = matches!(asked, Some(Asked::CheckImage));
                if let Some(Asked::Url(k)) = asked {
                    self.open_foreign(k);
                }
                let dropped = eravon_ui::drop::take_dropped(ui.ctx()).into_iter().next();
                let seg_file = path_answer(ui.ctx(), egui::Id::new("eravon-pl-seg-check"), pick, crate::platform::Pick::File);
                let image_file = path_answer(ui.ctx(), egui::Id::new("eravon-pl-image-check"), image, crate::platform::Pick::File);
                match (text.is_none(), seg_file.or(image_file).or(dropped)) {
                    (true, Some(p)) => self.step(Step::PlAttach, &[("path", &p)]),
                    (false, Some(p)) if *goods => self.step(Step::PdImageCheck, &[("path", &p)]),
                    _ => {}
                }
            }
            crate::house::paylink::PlInner::Lapse(a) => {
                if let Some((_, guild, Ok(ck))) = pl.lapses().into_iter().find(|(x, _, _)| x.eq_ignore_ascii_case(a)) {
                    super::casepages::lapse_page(ui, &crate::house::shown::order::label_of(&self.shell.desk.cand_names.2, a, Some(pl.cand_label(a))), guild, &ck);
                }
            }
            crate::house::paylink::PlInner::History(a) => super::history::page(ui, lang, "pl-history", a, &pl.history, self.shell.house_in_flight(crate::task::Kind::History), pl.is_candidate(a)),
        }
    }

    fn paylink_pay(&mut self, ui: &mut egui::Ui, pl: &crate::house::paylink::PayLink) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let mut link = pl.link.clone();
        let mut open = false;
        let reading = self.shell.tasks.in_flight(crate::task::Kind::PayLinkOpen) || self.shell.tasks.in_flight(crate::task::Kind::PayLink);
        if let Some(number) = pl.again_number() {
            let head = crate::house::i18n::filln(crate::house::i18n::Key::PlAgainHead, &[&number]);
            let can = pl.pay_key().is_ok() && self.shell.write_cause(self.shell.pay_write()).is_none() && !self.shell.key_busy(crate::task::Kind::PayLink, Step::PlPay);
            let mut asked = None;
            card::form(ui, |ui, f| {
                f.summary(ui, Glyph::Info, card::Tint::Blue, &head, None, "", |ui| {
                    if key::show(ui, key::Key::new(&t(crate::house::i18n::Key::PlAgainPay), Role::Primary).enabled(can).phase(self.shell.key_phase(crate::task::Kind::PayLink, Step::PlPay))).clicked() {
                        asked = Some(Step::PlPay);
                    }
                    if key::show(ui, key::Key::new(&t(crate::house::i18n::Key::PlAgainFresh), Role::Secondary)).clicked() {
                        asked = Some(Step::PlFresh);
                    }
                });
            });
            if let Some(s) = asked {
                self.step(s, &[]);
            }
        } else if let Some(said) = pl.held_said.as_ref() {
            let mut fresh = false;
            card::form(ui, |ui, f| {
                f.summary(ui, Glyph::Info, card::Tint::Warn, &t(crate::house::i18n::Key::PlHeldUnread), None, &crate::house::refusal::line(lang, &said.name, &said.detail), |ui| {
                    fresh = key::show(ui, key::Key::new(&t(crate::house::i18n::Key::PlAgainFresh), Role::Secondary)).clicked();
                });
            });
            if fresh {
                self.step(Step::PlFresh, &[]);
            }
        }
        eravon_ui::fields::card(ui, |ui, st| {
            st.field(ui, &t(crate::house::i18n::Key::PlPasteLabel), None, None, |ui, _w| {
                eravon_ui::scroll::nested(ui, egui::ScrollArea::vertical().id_salt("pl-link").max_height(eravon_ui::house::PASTE_MAX_H), |ui| {
                    input::area_hint(ui, &mut link, 2, "eravon://open?e=…");
                });
            });
            st.foot(ui, |ui| {
                let role = if pl.verified().is_some() { Role::Secondary } else { Role::Primary };
                open = key::show(ui, key::Key::new(&t(crate::house::i18n::Key::PlOpen), role).enabled(!link.trim().is_empty() && !reading).phase(if reading { key::Phase::Busy { frac: None } } else { key::Phase::Idle })).clicked();
            });
        });
        if link != pl.link {
            if let Some(x) = self.shell.desk.sh.paylink.as_mut() {
                x.link = link.clone();
            }
        }
        if open {
            self.step(Step::PlOpen, &[]);
            return;
        }
        if reading && !matches!(pl.verified(), Some(Ok(_))) {
            card::card(ui, |ui| eravon_ui::states::skeleton_lines(ui, &[eravon_ui::house::SKEL_MID, eravon_ui::house::SKEL_MID, eravon_ui::house::SKEL_SHORT]));
            return;
        }
        let o = match pl.verified() {
            None => return,
            Some(Err(s)) => {
                states::err_box(ui, "pl-open", &t(crate::house::i18n::Key::PlOpenFailed), &crate::house::refusal::line(lang, &s.name, &s.detail), &t(crate::house::i18n::Key::U3RawError), &raw_of(&s.name, &s.detail));
                if let (true, Some(chain)) = (s.name == eravon_cli::deskops::chain::E_CHAIN_NOT_ADDED, pl.chain) {
                    if card_keys(ui, |ui| key::key(ui, &t(crate::house::i18n::Key::PlAddChain), Role::Primary, true).clicked()) {
                        self.open_add_chain(chain, ui.input(|i| i.time));
                    }
                }
                return;
            }
            Some(Ok(o)) => o.clone(),
        };
        if pl.back.as_ref().is_some_and(|b| b.to.is_err()) {
            states::note_box(ui, &t(crate::house::i18n::Key::PlBackRefused));
        }
        if let Some(line) = crate::house::shown::pay::followed_line(&o, lang) {
            states::banner(ui, states::Banner::Note, &line, |_| ());
        }
        if let Some((n, full)) = &pl.old_held {
            states::banner(ui, states::Banner::Warn, &crate::house::i18n::filln(if *full { crate::house::i18n::Key::PlOldPaidFull } else { crate::house::i18n::Key::PlOldHeld }, &[n]), |_| ());
        }
        let summary = crate::house::shown::pay::steps_summary(&o, lang);
        card::section(ui, "", "", |ui| {
            card::form(ui, |ui, f| {
              let _ = f.fold(ui, "pl-steps", &t(crate::house::i18n::Key::PlSteps), &summary, |ui, f| {
                for r in crate::house::shown::pay::step_rows(&o, lang) {
                    let (title, w, code, why) = (r.title, r.word, r.code, r.why);
                    let tone = match (r.pass, r.due) {
                        (true, _) => eravon_ui::palette::Tone::Ok,
                        (false, true) => eravon_ui::palette::Tone::Grey,
                        (false, false) => eravon_ui::palette::Tone::Bad,
                    };
                    let _ = f.line(ui, None, &title, &why, false, false, c(C::Ink), |ui| {
                        let r = mark::pill(ui, &w, tone);
                        if !code.is_empty() {
                            let _ = eravon_ui::layer::tip(r, code.clone());
                        }
                    });
                }
              });
            });
        });
        let mut history_of: Option<String> = None;
        let mut seller_copied = None;
        let money = |v: &str| crate::house::coin::amount(o.chain_id, lang, v, o.decimals, &o.token, crate::house::coin::Form::Full);
        let one_only = pl.one_only(self.shell.desk.now());
        let count = pl.count_now();
        let mut count_to: Option<u64> = None;
        if pl.count_bad {
            states::note_box(ui, &t(crate::house::i18n::Key::PlCountBad));
        }
        card::section(ui, &t(crate::house::i18n::Key::GoodsBasics), "", |ui| {
            card::form(ui, |ui, f| {
                f.info(ui, &t(crate::house::i18n::Key::PlTitle), card::Show::Text(&o.title));
                f.info(ui, &t(crate::house::i18n::Key::OrdersAmount), card::Show::Text(&money(&o.amount)));
                if one_only.is_some() {
                    f.info(ui, &t(crate::house::i18n::Key::PlQuantity), card::Show::Text(&t(crate::house::i18n::Key::ErrEPAYCOUNTSTAGED)));
                } else {
                    count_to = count_line(ui, f, &t(crate::house::i18n::Key::PlQuantity), count, (&t(crate::house::i18n::Key::PlDecrease), &t(crate::house::i18n::Key::PlIncrease)));
                }
                let _ = f.row(ui, &t(crate::house::i18n::Key::GoodsT1), "", card::Value::Text(&span_text(o.t1)));
                f.info(ui, &t(crate::house::i18n::Key::GoodsT2), card::Show::Text(&span_text(o.t2)));
                f.info(ui, &t(crate::house::i18n::Key::PlSource), card::Show::Short(&o.source));
                let balance = o.balance.as_deref().map(money);
                let unread = t(crate::house::i18n::Key::SetNotRead);
                f.info(ui, &t(crate::house::i18n::Key::PlStepBalance), match &balance {
                    Some(b) => card::Show::Text(b),
                    None => card::Show::Empty(&unread),
                });
                details_row(ui, f, "pl-goods-raw", &[(&t(crate::house::i18n::Key::IdSeatAuthor), Val::mono(o.seller_key.clone())), (&t(crate::house::i18n::Key::PlSource), Val::mono(o.source.clone())), (&t(crate::house::i18n::Key::PlToken), Val::mono(o.token.clone()))]);
                seller_copied = f.info(ui, &t(crate::house::i18n::Key::IdSeatAuthor), card::Show::Short(&o.seller_key));
                if f.row(ui, &t(crate::house::i18n::Key::PlHistory), "", card::Value::Nav).clicked() {
                    history_of = Some(o.seller_key.clone());
                }
            });
        });
        tell_copied(ui.ctx(), seller_copied);
        if let Some(a) = history_of {
            self.step(Step::PlHistory, &[("a", &a)]);
        }
        if let Some(n) = count_to {
            self.step(Step::PlCount, &[("v", &n.to_string())]);
        }
        if let Some(g) = &pl.gap_now(&o, self.shell.desk.now()) {
            states::banner(ui, states::Banner::Warn, &crate::house::shown::pay::gap_line(&o, lang, g, o.chain_id, &eravon_orders::table::short(&o.source)), |_| ());
        }
        let goods = pl.segment(true);
        let delivery = pl.segment(false);
        if goods.is_some() || delivery.is_some() {
            let st = |s: &Option<crate::house::case::Segment>| s.as_ref().map(text_state).unwrap_or_default();
            let page = goods.as_ref().and_then(|g| g.text.as_deref()).and_then(|x| eravon_goods::refs::read(x).refs.page);
            match super::casepages::description_section(ui, [&st(&goods), &st(&delivery)], page.as_deref()) {
                Some(super::casepages::Asked::Text(g)) => self.step(Step::PdDoc, &[("k", if g { "goods" } else { "delivery" })]),
                Some(super::casepages::Asked::Url(k)) => self.open_foreign(k),
                _ => {}
            }
        }
        card::section(ui, &t(crate::house::i18n::Key::GoodsLadder), "", |ui| {
            card::form(ui, |ui, f| {
                for (label, say) in crate::house::shown::pay::rung_rows(&o, lang) {
                    let _ = f.row(ui, &label, "", card::Value::Text(&say));
                }
            });
        });
        if let Some(md) = &o.terms_text {
            let human = crate::house::text::human(md);
            card::card(ui, |ui| {
                if !human.trim().is_empty() {
                    desc_block(ui, &human);
                }
                eravon_ui::fold::fold(ui, "pl-terms", &t(crate::house::i18n::Key::PlTerms), |ui| states::note_box(ui, md));
            });
        }
        let mut picked: Option<usize> = None;
        let mut add_chain: Option<u64> = None;
        let seek = std::mem::take(&mut self.shell.desk.pl_seek);
        let cands_at = ui.scope(|ui| card::section(ui, &t(crate::house::i18n::Key::PlCands), "", |ui| {
            card::form(ui, |ui, f| {
                for c in &o.cands {
                    let on = pl.pick == Some(c.n);
                    let who = crate::house::shown::pay::cand_who(&self.shell.desk.cand_names.2, lang, c);
                    let crate::house::shown::pay::CandNote { note, tip, unadded } = crate::house::shown::pay::cand_note(&o, c, lang);
                    let ink = if c.choosable { eravon_ui::palette::c(C::Ink) } else { eravon_ui::palette::c(C::Ink3) };
                    let (resp, _) = f.line(ui, None, &who, &note, false, false, ink, |ui| match unadded.as_slice() {
                        [] => {
                            let _ = eravon_ui::sheetparts::radio(ui, &format!("pl-pick-{}", c.n), on);
                        }
                        [ch] => {
                            if key::key(ui, &t(crate::house::i18n::Key::PlAddChain), Role::Secondary, true).clicked() {
                                add_chain = Some(*ch);
                            }
                        }
                        many => {
                            for ch in many {
                                let label = crate::house::shown::pay::add_chain_label(lang, *ch);
                                if key::key(ui, &label, Role::Secondary, true).clicked() {
                                    add_chain = Some(*ch);
                                }
                            }
                        }
                    });
                    let resp = match tip {
                        Some(whole) => eravon_ui::layer::tip(resp, whole),
                        None => resp,
                    };
                    if c.choosable {
                        let hit = ui.interact(resp.rect, egui::Id::new(("eravon-pl-pick", c.n)), egui::Sense::click());
                        if hit.clicked() && !on {
                            picked = Some(c.n);
                        }
                        let _ = hit.on_hover_cursor(egui::CursorIcon::PointingHand);
                    }
                }
            });
        })).response;
        if seek {
            cands_at.scroll_to_me(Some(egui::Align::TOP));
            ui.ctx().request_repaint();
        }
        if let Some(n) = picked {
            self.step(Step::PlPick, &[("n", &n.to_string())]);
        }
        if let Some(ch) = add_chain {
            self.open_add_chain(ch, ui.input(|i| i.time));
            return;
        }
        let mut cand_history: Option<String> = None;
        card::section(ui, &t(crate::house::i18n::Key::PlHistory), "", |ui| {
            card::form(ui, |ui, f| {
                for c in &o.cands {
                    if f.row(ui, &c.label(), "", card::Value::Nav).clicked() {
                        cand_history = Some(c.address.clone());
                    }
                }
            });
        });
        if let Some(a) = cand_history {
            self.step(Step::PlHistory, &[("a", &a)]);
        }
        if let Some(c) = pl.pick.and_then(|n| o.cands.iter().find(|c| c.n == n)).filter(|c| c.kind == "guild") {
            card::section(ui, &t(crate::house::i18n::Key::CandsGuildLaw), "", |ui| card::card(ui, |ui| covenant_block(ui, &o, c)));
        }
        let rows: Vec<super::casepages::LapseRow> = pl
            .lapses()
            .into_iter()
            .map(|(a, guild, ck)| super::casepages::LapseRow { key: a.clone(), name: crate::house::shown::order::label_of(&self.shell.desk.cand_names.2, &a, Some(pl.cand_label(&a))), guild, clocks: ck })
            .collect();
        if let Some(who) = super::casepages::lapse_section(ui, &rows) {
            self.step(Step::LapseOpen, &[("a", &who)]);
        }
        if pl.company_on {
            self.paylink_company(ui, pl);
            return;
        }
        let mut payout = self.shell.desk.pl_payout.clone().unwrap_or_else(|| pl.payout.clone());
        let why = crate::house::shown::pay::payout_why(pl, lang);
        let refused = why.as_deref().map(|w| (pl.payout_tried.as_str(), w));
        let save = payout_card(ui, &mut payout, &pl.payout, refused, &t(crate::house::i18n::Key::PlPayout), &t(crate::house::i18n::Key::PlPayoutSave));
        self.shell.desk.pl_payout = (payout != pl.payout).then(|| payout.clone());
        if save {
            self.step(Step::PlPayout, &[("a", &payout)]);
        }
        let again = pl.again().is_some();
        let key = pl.pay_key();
        let can = self.write_banner(ui, self.shell.pay_write());
        let mut go = false;
        let why = crate::house::shown::pay::pay_why(pl, lang);
        let mut back_press = false;
        let mut go_order: Option<String> = None;
        let mut way: Option<crate::house::flows::KeyView> = None;
        let paying = self.shell.key_busy(crate::task::Kind::PayLink, Step::PlPay);
        let running = paying && one_only.is_none() && pl.count_now() > 1;
        let batch = pl.batch.clone().filter(|b| b.n > 1 && !running);
        let (mut stop_press, mut more, mut copy_all) = (false, None, None);
        if running {
            card::card(ui, |ui| {
                let k = self.shell.desk.pay_order.load(std::sync::atomic::Ordering::SeqCst) + 1;
                states::okline(ui, mark::Mark::Busy, &crate::house::i18n::filln(crate::house::i18n::Key::PlOrderKN, &[&k.to_string(), &pl.count_now().to_string()]));
                if self.shell.desk.pay_halt.load(std::sync::atomic::Ordering::SeqCst) {
                    states::hint(ui, &t(crate::house::i18n::Key::PlStopping));
                } else {
                    stop_press = card_keys(ui, |ui| key::key(ui, &t(crate::house::i18n::Key::PlStop), Role::Secondary, true).clicked());
                }
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
        }
        if let Some(b) = &batch {
            card::card(ui, |ui| {
                if let Some(sh) = &b.short {
                    let (head, line) = if sh.fee { (crate::house::i18n::Key::PlShortFee, crate::house::i18n::Key::PlShortFeeN) } else { (crate::house::i18n::Key::PlShortBalance, crate::house::i18n::Key::PlShortBalanceN) };
                    states::hint_ex(ui, &t(head), true);
                    states::hint(ui, &crate::house::i18n::filln(line, &[&b.n.to_string(), &sh.need, &sh.gap]));
                    states::hint(ui, &crate::house::i18n::filln(crate::house::i18n::Key::PlCoversN, &[&sh.covers.to_string()]));
                    return;
                }
                if paying {
                    let k = (b.placed() + self.shell.desk.pay_order.load(std::sync::atomic::Ordering::SeqCst) + 1).min(b.n);
                    states::okline(ui, mark::Mark::Busy, &crate::house::i18n::filln(crate::house::i18n::Key::PlOrderKN, &[&k.to_string(), &b.n.to_string()]));
                    if b.stopping {
                        states::hint(ui, &t(crate::house::i18n::Key::PlStopping));
                    } else {
                        stop_press = card_keys(ui, |ui| key::key(ui, &t(crate::house::i18n::Key::PlStop), Role::Secondary, true).clicked());
                    }
                    return;
                }
                let (placed, left) = (b.placed(), b.left());
                if b.done() {
                    states::okline(ui, mark::Mark::Ok, &crate::house::i18n::filln(crate::house::i18n::Key::PlAllPaidN, &[&b.n.to_string()]));
                } else {
                    states::okline(ui, mark::Mark::Warn, &crate::house::i18n::filln(crate::house::i18n::Key::PlPlacedN, &[&placed.to_string(), &b.n.to_string()]));
                    if let Some(s) = &b.stopped {
                        let why = if s.name == "stopped" { t(crate::house::i18n::Key::PlBatchStopped) } else { crate::house::refusal::line(lang, &s.name, &s.detail) };
                        states::hint(ui, &why);
                    }
                }
                for r in &b.rows {
                    states::hint(ui, &format!("{} · {}", eravon_orders::table::short(&r.instance), crate::house::shown::pay::row_word(r, lang)));
                }
                let receipts = b.receipts();
                if pl.back_sent.as_ref().is_some_and(|x| x.url.is_empty()) {
                    states::hint_ex(ui, &t(crate::house::i18n::Key::PlBackTooLong), true);
                    states::hint(ui, &t(crate::house::i18n::Key::PlBackTooLongNext));
                }
                card_keys(ui, |ui| {
                    if left > 0 && one_only.is_none() && key::key(ui, &crate::house::i18n::filln(crate::house::i18n::Key::PlMoreN, &[&left.to_string()]), Role::Primary, true).clicked() {
                        more = Some(left);
                    }
                    if let Some(rc) = &receipts {
                        if (pl.back_sent.is_none() || pl.back_sent.as_ref().is_some_and(|x| x.url.is_empty())) && key::key(ui, &t(crate::house::i18n::Key::PlCopyAll), Role::Secondary, true).clicked() {
                            copy_all = Some(rc.clone());
                        }
                    }
                    false
                });
            });
        }
        if stop_press {
            self.step(Step::PlStop, &[]);
        }
        if let Some(n) = more {
            self.step(Step::PlCount, &[("v", &n.to_string())]);
            self.shell.desk.pl_confirm = true;
        }
        if let Some(rc) = copy_all {
            ui.ctx().copy_text(rc.clone());
            tell_copied(ui.ctx(), Some(rc));
        }
        let landed = ui.scope(|ui| match &pl.paid {
            Some(Ok(_)) if batch.is_some() => {}
            Some(Ok(p)) => card::card(ui, |ui| {
                use crate::house::shown::pay::Paid;
                match crate::house::shown::pay::paid_line(p, &o, lang) {
                    Paid::Ok(line) => {
                        states::okline(ui, mark::Mark::Ok, &line);
                        eravon_ui::fold::fold(ui, "pl-paid-raw", &t(crate::house::i18n::Key::ToastDetail), |ui| {
                            kv::kv(ui, &[(&t(crate::house::i18n::Key::SetContractAddr), kv::Val::Mono(p.instance.clone())), (&t(crate::house::i18n::Key::WlHash), kv::Val::Mono(p.open_tx.clone()))]);
                        });
                    }
                    Paid::Hint(line, false) => states::hint(ui, &line),
                    Paid::Hint(line, true) => states::hint_ex(ui, &line, true),
                    Paid::GoOrder(line, instance) => {
                        states::hint_ex(ui, &line, true);
                        if card_keys(ui, |ui| key::key(ui, &t(crate::house::i18n::Key::HomeGoOrder), Role::Secondary, true).clicked()) {
                            go_order = Some(instance);
                        }
                    }
                    Paid::Said(s) => said_hint(ui, "pl-paid-locked", lang, &s.name, &s.detail, true),
                    Paid::Quiet => {}
                }
                if let Some((shown, going)) = pl.back_key() {
                    if going {
                        states::hint(ui, &crate::house::i18n::filln(crate::house::i18n::Key::PlBacking, &[shown]));
                    }
                    back_press = card_keys(ui, |ui| key::key(ui, &crate::house::i18n::filln(crate::house::i18n::Key::PlBackKey, &[shown]), Role::Primary, true).clicked());
                }
            }),
            Some(Err(s)) => {
                states::err_box(ui, "pl-pay", &t(crate::house::i18n::Key::PlPayFailed), &crate::house::refusal::line(lang, &s.name, &s.detail), &t(crate::house::i18n::Key::U3RawError), &raw_of(&s.name, &s.detail));
                way = fee_way(ui, &self.shell, &s.detail);
            }
            None => {}
        });
        self.way_step(way);
        if pl.paid.is_some() && pl.paid_gen != self.shell.desk.pl_paid_seen {
            self.shell.desk.pl_paid_seen = pl.paid_gen;
            landed.response.scroll_to_me(Some(egui::Align::Center));
        }
        let mut seek_next = false;
        eravon_ui::formparts::page_bar(ui, |ui| {
            let lit = key.is_ok() && can && !self.shell.key_busy(crate::task::Kind::PayLink, Step::PlPay);
            let r = key::show(ui, key::Key::new(&t(crate::house::shown::pay::pay_word(pl)), Role::Primary).enabled(lit && !again).phase(self.shell.key_phase(crate::task::Kind::PayLink, Step::PlPay)).why(&why));
            go = r.clicked();
            seek_next = !lit && pl.pick.is_none() && ui.input(|i| i.pointer.primary_released() && i.pointer.interact_pos().is_some_and(|p| r.rect.contains(p)));
        });
        if seek_next {
            self.shell.desk.pl_seek = true;
            ui.ctx().request_repaint();
        }
        if go && key.is_ok() && can {
            self.shell.desk.pl_confirm = true;
        }
        if back_press {
            self.step(Step::PlBack, &[]);
        }
        if let Some(i) = go_order {
            self.step(Step::HomeOrder, &[("i", &i)]);
        }
        let back_to = pl.back.as_ref().and_then(|b| b.to.as_ref().ok()).map(|b| b.shown.clone());
        if self.shell.desk.pl_confirm && self.pay_card(ui.ctx(), &o, &t(crate::house::shown::pay::pay_word(pl)), back_to.as_deref()) {
            self.step(Step::PlPay, &[]);
        }
    }

    fn paylink_company(&mut self, ui: &mut egui::Ui, pl: &crate::house::paylink::PayLink) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let form = pl.form_of();
        let mut way: Option<crate::house::flows::KeyView> = None;
        let mut chose: Option<eravon_pay::company::Form> = None;
        card::section(ui, &t(crate::house::i18n::Key::SetCompanyMode), "", |ui| card::card(ui, |ui| {
            let at = match form {
                Some(eravon_pay::company::Form::Direct) => 1,
                _ => 0,
            };
            let words = [t(crate::house::i18n::Key::PlFormRegistered), t(crate::house::i18n::Key::PlFormDirect)];
            let cells: Vec<eravon_ui::seg::Cell> = words.iter().map(|w| eravon_ui::seg::Cell { text: w, count: None }).collect();
            if let Some(i) = eravon_ui::seg::seg(ui, "pl-form", &cells, at) {
                chose = Some(if i == 1 { eravon_pay::company::Form::Direct } else { eravon_pay::company::Form::Registered });
            }
        }));
        if let Some(f) = chose {
            self.step(Step::PlForm, &[("v", f.name())]);
        }
        let key = pl.pay_key();
        let can = self.write_banner(ui, crate::house::shell::Write::Local);
        let mut go = false;
        card::card(ui, |ui| {
            keys_row(ui, |ui| {
                go = key::key(ui, &t(crate::house::i18n::Key::OrdersCompanyExportKey), Role::Primary, key.is_ok() && can).clicked();
            });
            if let Err(why) = key {
                states::hint(ui, &crate::house::i18n::library(lang, why));
            }
        });
        if go && key.is_ok() {
            self.shell.desk.pl_confirm = true;
        }
        let opened = pl.verified().as_ref().and_then(|x| x.as_ref().ok()).cloned();
        if let Some(o) = opened {
            if self.shell.desk.pl_confirm && self.pay_card(ui.ctx(), &o, &t(crate::house::i18n::Key::OrdersCompanyExportKey), None) {
                self.step(Step::PlPay, &[]);
            }
        }
        let mut open = false;
        match &pl.company {
            Some(Ok(v)) => card::card(ui, |ui| {
                eravon_ui::states::okline(ui, eravon_ui::mark::Mark::Ok, &format!("{} · {}", t(crate::house::i18n::Key::PlCompanyExported), eravon_ui::width::file_name(&v.path)));
                for (i, line) in v.face.iter().enumerate() {
                    states::hint_ex(ui, &super::split_raw(line).0, v.time_short && i + 1 == v.face.len());
                }
                paint::text(ui, &t(crate::house::i18n::Key::PlCompanyReceipt), eravon_ui::tokens::Type::Note, c(C::Ink2));
                states::note_box(ui, &v.receipt);
                if key::key(ui, &t(crate::house::i18n::Key::PlCopyReceipt), Role::Secondary, !v.receipt.is_empty()).clicked() {
                    ui.ctx().copy_text(v.receipt.clone());
                    tell_copied(ui.ctx(), Some(v.receipt.clone()));
                }
                eravon_ui::fold::fold(ui, "pl-company-raw", &t(crate::house::i18n::Key::ToastDetail), |ui| {
                    kv::kv(ui, &[(&t(crate::house::i18n::Key::PlCompanyExportedAt), kv::Val::Mono(v.path.clone())), (&t(crate::house::i18n::Key::PlOrderFile), kv::Val::Mono(v.order_file.clone())), (&t(crate::house::i18n::Key::SetContractAddr), kv::Val::Mono(v.instance.clone()))]);
                });
                if v.form == eravon_pay::company::Form::Registered.name() {
                    card_keys(ui, |ui| {
                        open = key::key(ui, &t(crate::house::i18n::Key::PlCompanyOpen), Role::Secondary, true).clicked();
                    });
                }
            }),
            Some(Err(s)) => {
                states::err_box(ui, "pl-company", &t(crate::house::i18n::Key::PlPayFailed), &crate::house::refusal::line(lang, &s.name, &s.detail), &t(crate::house::i18n::Key::U3RawError), &raw_of(&s.name, &s.detail));
                way = way.or(fee_way(ui, &self.shell, &s.detail));
            }
            None => {}
        }
        if let Some(Err(s)) = &pl.paid {
            states::err_box(ui, "pl-company-fork", &t(crate::house::i18n::Key::PlPayFailed), &crate::house::refusal::line(lang, &s.name, &s.detail), &t(crate::house::i18n::Key::U3RawError), &raw_of(&s.name, &s.detail));
            way = way.or(fee_way(ui, &self.shell, &s.detail));
        }
        match &pl.co_open {
            Some(Ok(tx)) => card::card(ui, |ui| {
                eravon_ui::states::okline(ui, eravon_ui::mark::Mark::Ok, &t(crate::house::i18n::Key::OrdersSentDeploy));
                eravon_ui::fold::fold(ui, "pl-co-open-raw", &t(crate::house::i18n::Key::ToastDetail), |ui| ui.add(egui::Label::new(egui::RichText::new(tx).font(eravon_ui::tokens::Type::Mono.font()).color(c(C::Ink2))).selectable(true).wrap()));
            }),
            Some(Err(s)) => {
                states::err_box(ui, "pl-company-open", &t(crate::house::i18n::Key::PlPayFailed), &crate::house::refusal::line(lang, &s.name, &s.detail), &t(crate::house::i18n::Key::U3RawError), &raw_of(&s.name, &s.detail));
                way = way.or(fee_way(ui, &self.shell, &s.detail));
            }
            None => {}
        }
        if open {
            self.step(Step::PlCompanyOpen, &[]);
        }
        self.way_step(way);
    }

    fn paylink_import(&mut self, ui: &mut egui::Ui, pl: &crate::house::paylink::PayLink) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let i = &pl.import;
        let mut changed = false;
        eravon_ui::fields::card(ui, |ui, st| {
            let chosen = i.file.as_ref().map(|(p, bytes)| (p.as_str(), bytes.len() as u64));
            let d = super::pick_zone(ui, "pl-drop", &t(crate::house::i18n::Key::PlDropTitle), &t(crate::house::i18n::Key::DropClickFile), chosen, lang);
            if d.clicked {
                crate::house::platform::dialog_starts_in(&i.at);
            }
            if let Some(p) = self.drop_or_pick(&ui.ctx().clone(), "pl-drop", &d, crate::platform::Pick::File, self.ux.now) {
                self.step(Step::PlFile, &[("path", &p)]);
                changed = true;
            }
            if let Some(s) = &i.said {
                said_hint(ui, "paylink-said-1", lang, &s.name, &s.detail, s.tone == crate::house::seller::Tone::Bad);
            }
            let ready = i.file.is_some();
            let go = st.foot(ui, |ui| key::key(ui, &t(crate::house::i18n::Key::SetImport), Role::Primary, ready).clicked());
            if go && ready {
                self.step(Step::PlImport, &[]);
                changed = true;
            }
        });
        if changed {
            self.shell.refresh_addr();
        }
    }
}



fn payout_card(ui: &mut egui::Ui, payout: &mut String, accepted: &str, refused: Option<(&str, &str)>, name: &str, use_it: &str) -> bool {
    let held = refused.filter(|(tried, _)| payout.as_str() == *tried);
    let why = held.map(|(_, w)| w).filter(|_| !payout.trim().is_empty());
    let mut save = false;
    eravon_ui::fields::card(ui, |ui, st| {
        let line = name_line(ui);
        let cell = st.field(ui, name, None, None, |ui, w| {
            let changed = payout.as_str() != accepted || refused.is_some();
            let look = eravon_ui::fields::Look { mono: true, bad: held.is_some(), ..eravon_ui::fields::Look::default() };
            let (cell, hit) = eravon_ui::fields::joined(ui, payout, "0x…", w, look, changed.then_some(|ui: &mut egui::Ui| eravon_ui::fields::inner_key(ui, use_it, None)));
            save = hit.is_some_and(|r| r.clicked());
            cell
        });
        if let Some(w) = why {
            field_why(ui, line, name, w, cell);
        }
    });
    save
}

fn covenant_block(ui: &mut egui::Ui, o: &crate::house::paylink::Opened, c: &crate::house::paylink::Cand) {
    let lang = crate::lang::lang();
    if let Some(rows) = crate::house::shown::pay::covenant_rows(o, c, lang) {
        let refs: Vec<(&str, kv::Val)> = rows.iter().map(|(k, v)| (k.as_str(), kv::Val::Text(v.clone()))).collect();
        kv::kv(ui, &refs);
    }
    match &c.covenant {
        Some(Ok(text)) => {
            desc_block(ui, text);
        }
        Some(Err(why)) => states::hint_ex(ui, &crate::house::shown::pay::covenant_unread(lang, why), true),
        None => eravon_ui::states::skeleton_lines(ui, &eravon_ui::house::SKELETON_TWO),
    }
}


impl Win {
    fn pay_card(&mut self, ctx: &egui::Context, o: &crate::house::paylink::Opened, go_word: &str, back_to: Option<&str>) -> bool {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let money_tip = |v: &str| crate::house::coin::amount_tip(o.chain_id, lang, v, o.decimals, &o.token);
        let full = crate::house::coin::amount(o.chain_id, lang, &o.amount, o.decimals, &o.token, crate::house::coin::Form::Full);
        let pl = self.shell.desk.sh.paylink.clone().unwrap_or_default();
        let n = if pl.one_only(self.shell.desk.now()).is_some() { pl.count_now().min(1) } else { pl.count_now() };
        let chosen = crate::house::shown::pay::chosen(&pl, o);
        let missing = crate::house::shown::pay::missing_segments(&pl, o, lang);
        let pick = chosen.as_ref().map(|c| crate::house::shown::pay::cand_who(&self.shell.desk.cand_names.2, lang, c)).unwrap_or_default();
        let lapse = chosen.as_ref().map(|c| crate::house::shown::pay::lapse_of(&pl, c)).unwrap_or_default();
        let fees: Vec<(String, kv::Val)> = chosen.as_ref().map_or_else(Vec::new, |c| {
            crate::house::shown::pay::fee_rows(o, c, lang)
                .into_iter()
                .enumerate()
                .map(|(i, (k, (shown, whole)))| (k, if c.lf.is_empty() && i == 1 { kv::Val::Text(shown) } else { kv::Val::Amount(eravon_ui::layer::Amount::new(shown, whole)) }))
                .collect()
        });
        let (t_title, t_t1, t_pick, t_lapse, t_source) = (t(crate::house::i18n::Key::PlTitle), t(crate::house::i18n::Key::GoodsT1), t(crate::house::i18n::Key::PlPickedCand), t(crate::house::i18n::Key::CandsQLapse), t(crate::house::i18n::Key::PlSource));
        let (_, go, back) = Self::sheet_with(ctx, "pl-pay-card", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, go_word, "");
            ui.add_space(eravon_ui::metrics::CARD_GAP);
            let amount_word = t(crate::house::i18n::Key::OrdersAmount);
            let (q_word, per_word, total_word) = (t(crate::house::i18n::Key::PlQuantity), t(crate::house::i18n::Key::PlPerOrder), t(crate::house::i18n::Key::TrTotal));
            let total = eravon_pay::pay::times(&eravon_terms::u256::U256::from_dec(&o.amount).unwrap_or(eravon_terms::u256::U256::ZERO), n).to_dec();
            let mut head: Vec<(&str, kv::Val)> = vec![(&t_title, kv::Val::Text(o.title.clone()))];
            if n > 1 {
                head.push((&q_word, kv::Val::Text(n.to_string())));
                head.push((&per_word, kv::Val::Amount(money_tip(&o.amount))));
                head.push((&total_word, kv::Val::Amount(money_tip(&total))));
            } else {
                head.push((&amount_word, kv::Val::Amount(money_tip(&total))));
            }
            head.extend([
                (t_t1.as_str(), kv::Val::Text(crate::house::shown::pay::term_line(o, lang))),
                (t_pick.as_str(), kv::Val::Text(pick.clone())),
                (t_lapse.as_str(), kv::Val::Text(lapse.clone())),
                (t_source.as_str(), kv::Val::Text(eravon_orders::table::short(&o.source))),
            ]);
            kv::kv(ui, &head);
            let per = t(crate::house::i18n::Key::PlPerOrder);
            let fees: Vec<(String, kv::Val)> = fees.iter().map(|(k, v)| (if n > 1 { format!("{k} · {per}") } else { k.clone() }, v.clone())).collect();
            let refs: Vec<(&str, kv::Val)> = fees.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
            kv::kv(ui, &refs);
            if let Some(to) = back_to {
                kv::kv(ui, &[(&t(if n > 1 { crate::house::i18n::Key::PlBackAll } else { crate::house::i18n::Key::PlBackRow }), kv::Val::Text(to.to_string()))]);
            }
            if n > 1 {
                states::note_box(ui, &crate::house::i18n::filln(crate::house::i18n::Key::PlSeparateN, &[&n.to_string()]));
            }
            for name in &missing {
                states::note_box(ui, &crate::house::i18n::filln(crate::house::i18n::Key::PlSegWithout, &[name]));
            }
            if let Some(c) = chosen.as_ref().filter(|c| c.kind == "guild") {
                eravon_ui::fold::fold(ui, "pl-pay-card-covenant", &t(crate::house::i18n::Key::CandsGuildLaw), |ui| covenant_block(ui, o, c));
            }
            eravon_ui::fold::fold(ui, "pl-pay-card-raw", &t(crate::house::i18n::Key::ToastDetail), |ui| {
                kv::kv(ui, &[(&t(crate::house::i18n::Key::OrdersAmount), kv::Val::Mono(full.clone())), (&t(crate::house::i18n::Key::AmtRaw), kv::Val::Mono(o.amount.clone())), (&t(crate::house::i18n::Key::IdSeatAuthor), kv::Val::Mono(o.seller_key.clone())), (&t(crate::house::i18n::Key::PlSource), kv::Val::Mono(o.source.clone()))]);
            });
            Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((go_word, Role::Commit, true)));
        });
        if go || back {
            self.shell.desk.pl_confirm = false;
        }
        go
    }
}

fn count_line(ui: &mut egui::Ui, f: &mut card::Form, title: &str, count: u64, tips: (&str, &str)) -> Option<u64> {
    controls_line(ui, f, title, |ui| {
        let from_right = ui.layout().prefer_right_to_left();
        let less = |ui: &mut egui::Ui| eravon_ui::layer::tip(key::key(ui, "−", Role::Secondary, count > 1), tips.0).clicked();
        let more = |ui: &mut egui::Ui| eravon_ui::layer::tip(key::key(ui, "+", Role::Secondary, count < eravon_literals::literals::COUNT_MAX), tips.1).clicked();
        let (down, up) = if from_right {
            let up = more(ui);
            ui.label(egui::RichText::new(count.to_string()).monospace());
            (less(ui), up)
        } else {
            let down = less(ui);
            ui.label(egui::RichText::new(count.to_string()).monospace());
            (down, more(ui))
        };
        match (down, up) {
            (true, _) => Some(count - 1),
            (_, true) => Some(count + 1),
            _ => None,
        }
    })
}

#[cfg(test)]
mod count_line_tests {
    use super::*;

    #[test]
    fn the_count_and_its_keys_sit_on_the_line_of_their_name_and_inside_its_row() {
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(crate::window::W, crate::window::H));
        let mut out = None;
        let mut bottoms = (0.0_f32, 0.0_f32);
        for _ in 0..2 {
            out = Some(ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |root| {
                egui::CentralPanel::default().show_inside(root, |ui| {
                    card::form(ui, |ui, f| {
                        f.info(ui, "Amount", card::Show::Text("10 USDC"));
                        let top = ui.cursor().min.y;
                        let _ = count_line(ui, f, "Quantity", 7, ("less", "more"));
                        bottoms = (top, ui.cursor().min.y);
                        f.info(ui, "Term", card::Show::Text("14 days"));
                    });
                });
            }));
        }
        let texts = crate::window::faces::texts_of(&out.expect("a frame was drawn"));
        let at = |w: &str| texts.iter().find(|d| d.text == w).unwrap_or_else(|| panic!("{w} is drawn: {:?}", texts.iter().map(|d| (&d.text, d.rect)).collect::<Vec<_>>())).rect;
        let name = at("Quantity");
        let slack = eravon_ui::tokens::Type::Note.line() - eravon_ui::tokens::Type::Small.line();
        for w in ["7", "−", "+"] {
            let r = at(w);
            assert!((r.center().y - name.center().y).abs() <= slack, "victim: a buyer who reads the count a step below its name ({w}: {r:?} against {name:?})");
            assert!(r.top() >= bottoms.0 && r.bottom() <= bottoms.1, "{w} stays inside its row ({r:?} in {bottoms:?})");
        }
        assert!(at("Term").top() >= bottoms.1, "the next row starts below the keys");
    }
}

#[cfg(test)]
mod refund_cell {
    use super::*;

    const NAME: &str = "Refund address";
    const KEY: &str = "Use this address";
    const WHY: &str = "0x12 is not forty hexadecimal digits";
    const TAKEN: &str = "0x00000000000000000000000000000000000000aa";

    struct Read {
        foot: f32,
        rung: bool,
        texts: Vec<crate::window::faces::Drawn>,
    }

    fn rung_in(s: &egui::Shape, bad: egui::Color32) -> bool {
        match s {
            egui::Shape::Vec(v) => v.iter().any(|x| rung_in(x, bad)),
            egui::Shape::Rect(r) => r.stroke.color == bad && r.stroke.width > f32::default(),
            _ => false,
        }
    }

    fn read(width: f32, cell: &str, refused: Option<(&str, &str)>) -> Read {
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, crate::window::H));
        let (mut foot, mut bad) = (f32::default(), None);
        let mut out = None;
        for _ in 0..2 {
            let mut text = cell.to_string();
            out = Some(ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |root| {
                egui::CentralPanel::default().show_inside(root, |ui| {
                    let _ = payout_card(ui, &mut text, TAKEN, refused, NAME, KEY);
                    foot = ui.cursor().min.y;
                    bad = Some(c(C::Bad));
                });
            }));
        }
        let out = out.expect("a frame was drawn");
        let bad = bad.expect("the frame read the warning colour");
        Read { foot, rung: out.shapes.iter().any(|cl| rung_in(&cl.shape, bad)), texts: crate::window::faces::texts_of(&out) }
    }

    fn slack() -> f32 {
        Type::Note.line() - Type::Small.line()
    }

    fn wide() -> f32 {
        crate::window::W
    }

    fn narrow() -> f32 {
        crate::window::W / f32::from(3u8)
    }

    fn named(r: &Read) -> &crate::window::faces::Drawn {
        r.texts.iter().find(|d| d.text == NAME).expect("the field's name is drawn")
    }

    #[test]
    fn a_refused_address_rings_the_cell_and_says_why_on_the_names_line() {
        let plain = read(wide(), TAKEN, None);
        let said = read(wide(), "0x12", Some(("0x12", WHY)));
        let empty = read(wide(), "", Some(("", WHY)));
        assert_eq!(plain.foot, said.foot, "the card is as tall with a reason as without");
        assert_eq!(plain.foot, empty.foot, "and with an empty cell refused");
        assert!(!plain.rung, "no ring without a refusal");
        assert!(said.rung && empty.rung, "a refused cell is rung, filled or empty");
        let why = said.texts.iter().find(|d| d.text == WHY).expect("the reason is drawn whole where it fits");
        let name = named(&said);
        assert_eq!(why.rows, 1);
        assert!((why.rect.center().y - name.rect.center().y).abs() <= slack(), "on the name's line: {:?} against {:?}", why.rect, name.rect);
        assert!(why.rect.left() > name.rect.right(), "after the name");
        let cell = said.texts.iter().find(|d| d.text == "0x12").expect("the cell's words are drawn");
        assert!(said.texts.iter().all(|d| d.rect.top() < cell.rect.bottom() + tk::S3), "nothing is drawn under the cell: {:?}", said.texts.iter().map(|d| (&d.text, d.rect)).collect::<Vec<_>>());
    }

    #[test]
    fn an_empty_cell_is_rung_without_words_and_an_edit_takes_both_away() {
        let empty = read(wide(), "", Some(("", WHY)));
        assert!(empty.rung);
        assert!(empty.texts.iter().all(|d| !d.text.contains("forty")), "no reason over an empty cell");
        let edited = read(wide(), "0x123", Some(("0x12", WHY)));
        assert!(!edited.rung, "the cell no longer holds what was refused");
        assert!(edited.texts.iter().all(|d| !d.text.contains("forty")));
        assert!(edited.texts.iter().any(|d| d.text == KEY), "the key stands to take the address again");
        assert!(read(wide(), TAKEN, Some(("0x12", WHY))).texts.iter().any(|d| d.text == KEY), "and with the accepted address back in the cell, to clear the refusal");
        assert!(read(wide(), TAKEN, None).texts.iter().all(|d| d.text != KEY), "no key while there is nothing to take");
    }

    #[test]
    fn a_long_reason_is_cut_short_on_its_line() {
        let long = "this address is not forty hexadecimal digits and its checksum does not read either, write it again";
        let plain = read(narrow(), TAKEN, None);
        let said = read(narrow(), "0x12", Some(("0x12", long)));
        assert_eq!(plain.foot, said.foot);
        let name = named(&said);
        let cut = said.texts.iter().find(|d| d.text.ends_with('…') && long.starts_with(d.text.trim_end_matches('…'))).expect("the reason is cut with an ellipsis");
        assert_eq!(cut.rows, 1);
        assert!(cut.rect.left() > name.rect.right(), "it does not run over the name");
        assert!((cut.rect.center().y - name.rect.center().y).abs() <= slack());
    }
}

impl Win {
    pub(in crate::window) fn open_add_chain(&mut self, chain: u64, now: f64) {
        self.go(crate::nav::Place::Settings(crate::nav::Section::Network), now);
        let mut cells = eravon_vault::chains::blank_cells();
        if let Some(c) = cells.get_mut(eravon_vault::chains::CELL_CHAIN) {
            *c = chain.to_string();
        }
        self.chain_sheet_open(Some(cells));
    }
}
