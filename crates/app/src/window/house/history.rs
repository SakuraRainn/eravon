use super::*;

pub(super) fn page(ui: &mut egui::Ui, lang: crate::house::i18n::Lang, id: &str, who: &str, h: &crate::house::history::Hist, reading: bool, candidate: bool) {
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    Win::hero(ui, &crate::house::shown::pay::history_title(lang, who), &crate::house::shown::pay::history_note(lang, candidate), &[]);
    match crate::house::shown::pay::history_rows(lang, h) {
        Some(Ok(rows)) => {
            card::form(ui, |ui, f| {
                for (k, v, short) in &rows {
                    if *short {
                        f.info(ui, k, card::Show::Short(v));
                    } else {
                        f.info(ui, k, card::Show::Text(v));
                    }
                }
            });
        }
        Some(Err(e)) => states::err_box(ui, id, &crate::house::refusal::line(lang, &e.name, &e.detail), "", &t(crate::house::i18n::Key::U3RawError), &raw_of(&e.name, &e.detail)),
        None if reading => states::skeleton_lines(ui, &eravon_ui::house::SKELETON_TWO),
        None => {}
    }
}
