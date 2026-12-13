use crate::button::{key, size_of, Key, Role};
use crate::palette::{c, C};
use crate::{motion, tokens};

pub const GOODS_TERM_MIN_W: f32 = 48.0;
pub const GOODS_EDITOR_H: f32 = 220.0;
pub const TEXT_BOX_MAX_H: f32 = 260.0;
pub const COPY_KEY: f32 = 19.0;
pub const COPY_GLYPH: f32 = 15.0;
pub const OPEN_MARK: f32 = 15.0;
pub const OPEN_MARK_INSET: f32 = 2.0;
pub const ROW_VALUE_MIN_W: f32 = 80.0;
pub const ALL_CLEAR_PAD_X: f32 = 20.0;
pub const ALL_CLEAR_PAD_Y: f32 = 44.0;
pub const ALL_CLEAR_MARK: f32 = 40.0;
pub const ALL_CLEAR_GAP: f32 = 10.0;
pub const KEYFILE_DROP_H: f32 = 72.0;
pub const PROBE_EDGE_SLACK: f32 = 0.5;
pub const PROBE_SAME_H_SLACK: f32 = 1.0;
pub const PROBE_CLICK_MIN_H: f32 = 20.0;

pub const WINDOW_W: f32 = 1180.0;
pub const WINDOW_H: f32 = 760.0;
pub const CARD_MIN_W: f32 = 200.0;
pub const HAIRLINE: f32 = 1.0;
pub const FOLD_GAP: f32 = 12.0;
pub const EMPTY_PAD_CARD: f32 = 20.0;
pub const EMPTY_PAD_INLINE: f32 = 16.0;
pub const DROP_H: f32 = 112.0;
pub const SKELETON_TWO: [f32; 2] = [0.7, 0.5];
pub const SKEL_SHORT: f32 = 0.35;
pub const SKEL_FIG: f32 = 0.5;
pub const SKEL_MID: f32 = 0.6;
pub const SKEL_LONG: f32 = 0.9;
pub const RAIL_NOTE_CHARS: usize = 40;
pub const PASTE_MAX_H: f32 = 96.0;
pub const WORDS_MASK_H: f32 = 106.0;
pub const FORM_SEG_W: f32 = 160.0;
pub const DD_MENU_MIN_W: f32 = 160.0;
pub const ROLE_MENU_W: f32 = 150.0;
pub const LADDER_PCT_W: f32 = 120.0;
pub const WIZ_SLIDE: f32 = 24.0;
pub const MESSAGE_H: f32 = 40.0;

pub const DATE_W: f32 = 136.0;
pub fn search_beside_dates(total: f32) -> f32 {
    let date = DATE_W + tokens::S2;
    total - date - date
}

pub const COL_MARK: f32 = 20.0;
pub const COL_STATE: f32 = 72.0;
pub const COL_PILL: f32 = 56.0;
pub const COL_NARROW: f32 = 64.0;
pub const COL_ORDER_NO: f32 = 216.0;
pub const COL_HOME_NO: f32 = 216.0;
pub const COL_WHO: f32 = 80.0;
pub const COL_DEADLINE: f32 = 110.0;
pub const COL_HOME_DEADLINE: f32 = 88.0;
pub const COL_REST: f32 = 1.0;
pub const COL_QUEUED_AT: f32 = 96.0;
pub const COL_AMOUNT: f32 = 120.0;
pub const COL_HOME_AMOUNT: f32 = 110.0;
pub const COL_HOME_WHO: f32 = 72.0;
pub const COL_WHO_MAX: f32 = 200.0;
pub const MENU_PICK_W: f32 = 300.0;
pub const COL_TIME: f32 = 110.0;
pub const COL_RECORD_TIME: f32 = 150.0;
pub const COL_KIND: f32 = 90.0;
pub const COL_PRICE: f32 = 130.0;
pub const COL_JUDGES: f32 = 180.0;
pub const COL_WHEN: f32 = 150.0;
pub const REST: crate::table::Col = crate::table::Col::Fr(1.0);

pub const QR_SIDE: f32 = 160.0;
pub const QR_PLATE_W: f32 = QR_SIDE + 2.0 * crate::paint::QR_PAD;
pub const QR_CAPTION_GAP: f32 = 10.0;
pub const GAS_KEY_W: f32 = 88.0;
pub const GAS_COL_GAP: f32 = 20.0;
pub const GAS_ROW_GAP: f32 = 20.0;
pub const GAS_GROUP_GAP: f32 = 28.0;
pub const GAS_ADDR_LINE: usize = 21;

fn addr_w(ctx: &egui::Context) -> f32 {
    ctx.fonts_mut(|f| f.layout_no_wrap("0".repeat(GAS_ADDR_LINE), tokens::Type::Mono.font(), egui::Color32::BLACK).size().x).ceil()
}

