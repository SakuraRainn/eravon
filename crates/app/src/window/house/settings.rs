use super::*;
use crate::house::cards::SetCard;
use crate::house::settings::{Settings, ZkState};

impl Win {
    fn house_settings(&mut self) -> Option<Settings> {
        if self.shell.desk.sh.seller.settings.is_none() {
            self.shell.open_settings();
        }
        self.shell.desk.sh.seller.settings.clone()
    }

    fn house_section_at(&mut self, s: &Settings, name: &str) {
        if s.section.map(|x| x.name()) != Some(name) {
            self.step(Step::SetSection, &[("s", name)]);
        }
    }

    pub(in crate::window) fn house_section(&mut self, ui: &mut egui::Ui, sec: crate::nav::Own, _now: f64) {
        let Some(s) = self.house_settings() else { return };
        self.house_section_at(&s, sec.as_str());
        let on_settings = |s: crate::house::action::Action| self.shell.key_busy(crate::task::Kind::Settings, s);
        let (company_busy, token_busy) = (on_settings(crate::house::action::Action::SetCompany) || on_settings(crate::house::action::Action::SetCompanyCheck), on_settings(crate::house::action::Action::SetTokenAdd));
        let live = self.shell.unlocked();
        let (mut open, mut act) = (None, None);
        match sec {
            crate::nav::Own::Company => self.set_company(ui, &s, company_busy, &mut open, &mut act),
            crate::nav::Own::Tokens => self.set_tokens(ui, &s, token_busy, live, &mut open, &mut act),
            crate::nav::Own::Zikaron => self.set_zikaron(ui, &s, live, &mut open, &mut act),
        }
        self.house_settle(ui.ctx(), open, act);
    }

    pub(in crate::window) fn house_primary_how(&self, primary: Option<&crate::identity::Row>) -> Option<(String, String)> {
        let p = primary?;
        let (cur, _) = self.shell.identities.as_ref()?.now()?;
        if !p.id.eq_ignore_ascii_case(&cur.id) {
            return None;
        }
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(crate::lang::lang(), k).0;
        let how = match self.shell.primary.as_ref()?.1 {
            crate::keybox::PrimaryKind::Words => t(crate::house::i18n::Key::IdPrimaryByWords),
            crate::keybox::PrimaryKind::KeyFile => t(crate::house::i18n::Key::IdPrimaryByFile),
        };
        Some((how, String::new()))
    }

    pub(in crate::window) fn house_open_settings(&mut self) {
        if matches!(self.ux.nav.place, Some(Place::Settings(_))) {
            let _ = self.house_settings();
        }
    }

    pub(in crate::window) fn house_keys(&mut self, ui: &mut egui::Ui, now: f64) {
        let act = self.shell.ensure(crate::house::run::Due::Gas);
        self.house_settle(ui.ctx(), None, act);
        self.house_consent(ui.ctx(), now);
    }

    pub(in crate::window) fn house_rotate_open(&mut self) {
        self.run(Act::of(Step::SetRotate));
    }

    pub(in crate::window) fn house_notify(&mut self, ui: &mut egui::Ui, now: f64) {
        let stored = if self.shell.refresh_every == 0 { String::new() } else { self.shell.refresh_every.to_string() };
        let check = |x: &str| if crate::house::general::every_parse(x).is_some() { Ok(()) } else { Err(t(Key::U3EveryMustBeNumber)) };
        let key_w = key::size_of(ui, &key::Key::new(t(Key::ReadNetSave), Role::Secondary)).x.max(92.0);
        let words = card::SettingWords { save: t(Key::ReadNetSave), saved: t(Key::SettingSaved), unit: t(Key::SetEverySecs), hint: t(Key::SetEveryOff), key_w };
        let mut save = None;
        let edit = &mut self.hx.every;
        stagger(ui, 0, |ui| {
            card::form(ui, |ui, f| {
                save = f.setting(ui, t(Key::SetRefresh), edit, &stored, 110.0, words, check);
            });
        });
        let others = self.shell.desk.sh.seller.settings.as_ref().is_none_or(|x| x.notify_others);
        let live = self.shell.unlocked() && self.shell.desk.sh.seller.settings.is_some();
        let mut flip = false;
        stagger(ui, 1, |ui| {
            card::form(ui, |ui, f| {
                f.key("notify-others");
                f.row_with(ui, None, &t(Key::SetNotifyOthers), "", card::Value::None, |ui| {
                    flip = eravon_ui::toggle::switch(ui, others, live).clicked();
                });
            });
        });
        if flip {
            self.step(crate::house::action::Action::SetNotifyOthers, &[("v", if others { "off" } else { "on" })]);
        }
        self.house_post_settings(ui);
        if let Some(x) = save {
            if !matches!(self.act(Action::SetRefreshEvery { typed: x }, now), Applied::Trouble(_)) {
                self.hx.every.land();
            }
        }
    }

    pub(in crate::window) fn house_version_rows(&self) -> Vec<(String, kv::Val)> {
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(crate::lang::lang(), k).0;
        let (_, lock) = crate::house::settings::about();
        vec![(t(crate::house::i18n::Key::SetBaseLock), kv::Val::mono(short(&lock)))]
    }

    fn house_settle(&mut self, ctx: &egui::Context, open: Option<SetCard>, act: Option<Act>) {
        if let Some(c) = open {
            if let Some(s) = self.shell.desk.sh.seller.settings.as_mut() {
                s.said = None;
            }
            self.shell.desk.set_card = Some(c);
        }
        if let Some(a) = act {
            self.run(a);
        }
        self.house_set_card(ctx);
    }

