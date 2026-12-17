use super::*;
use crate::house::action::Action as Step;

pub(super) use crate::house::shown::figure::{day_or, short_at, thousands};
pub(super) use crate::house::shown::order::{drew_tx, lacks_why, note_say, opened, past_locked, past_pill, past_why, state_raw, state_say, state_why};

pub(super) fn state_tone(r: &eravon_orders::table::Row) -> eravon_ui::palette::Tone {
    tone(crate::house::shown::order::state_shade(r))
}

pub(super) const STATE_COL: table::Col = table::Col::Auto { min: eravon_ui::house::COL_STATE, max: f32::MAX };

pub(super) const fn who_col(min: f32) -> table::Col {
    table::Col::Auto { min, max: eravon_ui::house::COL_WHO_MAX }
}

pub(super) fn party_cell(label: &str, party: &str) -> table::Cell {
    if label.is_empty() { table::Cell::Short(eravon_orders::table::short(party)) } else { table::Cell::Text(label.to_string()) }
}

pub(super) fn number_col(ui: &egui::Ui, numbers: impl Iterator<Item = String>) -> table::Col {
    let widest = numbers.map(|n| eravon_ui::paint::galley(ui, &n, eravon_ui::tokens::Type::MonoSmall, c(C::Ink)).size().x).fold(0.0, f32::max);
    table::Col::Px(table::fit_width(widest, eravon_ui::house::COL_ORDER_NO, f32::MAX))
}

const HEAD_KEPT: usize = 4;

pub(super) fn no_shown(lean: bool, n: &str) -> String {
    if lean { n.rsplit(" \u{b7} ").next().unwrap_or(n).to_string() } else { n.to_string() }
}

pub(super) fn squeezed(ui: &egui::Ui, salt: &str, generation: u64, cols: &[table::Column], n: usize, row: impl Fn(usize) -> table::Row) -> bool {
    let room = ui.available_width() - 2.0 * (tk::LIST_PAD_X + tk::ROW_INSET) - tk::CELL_GAP * cols.len().saturating_sub(1) as f32;
    let id = egui::Id::new(("eravon-squeezed", salt, generation, n, room.to_bits()));
    if let Some(x) = ui.ctx().data(|d| d.get_temp::<bool>(id)) {
        return x;
    }
    let words = cols.iter().position(|col| matches!(col.width, table::Col::Fr(_)));
    let g = |s: &str, ty: eravon_ui::tokens::Type| eravon_ui::paint::galley(ui, s, ty, c(C::Ink)).size().x;
    let mut need: Vec<f32> = cols.iter().map(|col| if !col.head.is_empty() && col.head.trim().chars().count() <= HEAD_KEPT { g(col.head, eravon_ui::tokens::Type::Small) } else { 0.0 }).collect();
    let mut floor = 0.0_f32;
    for i in 0..n {
        for (j, (cell, col)) in row(i).cells.iter().zip(cols).enumerate() {
            let w = match cell {
                table::Cell::Mono(s) => g(s, eravon_ui::tokens::Type::MonoSmall),
                table::Cell::Amount(a) => g(&a.shown, eravon_ui::tokens::Type::MonoSmall),
                table::Cell::Short(s) => g(s, eravon_ui::tokens::Type::Body),
                table::Cell::Text(s) if Some(j) == words => g(s, eravon_ui::tokens::Type::Body),
                table::Cell::Pill(s, _) => eravon_ui::mark::pill_w(ui, s, false),
                table::Cell::PillLive(s, _) => eravon_ui::mark::pill_w(ui, s, true),
                table::Cell::Chev => if let table::Col::Px(p) = col.width { p } else { 0.0 },
                _ => 0.0,
            };
            if Some(j) == words {
                floor = floor.max(w);
            } else {
                need[j] = need[j].max(w);
            }
        }
    }
    let x = need.iter().sum::<f32>() + floor.min(tk::BODY_MIN_W) > room;
    ui.ctx().data_mut(|d| d.insert_temp(id, x));
    x
}

pub(super) fn seller_list_cols(heads: &[String; 6], no: table::Col) -> [table::Column<'_>; 7] {
    [
        table::col(&heads[0], no),
        table::col(&heads[1], who_col(eravon_ui::house::COL_WHO)),
        table::col(&heads[2], eravon_ui::house::REST),
        table::col_c(&heads[3], table::Col::Px(eravon_ui::house::COL_DEADLINE)),
        table::col_c(&heads[5], STATE_COL),
        table::col_r(&heads[4], table::Col::Auto { min: eravon_ui::house::COL_AMOUNT, max: f32::MAX }),
        table::CHEV,
    ]
}

pub(super) fn pct_of(bps: u64) -> String {
    crate::house::shown::figure::pct(bps)
}

pub(super) fn super_split(s: &str) -> String {
    split_raw(s).0
}

impl Win {
    pub(super) fn info_sheet(&mut self, ctx: &egui::Context) {
        let Some((title, rows)) = self.shell.desk.info.clone() else { return };
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let (_, hit, back) = Self::sheet_pick(ctx, "order-info", eravon_ui::metrics::MODAL_W, |ui, keys| {
            eravon_ui::sheet::title(ui, &crate::house::i18n::get_named(lang, title).0, "");
            for (k, v, mono) in &rows {
                let copy = t(crate::house::i18n::Key::OrdersCopy);
                if value_row(ui, k, v, *mono, (*mono && !v.is_empty()).then_some((copy.as_str(), true))) {
                    ui.ctx().copy_text(v.clone());
                    tell_copied(ui.ctx(), Some(v.clone()));
                }
            }
            Self::sheet_keys_n(keys, "", &[(&t(crate::house::i18n::Key::ToastClose), Role::Primary, true)]);
        });
        if hit.is_some() || back {
            self.shell.desk.info = None;
        }
    }

