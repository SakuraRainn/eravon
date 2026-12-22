use super::*;

#[derive(Default)]
pub(in crate::window) struct Keys {
    pub(super) cancel: String,
    pub(super) finish: String,
    pub(super) go: Vec<(String, Role, bool)>,
    pub(super) pick: Option<(String, crate::platform::Pick)>,
    pub(super) picked: String,
    pub(super) left: Vec<(String, Role, bool)>,
    pub(super) note: (String, bool),
}

#[derive(Default)]
struct Pressed {
    hit: Option<usize>,
    back: bool,
    picked: Option<String>,
}

fn go_key(ui: &mut egui::Ui, label: &str, tone: Role, on: bool, first: bool, acting: bool) -> egui::Response {
    let busy = first && acting && matches!(tone, Role::Primary | Role::Commit | Role::Danger);
    key::show(ui, key::Key::new(label, tone).enabled(on).phase(if busy { key::Phase::Busy { frac: None } } else { key::Phase::Idle }))
}

fn foot(ui: &mut egui::Ui, k: &Keys, acting: bool) -> Pressed {
    let mut p = Pressed::default();
    for (i, (label, tone, on)) in k.go.iter().enumerate() {
        if go_key(ui, label, *tone, *on, i == 0, acting).clicked() {
            p.hit = Some(i);
        }
    }
    if !k.finish.is_empty() {
        p.back = foot_key(ui, &k.finish);
    }
    if !k.cancel.is_empty() {
        p.back |= foot_leave(ui, &k.cancel, true);
    }
    let leaving = k.cancel.is_empty() && k.finish.is_empty();
    for (i, (label, tone, on)) in k.left.iter().enumerate() {
        if if leaving { foot_leave(ui, label, *on) } else { key::key(ui, label, *tone, *on).clicked() } {
            p.hit = Some(k.go.len() + i);
        }
    }
    if let Some((salt, kind)) = &k.pick {
        p.picked = foot_pick(ui, salt, *kind);
        picked_beside(ui, &k.picked);
    }
    if !k.note.0.is_empty() {
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| eravon_ui::house::foot_line(ui, &k.note.0, k.note.1));
    }
    p
}

impl Win {
    pub(super) fn sheet_keys(keys: &mut Keys, cancel: &str, go: Option<(&str, Role, bool)>) {
        Self::sheet_keys_n(keys, cancel, go.as_slice());
    }

    pub(super) fn sheet_keys_n(keys: &mut Keys, cancel: &str, go: &[(&str, Role, bool)]) {
        *keys = Keys { cancel: cancel.to_string(), go: go.iter().map(|(l, t, on)| (l.to_string(), *t, *on)).collect(), ..Keys::default() };
    }

    pub(super) fn sheet_keys_done(keys: &mut Keys, finish: &str, go: Option<(&str, Role, bool)>) {
        Self::sheet_keys_n(keys, "", go.as_slice());
        keys.finish = finish.to_string();
    }

    pub(super) fn sheet_keys_sides(keys: &mut Keys, cancel: &str, go: &[(&str, Role, bool)], left: &[(&str, Role, bool)]) {
        Self::sheet_keys_n(keys, cancel, go);
        keys.left = left.iter().map(|(l, t, on)| (l.to_string(), *t, *on)).collect();
    }

    pub(super) fn sheet_keys_left(keys: &mut Keys, cancel: &str, go: Option<(&str, Role, bool)>, pick: Option<(&str, crate::platform::Pick)>) {
        Self::sheet_keys_n(keys, cancel, go.as_slice());
        keys.pick = pick.map(|(s, k)| (s.to_string(), k));
    }

    pub(super) fn sheet_pick_as<B>(ctx: &egui::Context, spec: sheet::Spec<'_>, body: impl FnOnce(&mut egui::Ui, &mut Keys) -> B) -> (B, Option<usize>, bool) {
        let (body, p, esc) = Self::sheet_footed(ctx, spec, None, body);
        if let Some((salt, path)) = p.picked {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new(("eravon-sheet-picked", salt.as_str())), path));
        }
        (body, p.hit, p.back || esc)
    }

    pub(super) fn sheet_take<B>(&mut self, ctx: &egui::Context, id: &str, width: f32, kind: crate::platform::Pick, body: impl FnOnce(&mut egui::Ui, &mut Keys) -> B) -> (B, bool, bool, Option<String>) {
        let (body, p, esc) = Self::sheet_footed(ctx, sheet::Spec::new(id, width), Some(kind), body);
        let taken = self.sheet_dropped(ctx).or(p.picked.map(|(_, path)| path));
        (body, p.hit.is_some(), p.back || esc, taken)
    }

    fn sheet_footed<B>(ctx: &egui::Context, spec: sheet::Spec<'_>, take: Option<crate::platform::Pick>, body: impl FnOnce(&mut egui::Ui, &mut Keys) -> B) -> (B, Footed, bool) {
        let mut keys = Keys::default();
        let acting = sheet_acting(ctx);
        let id = spec.id.to_string();
        let out = sheet::show(ctx, spec, &mut keys, body, |ui, k| {
            if let Some(kind) = take {
                k.pick = Some((id, kind));
            }
            let p = foot(ui, k, acting);
            Footed { hit: p.hit, back: p.back, picked: p.picked.and_then(|path| k.pick.as_ref().map(|(salt, _)| (salt.clone(), path))) }
        });
        (out.body, out.foot, out.esc)
    }
}