    fn token_sheet(&mut self, ctx: &egui::Context) {
        let Some(s) = self.shell.desk.sh.seller.settings.clone() else { return };
        let Some(sh) = s.token_sheet.clone() else { return };
        let Some(r) = eravon_vault::tokens::find(&s.tokens, sh.chain, &sh.address).cloned() else { return };
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let kind = t(if eravon_vault::tokens::builtin(&r) { crate::house::i18n::Key::SetTokensBuiltin } else { crate::house::i18n::Key::SetTokensCustom });
        let manual = matches!(r.source.as_str(), eravon_vault::tokens::FROM_MANUAL | eravon_vault::tokens::FROM_PENDING);
        let out = eravon_ui::sheet::show(ctx, eravon_ui::sheet::Spec::new("set-token-sheet", eravon_ui::metrics::MODAL_W), &mut (), |ui, _| {
            Self::sheet_head(ui, &r.label, &kind);
            ui.add_space(eravon_ui::metrics::CARD_GAP);
            let used = match &sh.used {
                Ok(v) if v.is_empty() => kv::Val::Text(t(crate::house::i18n::Key::SetTokensUnused)),
                Ok(v) => kv::Val::Mark(mark::Mark::Ok, format!("{} · {}", t(crate::house::i18n::Key::IdIsCurrent), v.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>().join(&t(crate::house::i18n::Key::ListJoin)))),
                Err(e) => kv::Val::Text(crate::house::refusal::line(lang, &e.name, &e.detail)),
            };
            let from = crate::house::i18n::get_named(lang, &format!("set.tokens.from.{}", r.source)).0;
            let decimals = match r.decimals {
                Some(d) => format!("{d} · {from}"),
                None => from,
            };
            let read = s.read_of(&r.address);
            let mut rows = vec![(t(crate::house::i18n::Key::GoodsName), kv::Val::Text(r.label.clone())), (t(crate::house::i18n::Key::WlColKind), kv::Val::Text(kind.clone())), (t(crate::house::i18n::Key::SetTokensUsed), used), (t(crate::house::i18n::Key::SetTokensDecimals), kv::Val::Text(decimals))];
            if !read.is_empty() {
                rows.push((t(crate::house::i18n::Key::SetTokensRead), kv::Val::Text(read)));
            }
            let rows: Vec<(&str, kv::Val)> = rows.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
            kv::kv(ui, &rows);
            ui.add_space(eravon_ui::house::FOLD_GAP);
            eravon_ui::fold::fold(ui, "set-token-detail", &t(crate::house::i18n::Key::ToastDetail), |ui| {
                kv::kv(ui, &[(&t(crate::house::i18n::Key::SetTokensAddress), kv::Val::Mono(r.address.clone())), (&t(crate::house::i18n::Key::SetChainId), kv::Val::Mono(r.chain.to_string()))]);
            });
        }, |ui, _| {
            let close = foot_leave(ui, &t(crate::house::i18n::Key::ToastClose), true);
            let remove = key::key(ui, &t(crate::house::i18n::Key::CandsRemoveDots), Role::Guide, true).clicked();
            let edit = manual && key::key(ui, &t(crate::house::i18n::Key::SetTokensDecimalsEdit), Role::Secondary, true).clicked();
            (remove, edit, close)
        });
        let (remove, edit, close) = (out.foot.0, out.foot.1, out.foot.2 || out.esc);
        if remove || edit || close {
            self.step(Step::SetTokenClose, &[]);
        }
        if remove {
            self.shell.desk.set_card = Some(SetCard::TokenRemove { chain: r.chain, address: r.address.clone(), label: r.label.clone() });
        } else if edit {
            self.shell.desk.set_card = Some(SetCard::TokenDecimals { chain: r.chain, address: r.address.clone(), text: r.decimals.map(|d| d.to_string()).unwrap_or_default() });
        }
    }