fn key_w(ctx: &egui::Context, word: &str) -> f32 {
    ctx.fonts_mut(|f| f.layout_no_wrap(word.to_string(), tokens::Type::Body.font(), egui::Color32::BLACK).size().x).ceil().max(GAS_KEY_W)
}

pub fn address_face_w(ctx: &egui::Context, key_word: &str, plate_w: f32) -> f32 {
    2.0 * tokens::SHEET_PAD + key_w(ctx, key_word) + GAS_COL_GAP + addr_w(ctx) + GAS_GROUP_GAP + plate_w
}

pub fn address_face(ui: &mut egui::Ui, key_word: &str, address: &str, caption: &str, plate_w: f32, plate: impl FnOnce(&mut egui::Ui)) {
    use tokens::Type;
    let aw = addr_w(ui.ctx());
    let kw = key_w(ui.ctx(), key_word);
    let pw = plate_w;
    let words_w = kw + GAS_COL_GAP + aw;
    let side = ui.available_width() + 0.5 >= words_w + GAS_GROUP_GAP + pw;
    let text = |s: &str, ty: Type, colour: egui::Color32, wrap: Option<f32>| {
        let mut job = egui::text::LayoutJob::single_section(s.to_string(), egui::TextFormat { font_id: ty.font(), color: colour, line_height: Some(Type::Body.line()), ..Default::default() });
        if let Some(w) = wrap {
            job.wrap = egui::text::TextWrapping { max_width: w, break_anywhere: true, ..Default::default() };
        }
        let g = ui.fonts_mut(|f| f.layout_job(job));
        let base = g.rows.first().and_then(|r| r.glyphs.first()).map(|x| x.pos.y).unwrap_or(0.0);
        (g, base)
    };
    let (kg, kb) = text(key_word, Type::Body, c(C::Ink2), None);
    let (vg, vb) = text(address, Type::Mono, c(C::Ink), Some(aw + 0.5));
    let base = kb.max(vb);
    let words_h = (base - kb + kg.size().y).max(base - vb + vg.size().y);
    let cap = {
        let mut job = egui::text::LayoutJob::single_section(caption.to_string(), egui::TextFormat { font_id: Type::Small.font(), color: c(C::Ink3), line_height: Some(Type::Body.line()), ..Default::default() });
        job.wrap.max_width = pw;
        job.halign = egui::Align::Center;
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let code_h = pw + QR_CAPTION_GAP + cap.size().y;
    let room = ui.available_width();
    let h = if side { words_h.max(code_h) } else { words_h + GAS_ROW_GAP + code_h };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(room, h), egui::Sense::hover());
    let (words_at, code_at) = if side {
        (egui::pos2(rect.left(), rect.center().y - words_h / 2.0), egui::pos2(rect.right() - pw, rect.center().y - code_h / 2.0))
    } else {
        (rect.left_top(), egui::pos2(rect.center().x - pw / 2.0, rect.top() + words_h + GAS_ROW_GAP))
    };
    ui.painter().galley(egui::pos2(words_at.x, words_at.y + base - kb), kg, c(C::Ink2));
    let at = egui::pos2(words_at.x + kw + GAS_COL_GAP, words_at.y + base - vb);
    let mut line = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(at, vg.size())));
    line.add(egui::Label::new(vg).selectable(true));
    let mut code_ui = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(code_at, egui::vec2(pw, code_h))).layout(egui::Layout::top_down(egui::Align::Center)));
    plate(&mut code_ui);
    code_ui.add_space(QR_CAPTION_GAP);
    let cr = code_ui.allocate_exact_size(egui::vec2(pw, cap.size().y), egui::Sense::hover()).0;
    code_ui.painter().galley(egui::pos2(cr.center().x, cr.top()), cap, c(C::Ink3));
}

pub fn cover_message(ui: &mut egui::Ui, id_salt: &str, busy: Option<&str>, trouble: Option<&str>, gap: f32) {
    let id = ui.id().with(("eravon-cover-message", id_salt));
    let on = busy.is_some() || trouble.is_some();
    let open = motion::flag(ui.ctx(), id, on, tokens::MID);
    if open <= 0.0 {
        return;
    }
    let h_id = id.with("h");
    let full_h = ui.ctx().data(|d| d.get_temp::<f32>(h_id)).unwrap_or(MESSAGE_H);
    let shown_h = (gap + full_h) * open;
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, shown_h), egui::Sense::hover());
    let inner = egui::Rect::from_min_size(egui::pos2(rect.left(), rect.top() + gap * open), egui::vec2(w, full_h));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Center)));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.multiply_opacity(open);
    let r = child.vertical_centered(|ui| {
        if let Some(s) = busy {
            crate::sheet::busy_note(ui, s, true);
        } else if let Some(s) = trouble {
            crate::states::note_box(ui, s);
        }
    });
    let got = r.response.rect.height();
    if on && (got - full_h).abs() > 0.5 {
        ui.ctx().data_mut(|d| d.insert_temp(h_id, got));
        ui.ctx().request_discard("gate message height changed");
    }
}