    pub(super) fn orders_page(&mut self, ui: &mut egui::Ui) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        if self.shell.desk.sh.seller.orders.as_ref().is_some_and(|o| !o.fresh_for(&self.shell.desk.addr)) && !self.shell.page_in_flight(crate::task::Kind::Orders) {
            self.shell.orders_load();
        }
        let Some(os) = self.shell.desk.sh.seller.orders.clone() else {
            if self.shell.page_in_flight(crate::task::Kind::Orders) {
                Self::home_skeleton(ui, 0);
            }
            let _ = &t;
            return;
        };
        if os.sel.is_some() {
            self.order_detail(ui, &os);
        } else {
            self.order_list(ui, &os);
        }
        self.paste_card(ui.ctx());
        self.info_sheet(ui.ctx());
        self.deliver_card(ui.ctx());
        self.refund_card(ui.ctx());
        self.evidence_card(ui.ctx());
        self.settle_card(ui.ctx());
    }

    pub(super) fn order_list(&mut self, ui: &mut egui::Ui, os: &crate::house::orders::Orders) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let (mut q, mut from, mut to) = (os.search.q.clone(), os.search.from.clone(), os.search.to.clone());
        let mut changed = false;
        let w = ui.available_width();
        let (row, _) = ui.allocate_exact_size(egui::vec2(w, eravon_ui::metrics::INPUT_H), egui::Sense::hover());
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
        child.spacing_mut().item_spacing.x = eravon_ui::metrics::S2;
        let qw = eravon_ui::house::search_beside_dates(w);
        changed |= input::search(&mut child, &mut q, &t(crate::house::i18n::Key::OrdersSearchHint), qw).changed();
        changed |= date_box(&mut child, "orders-from", &mut from, &t(crate::house::i18n::Key::DateFrom), crate::house::desk::wall_now());
        changed |= date_box(&mut child, "orders-to", &mut to, &t(crate::house::i18n::Key::DateTo), crate::house::desk::wall_now());
        if changed {
            let say = format!("{q} · {from} · {to}");
            if q.is_empty() && from.is_empty() && to.is_empty() {
                self.step(Step::OrderSearchOff, &[]);
            } else {
                let _ = say;
                self.step(Step::OrderSearch, &[("q", &q), ("from", &from), ("to", &to)]);
            }
        }
        let mut open: Option<String> = None;
        if let (Some(Ok(_)), Some(u)) = (&os.table, &os.unscanned) {
            states::err_box(ui, "orders-unscanned", &t(crate::house::i18n::Key::OrdersScanRefused), &t(crate::house::i18n::Key::HomeUnsyncedNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&u.name, &u.detail));
        }
        match &os.table {
            Some(Err(s)) => states::err_box(ui, "orders", &t(crate::house::i18n::Key::BoListFailed), &t(crate::house::i18n::Key::HomeUnsyncedNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&s.name, &s.detail)),
            Some(Ok(_)) => {
                let shown = os.shown();
                let heads = [t(crate::house::i18n::Key::OrdersColNo), t(crate::house::i18n::Key::IdSeatGrantee), t(crate::house::i18n::Key::PlTitle), t(crate::house::i18n::Key::OrdersColDeadline), t(crate::house::i18n::Key::OrdersAmount), t(crate::house::i18n::Key::SetZkState)];
                let cols_of = |lean: bool| seller_list_cols(&heads, number_col(ui, shown.iter().map(|r| no_shown(lean, &r.number))));
                let row_of = |lean: bool, i: usize| {
                        let r = &shown[i];
                        let product = crate::house::shown::order::product_name(r, lang);
                        let product = match &r.series {
                            Some(x) => crate::fill_in!(lang, crate::house::i18n::Key::OrdersSeriesStage; product, x.stage.to_string(), x.stages.to_string()),
                            None => product,
                        };
                        let cells = vec![
                            table::Cell::Mono(no_shown(lean, &r.number)),
                            party_cell(&r.label, &r.party),
                            table::Cell::Text(product),
                            table::Cell::Mono(day_or(r.deadline)),
                            if self.shell.opening_now(r) { state_cell(&self.shell.seen_now((*r).clone()), lang) } else { state_cell(r, lang) },
                            table::Cell::Amount(crate::house::coin::amount_tip(r.chain_id, lang, &r.amount, r.decimals, &r.token)),
                            table::Cell::Chev,
                        ];
                        table::Row { cells, click: true, gone: false, on: false }
                };
                let lean = squeezed(ui, "orders", self.shell.desk.rows_gen, &cols_of(false), shown.len(), |i| row_of(false, i));
                let cols = cols_of(lean);
                let empty = if os.search.on { t(crate::house::i18n::Key::OrdersNoHit) } else { t(crate::house::i18n::Key::HomeNone) };
                if let Some(i) = (!self.none_yet(ui, crate::task::Kind::Orders, shown.len())).then(|| table::table_with(ui, "orders", table::Spec::new(&cols, self.shell.desk.rows_gen).head(true).empty(&empty), shown.len(), |i| row_of(lean, i))).and_then(|h| h.clicked) {
                    open = Some(shown[i].instance.clone());
                }
            }
            None => Self::home_skeleton(ui, 0),
        }
        if let Some(i) = open {
            let (v, now) = (i.clone(), self.shell.desk.now());
            let _ = (i, now);
            self.step(Step::OrderRow, &[("instance", &v)]);
        }
    }

    pub(super) fn order_detail(&mut self, ui: &mut egui::Ui, os: &crate::house::orders::Orders) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let sel = os.sel.clone().unwrap_or_default();
        let r = match os.table.as_ref() {
            None => {
                Self::home_skeleton(ui, 0);
                return;
            }
            Some(Err(e)) => {
                states::err_box(ui, "order-table", &t(crate::house::i18n::Key::BoListFailed), &t(crate::house::i18n::Key::HomeUnsyncedNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail));
                return;
            }
            Some(Ok(rows)) => match rows.iter().find(|r| r.instance.eq_ignore_ascii_case(&sel)) {
                Some(r) => self.shell.seen_now(r.clone()),
                None => {
                    states::err_box(ui, "order-none", &t(crate::house::i18n::Key::OrdersNotInTable), &t(crate::house::i18n::Key::OrdersNoneNext), &t(crate::house::i18n::Key::U3RawError), &format!("E_ORDERS_NONE · {sel}"));
                    return;
                }
            },
        };
        if let Some(inner) = os.open.inner {
            self.order_inner(ui, os, &r, inner);
            return;
        }
        {
            let goods = crate::house::shown::order::product_name(&r, lang);
            let number = r.number.clone();
            let mut sub = format!("{number} · {}", crate::house::coin::pair(r.chain_id, lang, &r.amount, r.decimals, &r.token).0);
            if let Some(w) = state_why(&r, lang) {
                sub = format!("{sub} · {w}");
            }
            Self::hero(ui, &goods, &sub, &[card::HeroPill { live: crate::house::shown::order::state_busy(&r), ..hero_pill(&state_say(&r, lang), state_tone(&r)) }]);
        }
        let has_dispute = os.open.detail.as_ref().is_some_and(|d| d.dispute.is_some());
        let tabs: Vec<crate::house::orders::Tab> = crate::house::orders::Tab::ALL.into_iter().filter(|x| *x != crate::house::orders::Tab::Dispute || has_dispute).collect();
        let labels: Vec<String> = tabs.iter().map(|x| crate::house::i18n::get_named(lang, x.key()).0).collect();
        let refs: Vec<&str> = labels.iter().map(|x| x.as_str()).collect();
        let at = tabs.iter().position(|x| *x == os.open.tab).unwrap_or(0);
        if let Some(i) = super::chatcard::tabs_with_unread(ui, &refs.join("\u{1f}"), &refs, at, crate::house::post::page::unread_here(&self.shell.desk.post, &r.instance), crate::house::post::page::muted_here(&self.shell.desk.post, &r.instance)) {
            let tab = tabs[i];
            self.step(Step::OrderTab, &[("v", tab.word())]);
        }
        let reading = self.shell.key_busy(crate::task::Kind::Orders, Step::ComplaintWrite);
        self.complaint_sheet(ui.ctx(), &r.instance, os.open.complaint.as_ref(), os.said.as_ref(), reading);
        match tabs.get(at).copied().unwrap_or_default() {
            crate::house::orders::Tab::Overview => self.overview_tab(ui, os, &r),
            crate::house::orders::Tab::Delivery => self.delivery_tab(ui, os, &r),
            crate::house::orders::Tab::Dispute => self.dispute_tab(ui, os),
            crate::house::orders::Tab::Record => self.record_tab(ui, os),
            crate::house::orders::Tab::Fee => self.fee_tab(ui, os, &r),
            crate::house::orders::Tab::Messages => {
                let i = r.instance.clone();
                self.chat_tab(ui, &i);
            }
        }
    }

    fn order_inner(&mut self, ui: &mut egui::Ui, os: &crate::house::orders::Orders, r: &eravon_orders::table::Row, inner: crate::house::orders::Inner) {
        use super::casepages::Asked;
        use crate::house::orders::Inner;
        let lang = crate::lang::lang();
        let coin = |x: &str| crate::house::coin::amount(r.chain_id, lang, x, r.decimals, &r.token, crate::house::coin::Form::Full);
        let names = |a: &str| self.cand_label(a);
        let asked = match inner {
            Inner::Judge(tab) => {
                let fee = os.open.detail.as_ref().map(|d| d.fee.clone()).unwrap_or_default();
                let fees = super::casepages::Fees { premium: coin(&fee.judge_fee), lf: coin(&fee.lf.0), deposit: coin(&fee.deposit) };
                let guild = os.open.bench.as_ref().and_then(|b| b.as_ref().ok()).and_then(|b| match &b.track {
                    crate::house::case::Track::Guild(g) => Some(self.cand_label(g)),
                    crate::house::case::Track::Named(_) => None,
                });
                super::casepages::bench_page(ui, tab, os.open.bench.as_ref(), os.open.judge.as_ref(), guild.as_deref(), &fees, r.chain.as_ref())
            }
            Inner::Docs(tab) => {
                let goods = crate::house::shown::order::product_name(r, crate::lang::lang());
                let number = r.number.clone();
                super::casepages::papers_page(ui, tab, os.open.papers.as_ref(), &goods, &number, &coin, &names)
            }
            Inner::History => {
                super::history::page(ui, lang, "order-history", &r.buyer, &os.open.history, self.shell.house_in_flight(crate::task::Kind::History));
                None
            }
            Inner::Lapse => {
                if let Some(Ok(b)) = os.open.bench.as_ref() {
                    if let Ok(q) = &b.quote {
                        let (who, guild) = match &b.track {
                            crate::house::case::Track::Guild(g) => (self.cand_label(g), true),
                            crate::house::case::Track::Named(j) => (os.open.judge.as_ref().and_then(|c| c.as_ref().ok()).and_then(|c| c.name.clone()).unwrap_or_else(|| self.cand_label(j)), false),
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
            Some(Asked::Export) => self.step(Step::OrderExport, &[]),
            Some(Asked::Text(_)) | Some(Asked::CheckImage) | None => {}
        }
    }

    pub(super) fn cand_label(&self, a: &str) -> String {
        self.shell.cand_label(a)
    }

    pub(super) fn open_foreign(&mut self, k: &'static str) {
        self.open_foreign_of(k, None);
    }

    pub(super) fn open_foreign_of(&mut self, k: &'static str, member: Option<&str>) {
        match member {
            Some(a) => self.step(Step::UrlOpen, &[("k", k), ("a", a)]),
            None => self.step(Step::UrlOpen, &[("k", k)]),
        }
        self.shell.desk.sh.open_asked(k, &crate::house::platform::open_url);
    }

    pub(super) fn overview_tab(&mut self, ui: &mut egui::Ui, os: &crate::house::orders::Orders, r: &eravon_orders::table::Row) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(d) = &os.open.detail else { return };
        let ov = &d.overview;
        let order = os.order.clone();
        let co = os.company;
        let locked = past_locked(r.past);
        let can = !locked && self.write_banner(ui, crate::house::shell::Write::order(co, r.chain_id));
        let why = past_why(locked, lang);
        let acts = crate::house::orders::shown_acts(r);
        let has = |a: eravon_orders::status::Act| acts.contains(&a);
        let face = os.open.face.as_ref().and_then(|f| f.as_ref().ok());
        let live = face.is_some_and(|f| f.word != "closed");
        let disputed = face.is_some_and(|f| f.disputed) && live;
        let done = eravon_orders::table::done(r);
        let pending = os.order.as_ref().is_some_and(|o| o.pending_at().is_some());
        let named = self.cand_label(&ov.judge.addr);
        let judge = match (ov.judge.addr.is_empty(), d.chosen.as_deref()) {
            (true, Some(c)) => self.cand_label(c),
            (true, None) => t(crate::house::i18n::Key::OrdersFacePendingRedraw),
            (false, _) => format!("{} · {}", named, crate::house::i18n::judge_state(lang, ov.judge.state)),
        };
        #[derive(Clone, Copy, PartialEq)]
        enum Main {
            Deliver,
            Refund,
            Advance,
            Evidence,
            Export,
            Open,
            Nothing,
        }
        let ready = os.open.co.is_none() && order.as_ref().is_some_and(|o| o.state == eravon_watch::order::State::Ready) && r.chain.is_none();
        let lead = r.status.as_ref().ok().and_then(eravon_orders::status::Status::lead).filter(|a| has(*a));
        let head_advance = r.status.as_ref().ok().and_then(eravon_orders::status::Status::second).is_some_and(|a| a == eravon_orders::status::Act::Advance && has(a));
        let main = if has(eravon_orders::status::Act::Deliver) {
            Main::Deliver
        } else if lead == Some(eravon_orders::status::Act::Refund) {
            Main::Refund
        } else if lead == Some(eravon_orders::status::Act::Advance) {
            Main::Advance
        } else if disputed {
            Main::Evidence
        } else if done {
            Main::Export
        } else if ready && !pending {
            Main::Open
        } else {
            Main::Nothing
        };
        let late = r.status.as_ref().is_ok_and(|s| crate::house::shown::order::overdue(s.word));
        let (glyph, tint) = match (done, disputed || late) {
            (true, _) => (Glyph::Ok, card::Tint::Ok),
            (_, true) => (Glyph::Warn, card::Tint::Warn),
            _ => (Glyph::Receipt, card::Tint::Blue),
        };
        let deadline = if r.deadline == 0 { String::new() } else { format!("{} {}", t(crate::house::i18n::Key::OrdersColDeadline), day_or(r.deadline)) };
        let (mut main_hit, mut second_hit) = (false, false);
        let watch = order.as_ref().map(|o| crate::house::orders::line(r.chain_id, o));
        card::form(ui, |ui, f| {
            let opening = r.status.as_ref().is_ok_and(|s| s.word == eravon_orders::status::Word::Opening);
            let sent = order.as_ref().and_then(|o| o.pending()).filter(|_| opening).map(|(_, tx)| crate::house::i18n::filln_in(lang, crate::house::i18n::Key::OrdersSentWaiting, &[&eravon_orders::table::short(&tx)]));
            let head_sub = sent.or_else(|| (!opened(r)).then(|| state_why(r, lang)).flatten()).or_else(|| crate::house::shown::order::overdue_line(r, true, lang)).unwrap_or_else(|| deadline.clone());
            f.summary(ui, glyph, tint, &crate::house::shown::order::state_head(r, lang), past_pill(r, lang).as_deref().map(|p| (Mark::Todo, p)), &head_sub, |ui| {
                let (label, role, on) = match main {
                    Main::Deliver => (t(crate::house::i18n::Key::OrdersDeliverKey), Role::Guide, can),
                    Main::Refund => (t(crate::house::i18n::Key::OrdersRefundKey), Role::Guide, can),
                    Main::Advance => (t(crate::house::i18n::Key::BoActAdvance), Role::Guide, can),
                    Main::Evidence => (t(crate::house::i18n::Key::OrdersEvidenceKey), Role::Guide, can && os.order.is_some()),
                    Main::Export => (t(crate::house::i18n::Key::IdExportGroup), Role::Secondary, true),
                    Main::Open => (t(crate::house::i18n::Key::OrdersOpenKey), Role::Guide, can),
                    Main::Nothing => return,
                };
                let step = match main {
                    Main::Deliver => Step::DeliverOpen,
                    Main::Refund => Step::RefundOpen,
                    Main::Advance => Step::OrderAdvance,
                    Main::Evidence => Step::EvidenceOpen,
                    Main::Export => Step::OrderExport,
                    _ => Step::OrderDeploy,
                };
                let busy = self.shell.key_busy(crate::task::Kind::Orders, step);
                main_hit = key::show(ui, key::Key::new(&label, role).enabled(on && !busy).phase(self.shell.key_phase(crate::task::Kind::Orders, step)).why(&why)).clicked();
                if head_advance && main != Main::Advance {
                    let busy = self.shell.key_busy(crate::task::Kind::Orders, Step::OrderAdvance);
                    second_hit = key::show(ui, key::Key::new(&t(crate::house::i18n::Key::BoActAdvance), Role::Secondary).enabled(can && !busy).phase(self.shell.key_phase(crate::task::Kind::Orders, Step::OrderAdvance)).why(&why)).clicked();
                }
            });
            f.facts(ui, &[
                (&t(crate::house::i18n::Key::OrdersAmount), card::Fact::Amount(&crate::house::coin::amount_tip(r.chain_id, lang, &r.amount, r.decimals, &r.token))),
                (&t(crate::house::i18n::Key::PlCands), card::Fact::Text(&judge)),
                (&t(crate::house::i18n::Key::BoKvPlaced), card::Fact::Mono(&eravon_orders::when::day(r.placed))),
            ]);
            if let Some(x) = crate::house::shown::order::outcome(r, &d.overview.terms, lang) {
                f.info(ui, &t(crate::house::i18n::Key::OrdersResult), card::Show::Text(&x));
            }
        });
        if second_hit {
            self.step(Step::OrderAdvance, &[]);
        }
        if main_hit {
            match main {
                Main::Deliver => self.step(Step::DeliverOpen, &[]),
                Main::Refund => self.step(Step::RefundOpen, &[]),
                Main::Advance => self.step(Step::OrderAdvance, &[]),
                Main::Evidence => self.step(Step::EvidenceOpen, &[]),
                Main::Export => self.step(Step::OrderExport, &[]),
                Main::Open => self.step(Step::OrderDeploy, &[]),
                Main::Nothing => {}
            }
        }
        let explorer = eravon_literals::constants::explorer_of(r.chain_id, &r.instance);
        let (mut rename, mut goods_doc, mut bench, mut history, mut browse) = (false, false, false, false, false);
        card::section(ui, &t(crate::house::i18n::Key::GoodsBasics), "", |ui| {
            let copied = card::form(ui, |ui, f| {
                let copied = f.info(ui, &t(crate::house::i18n::Key::OrdersColNo), card::Show::CopyAs(&r.number, &r.instance));
                let product = crate::house::shown::order::product_name(r, lang);
                f.info(ui, &t(crate::house::i18n::Key::PlTitle), card::Show::Text(&product));
                if watch.is_some() && !opened(r) {
                    let say = state_why(r, lang).unwrap_or_else(|| state_say(r, lang));
                    let lead = if crate::house::shown::order::state_busy(r) { Mark::Busy } else { tone_mark(state_tone(r)) };
                    f.info(ui, &t(crate::house::i18n::Key::SetZkState), card::Show::Mark(lead, &say));
                }
                rename = Self::party_row(ui, f, &t(crate::house::i18n::Key::IdSeatGrantee), &r.party, &r.label);
                history = f.go(ui, &t(crate::house::i18n::Key::PlHistory), "", !r.buyer.is_empty(), "").clicked();
                goods_doc = f.go(ui, &t(crate::house::i18n::Key::OrdersGoodsDetail), &t(crate::house::i18n::Key::CaseFrozen), os.order.is_some(), "").clicked();
                bench = f.go(ui, &t(crate::house::i18n::Key::PlCands), &judge, os.order.is_some(), "").clicked();
                copied
            });
            tell_copied(ui.ctx(), copied);
        });
        if rename {
            self.party_open(&r.party, &r.label);
        }
        if history {
            self.step(Step::OrderHistory, &[]);
        }
        if goods_doc {
            self.step(Step::OrderTerms, &[("v", "open")]);
        }
        if bench {
            self.step(Step::CaseJudge, &[("tab", "0")]);
        }
        let Some(o) = order else {
            states::banner(ui, states::Banner::Note, &t(crate::house::i18n::Key::OrdersNoRecord), |_| ());
            if explorer.is_some() {
                card::section(ui, &t(crate::house::i18n::Key::OrdersOps), "", |ui| card::form(ui, |ui, f| browse = explorer_last(ui, f)));
            }
            if browse {
                self.open_foreign(crate::house::opens::EXPLORER);
            }
            self.overview_tail(ui, os, r);
            return;
        };
        let (_, gap_row) = crate::house::orders::line(crate::house::coin::home(&self.shell.settings), &o);
        let face_say = matches!(&os.open.face, Some(Ok(f)) if !f.say.is_empty() || f.redraw.is_some() || f.sweep.is_some()) || matches!(&os.open.face, Some(Err(_)));
        let pend = o.pending().zip(o.pending_at());
        let paste = has(eravon_orders::status::Act::PasteConfirm);
        if gap_row.is_some() || !o.note.is_empty() || (!o.notice.is_empty() && o.notice != o.note) || face_say || pend.is_some() || paste {
            let mut ask: Option<crate::house::action::Action> = None;
            let mut sig = os.open.sig_confirm.clone();
            let mut sig_go = false;
            let mut view_tx: Option<String> = None;
            card::section(ui, &t(crate::house::i18n::Key::OrdersProgress), "", |ui| {
                card::form(ui, |ui, f| {
                    let mut raw: Vec<String> = Vec::new();
                    let one = |f: &mut card::Form, ui: &mut egui::Ui, words: &str| {
                        if !words.is_empty() {
                            let _ = f.line(ui, None, words, "", false, false, c(C::Ink), |_| ());
                        }
                    };
                    if let Some(g) = &gap_row {
                        one(f, ui, &crate::house::i18n::library(lang, g));
                    }
                    if !o.note.is_empty() {
                        match drew_tx(&o.note) {
                            Some(tx) => {
                                let (_, hit) = f.line(ui, Some(card::Lead::Mark(Mark::Ok)), &t(crate::house::i18n::Key::OrdersDrew), "", false, false, c(C::Ink), |ui| key::show(ui, key::Key::new(&t(crate::house::i18n::Key::OrdersViewTx), Role::Secondary)).clicked());
                                if hit {
                                    view_tx = Some(tx.to_string());
                                }
                            }
                            None if o.note == eravon_watch::send::EXPIRED_NOTE && !o.expire_tx.is_empty() => {
                                let amount = crate::house::coin::pair(crate::house::coin::home(&self.shell.settings), lang, &o.balance, eravon_watch::units::of(&o), &o.token).0;
                                one(f, ui, &crate::house::i18n::filln_in(lang, crate::house::i18n::Key::OrdersExpiredDone, &[&amount, &eravon_orders::table::short(&o.buyer_payout), &eravon_orders::table::short(&o.expire_tx)]));
                            }
                            None if !opened(r) && state_why(r, lang).is_some() => {}
                            None => one(f, ui, &note_say(r, &o.note, lang)),
                        }
                        raw.push(o.note.clone());
                    }
                    if !o.notice.is_empty() && o.notice != o.note {
                        raw.push(o.notice.clone());
                    }
                    match &os.open.face {
                        Some(Ok(fv)) => {
                            if !fv.say.is_empty() {
                                let m = if fv.word == "resigned" { Mark::Bad } else { Mark::Warn };
                                f.info(ui, &t(crate::house::i18n::Key::SetZkState), card::Show::Mark(m, &crate::house::i18n::library(lang, &fv.say)));
                            }
                            for s in [&fv.redraw, &fv.sweep].into_iter().flatten() {
                                one(f, ui, &said_line(&s.name, &crate::house::refusal::line(lang, &s.name, &s.detail)));
                                raw.push(raw_of(&s.name, &s.detail));
                            }
                        }
                        Some(Err(s)) => {
                            one(f, ui, &said_line(&s.name, &crate::house::refusal::line(lang, &s.name, &s.detail)));
                            raw.push(raw_of(&s.name, &s.detail));
                        }
                        None => {}
                    }
                    if !raw.is_empty() {
                        let head = t(crate::house::i18n::Key::ToastDetail);
                        let rows: Vec<(&str, kv::Val)> = raw.iter().map(|x| (head.as_str(), kv::Val::Mono(x.clone()))).collect();
                        let (detail, widest) = detail_rows_of(ui, &rows);
                        let copied = f.details(ui, "orders-progress-raw", &head, &detail, widest);
                        tell_copied(ui.ctx(), copied);
                    }
                    if let Some(((what, tx), _)) = &pend {
                        let title = crate::house::shown::queue::what_word(lang, what);
                        let sub = crate::house::i18n::filln(crate::house::i18n::Key::OrdersNoteSentWaiting, &[&eravon_orders::table::short(tx)]);
                        let _ = f.line(ui, Some(card::Lead::Mark(Mark::Busy)), &title, &sub, false, false, c(C::Ink), |ui| {
                            let (bump, void) = (crate::house::action::Action::PendingBump, crate::house::action::Action::PendingVoid);
                            let free = |s| can && !self.shell.key_busy(crate::task::Kind::Orders, s);
                            if key::show(ui, key::Key::new(&crate::house::i18n::get_named(lang, "orders.bumpKey").0, Role::Secondary).enabled(free(bump)).phase(self.shell.key_phase(crate::task::Kind::Orders, bump)).why(&why)).clicked() {
                                ask = Some(crate::house::action::Action::PendingBump);
                            }
                            if key::show(ui, key::Key::new(&t(crate::house::i18n::Key::OrdersVoidKey), Role::Secondary).enabled(free(void)).phase(self.shell.key_phase(crate::task::Kind::Orders, void)).why(&why)).clicked() {
                                ask = Some(crate::house::action::Action::PendingVoid);
                            }
                        });
                    }
                    if paste {
                        f.field(ui, &t(crate::house::i18n::Key::OrdersSigHint), None, None, |ui, w| {
                            let live = can && (!sig.trim().is_empty() || eravon_dispute::settle::takes_empty(eravon_dispute::settle::Paste::Confirm));
                            let _ = w;
                            sig_go = width::line_then(ui, &mut sig, &t(crate::house::i18n::Key::OrdersSigHint), false, |ui| key::show(ui, key::Key::new(&t(crate::house::i18n::Key::OrdersSigConfirm), Role::Commit).enabled(live && !self.shell.key_busy(crate::task::Kind::Orders, Step::SigConfirm)).phase(self.shell.key_phase(crate::task::Kind::Orders, Step::SigConfirm))).clicked()).1;
                        });
                    }
                });
            });
            if let Some(x) = self.shell.desk.sh.seller.orders.as_mut() {
                if x.open.sig_confirm != sig {
                    x.open.sig_confirm = sig.clone();
                }
                if ask.is_some() {
                    x.pending_ask = ask;
                }
            }
            if sig_go {
                let v = sig.clone();
                self.step(Step::SigConfirm, &[("v", &v)]);
            }
            if let Some(tx) = view_tx {
                let at = self.shell.desk.sh.seller.home.as_ref().and_then(|h| h.activity.as_ref().ok()).and_then(|v| v.iter().find(|a| a.tx.eq_ignore_ascii_case(&tx))).map_or(0, |a| a.at);
                let number = r.number.clone();
                self.shell.desk.act_open = Some((format!("{number} {}", t(crate::house::i18n::Key::OrdersDrew)), at, tx));
            }
        }
        self.activity_sheet(ui.ctx());
        self.pending_sheet(ui.ctx(), os, can);
        let unopened = !matches!(o.state, eravon_watch::order::State::Deployed | eravon_watch::order::State::Expired | eravon_watch::order::State::Revoked | eravon_watch::order::State::Cancelled);
        let mut go: Option<Step> = None;
        card::section(ui, &t(crate::house::i18n::Key::OrdersOps), "", |ui| {
            card::form(ui, |ui, f| {
                let free = |s: Step| can && !self.shell.key_busy(crate::task::Kind::Orders, s);
                if os.open.co.is_some() && unopened && f.go(ui, &t(crate::house::i18n::Key::OrdersCompanyOpenKey), "", free(Step::OrderCompanyOpen), &why).clicked() {
                    go = Some(Step::OrderCompanyOpen);
                }
                if ready && main != Main::Open && f.go(ui, &t(crate::house::i18n::Key::OrdersOpenKey), "", free(Step::OrderDeploy), &why).clicked() {
                    go = Some(Step::OrderDeploy);
                }
                if main != Main::Advance && !head_advance && (has(eravon_orders::status::Act::Advance) || d.advance.as_ref().is_some_and(|a| a.as_ref().is_ok_and(|x| x.ran_out()))) && f.go(ui, &t(crate::house::i18n::Key::BoActAdvance), "", free(Step::OrderAdvance), &why).clicked() {
                    go = Some(Step::OrderAdvance);
                }
                if done && main != Main::Export && f.go(ui, &t(crate::house::i18n::Key::IdExportGroup), "", true, "").clicked() {
                    go = Some(Step::OrderExport);
                }
                if has(eravon_orders::status::Act::Deliver) && main != Main::Deliver && f.go(ui, &t(crate::house::i18n::Key::OrdersDeliverKey), "", can, &why).clicked() {
                    go = Some(Step::DeliverOpen);
                }
                let signed = os.order.as_ref().filter(|_| os.open.co_err.is_none()).map(|_| Ok(os.open.co.clone()));
                if crate::house::complaint::seller_may(r, signed).is_ok() && f.go(ui, &t(crate::house::i18n::Key::OrdersComplain), "", true, "").clicked() {
                    go = Some(Step::ComplaintOpen);
                }
                if crate::house::shown::order::terms_exportable(r) && f.go(ui, &t(crate::house::i18n::Key::TermsExport), "", true, "").clicked() {
                    go = Some(Step::TermsExport);
                }
                if explorer.is_some() {
                    browse = explorer_last(ui, f);
                }
            });
        });
        if browse {
            self.open_foreign(crate::house::opens::EXPLORER);
        }
        match go {
            Some(Step::ComplaintOpen) => self.complaint_start(),
            Some(Step::TermsExport) => {}
            Some(s) => self.step(s, &[]),
            None => {}
        }
        self.terms_export_sheet(ui.ctx(), go == Some(Step::TermsExport));
        if let (Some(Ok(p)), false) = (&os.open.exported, os.open.originals.is_empty()) {
            details_card(ui, "order-proposal", &[(&t(crate::house::i18n::Key::GoodsProposalAt), kv::Val::Mono(p.clone())), (&t(crate::house::i18n::Key::OrdersOriginals), kv::Val::Mono(os.open.originals.join("\n")))]);
        }
        if !os.open.detail.as_ref().is_some_and(|d| d.dispute.is_some()) {
            self.entries_area(ui, os);
        }
        self.overview_tail(ui, os, r);
    }

    fn pending_sheet(&mut self, ctx: &egui::Context, os: &crate::house::orders::Orders, can: bool) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let (Some(step), Some(o)) = (os.pending_ask, os.order.as_ref()) else { return };
        let (Some((_, tx)), Some(at)) = (o.pending(), o.pending_at()) else { return };
        let (title, go) = if step == crate::house::action::Action::PendingBump {
            (crate::house::i18n::Key::OrdersBumpTitle, crate::house::i18n::Key::U3BumpKey)
        } else {
            (crate::house::i18n::Key::OrdersVoidTitle, crate::house::i18n::Key::OrdersVoidKey)
        };
        let (_, ok, back) = Self::sheet_with(ctx, "orders-pending", eravon_ui::metrics::MODAL_W, |ui, keys| {
            eravon_ui::sheet::title(ui, &crate::house::i18n::get(lang, title).0, "");
            let copied = card::form(ui, |ui, f| {
                let c = f.info(ui, &t(crate::house::i18n::Key::SendTx), card::Show::Short(&tx));
                f.info(ui, "nonce", card::Show::Mono(&at.nonce.to_string()));
                c
            });
            tell_copied(ui.ctx(), copied);
            Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&crate::house::i18n::get(lang, go).0, Role::Primary, can)));
        });
        if ok || back {
            if let Some(x) = self.shell.desk.sh.seller.orders.as_mut() {
                x.pending_ask = None;
            }
        }
        if ok {
            self.step(step, &[]);
        }
    }

    pub(super) fn overview_tail(&mut self, ui: &mut egui::Ui, os: &crate::house::orders::Orders, r: &eravon_orders::table::Row) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let keys = [t(crate::house::i18n::Key::OrdersColNo), t(crate::house::i18n::Key::OrdersAmount), t(crate::house::i18n::Key::OrdersKvCase), t(crate::house::i18n::Key::SetContractAddr), t(crate::house::i18n::Key::OrdersKvBuyerAddr), t(crate::house::i18n::Key::OrdersKvJudgeAddr), t(crate::house::i18n::Key::PlToken), t(crate::house::i18n::Key::OrdersKvStateRaw)];
        let mut rows = vec![
            (keys[1].as_str(), kv::Val::Text(crate::house::coin::amount(r.chain_id, crate::lang::lang(), &r.amount, r.decimals, &r.token, crate::house::coin::Form::Full))),
            (keys[2].as_str(), kv::Val::Mono(r.case_id.clone())),
            (keys[3].as_str(), kv::Val::Mono(r.instance.clone())),
            (keys[4].as_str(), kv::Val::Mono(r.buyer.clone())),
            (keys[5].as_str(), kv::Val::Mono(os.open.detail.as_ref().map(|d| d.overview.judge.addr.clone()).unwrap_or_default())),
            (keys[6].as_str(), kv::Val::Mono(r.token.clone())),
        ];
        if let Some(x) = state_raw(r) {
            rows.push((keys[7].as_str(), kv::Val::Figure(x)));
        }
        let led = crate::house::orders::shown_acts(r).contains(&eravon_orders::status::Act::Refund) && r.status.as_ref().ok().and_then(eravon_orders::status::Status::lead) == Some(eravon_orders::status::Act::Refund);
        let refund = matches!(&os.open.face, Some(Ok(f)) if f.refundable) && !led;
        let mut hit = false;
        let copied = card::form(ui, |ui, f| {
            let (detail, widest) = detail_rows_of(ui, &rows);
            let c = f.details(ui, "order-details", &t(crate::house::i18n::Key::SetEvidence), &detail, widest);
            c
        });
        tell_copied(ui.ctx(), copied);
        if refund && past_locked(r.past) {
            card::form(ui, |ui, f| {
                let _ = f.go(ui, &t(crate::house::i18n::Key::OrdersRefundKey), "", false, &past_why(true, lang));
            });
        } else if refund {
            card::form(ui, |ui, f| {
                hit = f.danger(ui, &t(crate::house::i18n::Key::OrdersRefundKey)).clicked();
            });
        }
        if hit {
            self.step(Step::RefundOpen, &[]);
        }
    }

    pub(super) fn delivery_tab(&mut self, ui: &mut egui::Ui, os: &crate::house::orders::Orders, r: &eravon_orders::table::Row) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(d) = &os.open.detail else { return };
        let mut open_file: Option<Vec<(String, String, bool)>> = None;
        let dl = &d.delivery;
        let mut save = false;
        let mut deliver = false;
        if dl.done {
            match &dl.hand_over {
                Some(Ok(h)) if h.ready => states::banner(ui, states::Banner::Ok, &t(crate::house::i18n::Key::OrdersHandReady), |_| ()),
                Some(Ok(_)) => states::banner(ui, states::Banner::Note, &t(crate::house::i18n::Key::OrdersHandWait), |_| ()),
                Some(Err((n, d))) => said_banner(ui, "orders-said-2", lang, n, d),
                None => {}
            }
            card::section(ui, &t(crate::house::i18n::Key::OrdersDeliverKey), "", |ui| {
                let copied = card::form(ui, |ui, f| {
                    let at = if dl.at == 0 { String::new() } else { eravon_orders::when::minute(dl.at) };
                    f.info(ui, &t(crate::house::i18n::Key::OrdersKvDelivered), card::Show::Mono(&at));
                    if !dl.note.is_empty() {
                        f.info(ui, &t(crate::house::i18n::Key::BoNote), card::Show::Text(&dl.note));
                    }
                    let mut rows: Vec<(&str, kv::Val)> = Vec::new();
                    let tx_label = t(crate::house::i18n::Key::SendTx);
                    let block_label = t(crate::house::i18n::Key::OrdersClaimBlock);
                    if !dl.tx.is_empty() {
                        rows.push((&tx_label, kv::Val::Mono(dl.tx.clone())));
                    }
                    if let Some(Ok(h)) = &dl.hand_over {
                        rows.push((&block_label, kv::Val::Figure(thousands(h.claim_block))));
                    }
                    if rows.is_empty() {
                        return None;
                    }
                    let (detail, widest) = detail_rows_of(ui, &rows);
                    f.details(ui, "order-delivery-raw", &t(crate::house::i18n::Key::SetEvidence), &detail, widest)
                });
                tell_copied(ui.ctx(), copied);
            });
            let heads = [t(crate::house::i18n::Key::OrdersFileSheet), t(crate::house::i18n::Key::OrdersColBytes)];
            let cols = [table::col(&heads[0], eravon_ui::house::REST), table::col_r(&heads[1], table::Col::Px(eravon_ui::house::COL_AMOUNT)), table::CHEV];
            let generation = self.shell.desk.rows_gen;
            let none = matches!(&dl.files, Ok(f) if f.is_empty());
            if !none {
                card::section(ui, &t(crate::house::i18n::Key::OrdersFileSheet), "", |ui| match &dl.files {
                    Ok(files) => {
                        let make = |i: usize| {
                            let (n, b, _) = &files[i];
                            table::Row { cells: vec![table::Cell::Text(eravon_ui::width::file_name(n)), table::Cell::Mono(size_say(*b as u64)), table::Cell::Chev], click: true, gone: false, on: false }
                        };
                        if let Some(i) = table::table_with(ui, "order-files", table::Spec::new(&cols, generation).head(true), files.len(), make).clicked {
                            let (n, b, h) = &files[i];
                            open_file = Some(vec![(t(crate::house::i18n::Key::OrdersFileSheet), n.clone(), false), (t(crate::house::i18n::Key::OrdersColBytes), b.to_string(), true), (t(crate::house::i18n::Key::OrdersColSha), h.clone(), true)]);
                        }
                    }
                    Err((n, d)) => said_banner(ui, "orders-said-3", lang, n, d),
                });
            }
            if matches!(&dl.files, Ok(f) if !f.is_empty()) {
                card::form(ui, |ui, f| {
                    save = f.act(ui, &t(crate::house::i18n::Key::OrdersSaveOriginals), "", key::Key::new(&t(crate::house::i18n::Key::OrdersSaveKey), Role::Secondary).enabled(os.order.is_some())).clicked();
                });
            }
            if let Some(p) = &os.open.saved {
                for x in p {
                    states::okline(ui, Mark::Ok, &eravon_ui::width::file_name(x));
                }
            }
        } else {
            card::section(ui, &t(crate::house::i18n::Key::OrdersDeliverKey), "", |ui| {
                card::form(ui, |ui, f| {
                    f.info(ui, &t(crate::house::i18n::Key::SetZkState), card::Show::Text(&t(crate::house::i18n::Key::BoNotDelivered)));
                    f.info(ui, &t(crate::house::i18n::Key::OrdersColDeadline), card::Show::Mono(&day_or(dl.deadline)));
                    if crate::house::orders::acts(r).contains(&eravon_orders::status::Act::Deliver) {
                        deliver = f.act(ui, &t(crate::house::i18n::Key::OrdersDeliverKey), "", key::Key::new(&t(crate::house::i18n::Key::OrdersDeliverKey), Role::Guide).enabled(!r.past).why(&past_why(r.past, lang))).clicked();
                    }
                });
            });
        }
        if deliver {
            self.step(Step::DeliverOpen, &[]);
        }
        if save {
            let id = os.sel.clone().unwrap_or_default();
            match crate::house::seam::downloads(&self.shell.desk.sh.seller.field.home, &self.shell.desk.data) {
                Ok(base) => {
                    let dir = format!("{base}/{}", id.trim_start_matches("0x"));
                    self.step(Step::DeliverSave, &[("dir", &dir)]);
                }
                Err(s) => self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Bad, head: s.detail.clone(), next: crate::house::sync::next_of(&s), detail: Some(s.name.clone()) }),
            }
        }
        if os.open.sealable.is_some() || os.open.sealed.is_some() {
            self.seal_card(ui, os.open.judge.as_ref(), os.open.sealable.is_some(), os.open.sealed.as_ref(), Step::EvidenceJudge, Step::EvidenceSeal);
        }
        if let Some(td) = &os.open.todo {
            let mut copied_item: Option<&'static str> = None;
            card::section(ui, &crate::house::i18n::library(lang, eravon_deliver::todo::TODO_SAY), "", |ui| {
                card::form(ui, |ui, f| {
                    for (key, label, val) in [
                        ("grantee", t(crate::house::i18n::Key::OrdersGrantee), td.grantee.clone()),
                        ("work", t(crate::house::i18n::Key::OrdersWork), td.work.clone()),
                        ("terms", t(crate::house::i18n::Key::OrdersTerms), td.terms_hash.clone()),
                    ] {
                        if f.info(ui, &label, card::Show::Short(&val)).is_some() {
                            copied_item = Some(key);
                        }
                    }
                });
            });
            if let Some(key) = copied_item {
                let val = match key {
                    "grantee" => td.grantee.clone(),
                    "work" => td.work.clone(),
                    _ => td.terms_hash.clone(),
                };
                if let Some(x) = self.shell.desk.sh.seller.orders.as_mut() {
                    x.copied = Some(val.clone());
                }
                tell_copied(ui.ctx(), Some(val));
                self.shell.desk.tr.push(crate::house::action::Action::TodoCopy, eravon_deliver::mark::FEATURE, key.into());
                self.shell.desk.flush();
            }
        }
        if let Some(rows) = open_file {
            self.shell.desk.info = Some(("orders.fileSheet", rows));
            self.shell.desk.tr.push(crate::house::action::Action::OrderInfo, eravon_orders::mark::FEATURE, "文件".into());
            self.shell.desk.flush();
        }
    }

    pub(super) fn dispute_tab(&mut self, ui: &mut egui::Ui, os: &crate::house::orders::Orders) {
        let lang = crate::lang::lang();
        let past = past_locked(os.open_past());
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(x) = os.open.detail.as_ref().and_then(|d| d.dispute.clone()) else { return };
        let mut open_own: Option<u64> = None;
        let can = !past && self.write_banner(ui, os.write());
        let why = past_why(past, lang);
        card::section(ui, &t(crate::house::i18n::Key::OrdersClaimSection), "", |ui| {
            card::form(ui, |ui, f| {
                f.info(ui, &t(crate::house::i18n::Key::OrdersKvDisputed), card::Show::Mono(&eravon_orders::when::minute(x.at)));
                f.info(ui, &t(crate::house::i18n::Key::BoRuleBy), card::Show::Mono(&day_or(x.deadline)));
                f.info(ui, &t(crate::house::i18n::Key::OrdersBuyerLf), card::Show::Text(&crate::house::orders::money(crate::house::coin::home(&self.shell.settings), lang, os.order.as_ref(), &x.lf)));
            });
        });
        card::section(ui, &t(crate::house::i18n::Key::OrdersEvidence), "", |ui| {
            if x.evidence.is_empty() {
                card::form(ui, |ui, f| f.info(ui, &t(crate::house::i18n::Key::OrdersEvidence), card::Show::Empty(&t(crate::house::i18n::Key::OrdersNoEvidence))));
                return;
            }
            let copied = card::form(ui, |ui, f| {
                let mut own = 0u64;
                let mut copied = None;
                let (ml, tl, fl) = (t(crate::house::i18n::Key::OrdersManifest), t(crate::house::i18n::Key::SendTx), t(crate::house::i18n::Key::WlFrom));
                for (k, e) in x.evidence.iter().enumerate() {
                    let who = match e.who {
                        "self" => t(crate::house::i18n::Key::OrdersBySelf),
                        "buyer" => t(crate::house::i18n::Key::IdSeatGrantee),
                        "judge" => t(crate::house::i18n::Key::PlCands),
                        "seller" => t(crate::house::i18n::Key::IdSeatAuthor),
                        _ => t(crate::house::i18n::Key::OrdersByOther),
                    };
                    let title = if e.kind == "delivery" { format!("{who} · {} · {}", t(crate::house::i18n::Key::MsgKindDelivery), eravon_orders::when::minute(e.at)) } else { format!("{who} · {}", eravon_orders::when::minute(e.at)) };
                    let sub = match &e.files {
                        Ok(f) => crate::house::i18n::filln(crate::house::i18n::Key::BoFilesN, &[&f.len().to_string()]),
                        Err((n, d)) => crate::house::refusal::line(lang, n, d),
                    };
                    if e.ours {
                        own += 1;
                        if f.act(ui, &title, &sub, key::Key::new(&t(crate::house::i18n::Key::OrdersOpenOwn), Role::Secondary).enabled(!e.source.is_empty())).clicked() {
                            open_own = Some(own);
                        }
                    } else {
                        let _ = f.line(ui, None, &title, &sub, false, false, c(C::Ink), |_| ());
                    }
                    let rows = [(ml.as_str(), kv::Val::Mono(e.manifest.clone())), (tl.as_str(), kv::Val::Mono(e.tx.clone())), (fl.as_str(), kv::Val::Mono(e.by.clone()))];
                    let (detail, widest) = detail_rows_of(ui, &rows);
                    copied = f.details(ui, &format!("order-ev-raw-{k}"), &t(crate::house::i18n::Key::SetEvidence), &detail, widest).or(copied);
                }
                copied
            });
            tell_copied(ui.ctx(), copied);
        });
        self.seal_card(ui, os.open.judge.as_ref(), os.open.sealable.is_some(), os.open.sealed.as_ref(), Step::EvidenceJudge, Step::EvidenceSeal);
        let live = matches!(&os.open.face, Some(Ok(f)) if f.word != "closed");
        let refundable = matches!(&os.open.face, Some(Ok(f)) if f.refundable);
        let mut go: Option<Step> = None;
        if live || refundable {
            card::section(ui, &t(crate::house::i18n::Key::OrdersOps), "", |ui| {
                card::form(ui, |ui, f| {
                    if live && f.go(ui, &t(crate::house::i18n::Key::OrdersEvidenceKey), "", os.order.is_some() && can, &why).clicked() {
                        go = Some(Step::EvidenceOpen);
                    }
                    if live && f.go(ui, &t(crate::house::i18n::Key::OrdersSettleKey), "", os.order.is_some() && can, &why).clicked() {
                        go = Some(Step::SettleOpen);
                    }
                    if refundable && f.go(ui, &t(crate::house::i18n::Key::OrdersRefundKey), "", can, &why).clicked() {
                        go = Some(Step::RefundOpen);
                    }
                });
            });
        }
        if let Some(s) = go {
            self.step(s, &[]);
        }
        if let Some((bps, expiry)) = os.open.offer.filter(|_| live) {
            let mut sig = os.open.sig_settle.clone();
            let mut sig_go = false;
            card::section(ui, &t(crate::house::i18n::Key::OrdersProposal), "", |ui| {
                card::form(ui, |ui, f| {
                    f.info(ui, &t(crate::house::i18n::Key::PlToBuyer), card::Show::Text(&pct_of(bps)));
                    f.info(ui, &t(crate::house::i18n::Key::BoExpiry), card::Show::Mono(&day_or(expiry)));
                    f.field(ui, &t(crate::house::i18n::Key::OrdersSigHint), None, None, |ui, _w| {
                        let ready = can && (!sig.trim().is_empty() || eravon_dispute::settle::takes_empty(eravon_dispute::settle::Paste::Settle { buyer_bps: bps, expiry }));
                        let (_typed, go) = width::line_then(ui, &mut sig, &t(crate::house::i18n::Key::OrdersSigHint), false, |ui| key::key(ui, &t(crate::house::i18n::Key::OrdersSigSettle), Role::Commit, ready).clicked());
                        sig_go = go;
                    });
                });
            });
            if let Some(x) = self.shell.desk.sh.seller.orders.as_mut() {
                if x.open.sig_settle != sig {
                    x.open.sig_settle = sig.clone();
                }
            }
            if sig_go {
                let v = sig.clone();
                self.step(Step::SigSettle, &[("v", &v)]);
            }
        }
        if let Some(n) = open_own {
            let url = self.shell.desk.sh.seller.orders.as_mut().and_then(|o| o.open_own(n));
            if let Some(u) = &url {
                match crate::house::platform::open_url(u) {
                    Ok(()) => self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Ok, head: t(crate::house::i18n::Key::OrdersOwnOpened), next: String::new(), detail: None }),
                    Err(e) => self.shell.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Bad, head: e, next: String::new(), detail: None }),
                }
            }
            self.shell.desk.tr.push(crate::house::action::Action::EvidenceOwn, eravon_dispute::mark::FEATURE, url.unwrap_or_default());
            self.shell.desk.flush();
        }
        self.entries_area(ui, os);
    }

    pub(super) fn entries_area(&mut self, ui: &mut egui::Ui, os: &crate::house::orders::Orders) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let mut audit: Option<String> = None;
        let mut add_chain: Option<u64> = None;
        match &os.open.entries {
            Some(Ok(es)) if !es.rows.is_empty() || es.undecided.is_some() || es.broken || !es.unadded.is_empty() || !es.unread.is_empty() => {
                card::section(ui, &t(crate::house::i18n::Key::OrdersEntries), "", |ui| {
                    if es.broken {
                        card::form(ui, |ui, f| f.info(ui, &t(crate::house::i18n::Key::ErrEACTLEDGERBROKEN), card::Show::Mark(Mark::Bad, "")));
                    }
                    if let Some(u) = &es.undecided {
                        let said = eravon_cands::judge::Undecided::of_said(u).map_or_else(|| u.clone(), |x| super::cands::undecided_word(lang, &x));
                        card::form(ui, |ui, f| {
                            let _ = f.line(ui, None, &t(crate::house::i18n::Key::LedgerUndecided), &said, false, false, c(C::Ink), |_| ());
                            for s in &es.seated {
                                if let Some(go) = super::cands::audit_row(ui, f, lang, &s.judge, &crate::house::audits::key_of(&s.root, &s.basis, &eravon_vault::chains::trade_chains(&self.shell.settings))) {
                                    audit = Some(go);
                                }
                            }
                        });
                    }
                    if !es.unadded.is_empty() || !es.unread.is_empty() {
                        card::form(ui, |ui, f| {
                            for ch in &es.unadded {
                                let name = crate::house::coin::chain_name_in(lang, *ch, None);
                                let sub = format!("{name} · {}", crate::fill_in!(lang, crate::house::i18n::Key::ChainNumbered; ch.to_string()));
                                if f.act(ui, &t(crate::house::i18n::Key::LedgerUnadded), &sub, key::Key::new(&crate::house::i18n::filln_in(lang, crate::house::i18n::Key::LedgerAddChain, &[&name]), Role::Secondary)).clicked() {
                                    add_chain = Some(*ch);
                                }
                            }
                            for ch in &es.unread {
                                f.info(ui, &t(crate::house::i18n::Key::LedgerUnread), card::Show::Text(&crate::house::coin::chain_name_in(lang, *ch, None)));
                            }
                        });
                    }
                    for (k, e) in es.rows.iter().enumerate() {
                        let (m, word) = match (&e.red, &e.undecided) {
                            (Some(r), _) => (Mark::Bad, format!("{} · {r}", t(crate::house::i18n::Key::EntryNotCounted))),
                            (None, Some(u)) => (Mark::Warn, format!("{} · {u}", t(crate::house::i18n::Key::LedgerUndecided))),
                            (None, None) => (Mark::Ok, t(if e.kind.contains("resign") { crate::house::i18n::Key::OrdersEntryResign } else { crate::house::i18n::Key::OrdersEntryRuling })),
                        };
                        card::form(ui, |ui, f| f.info(ui, &word, card::Show::Mark(m, "")));
                        super::casepages::text_box(ui, &format!("order-entry-{k}"), &e.text, eravon_ui::house::TEXT_BOX_MAX_H);
                        details_card(ui, &format!("order-entry-raw-{k}"), &[(&t(crate::house::i18n::Key::OrdersEntryWord), kv::Val::Mono(e.word.clone())), (&t(crate::house::i18n::Key::OrdersEntryKind), kv::Val::Figure(e.kind.clone())), (&t(crate::house::i18n::Key::WlFrom), kv::Val::Mono(e.signer.clone()))]);
                    }
                });
            }
            Some(Err(s)) => said_banner(ui, "orders-said-1", lang, &s.name, &s.detail),
            _ => {}
        }
        if let Some(who) = audit {
            self.step(Step::CandAudit, &[("a", &who)]);
        }
        if let Some(ch) = add_chain {
            self.open_add_chain(ch, ui.input(|i| i.time));
        }
    }

    pub(super) fn record_tab(&mut self, ui: &mut egui::Ui, os: &crate::house::orders::Orders) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(d) = &os.open.detail else { return };
        let mut open_tx: Option<Vec<(String, String, bool)>> = None;
        match &d.record {
            Ok(rows) => {
                let heads = [t(crate::house::i18n::Key::WlColTime), t(crate::house::i18n::Key::BoEvent)];
                let cols = [table::col(&heads[0], table::Col::Px(eravon_ui::house::COL_WHEN)), table::col(&heads[1], eravon_ui::house::REST), table::CHEV];
                let at_of = |at: u64| if at == 0 { String::new() } else { eravon_orders::when::minute(at) };
                let make = |i: usize| {
                    let m = &rows[i];
                    table::Row { cells: vec![table::Cell::Mono(at_of(m.at)), table::Cell::Text(crate::house::i18n::library(lang, &m.say)), table::Cell::Chev], click: true, gone: false, on: false }
                };
                let none = t(crate::house::i18n::Key::HomeNone);
                if let Some(i) = table::table_with(ui, "order-record", table::Spec::new(&cols, self.shell.desk.rows_gen).head(true).empty(&none), rows.len(), make).clicked {
                    let m = &rows[i];
                    open_tx = Some(vec![(t(crate::house::i18n::Key::WlColTime), at_of(m.at), true), (t(crate::house::i18n::Key::BoEvent), crate::house::i18n::library(lang, &m.say), false), (t(crate::house::i18n::Key::SendTx), m.tx.clone(), true)]);
                }
            }
            Err(s) => states::err_box(ui, "orders-record", &t(crate::house::i18n::Key::BoListFailed), &t(crate::house::i18n::Key::HomeUnsyncedNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&s.name, &s.detail)),
        }
        if let Some(n) = os.order.as_ref().and_then(|o| o.extra("sweepNote")) {
            states::banner(ui, states::Banner::Note, &crate::house::i18n::library(lang, n), |_| ());
        }
        if let Some(rows) = open_tx {
            self.shell.desk.info = Some(("orders.txSheet", rows));
            self.shell.desk.tr.push(crate::house::action::Action::OrderInfo, eravon_orders::mark::FEATURE, "交易".into());
            self.shell.desk.flush();
        }
    }

    pub(super) fn fee_tab(&mut self, ui: &mut egui::Ui, os: &crate::house::orders::Orders, r: &eravon_orders::table::Row) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(d) = &os.open.detail else { return };
        let f = &d.fee;
        let word = |x: &str| crate::house::coin::amount(r.chain_id, lang, x, r.decimals, &r.token, crate::house::coin::Form::Full);
        card::section(ui, &t(crate::house::i18n::Key::BoTabFee), "", |ui| {
            card::form(ui, |ui, fm| {
                fm.info(ui, &t(crate::house::i18n::Key::ExPrice), card::Show::Text(&word(&f.amount)));
                let lf_sub = t(crate::house::i18n::Key::OrdersFeeLfNote);
                let _ = fm.line(ui, None, &t(crate::house::i18n::Key::CandsQPremium), "", false, false, c(C::Ink), |ui| {
                    ui.label(egui::RichText::new(word(&f.judge_fee)).font(Type::Note.font()).color(c(C::Ink2)));
                });
                let _ = fm.line(ui, None, &t(crate::house::i18n::Key::OrdersKvLf), &lf_sub, false, false, c(C::Ink), |ui| {
                    ui.label(egui::RichText::new(crate::house::coin::have_need(r.chain_id, lang, &f.lf.1, &f.lf.0, r.decimals, &r.token)).font(Type::Note.font()).color(c(C::Ink2)));
                });
                let _ = fm.line(ui, None, &t(crate::house::i18n::Key::OrdersKvBond), &t(crate::house::i18n::Key::OrdersFeeDepositIs), false, false, c(C::Ink), |ui| {
                    ui.label(egui::RichText::new(word(&f.deposit)).font(Type::Note.font()).color(c(C::Ink2)));
                });
            });
        });
        let later = t(crate::house::i18n::Key::OrdersSplitLater);
        card::section(ui, &t(crate::house::i18n::Key::OrdersEvClosed), "", |ui| {
            card::form(ui, |ui, fm| {
                let rows = [
                    (t(crate::house::i18n::Key::OrdersSplitBuyer), f.split.as_ref().map(|s| word(&s.0))),
                    (t(crate::house::i18n::Key::OrdersSplitSeller), f.split.as_ref().map(|s| word(&s.1))),
                    (t(crate::house::i18n::Key::OrdersSplitJudge), f.split.as_ref().map(|s| word(&s.2))),
                    (t(crate::house::i18n::Key::OrdersSplitBond), f.split.as_ref().map(|s| word(&s.3))),
                ];
                for (k, v) in rows {
                    match v {
                        Some(v) => fm.info(ui, &k, card::Show::Text(&v)),
                        None => fm.info(ui, &k, card::Show::Empty(&later)),
                    };
                }
            });
        });
    }

    pub(super) fn order_route(&self) -> (bool, Option<crate::house::seller::Said>) {
        let o = self.shell.desk.sh.seller.orders.as_ref();
        (o.is_some_and(|o| o.open.co.is_some()), o.and_then(|o| o.open.co_err.clone()))
    }
}

