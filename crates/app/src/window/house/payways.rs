use super::*;
use crate::house::action::Action as Step;

impl Win {
    pub(super) fn payout_card(&mut self, ctx: &egui::Context) {
        let Some((mut a, mut again)) = self.shell.desk.pay_payout.take() else { return };
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(crate::lang::lang(), k).0;
        let first = self.shell.desk.sh.seller.pay.as_ref().is_some_and(|p| p.payout.is_empty());
        let (_, save, cancel) = Self::sheet_with(ctx, "pay-payout", eravon_ui::metrics::MODAL_W, |ui, keys| {
            eravon_ui::sheet::title(ui, &t(if first { crate::house::i18n::Key::SetPayoutFirst } else { crate::house::i18n::Key::SetChangePayout }), "");
            field(ui, &t(crate::house::i18n::Key::SetPayout), None, |ui| {
                let _ = input::field(ui, &mut a, "0x…", ui.available_width(), input::Look { mono: true, ..input::Look::default() });
            });
            field(ui, &t(crate::house::i18n::Key::SetAgain), None, |ui| {
                let _ = input::field(ui, &mut again, "0x…", ui.available_width(), input::Look { mono: true, ..input::Look::default() });
            });
            Self::sheet_keys(keys, &t(crate::house::i18n::Key::CfBack), Some((&t(crate::house::i18n::Key::ReadNetSave), Role::Primary, !a.is_empty() && !again.is_empty())));
        });
        if cancel {
            return;
        }
        if !save {
            self.shell.desk.pay_payout = Some((a, again));
            return;
        }
        self.step(Step::SetPayout, &[("a", &a), ("again", &again)]);
        let said = self.shell.desk.sh.seller.pay.as_mut().and_then(|p| p.said.take());
        let bad = said.as_ref().is_some_and(|s| s.tone == crate::house::seller::Tone::Bad);
        if bad {
            self.shell.desk.pay_payout = Some((a, again));
        }
        if let Some(s) = said {
            let next = if s.tone != crate::house::seller::Tone::Bad { String::new() } else if s.detail.contains("https") { t(crate::house::i18n::Key::PayHttpsNext) } else { t(crate::house::i18n::Key::SaidNext) };
            self.shell.desk.sh.toast(crate::house::shell::Toast { tone: s.tone, head: s.detail.clone(), next, detail: if s.tone == crate::house::seller::Tone::Bad { Some(s.name.clone()) } else { None } });
            self.shell.desk.flush();
        }
    }
}
