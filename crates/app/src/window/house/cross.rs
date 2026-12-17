use super::*;
use crate::house::action::Action as Step;
use crate::house::i18n::Key;

enum Press {
    Form(Vec<(&'static str, String)>),
    Go,
    EthIn(u64),
    ToNet,
    Way(crate::house::flows::KeyView),
    Close,
}

impl Win {
    pub(super) fn cross_key(&mut self, ui: &mut egui::Ui) {
        let lang = crate::lang::lang();
        let why = crate::house::flows::cross_key_why(&self.shell, lang);
        let word = crate::house::i18n::get(lang, Key::XCross).0;
        let mut k = key::Key::new(&word, Role::Secondary).enabled(why.is_none());
        if let Some(w) = why.as_deref() {
            k = k.why(w);
        }
        if key::show(ui, k).clicked() && why.is_none() {
            self.step(Step::FlowDeposit, &[("sheet", "open"), ("entry", "wallet")]);
        }
    }

    pub(super) fn open_sheet(&mut self, ctx: &egui::Context) {
        match self.shell.desk.wallet_sheet() {
            Some(crate::house::desk::WalletSheet::Swap) => self.swap_sheet(ctx),
            Some(crate::house::desk::WalletSheet::Cross) => self.cross_sheet(ctx),
            None => {}
        }
    }

    pub(super) fn cross_sheet(&mut self, ctx: &egui::Context) {
        let lang = crate::lang::lang();
        let Some(v) = crate::house::cross::sheet_view(&self.shell, lang) else { return };
        let tt = |k: Key| crate::house::i18n::get(lang, k).0;
        let mut amount = v.amount.clone();
        let mut edited = false;
        let mut press: Option<Press> = None;
        let chain_items = |on: u64| -> Vec<eravon_ui::menu::Item<'_>> { v.chains.iter().zip(&v.subs).map(|((c, n), sub)| eravon_ui::menu::Item::Row(eravon_ui::menu::Row { label: n, sub, check: Some(*c == on), ..Default::default() })).collect() };
        let from_items = chain_items(v.from);
        let to_items = chain_items(v.to);
        let coin_items: Vec<eravon_ui::menu::Item> = v.coins.iter().map(|c| eravon_ui::menu::Item::Row(eravon_ui::menu::Row { label: &c.name, trail: c.have.as_deref().unwrap_or(""), check: Some(c.key == v.coin.key), ..Default::default() })).collect();
        let live = !v.sending;
        let foot = v.foot.clone().map_or((String::new(), false), |(bad, text)| (text, bad));
        let cancel = tt(Key::CfBack);
        let spec = sheet::Spec::new("wl-cross", eravon_ui::metrics::MODAL_WIDE_W);
        let (_, hit, back) = Self::sheet_pick_as(ctx, spec, |ui, keys| {
            Self::sheet_head(ui, &tt(Key::XCross), "");
            eravon_ui::fields::stack(ui, |ui, _| {
                let (from, to, flip) = eravon_ui::house::pair(
                    ui,
                    "wl-cross",
                    &tt(Key::WlFlip),
                    live,
                    |ui| eravon_ui::house::chain_leg(ui, "wl-cross-from", &tt(Key::FlowFrom), &v.from_name, live, &from_items),
                    |ui| eravon_ui::house::chain_leg(ui, "wl-cross-to", &tt(Key::FlowTo), &v.to_name, live, &to_items),
                );
                if let Some((c, _)) = from.and_then(|i| v.chains.get(i)).filter(|(c, _)| *c != v.from) {
                    press = Some(Press::Form(vec![("from-chain", c.to_string())]));
                }
                if let Some((c, _)) = to.and_then(|i| v.chains.get(i)).filter(|(c, _)| *c != v.to) {
                    press = Some(Press::Form(vec![("to-chain", c.to_string())]));
                }
                if flip {
                    press = Some(Press::Form(vec![("flip", "true".into())]));
                }
                let (all, pick) = eravon_ui::house::leg(
                    ui,
                    &tt(Key::OrdersAmount),
                    v.have_said.as_deref().unwrap_or(""),
                    |ui, room| {
                        let r = eravon_ui::house::figure_edit(ui, "wl-cross-amount", &mut amount, "0", room, live);
                        edited |= r.changed();
                        r
                    },
                    |ui| {
                        let pick = eravon_ui::house::coin_chip(ui, "wl-cross-coin", &v.coin.name, live, &coin_items);
                        let all = eravon_ui::house::link(ui, &tt(Key::WlMax), live && v.all.is_some());
                        (all, pick)
                    },
                )
                .1;
                if all {
                    press = Some(Press::Form(vec![("all", "true".into())]));
                }
                if let Some(c) = pick.and_then(|i| v.coins.get(i)).filter(|c| c.key != v.coin.key) {
                    press = Some(Press::Form(vec![("token", c.key.clone())]));
                }
            });
            match &v.boxed {
                Some(b) => states::banner(ui, states::Banner::Note, b, |_| {}),
                None => {
                    let refs: Vec<(&str, kv::Val)> = v.rows.iter().map(|(k, x)| (k.as_str(), kv::Val::Text(x.clone()))).collect();
                    eravon_ui::house::notes(ui, |ui| kv::kv(ui, &refs));
                }
            }
            if let Some(s) = &v.strip {
                let bring = states::banner(ui, states::Banner::Warn, s, |ui| v.eth_in.is_some() && key::key(ui, &tt(Key::XBringEth), Role::Secondary, true).clicked());
                if let (true, Some(from)) = (bring, v.eth_in) {
                    press = Some(Press::EthIn(from));
                }
            }
            if let Some(way) = &v.eth_way {
                if let Some(say) = &way.say {
                    states::hint(ui, say);
                }
                if key::key(ui, &way.key.word, Role::Secondary, true).clicked() {
                    press = Some(Press::Way(way.key.clone()));
                }
            }
            if let Some(n) = &v.route_note {
                states::hint(ui, n);
            }
            if v.eth_line && eravon_ui::house::quiet_link(ui, &tt(Key::XEthLine)) {
                press = Some(Press::ToNet);
            }
            Self::sheet_keys(keys, &cancel, Some((&v.main.word, Role::Commit, v.main.lit)));
            keys.note = match (&v.note, foot.0.is_empty()) {
                (Some(n), true) => (n.clone(), false),
                _ => foot.clone(),
            };
        });
        if edited && press.is_none() {
            press = Some(Press::Form(vec![("amount", amount.trim().to_string())]));
        }
        if hit == Some(0) {
            press = Some(Press::Go);
        }
        if back {
            press = Some(Press::Close);
        }
        match press {
            Some(Press::Form(args)) => {
                let mut all: Vec<(&str, &str)> = vec![("sheet", "edit")];
                all.extend(args.iter().map(|(k, x)| (*k, x.as_str())));
                self.step(Step::FlowDeposit, &all);
            }
            Some(Press::Go) => {
                let (from, to) = (v.from.to_string(), v.to.to_string());
                self.step(Step::FlowDeposit, &[("from-chain", &from), ("to-chain", &to), ("token", &v.coin.key), ("amount", v.amount.trim()), ("send", "true")]);
            }
            Some(Press::EthIn(from)) => {
                let (from, to) = (from.to_string(), v.to.to_string());
                self.step(Step::Page, &[("to", crate::house::seam::PAGE_SETTINGS)]);
                self.step(Step::SetSection, &[("s", "network")]);
                self.step(Step::FlowDeposit, &[("from-chain", &from), ("to-chain", &to), ("send", "false"), ("sheet", "open")]);
            }
            Some(Press::ToNet) => {
                self.step(Step::FlowDeposit, &[("sheet", "close")]);
                self.step(Step::Page, &[("to", crate::house::seam::PAGE_SETTINGS)]);
                self.step(Step::SetSection, &[("s", "network")]);
            }
            Some(Press::Way(k)) => self.way_step(Some(k)),
            Some(Press::Close) => self.step(Step::FlowDeposit, &[("sheet", "close")]),
            None => {}
        }
    }
}

#[cfg(test)]
mod one_sheet {
    use super::*;

    fn drawn(seller: bool, cross_last: bool) -> Vec<String> {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.desk.sh.wallet = Some(crate::house::wallet::Wallet::default());
        let swap = crate::house::desk::SwapForm { chain: 1, pay: None, get: None, amount: String::new(), slippage: eravon_literals::constants::SLIPPAGE_DEFAULT_BPS, minutes: eravon_literals::constants::DEADLINE_DEFAULT_MINS, gasless: None };
        let cross = crate::house::desk::BridgeForm { from: 10, to: 1, token: Some("0x0b2c639c533813f4aa9d7837caf62653d097ff85".into()), entry: crate::house::desk::Entry::Wallet, ..Default::default() };
        if cross_last {
            sh.desk.open_swap(swap);
            sh.desk.open_cross(cross);
        } else {
            sh.desk.open_cross(cross);
            sh.desk.open_swap(swap);
        }
        let mut win = crate::window::faces::fresh_win(sh, Typed::default(), Ux { wizard_asked: true, ..Ux::default() });
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(crate::window::W, crate::window::H));
        for i in 0..6 {
            eravon_ui::probe::begin(&ctx);
            let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(f64::from(i) * 0.5), ..Default::default() }, |ui| {
                if seller {
                    win.seller_wallet_page(ui);
                } else {
                    win.wallet_page(ui);
                }
            });
        }
        eravon_ui::probe::sheets(&ctx).into_iter().map(|s| s.id.to_string()).filter(|id| id == "wl-swap" || id == "wl-cross").collect()
    }

    fn one_at_a_time(seller: bool) {
        let cross = drawn(seller, true);
        assert!(cross.iter().any(|s| s == "wl-cross") && !cross.iter().any(|s| s == "wl-swap"), "victim: a person who presses the cross-chain key and sees nothing, or sees it stacked on the swap sheet: {cross:?}");
        let swap = drawn(seller, false);
        assert!(swap.iter().any(|s| s == "wl-swap") && !swap.iter().any(|s| s == "wl-cross"), "victim: a person who opens the swap sheet and finds the cross-chain sheet stacked with it: {swap:?}");
    }

    #[test]
    fn the_buyer_wallet_draws_only_the_sheet_opened_last() {
        one_at_a_time(false);
    }

    #[test]
    fn the_seller_wallet_draws_only_the_sheet_opened_last() {
        one_at_a_time(true);
    }
}
