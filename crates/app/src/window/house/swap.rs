use super::*;
use crate::house::action::Action as Step;
use crate::house::i18n::Key;

enum Press {
    Form(Vec<(&'static str, String)>),
    Go,
    ByTable,
    AddBack,
    Close,
    EthWay,
}

impl Win {
    pub(super) fn swap_key(&mut self, ui: &mut egui::Ui) {
        let lit = crate::house::swap::first_chain(&self.shell).is_some();
        if key::key(ui, &crate::house::i18n::t(Key::WlSwap), Role::Secondary, lit).clicked() {
            self.step(Step::WlSwapForm, &[("open", "true")]);
        }
    }

    pub(super) fn wallet_more_key(&mut self, ui: &mut egui::Ui) {
        let Some(find) = crate::house::flows::find_from(&self.shell) else { return };
        let lang = crate::lang::lang();
        let find_word = crate::house::i18n::get(lang, Key::FindTitle).0;
        let items = [eravon_ui::menu::row(&find_word)];
        if eravon_ui::menu::menu_key(ui, "wl-more", &crate::house::i18n::get(lang, Key::WlMore).0, false, eravon_ui::house::MENU_PICK_W, &items) == Some(0) {
            self.sheets_clear();
            self.ux.find_from = Some(find);
            self.ux.find_asked = false;
            self.typed.find_tx.clear();
        }
    }

    pub(super) fn swap_flows(&mut self, ui: &mut egui::Ui) {
        let lang = crate::lang::lang();
        let rows = crate::house::flows::wallet_views(&self.shell, lang);
        if rows.is_empty() {
            return;
        }
        let lit_id = self.shell.desk.lit_flow.clone();
        let mut press: Option<crate::house::flows::KeyView> = None;
        card::section(ui, &crate::house::i18n::get(lang, Key::WlFlowsHead).0, "", |ui| {
            card::form(ui, |ui, f| {
                for r in &rows {
                    f.key(("wl-flow", &r.id));
                    let lead = match r.mark {
                        "busy" => Mark::Busy,
                        "ok" => Mark::Ok,
                        _ => Mark::Warn,
                    };
                    let ink = if lit_id.as_deref() == Some(r.id.as_str()) { c(C::Accent) } else { c(C::Ink) };
                    let (_, hit) = f.line(ui, Some(card::Lead::Mark(lead)), &r.head, &r.sub, false, false, ink, |ui| {
                        let mut hit = None;
                        for k in &r.keys {
                            let role = if k.primary { Role::Commit } else { Role::Secondary };
                            let resp = key::show(ui, key::Key::new(&k.word, role).enabled(k.why.is_none()));
                            let clicked = match k.why.as_deref().filter(|w| !w.is_empty()) {
                                Some(w) => eravon_ui::layer::tip(resp, w).clicked(),
                                None => resp.clicked(),
                            };
                            if clicked && k.why.is_none() {
                                hit = Some(k.clone());
                            }
                        }
                        hit
                    });
                    if hit.is_some() {
                        press = hit;
                    }
                }
            });
        });
        let Some(k) = press else { return };
        if k.act == "to-net" {
            self.step(Step::Page, &[("to", crate::house::seam::PAGE_SETTINGS)]);
            self.step(Step::SetSection, &[("s", "network")]);
            return;
        }
        let refs: Vec<(&str, &str)> = k.args.iter().map(|(n, v)| (*n, v.as_str())).collect();
        self.step(k.step, &refs);
    }

    pub(in crate::window) fn find_sheet(&mut self, ctx: &egui::Context) {
        let Some(from) = self.ux.find_from else { return };
        let lang = crate::lang::lang();
        let tt = |k: Key| crate::house::i18n::get(lang, k).0;
        let busy = self.shell.desk.flying(crate::task::Kind::Flows).is_some();
        let typed = self.typed.find_tx.trim().to_ascii_lowercase();
        let found = self.shell.desk.sh.flows.as_ref().and_then(|f| f.found.as_ref()).filter(|(c, t, _)| *c == from && *t == typed).map(|(_, _, r)| r.clone());
        if self.ux.find_asked && !busy && matches!(found, Some(Ok(_))) {
            self.ux.find_from = None;
            self.ux.find_asked = false;
            return;
        }
        let refused = found.and_then(Result::err).filter(|_| self.ux.find_asked).map(|s| crate::house::shown::said::face(lang, &s, "").head);
        let chains: Vec<(u64, String, String)> = crate::house::sync::chains_of(&self.shell.desk.data, &self.shell.desk.addr, crate::house::sync::ALL)
            .into_iter()
            .map(|c| (c, crate::house::coin::chain_name_in(lang, c, self.shell.settings.chain(c).and_then(|x| x.name.as_deref())), crate::house::flows::target_sub(&self.shell, lang, c)))
            .collect();
        let items: Vec<eravon_ui::menu::Item> = chains.iter().map(|(c, n, sub)| eravon_ui::menu::Item::Row(eravon_ui::menu::Row { label: n, sub, check: Some(*c == from), ..Default::default() })).collect();
        let from_name = chains.iter().find(|(c, ..)| *c == from).map(|(_, n, _)| n.clone()).unwrap_or_default();
        let shaped = typed.len() == 66 && typed.starts_with("0x") && typed[2..].bytes().all(|b| b.is_ascii_hexdigit());
        let (mut go, mut close, mut pick) = (false, false, None);
        let out = sheet::show(
            ctx,
            sheet::Spec::new("wc-find", tk::SHEET_WIDE),
            self,
            |ui, me| {
                sheet::title(ui, &tt(Key::FindTitle), &tt(Key::FindSub));
                eravon_ui::fields::stack(ui, |ui, st| {
                    st.field(ui, &tt(Key::FindSource), None, None, |ui, _| {
                        pick = eravon_ui::house::select(ui, "wc-find-from", &from_name, !busy, &items).and_then(|i| chains.get(i).map(|(c, ..)| *c));
                    });
                    st.field(ui, &tt(Key::WlHash), None, refused.as_deref().map(|r| (r, true)), |ui, _| {
                        input::line(ui, &mut me.typed.find_tx, "0x…");
                    });
                });
            },
            |ui, _me| {
                go = key::key(ui, &tt(Key::FindGo), Role::Commit, shaped && !busy).clicked();
                close = key::key(ui, &tt(Key::CfBack), Role::Secondary, true).clicked();
            },
        );
        if let Some(c) = pick {
            self.ux.find_from = Some(c);
            self.ux.find_asked = false;
        }
        if close || out.esc {
            self.ux.find_from = None;
            self.ux.find_asked = false;
        } else if go {
            self.ux.find_asked = true;
            self.step(Step::FlowList, &[("tx", &typed), ("from-chain", &from.to_string())]);
        }
    }

    pub(super) fn swap_sheet(&mut self, ctx: &egui::Context) {
        let lang = crate::lang::lang();
        let Some(v) = crate::house::shown::swap::view(&self.shell, lang) else { return };
        let tt = |k: Key| crate::house::i18n::get(lang, k).0;
        let mut amount = v.amount.clone();
        let mut edited = false;
        let mut press: Option<Press> = None;
        let at_chain = v.chains.iter().position(|(c, _)| *c == v.chain);
        let chain_items: Vec<eravon_ui::menu::Item> = v.chains.iter().zip(&v.subs).enumerate().map(|(i, ((_, n), sub))| eravon_ui::menu::Item::Row(eravon_ui::menu::Row { label: n, sub, check: Some(Some(i) == at_chain), ..Default::default() })).collect();
        let pay_items = coin_items(&v.pays, &v.pay.key);
        let get_items = coin_items(&v.coins, &v.get.key);
        let mins: Vec<String> = v.minutes_all.iter().map(|m| crate::house::i18n::filln_in(lang, Key::MinutesN, &[&m.to_string()])).collect();
        let at_min = v.minutes_all.iter().position(|m| *m == v.minutes);
        let min_items: Vec<eravon_ui::menu::Item> = mins.iter().enumerate().map(|(i, m)| eravon_ui::menu::Item::Row(eravon_ui::menu::Row { label: m, check: Some(Some(i) == at_min), ..Default::default() })).collect();
        let slip_word = |bps: u32| format!("{:.1}%", f64::from(bps) / 100.0);
        let foot = match (crate::house::shown::said::sheet_line(lang, v.said.as_ref()), v.main.why.as_deref().filter(|w| !w.is_empty()), &v.note) {
            _ if v.half.is_some() => (v.half.clone().unwrap_or_default(), true),
            (Some((line, _)), _, _) => (line, true),
            (None, Some(why), _) => (why.to_string(), true),
            (None, None, Some(n)) if v.no_mev.is_none() => (n.clone(), false),
            _ => (String::new(), false),
        };
        let cancel = tt(Key::CfBack);
        let spec = sheet::Spec::new("wl-swap", eravon_ui::metrics::MODAL_WIDE_W);
        let (_, hit, back) = Self::sheet_pick_as(ctx, spec, |ui, keys| {
            Self::sheet_head(ui, &tt(Key::WlSwap), v.sub.as_deref().unwrap_or(""));
            if let Some(t) = &v.no_mev {
                states::banner(ui, states::Banner::Warn, t, |_| {});
            }
            eravon_ui::fields::stack(ui, |ui, st| {
                st.field(ui, &tt(Key::SetChain), None, None, |ui, _| {
                    if let Some(i) = eravon_ui::house::select(ui, "wl-swap-chain", &v.chain_name, !v.busy, &chain_items).filter(|i| Some(*i) != at_chain) {
                        press = Some(Press::Form(vec![("chain", v.chains[i].0.to_string())]));
                    }
                });
                let live = !v.busy;
                let ((all, pay_pick), get_pick, flip) = eravon_ui::house::pair(
                    ui,
                    "wl-swap",
                    &tt(Key::WlFlip),
                    live,
                    |ui| {
                        eravon_ui::house::leg(ui, &tt(Key::WlKindPay), v.pay.said.as_deref().unwrap_or(""), |ui, room| {
                            let r = eravon_ui::house::figure_edit(ui, "wl-swap-pay", &mut amount, "0", room, live);
                            edited |= r.changed();
                            r
                        }, |ui| {
                            let pick = eravon_ui::house::coin_chip(ui, "wl-swap-pay", &v.pay.name, live, &pay_items);
                            let all = eravon_ui::house::link(ui, &tt(Key::WlMax), live && !v.all_busy && v.pay.have.is_some());
                            (all, pick)
                        })
                        .1
                    },
                    |ui| {
                        let shown = if v.quoting && v.out.is_empty() { "…".to_string() } else if v.out.is_empty() { "0".to_string() } else { v.out.clone() };
                        eravon_ui::house::leg(ui, &tt(Key::WlGet), "", |ui, room| eravon_ui::house::figure_shown(ui, &shown, room), |ui| eravon_ui::house::coin_chip(ui, "wl-swap-get", &v.get.name, live, &get_items)).1
                    },
                );
                if all {
                    press = Some(Press::Form(vec![("all", "true".into())]));
                }
                if let Some(c) = pay_pick.and_then(|i| v.pays.get(i)).filter(|c| c.key != v.pay.key) {
                    press = Some(Press::Form(vec![("from-token", c.key.clone())]));
                }
                if let Some(c) = get_pick.and_then(|i| v.coins.get(i)).filter(|c| c.key != v.get.key) {
                    press = Some(Press::Form(vec![("to-token", c.key.clone())]));
                }
                if flip {
                    press = Some(Press::Form(vec![("flip", "true".into())]));
                }
                if !v.wrap {
                    let (slip_pick, min_pick) = st.pair_w(
                        ui,
                        DEADLINE_W,
                        |ui, st| {
                            st.field(ui, &tt(Key::WlSlip), None, None, |ui, _| {
                                let at = v.slippages.iter().position(|b| *b == v.slippage).unwrap_or(0);
                                eravon_ui::house::slider(ui, "wl-swap-slip", v.slippages.len(), at, |i| v.slippages.get(i).map(|b| slip_word(*b)).unwrap_or_default())
                            })
                        },
                        |ui, st| {
                            st.field(ui, &tt(Key::WlDeadline), None, None, |ui, _| {
                                let word = at_min.and_then(|i| mins.get(i)).map_or("", String::as_str);
                                eravon_ui::house::select(ui, "wl-swap-mins", word, live, &min_items).filter(|i| Some(*i) != at_min)
                            })
                        },
                    );
                    if let Some(i) = slip_pick {
                        press = Some(Press::Form(vec![("slippage-bps", v.slippages[i].to_string())]));
                    }
                    if let Some(i) = min_pick {
                        press = Some(Press::Form(vec![("deadline-mins", v.minutes_all[i].to_string())]));
                    }
                }
            });
            if let Some(g) = &v.gasless {
                card::form(ui, |ui, f| {
                    f.key("wl-gasless");
                    f.row_with(ui, None, &tt(Key::GlSwitch), &tt(Key::GlSwitchSub), card::Value::None, |ui| {
                        if eravon_ui::toggle::switch(ui, g.on, !v.busy).clicked() {
                            press = Some(Press::Form(vec![("gasless", (!g.on).to_string())]));
                        }
                    });
                });
                if g.on {
                    ui.label(egui::RichText::new(tt(Key::GlSay)).small());
                    let refs: Vec<(&str, kv::Val)> = g.rows.iter().map(|r| (r.label.as_str(), kv::Val::Text(r.value.clone()))).collect();
                    kv::kv(ui, &refs);
                }
            }
            if !v.rows.is_empty() {
                let refs: Vec<(&str, kv::Val)> = v.rows.iter().map(|r| (r.label.as_str(), if r.warn { kv::Val::Mark(Mark::Warn, r.value.clone()) } else { kv::Val::Text(r.value.clone()) })).collect();
                kv::kv(ui, &refs);
            }
            if let Some(e) = &v.eth_way {
                if let Some(say) = &e.say {
                    ui.label(egui::RichText::new(say).small());
                }
                if key::key(ui, &e.key.word, Role::Secondary, true).clicked() {
                    press = Some(Press::EthWay);
                }
            }
            if v.no_mev.is_some() {
                Self::sheet_keys_sides(keys, "", &[(&tt(Key::WlByTable), Role::Commit, !v.busy), (&tt(Key::WlAddBack), Role::Secondary, true)], &[(&cancel, Role::Secondary, true)]);
            } else {
                Self::sheet_keys(keys, &cancel, Some((&v.main.word, Role::Commit, v.main.lit)));
            }
            keys.note = if v.gasless.as_ref().is_some_and(|g| g.on) && v.main.why.is_none() && v.said.is_none() { (tt(Key::GlFoot), false) } else { foot.clone() };
        });
        if edited && press.is_none() {
            press = Some(Press::Form(vec![("amount", amount.trim().to_string())]));
        }
        match (hit, v.no_mev.is_some()) {
            (Some(0), false) => press = Some(Press::Go),
            (Some(0), true) => press = Some(Press::ByTable),
            (Some(1), true) => press = Some(Press::AddBack),
            (Some(_), true) => press = Some(Press::Close),
            _ => {}
        }
        if back {
            press = Some(Press::Close);
        }
        let ch = v.chain.to_string();
        let go = |via: Option<&str>| {
            let step = match (v.wrap, v.pay.key == eravon_literals::constants::FLOW_COIN_NATIVE) {
                (true, true) => Step::WlWrap,
                (true, false) => Step::WlUnwrap,
                _ => Step::WlSwap,
            };
            let mut args: Vec<(&str, String)> = vec![("chain", ch.clone()), ("from-token", v.pay.key.clone()), ("to-token", v.get.key.clone()), ("amount", v.amount.trim().to_string())];
            if !v.wrap {
                args.extend([("slippage-bps", v.slippage.to_string()), ("deadline-mins", v.minutes.to_string())]);
                args.extend(v.min.clone().map(|m| ("min", m)));
                args.extend(v.legs.map(|l| ("legs", l.to_string())));
            }
            args.extend(via.map(|x| ("via", x.to_string())));
            if v.gasless.as_ref().is_some_and(|g| g.on) {
                args.retain(|(k, _)| !matches!(*k, "min" | "legs" | "deadline-mins"));
                args.push(("gasless", "true".into()));
            }
            (step, args)
        };
        match press {
            Some(Press::EthWay) => {
                if let Some(e) = &v.eth_way {
                    let refs: Vec<(&str, &str)> = e.key.args.iter().map(|(n, x)| (*n, x.as_str())).collect();
                    self.step(e.key.step, &refs);
                }
            }
            Some(Press::Form(args)) => {
                let refs: Vec<(&str, &str)> = args.iter().map(|(k, x)| (*k, x.as_str())).collect();
                self.step(Step::WlSwapForm, &refs);
            }
            Some(Press::Go) => {
                let (step, args) = go(None);
                let refs: Vec<(&str, &str)> = args.iter().map(|(k, x)| (*k, x.as_str())).collect();
                self.step(step, &refs);
            }
            Some(Press::ByTable) => {
                let (step, args) = go(Some(eravon_wallet::swap::VIA_TABLE));
                let refs: Vec<(&str, &str)> = args.iter().map(|(k, x)| (*k, x.as_str())).collect();
                self.step(step, &refs);
            }
            Some(Press::AddBack) => {
                if let Some(url) = crate::house::swap::add_back_url(v.chain) {
                    self.typed.node_new.insert(v.chain, url);
                }
                self.step(Step::WlSwapForm, &[("open", "false")]);
                self.step(Step::Page, &[("to", crate::house::seam::PAGE_SETTINGS)]);
                self.step(Step::SetSection, &[("s", "network")]);
            }
            Some(Press::Close) => self.step(Step::WlSwapForm, &[("open", "false")]),
            None => {}
        }
    }
}

const DEADLINE_W: f32 = 150.0;

fn coin_items<'a>(list: &'a [crate::house::shown::swap::Coin], on: &str) -> Vec<eravon_ui::menu::Item<'a>> {
    list.iter().map(|c| eravon_ui::menu::Item::Row(eravon_ui::menu::Row { label: &c.name, trail: c.have.as_deref().unwrap_or(""), check: Some(c.key == on), ..Default::default() })).collect()
}