struct Footed {
    hit: Option<usize>,
    back: bool,
    picked: Option<(String, String)>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Lang;
    type K = crate::house::i18n::Key;

    fn w(lang: Lang, k: K) -> String {
        crate::house::i18n::get(lang, k).0
    }

    struct Laid {
        row: egui::Rect,
        keys: Vec<(String, egui::Rect)>,
    }

    fn words(s: &egui::Shape, out: &mut Vec<(String, egui::Pos2)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|x| words(x, out)),
            egui::Shape::Text(t) => out.push((t.galley.job.text.clone(), t.visual_bounding_rect().center())),
            _ => {}
        }
    }

    fn laid(id: &str, mut draw: impl FnMut(&egui::Context)) -> Laid {
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(crate::window::W, crate::window::H));
        let mut said = Vec::new();
        for i in 0..12 {
            eravon_ui::probe::begin(&ctx);
            let out = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(f64::from(i) * 0.5), ..Default::default() }, |ui| draw(ui.ctx()));
            said.clear();
            out.shapes.iter().for_each(|c| words(&c.shape, &mut said));
        }
        let card = eravon_ui::probe::sheets(&ctx).into_iter().rfind(|s| s.id == id).expect("the sheet").card;
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new(("eravon-sheet", id)).with("card"));
        let row = egui::Rect::from_min_max(egui::pos2(card.left() + tk::SHEET_SIDE, card.bottom() - tk::S5 - tk::KEY_H), egui::pos2(card.right() - tk::SHEET_SIDE, card.bottom()));
        let rects: Vec<egui::Rect> = ctx.viewport(|v| v.prev_pass.widgets.get_layer(layer).filter(|w| w.sense.senses_click() && w.rect.top() >= row.top() - 1.0 && (w.rect.height() - tk::KEY_H).abs() < 1.0).map(|w| w.rect).collect());
        let mut keys: Vec<(String, egui::Rect)> = rects.into_iter().filter_map(|r| said.iter().find(|(_, at)| r.contains(*at)).map(|(t, _)| (t.clone(), r))).collect();
        keys.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
        Laid { row, keys }
    }

    fn stands_alone(lang: Lang, name: &str, l: &Laid, n: usize) {
        let cancel = w(lang, K::CfBack);
        assert_eq!(l.keys.len(), n, "{name} {lang:?}: every key is drawn: {:?}", l.keys);
        assert_eq!(l.keys[0].0, cancel, "victim: one who reaches for the confirming key and presses cancel, or the other way round: {name} {lang:?} {:?}", l.keys);
        assert!((l.keys[0].1.left() - l.row.left()).abs() < 1.0, "{name} {lang:?}: cancel begins at the left edge: {:?} {:?}", l.row, l.keys);
        if n > 1 {
            assert!((l.keys[n - 1].1.right() - l.row.right()).abs() < 1.0, "{name} {lang:?}: the others end at the right edge: {:?} {:?}", l.row, l.keys);
            assert!(l.keys[1].1.left() - l.keys[0].1.right() >= sheet::LEAVE_APART - 1.0, "{name} {lang:?}: room stays between the two sides: {:?}", l.keys);
            assert!(l.keys[1..].windows(2).all(|p| p[1].1.left() - p[0].1.right() < tk::S2 + 1.0), "{name} {lang:?}: the others stand together: {:?}", l.keys);
        }
    }

    #[test]
    fn cancel_stands_alone_at_the_lower_left_of_every_sheet() {
        use crate::platform::Pick;
        type Fill = fn(&mut Keys, Lang);
        let shapes: [(&str, usize, Fill); 11] = [
            ("cancel alone", 1, |k, l| Win::sheet_keys(k, &w(l, K::CfBack), None)),
            ("one key", 2, |k, l| Win::sheet_keys(k, &w(l, K::CfBack), Some((&w(l, K::AskGo), Role::Commit, true)))),
            ("one key and a note", 2, |k, l| {
                Win::sheet_keys(k, &w(l, K::CfBack), Some((&w(l, K::AskGo), Role::Commit, true)));
                k.note = (w(l, K::GlFoot), true);
            }),
            ("two keys", 3, |k, l| Win::sheet_keys_n(k, &w(l, K::CfBack), &[(&w(l, K::WlByTable), Role::Commit, true), (&w(l, K::WlAddBack), Role::Secondary, true)])),
            ("two keys and a pick", 4, |k, l| {
                Win::sheet_keys_n(k, &w(l, K::CfBack), &[(&w(l, K::BoCompanyWallet), Role::Commit, true), (&w(l, K::BoCompanyPersonal), Role::Secondary, true)]);
                k.pick = Some(("t".into(), Pick::FileOrFolder));
            }),
            ("a pick", 3, |k, l| Win::sheet_keys_left(k, &w(l, K::CfBack), Some((&w(l, K::ReadNetSave), Role::Primary, true)), Some(("t", Pick::Folder)))),
            ("a pick and the name picked", 3, |k, l| {
                Win::sheet_keys_left(k, &w(l, K::CfBack), Some((&w(l, K::CpWrite), Role::Commit, true)), Some(("t", Pick::Folder)));
                k.picked = format!("/a/{}", "long".repeat(60));
            }),
            ("keys beside", 4, |k, l| Win::sheet_keys_sides(k, &w(l, K::CfBack), &[(&w(l, K::GoodsPublish), Role::Primary, true)], &[(&w(l, K::IdDoCopy), Role::Secondary, true), (&w(l, K::SetReadGas), Role::Secondary, true)])),
            ("cancel given as the left key", 4, |k, l| Win::sheet_keys_sides(k, "", &[(&w(l, K::ReadNetSave), Role::Primary, true), (&w(l, K::WlAddBack), Role::Secondary, true), (&w(l, K::KitRemove), Role::Danger, true)], &[(&w(l, K::CfBack), Role::Secondary, true)])),
            ("keys wider than the sheet", 4, |k, l| {
                let long = "wide key ".repeat(3);
                Win::sheet_keys_n(k, &w(l, K::CfBack), &[(&format!("{long}1"), Role::Commit, true), (&format!("{long}2"), Role::Secondary, true), (&format!("{long}3"), Role::Secondary, true)]);
            }),
            ("a left key wider than the sheet", 4, |k, l| {
                let long = "wide key ".repeat(3);
                Win::sheet_keys_sides(k, "", &[(&format!("{long}1"), Role::Commit, true), (&format!("{long}2"), Role::Secondary, true), (&format!("{long}3"), Role::Secondary, true)], &[(&w(l, K::CfBack), Role::Secondary, true)]);
            }),
        ];
        for lang in [Lang::Zh, Lang::En] {
            for (name, n, fill) in shapes {
                let l = laid("foot-test", |ctx| {
                    let _ = Win::sheet_pick(ctx, "foot-test", eravon_ui::metrics::MODAL_W, |ui, keys| {
                        Win::sheet_head(ui, "a sheet", "");
                        fill(keys, lang);
                    });
                });
                stands_alone(lang, name, &l, n);
            }
        }
    }

    #[test]
    fn a_sheet_drawing_its_own_keys_has_cancel_at_the_lower_left_too() {
        let lang = crate::lang::lang();
        let l = laid("foot-own", |ctx| {
            let _ = sheet::show(ctx, sheet::Spec::new("foot-own", eravon_ui::metrics::MODAL_W), &mut (), |ui, _| sheet::title(ui, "a sheet", ""), |ui, _| {
                let _ = key::key(ui, &w(lang, K::IdExportGroup), Role::Primary, true);
                let _ = foot_cancel(ui, true);
                let _ = foot_pick(ui, "t", crate::platform::Pick::Folder);
            });
        });
        stands_alone(lang, "own keys", &l, 3);
    }

    #[test]
    fn the_key_that_ends_a_finished_sheet_stays_at_the_right() {
        let l = laid("foot-done", |ctx| {
            let _ = Win::sheet_pick(ctx, "foot-done", eravon_ui::metrics::MODAL_W, |ui, keys| {
                Win::sheet_head(ui, "a sheet", "");
                Win::sheet_keys_done(keys, "finish", Some(("go", Role::Primary, true)));
            });
        });
        let words: Vec<&str> = l.keys.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(words, ["finish", "go"]);
        assert!(l.keys[1].1.left() - l.keys[0].1.right() < tk::S2 + 1.0 && (l.keys[1].1.right() - l.row.right()).abs() < 1.0, "{:?}", l.keys);
    }

    const LEAVES: [&str; 10] = ["Key::CfBack", "K::CfBack", "::ToastClose", "::WizPrev", "::OldDataBack", "::IdDoClose", "::RelistLater", "::GoodsStay", "::WizLater", "::WizExitGo"];

    const NOT_A_SHEET: [(&str, &str); 5] = [("about.rs", "Act::Close =>"), ("house/addrbook.rs", "let cancel = "), ("house/addrbook.rs", "let (cancel, save) = "), ("house/chat.rs", "chatcard::Foot::Bar"), ("house/pages.rs", "!leaving).clicked()")];

    fn cancel_slot(line: &str) -> bool {
        let named: Vec<usize> = LEAVES.iter().chain(&["::DoorAskDecline"]).flat_map(|w| line.match_indices(w).map(|(i, _)| i)).collect();
        named.into_iter().all(|i| {
            let head = &line[..i];
            head.rfind("foot_leave(").is_some_and(|at| head[at..].matches('(').count() <= 3 && !head[at..].contains(')')) || head.rfind("Self::sheet_keys").is_some_and(|at| {
                let call = &head[at..];
                call.contains("(keys, &") && !call.starts_with("Self::sheet_keys_done") && !call.contains("\"\"") && !call.contains('[') && !call.contains("Some(")
            })
        })
    }

    #[test]
    fn no_window_file_of_this_product_draws_a_leaving_key_past_the_sheets_left_foot() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let listed = eravon::json::parse(&std::fs::read(root.join("../../family-components.json")).expect("the component list")).expect("JSON");
        let listed = listed.member("components").and_then(|c| c.as_arr()).cloned().expect("components");
        let theirs: Vec<String> = listed
            .iter()
            .filter(|c| c.member("origin").and_then(|o| o.member("by")).and_then(|b| b.as_str()) != Some("ERAVON"))
            .flat_map(|c| c.member("home").and_then(|h| h.as_arr()).cloned().unwrap_or_default())
            .filter_map(|h| h.as_str().map(str::to_string))
            .collect();
        assert!(theirs.len() > 50 && !theirs.iter().any(|h| h == "crates/app/src/window/chainpages.rs"), "{}", theirs.len());
        let mut dirs = vec![root.join("src/window")];
        let (mut own, mut seen) = (0, Vec::new());
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(&d).expect("the window's sources").flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                    continue;
                }
                let rel = p.strip_prefix(root.join("src/window")).expect("under the window").to_string_lossy().replace('\\', "/");
                if !rel.ends_with(".rs") || rel == "house/foot.rs" || theirs.contains(&format!("crates/app/src/window/{rel}")) {
                    continue;
                }
                own += 1;
                let text = std::fs::read_to_string(&p).expect("a source");
                for (n, line) in text.split("\n#[cfg(test)]").next().unwrap_or(&text).lines().enumerate() {
                    let named = ["ex.cancel", "goods.cancel", "ask.cancel", "orders.cancel", "\"取消\"", "\"Cancel\""].iter().any(|w| line.contains(w));
                    if !named && cancel_slot(line) {
                        continue;
                    }
                    match NOT_A_SHEET.iter().find(|(f, mark)| *f == rel && line.contains(mark)) {
                        Some((f, _)) => seen.push(*f),
                        None => panic!("victim: one whose cancel stands beside the confirming key again: window/{rel}:{} draws it past the left foot: {line}", n + 1),
                    }
                }
            }
        }
        seen.sort_unstable();
        assert!(own > 25 && seen == NOT_A_SHEET.map(|(f, _)| f), "{own} {seen:?}");
        assert!(!cancel_slot("close = key::key(ui, &t(Key::CfBack), Role::Secondary, true).clicked();"));
        assert!(!cancel_slot("let cancel = tt(Key::CfBack);"));
        assert!(!cancel_slot("Self::sheet_keys_sides(keys, \"\", &[(&go, R, true)], &[(&t(Key::CfBack), R, true)]);"));
        assert!(!cancel_slot("Self::sheet_keys(keys, &t(K::X), Some((&t(Key::CfBack), R, true)));"));
        assert!(!cancel_slot("Self::sheet_keys_n(keys, \"\", &[(&t(crate::house::i18n::Key::ToastClose), Role::Primary, true)]);"));
        assert!(!cancel_slot("Self::sheet_keys_done(keys, &t(crate::house::i18n::Key::GoodsStay), None);"));
        assert!(cancel_slot("Self::sheet_keys(keys, &t(Key::CfBack), None);"));
        assert!(cancel_slot("let close = foot_leave(ui, &t(crate::house::i18n::Key::ToastClose), true);"));
    }
}
