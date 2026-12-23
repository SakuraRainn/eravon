use super::*;
use crate::house::action::Action as Step;
use crate::house::buyer_orders::Tab;
use eravon_literals::json::Out;

use crate::house::shown::order::{judge_named, pick};

const TRAIL_SHARE: f32 = 0.62;


pub(super) fn buyer_list_cols(heads: &[String; 7], no: table::Col, co_col: bool) -> Vec<table::Column<'_>> {
    let auto = |min: f32| table::Col::Auto { min, max: f32::MAX };
    let mut cols = vec![
        table::col(&heads[6], no),
        table::col(&heads[0], super::who_col(eravon_ui::house::COL_WHO)),
        table::col(&heads[1], eravon_ui::house::REST),
        table::col_c(&heads[2], table::Col::Px(eravon_ui::house::COL_DEADLINE)),
        table::col_c(&heads[5], super::STATE_COL),
        table::col_r(&heads[3], auto(eravon_ui::house::COL_AMOUNT)),
    ];
    if co_col {
        cols.push(table::col_r(&heads[4], auto(eravon_ui::house::COL_AMOUNT)));
    }
    cols.push(table::CHEV);
    cols
}
impl Win {
    pub(super) fn buyer_orders_page(&mut self, ui: &mut egui::Ui) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let me = self.shell.desk.addr.clone();
        if self.shell.bo_waiting() {
            Self::home_skeleton(ui, 0);
            return;
        }
        let Some(b) = self.shell.desk.sh.buyer_orders.clone().filter(|b| b.fresh_for(&me)) else {
            self.shell.ensure(crate::house::run::Due::Bo);
            Self::home_skeleton(ui, 0);
            return;
        };
        if let Some(s) = b.said_here() {
            self.said_box(ui, "bo-said", s, "");
        }
        if let Some(o) = &b.open {
            self.buyer_order_detail(ui, &b, o);
            return;
        }
        if let (Some(Ok(_)), Some(u)) = (&b.rows, &b.unscanned) {
            states::err_box(ui, "bo-unscanned", &t(crate::house::i18n::Key::OrdersScanRefused), &t(crate::house::sync::unsynced_next(u)), &t(crate::house::i18n::Key::U3RawError), &raw_of(&u.name, &u.detail));
        }
        match &b.rows {
            None => Self::home_skeleton(ui, 0),
            Some(Err(s)) => states::err_box(ui, "bo-list", &t(crate::house::i18n::Key::BoListFailed), &t(crate::house::sync::unsynced_next(s)), &t(crate::house::i18n::Key::U3RawError), &raw_of(&s.name, &s.detail)),
            Some(Ok(_)) => {
                let (mut q, mut from, mut to) = (b.q.clone(), b.from.clone(), b.to.clone());
                let w = ui.available_width();
                let (line, _) = ui.allocate_exact_size(egui::vec2(w, eravon_ui::metrics::INPUT_H), egui::Sense::hover());
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(line).layout(egui::Layout::left_to_right(egui::Align::Center)));
                child.spacing_mut().item_spacing.x = eravon_ui::metrics::S2;
                let qw = eravon_ui::house::search_beside_dates(w);
                input::search(&mut child, &mut q, &t(crate::house::i18n::Key::BoSearchHint), qw);
                super::date_box(&mut child, "bo-from", &mut from, &t(crate::house::i18n::Key::DateFrom), crate::house::desk::wall_now());
                super::date_box(&mut child, "bo-to", &mut to, &t(crate::house::i18n::Key::DateTo), crate::house::desk::wall_now());
                if (q.as_str(), from.as_str(), to.as_str()) != (b.q.as_str(), b.from.as_str(), b.to.as_str()) {
                    self.step(Step::BoSearch, &[("q", &q), ("from", &from), ("to", &to)]);
                }
                if let Some(e) = self.shell.desk.sh.buyer_orders.as_ref().and_then(|x| x.search_said()) {
                    said_hint(ui, "buyer_orders-said-1", lang, &e.name, &e.detail, true);
                }
                let shown = self.shell.desk.sh.buyer_orders.clone().unwrap_or_default();
                let rows = shown.shown();
                let mut open: Option<String> = None;
                let co_col = rows.iter().any(|r| r.lf_gap.is_some());
                let heads = [t(crate::house::i18n::Key::IdSeatAuthor), t(crate::house::i18n::Key::PlTitle), t(crate::house::i18n::Key::OrdersColDeadline), t(crate::house::i18n::Key::OrdersAmount), t(crate::house::i18n::Key::BoColLfGap), t(crate::house::i18n::Key::SetZkState), t(crate::house::i18n::Key::OrdersColNo)];
                let tip = |v: &str, r: &crate::house::buyer_orders::BRow| crate::house::coin::amount_tip(r.row.chain_id, lang, v, r.row.decimals, &r.row.token);
                let cols_of = |lean: bool| buyer_list_cols(&heads, super::number_col(ui, rows.iter().map(|r| super::no_shown(lean, &r.row.number))), co_col);
                let row_of = |lean: bool, i: usize| {
                        let r = &rows[i];
                        let name = crate::house::shown::bo::list_name(r, lang);
                        let (say, shade) = crate::house::shown::order::row_pill(r, lang, crate::house::shown::order::Past::Said);
                        let tone = super::tone(shade);
                        let mut cells = vec![
                            table::Cell::Mono(super::no_shown(lean, &r.row.number)),
                            super::party_cell(&r.row.label, &r.seller),
                            table::Cell::Text(name),
                            table::Cell::Mono(super::day_or(r.row.deadline)),
                            table::Cell::Pill(say, tone),
                            table::Cell::Amount(tip(&r.row.amount, r)),
                        ];
                        if co_col {
                            cells.push(match &r.lf_gap {
                                Some(Ok(g)) => table::Cell::Amount(tip(g, r)),
                                Some(Err(_)) => table::Cell::Text(t(crate::house::i18n::Key::SetNotRead)),
                                None => table::Cell::Text("·".into()),
                            });
                        }
                        cells.push(table::Cell::Chev);
                        table::Row { cells, click: true, gone: false, on: false }
                };
                let lean = super::squeezed(ui, "bo-list", self.shell.desk.rows_gen, &cols_of(false), rows.len(), |i| row_of(false, i));
                let cols = cols_of(lean);
                let none = t(crate::house::i18n::Key::OrdersNone);
                if let Some(i) = (!self.none_yet(ui, crate::task::Kind::Bo, rows.len())).then(|| table::table_with(ui, "bo-list", table::Spec::new(&cols, self.shell.desk.rows_gen).head(true).empty(&none), rows.len(), |i| row_of(lean, i))).and_then(|h| h.clicked) {
                    open = Some(rows[i].row.instance.clone());
                }
                if let Some(i) = open {
                    self.step(Step::BoOpen, &[("instance", &i)]);
                }
            }
        }
    }

    fn buyer_order_detail(&mut self, ui: &mut egui::Ui, b: &crate::house::buyer_orders::BOrders, o: &crate::house::buyer_orders::Open) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let d = o.detail.clone().unwrap_or(Out::O(Vec::new()));
        let row = b.rows.as_ref().and_then(|x| x.as_ref().ok()).and_then(|x| x.iter().find(|x| x.row.instance == o.instance)).cloned();
        if let (Some(inner), Some(r)) = (o.inner, row.as_ref()) {
            self.buyer_order_inner(ui, o, r, inner);
            return;
        }
        if let Some(r) = &row {
            let (goods, sub, say, shade) = crate::house::shown::bo::head(r, lang);
            Self::hero(ui, &goods, &sub, &[hero_pill(&say, tone(shade))]);
        }
        let tabs = [Tab::Overview, Tab::Delivery, Tab::Dispute, Tab::Record, Tab::Fee, Tab::Messages];
        let labels: Vec<String> = tabs.iter().map(|x| crate::house::i18n::get_named(lang, &format!("bo.tab.{}", x.word())).0).collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let at = tabs.iter().position(|x| *x == o.tab).unwrap_or(0);
        if let Some(i) = super::chatcard::tabs_with_unread(ui, &refs.join("\u{1f}"), &refs, at, crate::house::post::page::unread_here(&self.shell.desk.post, &o.instance), crate::house::post::page::muted_here(&self.shell.desk.post, &o.instance)) {
            self.step(Step::BoTab, &[("v", tabs[i].word())]);
        }
        let mut hit: Option<&'static str> = None;
        let co = row.as_ref().is_some_and(|r| r.access == eravon_after::act::Access::Company);
        let reading = self.shell.key_busy(crate::task::Kind::Bo, Step::ComplaintWrite);
        self.complaint_sheet(ui.ctx(), &o.instance, o.complaint.as_ref(), b.said.as_ref(), reading);
        match o.tab {
            Tab::Messages => {
                let i = o.instance.clone();
                self.chat_tab(ui, &i);
            }
            Tab::Overview => {
                if let Some(r) = &row {
                    if let Some(x) = self.buyer_overview(ui, r, &d, co, &judge_named(&self.shell.desk.cand_names.2, o, &pick(&d, &["overview", "judge"])), o.advance.as_ref(), o.sweepable.as_ref()) {
                        hit = Some(x);
                    }
                }
            }
            Tab::Delivery => {
                let (done, more) = crate::house::shown::bo::delivery_rows(&d, lang);
                let mut rows = vec![(t(crate::house::i18n::Key::SetZkState), if done { kv::Val::Mark(mark::Mark::Ok, t(crate::house::i18n::Key::BoDelivered)) } else { kv::Val::Mark(mark::Mark::Todo, t(crate::house::i18n::Key::BoNotDelivered)) })];
                rows.extend(more.into_iter().map(|(k, v)| (k, if v == "·" { kv::Val::Quiet(v) } else { kv::Val::Text(v) })));
                let refs: Vec<(&str, kv::Val)> = rows.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
                rows_section(ui, &t(crate::house::i18n::Key::BoTabDelivery), &refs);
            }
            Tab::Dispute => {
                if let Some(v) = crate::house::shown::bo::dispute_rows(row.as_ref(), &d, lang) {
                    let refs: Vec<(&str, kv::Val)> = v.iter().enumerate().map(|(i, (k, x))| (k.as_str(), if i == 1 { kv::Val::Text(x.clone()) } else { kv::Val::Figure(x.clone()) })).collect();
                    rows_section(ui, &t(crate::house::i18n::Key::OrdersClaimSection), &refs);
                    self.seal_card(ui, o.judge.as_ref(), o.sealable.is_some(), o.sealed.as_ref(), Step::BoEvidenceJudge, Step::BoEvidenceSeal);
                } else {
                    card::card(ui, |ui| eravon_ui::states::empty_pad(ui, eravon_ui::icons::Glyph::House(eravon_ui::page_marks::PageMark::Scale), &t(crate::house::i18n::Key::BoNoDispute), eravon_ui::house::EMPTY_PAD_CARD));
                }
            }
            Tab::Record => {
                let (marks, failed) = crate::house::shown::bo::record_rows(&d);
                let heads = [t(crate::house::i18n::Key::WlColTime), t(crate::house::i18n::Key::BoEvent)];
                let cols = [table::col(&heads[0], table::Col::Px(eravon_ui::house::COL_RECORD_TIME)), table::col(&heads[1], eravon_ui::house::REST)];
                let make = |i: usize| {
                    let (at, say) = &marks[i];
                    table::Row { cells: vec![table::Cell::Mono(at.clone()), table::Cell::Text(say.clone())], ..Default::default() }
                };
                let empty = if failed.is_empty() { t(crate::house::i18n::Key::BoRecordNone) } else { failed.clone() };
                table::table_with(ui, "bo-record", table::Spec::new(&cols, self.shell.desk.rows_gen).head(true).empty(&empty), marks.len(), make);
            }
            Tab::Fee => {
                let (v, split) = crate::house::shown::bo::fee_rows(row.as_ref(), &d, lang);
                let mine = t(crate::house::i18n::Key::BoMineFee);
                let raw = crate::house::shown::bo::mine_fee_raw(&d, lang);
                let refs: Vec<(&str, kv::Val)> = v.iter().map(|(k, x)| (k.as_str(), if *k == mine && !raw.is_empty() { kv::Val::Amount(eravon_ui::layer::Amount::new(x.clone(), raw.clone())) } else { kv::Val::Text(x.clone()) })).collect();
                rows_section(ui, &t(crate::house::i18n::Key::BoTabFee), &refs);
                let refs: Vec<(&str, kv::Val)> = split.iter().map(|(k, x)| (k.as_str(), kv::Val::Text(x.clone()))).collect();
                rows_section(ui, &t(crate::house::i18n::Key::OrdersEvClosed), &refs);
            }
        }
        let ctx = ui.ctx().clone();
        let mut close: Option<&'static str> = None;
        let mut input = self.shell.desk.bo_input.clone();
        if let Some(Ok(c)) = &o.card {
            let (tags, go, back) = Self::sheet_pick(&ctx, "bo-confirm", eravon_ui::metrics::MODAL_W, |ui, keys| {
                let tags: (Vec<&'static str>, Option<&'static str>);
                Self::sheet_head(ui, &t(crate::house::i18n::Key::BoActConfirm), "");
                ui.add_space(eravon_ui::metrics::CARD_GAP);
                let (rows, raw) = crate::house::shown::bo::confirm_rows(row.as_ref(), c, lang);
                kv::kv(ui, &rows.iter().map(|(k, v)| (k.as_str(), kv::Val::Text(v.clone()))).collect::<Vec<_>>());
                eravon_ui::fold::fold(ui, "bo-confirm-det", &t(crate::house::i18n::Key::ToastDetail), |ui| {
                    kv::kv(ui, &raw.iter().map(|(k, v)| (k.as_str(), kv::Val::Mono(v.clone()))).collect::<Vec<_>>());
                });
                let send = if co { t(crate::house::i18n::Key::OrdersCompanyExportKey) } else { t(crate::house::i18n::Key::BoConfirmSend) };
                Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&send, Role::Commit, true)));
                tags = (vec!["confirmSend"], Some("card"));
                tags
            });
            if let Some(k) = go {
                hit = tags.0.get(k).copied();
            } else if back {
                close = tags.1;
            }
        }
        if let Some(Ok(rf)) = &o.refund {
            let (tags, go, back) = Self::sheet_pick(&ctx, "bo-dispute", eravon_ui::metrics::MODAL_W, |ui, keys| {
                let tags: (Vec<&'static str>, Option<&'static str>);
                Self::sheet_head(ui, &t(crate::house::i18n::Key::BoActDispute), "");
                ui.add_space(eravon_ui::metrics::CARD_GAP);
                let (v, raw) = crate::house::shown::bo::refund_rows(&self.shell.desk.cand_names.2, row.as_ref(), o, &d, rf, lang);
                kv::kv(ui, &v.iter().enumerate().map(|(i, (k, x))| (k.as_str(), if i == 0 { kv::Val::Mono(x.clone()) } else { kv::Val::Text(x.clone()) })).collect::<Vec<_>>());
                eravon_ui::fold::fold(ui, "bo-dispute-det", &t(crate::house::i18n::Key::ToastDetail), |ui| {
                    kv::kv(ui, &raw.iter().map(|(k, x)| (k.as_str(), kv::Val::Mono(x.clone()))).collect::<Vec<_>>());
                });
                if co {
                    paint::text(ui, &t(crate::house::i18n::Key::BoFirstEvidence), eravon_ui::tokens::Type::Note, c(C::Ink2));
                    match &o.first_kits {
                        Some(Ok(ks)) if !ks.is_empty() => {
                            card::form(ui, |ui, f| {
                                for (id, note, n) in ks {
                                    let on = self.shell.desk.bo_kit.as_deref() == Some(id.as_str());
                                    if f.row_with(ui, on.then_some(mark::Mark::Ok), id, &format!("{note} · {n}"), card::Value::Nav, |_| ()).clicked() {
                                        self.shell.desk.bo_kit = if on { None } else { Some(id.clone()) };
                                    }
                                }
                            });
                        }
                        Some(Err(e)) => said_hint(ui, "buyer_orders-said-2", lang, &e.name, &e.detail, false),
                        _ => {}
                    }
                    chosen_row(ui, &self.shell.desk.bo_first, lang);
                }
                if co {
                    Self::sheet_keys_n(keys, &t(crate::house::i18n::Key::CfBack), &[(&t(crate::house::i18n::Key::BoCompanyWallet), Role::Commit, true), (&t(crate::house::i18n::Key::BoCompanyPersonal), Role::Secondary, true)]);
                    keys.pick = Some(("bo-first".into(), crate::platform::Pick::FileOrFolder));
                    tags = (vec!["disputeSend", "disputePull"], Some("refund"));
                } else {
                    Self::sheet_keys_n(keys, &t(crate::house::i18n::Key::CfBack), &[(&t(crate::house::i18n::Key::BoPrepayApply), Role::Commit, true)]);
                    tags = (vec!["disputeSend"], Some("refund"));
                }
                tags
            });
            if co {
                if let Some(p) = Self::sheet_picked(&ctx, "bo-first").or_else(|| self.sheet_dropped(&ctx)) {
                    self.shell.desk.bo_first = p;
                }
            }
            if let Some(k) = go {
                hit = tags.0.get(k).copied();
            } else if back {
                close = tags.1;
            }
        }
        if let Some(k) = &o.kits {
            let (tags, go, back) = Self::sheet_pick(&ctx, "bo-evidence", eravon_ui::metrics::MODAL_WIDE_W, |ui, keys| {
                let tags: (Vec<&'static str>, Option<&'static str>);
                Self::sheet_head(ui, &t(crate::house::i18n::Key::OrdersEvidenceKey), "");
                let away = matches!(k, Err(e) if crate::house::settings::zk_away(e).is_some());
                if !away {
                    ui.add_space(eravon_ui::metrics::CARD_GAP);
                }
                match k {
                    Ok(ks) if ks.is_empty() => eravon_ui::states::empty_pad(ui, eravon_ui::icons::Glyph::Kit, &t(crate::house::i18n::Key::BoKitsNone), eravon_ui::house::EMPTY_PAD_INLINE),
                    Ok(ks) => {
                        card::form(ui, |ui, f| {
                            for (id, note, n) in ks {
                                let on = self.shell.desk.bo_kit.as_deref() == Some(id.as_str());
                                if f.row_with(ui, on.then_some(mark::Mark::Ok), id, &format!("{note} · {n}"), card::Value::Nav, |_| ()).clicked() {
                                    self.shell.desk.bo_kit = if on { None } else { Some(id.clone()) };
                                }
                            }
                        });
                    }
                    Err(e) => {
                        if !away {
                            said_hint(ui, "buyer_orders-said-3", lang, &e.name, &e.detail, true);
                        }
                    }
                }
                ui.add_space(eravon_ui::metrics::CARD_GAP);
                chosen_row(ui, &input, lang);
                field(ui, &t(crate::house::i18n::Key::BoNote), None, |ui| {
                    input::line(ui, &mut self.shell.desk.bo_note, "");
                });
                let send = if co { t(crate::house::i18n::Key::OrdersCompanyExportKey) } else { t(crate::house::i18n::Key::OrdersEvidenceKey) };
                Self::sheet_keys_left(keys, &t(crate::house::i18n::Key::CfBack), Some((&send, Role::Commit, self.shell.desk.bo_kit.is_some() || !input.trim().is_empty())), Some(("bo-evidence", crate::platform::Pick::FileOrFolder)));
                tags = (vec!["commitSend"], Some("kits"));
                tags
            });
            if let Some(p) = Self::sheet_picked(&ctx, "bo-evidence").or_else(|| self.sheet_dropped(&ctx)) {
                input = p;
            }
            if let Some(k) = go {
                hit = tags.0.get(k).copied();
            } else if back {
                close = tags.1;
            }
        }
        let closed = row.as_ref().is_some_and(|r| eravon_orders::table::done(&r.row));
        if self.shell.desk.bo_sheet == Some("settle") || (o.offer.is_some() && !closed) {
            let (tags, go, back) = Self::sheet_pick(&ctx, "bo-settle", eravon_ui::metrics::MODAL_W, |ui, keys| {
                let tags: (Vec<&'static str>, Option<&'static str>);
                Self::sheet_head(ui, &t(crate::house::i18n::Key::BoActSettle), "");
                ui.add_space(eravon_ui::metrics::CARD_GAP);
                match &o.offer {
                    Some(Ok(of)) => {
                        let v = crate::house::shown::bo::offer_rows(of, lang);
                        kv::kv(ui, &v.iter().enumerate().map(|(i, (k, x))| (k.as_str(), if i == 1 { kv::Val::Mono(x.clone()) } else { kv::Val::Text(x.clone()) })).collect::<Vec<_>>());
                        if co {
                            Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&t(crate::house::i18n::Key::OrdersCompanyExportKey), Role::Commit, true)));
                            tags = (vec!["settleCall"], Some("offer"));
                        } else {
                            Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&t(crate::house::i18n::Key::BoActSettle), Role::Commit, true)));
                            tags = (vec!["settleCall"], Some("offer"));
                        }
                    }
                    other => {
                        if let Some(Err(e)) = other {
                            said_hint(ui, "buyer_orders-said-4", lang, &e.name, &e.detail, true);
                        }
                        input::area_hint(ui, &mut input, 3, "eravon://open?e=…");
                        Self::sheet_keys_n(keys, &t(crate::house::i18n::Key::CfBack), &[(&t(crate::house::i18n::Key::BoOffersScan), Role::Primary, true), (&t(crate::house::i18n::Key::BoOfferRead), Role::Secondary, !input.trim().is_empty())]);
                        tags = (vec!["offersScan", "settle"], Some("offer"));
                    }
                }
                tags
            });
            if let Some(k) = go {
                hit = tags.0.get(k).copied();
            } else if back {
                close = tags.1;
            }
        }
        if let Some(a @ ("advance" | "expire" | "cancel" | "openCase" | "confirmHand")) = self.shell.desk.bo_sheet {
            let (tags, go, back) = Self::sheet_pick(&ctx, "bo-timeout", eravon_ui::metrics::MODAL_W, |ui, keys| {
                let tags: (Vec<&'static str>, Option<&'static str>);
                Self::sheet_head(ui, &crate::house::i18n::get_named(lang, &format!("bo.act.{a}")).0, "");
                ui.add_space(eravon_ui::metrics::CARD_GAP);
                if let Some(r) = &row {
                    let (v, shade) = crate::house::shown::bo::timeout_rows(r, o, a, lang);
                    let refund_to = t(crate::house::i18n::Key::BoRefundTo);
                    let refs: Vec<(&str, kv::Val)> = v.iter().enumerate().map(|(i, (k, x))| (k.as_str(), match i {
                        2 => kv::Val::Mark(tone_mark(tone(shade)), x.clone()),
                        _ if *k == refund_to => kv::Val::Mono(x.clone()),
                        _ => kv::Val::Text(x.clone()),
                    })).collect();
                    kv::kv(ui, &refs);
                }
                let mut short = false;
                if let (Some(r), "cancel") = (&row, a) {
                    let (line, s) = crate::house::shown::bo::cancel_line(r, o, lang);
                    short = s;
                    ui.add_space(eravon_ui::metrics::CARD_GAP);
                    eravon_ui::states::banner(ui, if s { eravon_ui::states::Banner::Bad } else { eravon_ui::states::Banner::Note }, &line, |_| ());
                }
                let send = crate::house::i18n::get_named(lang, &format!("bo.act.{a}")).0;
                Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&send, Role::Commit, !short)));
                tags = (vec![match a {
                    "advance" => "advanceSend",
                    "cancel" => "cancelSend",
                    "openCase" => "openSend",
                    "confirmHand" => "confirmHandSend",
                    _ => "expireSend",
                }], Some("timeout"));
                tags
            });
            if let Some(k) = go {
                hit = tags.0.get(k).copied();
            } else if back {
                close = tags.1;
            }
        }
        let mut copied_next = false;
        if let Some(h) = &o.handed {
            let (_, _, back) = Self::sheet_pick(&ctx, "bo-handed", eravon_ui::metrics::MODAL_W, |ui, keys| {
                Self::sheet_head(ui, &t(crate::house::i18n::Key::BoHandedTitle), "");
                kv::kv(ui, &[("to", kv::Val::Mono(h.to.clone())), ("data", kv::Val::Mono(h.data.clone()))]);
                if card_keys(ui, |ui| key::key(ui, &t(crate::house::i18n::Key::OrdersCopy), Role::Secondary, true).clicked()) {
                    ui.ctx().copy_text(h.data.clone());
                    copied_next = true;
                }
                Self::sheet_keys_n(keys, &t(crate::house::i18n::Key::CfBack), &[]);
            });
            if back {
                close = Some("handed");
            }
            if copied_next {
                self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Ok, head: t(crate::house::i18n::Key::SaidCopied), next: t(crate::house::i18n::Key::BoHandedNext), detail: None });
            }
        }
        if self.shell.desk.bo_sheet == Some("receipt") {
            if let Some(Some(rc)) = row.as_ref().map(|r| &r.receipt) {
                let (hit, back) = Self::receipt_sheet(&ctx, rc, lang);
                if hit == Some(0) {
                    ctx.copy_text(rc.clone());
                    tell_copied(&ctx, Some(rc.clone()));
                }
                if back {
                    close = Some("timeout");
                }
            }
        }
        if self.shell.desk.bo_sheet == Some("sweep") {
            let rows = crate::house::shown::bo::sweep_rows(row.as_ref(), o.sweepable.as_ref(), lang);
            let busy = self.shell.sheet_acting();
            let mut reread = false;
            let (take, _, back) = Self::sheet_pick(&ctx, "bo-sweep", eravon_ui::metrics::MODAL_W, |ui, keys| {
                let mut take: Option<String> = None;
                Self::sheet_head(ui, &t(crate::house::i18n::Key::BoActSweep), "");
                ui.add_space(eravon_ui::metrics::CARD_GAP);
                match &o.sweepable {
                    None => states::okline(ui, eravon_ui::mark::Mark::Busy, &t(crate::house::i18n::Key::BoSweepReading)),
                    Some(Err(e)) => said_hint(ui, "buyer_orders-said-5", lang, &e.name, &e.detail, true),
                    Some(Ok(_)) => {}
                }
                if let Some(line) = crate::house::shown::bo::sweep_unread(o.sweepable.as_ref(), lang) {
                    states::okline(ui, eravon_ui::mark::Mark::Warn, &line);
                }
                if let Some(line) = crate::house::shown::bo::sweep_nothing(o.sweepable.as_ref(), lang) {
                    states::okline(ui, eravon_ui::mark::Mark::Todo, &line);
                }
                if crate::house::shown::bo::sweep_rereads(o.sweepable.as_ref()) && card_keys(ui, |ui| key::key(ui, &t(crate::house::i18n::Key::LeftRefresh), Role::Secondary, !busy).clicked()) {
                    reread = true;
                }
                if !rows.is_empty() {
                    card::form(ui, |ui, f| {
                        for (token, amount) in &rows {
                            let (_, pressed) = f.line(ui, None, amount, "", false, false, c(C::Ink), |ui| key::key(ui, &t(crate::house::i18n::Key::BoActSweep), Role::Commit, !busy).clicked());
                            if pressed {
                                take = Some(token.clone());
                            }
                        }
                    });
                }
                Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), None);
                take
            });
            if reread {
                self.step(Step::BoSheet, &[("v", "sweep")]);
            }
            if let Some(token) = take {
                input = token;
                hit = Some("sweepSend");
            } else if back {
                close = Some("owed");
            }
        }
        for c in [o.card.as_ref().and_then(|x| x.as_ref().err()), o.refund.as_ref().and_then(|x| x.as_ref().err())].into_iter().flatten() {
            said_hint(ui, "buyer_orders-said-6", lang, &c.name, &c.detail, true);
        }
        self.shell.desk.bo_input = input.clone();
        if let Some(w) = close {
            self.step(Step::BoSheetClose, &[("w", w)]);
            return;
        }
        let Some(hit) = hit else { return };
        if let Some(a) = crate::house::buyer_orders::hit_act(&mut self.shell.desk, hit) {
            self.run(a);
        }
    }
}