#[cfg(test)]
mod fit_tests {
    use super::*;
    use eravon_terms::u256::U256;
    use eravon_wallet::swap as sw;

    fn quote(impact: Option<u32>, private: Option<sw::Private>) -> sw::Quote {
        let n = |x: &str| U256::from_dec(x).expect("a number");
        sw::Quote { chain: 1, route: sw::Route::Pool, pay: None, get: Some("0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48".into()), amount: n("100000000000000000"), fee: 500, out: n("341520000"), gas: 120_000, impact_bps: impact, way: sw::Way::None, spender: "0x68b3465833fb72a70ecdf485e0e4c7bd8665fc45".into(), allowance: U256::ZERO, private, fee_need: Ok(n("20000000000000")), agreement: "agreed" }
    }

    fn drawn(q: sw::Quote, bad: bool) -> eravon_ui::probe::Sheet {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let f = crate::house::desk::SwapForm { chain: 1, pay: None, get: q.get.clone(), amount: "0.1".into(), slippage: eravon_literals::constants::SLIPPAGE_DEFAULT_BPS, minutes: eravon_literals::constants::DEADLINE_DEFAULT_MINS, gasless: None };
        let mut w = crate::house::wallet::Wallet::default();
        let key = crate::house::swap::key_of(&w, &f).expect("a quote key");
        w.quote = Some(crate::house::swap::QuoteRead { key, at: crate::house::desk::wall_now(), got: Ok(q) });
        if bad {
            w.said = Some(crate::house::seller::Said::bad(eravon_wallet::swap::E_SWAP_MOVED, "价格已变"));
        }
        sh.desk.sh.wallet = Some(w);
        sh.desk.swap_form = Some(f);
        let mut win = crate::window::faces::fresh_win(sh, Typed::default(), Ux { wizard_asked: true, ..Ux::default() });
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(crate::window::W, crate::window::H));
        for i in 0..12 {
            eravon_ui::probe::begin(&ctx);
            let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(f64::from(i) * 0.5), ..Default::default() }, |ui| win.swap_sheet(ui.ctx()));
        }
        eravon_ui::probe::sheets(&ctx).into_iter().rfind(|s| s.id == "wl-swap").expect("the swap sheet")
    }

    #[test]
    fn the_swap_sheet_fits_the_default_window_without_scrolling() {
        let drawn_all: Vec<eravon_ui::probe::Sheet> = [(quote(Some(180), Some(sw::Private::Row("https://rpc.mevblocker.io".into()))), true), (quote(Some(180), Some(sw::Private::Gone("rpc.mevblocker.io"))), true), (quote(None, None), false)].into_iter().map(|(q, bad)| drawn(q, bad)).collect();
        let sizes: Vec<(f32, f32, bool)> = drawn_all.iter().map(|s| (s.content, s.room, s.bar)).collect();
        assert!(drawn_all.iter().all(|s| !s.bar && s.content <= s.room), "victim: a person who has to scroll inside the swap sheet to see the rows or the failure line: (content, room, bar) {sizes:?}");
    }
}
