use super::*;
use crate::house::action::Action as Step;

impl Win {
    fn bhome_now(&mut self) -> Option<crate::house::buyer_home::BHome> {
        let me = self.shell.desk.addr.clone();
        match self.shell.desk.sh.buyer_home.clone() {
            Some(h) if h.fresh_for(&me) => Some(h),
            _ => {
                self.shell.ensure(crate::house::run::Due::BHome);
                None
            }
        }
    }

    pub(super) fn wallet_now(&mut self) -> Option<crate::house::wallet::Wallet> {
        let me = self.shell.desk.addr.clone();
        match self.shell.desk.sh.wallet.clone() {
            Some(w) if w.me.eq_ignore_ascii_case(&me) => Some(w),
            _ => {
                self.shell.ensure(crate::house::run::Due::Wallet);
                None
            }
        }
    }

    pub(super) fn buyer_home_page(&mut self, ui: &mut egui::Ui) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(h) = self.bhome_now() else {
            Self::home_skeleton(ui, 3);
            return;
        };
        if h.stopped {
            eravon_ui::states::banner(ui, eravon_ui::states::Banner::Warn, &t(crate::house::i18n::Key::PinLockedTitle), |_| {});
            return;
        }
        use crate::house::seller::Page;
        let syncing = self.shell.house_in_flight(crate::task::Kind::Sync);
        let num = |v: &Option<Result<u64, crate::house::seller::Said>>| crate::house::shown::order::home_count(v, lang);
        let (balance, balance_sub) = crate::house::shown::order::home_balance(&h, syncing, lang);
        let short = crate::house::shown::home::short_line(&self.shell, &h);
        let mut go: Option<Option<Page>> = None;
        let mut tab: Option<bool> = None;
        let mut row: Option<String> = None;
        let since = self.hx.page_at.1;
        eravon_ui::motion::stagger(ui, egui::Id::new(("eravon-stagger", 0)), since.to_bits(), 0, |ui| {
            eravon_ui::grid::tiles(ui, "tiles-1", HOME_CARDS.len(), |ui, i| {
                let card_kind = HOME_CARDS[i];
                let hit = match card_kind {
                    HomeCard::Balance => {
                        let (title, figure) = super::money_tile(ui, &t(crate::house::i18n::Key::PlStepBalance), &balance);
                        card::tile(ui, &card::Tile { title: &title, figure: &figure, mark: None, figure_colour: None, sub: &balance_sub, mono_figure: false, clickable: true }).clicked()
                    }
                    HomeCard::Active => card::tile(ui, &card::Tile { title: &t(crate::house::i18n::Key::OrdersActive), figure: &num(&h.active), mark: None, figure_colour: None, sub: &crate::house::shown::home::active_sub(&h, syncing, short.as_ref(), lang), mono_figure: false, clickable: true }).clicked(),
                    HomeCard::Done => card::tile(ui, &card::Tile { title: &t(crate::house::i18n::Key::Done), figure: &num(&h.done), mark: None, figure_colour: None, sub: &crate::house::shown::home::done_sub(short.as_ref(), lang), mono_figure: false, clickable: true }).clicked(),
                };
                if hit {
                    go = Some(Some(card_kind.page()));
                    tab = card_kind.done_tab();
                }
            });
        });
        eravon_ui::motion::stagger(ui, egui::Id::new(("eravon-stagger", 1)), since.to_bits(), 1, |ui| {
            let heads = [t(crate::house::i18n::Key::IdSeatAuthor), t(crate::house::i18n::Key::PlTitle), t(crate::house::i18n::Key::OrdersColDeadline), t(crate::house::i18n::Key::OrdersAmount), t(crate::house::i18n::Key::SetZkState)];
            let cols = buyer_home_cols(&heads);
            let generation = self.shell.desk.rows_gen;
            let make = |i: usize| {
                    let r = &h.orders[i];
                    let name = crate::house::shown::home::row_name(r);
                    let (say, shade) = crate::house::shown::order::row_pill(r, lang, crate::house::shown::order::Past::Unsaid);
                    let tone = super::tone(shade);
                    let cells = vec![
                        table::Cell::Short(eravon_orders::table::short(&r.seller)),
                        table::Cell::Text(name),
                        table::Cell::Mono(super::day_or(r.row.deadline)),
                        table::Cell::Pill(say, tone),
                        table::Cell::Amount(crate::house::coin::amount_tip(r.row.chain_id, lang, &r.row.amount, r.row.decimals, &r.row.token)),
                    ];
                    table::Row { cells, click: true, gone: false, on: false }
            };
            card::section(ui, &t(crate::house::i18n::Key::NavOrders), "", |ui| {
                let none = t(crate::house::i18n::Key::HomeNone);
                if let Some(i) = (!self.none_yet(ui, crate::task::Kind::BHome, h.orders.len())).then(|| table::table_with(ui, "bhome-orders", table::Spec::new(&cols, generation).head(true).empty(&none), h.orders.len(), make)).and_then(|h| h.clicked) {
                    row = Some(h.orders[i].row.instance.clone());
                }
            });
        });
        eravon_ui::motion::stagger(ui, egui::Id::new(("eravon-stagger", 2)), since.to_bits(), 2, |ui| self.buyer_activity(ui, &h));
        if let Some(i) = row {
            self.step(Step::HomeOrder, &[("i", &i)]);
        } else if let Some(done) = tab {
            self.step(Step::Page, &[("to", "orders"), ("tab", if done { "done" } else { "active" })]);
        } else if let Some(p) = go {
            self.house_go(p);
        }
    }

    fn buyer_activity(&mut self, ui: &mut egui::Ui, h: &crate::house::buyer_home::BHome) {
        let syncing = self.shell.house_in_flight(crate::task::Kind::Sync);
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let cols = [table::col("", table::Col::Px(eravon_ui::house::COL_MARK)), table::col("", eravon_ui::house::REST), table::col_r("", table::Col::Px(eravon_ui::house::COL_TIME))];
        let generation = self.shell.desk.rows_gen;
        card::section(ui, &t(crate::house::i18n::Key::HomeActivity), "", |ui| match &h.activity {
            Some(Ok(all)) => {
                let v = crate::house::home::top(all);
                let more = crate::house::home::more(all);
                let make = |i: usize| {
                    let Some(a) = v.get(i) else { return super::more_row(lang) };
                    match &a.unread {
                        Some(_) => table::Row { cells: vec![table::Cell::Mark(mark::Mark::Bad), table::Cell::Text(crate::house::shown::home::act_line(lang, a)), table::Cell::Empty], ..Default::default() },
                        None => table::Row { cells: vec![table::Cell::Mark(mark::Mark::Ok), table::Cell::Text(crate::house::shown::home::act_line(lang, a)), table::Cell::Mono(super::short_at(a.at))], click: !a.tx.is_empty(), gone: false, on: false },
                    }
                };
                let none = t(crate::house::i18n::Key::HomeNone);
                if let Some(i) = table::table_with(ui, "bhome-activity", table::Spec::new(&cols, generation).empty(&none), v.len() + usize::from(more), make).clicked {
                    match v.get(i) {
                        Some(a) => self.shell.desk.act_open = Some((crate::house::shown::home::act_line(lang, a), a.at, a.tx.clone())),
                        None => self.step(Step::HomeActs, &[("open", "true")]),
                    }
                }
            }
            Some(Err(e)) if super::unread(&e.name) => super::unread_block(ui, syncing, &[eravon_ui::house::SKEL_LONG, eravon_ui::house::SKEL_MID]),
            Some(Err(e)) => states::err_box(ui, "bhome-activity", &t(crate::house::i18n::Key::SyncNever), &t(crate::house::i18n::Key::HomeUnsyncedNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail)),
            None => eravon_ui::states::skeleton_lines(ui, &[eravon_ui::house::SKEL_LONG, eravon_ui::house::SKEL_MID]),
        });
        if let Some(Ok(all)) = &h.activity {
            self.acts_sheet(ui.ctx(), all);
        }
        self.activity_sheet(ui.ctx());
    }

    pub(super) fn buyer_alerts_page(&mut self, ui: &mut egui::Ui) {
        let syncing = self.shell.house_in_flight(crate::task::Kind::Sync);
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(h) = self.bhome_now() else {
            Self::home_skeleton(ui, 0);
            return;
        };
        if h.stopped {
            eravon_ui::states::banner(ui, eravon_ui::states::Banner::Warn, &t(crate::house::i18n::Key::PinLockedTitle), |_| {});
            return;
        }
        let mut handled: Option<String> = None;
        let mut jump: Option<super::NoteGo> = None;
        let since = self.hx.page_at.1;
        eravon_ui::motion::stagger(ui, egui::Id::new(("eravon-stagger", 0)), since.to_bits(), 0, |ui| match &h.notes {
            Some(Ok(v)) => {
                let (h_, j_) = super::home::notes_list(ui, v, &h.marks, "bh.item");
                handled = h_;
                jump = j_;
            }
            Some(Err(e)) if super::unread(&e.name) => super::unread_block(ui, syncing, &[eravon_ui::house::SKEL_LONG, eravon_ui::house::SKEL_MID]),
            Some(Err(e)) => states::err_box(ui, "balerts", &t(crate::house::i18n::Key::SyncNever), &t(crate::house::i18n::Key::HomeUnsyncedNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail)),
            None => eravon_ui::states::skeleton_lines(ui, &[eravon_ui::house::SKEL_LONG, eravon_ui::house::SKEL_MID]),
        });
        eravon_ui::motion::stagger(ui, egui::Id::new(("eravon-stagger", 1)), since.to_bits(), 1, |ui| self.buyer_activity(ui, &h));
        if let Some(g @ (super::NoteGo::Goods | super::NoteGo::Identity(_) | super::NoteGo::Flow(_))) = jump {
            self.note_jump(g);
        } else if let Some(super::NoteGo::Order(i)) = jump {
            self.step(Step::HomeOrder, &[("i", &i)]);
        }
        if let Some(key) = handled {
            self.step(Step::NoteHandle, &[("key", &key)]);
        }
    }

    pub(super) fn wallet_page(&mut self, ui: &mut egui::Ui) {
        let syncing = self.shell.house_in_flight(crate::task::Kind::Sync);
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(w) = self.wallet_now() else {
            Self::home_skeleton(ui, 2);
            return;
        };
        let open = self.write_banner_each(ui, &w.chains());
        if let Some(e) = &w.fill_said {
            said_hint(ui, "buyer_home-said-1", lang, &e.name, &e.detail, true);
        }
        let on_wallet = |s: crate::house::action::Action| self.shell.key_busy(crate::task::Kind::Wallet, s);
        let (send_busy, former_busy) = (on_wallet(crate::house::action::Action::WlSend), on_wallet(crate::house::action::Action::WlFormerMove));
        let mut receive = false;
        let mut send_at: Option<(u64, Option<String>)> = None;
        let mut open_tx: Option<String> = None;
        let mut txs_open = false;
        let key_name = match self.shell.identities.as_ref().and_then(|r| r.now().map(|(x, _)| x.label.clone())).filter(|l| !l.trim().is_empty()) {
            Some(l) => l,
            None => short(&w.me),
        };
        let names: Vec<(u64, String)> = self.shell.settings.chains.iter().map(|c| (c.chain_id, crate::house::coin::chain_name(c.chain_id, c.name.as_deref()))).collect();
        let chain_said = |c: u64| names.iter().find(|(x, _)| *x == c).map_or_else(|| crate::house::coin::chain_name(c, None), |(_, n)| n.clone());
        if w.purses.is_empty() {
            match &w.balances {
                Some(Err(e)) if super::unread(&e.name) => super::unread_block(ui, syncing, &[eravon_ui::house::SKEL_FIG, eravon_ui::house::SKEL_MID]),
                Some(Err(e)) => states::err_box(ui, "wl-bal", &t(crate::house::i18n::Key::SyncNever), &t(crate::house::i18n::Key::HomeUnsyncedNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail)),
                _ => eravon_ui::states::skeleton_lines(ui, &[eravon_ui::house::SKEL_FIG, eravon_ui::house::SKEL_MID]),
            }
        } else {
            let sums = w.sums();
            let mut small: Vec<(String, String)> = sums.top.iter().filter_map(|c| sums.chains.iter().find(|x| x.0 == *c).and_then(|x| x.1.as_ref()).map(|u| (chain_said(*c), crate::house::coin::usd(u)))).collect();
            if sums.unpriced > 0 {
                small.push((String::new(), crate::house::i18n::filln(crate::house::i18n::Key::WlUnpricedN, &[&sums.unpriced.to_string()])));
            }
            let m = super::seller_wallet::Money { title: t(crate::house::i18n::Key::WlTokensTotal), sub: format!("{} · {key_name}", t(crate::house::i18n::Key::WlCurrent)), key: Some(t(crate::house::i18n::Key::WlReceive)), figure: crate::house::coin::usd(&sums.total), small, note: None };
            receive |= super::seller_wallet::money_card(ui, &m, m.lines());
            self.swap_flows(ui);
            let generation = self.shell.desk.rows_gen;
            for (chain, _, _) in &sums.chains {
                let Some(p) = w.purse(*chain) else { continue };
                let pressable = !send_busy && open.contains(&p.chain);
                let title = chain_said(p.chain);
                match &p.balances {
                    Ok(b) => {
                        card::group_head(ui, &title, |_| ());
                        let held: Vec<&eravon_wallet::balance::Coin> = b.coins.iter().filter(|c| c.have.as_ref().is_ok_and(|x| x != "0")).collect();
                        if !held.is_empty() {
                            if let Some((_, token)) = coin_table(ui, &format!("wl-coins-{}", p.chain), generation, p.chain, &held, pressable) {
                                send_at = Some((p.chain, Some(token)));
                            }
                        }
                        let failed: Vec<String> = b.coins.iter().filter(|c| c.have.is_err()).map(|c| if c.symbol.is_empty() { super::short(&c.token) } else { c.symbol.clone() }).collect();
                        if native_card(ui, p.chain, &b.native, &failed, pressable) {
                            send_at = Some((p.chain, None));
                        }
                    }
                    Err(e) if super::unread(&e.name) => {
                        card::section(ui, &title, "", |ui| super::unread_block(ui, syncing, &[eravon_ui::house::SKEL_FIG, eravon_ui::house::SKEL_MID]));
                    }
                    Err(e) => states::err_box(ui, &format!("wl-bal-{}", p.chain), &title, &t(crate::house::i18n::Key::HomeUnsyncedNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail)),
                }
            }
        }
        self.formers_section(ui, &w, former_busy, &open);
        let heads = [t(crate::house::i18n::Key::WlColTime), t(crate::house::i18n::Key::OrdersOrder), t(crate::house::i18n::Key::WlColKind), t(crate::house::i18n::Key::OrdersAmount)];
        let generation = self.shell.desk.rows_gen;
        card::section(ui, &t(crate::house::i18n::Key::ExRows), "", |ui| match &w.txs {
            Some(Ok(all)) => {
                let v = crate::house::wallet::txs_top(all);
                let more = crate::house::wallet::txs_more(all);
                let amount = |x: &eravon_wallet::tx::Tx| crate::house::shown::wallet::tx_amount_cell(&w, x, lang);
                let cols = [table::col(&heads[0], table::Col::Px(eravon_ui::house::COL_TIME)), table::col(&heads[1], eravon_ui::house::REST), table::col(&heads[2], table::Col::Px(eravon_ui::house::COL_KIND)), table::col_r(&heads[3], table::Col::Auto { min: eravon_ui::house::COL_AMOUNT, max: f32::MAX }), table::CHEV];
                let make = |i: usize| {
                    let Some(x) = v.get(i) else { return table::Row { cells: vec![table::Cell::Empty, table::Cell::Text(t(crate::house::i18n::Key::WlTxMore)), table::Cell::Empty, table::Cell::Empty, table::Cell::Chev], click: true, gone: false, on: false } };
                    let kind = crate::house::wallet::kind_words(lang, &x.kind);
                    let order = if x.order.is_empty() { "—".to_string() } else { eravon_literals::constants::order_number(x.chain, &x.order) };
                    table::Row { cells: vec![table::Cell::Mono(super::short_at(x.at)), table::Cell::Text(order), table::Cell::Text(kind), table::Cell::Amount(amount(x)), table::Cell::Chev], click: true, gone: false, on: false }
                };
                let none = t(crate::house::i18n::Key::HomeNone);
                if let Some(i) = table::table_with(ui, "wl-txs", table::Spec::new(&cols, generation).head(true).empty(&none), v.len() + usize::from(more), make).clicked {
                    match v.get(i) {
                        Some(x) => open_tx = Some(x.hash.clone()),
                        None => txs_open = true,
                    }
                }
            }
            Some(Err(e)) if super::unread(&e.name) => super::unread_block(ui, syncing, &[eravon_ui::house::SKEL_LONG, eravon_ui::house::SKEL_MID]),
            Some(Err(e)) => states::err_box(ui, "wl-txs", &t(crate::house::i18n::Key::SyncNever), &t(crate::house::i18n::Key::HomeUnsyncedNext), &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail)),
            None => eravon_ui::states::skeleton_lines(ui, &[eravon_ui::house::SKEL_LONG, eravon_ui::house::SKEL_LONG, eravon_ui::house::SKEL_MID]),
        });
        if txs_open {
            self.step(Step::WlTxs, &[("open", "true")]);
        }
        if self.shell.desk.wl_txs.is_some() {
            self.wallet_txs_sheet(ui.ctx(), &w);
        }
        if w.open_tx.is_some() {
            self.tx_sheet(ui.ctx(), &w);
        }
        if receive || self.shell.desk.wl_receive {
            self.shell.desk.wl_receive = true;
            self.receive_sheet(ui.ctx(), &w, crate::house::i18n::Key::WlReceive);
        }
        if w.sheet {
            self.wallet_sheet(ui.ctx(), &w, false);
        }
        self.open_sheet(ui.ctx());
        if let Some((chain, token)) = send_at {
            self.open_send(chain, token.as_deref());
        }
        if let Some(h) = open_tx {
            self.step(Step::WlTx, &[("hash", &h)]);
        }
    }

    pub(super) fn open_send(&mut self, chain: u64, token: Option<&str>) {
        let ch = chain.to_string();
        self.step(Step::WlSheet, &[("open", "true"), ("chain", &ch), ("token", token.unwrap_or_default())]);
        if token.is_none() {
            self.step(Step::WlAll, &[("token", ""), ("to", ""), ("chain", &ch), ("fill", "false")]);
        }
    }

    pub(super) fn formers_section(&mut self, ui: &mut egui::Ui, w: &crate::house::wallet::Wallet, busy: bool, open: &[u64]) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let mut move_from: Option<(u64, String)> = None;
        if w.purses.iter().any(|p| !p.formers.is_empty()) {
            card::section(ui, &t(crate::house::i18n::Key::WlFormerHead), "", |ui| {
                card::form(ui, |ui, f| {
                    for p in &w.purses {
                    for b in &p.formers {
                        let (shown, whole) = crate::house::shown::wallet::former_held(p.chain, b, lang);
                        let label = t(crate::house::i18n::Key::WlFormerMove);
                        let head = if w.purses.len() > 1 { format!("{} · {}", short(&b.address), crate::house::coin::chain_name(p.chain, self.shell.settings.chain(p.chain).and_then(|c| c.name.as_deref()))) } else { short(&b.address) };
                        let (row, pressed) = f.line(ui, None, &head, &shown, false, false, c(C::Ink), |ui| key::key(ui, &label, Role::Secondary, !busy && open.contains(&p.chain)).clicked());
                        if shown != whole {
                            let _ = eravon_ui::layer::tip(row, whole);
                        }
                        if pressed {
                            move_from = Some((p.chain, b.address.clone()));
                        }
                    }
                    }
                });
            });
        }
        if let Some((c, a)) = move_from {
            self.step(Step::WlFormerMove, &[("a", &a), ("chain", &c.to_string())]);
        }
    }

    fn wallet_txs_sheet(&mut self, ctx: &egui::Context, w: &crate::house::wallet::Wallet) {
        let Some(f) = self.shell.desk.wl_txs.clone() else { return };
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let (mut q, mut range) = (f.q.clone(), (f.from.clone(), f.to.clone()));
        let all: &[eravon_wallet::tx::Tx] = match &w.txs {
            Some(Ok(v)) => v,
            _ => &[],
        };
        let found = crate::house::wallet::txs_found(lang, all, &f);
        let cols = [table::col("", table::Col::Px(eravon_ui::house::COL_TIME)), table::col("", eravon_ui::house::REST), table::col_r("", table::Col::Auto { min: eravon_ui::house::COL_AMOUNT, max: f32::MAX }), table::CHEV];
        let generation = self.shell.desk.rows_gen;
        let mut open: Option<String> = None;
        let out = eravon_ui::sheet::show(ctx, eravon_ui::sheet::Spec::new("wl-txs-more", PICK_WIDE_W), &mut (), |ui, _| {
            eravon_ui::sheet::title(ui, &t(crate::house::i18n::Key::WlTxMore), "");
            search_row(ui, "wl-txs-search", &mut q, &t(crate::house::i18n::Key::WlTxHint), &mut range, crate::house::desk::wall_now());
            match &found {
                Ok(v) => {
                    let make = |i: usize| {
                        let x = v[i];
                        let amount = crate::house::shown::wallet::tx_amount_cell(w, x, lang);
                        table::Row { cells: vec![table::Cell::Mono(super::short_at(x.at)), table::Cell::Text(crate::house::shown::wallet::tx_title(x, lang)), table::Cell::Amount(amount), table::Cell::Chev], click: true, gone: false, on: false }
                    };
                    let none = t(crate::house::i18n::Key::HomeNone);
                    if let Some(i) = table::table_with(ui, "wl-txs-more-rows", table::Spec::new(&cols, generation).empty(&none), v.len(), make).clicked {
                        open = Some(v[i].hash.clone());
                    }
                }
                Err(e) => states::err_box(ui, "wl-txs-more-said", &crate::house::refusal::line(lang, &e.name, &e.detail), "", &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail)),
            }
        }, |ui, _| key::key(ui, &t(crate::house::i18n::Key::ToastClose), Role::Primary, true).clicked());
        if let Some(h) = open {
            self.step(Step::WlTx, &[("hash", &h)]);
        }
        if out.foot || out.esc {
            self.step(Step::WlTxs, &[("open", "false")]);
        } else if (q.as_str(), range.0.as_str(), range.1.as_str()) != (f.q.as_str(), f.from.as_str(), f.to.as_str()) {
            self.step(Step::WlTxs, &[("q", &q), ("from", &range.0), ("to", &range.1)]);
        }
    }

    fn tx_sheet(&mut self, ctx: &egui::Context, w: &crate::house::wallet::Wallet) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let Some(x) = w.open_tx.as_ref().and_then(|h| w.tx(h)).cloned() else { return };
        let out = eravon_ui::sheet::show(ctx, eravon_ui::sheet::Spec::new("wl-tx", eravon_ui::metrics::MODAL_W), &mut (), |ui, _| {
            let kind = crate::house::wallet::kind_words(lang, &x.kind);
            let order = if x.order.is_empty() { "—".to_string() } else { eravon_literals::constants::order_number(x.chain, &x.order) };
            eravon_ui::sheet::title(ui, &format!("{kind} · {order}"), "");
            paint::text(ui, &eravon_orders::when::minute(x.at), eravon_ui::tokens::Type::Mono, c(C::Ink2));
            let st = crate::house::shown::wallet::status_word(lang, &x.status);
            let amt = crate::house::shown::wallet::tx_amount(w, &x, lang);
            let fee = if x.fee.is_empty() { eravon_ui::layer::Amount::new(crate::house::shown::wallet::tx_fee(&x, lang), String::new()) } else { crate::house::gasusd::fee(x.chain, lang, &x.fee) };
            kv::kv(ui, &[(&t(crate::house::i18n::Key::OrdersAmount), kv::Val::Text(amt)), (&t(crate::house::i18n::Key::WlFee), kv::Val::Amount(fee)), (&t(crate::house::i18n::Key::SetZkState), kv::Val::Text(st)), (&t(crate::house::i18n::Key::WlHash), kv::Val::Mono(x.hash.clone())), (&t(crate::house::i18n::Key::WlFrom), kv::Val::Mono(x.from.clone()))]);
        }, |ui, _| {
            let close = key::key(ui, &t(crate::house::i18n::Key::ToastClose), Role::Primary, true).clicked();
            if key::key(ui, &t(crate::house::i18n::Key::WlCopyHash), Role::Secondary, true).clicked() {
                ui.ctx().copy_text(x.hash.clone());
                tell_copied(ui.ctx(), Some(x.hash.clone()));
            }
            close
        });
        if out.foot || out.esc {
            self.step(Step::WlTx, &[("open", "false")]);
        }
    }

    pub(super) fn receive_sheet(&mut self, ctx: &egui::Context, w: &crate::house::wallet::Wallet, head: crate::house::i18n::Key) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let (title, key, scan, copy, close_word) = (t(head), t(crate::house::i18n::Key::Address), String::new(), t(crate::house::i18n::Key::IdDoCopy), t(crate::house::i18n::Key::ToastClose));
        let me = w.me.clone();
        let out = eravon_ui::sheet::show(
            ctx,
            eravon_ui::sheet::Spec::new("wl-receive", eravon_ui::house::address_face_w(ctx, &key, qr_plate_w())),
            &mut (),
            |ui, _| {
                eravon_ui::sheet::title(ui, &title, "");
                let code = format!("ethereum:{me}");
                eravon_ui::house::address_face(ui, &key, &me, &scan, qr_plate_w(), |ui| qr_plate(ui, &code));
            },
            |ui, _| {
                let close = key::key(ui, &close_word, Role::Primary, true).clicked();
                let copied = key::key(ui, &copy, Role::Secondary, true).clicked();
                (close, copied)
            },
        );
        let (close, copied) = out.foot;
        if copied {
            ctx.copy_text(w.me.clone());
            tell_copied(ctx, Some(w.me.clone()));
            self.step(Step::WlCopy, &[("item", "address")]);
        }
        if close || out.esc {
            self.shell.desk.wl_receive = false;
        }
    }

    pub(super) fn wallet_sheet(&mut self, ctx: &egui::Context, w: &crate::house::wallet::Wallet, seller: bool) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let form = self.shell.desk.wl_form.clone();
        let (on, token) = form.on.clone().unwrap_or_else(|| (w.chains().first().copied().unwrap_or_default(), None));
        let (mut amount, mut to) = (form.amount.clone(), form.to.clone());
        let mut again = self.shell.desk.wl_again.clone();
        let book = self.shell.desk.sh.addrbook.clone().unwrap_or_default();
        let mut from = self.shell.desk.wl_from.clone().filter(|(a, _)| eravon_addrbook::same(a, &to));
        let vouched = book.vouches(&to);
        let twice = seller && !vouched;
        let differ = twice && !again.trim().is_empty() && !eravon_addrbook::same(&again, &to);
        let seats: Vec<(String, String)> = book.others().iter().map(|h| (h.address.clone(), crate::house::shown::wallet::seat_label(lang, &h.label, h.role))).collect();
        let saved: Vec<(String, String)> = book.list().iter().map(|e| (e.address.clone(), e.label.clone())).collect();
        let on_wallet = |s: crate::house::action::Action| self.shell.key_busy(crate::task::Kind::Wallet, s);
        let (all_busy, send_busy) = (on_wallet(crate::house::action::Action::WlAll), on_wallet(crate::house::action::Action::WlSend));
        let decimals = match &token {
            None => Some(u64::from(eravon_literals::constants::NATIVE_DECIMALS)),
            Some(tok) => w.decimals_of(on, tok),
        };
        let can = w.all.as_ref().filter(|(c, tok, _)| *c == on && *tok == token).map(|(_, _, got)| got.clone());
        if self.shell.desk.wl_all_fill && !all_busy {
            if let (Some(Ok(raw)), Some(d)) = (&can, decimals.and_then(|d| u8::try_from(d).ok())) {
                amount = eravon_literals::units::units_text(raw, d, false);
            }
            self.shell.desk.wl_all_fill = false;
        }
        let have = match (w.purse(on).map(|p| &p.balances), &token) {
            (Some(Ok(b)), None) => b.native.as_ref().ok().cloned(),
            (Some(Ok(b)), Some(tok)) => b.coin(tok).and_then(|c| c.have.as_ref().ok().cloned()),
            _ => None,
        };
        let coin = match &token {
            None => crate::house::coin::native_name(on, lang),
            Some(tok) => crate::house::coin::name(on, lang, tok),
        };
        let chain_word = crate::house::coin::chain_name(on, self.shell.settings.chain(on).and_then(|c| c.name.as_deref()));
        let tip = |raw: &str| match &token {
            None => crate::house::coin::native_tip(on, lang, raw),
            Some(tok) => crate::house::coin::amount_tip(on, lang, raw, decimals, tok),
        };
        let empty = have.as_deref().is_none_or(|h| h == "0");
        let mut all_pressed = false;
        let all_word = t(crate::house::i18n::Key::WlMax);
        let (seats_word, book_word, common_word, differ_word) = (t(crate::house::i18n::Key::WlSegSeats), t(crate::house::i18n::Key::NavAddrbook), t(crate::house::i18n::Key::WlCommon), t(crate::house::i18n::Key::ErrEP7AGAIN));
        let picks: Vec<(String, String, String, bool)> = seats.iter().map(|(a, n)| (a.clone(), n.clone(), crate::fill!(crate::house::i18n::Key::WlFromSeat; n.clone()), true)).chain(saved.iter().map(|(a, n)| (a.clone(), n.clone(), crate::fill!(crate::house::i18n::Key::WlFromBook; n.clone()), false))).collect();
        let shorts: Vec<String> = picks.iter().map(|(a, ..)| eravon_orders::table::short(a)).collect();
        let (_, send, close) = Self::sheet_with(ctx, "wl-send", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &crate::house::i18n::filln(crate::house::i18n::Key::WlSendCoin, &[&coin]), &chain_word);
            eravon_ui::fields::stack(ui, |ui, st| {
                st.field(ui, &t(crate::house::i18n::Key::OrdersAmount), None, None, |ui, _| {
                    let (_, all) = width::then(
                        ui,
                        |ui| {
                            let all = key::key(ui, &all_word, Role::Secondary, !all_busy).clicked();
                            paint::text(ui, &coin, Type::Note, c(C::Ink2));
                            all
                        },
                        |ui, room| input::line_w(ui, &mut amount, "0", room),
                    );
                    all_pressed |= all;
                });
                let side = from.as_ref().map(|(_, said)| said.clone()).unwrap_or_default();
                let mut items: Vec<eravon_ui::menu::Item> = Vec::new();
                for (i, (_, name, _, seat)) in picks.iter().enumerate() {
                    let first = i == 0 || picks[i - 1].3 != *seat;
                    if first && !*seat && !items.is_empty() {
                        items.push(eravon_ui::menu::Item::Sep);
                    }
                    if first {
                        items.push(eravon_ui::menu::Item::Head(if *seat { &seats_word } else { &book_word }));
                    }
                    items.push(eravon_ui::menu::Item::Row(if *seat { eravon_ui::menu::Row { label: name, sub: &shorts[i], ..Default::default() } } else { eravon_ui::menu::Row { label: name, trail: &shorts[i], ..Default::default() } }));
                }
                let rows: Vec<usize> = items.iter().enumerate().filter(|(_, it)| matches!(it, eravon_ui::menu::Item::Row(_))).map(|(k, _)| k).collect();
                let (_, hit) = st.field(ui, &t(crate::house::i18n::Key::WlTo), None, Some((&side, false)), |ui, w| {
                    eravon_ui::fields::joined(ui, &mut to, "0x…", w, eravon_ui::fields::Look { mono: true, ..Default::default() }, (!picks.is_empty()).then_some(|ui: &mut egui::Ui| eravon_ui::menu::inner_menu_key(ui, "wl-common", &common_word, eravon_ui::house::MENU_PICK_W, &items)))
                });
                if let Some((a, _, said, _)) = hit.flatten().and_then(|k| rows.iter().position(|r| *r == k)).and_then(|n| picks.get(n)) {
                    to = a.clone();
                    from = Some((a.clone(), said.clone()));
                }
                if twice {
                    let told = differ.then_some((differ_word.as_str(), true));
                    st.field(ui, &t(crate::house::i18n::Key::WlToAgain), None, told, |ui, w| {
                        eravon_ui::fields::joined(ui, &mut again, "0x…", w, eravon_ui::fields::Look { mono: true, bad: differ, ..Default::default() }, None::<fn(&mut egui::Ui)>);
                    });
                }
            });
            let mut rows: Vec<(String, kv::Val)> = Vec::new();
            if let Some(h) = &have {
                rows.push((t(crate::house::i18n::Key::WlHave), kv::Val::Amount(tip(h))));
            }
            if token.is_none() {
                if let Some(kept) = crate::house::shown::wallet::sheet_kept(have.as_deref(), can.as_ref().and_then(|r| r.as_ref().ok()).map(String::as_str)) {
                    rows.push((t(crate::house::i18n::Key::WlFeeKept), kv::Val::Amount(crate::house::gasusd::fee(on, lang, &kept))));
                }
            }
            if !rows.is_empty() {
                let refs: Vec<(&str, kv::Val)> = rows.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
                eravon_ui::house::notes(ui, |ui| kv::kv(ui, &refs));
            }
            if let Some(Err(e)) = &can {
                let (said, next) = crate::house::shown::wallet::all_refused(lang, e);
                states::hint(ui, &said);
                states::hint(ui, &next);
            }
            Self::sheet_said(ui, "wl-send-said", w.said.as_ref());
            let ready = !send_busy && !empty && !amount.trim().is_empty() && !to.trim().is_empty() && (!twice || (!again.trim().is_empty() && !differ));
            Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&t(crate::house::i18n::Key::WlSend), Role::Commit, ready)));
        });
        self.shell.desk.wl_form = crate::house::desk::WlForm { on: Some((on, token.clone())), amount: amount.clone(), to: to.clone() };
        self.shell.desk.wl_again = again.clone();
        self.shell.desk.wl_from = from;
        let token = token.unwrap_or_default();
        let ch = on.to_string();
        if close {
            self.step(Step::WlSheet, &[("open", "false")]);
        } else if all_pressed {
            self.step(Step::WlAll, &[("token", &token), ("to", to.trim()), ("chain", &ch)]);
        } else if send && twice {
            self.step(Step::WlSend, &[("token", &token), ("amount", amount.trim()), ("to", to.trim()), ("again", again.trim()), ("chain", &ch)]);
        } else if send {
            self.step(Step::WlSend, &[("token", &token), ("amount", amount.trim()), ("to", to.trim()), ("chain", &ch)]);
        }
    }
}