    fn house_set_card(&mut self, ctx: &egui::Context) {
        let Some(card) = self.shell.desk.set_card.clone() else {
            if self.shell.desk.sh.seller.settings.as_ref().is_some_and(|s| s.token_sheet.is_some()) {
                self.token_sheet(ctx);
            }
            return;
        };
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let said = self.shell.desk.sh.seller.settings.as_ref().and_then(|s| s.said.clone());
        let mut next = card.clone();
        let manual_at = |a: &str| self.shell.desk.sh.seller.settings.as_ref().is_some_and(|s| s.token_form.manual_at(a));
        let manual = match &next {
            SetCard::TokenAdd { address, .. } => manual_at(address),
            _ => false,
        };
        let zk_site = "set-zk-dir";
        let busy = self.shell.key_busy(crate::task::Kind::Settings, crate::house::action::Action::SetRotateGo) || self.shell.key_busy(crate::task::Kind::Settings, crate::house::action::Action::SetRotate);
        let rotation = self.shell.desk.sh.seller.settings.as_ref().and_then(|s| s.rotate.clone());
        let mut unveil = false;
        let mut held = false;
        let (_, hit, back) = Self::sheet_pick(ctx, "set-card", eravon_ui::metrics::MODAL_W, |ui, keys| {
            match &mut next {
                SetCard::Company { addr } => {
                    card::card_title(ui, &t(crate::house::i18n::Key::SetCompanyMode));
                    field(ui, &t(crate::house::i18n::Key::SetCoAddress), None, |ui| {
                        let _ = input::field(ui, addr, "0x…", ui.available_width(), input::Look { mono: true, ..input::Look::default() });
                    });
                    Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&t(crate::house::i18n::Key::SetCoOpenBtn), Role::Primary, !addr.trim().is_empty())));
                }
                SetCard::Zikaron { dir } => {
                    card::card_title(ui, &t(crate::house::i18n::Key::SetChangeZk));
                    if let Some(p) = Self::sheet_picked(ui.ctx(), zk_site) {
                        *dir = p;
                    }
                    card::form(ui, |ui, f| f.folder(ui, &t(crate::house::i18n::Key::SetZkDir), dir, &t(crate::house::i18n::Key::PickNone)));
                    Self::sheet_keys_left(keys, &t(crate::house::i18n::Key::CfBack), Some((&t(crate::house::i18n::Key::ReadNetSave), Role::Primary, true)), Some((zk_site, crate::platform::Pick::Folder)));
                }
                SetCard::TokenAdd { address, label, decimals, .. } => {
                    Self::sheet_head(ui, &t(crate::house::i18n::Key::SetTokensAdd), "");
                    ui.add_space(eravon_ui::metrics::CARD_GAP);
                    field(ui, &t(crate::house::i18n::Key::SetTokensAddress), None, |ui| {
                        let _ = input::field(ui, address, "0x…", ui.available_width(), input::Look { mono: true, ..input::Look::default() });
                    });
                    field(ui, &t(crate::house::i18n::Key::GoodsName), None, |ui| {
                        let _ = input::line(ui, label, "");
                    });
                    if manual {
                        field(ui, &t(crate::house::i18n::Key::SetTokensDecimals), None, |ui| {
                            let _ = input::line(ui, decimals, "0–77");
                        });
                    }
                    Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&t(crate::house::i18n::Key::ReadNetAdd), Role::Primary, !address.trim().is_empty() && !label.trim().is_empty())));
                }
                SetCard::TokenRemove { chain, address, label } => {
                    Self::sheet_head(ui, &crate::fill_in!(lang, crate::house::i18n::Key::SetTokensRemoveTitle; label), "");
                    ui.add_space(eravon_ui::metrics::CARD_GAP);
                    kv::kv(ui, &[(&t(crate::house::i18n::Key::SetSecTokens), kv::Val::Text(label.clone())), (&t(crate::house::i18n::Key::IdDeleteEffect), kv::Val::Text(t(crate::house::i18n::Key::SetTokensEffectSays)))]);
                    ui.add_space(eravon_ui::house::FOLD_GAP);
                    eravon_ui::fold::fold(ui, "set-token-remove-detail", &t(crate::house::i18n::Key::ToastDetail), |ui| {
                        kv::kv(ui, &[(&t(crate::house::i18n::Key::SetTokensAddress), kv::Val::Mono(address.clone())), (&t(crate::house::i18n::Key::SetChainId), kv::Val::Mono(chain.to_string()))]);
                    });
                    Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&t(crate::house::i18n::Key::KitRemove), Role::Commit, true)));
                }
                SetCard::TokenDecimals { text, .. } => {
                    card::card_title(ui, &t(crate::house::i18n::Key::SetTokensDecimalsEdit));
                    field(ui, &t(crate::house::i18n::Key::SetTokensDecimals), None, |ui| {
                        let _ = input::line(ui, text, "0–77");
                    });
                    Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&t(crate::house::i18n::Key::ReadNetSave), Role::Primary, !text.trim().is_empty())));
                }
                SetCard::Rotate { keep, let_expire, revoke } => {
                    card::card_title(ui, &t(crate::house::i18n::Key::IdRotate));
                    let mut flip = false;
                    card::form(ui, |ui, f| {
                        f.row_with(ui, None, &t(crate::house::i18n::Key::IdRotateKeep), "", card::Value::None, |ui| {
                            flip = eravon_ui::toggle::switch(ui, *keep, !busy).clicked();
                        });
                    });
                    if flip {
                        *keep = !*keep;
                    }
                    let mut commit = (t(crate::house::i18n::Key::IdRotate), false);
                    match &rotation {
                        None => states::skeleton_lines(ui, &eravon_ui::house::SKELETON_TWO),
                        Some(Err(e)) => {
                            states::err_box(ui, "set-rotate-err", &crate::house::refusal::line(lang, &e.name, &e.detail), &crate::house::refusal::next(lang, &e.name).unwrap_or_default(), &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail));
                            held = e.name == eravon_cli::vaultverbs::rotate::E_ROTATE_HELD && *keep;
                        }
                        Some(Ok(v)) => {
                            let net_of = |c: u64| net_name(lang, c);
                            let (_, unread) = cases_said(lang, v);
                            let listing = v.new.is_empty() && *keep;
                            let mut top: Vec<(String, kv::Val)> = Vec::new();
                            if let Some(line) = v.fee_line(lang).filter(|_| listing) {
                                states::note_box(ui, &line);
                            }
                            if listing {
                                let txs = if v.txs_most > v.txs { crate::house::i18n::filln(crate::house::i18n::Key::IdRotateTxsMost, &[&v.txs.to_string(), &v.txs_most.to_string()]) } else { v.txs.to_string() };
                                top.push((t(crate::house::i18n::Key::IdRotateTxs), kv::Val::Figure(txs)));
                            }
                            if !v.new.is_empty() {
                                top.push((t(crate::house::i18n::Key::IdRotateNew), kv::Val::Mono(v.new.clone())));
                            }
                            if !top.is_empty() {
                                let refs: Vec<(&str, kv::Val)> = top.iter().map(|(k, x)| (k.as_str(), x.clone())).collect();
                                kv::kv(ui, &refs);
                            }
                            for (_, name, rows) in v.seat_groups(lang, *keep) {
                                card::group_title(ui, &name);
                                let vals: Vec<(String, kv::Val)> = rows.into_iter().map(|(k, x)| (k, rot_val(x))).collect();
                                let refs: Vec<(&str, kv::Val)> = vals.iter().map(|(k, x)| (k.as_str(), x.clone())).collect();
                                kv::kv(ui, &refs);
                            }
                            if v.new.is_empty() && *keep {
                                for (i, (words, why)) in unread.iter().enumerate() {
                                    let at = ui.scope(|ui| states::okline(ui, eravon_ui::mark::Mark::Warn, words)).response.rect;
                                    let _ = eravon_ui::layer::tip(ui.interact(at, ui.id().with(("set-rotate-unread", i)), egui::Sense::hover()), why.as_str());
                                }
                                for line in v.refused_lines(lang) {
                                    states::okline(ui, eravon_ui::mark::Mark::Warn, &line);
                                }
                            }
                            if v.opens_on_resume() {
                                states::hint(ui, &t(crate::house::i18n::Key::IdRotateUnfinished));
                            }
                            if v.new.is_empty() && *keep && (!v.order_ids.is_empty() || !v.product_ids.is_empty()) {
                                card::form(ui, |ui, f| {
                                    for (ids, on, k) in [(&v.order_ids, &mut *let_expire, crate::house::i18n::Key::IdRotateLetExpire), (&v.product_ids, &mut *revoke, crate::house::i18n::Key::IdRotateRevoke)] {
                                        for id in ids {
                                            let set = on.contains(id);
                                            f.row_with(ui, None, id, &t(k), card::Value::None, |ui| {
                                                if eravon_ui::toggle::switch(ui, set, !busy).clicked() {
                                                    if set {
                                                        on.retain(|x| x != id);
                                                    } else {
                                                        on.push(id.clone());
                                                    }
                                                }
                                            });
                                        }
                                    }
                                });
                            }
                            if v.new.is_empty() && *keep {
                                for (id, have, all) in &v.series_short {
                                    states::hint(ui, &crate::house::i18n::filln(crate::house::i18n::Key::IdRotateSeries, &[&eravon_orders::table::short(id), &have.to_string(), &all.to_string()]));
                                }
                                states::hint(ui, &t(crate::house::i18n::Key::IdRotateVoid));
                            }
                            if !*keep {
                                states::hint(ui, &t(if v.new.is_empty() { crate::house::i18n::Key::IdRotateFreshSay } else { crate::house::i18n::Key::IdRotateFreshDone }));
                            }
                            for line in v.local_lines(lang).into_iter().filter(|_| listing) {
                                states::hint(ui, &line);
                            }
                            for line in v.after_lines(lang, &net_of).into_iter().filter(|_| *keep) {
                                states::hint(ui, &line);
                            }
                            if v.backup_again {
                                states::hint(ui, &t(crate::house::i18n::Key::IdRotateBackupAgain));
                            }
                            if !v.left_on.is_empty() {
                                states::hint(ui, &t(crate::house::i18n::Key::IdRotateLeftOn));
                            }
                            if !v.phrase.is_empty() {
                                states::hint(ui, &t(crate::house::i18n::Key::IdRotateWords));
                                if eravon_ui::sheetparts::words(ui, "set-rotate-words", Some(&v.phrase), v.phrase_open, crate::lang::t(crate::lang::Key::IdShowNewWords)).clicked() {
                                    unveil = true;
                                }
                            }
                            let eth = |wei: &str| crate::house::coin::eth(lang, wei, crate::house::coin::Form::Full);
                            for x in &v.swept {
                                let line = match &x.how {
                                    eravon_cli::vaultverbs::rotate::Sweep::Moved { amount, .. } => crate::house::i18n::filln(crate::house::i18n::Key::IdRotateSwept, &[&net_of(x.chain), &eth(amount)]),
                                    eravon_cli::vaultverbs::rotate::Sweep::Short { balance, fee } => crate::house::i18n::filln(crate::house::i18n::Key::IdRotateShort, &[&net_of(x.chain), &eth(balance), &eth(fee)]),
                                };
                                states::hint(ui, &line);
                            }
                            for c in &v.unswept {
                                states::hint(ui, &crate::house::i18n::filln(crate::house::i18n::Key::IdRotateUnswept, &[&net_of(*c)]));
                            }
                            for (k, c) in &v.stranded {
                                states::hint(ui, &crate::house::i18n::filln(crate::house::i18n::Key::IdRotateStranded, &[&net_of(*c), &eravon_orders::table::short(k)]));
                            }
                            for h in &v.owed {
                                let k = if h.how == eravon_store::settings::hand_on::REVOKE { crate::house::i18n::Key::IdRotateOwedRevoke } else { crate::house::i18n::Key::IdRotateOwedRegister };
                                states::hint(ui, &crate::house::i18n::filln(k, &[&net_of(h.chain), &eravon_orders::table::short(&h.id)]));
                            }
                            if v.owed_other > 0 {
                                states::hint(ui, &crate::house::i18n::filln(crate::house::i18n::Key::IdRotateOwedOther, &[&v.owed_other.to_string()]));
                            }
                            for l in &v.stops {
                                let net = l.chain.map(net_of);
                                let why = crate::house::refusal::line(lang, &l.name, &l.detail);
                                let head = [Some(eravon_orders::table::short(&l.what)), net, Some(why)].into_iter().flatten().collect::<Vec<String>>().join(" · ");
                                states::hint_ex(ui, &head, true);
                            }
                            if !v.left.is_empty() {
                                eravon_ui::fold::fold(ui, "set-rotate-left", &t(crate::house::i18n::Key::ToastDetail), |ui| {
                                    for l in &v.left {
                                        paint::text(ui, l, Type::MonoSmall, c(C::Ink3));
                                    }
                                });
                            }
                            let resume = v.awaiting() && *keep;
                            commit = (t(if resume { crate::house::i18n::Key::IdRotateResume } else { crate::house::i18n::Key::IdRotate }), v.new.is_empty() || resume);
                        }
                    }
                    let go = (commit.0.as_str(), Role::Commit, commit.1 && !busy && rotation.as_ref().is_some_and(|r| r.is_ok()));
                    let anyway_key = t(crate::house::i18n::Key::IdRotateAnyway);
                    let left: &[(&str, Role, bool)] = if held { &[(anyway_key.as_str(), Role::Secondary, !busy)] } else { &[] };
                    let done = matches!(rotation.as_ref(), Some(Ok(v)) if !v.new.is_empty() && !v.awaiting());
                    if done {
                        Self::sheet_keys_sides(keys, "", &[go], left);
                        keys.finish = t(crate::house::i18n::Key::WizFinish);
                    } else {
                        Self::sheet_keys_sides(keys, &t(crate::house::i18n::Key::CfBack), &[go], left);
                    }
                }
            }
            Self::sheet_said(ui, "set-card-said", said.as_ref());
        });
        let go = match (&next, hit) {
            (SetCard::Rotate { keep, let_expire, revoke }, Some(1)) => Some(Act::with(Step::SetRotateGo, &[("v", if *keep { "on" } else { "off" }), ("letExpire", &let_expire.join(",")), ("revoke", &revoke.join(",")), ("leave", "on")])),
            (_, None) => None,
            (SetCard::Company { addr }, Some(_)) => Some(Act::with(Step::SetCompany, &[("on", "on"), ("a", addr.trim())])),
            (SetCard::Zikaron { dir }, Some(_)) => Some(Act::with(Step::SetZikaron, &[("dir", dir)])),
            (SetCard::TokenAdd { chain, address, label, decimals }, Some(_)) => Some(Act::with(Step::SetTokenAdd, &[("c", &chain.to_string()), ("a", address.trim()), ("label", label), ("d", decimals)])),
            (SetCard::TokenRemove { chain, address, .. }, Some(_)) => Some(Act::with(Step::SetTokenRemove, &[("c", &chain.to_string()), ("a", address)])),
            (SetCard::TokenDecimals { chain, address, text }, Some(_)) => Some(Act::with(Step::SetTokenDecimals, &[("c", &chain.to_string()), ("a", address), ("d", text)])),
            (SetCard::Rotate { keep, let_expire, revoke }, Some(_)) => Some(Act::with(Step::SetRotateGo, &[("v", if *keep { "on" } else { "off" }), ("letExpire", &let_expire.join(",")), ("revoke", &revoke.join(","))])),
        };
        if unveil && let Some(Ok(v)) = self.shell.desk.sh.seller.settings.as_mut().and_then(|s| s.rotate.as_mut()) {
            v.phrase_open = true;
        }
        let close = back;
        self.shell.desk.set_card = if close { None } else { Some(next) };
        if let Some(a) = go {
            self.run(a);
        }
    }

    fn set_company(&mut self, ui: &mut egui::Ui, s: &Settings, busy: bool, open: &mut Option<SetCard>, act: &mut Option<Act>) {
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(crate::lang::lang(), k).0;
        let c = &s.company;
        let note = match &c.gate {
            None if c.on => t(crate::house::i18n::Key::SetCoOnNote),
            None => t(crate::house::i18n::Key::SetCoOffNote),
            Some(Ok(o)) => {
                let single = if o.agreement == "single" { format!(" · {}", t(crate::house::i18n::Key::SetCoSingle)) } else { String::new() };
                format!("{} · {} {} s{single}", t(crate::house::i18n::Key::SetCoOpen), t(crate::house::i18n::Key::SetCoBound), o.bound)
            }
            Some(Err(e)) if c.on => format!("{} {} · {} · {}", t(crate::house::i18n::Key::SetCoKept), c.address, t(crate::house::i18n::Key::SetCoShut), crate::house::refusal::line(crate::lang::lang(), &e.name, &e.detail)),
            Some(Err(e)) => format!("{} · {}", t(crate::house::i18n::Key::SetCoShut), crate::house::refusal::line(crate::lang::lang(), &e.name, &e.detail)),
        };
        card::form(ui, |ui, f| {
            let mut on = c.on;
            f.row_with(ui, None, &t(crate::house::i18n::Key::SetCompanyMode), &note, card::Value::None, |ui| {
                if eravon_ui::toggle::switch(ui, on, !busy).clicked() {
                    on = !on;
                    if on {
                        *open = Some(SetCard::Company { addr: c.address.clone() });
                    } else {
                        *act = Some(Act::with(Step::SetCompany, &[("on", "off")]));
                    }
                }
            });
            let mut tc = c.time_check;
            f.row_with(ui, None, &t(crate::house::i18n::Key::SetCoTime), "", card::Value::None, |ui| {
                if eravon_ui::toggle::switch(ui, tc, true).clicked() {
                    tc = !tc;
                    *act = Some(Act::with(Step::SetTimeCheck, &[("v", if tc { "on" } else { "off" })]));
                }
            });
        });
        let addr = if c.address.is_empty() { t(crate::house::i18n::Key::SetNone) } else { eravon_orders::table::short(&c.address) };
        card::form(ui, |ui, f| {
            if f.act(ui, &t(crate::house::i18n::Key::SetCoAddress), &addr, key::Key::new(&t(crate::house::i18n::Key::SetCoChange), Role::Secondary).enabled(!busy)).clicked() {
                *open = Some(SetCard::Company { addr: c.address.clone() });
            }
        });
        if c.on || c.gate.is_some() {
            card::card(ui, |ui| {
                eravon_ui::fold::fold(ui, "set-co-detail", &t(crate::house::i18n::Key::ToastDetail), |ui| {
                    let mut rows: Vec<(String, kv::Val)> = Vec::new();
                    if !c.address.is_empty() {
                        rows.push((t(crate::house::i18n::Key::SetCoAddress), kv::Val::Mono(c.address.clone())));
                    }
                    match &c.gate {
                        Some(Ok(o)) => {
                            rows.push((t(crate::house::i18n::Key::SetCoBound), kv::Val::Text(format!("{} s", o.bound))));
                            rows.push((t(crate::house::i18n::Key::SetCoWallet), kv::Val::Mono(o.wallet.clone())));
                            rows.push((t(crate::house::i18n::Key::SetCoLedger), kv::Val::Mono(o.ledger.clone())));
                            rows.push((t(crate::house::i18n::Key::SetCoAgreement), kv::Val::Text(format!("{} · {}", o.agreement, o.endpoints))));
                        }
                        Some(Err(e)) => rows.push((t(crate::house::i18n::Key::SetCoShut), kv::Val::Text(crate::house::refusal::line(crate::lang::lang(), &e.name, &e.detail)))),
                        None => rows.push((t(crate::house::i18n::Key::SetZkState), kv::Val::Text(t(crate::house::i18n::Key::SetCoNotChecked)))),
                    }
                    let refs: Vec<(&str, kv::Val)> = rows.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
                    kv::kv(ui, &refs);
                });
                if card_keys(ui, |ui| key::key(ui, &t(crate::house::i18n::Key::SetCoRecheck), Role::Secondary, !busy && !c.address.is_empty()).clicked()) {
                    *act = Some(Act::of(Step::SetCompanyCheck));
                }
            });
        }
    }

    fn set_tokens(&mut self, ui: &mut egui::Ui, s: &Settings, busy: bool, live: bool, open: &mut Option<SetCard>, act: &mut Option<Act>) {
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(crate::lang::lang(), k).0;
        for chain in &s.chains {
            let rows: Vec<&eravon_store::settings::TokenRow> = s.tokens.iter().filter(|r| r.chain == *chain).collect();
            card::section(ui, &self.house_chain_name(*chain), "", |ui| {
                card::form(ui, |ui, f| {
                    if rows.is_empty() {
                        let _ = f.info(ui, &t(crate::house::i18n::Key::SetSecTokens), card::Show::Empty(&t(crate::house::i18n::Key::SetTokensNone)));
                    }
                    for r in &rows {
                        let kind = t(if eravon_vault::tokens::builtin(r) { crate::house::i18n::Key::SetTokensBuiltin } else { crate::house::i18n::Key::SetTokensCustom });
                        if f.row(ui, &r.label, "", card::Value::NavWith(&kind)).clicked() {
                            *act = Some(Act::with(Step::SetToken, &[("c", &chain.to_string()), ("a", &r.address)]));
                        }
                    }
                    if f.go(ui, &t(crate::house::i18n::Key::SetTokensAdd), "", live && !busy, "").clicked() {
                        *open = Some(SetCard::TokenAdd { chain: *chain, address: s.token_form.address.clone(), label: s.token_form.label.clone(), decimals: String::new() });
                    }
                });
            });
        }
    }

    fn set_zikaron(&mut self, ui: &mut egui::Ui, s: &Settings, live: bool, open: &mut Option<SetCard>, act: &mut Option<Act>) {
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(crate::lang::lang(), k).0;
        let note = if !s.zk_link {
            t(crate::house::i18n::Key::SetZkNotLinked)
        } else {
            match &s.zk.1 {
                ZkState::Linked { layer, .. } => format!("{} · {}{}", t(crate::house::i18n::Key::SetZkLinked), t(crate::house::i18n::Key::SetZkVia), crate::house::i18n::get_named(crate::lang::lang(), &format!("set.zkLayer.{layer}")).0),
                ZkState::Absent { name, .. } if name == "E_ZK_NOT_CONNECTED" => t(crate::house::i18n::Key::SetZkNotLinked),
                ZkState::Absent { name, .. } => format!("{} · {}", t(crate::house::i18n::Key::SetZkNotLinked), crate::house::i18n::get_named(crate::lang::lang(), &format!("set.zkAbsent.{name}")).0),
                ZkState::Bad { .. } => format!("{} · {}", t(crate::house::i18n::Key::SetZkNotLinked), t(crate::house::i18n::Key::SetZkUnreadable)),
            }
        };
        card::form(ui, |ui, f| {
            let mut on = s.zk_link;
            f.row_with(ui, None, &t(crate::house::i18n::Key::SetZkLink), &note, card::Value::None, |ui| {
                if eravon_ui::toggle::switch(ui, on, live).clicked() {
                    on = !on;
                    *act = Some(Act::with(Step::SetZkLink, &[("v", if on { "on" } else { "off" })]));
                }
            });
        });
        let shown = if s.zk.0.is_empty() { t(crate::house::i18n::Key::SetZkAuto) } else { s.zk.0.clone() };
        card::form(ui, |ui, f| {
            if f.act(ui, &t(crate::house::i18n::Key::SetZkDir), &shown, key::Key::new(&t(crate::house::i18n::Key::ExChange), Role::Secondary).enabled(s.zk_link && live)).clicked() {
                let at = match (&s.zk.0, &s.zk.1) {
                    (d, _) if !d.is_empty() => d.clone(),
                    (_, ZkState::Linked { at, .. }) => at.clone(),
                    _ => String::new(),
                };
                *open = Some(SetCard::Zikaron { dir: at });
            }
        });
        card::card(ui, |ui| {
            eravon_ui::fold::fold(ui, "set-zk-detail", &t(crate::house::i18n::Key::ToastDetail), |ui| {
                let mut rows: Vec<(String, kv::Val)> = Vec::new();
                match &s.zk.1 {
                    ZkState::Linked { at, layer, kits, absent } => {
                        rows.push((t(crate::house::i18n::Key::SetZkDir), kv::Val::Mono(at.clone())));
                        rows.push((t(crate::house::i18n::Key::SetZkBy), kv::Val::Text(crate::house::i18n::get_named(crate::lang::lang(), &format!("set.zkLayer.{layer}")).0)));
                        rows.push((t(crate::house::i18n::Key::SetZkKits), kv::Val::Text(kits.to_string())));
                        if let Some((n, d)) = absent {
                            rows.push((t(crate::house::i18n::Key::SetZkState), kv::Val::Text(format!("{} · {d}", crate::house::i18n::get_named(crate::lang::lang(), &format!("set.zkAbsent.{n}")).0))));
                        }
                    }
                    ZkState::Absent { name, detail } => rows.push((t(crate::house::i18n::Key::SetZkState), kv::Val::Text(format!("{} · {detail}", crate::house::i18n::get_named(crate::lang::lang(), &format!("set.zkAbsent.{name}")).0)))),
                    ZkState::Bad { detail, .. } => rows.push((t(crate::house::i18n::Key::SetZkState), kv::Val::Text(detail.clone()))),
                }
                let refs: Vec<(&str, kv::Val)> = rows.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
                kv::kv(ui, &refs);
            });
        });
    }

    pub(in crate::window) fn house_chain_name(&self, chain: u64) -> String {
        self.shell.house_chain_named(chain)
    }

    pub(in crate::window) fn house_chain_online(&self, chain: u64) -> Option<(String, PillTone, bool)> {
        let lang = crate::lang::lang();
        let t = move |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let o = self.shell.desk.sh.on(chain)?;
        if o.late || (o.failed.is_some() && o.sync.agreement.is_none()) || matches!(o.sync.table, crate::house::shell::Table::WrongChain | crate::house::shell::Table::Bad) {
            return Some((t(crate::house::i18n::Key::BadgeDown), PillTone::Bad, false));
        }
        match o.sync.agreement {
            Some(a) if a == "agreed" => Some((t(crate::house::i18n::Key::SyncAgreed), PillTone::Ok, true)),
            Some(_) => Some((t(crate::house::i18n::Key::SyncSingle), PillTone::Warn, true)),
            None => None,
        }
    }

    pub(in crate::window) fn house_chain_contracts(&self, chain: u64) -> Vec<(String, String)> {
        if eravon_vault::chains::is_wallet(&self.shell.settings, chain) {
            return Vec::new();
        }
        vec![(t(Key::SetStandardContract).to_string(), eravon_literals::constants::STANDARD_TABLE.logic.to_string()), (t(Key::SetJudgeRegistry).to_string(), eravon_literals::constants::judge_registry().to_string())]
    }

    pub(in crate::window) fn house_chain_more(&self, ui: &mut egui::Ui, f: &mut card::Form, chain: u64) -> Option<super::super::own::OwnChainPress> {
        let mut press = None;
        let lines: Vec<crate::ethbridge::Line> = crate::house::flows::net_views(&self.shell, crate::lang::lang(), chain)
            .into_iter()
            .map(|r| crate::ethbridge::Line {
                id: r.id,
                head: r.head,
                sub: r.sub,
                mark: match r.mark {
                    "ok" => crate::ethbridge::LineMark::Ok,
                    "busy" => crate::ethbridge::LineMark::Busy,
                    _ => crate::ethbridge::LineMark::Warn,
                },
                keys: r.keys.into_iter().map(|k| crate::ethbridge::LineKey { word: k.word, primary: k.primary, why: k.why }).collect(),
            })
            .collect();
        if let Some((ri, ki)) = super::super::ethbridge::flow_lines(ui, f, chain, &lines) {
            press = Some(super::super::own::OwnChainPress::NetKey(chain, ri, ki));
        }
        if let Err(k) = crate::action::chain::removable(&self.shell, chain) {
            if let Some(w) = (k != eravon_vault::chains::Kept::Only).then(|| crate::action::chain::kept_word(k)).flatten() {
                f.note(ui, &w);
            }
        }
        press
    }

    pub(in crate::window) fn house_gas_tail(&self, chain: u64) -> Option<super::super::own::GasTail> {
        let b = crate::house::flows::bridge_at(&self.shell, chain)?;
        Some(super::super::own::GasTail {
            word: t(crate::house::flows::to_word(&crate::house::flows::home_of(&self.shell), chain)).to_string(),
            lit: b.why.is_none(),
            why: b.why.as_ref().map(crate::house::flows::why_words).unwrap_or_default(),
            press: super::super::own::OwnChainPress::Bridge(b.from, b.to),
        })
    }

    pub(in crate::window) fn house_net_frame(&mut self, ctx: &egui::Context, now: f64) {
        let _ = now;
        let Some(form) = self.shell.desk.bridge_form.clone().filter(|f| f.entry == crate::house::desk::Entry::Network) else { return };
        let lang = crate::lang::lang();
        let tt = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let busy = self.shell.key_busy(crate::task::Kind::Wallet, crate::house::action::Action::FlowDeposit);
        let w = self.shell.desk.sh.wallet.clone().unwrap_or_default();
        let dry = w.bridge.as_ref().filter(|(k, _, _)| *k == form.key()).map(|(_, _, d)| d.clone());
        let all_text = match &dry {
            Some(Ok(d)) => Some(eravon_literals::units::units_text(&d.available, eravon_literals::constants::NATIVE_DECIMALS, false)),
            _ => None,
        };
        let shown = crate::house::cross::amount_shown(&form, all_text.as_deref());
        let mut amount = shown.clone();
        let coin = crate::house::coin::native_name(form.from, lang);
        let have = dry.as_ref().and_then(|d| d.as_ref().ok()).filter(|d| !d.balance.is_empty()).map(|d| crate::house::coin::native_tip(form.from, lang, &d.balance));
        let mut all = false;
        let all_word = tt(crate::house::i18n::Key::WlMax);
        let home = crate::house::flows::home_of(&self.shell);
        let targets: Vec<(u64, String, String)> = crate::house::flows::eth_targets(&home, form.from)
            .into_iter()
            .map(|c| (c, crate::house::coin::chain_name_in(lang, c, self.shell.settings.chain(c).and_then(|x| x.name.as_deref())), crate::house::flows::target_sub(&self.shell, lang, c)))
            .collect();
        let to_name = targets.iter().find(|(c, _, _)| *c == form.to).map(|(_, n, _)| n.clone()).unwrap_or_default();
        let target_items: Vec<eravon_ui::menu::Item> = targets.iter().map(|(c, n, sub)| eravon_ui::menu::Item::Row(eravon_ui::menu::Row { label: n, sub, check: Some(*c == form.to), ..Default::default() })).collect();
        let mut pick_to: Option<u64> = None;
        let mut l1_way: Option<crate::house::flows::KeyView> = None;
        let (_, send, close) = Self::sheet_with(ctx, "flow-bridge", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &tt(crate::house::flows::sheet_title(&home, form.from)), "");
            eravon_ui::fields::stack(ui, |ui, st| {
                if targets.len() > 1 {
                    st.field(ui, &tt(crate::house::i18n::Key::FlowTo), None, None, |ui, _| {
                        if let Some(i) = eravon_ui::house::select(ui, "flow-bridge-to", &to_name, !busy, &target_items).filter(|i| targets.get(*i).is_some_and(|(c, _, _)| *c != form.to)) {
                            pick_to = targets.get(i).map(|(c, _, _)| *c);
                        }
                    });
                }
                let said = have.as_ref().map(|h| format!("{} {}", tt(crate::house::i18n::Key::WlHave), h.shown));
                st.field(ui, &tt(crate::house::i18n::Key::OrdersAmount), None, said.as_deref().map(|s| (s, false)), |ui, _| {
                    let (_, hit) = width::then(
                        ui,
                        |ui| {
                            let hit = key::key(ui, &all_word, Role::Secondary, !busy && matches!(dry, Some(Ok(_)))).clicked();
                            paint::text(ui, &coin, Type::Note, c(C::Ink2));
                            hit
                        },
                        |ui, room| input::line_w(ui, &mut amount, "0", room),
                    );
                    all |= hit;
                });
            });
            let ok_dry = dry.as_ref().and_then(|d| d.as_ref().ok());
            let mut rows: Vec<(String, kv::Val)> = crate::house::flows::sheet_rows(lang, form.from, form.to, ok_dry.and_then(|d| d.wait)).into_iter().chain(crate::house::flows::l1_row(lang, form.to, ok_dry)).map(|(k, v)| (k, kv::Val::Text(v))).collect();
            if let Some(Ok(d)) = dry.as_ref().filter(|d| d.as_ref().is_ok_and(|d| !d.fee.is_empty())) {
                rows.push((tt(crate::house::i18n::Key::WlFee), kv::Val::Amount(crate::house::gasusd::fee(form.from, lang, &d.fee))));
            }
            let refs: Vec<(&str, kv::Val)> = rows.iter().map(|(k, v)| (k.as_str(), v.clone())).collect();
            eravon_ui::house::notes(ui, |ui| kv::kv(ui, &refs));
            if let Some(Err(e)) = &dry {
                said_hint(ui, "flow-bridge-dry", lang, &e.name, &e.detail, false);
            }
            Self::sheet_said(ui, "flow-bridge-said", w.said.as_ref());
            let refused = dry.as_ref().and_then(|d| d.as_ref().err()).map(|e| e.name.as_str()).into_iter().chain(w.said.as_ref().map(|s| s.name.as_str()));
            if let Some(v) = crate::house::flows::l1_way(&self.shell, lang, form.to, refused) {
                if let Some(say) = &v.say {
                    states::hint(ui, say);
                }
                if key::key(ui, &v.key.word, Role::Secondary, true).clicked() {
                    l1_way = Some(v.key);
                }
            }
            let ready = !busy && matches!(dry, Some(Ok(_))) && !amount.trim().is_empty();
            Self::sheet_keys(keys, &tt(crate::house::i18n::Key::CfBack), Some((&tt(crate::house::flows::sheet_key(&home, form.from)), Role::Commit, ready)));
            if let Some(k) = crate::house::flows::sheet_foot(&home, form.from) {
                keys.note = (tt(k), false);
            }
        });
        let (from, to) = (form.from.to_string(), form.to.to_string());
        if l1_way.is_some() {
            self.way_step(l1_way);
            return;
        }
        if let Some(c) = pick_to {
            self.step(Step::FlowDeposit, &[("sheet", "edit"), ("to-chain", &c.to_string())]);
            return;
        }
        if close {
            self.step(Step::FlowDeposit, &[("sheet", "close")]);
            return;
        }
        if amount != shown || all {
            let mut args: Vec<(&str, &str)> = vec![("sheet", "edit"), ("amount", amount.as_str())];
            if all {
                args = vec![("sheet", "edit"), ("all", "true")];
            }
            self.step(Step::FlowDeposit, &args);
        }
        if send {
            self.step(Step::FlowDeposit, &[("from-chain", &from), ("to-chain", &to), ("amount", amount.trim()), ("send", "true")]);
        }
    }

    pub(in crate::window) fn house_global_rows(&self, ui: &mut egui::Ui, f: &mut card::Form) -> Option<super::super::own::OwnChainPress> {
        let lang = crate::lang::lang();
        let mut press = None;
        if !crate::house::shown::settings::past_cases_shown(&self.shell.settings) {
            return press;
        }
        let t = move |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let past = eravon_literals::constants::past_switch();
        f.key("past-cases");
        f.row_with(ui, None, &t(crate::house::i18n::Key::SetPastCases), "", card::Value::None, |ui| {
            if eravon_ui::toggle::switch(ui, past, self.shell.unlocked()).clicked() {
                press = Some(super::super::own::OwnChainPress::PastCases(!past));
            }
        });
        press
    }

    pub(in crate::window) fn house_chain_pressed(&mut self, p: super::super::own::OwnChainPress) {
        let a = match p {
            super::super::own::OwnChainPress::PastCases(on) => Act::with(Step::SetPastCases, &[("v", if on { "on" } else { "off" })]),
            super::super::own::OwnChainPress::Bridge(from, to) => Act::with(Step::FlowDeposit, &[("from-chain", &from.to_string()), ("to-chain", &to.to_string()), ("send", "false"), ("sheet", "open")]),
            super::super::own::OwnChainPress::NetKey(chain, ri, ki) => {
                let Some(k) = crate::house::flows::net_views(&self.shell, crate::lang::lang(), chain).get(ri).and_then(|r| r.keys.get(ki).cloned()) else { return };
                let refs: Vec<(&str, &str)> = k.args.iter().map(|(n, v)| (*n, v.as_str())).collect();
                Act::with(k.step, &refs)
            }
        };
        self.run(a);
    }
}

