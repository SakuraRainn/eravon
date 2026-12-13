use eravon_ui::egui;
use eravon_ui::menu::{Item, Row};

#[test]
fn a_coin_menu_is_as_wide_as_its_longest_name_beside_its_balance() {
    let ctx = egui::Context::default();
    let _ = eravon_ui::skin::dress(&ctx);
    let items = [
        Item::Row(Row { label: "USDT", trail: "1,234,567.890123 USDT", check: Some(true), ..Default::default() }),
        Item::Row(Row { label: "USDC", trail: "98,765.4321 USDC", check: Some(false), ..Default::default() }),
    ];
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(900.0, 700.0));
    let mut card = None;
    for i in 0..10 {
        let _ = ctx.run_ui(egui::RawInput { screen_rect: Some(screen), time: Some(f64::from(i) * 0.1), ..Default::default() }, |ui| {
            if i == 0 {
                eravon_ui::menu::toggle(ui.ctx(), ui.id().with(("eravon-menu", "coin")));
            }
            let _ = eravon_ui::house::coin_chip(ui, "coin", "USDT", true, &items);
        });
        card = ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::new("eravon-menu-card")));
    }
    let card = card.expect("the menu opens and draws its card");
    let text = |s: &str, f: egui::FontId| ctx.fonts_mut(|fo| fo.layout_no_wrap(s.to_string(), f, egui::Color32::BLACK).size().x);
    let longest = text("USDT", eravon_ui::tokens::Type::Key.font()) + text("1,234,567.890123 USDT", eravon_ui::tokens::Type::Small.font());
    assert!(card.width() > longest + 22.0 + 24.0 + 12.0, "the coin's name and its balance both fit on the row, not cut to the trigger's width: {} for {longest}", card.width());
    assert!(eravon_ui::house::menu_w(&ctx, &items) >= longest + 22.0 + 24.0 + 12.0);
}