pub(super) fn buyer_home_cols(heads: &[String; 5]) -> [table::Column<'_>; 5] {
    let auto = |min: f32| table::Col::Auto { min, max: f32::MAX };
    [
        table::col(&heads[0], super::who_col(eravon_ui::house::COL_HOME_WHO)),
        table::col(&heads[1], eravon_ui::house::REST),
        table::col_c(&heads[2], auto(eravon_ui::house::COL_HOME_DEADLINE)),
        table::col_c(&heads[4], super::STATE_COL),
        table::col_r(&heads[3], auto(eravon_ui::house::COL_HOME_AMOUNT)),
    ]
}

fn coin_table(ui: &mut egui::Ui, id: &str, generation: u64, chain: u64, held: &[&eravon_wallet::balance::Coin], pressable: bool) -> Option<(usize, String)> {
    let lang = crate::lang::lang();
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    let heads = [t(crate::house::i18n::Key::SetSecTokens), t(crate::house::i18n::Key::PlStepBalance), t(crate::house::i18n::Key::WlUsd)];
    let auto = |min: f32| table::Col::Auto { min, max: f32::MAX };
    let cols = [table::col(&heads[0], eravon_ui::house::REST), table::col_r(&heads[1], auto(eravon_ui::house::COL_AMOUNT)), table::col_r(&heads[2], auto(eravon_ui::house::COL_AMOUNT)), table::col_r("", auto(eravon_ui::house::COL_NARROW))];
    let send = t(crate::house::i18n::Key::WlSend);
    let unpriced = t(crate::house::i18n::Key::WlUnpriced);
    let make = |i: usize| {
        let c = held[i];
        let worth = match c.worth.as_ref().and_then(|x| x.cents()) {
            Some(cents) => table::Cell::Mono(crate::house::coin::usd(cents)),
            None => table::Cell::Pill(unpriced.clone(), eravon_ui::palette::Tone::Warn),
        };
        let key = if pressable { table::Cell::Key(send.clone()) } else { table::Cell::Empty };
        table::Row { cells: vec![table::Cell::Text(crate::house::coin::name(chain, lang, &c.token)), table::Cell::Amount(crate::house::coin::figure_tip(lang, c.have.as_deref().unwrap_or("0"), c.decimals)), worth, key], click: false, gone: false, on: false }
    };
    let hit = table::table_with(ui, id, table::Spec::new(&cols, generation).head(true), held.len(), make);
    hit.key.map(|(i, _)| (i, held[i].token.clone()))
}