pub fn center_keys(ui: &mut egui::Ui, left: Option<&str>, right: &str, right_live: bool) -> (bool, bool) {
    let lw = left.map(|l| size_of(ui, &Key::new(l, Role::Secondary)).x + tokens::S2).unwrap_or(0.0);
    let rw = size_of(ui, &Key::new(right, Role::Primary)).x;
    let w = ui.available_width();
    let (row, _) = ui.allocate_exact_size(egui::vec2(w, tokens::KEY_H), egui::Sense::hover());
    let start = row.center().x - (lw + rw) / 2.0;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(egui::Rect::from_min_size(egui::pos2(start, row.top()), egui::vec2(lw + rw + 1.0, row.height()))).layout(egui::Layout::left_to_right(egui::Align::Center)));
    child.spacing_mut().item_spacing.x = tokens::S2;
    let l = left.map(|l| key(&mut child, l, Role::Secondary, true).clicked()).unwrap_or(false);
    let r = key(&mut child, right, Role::Primary, right_live).clicked();
    (l, r)
}

pub fn step_slide<R>(ui: &mut egui::Ui, at: usize, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let dir_id = egui::Id::new("eravon-wizard-dir");
    let (was, dir) = ui.ctx().data(|d| d.get_temp::<(usize, f32)>(dir_id)).unwrap_or((at, 0.0));
    let dir = if was == at { dir } else if at > was { 1.0 } else { -1.0 };
    ui.ctx().data_mut(|d| d.insert_temp(dir_id, (at, dir)));
    let p = motion::enter(ui.ctx(), egui::Id::new("eravon-wizard-step"), at as u64, 0.0, 0.22 * tokens::PACE, motion::Curve::Ease);
    motion::shifted(ui, egui::vec2(WIZ_SLIDE * dir * (1.0 - p), 0.0), p, at as u64, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui)
    })
}

pub fn choice_line(ui: &mut egui::Ui, id: egui::Id, on: bool, title: &str) -> egui::Response {
    let w = ui.available_width();
    let text_x = 14.0 + 8.0 + 8.0 + 10.0;
    let h = 12.0 + tokens::Type::Strong.line() + 12.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::click());
    let lit = motion::flag(ui.ctx(), id.with("on"), on, tokens::FAST);
    let dot = motion::to(ui.ctx(), id.with("dot"), if on { 1.0 } else { 0.0 }, tokens::FAST, motion::Curve::Spring);
    let p = ui.painter().clone();
    let fill = crate::palette::mix(c(C::Surface), c(C::Sel), lit);
    let edge = crate::palette::mix(c(C::Line), c(C::Accent), lit);
    p.rect(rect, tokens::Radius::Menu.egui(), fill, egui::Stroke::new(1.0_f32, edge), egui::StrokeKind::Inside);
    let rc = egui::pos2(rect.left() + 14.0 + 8.0, rect.center().y);
    p.circle_stroke(rc, 7.5, egui::Stroke::new(1.5_f32, edge));
    if dot > 0.0 {
        p.circle_filled(rc, 4.5 * dot, c(C::Accent));
    }
    p.text(egui::pos2(rect.left() + text_x, rect.center().y), egui::Align2::LEFT_CENTER, title, tokens::Type::Strong.font(), c(C::Ink));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub const CHIP_H: f32 = 30.0;
pub const CHIP_PAD: f32 = 12.0;
pub const CHIP_X: f32 = 20.0;
pub const CHIP_GAP: f32 = 6.0;
pub const CHIP_X_GLYPH: f32 = 10.0;
pub const CHIP_PLUS: f32 = 13.0;

