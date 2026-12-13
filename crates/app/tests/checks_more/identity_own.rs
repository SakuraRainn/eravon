use super::probe_shell;

#[test]
fn the_notices_name_an_identity_in_one_place() {
    let named = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/house/notice/applied.rs")).expect("the notices");
    assert_eq!(super::code_only(&named).matches("t(Key::Unnamed)").count(), 3, "the notices name an identity in one place too");
}

#[test]
fn the_identity_card_shows_the_current_keys_address() {
    if super::alone_in(module_path!(), "the_identity_card_shows_the_current_keys_address") {
        return;
    }
    let ctx = eravon_ui::egui::Context::default();
    let mut s = probe_shell(&ctx);
    s.anchor = app::key::Address::parse("0xc29410b882c4c3b77e33659d2f06ac563e7b08a3");
    let place = app::nav::Place::Settings(app::nav::Section::Keys);
    let (_, g) = app::window::probe_face(&ctx, s, place, 1180.0, 760.0);
    assert!(g.texts.iter().any(|x| x == app::lang::t(app::lang::Key::IdAddress)), "the identity card's cells: {:?}", g.texts);
}
