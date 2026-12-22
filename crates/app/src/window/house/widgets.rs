use super::*;
pub(in crate::window) use crate::house::shown::figure::{date_of, short, span_text};
pub(in crate::window) use crate::house::shown::said::{raw_of, said_first, said_line, split_raw};

pub(in crate::window) fn controls_line<R>(ui: &mut egui::Ui, f: &mut card::Form, title: &str, controls: impl FnOnce(&mut egui::Ui) -> R) -> R {
    f.trail_height(eravon_ui::tokens::KEY_H);
    f.with(ui, title, "", controls)
}

pub(in crate::window) fn card_keys<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    paint::rule(ui, eravon_ui::metrics::S3);
    keys_row(ui, add)
}

fn said_more(ui: &mut egui::Ui, id: &str, name: &str, detail: &str, first: &str) {
    if detail.is_empty() || first == detail {
        return;
    }
    fold::fold(ui, id, &crate::house::i18n::t(crate::house::i18n::Key::ToastDetail), |ui| {
        paint::text(ui, &raw_of(name, detail), Type::MonoSmall, c(C::Ink3));
    });
}

pub(in crate::window) fn said_hint(ui: &mut egui::Ui, id: &str, lang: crate::lang::Lang, name: &str, detail: &str, bad: bool) {
    let first = said_first(lang, name, detail);
    states::hint_ex(ui, &first, bad);
    said_more(ui, id, name, detail, &first);
}

pub(in crate::window) fn fee_way(ui: &mut egui::Ui, sh: &crate::shell::Shell, detail: &str) -> Option<crate::house::flows::KeyView> {
    let chain = eravon_cli::send::fee_gap(detail).and_then(|g| g.chain)?;
    let v = crate::house::flows::eth_way_view(sh, crate::lang::lang(), chain)?;
    if let Some(say) = &v.say {
        states::hint(ui, say);
    }
    card_keys(ui, |ui| key::key(ui, &v.key.word, Role::Secondary, true).clicked()).then_some(v.key)
}

pub(in crate::window) fn said_banner(ui: &mut egui::Ui, id: &str, lang: crate::lang::Lang, name: &str, detail: &str) {
    let first = said_first(lang, name, detail);
    states::banner(ui, states::Banner::Bad, &first, |_| ());
    said_more(ui, id, name, detail, &first);
}

pub(in crate::window) fn said_note(ui: &mut egui::Ui, id: &str, lang: crate::lang::Lang, name: &str, detail: &str) {
    let first = said_first(lang, name, detail);
    states::note_box(ui, &first);
    said_more(ui, id, name, detail, &first);
}

pub(in crate::window) fn tone(s: crate::house::shown::Shade) -> eravon_ui::palette::Tone {
    use crate::house::shown::Shade;
    match s {
        Shade::Ok => eravon_ui::palette::Tone::Ok,
        Shade::Warn => eravon_ui::palette::Tone::Warn,
        Shade::Bad => eravon_ui::palette::Tone::Bad,
        Shade::Grey => eravon_ui::palette::Tone::Grey,
        Shade::Blue => eravon_ui::palette::Tone::Blue,
    }
}

pub(in crate::window) fn tone_mark(t: eravon_ui::palette::Tone) -> mark::Mark {
    match t {
        eravon_ui::palette::Tone::Ok => mark::Mark::Ok,
        eravon_ui::palette::Tone::Warn => mark::Mark::Warn,
        eravon_ui::palette::Tone::Bad => mark::Mark::Bad,
        eravon_ui::palette::Tone::Grey => mark::Mark::Todo,
        eravon_ui::palette::Tone::Blue => mark::Mark::Work,
    }
}

pub(in crate::window) fn picked_beside(ui: &mut egui::Ui, path: &str) {
    let Some(name) = chosen_name(path) else { return };
    let font = eravon_ui::tokens::Type::MonoSmall.font();
    let shown = eravon_ui::width::elide_mid(ui, &name, font.clone(), ui.available_width().max(0.0));
    let r = ui.label(egui::RichText::new(&shown).font(font).color(c(C::Ink2)));
    let _ = eravon_ui::layer::tip(r, path);
}

pub(in crate::window) fn listed_gen(rows_gen: u64, search: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (rows_gen, search).hash(&mut h);
    h.finish()
}