impl Win {
    fn buyer_order_inner(&mut self, ui: &mut egui::Ui, o: &crate::house::buyer_orders::Open, r: &crate::house::buyer_orders::BRow, inner: crate::house::orders::Inner) {
        use super::casepages::Asked;
        use crate::house::orders::Inner;
        let lang = crate::lang::lang();
        let coin = |x: &str| if x.is_empty() { String::new() } else { crate::house::coin::amount(r.row.chain_id, lang, x, r.row.decimals, &r.row.token, crate::house::coin::Form::Full) };
        let names = |a: &str| eravon_orders::table::short(a.rsplit(':').next().unwrap_or(a));
        let goods = if r.product.is_empty() { crate::house::i18n::t(crate::house::i18n::Key::BoUntitled) } else { r.product.clone() };
        let asked = match inner {
            Inner::Judge(tab) => {
                let fee = eravon_orders::detail::fee(&r.row);
                let fees = super::casepages::Fees { premium: coin(&fee.judge_fee), lf: coin(&fee.lf.0), deposit: coin(&fee.deposit) };
                let guild = o.bench.as_ref().and_then(|b| b.as_ref().ok()).and_then(|b| match &b.track {
                    crate::house::case::Track::Guild(g) => Some(eravon_orders::table::short(g)),
                    crate::house::case::Track::Named(_) => None,
                });
                super::casepages::bench_page(ui, tab, o.bench.as_ref(), o.judge.as_ref(), guild.as_deref(), &fees, r.row.chain.as_ref())
            }
            Inner::Docs(tab) => super::casepages::papers_page(ui, tab, o.papers.as_ref(), &goods, &r.row.number, &coin, &names),
            Inner::History => {
                super::history::page(ui, lang, "bo-history", &r.seller, &o.history, self.shell.house_in_flight(crate::task::Kind::History), false);
                None
            }
            Inner::Lapse => {
                if let Some(Ok(b)) = o.bench.as_ref() {
                    if let Ok(q) = &b.quote {
                        let (who, guild) = match &b.track {
                            crate::house::case::Track::Guild(g) => (eravon_orders::table::short(g), true),
                            crate::house::case::Track::Named(j) => (o.judge.as_ref().and_then(|c| c.as_ref().ok()).and_then(|c| c.name.clone()).unwrap_or_else(|| eravon_orders::table::short(j)), false),
                        };
                        super::casepages::lapse_page(ui, &who, guild, &q.clocks);
                    }
                }
                None
            }
        };
        match asked {
            Some(Asked::Tab(n)) => {
                let v = n.to_string();
                self.step(if matches!(inner, Inner::Judge(_)) { Step::CaseJudge } else { Step::CaseDocs }, &[("tab", &v)]);
            }
            Some(Asked::Lapse(_)) => self.step(Step::LapseOpen, &[]),
            Some(Asked::Url(k)) => self.open_foreign(k),
            Some(Asked::Export) => self.step(Step::BoExport, &[]),
            Some(Asked::Text(_)) | Some(Asked::CheckImage) | None => {}
        }
    }