pub fn chain_chip(ui: &mut egui::Ui, name: &str, removable: bool, tip: &str) -> bool {
    let g = crate::paint::galley(ui, name, crate::tokens::Type::Body, c(C::Ink));
    let tail = if removable { CHIP_GAP + CHIP_X + CHIP_GAP } else { CHIP_PAD };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(CHIP_PAD + g.size().x + tail, CHIP_H), egui::Sense::hover());
    ui.painter().rect_filled(rect, CHIP_H / 2.0, c(C::Tone));
    ui.painter().galley(egui::pos2(rect.left() + CHIP_PAD, rect.center().y - g.size().y / 2.0), g, c(C::Ink));
    if !removable {
        return false;
    }
    let x = egui::Rect::from_center_size(egui::pos2(rect.right() - CHIP_GAP - CHIP_X / 2.0, rect.center().y), egui::vec2(CHIP_X, CHIP_X));
    let resp = ui.interact(x, ui.id().with(("chain-chip-x", name)), egui::Sense::click());
    crate::button::paint_icon_key_sized(ui, x, &resp, crate::icons::Glyph::No, ui.is_enabled(), CHIP_X / 2.0, CHIP_X_GLYPH);
    crate::layer::tip(resp, tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

pub fn add_chip_key(ui: &mut egui::Ui, salt: &str, label: &str, items: &[crate::menu::Item]) -> Option<usize> {
    let id = ui.id().with(("eravon-menu", salt));
    let g = crate::paint::galley(ui, label, crate::tokens::Type::Body, c(C::AccentInk));
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(CHIP_PAD + CHIP_PLUS + CHIP_GAP + g.size().x + CHIP_PAD, CHIP_H), egui::Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CHIP_H / 2.0, c(C::AccentWash));
    }
    let icon = egui::Rect::from_center_size(egui::pos2(rect.left() + CHIP_PAD + CHIP_PLUS / 2.0, rect.center().y), egui::vec2(CHIP_PLUS, CHIP_PLUS));
    crate::icons::draw_glyph(ui.painter(), crate::icons::Glyph::Plus, icon, c(C::AccentInk));
    ui.painter().galley(egui::pos2(icon.right() + CHIP_GAP, rect.center().y - g.size().y / 2.0), g, c(C::AccentInk));
    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        crate::menu::toggle(ui.ctx(), id);
    }
    let picked = crate::menu::show_from(ui.ctx(), Some(ui.layer_id()), id, rect, ui.clip_rect(), false, crate::house::DD_MENU_MIN_W, items);
    if crate::menu::is_open(ui.ctx(), id) && crate::layer::follow(ui, id, rect) {
        crate::menu::set(ui.ctx(), id, false);
    }
    picked
}

pub fn notes<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let gap = crate::sheet::Spec::new("", 0.0).keys_above;
    ui.add_space((gap - ui.spacing().item_spacing.y).max(0.0));
    add(ui)
}

pub const LEG_PAD_X: f32 = 14.0;
pub const LEG_PAD_TOP: f32 = 8.0;
pub const LEG_PAD_BOTTOM: f32 = 8.0;
pub const LEG_GAP: f32 = 4.0;
pub const LEG_HEAD_H: f32 = 18.0;
pub const LEG_BODY_H: f32 = 26.0;
pub const LEG_RADIUS: f32 = 12.0;
pub const LEG_FIGURE: f32 = 20.0;
pub const FLIP_KEY: f32 = 34.0;
pub const FLIP_GLYPH: f32 = 16.0;
pub const FLIP_RING: f32 = 4.0;
pub const COIN_CHIP_H: f32 = 26.0;
pub const COIN_CHIP_PAD_L: f32 = 12.0;
pub const COIN_CHIP_PAD_R: f32 = 10.0;
pub const COIN_CHIP_GLYPH: f32 = 12.0;
pub const LINK_PAD_X: f32 = 4.0;
pub const SELECT_GLYPH: f32 = 14.0;

fn figure_font() -> egui::FontId {
    egui::FontId::new(LEG_FIGURE, egui::FontFamily::Monospace)
}

pub fn leg<A, B>(ui: &mut egui::Ui, label: &str, said: &str, main: impl FnOnce(&mut egui::Ui, f32) -> A, right: impl FnOnce(&mut egui::Ui) -> B) -> (A, B) {
    egui::Frame::new()
        .fill(c(C::Tone))
        .corner_radius(egui::CornerRadius::same(LEG_RADIUS as u8))
        .inner_margin(egui::Margin { left: LEG_PAD_X as i8, right: LEG_PAD_X as i8, top: LEG_PAD_TOP as i8, bottom: LEG_PAD_BOTTOM as i8 })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = LEG_GAP;
            crate::width::then_at(
                ui,
                LEG_HEAD_H,
                |ui| {
                    if !said.is_empty() {
                        crate::paint::text(ui, said, tokens::Type::Small, c(C::Ink2));
                    }
                },
                |ui, _| crate::paint::text(ui, label, tokens::Type::Small, c(C::Ink2)),
            );
            crate::width::then_at(ui, LEG_BODY_H, right, main)
        })
        .inner
}

pub fn figure_edit(ui: &mut egui::Ui, salt: &str, text: &mut String, hint: &str, room: f32, live: bool) -> egui::Response {
    let id = egui::Id::new(("figure-edit", salt));
    let held = id.with("held");
    if ui.memory(|m| m.has_focus(id)) {
        if let Some(h) = ui.data(|d| d.get_temp::<String>(held)) {
            *text = h;
        }
    }
    let r = crate::compose::around(ui, id, text, |ui, text| {
        let edit = egui::TextEdit::singleline(text)
            .id(id)
            .frame(egui::Frame::NONE)
            .font(figure_font())
            .text_color(c(C::Ink))
            .hint_text(egui::RichText::new(hint).font(figure_font()).color(c(C::Ink3)))
            .margin(egui::Margin::ZERO)
            .desired_width(room);
        ui.add_enabled(live, edit)
    });
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(held, text.clone()));
    } else {
        ui.data_mut(|d| d.remove::<String>(held));
    }
    r
}