pub(in crate::window) fn chosen_row(ui: &mut egui::Ui, path: &str, lang: crate::lang::Lang) {
    let label = crate::house::i18n::get(lang, crate::house::i18n::Key::OrdersFileSheet).0;
    let none = crate::house::i18n::get(lang, crate::house::i18n::Key::PickNone).0;
    eravon_ui::card::form(ui, |ui, f| {
        match chosen_name(path) {
            Some(n) => f.info(ui, &label, eravon_ui::card::Show::Text(&n)),
            None => f.info(ui, &label, eravon_ui::card::Show::Empty(&none)),
        };
    });
}

pub(in crate::window) fn chosen_row_optional(ui: &mut egui::Ui, path: &str, lang: crate::lang::Lang) {
    let label = crate::house::i18n::get(lang, crate::house::i18n::Key::OrdersFileSheet).0;
    let optional = crate::house::i18n::get(lang, crate::house::i18n::Key::DeliverOptional).0;
    let shown = chosen_name(path).unwrap_or_else(|| crate::house::i18n::get(lang, crate::house::i18n::Key::PickNone).0);
    eravon_ui::card::form(ui, |ui, f| {
        f.field(ui, &label, Some(&optional), None, |ui, _| eravon_ui::states::hint(ui, &shown));
    });
}

pub(in crate::window) fn chosen_name(p: &str) -> Option<String> {
    let n = eravon_ui::width::file_name(p);
    (!n.is_empty()).then_some(n)
}

pub(in crate::window) fn pick_zone(ui: &mut egui::Ui, id: &str, title: &str, sub: &str, chosen: Option<(&str, u64)>, lang: crate::lang::Lang) -> eravon_ui::drop::Drop {
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    let chosen = chosen.and_then(|(path, len)| chosen_name(path).map(|n| (n, crate::house::shown::figure::size_say(len))));
    let change = t(crate::house::i18n::Key::DropClickSwap);
    eravon_ui::drop::zone(ui, id, Some(Glyph::Inbox), &[title, sub], chosen.as_ref().map(|(n, s)| (n.as_str(), s.as_str(), change.as_str())), eravon_ui::house::DROP_H, eravon_ui::drop::Shape::Column, true)
}

#[cfg(test)]
mod qr_one_door {
    #[test]
    fn a_code_is_encoded_and_painted_only_on_the_plate() {
        let pats = [concat!("qr::", "encode("), concat!("paint::", "qr(")];
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut dirs = vec![root.clone()];
        let mut hits: Vec<(std::path::PathBuf, usize)> = Vec::new();
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).expect("读得到源").flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    let text = std::fs::read_to_string(&p).unwrap_or_default();
                    for pat in pats {
                        hits.extend(text.match_indices(pat).map(|(i, _)| (p.strip_prefix(&root).unwrap_or(&p).to_path_buf(), i)));
                    }
                }
            }
        }
        let here = include_str!("widgets.rs");
        let start = here.find(concat!("pub(in crate::window) fn ", "qr_plate_side(")).expect("qr_plate_side 在");
        let end = start + here[start..].find("\n}\n").expect("qr_plate_side 的尾");
        let figure = std::path::Path::new("shown").join("figure.rs");
        let ok = |(f, i): &(std::path::PathBuf, usize)| (f.ends_with("widgets.rs") && (start..end).contains(i)) || f.ends_with(&figure);
        let outside: Vec<String> = hits.iter().filter(|h| !ok(h)).map(|(f, i)| format!("{}@{i}", f.display())).collect();
        assert!(outside.is_empty(), "codes made outside the plate: {outside:?}");
        assert_eq!(hits.len(), 2, "one door encodes for the window and the phone, the plate paints once");
    }
}

#[cfg(test)]
mod shade_tone {
    #[test]
    fn each_house_shade_has_its_own_window_tone() {
        use crate::house::shown::Shade;
        let all = [Shade::Ok, Shade::Warn, Shade::Bad, Shade::Grey, Shade::Blue];
        let tones: Vec<_> = all.iter().map(|s| super::tone(*s)).collect();
        for (i, a) in tones.iter().enumerate() {
            assert!(tones.iter().skip(i + 1).all(|b| b != a), "{:?}", all[i]);
        }
        assert_eq!(super::tone(Shade::Grey), eravon_ui::palette::Tone::Grey);
    }
}