fn rot_val(c: crate::house::settings::RotCell) -> kv::Val {
    match c {
        crate::house::settings::RotCell::Text(x) => kv::Val::Text(x),
        crate::house::settings::RotCell::Figure(x) => kv::Val::Figure(x),
        crate::house::settings::RotCell::Mono(x) => kv::Val::Mono(x),
    }
}

fn net_name(lang: crate::lang::Lang, c: u64) -> String {
    crate::house::coin::chain_name_in(lang, c, None)
}

fn cases_said(lang: crate::lang::Lang, v: &crate::house::settings::RotView) -> (kv::Val, Vec<(String, String)>) {
    let lines = v
        .cases_unread
        .iter()
        .map(|(c, name, why)| (crate::house::i18n::filln_in(lang, crate::house::i18n::Key::IdRotateCasesUnread, &[&net_name(lang, *c)]), crate::house::refusal::line(lang, name, why)))
        .collect();
    (kv::Val::Figure(v.cases.to_string()), lines)
}

#[cfg(test)]
mod rotate_row_tests {
    #[test]
    fn the_cases_cell_says_an_unread_network_in_words() {
        use crate::lang::Lang;
        let drawn = |v: &crate::house::settings::RotView, lang: Lang| {
            let (cell, lines) = super::cases_said(lang, v);
            let mut words = vec![match cell {
                eravon_ui::kv::Val::Figure(s) => s,
                _ => panic!("the count is a figure"),
            }];
            words.extend(lines.into_iter().map(|(w, _)| w));
            words
        };
        let main = eravon_literals::constants::STANDARD_TABLE.chain_id;
        let whole = crate::house::settings::RotView { cases: 1, ..Default::default() };
        for lang in [Lang::Zh, Lang::En] {
            assert_eq!(drawn(&whole, lang), vec!["1".to_string()]);
        }
        let why = "S2 说 E_CHAIN_ENDPOINT:链 1 上本席的订单没读全:left 取日志每一家都出列了:http://127.0.0.1:61767:chain 1 eth_getLogs HTTP_503";
        let part = crate::house::settings::RotView { cases: 1, cases_unread: vec![(main, "E_V_DOWN".into(), why.into())], ..Default::default() };
        for lang in [Lang::Zh, Lang::En] {
            let words = drawn(&part, lang);
            assert_eq!(words.len(), 2, "{words:?}");
            assert_eq!(words[0], "1");
            assert!(words[1].contains(&super::net_name(lang, main)), "{words:?}");
            for w in &words {
                assert!(!w.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).any(|x| x.starts_with("E_")), "a refusal name is drawn: {w}");
                assert!(!w.contains("http") && !w.contains("127.0.0.1"), "a node address is drawn: {w}");
            }
        }
    }
}