    fn buyer_overview(&mut self, ui: &mut egui::Ui, r: &crate::house::buyer_orders::BRow, d: &Out, co: bool, named: &str, advance: Option<&Result<eravon_after::act::AdvanceCard, crate::house::seller::Said>>, sweepable: Option<&Result<Vec<crate::house::buyer_orders::Owing>, crate::house::seller::Said>>) -> Option<&'static str> {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let mut hit: Option<&'static str> = None;
        let locked = super::orders::past_locked(r.row.past);
        let can = !locked && self.write_banner(ui, crate::house::shell::Write::order(co, r.row.chain_id));
        let why = super::orders::past_why(locked, lang);
        let judge = pick(d, &["overview", "judge"]);
        let opened = r.row.chain.as_ref().is_some_and(|v| v.phase != 0);
        let judge_say = crate::house::shown::bo::judge_say(r, d, named, lang);
        let crate::house::shown::bo::Acts { all: acts, main, .. } = crate::house::shown::bo::overview_acts(r, advance, sweepable);
        let amount = crate::house::coin::pair(r.row.chain_id, lang, &r.row.amount, r.row.decimals, &r.row.token).0;
        let mut used: Vec<&'static str> = Vec::new();
        match r.budget.as_ref() {
            Some(b) => {
                if let Some(x) = self.budget_card(ui, r, can) {
                    hit = Some(x);
                }
                if b.is_ok() {
                    used.extend(["openCase", "cancel", "expire"]);
                }
            }
            None => {
                let (say, tone) = pre_state(r, lang).unwrap_or_else(|| (state_say(&r.row, lang), state_tone(&r.row)));
                let word = r.row.status.as_ref().ok().map(|s| s.word);
                let done = eravon_orders::table::done(&r.row);
                let (glyph, tint) = match (done, word) {
                    (true, _) => (Glyph::Ok, card::Tint::Ok),
                    (_, Some(eravon_orders::status::Word::Disputed | eravon_orders::status::Word::AwaitRedraw)) => (Glyph::Warn, card::Tint::Warn),
                    (_, Some(w)) if crate::house::shown::order::overdue(w) => (Glyph::Warn, card::Tint::Warn),
                    _ => (Glyph::Receipt, card::Tint::Blue),
                };
                let _ = tone;
                let deadline = crate::house::shown::bo::deadline_line(r, lang);
                used.extend(main.iter().copied());
                card::form(ui, |ui, f| {
                    f.summary(ui, glyph, tint, &say, super::orders::past_pill(&r.row, lang).as_deref().map(|p| (mark::Mark::Todo, p)), &deadline, |ui| {
                        for a in &main {
                            let (label, on) = (crate::house::shown::bo::act_label(lang, a), *a == "export" || can);
                            if key::show(ui, key::Key::new(&label, if *a == "export" { Role::Secondary } else { Role::Guide }).enabled(on).why(&why)).clicked() {
                                hit = Some(a);
                            }
                        }
                    });
                    f.facts(ui, &[
                        (&t(crate::house::i18n::Key::OrdersAmount), card::Fact::Text(&amount)),
                        (&t(crate::house::i18n::Key::PlCands), card::Fact::Text(&judge_say)),
                        (&t(crate::house::i18n::Key::BoKvPlaced), card::Fact::Mono(&eravon_orders::when::day(r.row.placed))),
                    ]);
                    if let Some(x) = crate::house::shown::order::outcome(&r.row, &crate::house::case::pack_terms(r.pack.as_deref()), lang) {
                        f.info(ui, &t(crate::house::i18n::Key::OrdersResult), card::Show::Text(&x));
                    }
                });
            }
        }
        let held = r.pack.is_some();
        let (mut bench, mut goods_doc, mut history) = (false, false, false);
        let (mut receipt_copy, mut receipt_qr) = (false, false);
        let (mut party, mut browse) = (false, false);
        let explorer = eravon_literals::constants::explorer_of(r.row.chain_id, &r.row.instance);
        let mut seller_copied = None;
        let back_host = crate::house::shown::bo::back_host(&self.shell.desk.data, r, d);
        let mut back_go = false;
        card::section(ui, &t(crate::house::i18n::Key::GoodsBasics), "", |ui| {
            card::form(ui, |ui, f| {
                seller_copied = f.info(ui, &t(crate::house::i18n::Key::OrdersColNo), card::Show::CopyAs(&r.row.number, &r.row.instance));
                let seller_word = t(crate::house::i18n::Key::IdSeatAuthor);
                party = if r.seller.is_empty() { f.info(ui, &seller_word, card::Show::Text("·")); party } else { Self::party_row(ui, f, &t(crate::house::i18n::Key::IdSeatAuthor), &r.seller, &r.row.label) };
                history = f.go(ui, &t(crate::house::i18n::Key::PlHistory), "", !r.seller.is_empty(), "").clicked();
                match crate::house::shown::bo::lf_gap_line(r, lang) {
                    Some((x, false)) => f.info(ui, &t(crate::house::i18n::Key::BoColLfGap), card::Show::Text(&x)),
                    Some((x, true)) => f.info(ui, &t(crate::house::i18n::Key::BoColLfGap), card::Show::Mark(mark::Mark::Warn, &x)),
                    None => None,
                };
                f.info(ui, &t(crate::house::i18n::Key::OrdersColDeadline), card::Show::Mono(&day_or(r.row.deadline)));
                if opened {
                    bench = f.go(ui, &t(crate::house::i18n::Key::PlCands), &judge_say, true, "").clicked();
                } else {
                    f.info(ui, &t(crate::house::i18n::Key::PlCands), card::Show::Text(&judge_say));
                }
                if held {
                    goods_doc = f.go(ui, &t(crate::house::i18n::Key::OrdersGoodsDetail), &crate::house::shown::bo::goods_doc_say(r, lang), true, "").clicked();
                } else {
                    f.info(ui, &t(crate::house::i18n::Key::OrdersGoodsDetail), card::Show::Mark(mark::Mark::Warn, &t(crate::house::i18n::Key::BoTermsMissing)));
                }
                if let Some(Ok(bg)) = &r.budget {
                    f.info(ui, &t(crate::house::i18n::Key::SetOpenWindow), card::Show::Text(&crate::house::shown::bo::open_by(lang, bg.until)));
                    f.info(ui, &t(crate::house::i18n::Key::BoRefundTo), card::Show::Short(&bg.payout));
                }
                if r.receipt.is_some() {
                    receipt_copy = f.go(ui, &t(crate::house::i18n::Key::PlCopyReceipt), "", true, "").clicked();
                    receipt_qr = f.go(ui, &t(crate::house::i18n::Key::BoReceiptQr), "", true, "").clicked();
                }
                if let Some(host) = &back_host {
                    back_go = f.go(ui, &t(crate::house::i18n::Key::BoBackPage), host, true, "").clicked();
                }
            });
        });
        if back_go {
            self.step(Step::BoBackPage, &[]);
        }
        tell_copied(ui.ctx(), seller_copied);
        if party {
            self.party_open(&r.seller, &r.row.label);
        }
        if let (true, Some(rc)) = (receipt_copy, &r.receipt) {
            ui.ctx().copy_text(rc.clone());
            tell_copied(ui.ctx(), Some(rc.clone()));
        }
        if receipt_qr {
            self.step(Step::BoSheet, &[("v", "receipt")]);
        }
        if bench {
            self.step(Step::CaseJudge, &[("tab", "0")]);
        }
        if history {
            self.step(Step::BoHistory, &[]);
        }
        if goods_doc {
            self.step(Step::CaseDocs, &[("tab", "0")]);
        }
        let ops: Vec<&'static str> = acts.iter().copied().filter(|a| !used.contains(a)).collect();
        let seated = crate::house::complaint::buyer_may(r).is_ok();
        let mut complain = false;
        let terms = crate::house::shown::order::terms_exportable(&r.row);
        let mut terms_hit = false;
        if !ops.is_empty() || seated || explorer.is_some() || terms {
            card::section(ui, &t(crate::house::i18n::Key::OrdersOps), "", |ui| {
                card::form(ui, |ui, f| {
                    for a in &ops {
                        if f.go(ui, &crate::house::i18n::get_named(lang, &format!("bo.act.{a}")).0, "", can, &why).clicked() {
                            hit = Some(a);
                        }
                    }
                    if terms && f.go(ui, &t(crate::house::i18n::Key::TermsExport), "", true, "").clicked() {
                        terms_hit = true;
                    }
                    if seated && f.go(ui, &t(crate::house::i18n::Key::OrdersComplain), "", true, "").clicked() {
                        complain = true;
                    }
                    if explorer.is_some() {
                        browse = super::orders::explorer_last(ui, f);
                    }
                });
            });
        }
        if complain {
            self.complaint_start();
        }
        if browse {
            self.open_foreign(crate::house::opens::EXPLORER);
        }
        self.terms_export_sheet(ui.ctx(), terms_hit);
        let mono = [t(crate::house::i18n::Key::OrdersAmount), t(crate::house::i18n::Key::OrdersKvStateRaw)];
        let det = crate::house::shown::bo::detail_rows(r, &judge, lang);
        let rows: Vec<(&str, kv::Val)> = det.iter().map(|(k, v)| (k.as_str(), if *k == mono[0] { kv::Val::Text(v.clone()) } else if *k == mono[1] { kv::Val::Figure(v.clone()) } else { kv::Val::Mono(v.clone()) })).collect();
        details_card(ui, "bo-details", &rows);
        hit
    }

    fn receipt_sheet(ctx: &egui::Context, rc: &str, lang: crate::lang::Lang) -> (Option<usize>, bool) {
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let (title, sub, copy) = (&t(crate::house::i18n::Key::BoReceiptQr), &t(crate::house::i18n::Key::BoReceiptSend), &t(crate::house::i18n::Key::PlCopyReceipt));
        let gap = tk::S5;
        let line = ctx.fonts_mut(|f| f.layout_no_wrap(sub.clone(), Type::Note.font(), egui::Color32::BLACK).size().x).ceil();
        let spec = eravon_ui::sheet::Spec::new("bo-receipt", qr_plate_w().max(line) + 2.0 * tk::SHEET_SIDE).keys_above(gap);
        let (_, hit, back) = Self::sheet_pick_as(ctx, spec, |ui, keys| {
            Self::sheet_head(ui, title, "");
            let said = paint::text(ui, sub, Type::Note, c(C::Ink2));
            let have = ui.cursor().top() - said.rect.bottom() + below_ink(ui, sub);
            ui.add_space(gap - have);
            ui.vertical_centered(|ui| qr_plate(ui, rc));
            Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((copy, Role::Primary, true)));
        });
        (hit, back)
    }

    fn budget_card(&mut self, ui: &mut egui::Ui, r: &crate::house::buyer_orders::BRow, can: bool) -> Option<&'static str> {
        let lang = crate::lang::lang();
        let why = super::orders::past_why(super::orders::past_locked(r.row.past), lang);
        let lacks = |a: &str| r.row.past && eravon_after::act::PAST_LACKS_ACTS.contains(&a);
        let why_of = |a: &str| if lacks(a) { super::orders::lacks_why(true, lang) } else { why.clone() };
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let b = match r.budget.as_ref()? {
            Ok(b) => b,
            Err(e) => {
                states::err_box(ui, "bo-budget", &crate::house::refusal::line(lang, &e.name, &e.detail), "", &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail));
                return None;
            }
        };
        let mut hit: Option<&'static str> = None;
        let mut open_uri: Option<String> = None;
        let mut copy: Option<String> = None;
        let have_tip = crate::house::coin::amount_tip(r.row.chain_id, lang, &b.have, r.row.decimals, &r.row.token);
        let until = short_at(b.until);
        let payout = super::short(&b.payout);
        let phase = |s: Step| self.shell.key_phase(crate::task::Kind::Bo, s);
        let busy = |s: Step| self.shell.key_busy(crate::task::Kind::Bo, s);
        card::form(ui, |ui, f| {
            use crate::house::shown::bo::Budget;
            match crate::house::shown::bo::budget_of(r, b, lang) {
                Budget::Lapsed { sub } => {
                    f.summary(ui, Glyph::Vault, card::Tint::Warn, &t(crate::house::i18n::Key::BoActExpire), None, &sub, |ui| {
                        if key::show(ui, key::Key::new(&t(crate::house::i18n::Key::BoActExpire), Role::Commit).enabled(can && !lacks("expire") && !busy(Step::BoExpire)).phase(phase(Step::BoExpire)).why(&why_of("expire"))).clicked() {
                            hit = Some("expire");
                        }
                    });
                    f.facts(ui, &[(&t(crate::house::i18n::Key::BoArrived), card::Fact::Amount(&have_tip)), (&t(crate::house::i18n::Key::BoRefundTo), card::Fact::Mono(&payout))]);
                    return;
                }
                Budget::Ended { title } => {
                    f.summary(ui, Glyph::Vault, card::Tint::Blue, &title, None, &t(crate::house::i18n::Key::BoNothingLeft), |_| ());
                    f.facts(ui, &[(&t(crate::house::i18n::Key::BoArrived), card::Fact::Amount(&have_tip)), (&t(crate::house::i18n::Key::BoRefundTo), card::Fact::Mono(&payout))]);
                    return;
                }
                Budget::Short { sub } => {
                    f.summary(ui, Glyph::Vault, card::Tint::Warn, &t(crate::house::i18n::Key::PlTabPay), None, &sub, |_| ());
                    f.facts(ui, &[(&t(crate::house::i18n::Key::BoArrived), card::Fact::Amount(&have_tip)), (&t(crate::house::i18n::Key::BoRefundTo), card::Fact::Mono(&payout))]);
                }
                Budget::Pay { sub, uri, waiting } => {
                    let local = r.access == eravon_after::act::Access::Key;
                    f.summary(ui, Glyph::Vault, card::Tint::Blue, &t(crate::house::i18n::Key::PlTabPay), None, &sub, |ui| {
                        let room = ui.available_width() * TRAIL_SHARE - eravon_ui::tokens::MARK - eravon_ui::tokens::S2;
                        paint::line(ui, &waiting, Type::Note, c(C::Ink2), room);
                        mark::mark(ui, mark::Mark::Busy);
                    });
                    f.free(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            qr_plate_side(ui, &uri, eravon_ui::house::QR_SIDE * 0.6);
                            ui.add_space(eravon_ui::tokens::S4);
                            ui.vertical(|ui| {
                                paint::text(ui, &t(crate::house::i18n::Key::BoPayScan), Type::Body, c(C::Ink));
                                ui.add_space(eravon_ui::metrics::S2);
                                ui.horizontal(|ui| {
                                    paint::text(ui, &t(crate::house::i18n::Key::BoPayAddr), Type::Small, c(C::Ink2));
                                    paint::text(ui, &super::short(&r.row.instance), Type::Mono, c(C::Ink));
                                });
                                ui.add_space(eravon_ui::metrics::S3);
                                keys_row(ui, |ui| {
                                    let wallet_role = if local { Role::Secondary } else { Role::Primary };
                                    if key::show(ui, key::Key::new(&t(crate::house::i18n::Key::BoOpenInWallet), wallet_role).enabled(!r.row.past).why(&if r.row.past { crate::house::i18n::get_named(lang, "err.E_A1_PAST_LISTING").0 } else { why.clone() })).clicked() {
                                        open_uri = Some(uri.clone());
                                    }
                                    if key::show(ui, key::Key::new(&t(crate::house::i18n::Key::IdDoCopy), Role::Secondary)).clicked() {
                                        copy = Some(r.row.instance.clone());
                                    }
                                });
                            });
                        });
                    });
                    let cancel = crate::house::shown::bo::cancel_key(b);
                    f.free(ui, |ui| {
                        ui.horizontal(|ui| {
                            if key::show(ui, key::Key::new(&t(cancel), Role::Secondary).enabled(can && !lacks("cancel") && !busy(Step::BoCancel)).phase(phase(Step::BoCancel)).why(&why_of("cancel"))).clicked() {
                                hit = Some("cancel");
                            }
                            if local {
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if key::show(ui, key::Key::new(&t(crate::house::i18n::Key::BoPayLocal), Role::Commit).enabled(can && !r.row.past && !busy(Step::BoPay)).phase(phase(Step::BoPay)).why(&why_of("pay"))).clicked() {
                                        hit = Some("pay");
                                    }
                                });
                            }
                        });
                    });
                    return;
                }
                Budget::Wait { sub, open } => {
                    f.summary(ui, Glyph::Vault, card::Tint::Blue, &t(crate::house::i18n::Key::WlKindOpen), None, &sub, |ui| {
                        if let (false, Some(rc)) = (open, r.receipt.as_ref()) {
                            if key::show(ui, key::Key::new(&t(crate::house::i18n::Key::PlCopyReceipt), Role::Primary)).clicked() {
                                copy = Some(rc.clone());
                            }
                        }
                        if open && key::show(ui, key::Key::new(&t(crate::house::i18n::Key::BoActOpenCase), Role::Commit).enabled(can && !lacks("openCase") && !busy(Step::BoOpenCase)).phase(phase(Step::BoOpenCase)).why(&why_of("openCase"))).clicked() {
                            hit = Some("openCase");
                        }
                    });
                    f.facts(ui, &[(&t(crate::house::i18n::Key::BoArrived), card::Fact::Amount(&have_tip)), (&t(crate::house::i18n::Key::SetOpenWindow), card::Fact::Mono(&until)), (&t(crate::house::i18n::Key::BoRefundTo), card::Fact::Mono(&payout))]);
                }
            }
            let cancel = crate::house::shown::bo::cancel_key(b);
            if f.go(ui, &t(cancel), "", can && !lacks("cancel") && !busy(Step::BoCancel), &why_of("cancel")).clicked() {
                hit = Some("cancel");
            }
        });
        if let Some(v) = copy {
            ui.ctx().copy_text(v.clone());
            tell_copied(ui.ctx(), Some(v));
        }
        if let Some(u) = open_uri {
            self.shell.desk.sh.open_wallet(&u, &crate::house::platform::opens, &crate::house::platform::open_url);
        }
        hit
    }
}