#[cfg(test)]
mod pair_and_name {
    use super::chosen_name;

    #[test]
    fn only_the_last_segment_of_a_path_is_shown() {
        assert_eq!(chosen_name("/tmp/x/Downloads/key.json").as_deref(), Some("key.json"));
        assert_eq!(chosen_name("/tmp/x/homeS/").as_deref(), Some("homeS"));
        assert_eq!(chosen_name(""), None);
    }
}

pub(in crate::window) fn qr_plate(ui: &mut egui::Ui, text: &str) {
    qr_plate_side(ui, text, eravon_ui::house::QR_SIDE);
}

pub(in crate::window) fn qr_plate_side(ui: &mut egui::Ui, text: &str, side: f32) {
    let id = egui::Id::new(("eravon-qr", text));
    let code = ui.ctx().data_mut(|d| d.get_temp::<Option<std::sync::Arc<eravon_qr::Code>>>(id)).flatten().or_else(|| {
        let c = crate::house::shown::figure::qr(text).map(std::sync::Arc::new);
        ui.ctx().data_mut(|d| d.insert_temp(id, c.clone()));
        c
    });
    match code {
        Some(code) => {
            paint::qr(ui, &code.modules, side);
        }
        None => states::hint_ex(ui, &crate::house::i18n::t(crate::house::i18n::Key::QrNotMade), true),
    }
}

pub(in crate::window) fn qr_plate_w() -> f32 {
    eravon_ui::house::QR_PLATE_W
}

pub(in crate::window) fn desc_block(ui: &mut egui::Ui, text: &str) {
    if text.trim().is_empty() {
        return;
    }
    paint::rule(ui, eravon_ui::metrics::S3);
    md_view(ui, text);
    paint::rule(ui, eravon_ui::metrics::S3);
}

pub(in crate::window) fn titled_text(ui: &mut egui::Ui, head: &str, text: &str) {
    ui.add_space(eravon_ui::metrics::S2);
    eravon_ui::card::flat_title(ui, head);
    ui.add_space(eravon_ui::metrics::S2);
    md_view(ui, text);
    ui.add_space(eravon_ui::metrics::S2);
}

pub(in crate::window) fn md_view(ui: &mut egui::Ui, text: &str) {
    use crate::md::Block;
    ui.spacing_mut().item_spacing.y = eravon_ui::metrics::S2;
    for b in crate::md::blocks(text) {
        match b {
            Block::Heading(level, s) => {
                paint::text(ui, &s, if level <= 2 { eravon_ui::tokens::Type::Card } else { eravon_ui::tokens::Type::Strong }, c(C::Ink));
            }
            Block::Item(s) => {
                paint::text(ui, &format!("\u{2022} {s}"), eravon_ui::tokens::Type::Body, c(C::Ink));
            }
            Block::Quote(s) => {
                paint::text(ui, &format!("\u{2502} {s}"), eravon_ui::tokens::Type::Body, c(C::Ink2));
            }
            Block::Row(cells) => {
                paint::text(ui, &cells.join("  \u{2502}  "), eravon_ui::tokens::Type::Body, c(C::Ink));
            }
            Block::Para(s) => {
                paint::text(ui, &s, eravon_ui::tokens::Type::Body, c(C::Ink));
            }
            Block::Blank => ui.add_space(eravon_ui::metrics::S2),
        }
    }
}

pub(in crate::window) fn value_row(ui: &mut egui::Ui, label: &str, value: &str, mono: bool, key_at_end: Option<(&str, bool)>) -> bool {
    let mut hit = false;
    let w = ui.available_width();
    ui.allocate_ui_with_layout(egui::vec2(w, tk::KEY_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = tk::S3;
        if !label.is_empty() {
            let (r, _) = ui.allocate_exact_size(egui::vec2(tk::LABEL_W - tk::S3 + tk::S2, tk::KEY_H), egui::Sense::hover());
            paint::at(ui.painter(), ui, egui::pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, label, Type::Note, c(C::Ink2), r.width());
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some((words, live)) = key_at_end {
                hit = key::key(ui, words, Role::Secondary, live).clicked();
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let room = ui.available_width();
                let r = paint::line(ui, value, if mono { Type::Mono } else { Type::Body }, c(C::Ink), room);
                let _ = eravon_ui::layer::tip(r, value);
            });
        });
    });
    hit
}