pub fn figure_shown(ui: &mut egui::Ui, text: &str, room: f32) {
    let shown = crate::width::elide_to(ui, text, figure_font(), room);
    let g = ui.painter().layout_no_wrap(shown, figure_font(), c(C::Ink2));
    let (r, _) = ui.allocate_exact_size(egui::vec2(room, LEG_BODY_H), egui::Sense::hover());
    ui.painter().galley(egui::pos2(r.left(), r.center().y - g.size().y / 2.0), g, c(C::Ink2));
}

pub fn link(ui: &mut egui::Ui, word: &str, live: bool) -> bool {
    link_in(ui, word, live, if live { c(C::AccentInk) } else { c(C::Ink3) })
}

pub fn quiet_link(ui: &mut egui::Ui, word: &str) -> bool {
    link_in(ui, word, true, c(C::Ink2))
}

fn link_in(ui: &mut egui::Ui, word: &str, live: bool, ink: egui::Color32) -> bool {
    let g = crate::paint::galley(ui, word, tokens::Type::Small, ink);
    let (r, resp) = ui.allocate_exact_size(egui::vec2(g.size().x + 2.0 * LINK_PAD_X, LEG_BODY_H), if live { egui::Sense::click() } else { egui::Sense::hover() });
    ui.painter().galley(egui::pos2(r.left() + LINK_PAD_X, r.center().y - g.size().y / 2.0), g, ink);
    live && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

pub fn coin_chip(ui: &mut egui::Ui, salt: &str, label: &str, live: bool, items: &[crate::menu::Item]) -> Option<usize> {
    let id = ui.id().with(("eravon-menu", salt));
    let font = egui::FontId::new(tokens::Type::Note.size(), crate::fonts::medium());
    let g = ui.painter().layout_no_wrap(label.to_string(), font, c(C::Ink));
    let w = COIN_CHIP_PAD_L + g.size().x + tokens::S1 + 2.0 + COIN_CHIP_GLYPH + COIN_CHIP_PAD_R;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, COIN_CHIP_H), if live { egui::Sense::click() } else { egui::Sense::hover() });
    let open = crate::menu::is_open(ui.ctx(), id);
    let p = ui.painter();
    let round = COIN_CHIP_H / 2.0;
    p.add(crate::material::drop(rect, egui::CornerRadius::same(round as u8), 1.0, 2.0, c(C::KeyDrop)));
    let face = if live && resp.hovered() { C::KeyFaceHover } else { C::KeyFace };
    let edge = if open { egui::Stroke::new(1.0_f32, c(C::Accent)) } else { egui::Stroke::new(0.5_f32, c(C::KeyEdge)) };
    p.rect(rect, round, c(face), edge, egui::StrokeKind::Outside);
    p.galley(egui::pos2(rect.left() + COIN_CHIP_PAD_L, rect.center().y - g.size().y / 2.0), g, c(C::Ink));
    crate::icons::glyph_at(p, crate::icons::Glyph::Down, egui::pos2(rect.right() - COIN_CHIP_PAD_R - COIN_CHIP_GLYPH / 2.0, rect.center().y), COIN_CHIP_GLYPH, c(C::Ink3));
    if live && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        crate::menu::toggle(ui.ctx(), id);
    }
    let picked = crate::menu::show_from(ui.ctx(), Some(ui.layer_id()), id, rect, ui.clip_rect(), false, menu_w(ui.ctx(), items), items);
    crate::menu::stay(ui, id, rect);
    picked
}

pub fn menu_w(ctx: &egui::Context, items: &[crate::menu::Item]) -> f32 {
    let w = |s: &str, f: egui::FontId| ctx.fonts_mut(|fo| fo.layout_no_wrap(s.to_string(), f, egui::Color32::BLACK).size().x);
    items
        .iter()
        .map(|it| match it {
            crate::menu::Item::Row(r) => {
                let check = if r.check.is_some() { 22.0 } else { 0.0 };
                let trail = if r.trail.is_empty() { 0.0 } else { w(r.trail, tokens::Type::Small.font()) + 12.0 };
                24.0 + check + w(r.label, tokens::Type::Key.font()) + trail + 4.0
            }
            _ => 0.0,
        })
        .fold(DD_MENU_MIN_W, f32::max)
}