pub(super) fn state_cell(r: &eravon_orders::table::Row, lang: crate::lang::Lang) -> eravon_ui::table::Cell {
    let (said, shade) = crate::house::shown::order::state_pill(r, lang);
    if crate::house::shown::order::state_busy(r) { eravon_ui::table::Cell::PillLive(said, tone(shade)) } else { eravon_ui::table::Cell::Pill(said, tone(shade)) }
}

#[cfg(test)]
mod past_tests {
    use super::*;

    #[test]
    fn a_case_on_an_older_contract_is_a_grey_pill_in_the_table() {
        let mut r = crate::house::shown::order::tests_row(true);
        let lang = crate::lang::Lang::Zh;
        let pill = crate::house::i18n::get(lang, crate::house::i18n::Key::OrdersPastPill).0;
        assert!(matches!(state_cell(&r, lang), eravon_ui::table::Cell::Pill(s, eravon_ui::palette::Tone::Grey) if s == pill));
        r.past = false;
        assert!(matches!(state_cell(&r, lang), eravon_ui::table::Cell::Pill(s, t) if s == state_say(&r, lang) && t == state_tone(&r)));
    }
}
#[cfg(test)]
mod who_column_tests {
    use super::*;
    use crate::house::i18n::{get, Key, Lang};

    const PARTY: &str = "0x55f6a1b2c3d4e5f60718293a4b5c6d7e8f90df86";
    const NUMBER: &str = "Ethereum · 0x6cadcf93…42c5";