fn native_card(ui: &mut egui::Ui, chain: u64, native: &Result<String, eravon_wallet::fault::Fault>, failed: &[String], pressable: bool) -> bool {
    let lang = crate::lang::lang();
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    let mut hit = false;
    card::form(ui, |ui, f| {
        let name = crate::house::coin::native_name(chain, lang);
        match native {
            Ok(wei) => {
                let a = crate::house::coin::native_tip(chain, lang, wei);
                let shown = crate::house::coin::figure_tip(lang, wei, Some(u64::from(eravon_literals::constants::NATIVE_DECIMALS)));
                let (_, out) = f.line(ui, None, &name, "", false, false, c(C::Ink), |ui| {
                    let out = key::key(ui, &t(crate::house::i18n::Key::WlSend), Role::Secondary, pressable && wei != "0").clicked();
                    let r = ui.label(egui::RichText::new(&shown.shown).font(Type::Mono.font()).color(c(C::Ink)));
                    let _ = eravon_ui::layer::amount_tip(r, &a);
                    out
                });
                hit = out;
            }
            Err(e) => {
                let _ = f.info(ui, &name, card::Show::Mark(mark::Mark::Warn, &crate::house::refusal::line(lang, &e.token, &e.detail)));
            }
        }
        if !failed.is_empty() {
            f.info(ui, &t(crate::house::i18n::Key::WlUnread), card::Show::Mark(mark::Mark::Warn, &failed.join(&t(crate::house::i18n::Key::ListJoin))));
        }
    });
    hit
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HomeCard {
    Balance,
    Active,
    Done,
}

const HOME_CARDS: [HomeCard; 3] = [HomeCard::Balance, HomeCard::Active, HomeCard::Done];

impl HomeCard {
    fn page(self) -> crate::house::seller::Page {
        match self {
            HomeCard::Balance => crate::house::seller::Page::Wallet,
            HomeCard::Active | HomeCard::Done => crate::house::seller::Page::Orders,
        }
    }

    fn done_tab(self) -> Option<bool> {
        match self {
            HomeCard::Balance => None,
            HomeCard::Active => Some(false),
            HomeCard::Done => Some(true),
        }
    }
}