pub fn chain_leg(ui: &mut egui::Ui, salt: &str, label: &str, name: &str, live: bool, items: &[crate::menu::Item]) -> Option<usize> {
    let id = ui.id().with(("eravon-menu", salt));
    let open = crate::menu::is_open(ui.ctx(), id);
    let mut prepared = egui::Frame::new()
        .corner_radius(egui::CornerRadius::same(LEG_RADIUS as u8))
        .inner_margin(egui::Margin { left: LEG_PAD_X as i8, right: LEG_PAD_X as i8, top: LEG_PAD_TOP as i8, bottom: LEG_PAD_BOTTOM as i8 })
        .begin(ui);
    {
        let ui = &mut prepared.content_ui;
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = LEG_GAP;
        crate::width::then_at(ui, LEG_HEAD_H, |_| {}, |ui, _| crate::paint::text(ui, label, tokens::Type::Small, c(C::Ink2)));
        crate::width::then_at(
            ui,
            LEG_BODY_H,
            |ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(SELECT_GLYPH, LEG_BODY_H), egui::Sense::hover());
                crate::icons::glyph_at(ui.painter(), crate::icons::Glyph::Down, r.center(), SELECT_GLYPH, c(C::Ink3));
            },
            |ui, room| {
                let font = egui::FontId::new(tokens::Type::Body.size(), crate::fonts::medium());
                let shown = crate::width::elide_to(ui, name, font.clone(), room);
                let g = ui.painter().layout_no_wrap(shown, font, c(C::Ink));
                let (r, _) = ui.allocate_exact_size(egui::vec2(room, LEG_BODY_H), egui::Sense::hover());
                ui.painter().galley(egui::pos2(r.left(), r.center().y - g.size().y / 2.0), g, c(C::Ink));
            },
        );
    }
    let rect = prepared.allocate_space(ui).rect;
    let resp = ui.interact(rect, id.with("leg"), if live { egui::Sense::click() } else { egui::Sense::hover() });
    let hot = live && resp.hovered();
    prepared.frame.fill = c(if hot { C::ToneHover } else { C::Tone });
    if open {
        prepared.frame.stroke = egui::Stroke::new(1.0_f32, c(C::Accent));
    }
    prepared.paint(ui);
    if live && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        crate::menu::toggle(ui.ctx(), id);
    }
    let picked = crate::menu::show_from(ui.ctx(), Some(ui.layer_id()), id, rect, ui.clip_rect(), false, DD_MENU_MIN_W, items);
    crate::menu::stay(ui, id, rect);
    picked
}

fn flip_glyph(p: &egui::Painter, at: egui::Pos2, side: f32, ink: egui::Color32) {
    let u = side / 16.0;
    let s = egui::Stroke::new(1.5_f32, ink);
    let (l, r) = (at.x - 3.0 * u, at.x + 3.0 * u);
    let (top, bot) = (at.y - 6.0 * u, at.y + 6.0 * u);
    p.line_segment([egui::pos2(l, bot), egui::pos2(l, top)], s);
    p.line_segment([egui::pos2(l - 2.5 * u, top + 2.5 * u), egui::pos2(l, top)], s);
    p.line_segment([egui::pos2(l + 2.5 * u, top + 2.5 * u), egui::pos2(l, top)], s);
    p.line_segment([egui::pos2(r, top), egui::pos2(r, bot)], s);
    p.line_segment([egui::pos2(r - 2.5 * u, bot - 2.5 * u), egui::pos2(r, bot)], s);
    p.line_segment([egui::pos2(r + 2.5 * u, bot - 2.5 * u), egui::pos2(r, bot)], s);
}

pub fn pair<A, B>(ui: &mut egui::Ui, salt: &str, flip_tip: &str, flip_live: bool, top: impl FnOnce(&mut egui::Ui) -> A, bottom: impl FnOnce(&mut egui::Ui) -> B) -> (A, B, bool) {
    ui.vertical(|ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        let a = top(ui);
        ui.add_space(LEG_GAP);
        let mid = ui.cursor().top() - LEG_GAP / 2.0;
        let b = bottom(ui);
        let at = egui::Rect::from_center_size(egui::pos2(ui.min_rect().center().x, mid), egui::vec2(FLIP_KEY, FLIP_KEY));
        let sense = if flip_live { egui::Sense::click() } else { egui::Sense::hover() };
        let resp = ui.interact(at, ui.id().with(("eravon-flip", salt)), sense);
        let p = ui.painter();
        let r = FLIP_KEY / 2.0;
        p.circle_filled(at.center(), r + FLIP_RING + 0.5, c(C::Line2));
        p.circle_filled(at.center(), r + FLIP_RING, c(C::Surface));
        p.add(crate::material::drop(at, egui::CornerRadius::same(r as u8), 2.0, 6.0, c(C::KeyDrop2)));
        p.add(crate::material::drop(at, egui::CornerRadius::same(r as u8), 1.0, 2.0, c(C::KeyDrop)));
        let hot = flip_live && resp.hovered();
        p.circle_filled(at.center(), r, c(if hot { C::KeyFaceHover } else { C::KeyFace }));
        let ink = if !flip_live { c(C::Ink3) } else if hot { c(C::Ink) } else { c(C::Ink2) };
        flip_glyph(p, at.center(), FLIP_GLYPH, ink);
        let flip = crate::layer::tip(resp, flip_tip).on_hover_cursor(egui::CursorIcon::PointingHand).clicked();
        (a, b, flip && flip_live)
    })
    .inner
}