    fn flat(s: &egui::Shape, out: &mut Vec<String>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|x| flat(x, out)),
            egui::Shape::Text(t) => out.push(t.galley.job.text.clone()),
            _ => {}
        }
    }

    fn page_w() -> f32 {
        crate::window::W - eravon_ui::metrics::rail_panel_w() - 2.0 * tk::PAGE_PAD
    }

    fn drawn<'a>(w: f32, cols: impl Fn(&egui::Ui) -> Vec<table::Column<'a>>, row: &table::Row) -> Vec<String> {
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(crate::window::W, crate::window::H));
        let mut out = None;
        for _ in 0..3 {
            out = Some(ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |root| {
                root.allocate_ui(egui::vec2(w, crate::window::H), |ui| {
                    ui.set_width(w);
                    let cols = cols(ui);
                    let _ = table::table_with(ui, "who", table::Spec::new(&cols, 1).head(true), 1, |_| row.clone());
                });
            }));
        }
        let mut texts = Vec::new();
        for c in &out.expect("a frame was drawn").shapes {
            flat(&c.shape, &mut texts);
        }
        texts
    }

    fn whole(texts: &[String], table: &str) {
        let short = eravon_orders::table::short(PARTY);
        let seen: Vec<&String> = texts.iter().filter(|x| x.starts_with(&PARTY[..6])).collect();
        assert_eq!(seen, vec![&short], "victim: someone telling unnamed parties apart by the short form's last four, cut off in the {table} table at the default window width");
    }

    fn row(home: bool) -> table::Row {
        let mut cells = vec![table::Cell::Mono(NUMBER.into()), party_cell("", PARTY), table::Cell::Text("品牌标识设计(含源文件)".into()), table::Cell::Mono("12-14".into()), table::Cell::Pill("待接单".into(), eravon_ui::palette::Tone::Blue)];
        if !home {
            cells.push(table::Cell::Amount(eravon_ui::layer::Amount::new("12.5 USDC", "12.5 USDC")));
            cells.push(table::Cell::Chev);
        }
        table::Row { cells, click: true, gone: false, on: false }
    }

    #[test]
    fn an_unnamed_party_is_drawn_in_full_short_form_in_every_order_table() {
        let t = |k: Key| get(Lang::Zh, k).0;
        let numbers = || std::iter::once(NUMBER.to_string());
        let seller = [t(Key::OrdersColNo), t(Key::IdSeatGrantee), t(Key::PlTitle), t(Key::OrdersColDeadline), t(Key::OrdersAmount), t(Key::SetZkState)];
        whole(&drawn(page_w(), |ui| seller_list_cols(&seller, number_col(ui, numbers())).to_vec(), &row(false)), "seller orders");
        let buyer = [t(Key::IdSeatAuthor), t(Key::PlTitle), t(Key::OrdersColDeadline), t(Key::OrdersAmount), t(Key::BoColLfGap), t(Key::SetZkState), t(Key::OrdersColNo)];
        whole(&drawn(page_w(), |ui| super::super::buyer_orders::buyer_list_cols(&buyer, number_col(ui, numbers()), false), &row(false)), "buyer orders");
        let home = [t(Key::OrdersColNo), t(Key::IdSeatGrantee), t(Key::PlTitle), t(Key::OrdersColDeadline), t(Key::SetZkState)];
        let main = page_w() - eravon_ui::tokens::SIDE_W - eravon_ui::tokens::CARD_GAP;
        whole(&drawn(main, |ui| super::super::home::home_cols(&home, number_col(ui, numbers())).to_vec(), &row(true)), "seller home");
    }

    fn drawn_fit<'a>(w: f32, cols_of: impl Fn(&egui::Ui, bool) -> Vec<table::Column<'a>>, row_of: impl Fn(bool) -> table::Row) -> (Vec<String>, bool) {
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(crate::window::W, crate::window::H));
        let (mut out, mut lean) = (None, false);
        for _ in 0..3 {
            out = Some(ctx.run_ui(egui::RawInput { screen_rect: Some(screen), ..Default::default() }, |root| {
                root.allocate_ui(egui::vec2(w, crate::window::H), |ui| {
                    ui.set_width(w);
                    lean = squeezed(ui, "fit", 1, &cols_of(ui, false), 1, |_| row_of(false));
                    let cols = cols_of(ui, lean);
                    let _ = table::table_with(ui, "fit", table::Spec::new(&cols, 1).head(true), 1, |_| row_of(lean));
                });
            }));
        }
        let mut texts = Vec::new();
        for c in &out.expect("a frame was drawn").shapes {
            flat(&c.shape, &mut texts);
        }
        (texts, lean)
    }

    fn all_whole(texts: &[String], want: &[String], table: &str) {
        for w in want {
            assert!(texts.iter().any(|x| x == w), "victim: one reading the {table} table at the default window width, the cell {w:?} drawn cut: {texts:?}");
        }
    }

    #[test]
    fn every_cell_of_a_row_is_drawn_whole_in_the_four_order_tables_at_the_default_width() {
        let t = |k: Key| get(Lang::Zh, k).0;
        let name = "品牌设计";
        let day = "12-13 18:27";
        let short = eravon_orders::table::short(PARTY);
        let main = page_w() - eravon_ui::tokens::SIDE_W - eravon_ui::tokens::CARD_GAP;
        let full = |lean: bool, chev: bool| {
            let mut cells = vec![table::Cell::Mono(no_shown(lean, NUMBER)), party_cell("", PARTY), table::Cell::Text(name.into()), table::Cell::Mono(day.into()), table::Cell::Pill("待接单".into(), eravon_ui::palette::Tone::Blue)];
            if chev {
                cells.push(table::Cell::Amount(eravon_ui::layer::Amount::new("12.5 USDC", "12.5 USDC")));
                cells.push(table::Cell::Chev);
            }
            table::Row { cells, click: true, gone: false, on: false }
        };
        let want = |lean: bool| vec![no_shown(lean, NUMBER), short.clone(), name.to_string(), day.to_string()];
        let seller = [t(Key::OrdersColNo), t(Key::IdSeatGrantee), t(Key::PlTitle), t(Key::OrdersColDeadline), t(Key::OrdersAmount), t(Key::SetZkState)];
        let (x, lean) = drawn_fit(page_w(), |ui, lean| seller_list_cols(&seller, number_col(ui, std::iter::once(no_shown(lean, NUMBER)))).to_vec(), |lean| full(lean, true));
        all_whole(&x, &want(lean), "seller orders");
        let buyer = [t(Key::IdSeatAuthor), t(Key::PlTitle), t(Key::OrdersColDeadline), t(Key::OrdersAmount), t(Key::BoColLfGap), t(Key::SetZkState), t(Key::OrdersColNo)];
        let (x, lean) = drawn_fit(page_w(), |ui, lean| super::super::buyer_orders::buyer_list_cols(&buyer, number_col(ui, std::iter::once(no_shown(lean, NUMBER))), false), |lean| full(lean, true));
        all_whole(&x, &want(lean), "buyer orders");
        let home = [t(Key::OrdersColNo), t(Key::IdSeatGrantee), t(Key::PlTitle), t(Key::OrdersColDeadline), t(Key::SetZkState)];
        let (x, lean) = drawn_fit(main, |ui, lean| super::super::home::home_cols(&home, number_col(ui, std::iter::once(no_shown(lean, NUMBER)))).to_vec(), |lean| full(lean, false));
        all_whole(&x, &want(lean), "seller home");
        let bheads = [t(Key::IdSeatAuthor), t(Key::PlTitle), t(Key::OrdersColDeadline), t(Key::OrdersAmount), t(Key::SetZkState)];
        let brow = table::Row { cells: vec![party_cell("", PARTY), table::Cell::Text(name.into()), table::Cell::Mono(day.into()), table::Cell::Pill("待接单".into(), eravon_ui::palette::Tone::Blue), table::Cell::Amount(eravon_ui::layer::Amount::new("12.5 USDC", "12.5 USDC"))], click: true, gone: false, on: false };
        let (x, _) = drawn_fit(main, |_, _| super::super::buyer_home::buyer_home_cols(&bheads).to_vec(), |_| brow.clone());
        all_whole(&x, &[short.clone(), name.to_string(), day.to_string()], "buyer home");
    }

    #[test]
    fn a_squeezed_table_shows_the_order_number_without_its_chain_word() {
        assert_eq!(no_shown(true, NUMBER), "0x6cadcf93\u{2026}42c5");
        assert_eq!(no_shown(false, NUMBER), NUMBER);
    }

    #[test]
    fn a_name_takes_the_party_cell_in_words() {
        assert!(matches!(party_cell("老周", PARTY), table::Cell::Text(s) if s == "老周"));
        assert!(matches!(party_cell("", PARTY), table::Cell::Short(s) if s == eravon_orders::table::short(PARTY)));
    }
}

pub(super) fn explorer_last(ui: &mut egui::Ui, f: &mut card::Form) -> bool {
    f.go(ui, &crate::house::i18n::t(crate::house::i18n::Key::OrdersExplorer), "", true, "").clicked()
}