impl Win {
    fn house_post_settings(&mut self, ui: &mut egui::Ui) {
        use crate::house::action::Action as Step;
        use crate::house::post::rows::{flag, list, text};
        let pass = ui.ctx().cumulative_pass_nr();
        let pass_id = egui::Id::new("post-settings-pass");
        let last: u64 = ui.ctx().data(|d| d.get_temp(pass_id)).unwrap_or(0);
        ui.ctx().data_mut(|d| d.insert_temp(pass_id, pass));
        if (pass > last + 1 || self.shell.desk.post.status.is_none()) && self.shell.unlocked() {
            self.step(Step::MsgStatus, &[("check", "true")]);
        }
        let Some(Ok(st)) = self.shell.desk.post.status.clone() else { return };
        let on = flag(&st, "on") && flag(&st, "setUp");
        let mut go: Option<(Step, String)> = None;
        stagger(ui, 2, |ui| {
            card::group_title(ui, &t(Key::MsgNet));
            card::form(ui, |ui, f| {
                f.key("post-master");
                if f.switch(ui, &t(Key::MsgMaster), &t(Key::MsgMasterSub), on, true) {
                    go = Some((Step::SetMessages, if on { "false" } else { "true" }.into()));
                }
            });
        });
        for (title, add, hint, rows, step_add, step_remove, salt) in [
            (t(Key::MsgRelays).to_string(), t(Key::MsgAddRelay).to_string(), "wss://…", list(&st, "inbox").to_vec(), Step::SetInboxAdd, Step::SetInboxRemove, "post-relays"),
            (t(Key::MsgFilesTitle).to_string(), t(Key::MsgAddFiles).to_string(), "https://…", list(&st, "files").to_vec(), Step::SetFilesAdd, Step::SetFilesRemove, "post-files"),
        ] {
            stagger(ui, 3, |ui| {
                card::group_title(ui, &title);
                card::form(ui, |ui, f| {
                    f.key(salt);
                    for r in &rows {
                        let url = text(r, "url");
                        let state = match (text(r, "live").as_str(), text(r, "state")) {
                            ("ok", _) => "ok".to_string(),
                            ("unreachable", _) => "unreachable".to_string(),
                            (_, s) => s,
                        };
                        let (mark, said) = match state.as_str() {
                            "unreachable" => (eravon_ui::mark::Mark::Bad, t(Key::NetSaidUnreachable).to_string()),
                            "mediaOnly" => (eravon_ui::mark::Mark::Warn, t(Key::MsgStationMedia).to_string()),
                            "refused" => (eravon_ui::mark::Mark::Bad, t(Key::MsgDFilesRefused).to_string()),
                            "ok" => (eravon_ui::mark::Mark::Ok, String::new()),
                            _ => (eravon_ui::mark::Mark::Todo, t(Key::MsgUnchecked).to_string()),
                        };
                        let at = crate::house::post::rows::num(r, "checkedAt");
                        let when = (at > 0).then(|| crate::fill!(Key::MsgCheckedAt; eravon_orders::when::clock_or_day(at, crate::house::desk::wall_now())));
                        let note = match (said.is_empty(), when) {
                            (true, Some(w)) => w,
                            (false, Some(w)) => format!("{said} · {w}"),
                            (_, None) => said,
                        };
                        f.row_with(ui, Some(mark), &url, &note, card::Value::None, |ui| {
                            if eravon_ui::button::icon_key(ui, eravon_ui::icons::Glyph::No, 14.0, true, &t(Key::KitRemove)).clicked() {
                                go = Some((step_remove, url.clone()));
                            }
                        });
                    }
                    let id = egui::Id::new(("post-add", salt));
                    let mut typed: String = ui.ctx().data_mut(|d| d.get_temp::<String>(id).unwrap_or_default());
                    let ready = !typed.trim().is_empty();
                    let mut added = false;
                    f.panel(ui, |ui| {
                        eravon_ui::fields::stack(ui, |ui, st| {
                            st.field(ui, &add, None, None, |ui, w| {
                                let (resp, hit) = eravon_ui::fields::joined(ui, &mut typed, hint, w, eravon_ui::fields::Look { mono: true, ..Default::default() }, Some(|ui: &mut egui::Ui| eravon_ui::fields::inner_key(ui, &t(Key::ReadNetAdd), None).clicked() && ready));
                                added = hit.unwrap_or(false) || (ready && resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                            });
                        });
                    });
                    if added {
                        go = Some((step_add, typed.trim().to_string()));
                        typed.clear();
                    }
                    ui.ctx().data_mut(|d| d.insert_temp(id, typed));
                });
            });
        }
        if let Some((step, v)) = go {
            if step == Step::SetMessages {
                self.step(step, &[("on", &v)]);
            } else {
                self.step(step, &[("url", &v)]);
            }
        }
    }
}