pub fn select(ui: &mut egui::Ui, salt: &str, text: &str, live: bool, items: &[crate::menu::Item]) -> Option<usize> {
    let id = ui.id().with(("eravon-select", salt));
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, tokens::INPUT_H), if live { egui::Sense::click() } else { egui::Sense::hover() });
    let open = crate::menu::is_open(ui.ctx(), id);
    let edge = if open {
        crate::input::Edge::Focus
    } else if live && resp.hovered() {
        crate::input::Edge::Hover
    } else {
        crate::input::Edge::Rest
    };
    ui.painter().add(crate::input::frame_shape(ui.ctx(), rect, id, edge));
    let inner = rect.shrink2(egui::vec2(tokens::INPUT_PAD_X, 0.0));
    crate::icons::glyph_at(ui.painter(), crate::icons::Glyph::Down, egui::pos2(inner.right() - SELECT_GLYPH / 2.0, rect.center().y), SELECT_GLYPH, c(C::Ink3));
    let room = (inner.width() - SELECT_GLYPH - tokens::KEY_GAP).max(0.0);
    let ink = if live { c(C::Ink) } else { c(C::Ink3) };
    let shown = crate::width::elide_to(ui, text, tokens::Type::Body.font(), room);
    ui.painter().text(egui::pos2(inner.left(), rect.center().y), egui::Align2::LEFT_CENTER, shown, tokens::Type::Body.font(), ink);
    if live && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        crate::menu::toggle(ui.ctx(), id);
    }
    let picked = crate::menu::show_from(ui.ctx(), Some(ui.layer_id()), id, rect, ui.clip_rect(), false, w, items);
    crate::menu::stay(ui, id, rect);
    picked
}

pub const SLIDE_INPUT_H: f32 = 18.0;
pub const SLIDE_TRACK: f32 = 4.0;
pub const SLIDE_THUMB: f32 = 18.0;
pub const SLIDE_TICK_W: f32 = 2.0;
pub const SLIDE_TICK_H: f32 = 5.0;
pub const SLIDE_TICK_GAP: f32 = 1.0;
pub const SLIDE_ENDS_GAP: f32 = 1.0;
pub const SLIDE_VALUE_W: f32 = 44.0;
pub const SLIDE_VALUE_GAP: f32 = 16.0;