pub(in crate::window) fn name_line(ui: &egui::Ui) -> egui::Rect {
    egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), Type::Note.line()))
}

pub(in crate::window) fn field_why(ui: &mut egui::Ui, line: egui::Rect, name: &str, why: &str, cell: egui::Response) {
    let named = ui.painter().layout_no_wrap(name.to_string(), egui::FontId::new(Type::Note.font().size, eravon_ui::fonts::medium()), c(C::Ink)).size().x;
    let room = line.width() - named - tk::S3;
    let drawn = paint::at(ui.painter(), ui, line.right_center(), egui::Align2::RIGHT_CENTER, why, Type::Small, c(C::BadInk), room);
    let over = ui.interact(drawn, ui.id().with(("field-why", name)), egui::Sense::hover());
    let _ = eravon_ui::layer::tip(over, why);
    let _ = eravon_ui::layer::tip(cell, why);
}

pub(in crate::window) fn input_row<R>(ui: &mut egui::Ui, end: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let w = ui.available_width();
    let layout = if end { egui::Layout::right_to_left(egui::Align::Center) } else { egui::Layout::left_to_right(egui::Align::Center) };
    ui.allocate_ui_with_layout(egui::vec2(w, tk::INPUT_H), layout, |ui| {
        ui.spacing_mut().item_spacing.x = tk::S2;
        add(ui)
    })
    .inner
}

pub(in crate::window) fn detail_rows_of<'a>(ui: &egui::Ui, rows: &[(&'a str, kv::Val)]) -> (Vec<(&'a str, card::Detail)>, f32) {
    let font = eravon_ui::tokens::Type::Note.font();
    let widest = rows
        .iter()
        .flat_map(|(k, _)| [Some(*k), crate::lang::twin(k)])
        .flatten()
        .map(|k| ui.painter().layout_no_wrap(k.to_string(), font.clone(), c(C::Ink)).size().x)
        .fold(0.0, f32::max);
    let detail = rows
        .iter()
        .map(|(k, v)| {
            let d = match v {
                kv::Val::Mono(s) => card::Detail::Mono(s.clone()),
                kv::Val::Figure(s) => card::Detail::Figure(s.clone()),
                kv::Val::Amount(a) => card::Detail::Figure(a.whole.clone()),
                kv::Val::Quiet(s) => card::Detail::Quiet(s.clone()),
                kv::Val::Text(s) | kv::Val::Mark(_, s) => card::Detail::Text(s.clone()),
                kv::Val::Loading(_) => card::Detail::Quiet(String::new()),
            };
            (*k, d)
        })
        .collect();
    (detail, widest)
}

pub(in crate::window) fn info_rows(ui: &mut egui::Ui, f: &mut card::Form, rows: &[(&str, kv::Val)]) -> Option<String> {
    let mut copied = None;
    for (k, v) in rows {
        let c = match v {
            kv::Val::Text(s) => f.info(ui, k, card::Show::Text(s)),
            kv::Val::Mono(s) => f.info(ui, k, card::Show::Copy(s)),
            kv::Val::Figure(s) => f.info(ui, k, card::Show::Mono(s)),
            kv::Val::Amount(a) => {
                info_amount(ui, f, k, a);
                None
            }
            kv::Val::Mark(m, s) => f.info(ui, k, card::Show::Mark(*m, s)),
            kv::Val::Quiet(s) => f.info(ui, k, card::Show::Empty(s)),
            kv::Val::Loading(_) => f.info(ui, k, card::Show::Empty("…")),
        };
        copied = c.or(copied);
    }
    copied
}

pub(in crate::window) fn info_amount(ui: &mut egui::Ui, f: &mut card::Form, title: &str, a: &eravon_ui::layer::Amount) {
    let _ = f.line(ui, None, title, "", false, false, c(C::Ink), |ui| {
        let r = ui.label(egui::RichText::new(&a.shown).font(Type::Note.font()).color(c(C::Ink2)));
        let _ = eravon_ui::layer::amount_tip(r, a);
    });
}

pub(in crate::window) fn rows_section(ui: &mut egui::Ui, title: &str, rows: &[(&str, kv::Val)]) {
    card::section(ui, title, "", |ui| {
        let copied = card::form(ui, |ui, f| info_rows(ui, f, rows));
        tell_copied(ui.ctx(), copied);
    });
}
