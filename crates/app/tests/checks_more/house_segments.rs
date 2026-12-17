use app::house::i18n::{get, Key, Lang};
use app::house::seller::Page;
use app::house::shell::Seat;
use eravon_ui::egui;

fn seller_shell(tag: &str) -> app::shell::Shell {
    let root = std::env::temp_dir().join(format!("ev-seg-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (data, home) = (root.join("data"), root.join("home"));
    std::fs::create_dir_all(&data).expect("data root");
    std::fs::create_dir_all(&home).expect("home");
    let (pin, now) = ("Qw7Rt2Lp", "1758412800");
    let data_s = data.display().to_string();
    let argv: Vec<String> = ["--chain", "1", "--data", &data_s, "--writer", "j", "--now", now, "--passcode", pin, "--phrase", "test test test test test test test test test test test junk"].iter().map(|x| x.to_string()).collect();
    let flags = eravon_cli::shared::Flags::read(&argv).expect("the init's flags");
    let made = eravon_cli::seller::run("vault-init", &flags).expect("vault-init runs");
    let made = String::from_utf8_lossy(&eravon_literals::json::write(&made)).into_owned();
    assert!(made.contains("\"ok\":true"), "vault-init: {made}");
    let script = r#"{"steps":[{"do":"set-way","to":"http://127.0.0.1:9"}]}"#;
    let r = app::house::drive::Run { data: &data_s, lang: Lang::Zh, budget_ms: 4000, now: 1_758_412_800, door_tallied: Default::default(), registries: Vec::new(), home: home.display().to_string(), passcode: Some(pin.to_string()) };
    match app::house::drive::run(script.as_bytes(), &r) {
        Ok(d) => d.shell,
        Err(e) => panic!("the drive run: {e}"),
    }
}

#[test]
fn the_order_lists_segment_keeps_the_page() {
    if super::alone_in(module_path!(), "the_order_lists_segment_keeps_the_page") {
        return;
    }
    let ctx = egui::Context::default();
    let _ = eravon_ui::skin::dress(&ctx);
    let s = seller_shell("orders");
    let done = get(Lang::Zh, Key::Done).0;
    let (s, r) = app::window::probe_house_seg_tab(&ctx, s, Seat::Seller, Page::Orders, &done, 40.0, 1180.0, 260.0);
    assert!(r.pressed, "{r:?}");
    assert_eq!(r.entry_after, r.entry_before, "the page does not enter again: {r:?}");
    assert!(r.scroll_before > 0.0 && r.scroll_after == r.scroll_before, "the scroll stays: {r:?}");
    assert_eq!((r.page.as_str(), r.history_empty), ("orders", true), "{r:?}");
    assert!(s.desk.sh.seller.orders.as_ref().is_some_and(|o| o.done_tab), "the list stands on the completed segment: {r:?}");
}

#[test]
fn a_key_file_exported_on_the_windows_turn_is_recorded() {
    if super::alone_in(module_path!(), "a_key_file_exported_on_the_windows_turn_is_recorded") {
        return;
    }
    let mut s = seller_shell("keyfile");
    let dir = std::env::temp_dir().join(format!("ev-kf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let pw = "file-pass-472";
    let _ = app::action::apply(&mut s, app::action::Action::BackupKey { pin: "Qw7Rt2Lp".into(), password: pw.into(), again: pw.into(), dir: dir.display().to_string() });
    let until = std::time::Instant::now() + std::time::Duration::from_secs(120);
    let mut t = 0.0;
    loop {
        let _ = s.drain_at(t);
        t += 0.05;
        let busy = [app::task::Kind::Vault, app::task::Kind::Keystore, app::task::Kind::Keep].into_iter().any(|k| s.tasks.in_flight(k));
        if (!busy && s.keeps.is_empty() && std::fs::read_dir(&dir).map(|d| d.count()).unwrap_or(0) > 0) || std::time::Instant::now() > until {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let files: Vec<_> = std::fs::read_dir(&dir).expect("the folder").flatten().map(|e| e.path().display().to_string()).collect();
    assert_eq!(files.len(), 1, "one key file landed: {files:?}, {:?}", s.faults);
    assert!(s.keeps.is_empty(), "what the landing left to the disk ran on the window's turn");
    let (row, _) = app::register::now_row_listed().expect("the register").expect("an identity");
    assert!(row.backed_file && row.backup_at == files[0], "recorded with its place: {} {}", row.backed_file, row.backup_at);
    let seen = s.backup_seen.clone().expect("read with the register");
    assert!(seen.exists && seen.opens, "the card reads the file there, the key in office's: {seen:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn texts(out: &egui::FullOutput) -> Vec<String> {
    fn walk(s: &egui::Shape, into: &mut Vec<String>) {
        match s {
            egui::Shape::Text(t) => into.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|x| walk(x, into)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    out.shapes.iter().for_each(|c| walk(&c.shape, &mut v));
    v
}

#[test]
fn a_seat_with_no_key_says_so_and_not_that_no_data_folder_is_open() {
    if super::alone_in(module_path!(), "a_seat_with_no_key_says_so_and_not_that_no_data_folder_is_open") {
        return;
    }
    let root = std::env::temp_dir().join(format!("ev-nokey-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (data, home) = (root.join("data"), root.join("home"));
    std::fs::create_dir_all(&data).expect("data root");
    std::fs::create_dir_all(&home).expect("home");
    let (pin, now) = ("Qw7Rt2Lp", "1758412800");
    let data_s = data.display().to_string();
    let verb = |v: &str, extra: &[&str]| {
        let mut argv: Vec<String> = ["--data", &data_s, "--writer", "j", "--now", now, "--passcode", pin].iter().map(|x| x.to_string()).collect();
        argv.extend(extra.iter().map(|x| x.to_string()));
        let flags = eravon_cli::shared::Flags::read(&argv).expect("the flags");
        let made = eravon_cli::seller::run(v, &flags).expect("the verb runs");
        let made = String::from_utf8_lossy(&eravon_literals::json::write(&made)).into_owned();
        assert!(made.contains("\"ok\":true"), "{v}: {made}");
    };
    verb("vault-init", &["--chain", "1", "--phrase", "test test test test test test test test test test test junk"]);
    verb("vault-import", &["--label", "单钥"]);
    let script = r#"{"steps":[{"do":"set-way","to":"http://127.0.0.1:9"},{"do":"seat","to":"buyer"}]}"#;
    let r = app::house::drive::Run { data: &data_s, lang: Lang::Zh, budget_ms: 4000, now: 1_758_412_800, door_tallied: Default::default(), registries: Vec::new(), home: home.display().to_string(), passcode: Some(pin.to_string()) };
    let mut shell = match app::house::drive::run(script.as_bytes(), &r) {
        Ok(d) => d.shell,
        Err(e) => panic!("the drive run: {e}"),
    };
    assert_eq!(shell.desk.seat(), Seat::Buyer, "on the buyer seat");
    assert!(std::mem::take(&mut shell.desk.wizard_due), "the switch asked for this seat's first run");
    let ctx = egui::Context::default();
    let _ = eravon_ui::skin::dress(&ctx);
    let (_, outs) = app::window::probe_frames(&ctx, shell, app::nav::Place::Home, None, 1180.0, 800.0, 8);
    let drawn = outs.last().map(texts).unwrap_or_default();
    let said = |k: Key| get(Lang::Zh, k).0;
    assert!(drawn.contains(&said(Key::ChipNoKey)), "the seat has no key: {drawn:?}");
    assert!(!drawn.contains(&said(Key::FaultWhatNoHome)) && !drawn.contains(&said(Key::SetChangeHome)), "no word of a data folder: {drawn:?}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_network_step_puts_the_home_on_the_row_and_keeps_the_nodes_on_disk() {
    if super::alone_in(module_path!(), "the_network_step_puts_the_home_on_the_row_and_keeps_the_nodes_on_disk") {
        return;
    }
    use app::house::act::Act;
    use app::house::action::Action as Step;
    use eravon_literals::constants::{default_network, factory_of, PRESETS};
    let mut s = seller_shell("netstep");
    let (data, me) = (s.desk.data.clone(), s.desk.addr.clone());
    assert!(eravon_vault::store::write_factory_endpoints(&data, &me, eravon_vault::chains::Ground::On(default_network().chain_id)).expect("born"), "written");
    let file = s.home.as_ref().expect("the seat's home").dir(app::home::Slot::Settings).join(app::settings::FILE);
    for n in PRESETS.into_iter().filter(|n| !n.kind.trades()) {
        let ids = || eravon_vault::store::home_settings(&data, &me).expect("reads").map(|h| eravon_vault::chains::all_chains(&h));
        let before = ids();
        let said = app::house::act::apply(&mut s, Act::with(Step::Network, &[("chain", &n.chain_id.to_string())])).expect_err("a wallet chain alone is no home");
        assert!(said.contains("E_WALLET_CHAIN"), "victim: one whose home would stand on {} alone, a chain with no contracts of this product: {said}", n.name);
        assert_eq!(ids(), before, "nothing written");
    }
    for n in PRESETS.into_iter().filter(|n| n.kind.trades()) {
        let chain = n.chain_id;
        app::house::act::apply(&mut s, Act::with(Step::Network, &[("chain", &chain.to_string())])).expect("the network step");
        for t in 0..4 {
            let _ = s.drain_at(f64::from(t));
        }
        let h = eravon_vault::store::home_settings(&data, &me).expect("reads").expect("the home");
        let want: Vec<String> = factory_of(&n).iter().map(|u| (*u).to_string()).collect();
        assert_eq!(h.chains.iter().map(|c| (c.chain_id, c.nodes.clone())).collect::<Vec<_>>(), vec![(chain, want)], "{}: one chain, the row chosen, with its factory nodes", n.name);
        let before = std::fs::read(&file).expect("the settings file");
        app::house::act::apply(&mut s, Act::with(Step::Network, &[("chain", &chain.to_string())])).expect("the network step again");
        assert_eq!(std::fs::read(&file).expect("the settings file"), before, "{}: nothing written", n.name);
    }
    for (test, want) in [(false, vec![1, 10, 8453]), (true, vec![11_155_111, 11_155_420])] {
        let args: &[(&str, &str)] = if test { &[("test", "on")] } else { &[] };
        app::house::act::apply(&mut s, Act::with(Step::Network, args)).expect("the network step with no chain");
        for t in 0..4 {
            let _ = s.drain_at(f64::from(t));
        }
        let h = eravon_vault::store::home_settings(&data, &me).expect("reads").expect("the home");
        assert_eq!((h.chains.iter().map(|c| c.chain_id).collect::<Vec<_>>(), h.testing), (want, test), "victim: a first run whose home stands on another set than the command line's");
        let before = std::fs::read(&file).expect("the settings file");
        app::house::act::apply(&mut s, Act::with(Step::Network, args)).expect("the network step again");
        assert_eq!(std::fs::read(&file).expect("the settings file"), before, "a second run of the wizard leaves the set as it stands");
    }
}

fn passing(token: &str) -> eravon_standard::present::Presence {
    let verdicts = eravon_standard::present::Contract::ALL.iter().map(|c| eravon_standard::present::Verdict { contract: *c, at: String::new(), checked: eravon_vault::chainx::Checked::Pass(1), lack: None }).collect();
    eravon_standard::present::Presence { verdicts, guild_lane: Some(true), block_ms: Some(2_000), decimals: vec![(token.to_string(), 6)] }
}

fn custom_cells(chain: u64, token: &str) -> Vec<String> {
    let mut cells = eravon_vault::chains::blank_cells();
    cells[eravon_vault::chains::CELL_CHAIN] = chain.to_string();
    cells[eravon_vault::chains::CELL_FROM] = "0".into();
    cells[eravon_vault::chains::CELL_NODES] = "http://127.0.0.1:9".into();
    cells[eravon_vault::chains::CELL_TOKEN] = token.into();
    cells
}

fn checked(cells: Vec<String>, token: &str, then: app::action::chain::Then) -> app::action::chain::Checked {
    let asked = eravon_vault::chains::asked_of(&cells).expect("a whole sheet");
    app::action::chain::Checked { cells, asked, presence: passing(token), then, former_on: None, wallet: None }
}

#[test]
fn a_custom_chain_founds_the_home_where_no_machine_settings_file_is_yet_and_the_seat_keeps_it() {
    if super::alone_in(module_path!(), "a_custom_chain_founds_the_home_where_no_machine_settings_file_is_yet_and_the_seat_keeps_it") {
        return;
    }
    const TOKEN: &str = "0x00000000000000000000000000000000000000aa";
    let mut s = seller_shell("customhome");
    let (data, me) = (s.desk.data.clone(), s.desk.addr.clone());
    eravon_vault::records::bind(&data).expect("bound");
    let global = eravon_vault::records::global_path().expect("the machine settings file's place");
    let _ = std::fs::remove_file(&global);
    assert!(eravon_vault::store::read_global(&data).is_err(), "no machine settings file yet, as on a new machine's first run");
    app::action::chain::checked(&mut s, checked(custom_cells(4_242, TOKEN), TOKEN, app::action::chain::Then::Home));
    assert!(matches!(s.desk.chain_saved, Some(Ok(4_242))), "victim: one founding a home on a custom chain, the wizard stuck on a shape refusal: {:?} {:?}", s.desk.chain_saved, s.faults);
    let h = eravon_vault::store::home_settings(&data, &me).expect("reads").expect("the home");
    assert_eq!(h.chains.iter().map(|c| c.chain_id).collect::<Vec<_>>(), vec![4_242], "the home stands on the custom chain");
    assert!(eravon_vault::tokens::on_chain(&eravon_vault::tokens::list(&data), 4_242).iter().any(|r| r.address.eq_ignore_ascii_case(TOKEN)), "its settlement token row is kept");
    let rec = h.chains[0].clone();
    let m = eravon_vault::chains::record(&h, 4_242).map(|r| r.measured).unwrap_or_default();
    eravon_vault::onboard::found_row(&data, &me, eravon_vault::chains::Ground::On(4_242), false, Some((rec, m))).expect("the seat lands");
    let after = eravon_vault::store::home_settings(&data, &me).expect("reads").expect("the home");
    assert_eq!((after.chains.iter().map(|c| (c.chain_id, c.nodes.clone())).collect::<Vec<_>>(), after.testing), (vec![(4_242, vec!["http://127.0.0.1:9".to_string()])], false), "after the seat lands the home is still that chain, its nodes as given");
}

#[test]
fn the_network_step_chosen_again_before_the_wizard_ends_is_what_stands_on_disk() {
    if super::alone_in(module_path!(), "the_network_step_chosen_again_before_the_wizard_ends_is_what_stands_on_disk") {
        return;
    }
    use app::house::act::Act;
    use app::house::action::Action as Step;
    let mut s = seller_shell("netagain");
    let (data, me) = (s.desk.data.clone(), s.desk.addr.clone());
    let stands = |data: &str| {
        let h = eravon_vault::store::home_settings(data, &me).expect("reads").expect("the home");
        (h.chains.iter().map(|c| c.chain_id).collect::<Vec<_>>(), h.testing)
    };
    app::house::act::apply(&mut s, Act::with(Step::Network, &[("test", "on")])).expect("test mode chosen");
    assert_eq!(stands(&data), (vec![eravon_literals::constants::NETWORK_SEPOLIA.chain_id, eravon_literals::constants::NETWORK_OP_SEPOLIA.chain_id], true));
    app::house::act::apply(&mut s, Act::with(Step::Network, &[("chain", "1")])).expect("the mainnet chosen instead");
    assert_eq!(stands(&data), (vec![1], false), "victim: one who turned test mode on by a slip and chose again before the wizard ended");
}

#[test]
fn a_chain_added_shows_at_once_on_the_settings_page_and_its_token_section() {
    if super::alone_in(module_path!(), "a_chain_added_shows_at_once_on_the_settings_page_and_its_token_section") {
        return;
    }
    use app::house::act::Act;
    use app::house::action::Action as Step;
    const TOKEN: &str = "0x00000000000000000000000000000000000000bb";
    let mut s = seller_shell("addshows");
    app::house::act::apply(&mut s, Act::with(Step::SetSection, &[("s", "tokens")])).expect("the token section");
    app::action::chain::checked(&mut s, checked(custom_cells(4_242, TOKEN), TOKEN, app::action::chain::Then::Add));
    assert!(matches!(s.desk.chain_saved, Some(Ok(4_242))), "{:?} {:?}", s.desk.chain_saved, s.faults);
    let st = s.desk.sh.seller.settings.as_ref().expect("the settings page");
    let face = eravon::json::parse_tests_1_3(&eravon_literals::json::write(&st.rows())).expect("JSON");
    let chains: Vec<u64> = face.member("chains").and_then(|v| v.as_arr()).map(|a| a.iter().filter_map(|x| x.as_int()).collect()).unwrap_or_default();
    assert!(chains.contains(&4_242), "victim: a seller adding coins to the chain just added, its section not there: {chains:?}");
    let rows = face.member("tokens").and_then(|t| t.member("rows")).and_then(|v| v.as_arr()).cloned().unwrap_or_default();
    assert!(rows.iter().any(|r| r.member("chainId").and_then(|c| c.as_int()) == Some(4_242)), "the token rows have the new chain's");
}

struct WalletTap {
    frames: std::sync::Arc<std::sync::Mutex<Vec<Vec<(String, egui::Rect)>>>>,
}

impl egui::Plugin for WalletTap {
    fn debug_name(&self) -> &'static str {
        "wallet-tap"
    }

    fn output_hook(&mut self, output: &mut egui::FullOutput) {
        fn walk(s: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
            match s {
                egui::Shape::Text(x) => out.push((x.galley.job.text.clone(), x.visual_bounding_rect())),
                egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut seen = Vec::new();
        for c in &output.shapes {
            walk(&c.shape, &mut seen);
        }
        self.frames.lock().unwrap().push(seen);
    }
}

#[test]
fn the_deposit_vault_switch_pressed_on_the_seller_wallet_page_is_saved() {
    if super::alone_in(module_path!(), "the_deposit_vault_switch_pressed_on_the_seller_wallet_page_is_saved") {
        return;
    }
    let mut s = seller_shell("fundown");
    let (data, me) = (s.desk.data.clone(), s.desk.addr.clone());
    s.desk.sh.wallet = Some(app::house::wallet::Wallet { me: me.clone(), ..Default::default() });
    let own = || eravon_payways::ways::read(&data, &me).expect("the ways read").own;
    let before = own();
    let place = app::nav::Place::View(app::nav::View::Wallet, 0);
    let word = get(Lang::Zh, Key::WlOwnSwitch).0;
    let run = |shell: app::shell::Shell, steps: Vec<(f64, Vec<egui::Event>)>| {
        let frames = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let ctx = egui::Context::default();
        let _ = eravon_ui::skin::dress(&ctx);
        ctx.add_plugin(WalletTap { frames: frames.clone() });
        let (shell, _) = app::window::probe_shell_input(&ctx, shell, place, steps, 1180.0, 1600.0);
        let got = frames.lock().unwrap().clone();
        (shell, got)
    };
    let idle = |n: usize| -> Vec<(f64, Vec<egui::Event>)> { (0..n).map(|_| (0.1, Vec::new())).collect() };
    let (s, frames) = run(s, idle(4));
    let last = frames.last().cloned().unwrap_or_default();
    let row = last.iter().find(|(t, _)| *t == word).map(|(_, r)| *r).unwrap_or_else(|| panic!("the switch is drawn: {:?}", last.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>()));
    let edge = last.iter().find(|(t, _)| *t == get(Lang::Zh, Key::PaySetPayout).0).map(|(_, r)| r.max.x).expect("the payout row's key stands at the card's right edge");
    let at = egui::pos2(edge - eravon_ui::tokens::SWITCH_W / 2.0 + 6.0, row.center().y);
    let press = |down| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed: down, modifiers: Default::default() };
    let mut steps = vec![(0.1, vec![egui::Event::PointerMoved(at)]), (0.1, vec![press(true), press(false)]), (0.1, vec![egui::Event::PointerGone])];
    steps.extend(idle(3));
    let (s, _) = run(s, steps);
    assert_eq!(own(), !before, "victim: a seller pressing the deposit vault switch and nothing happening");
    assert!(String::from_utf8_lossy(&eravon_literals::json::write(&s.desk.tr.rows())).contains("wl-fund-own"), "the step went through the house");
}

fn sheet_opened(mut s: app::shell::Shell) -> app::shell::Shell {
    if s.desk.sh.wallet.is_none() {
        let me = app::house::shell::current_key(&s.desk.data, Seat::Seller).expect("the seller's key");
        s.desk.sh.wallet = Some(app::house::wallet::Wallet { me: me.to_ascii_lowercase(), ..Default::default() });
    }
    s
}

#[test]
fn each_key_typed_into_a_sheets_amount_goes_in_while_the_sheet_reads_and_none_while_it_sends() {
    if super::alone_in(module_path!(), "each_key_typed_into_a_sheets_amount_goes_in_while_the_sheet_reads_and_none_while_it_sends") {
        return;
    }
    let ctx = egui::Context::default();
    let _ = eravon_ui::skin::dress(&ctx);
    let mut s = seller_shell("keys");
    for (cross, sheet) in [(true, "cross-chain"), (false, "swap")] {
        let (back, typed) = app::window::probe_sheet_keys(&ctx, sheet_opened(s), cross, false, &["1", "2", "0"], 1180.0, 820.0);
        assert_eq!(typed, "120", "the {sheet} sheet: every key typed while the sheet reads its fee goes in");
        s = back;
    }
    let (_, typed) = app::window::probe_sheet_keys(&ctx, sheet_opened(s), true, true, &["7"], 1180.0, 820.0);
    assert_eq!(typed, "", "the cross-chain sheet: no key goes in while the transfer is being sent");
}

#[test]
fn an_amount_with_a_trailing_space_is_sent_once_and_idle_frames_send_nothing() {
    if super::alone_in(module_path!(), "an_amount_with_a_trailing_space_is_sent_once_and_idle_frames_send_nothing") {
        return;
    }
    let ctx = egui::Context::default();
    let _ = eravon_ui::skin::dress(&ctx);
    let mut s = seller_shell("quiet");
    for (cross, sheet) in [(true, "cross-chain"), (false, "swap")] {
        let (back, typed, idle) = app::window::probe_sheet_quiet(&ctx, sheet_opened(s), cross, false, &["1", "2", " "], 1180.0, 820.0);
        assert_eq!(typed, "12", "the {sheet} sheet: the model holds the trimmed amount");
        assert_eq!(idle, 0, "victim: one whose {sheet} sheet resends the amount every frame and loses its red line");
        s = back;
    }
}

#[test]
fn the_network_sheet_keeps_its_max_through_the_frames() {
    if super::alone_in(module_path!(), "the_network_sheet_keeps_its_max_through_the_frames") {
        return;
    }
    let ctx = egui::Context::default();
    let _ = eravon_ui::skin::dress(&ctx);
    let (_, fill, sent) = app::window::probe_net_fill(&ctx, seller_shell("net-max"), 3);
    assert!(fill, "victim: one who pressed Max on the network sheet and saw it turn into a fixed amount the next frame");
    assert_eq!(sent, 0, "drawing the sheet sends nothing");
}