pub fn slider(ui: &mut egui::Ui, salt: &str, stops: usize, at: usize, word: impl Fn(usize) -> String) -> Option<usize> {
    let id = ui.id().with(("eravon-slider", salt));
    let last = stops.saturating_sub(1).max(1);
    let w = ui.available_width();
    let ends_h = tokens::Type::Tiny.line();
    let h = SLIDE_INPUT_H + SLIDE_TICK_GAP + SLIDE_TICK_H + SLIDE_ENDS_GAP + ends_h;
    let (all, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
    let col = egui::Rect::from_min_max(all.min, egui::pos2(all.right() - SLIDE_VALUE_W - SLIDE_VALUE_GAP, all.bottom()));
    let input = egui::Rect::from_min_size(col.min, egui::vec2(col.width(), SLIDE_INPUT_H));
    let track = egui::Rect::from_min_max(egui::pos2(input.left() + SLIDE_THUMB / 2.0, input.top()), egui::pos2(input.right() - SLIDE_THUMB / 2.0, input.bottom()));
    let resp = ui.interact(input, id, egui::Sense::click_and_drag());
    let held: Option<usize> = ui.ctx().data(|d| d.get_temp(id));
    let near = |x: f32| (((x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0) * last as f32).round() as usize;
    let mut now = held.unwrap_or(at).min(last);
    if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.is_pointer_button_down_on()) {
        now = near(p.x);
        ui.ctx().data_mut(|d| d.insert_temp(id, now));
    }
    let done = resp.drag_stopped() || resp.clicked();
    if done {
        ui.ctx().data_mut(|d| d.remove::<usize>(id));
    }
    let x_of = |i: usize| track.left() + track.width() * i as f32 / last as f32;
    let x = x_of(now);
    let y = input.center().y;
    let p = ui.painter();
    let bar = |a: f32, b: f32, col| p.rect_filled(egui::Rect::from_min_max(egui::pos2(a, y - SLIDE_TRACK / 2.0), egui::pos2(b, y + SLIDE_TRACK / 2.0)), SLIDE_TRACK / 2.0, col);
    bar(input.left(), input.right(), c(C::TonePress));
    bar(input.left(), x, c(C::Accent));
    let thumb = egui::Rect::from_center_size(egui::pos2(x, y), egui::vec2(SLIDE_THUMB, SLIDE_THUMB));
    let round = egui::CornerRadius::same((SLIDE_THUMB / 2.0) as u8);
    p.add(crate::material::drop(thumb, round, 1.0, 2.0, c(C::KeyDrop)));
    p.rect(thumb, round, c(C::Knob), egui::Stroke::new(0.5_f32, c(C::KeyEdge)), egui::StrokeKind::Outside);
    let tick_top = input.bottom() + SLIDE_TICK_GAP;
    for i in 0..=last {
        let r = egui::Rect::from_center_size(egui::pos2(x_of(i), tick_top + SLIDE_TICK_H / 2.0), egui::vec2(SLIDE_TICK_W, SLIDE_TICK_H));
        p.rect_filled(r, SLIDE_TICK_W / 2.0, if i <= now { c(C::Accent) } else { c(C::Line) });
    }
    let ends_y = tick_top + SLIDE_TICK_H + SLIDE_ENDS_GAP + ends_h / 2.0;
    p.text(egui::pos2(col.left(), ends_y), egui::Align2::LEFT_CENTER, word(0), tokens::Type::Tiny.font(), c(C::Ink3));
    p.text(egui::pos2(col.right(), ends_y), egui::Align2::RIGHT_CENTER, word(last), tokens::Type::Tiny.font(), c(C::Ink3));
    let value = egui::FontId::new(tokens::Type::Mono.size(), egui::FontFamily::Monospace);
    p.text(egui::pos2(all.right(), y), egui::Align2::RIGHT_CENTER, word(now), value, c(C::Ink));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    (done && now != at).then_some(now)
}

pub const FOOT_LINE_MAX_W: f32 = 250.0;

pub fn foot_line(ui: &mut egui::Ui, s: &str, bad: bool) {
    if s.is_empty() {
        return;
    }
    let ink = if bad { c(C::BadInk) } else { c(C::Ink2) };
    let room = ui.available_width().min(FOOT_LINE_MAX_W);
    let g = crate::paint::wrapped(ui, s, tokens::Type::Small.font(), ink, tokens::Type::Small.line(), room);
    let h = g.size().y.max(tokens::Type::Small.line());
    let (r, _) = ui.allocate_exact_size(egui::vec2(g.size().x, h), egui::Sense::hover());
    ui.painter().galley(egui::pos2(r.left(), r.center().y - g.size().y / 2.0), g, ink);
}

#[cfg(test)]
mod figure_tests {
    fn frame(ctx: &egui::Context, model: &str, typed: &str, shifted: bool) -> (String, bool) {
        let mut text = model.to_string();
        let mut focus = false;
        let events = if typed.is_empty() { Vec::new() } else { vec![egui::Event::Text(typed.to_string())] };
        let input = egui::RawInput { events, screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0))), ..Default::default() };
        let _ = ctx.run_ui(input, |ui| {
            if shifted {
                ui.label("a row that appeared after the quote landed");
                ui.push_id("moved", |ui| {
                    let r = super::figure_edit(ui, "t-pay", &mut text, "0", 200.0, true);
                    focus = r.has_focus();
                });
            } else {
                let r = super::figure_edit(ui, "t-pay", &mut text, "0", 200.0, true);
                focus = r.has_focus();
            }
        });
        (text, focus)
    }

    #[test]
    fn a_model_writeback_while_typing_keeps_the_typed_figure_and_the_focus() {
        let ctx = egui::Context::default();
        let _ = crate::fonts::install(&ctx, &crate::fonts::Found::none());
        let _ = frame(&ctx, "", "", false);
        ctx.memory_mut(|m| m.request_focus(egui::Id::new(("figure-edit", "t-pay"))));
        let (one, _) = frame(&ctx, "", "1", false);
        assert_eq!(one, "1");
        let (twelve, _) = frame(&ctx, "1", "2", true);
        assert_eq!(twelve, "12", "victim: a person typing 120 whose field lost the 2 when the quote re-laid the sheet");
        let (stale, focus) = frame(&ctx, "1", "0", true);
        assert_eq!(stale, "120", "a stale model value written back mid-typing does not overwrite the field");
        assert!(focus, "the field keeps the keyboard focus across the writeback");
    }
}

pub const CJK_FILE: &str = "NotoSansSC-Regular.otf";
