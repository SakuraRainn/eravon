use super::*;
use crate::house::i18n::{t, Key};
use crate::house::web::{self as w, Card, Want};
use eravon_ui::paint::wrapped;
use eravon_ui::palette::{c, C};
use eravon_ui::tokens::{self, Type};

const ROW_GAP: f32 = 16.0;
const LABEL_GAP: f32 = 16.0;
const LINE_GAP: f32 = 4.0;
const PAD: f32 = 10.0;

fn words(ui: &mut egui::Ui, s: &str, ty: Type, ink: C) {
    eravon_ui::paint::text(ui, s, ty, c(ink));
}

fn rows(ui: &mut egui::Ui, labels: &[String], mut each: impl FnMut(&mut egui::Ui, usize)) {
    let wide = labels.iter().map(|l| ui.painter().layout_no_wrap(l.clone(), Type::Body.font(), c(C::Ink2)).size().x).fold(0.0, f32::max).ceil();
    ui.add_space(ROW_GAP);
    for (i, l) in labels.iter().enumerate() {
        if i > 0 {
            ui.add_space(ROW_GAP);
        }
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            ui.allocate_ui_with_layout(egui::vec2(wide, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(wide);
                words(ui, l, Type::Body, C::Ink2);
            });
            ui.add_space(LABEL_GAP);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(0.0, LINE_GAP);
                ui.set_width(ui.available_width());
                each(ui, i);
            });
        });
    }
}

fn who_lines(ui: &mut egui::Ui, name: &str, address: &str) {
    if !name.is_empty() {
        words(ui, name, Type::Body, C::Ink);
    }
    words(ui, address, Type::MonoSmall, C::Ink2);
}

fn warned(ui: &mut egui::Ui, s: &str, warn: Key) {
    words(ui, s, Type::Body, C::Ink);
    words(ui, &t(warn), Type::Note, C::WarnInk);
}

fn chosen(ui: &mut egui::Ui, card: &Card) -> Option<usize> {
    let names: Vec<(String, String)> = card.ids.iter().map(|h| (w::named(h), h.address.clone())).collect();
    let id = ui.id().with("eravon-login-who");
    let width = ui.available_width();
    let inner_w = width - 2.0 * tokens::INPUT_PAD_X - 14.0 - tokens::KEY_GAP;
    let (name, address) = &names[card.at];
    let g1 = wrapped(ui, name, Type::Body.font(), c(C::Ink), Type::Body.line(), inner_w);
    let g2 = wrapped(ui, address, Type::MonoSmall.font(), c(C::Ink2), Type::MonoSmall.line(), inner_w);
    let h = g1.size().y + 2.0 + g2.size().y + 2.0 * PAD;
    let many = names.len() > 1;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, h), if many { egui::Sense::click() } else { egui::Sense::hover() });
    let open = eravon_ui::menu::is_open(ui.ctx(), id);
    let edge = if open { eravon_ui::input::Edge::Focus } else if many && resp.hovered() { eravon_ui::input::Edge::Hover } else { eravon_ui::input::Edge::Rest };
    ui.painter().add(eravon_ui::input::frame_shape(ui.ctx(), rect, id, edge));
    let at = rect.min + egui::vec2(tokens::INPUT_PAD_X, PAD);
    let second = at + egui::vec2(0.0, g1.size().y + 2.0);
    ui.painter().galley(at, g1, c(C::Ink));
    ui.painter().galley(second, g2, c(C::Ink2));
    if !many {
        return None;
    }
    eravon_ui::icons::glyph_at(ui.painter(), eravon_ui::icons::Glyph::Down, egui::pos2(rect.right() - tokens::INPUT_PAD_X - 7.0, rect.center().y), 14.0, c(C::Ink3));
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        eravon_ui::menu::toggle(ui.ctx(), id);
    }
    let items: Vec<eravon_ui::menu::Item> = names.iter().enumerate().map(|(i, (n, a))| eravon_ui::menu::Item::Row(eravon_ui::menu::Row { label: n, sub: a, check: Some(i == card.at), ..Default::default() })).collect();
    let picked = eravon_ui::menu::show_from(ui.ctx(), Some(ui.layer_id()), id, rect, ui.clip_rect(), false, width, &items);
    picked
}