pub(super) fn pre_state(r: &crate::house::buyer_orders::BRow, lang: crate::lang::Lang) -> Option<(String, eravon_ui::palette::Tone)> {
    crate::house::shown::order::pre_state(r, lang).map(|(said, shade)| (said, tone(shade)))
}

fn below_ink(ui: &egui::Ui, s: &str) -> f32 {
    let g = paint::wrapped(ui, s, Type::Note.font(), egui::Color32::BLACK, Type::Note.line(), f32::INFINITY);
    let ink = g.rows.iter().flat_map(|r| r.glyphs.iter().filter(|x| !x.uv_rect.is_nothing()).map(move |x| r.pos.y + x.pos.y + x.uv_rect.offset.y + x.uv_rect.size.y)).fold(f32::NEG_INFINITY, f32::max);
    if ink.is_finite() { (g.rect.bottom() - ink).max(0.0) } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::house::i18n::{get, Key, Lang};

    struct Laid {
        rows: usize,
        card: egui::Rect,
        line: f32,
        plate: egui::Rect,
        above: f32,
        below: f32,
    }

    fn flat(s: &egui::Shape, out: &mut Vec<egui::Shape>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|x| flat(x, out)),
            x => out.push(x.clone()),
        }
    }

    fn laid(lang: Lang) -> Laid {
        let words = [Key::BoReceiptQr, Key::BoReceiptSend, Key::PlCopyReceipt].map(|k| get(lang, k).0);
        let receipt = format!("eravon-receipt:{}", "A".repeat(240));
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(crate::window::W, crate::window::H));
        let mut out = None;
        for i in 0..12 {
            eravon_ui::probe::begin(&ctx);
            out = Some(ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(f64::from(i) * 0.5), ..Default::default() }, |_| {
                let _ = Win::receipt_sheet(&ctx, &receipt, lang);
            }));
        }
        let out = out.expect("a frame was drawn");
        let mut shapes = Vec::new();
        for c in &out.shapes {
            flat(&c.shape, &mut shapes);
        }
        let text = |w: &str| shapes.iter().find_map(|s| match s {
            egui::Shape::Text(t) if t.galley.job.text == w => Some(t.clone()),
            _ => None,
        });
        let sub = text(&words[1]).expect("the subtitle is drawn");
        let copy = text(&words[2]).expect("the copy key is drawn").visual_bounding_rect().center();
        let key = shapes.iter().find_map(|s| match s {
            egui::Shape::Rect(r) if (r.rect.height() - tk::KEY_H).abs() < 0.5 && r.rect.contains(copy) => Some(r.rect),
            _ => None,
        });
        let key = key.expect("the copy key body");
        let plate = *eravon_ui::probe::qrs(&ctx).last().expect("the plate");
        let card = eravon_ui::probe::sheets(&ctx).into_iter().rfind(|s| s.id == "bo-receipt").expect("the sheet").card;
        let line = ctx.fonts_mut(|f| f.layout_no_wrap(words[1].clone(), Type::Note.font(), egui::Color32::BLACK).size().x).ceil();
        Laid { rows: sub.galley.rows.len(), card, line, plate, above: plate.top() - sub.visual_bounding_rect().bottom(), below: key.top() - plate.bottom() }
    }

    #[test]
    fn the_receipt_sheet_keeps_its_subtitle_on_one_line_and_the_two_gaps_equal() {
        for lang in [Lang::Zh, Lang::En] {
            let l = laid(lang);
            assert_eq!(l.rows, 1, "victim: the buyer reading the subtitle broken over two lines, a lone word on the second ({lang:?})");
            let want = qr_plate_w().max(l.line) + 2.0 * tk::SHEET_SIDE;
            assert!((l.card.width() - want).abs() < 0.5, "the sheet is as wide as the wider of the plate and the subtitle's one line, with the usual sides ({lang:?}): {} against {want}", l.card.width());
            assert!((l.plate.center().x - l.card.center().x).abs() <= 1.0, "the plate sits in the middle ({lang:?}): plate {:?} card {:?}", l.plate, l.card);
            assert!((l.above - tk::S5).abs() <= 1.0 && (l.below - tk::S5).abs() <= 1.0, "subtitle to plate and plate to keys are the same gap ({lang:?}): above {} below {}", l.above, l.below);
        }
    }
}
