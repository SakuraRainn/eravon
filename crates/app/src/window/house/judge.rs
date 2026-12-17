use super::*;
use crate::house::action::Action as Step;
use crate::house::judge_card::Card;

impl Win {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn seal_card(
        &mut self,
        ui: &mut egui::Ui,
        judge: Option<&Result<Card, crate::house::seller::Said>>,
        sealable: bool,
        sealed: Option<&Result<eravon_dispute::seal::Sealed, crate::house::seller::Said>>,
        read: Step,
        seal: Step,
    ) {
        let lang = crate::lang::lang();
        let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
        let (mut ask_read, mut ask_dir) = (false, false);
        let mut audit_go: Option<String> = None;
        let one = matches!(judge, Some(Ok(c)) if crate::house::judge_card::may_seal(c));
        let who = match judge {
            Some(Ok(c)) => c.name.clone().unwrap_or_else(|| eravon_orders::table::short(&c.address)),
            _ => t(crate::house::i18n::Key::PlCands),
        };
        card::section(ui, &t(crate::house::i18n::Key::SealSection), "", |ui| {
            card::form(ui, |ui, f| match judge {
                None => {
                    if f.act(ui, &who, "", key::Key::new(&t(crate::house::i18n::Key::JudgeReadKey), Role::Secondary)).clicked() {
                        ask_read = true;
                    }
                }
                Some(Err(e)) => {
                    let _ = f.line(ui, None, &who, &crate::house::refusal::line(lang, &e.name, &e.detail), false, false, c(C::Ink), |_| ());
                }
                Some(Ok(card)) => match crate::house::judge_card::pick_said(card) {
                    Some(said) => {
                        let sub = format!("{} · {said}", t(crate::house::i18n::Key::JudgeRecipient));
                        if sealable {
                            if f.act(ui, &who, &sub, key::Key::new(&t(crate::house::i18n::Key::SealExportKey), Role::Primary).enabled(one)).clicked() {
                                ask_dir = true;
                            }
                        } else {
                            let _ = f.line(ui, None, &who, &sub, false, false, c(C::Ink), |_| ());
                            f.note(ui, &t(crate::house::i18n::Key::SealNothing));
                        }
                    }
                    None => {
                        let now = card.audit();
                        let running = matches!(now, crate::chainx::audit::State::Auditing | crate::chainx::audit::State::Partial(_));
                        let sub = super::cands::audit_state_word(lang, &card.key, &now).unwrap_or_default();
                        if sealable {
                            if f.act(ui, &who, &sub, key::Key::new(&t(crate::house::i18n::Key::SealExportKey), Role::Primary).enabled(!running)).clicked() {
                                audit_go = Some(card.address.clone());
                            }
                        } else {
                            let _ = f.line(ui, None, &who, &sub, false, false, c(C::Ink), |_| ());
                            f.note(ui, &t(crate::house::i18n::Key::SealNothing));
                        }
                    }
                },
            });
        });
        match sealed {
            Some(Ok(x)) => eravon_ui::states::okline(ui, Mark::Ok, &crate::house::i18n::filln(crate::house::i18n::Key::SealDone, &[&x.files.len().to_string()])),
            Some(Err(e)) => said_banner(ui, "judge-said-1", lang, &e.name, &e.detail),
            None => {}
        }
        if ask_read {
            self.step(read, &[("sheet", "false")]);
        }
        if let Some(who) = audit_go {
            self.step(Step::CandAudit, &[("a", &who)]);
        }
        let id: &'static str = if seal == Step::EvidenceSeal { "seal-export" } else { "bo-seal-export" };
        if ask_dir {
            self.hx.place_open = Some(id);
        }
        let home = self.shell.desk.sh.seller.field.home.clone();
        let data = self.shell.desk.data.clone();
        match self.place_sheet(ui.ctx(), id, &t(crate::house::i18n::Key::SealExportKey), &[(t(crate::house::i18n::Key::PlCands), who.clone())], &t(crate::house::i18n::Key::IdExportGroup), || crate::house::seam::downloads(&home, &data).unwrap_or_default()) {
            Placed::Go(dir) => self.step(seal, &[("dir", &dir)]),
            Placed::Close | Placed::Open => {}
        }
    }
}

impl Win {
    pub(super) fn terms_export_sheet(&mut self, ctx: &egui::Context, open: bool) {
        const ID: &str = "terms-export";
        if open {
            self.hx.place_open = Some(ID);
        }
        let t = |k: crate::house::i18n::Key| crate::house::i18n::t(k);
        let home = self.shell.desk.sh.seller.field.home.clone();
        let data = self.shell.desk.data.clone();
        if let Placed::Go(dir) = self.place_sheet(ctx, ID, &t(crate::house::i18n::Key::TermsExport), &[], &t(crate::house::i18n::Key::IdExportGroup), || crate::house::seam::downloads(&home, &data).unwrap_or_default()) {
            self.step(Step::TermsExport, &[("dir", &dir)]);
        }
    }
}