impl Win {
    pub(super) fn web_modal(&mut self, ctx: &egui::Context) {
        let Some(card) = self.shell.desk.web.clone() else { return };
        if self.shell.covered() {
            return;
        }
        match &card.done {
            None => self.web_ask(ctx, &card),
            Some(d) => self.web_done(ctx, &card, d),
        }
    }

    fn web_ask(&mut self, ctx: &egui::Context, card: &Card) {
        let (picked, go, back) = Self::sheet_with(ctx, "web-ask", eravon_ui::metrics::MODAL_W, |ui, keys| match &card.want {
            Want::Prove(l) => {
                Self::sheet_head(ui, &t(Key::PvTitle), "");
                rows(ui, &[t(Key::WebSite), t(Key::WebAccount), t(Key::Address)], |ui, i| match i {
                    0 => words(ui, &l.ask.site, Type::Body, C::Ink),
                    1 => warned(ui, &l.account, Key::PvWarn),
                    _ => who_lines(ui, &w::named(&card.ids[card.at]), &l.address),
                });
                Self::sheet_keys(keys, &t(Key::CfBack), Some((&t(Key::GoodsTabConfirm), Role::Primary, true)));
                None
            }
            Want::Login(l) => {
                Self::sheet_head(ui, &t(Key::LgTitle), "");
                let mut picked = None;
                rows(ui, &[t(Key::WebSite), t(Key::IdGroup)], |ui, i| match i {
                    0 => warned(ui, &l.ask.site, Key::LgWarn),
                    _ => picked = chosen(ui, card),
                });
                Self::sheet_keys(keys, &t(Key::CfBack), Some((&t(Key::LgOk), Role::Primary, true)));
                picked
            }
        });
        if let Some(i) = picked {
            self.step(Step::WebPick, &[("n", &i.to_string())]);
        }
        if go {
            self.step(Step::WebAnswer, &[("v", "go")]);
        } else if back {
            self.step(Step::WebAnswer, &[("v", "cancel")]);
        }
    }

    fn web_done(&mut self, ctx: &egui::Context, card: &Card, d: &w::Done) {
        let login = matches!(card.want, Want::Login(_));
        let (_, hit, back) = Self::sheet_pick(ctx, "web-done", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &t(if login { Key::WlMined } else { Key::PvDone }), &card.want.ask().site);
            let mut said = Vec::new();
            if !d.opened {
                said.push(if login { Key::LgNoOpen } else { Key::PvNoOpen });
            }
            if login {
                said.push(Key::LgKeep);
            }
            for (i, k) in said.into_iter().enumerate() {
                ui.add_space(if i == 0 { ROW_GAP } else { LINE_GAP });
                words(ui, &t(k), Type::Body, C::WarnInk);
            }
            Self::sheet_keys_n(keys, &t(Key::ToastClose), &[(&t(Key::WebReturn), Role::Primary, true), (&t(Key::WebCopy), Role::Secondary, true)]);
        });
        match hit {
            Some(0) => {
                self.step(Step::WebAnswer, &[("v", "again")]);
            }
            Some(_) => {
                ctx.copy_text(d.url.clone());
                self.step(Step::WebAnswer, &[("v", "copy")]);
            }
            None if back => {
                self.step(Step::WebAnswer, &[("v", "cancel")]);
            }
            None => {}
        }
    }

    pub(super) fn web_approve(&mut self, ctx: &egui::Context, a: &w::Asked) {
        let (_, go, back) = Self::sheet_with(ctx, "door-ask", eravon_ui::metrics::MODAL_W, |ui, keys| {
            Self::sheet_head(ui, &t(if a.login { Key::LgAsk } else { Key::PvTitle }), "");
            let labels = if a.login { vec![t(Key::WebSite), t(Key::IdGroup)] } else { vec![t(Key::WebSite), t(Key::WebAccount), t(Key::Address)] };
            let last = labels.len() - 1;
            rows(ui, &labels, |ui, i| match i {
                0 if a.login => warned(ui, &a.site, Key::LgWarn),
                0 => words(ui, &a.site, Type::Body, C::Ink),
                i if i == last => who_lines(ui, &a.who, &a.address),
                _ => warned(ui, &a.account, Key::PvWarn),
            });
            Self::sheet_keys(keys, &t(Key::CfBack), Some((&t(Key::LgAskOk), Role::Primary, true)));
        });
        if go {
            self.step(Step::DoorApprove, &[]);
        } else if back {
            self.step(Step::DoorDecline, &[]);
        }
    }
}
