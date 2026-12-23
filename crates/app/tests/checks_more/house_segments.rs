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
    for (test, want) in [(false, vec![1, 10, 8453]), (true, vec![11_155_111, 11_155_420, 84_532])] {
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
fn a_custom_network_chosen_at_the_first_run_is_there_whichever_seat_is_taken_next() {
    if super::alone_in(module_path!(), "a_custom_network_chosen_at_the_first_run_is_there_whichever_seat_is_taken_next") {
        return;
    }
    use eravon_vault::roles::Role;
    const TOKEN: &str = "0x00000000000000000000000000000000000000aa";
    let mut s = seller_shell("customseats");
    let (data, me) = (s.desk.data.clone(), s.desk.addr.clone());
    eravon_vault::records::bind(&data).expect("bound");
    let (row, _) = eravon_vault::records::seat_of(&me).expect("the identity");
    let seats: Vec<(eravon_store::vault::Seat, String)> = Role::ALL.into_iter().filter_map(|r| row.current(r).map(|a| (eravon_vault::vault::seat_of(r), a.hex()))).collect();
    assert_eq!(seats.len(), 2, "one identity, two seats");
    for chain in [eravon_literals::constants::NETWORK_SEPOLIA.chain_id, eravon_literals::constants::NETWORK_OP.chain_id, 4_242] {
        app::action::chain::checked(&mut s, checked(custom_cells(chain, TOKEN), TOKEN, app::action::chain::Then::Home));
        assert!(matches!(s.desk.chain_saved, Some(Ok(c)) if c == chain), "{chain}: {:?} {:?}", s.desk.chain_saved, s.faults);
        let ground = app::house::first::ground_on(s.desk.wiz_chain, Some(&s.settings));
        for (seat, addr) in &seats {
            app::house::first::land_seat(&data, *seat, addr, ground, 1_758_412_900).expect("the seat lands");
        }
        for (seat, addr) in &seats {
            let h = eravon_vault::store::home_settings(&data, addr).expect("reads").expect("the home");
            assert_eq!(h.chains.iter().map(|c| (c.chain_id, c.nodes.clone())).collect::<Vec<_>>(), vec![(chain, vec!["http://127.0.0.1:9".to_string()])], "{chain}, {seat:?}: victim: a buyer who filled in a network at the first run and finds a home with none, not a word said");
        }
    }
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
    assert_eq!(stands(&data), (vec![eravon_literals::constants::NETWORK_SEPOLIA.chain_id, eravon_literals::constants::NETWORK_OP_SEPOLIA.chain_id, eravon_literals::constants::NETWORK_BASE_SEPOLIA.chain_id], true));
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

#[test]
fn a_known_chain_added_on_a_public_node_takes_its_log_index_in_sight_and_one_cleared_is_not_put_back() {
    if super::alone_in(module_path!(), "a_known_chain_added_on_a_public_node_takes_its_log_index_in_sight_and_one_cleared_is_not_put_back") {
        return;
    }
    use eravon_vault::chains as cs;
    const MINE: &str = "https://logs.mine.example/x";
    let row = eravon_literals::constants::NETWORK_OP;
    let given = row.log_indexes[0];
    let mut s = seller_shell("indexdefault");
    let (data, me) = (s.desk.data.clone(), s.desk.addr.clone());
    let cells_on = |nodes: &str, index: Option<&str>| {
        let mut cells = cs::of_preset_cells(&row);
        cells[cs::CELL_NODES] = nodes.to_string();
        match index {
            Some(x) => cs::typed_in(cells, cs::CELL_INDEXES, x.to_string()),
            None => cs::typed_in(cells, cs::CELL_NODES, nodes.to_string()),
        }
    };
    let forms: [(&str, &str, Option<&str>, Vec<&str>); 6] = [
        ("the owner's own public node", "https://own.example", None, vec![given]),
        ("a public node beside one on this machine", "http://127.0.0.1:8545 https://own.example", None, vec![given]),
        ("a node on this machine", "http://127.0.0.1:8545", None, Vec::new()),
        ("a node on a private network", "http://192.168.1.7:8545", None, Vec::new()),
        ("the cell cleared", "https://own.example", Some(""), Vec::new()),
        ("one of the owner's in its place", "https://own.example", Some(MINE), vec![MINE]),
    ];
    for (form, nodes, index, want) in forms {
        s.commit_settings(|x| {
            cs::take_out(x, row.chain_id);
        })
        .expect("the chain taken out");
        let cells = cells_on(nodes, index);
        let token = cells[cs::CELL_TOKEN].clone();
        app::action::chain::checked(&mut s, checked(cells, &token, app::action::chain::Then::Add));
        assert!(matches!(s.desk.chain_saved, Some(Ok(10))), "{form}: {:?} {:?}", s.desk.chain_saved, s.faults);
        let mut opened = eravon_vault::store::home_settings(&data, &me).expect("reads").expect("the home").chain(row.chain_id).cloned().expect("on disk");
        assert_eq!(opened.log_indexes, want, "{form}; victim: one whose node refuses a wide log read, and one on a local fork whose logs would come from the real chain");
        if nodes.contains("https://") {
            assert!(!eravon_vault::own::seed_log_indexes(&mut opened) && opened.log_indexes == want, "{form}: nothing put back at the next opening; victim: one whose removal is undone behind their back");
        }
    }
    let refused = app::action::apply(&mut s, app::action::Action::AddChain { cells: cells_on("https://own.example", Some("not a node")) });
    assert!(matches!(&refused, app::action::Applied::Trouble(f) if f.said().starts_with("SETTINGS_SHAPE")), "an index that is no address is refused by name, nothing asked: {refused:?}");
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

const OWN_PUBLIC: &str = "https://own.example";

fn bare_shell(name: &str) -> (app::shell::Shell, std::path::PathBuf) {
    super::vault_open();
    let dir = std::env::temp_dir().join(format!("eravon-sheet-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ctx = egui::Context::default();
    let mut shell = app::shell::Shell::boot(eravon_ui::skin::dress(&ctx));
    let home = app::home::Home::open_or_create(&dir).expect("a home");
    shell.lock = Some(app::lock::take(&home).expect("the lock"));
    shell.home = Some(home);
    (shell, dir)
}

fn walked(name: &str, chains: &[u64], steps: &[app::window::Walk]) -> (Vec<Vec<String>>, Vec<String>) {
    let (mut shell, dir) = bare_shell(name);
    shell
        .commit_settings(|s| {
            for c in chains {
                eravon_vault::chains::put(s, eravon_vault::chains::factory(&eravon_literals::constants::network_of(*c).expect("a known chain")), eravon_vault::chains::Measured::default());
            }
        })
        .expect("the home's chains");
    let ctx = eravon_ui::egui::Context::default();
    eravon_ui::skin::dress(&ctx);
    let (_, said, cells) = app::window::probe_walk_cells(&ctx, shell, app::nav::Place::Settings(app::nav::Section::Network), steps, 1100.0, 900.0);
    let _ = std::fs::remove_dir_all(&dir);
    (said, cells)
}

fn landed_chain(cells: &[String]) -> eravon_seal::ground::Chain {
    let mut s = app::settings::Settings::default();
    let asked = eravon_vault::chains::asked_of(cells).expect("a whole sheet");
    let chain = asked.chain.chain_id;
    eravon_vault::chains::put(&mut s, asked.chain, eravon_vault::chains::Measured::default());
    s.chain(chain).cloned().expect("added")
}

fn retype(from: &str, to: &str) -> app::window::Walk {
    app::window::Walk::Retype(from.to_string(), to.to_string())
}

const NEAR: &str = "http://127.0.0.1:8545";

#[test]
fn a_sheet_opened_from_a_payment_link_starts_with_its_log_index_whatever_the_last_sheet_was_left_at() {
    use app::lang::{t, Key};
    use app::window::Walk;
    let row = eravon_literals::constants::NETWORK_MAINNET;
    let given = row.log_indexes[0];
    let nodes = eravon_vault::chains::of_preset_cells(&row)[app::chainpages::NODES].clone();
    let steps = [Walk::Press(t(Key::ChainAddNetwork).to_string()), retype(given, ""), Walk::Press(t(Key::CfBack).to_string()), Walk::FromLink(row.chain_id), retype(&nodes, NEAR)];
    let (said, cells) = walked("index-link", &[], &steps);
    let shows = |i: usize| said[i].iter().any(|x| x == given);
    assert!(shows(0) && !shows(1), "cleared on the first sheet: {:?}", said[1]);
    assert!(shows(3), "the sheet from the link has the preset index: {:?}", said[3]);
    assert_eq!(cells[app::chainpages::NODES], NEAR);
    assert!(!shows(4) && cells[app::chainpages::INDEXES].is_empty(), "victim: one on a local fork who opens the sheet from a link after a cancelled one, the fork's logs asked of the real chain: {:?}", said[4]);
}

#[test]
fn a_chain_named_by_a_link_that_has_no_preset_page_brings_its_log_index_and_keeps_it() {
    use app::window::Walk;
    let row = eravon_literals::constants::NETWORK_SEPOLIA;
    let given = row.log_indexes[0];
    let (said, mut cells) = walked("index-link-test", &[1], &[Walk::FromLink(row.chain_id)]);
    assert!(said[0].iter().any(|x| x == given), "victim: one adding a test network from a link, whose chain has no log index though they never cleared it: {:?}", said[0]);
    let preset = eravon_vault::chains::of_preset_cells(&row);
    for i in [app::chainpages::FROM, eravon_vault::chains::CELL_TOKEN] {
        cells[i] = preset[i].clone();
    }
    cells[app::chainpages::NODES] = OWN_PUBLIC.to_string();
    let c = landed_chain(&cells);
    assert_eq!((c.log_indexes, c.log_indexes_seeded), (vec![given.to_string()], vec![given.to_string()]));
}

fn on_public_then(name: &str, last: Vec<app::window::Walk>) -> eravon_seal::ground::Chain {
    use app::lang::{t, Key};
    use app::window::Walk;
    let mut start = eravon_vault::chains::of_preset_cells(&eravon_literals::constants::NETWORK_MAINNET);
    start[app::chainpages::NODES] = OWN_PUBLIC.to_string();
    let mut steps = vec![Walk::Press(t(Key::ChainAddNetwork).to_string()), Walk::Press(t(Key::SetTokensCustom).to_string()), Walk::Cells(start)];
    steps.extend(last);
    landed_chain(&walked(name, &[], &steps).1)
}

fn reopened_on_public(c: eravon_seal::ground::Chain) -> Vec<String> {
    let mut c = eravon_seal::ground::Chain { nodes: vec![OWN_PUBLIC.to_string()], ..c };
    eravon_vault::own::seed_log_indexes(&mut c);
    c.log_indexes
}

#[test]
fn an_index_added_beside_the_preset_one_leaves_the_preset_one_off_once_the_nodes_are_on_this_machine() {
    let given = eravon_literals::constants::NETWORK_MAINNET.log_indexes[0];
    let own = "https://logs.mine.example/x";
    let c = on_public_then("index-beside", vec![retype(given, &format!("{given} {own}")), retype(OWN_PUBLIC, NEAR)]);
    assert_eq!((c.nodes.clone(), c.log_indexes.clone()), (vec![NEAR.to_string()], vec![given.to_string(), own.to_string()]));
    let on = |u: &str| app::chainx::log_index_in_use(&c, u);
    assert_eq!((on(given), on(own)), (false, true), "victim: one on a local fork of a known chain with an index of their own beside, the fork's logs asked of the real chain: {:?}", c.log_indexes_seeded);
}

#[test]
fn an_index_cleared_by_hand_before_the_nodes_moved_to_this_machine_stays_cleared_on_a_public_node() {
    let given = eravon_literals::constants::NETWORK_MAINNET.log_indexes[0];
    let c = on_public_then("index-cleared", vec![retype(given, ""), retype(OWN_PUBLIC, NEAR)]);
    assert!(c.log_indexes.is_empty());
    assert_eq!(reopened_on_public(c), Vec::<String>::new(), "victim: one who cleared the index, whose clearing is undone once the chain reads a public node");
}

#[test]
fn an_index_taken_away_by_the_nodes_alone_comes_back_with_a_public_node() {
    let given = eravon_literals::constants::NETWORK_MAINNET.log_indexes[0];
    let c = on_public_then("index-followed", vec![retype(OWN_PUBLIC, NEAR)]);
    assert!(c.log_indexes.is_empty() && c.log_indexes_seeded.is_empty(), "nobody cleared it");
    assert_eq!(reopened_on_public(c), vec![given.to_string()]);
}
