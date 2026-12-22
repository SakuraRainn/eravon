use super::vault_open;
use app::action::{apply, Action, Applied};
use eravon_seal::ground::{Chain, Standing};

const REG: [u8; 20] = [0x11; 20];

fn shell_with_home(name: &str) -> (app::shell::Shell, std::path::PathBuf) {
    vault_open();
    let dir = std::env::temp_dir().join(format!("eravon-chains-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ctx = eravon_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(eravon_ui::skin::dress(&ctx));
    let home = app::home::Home::open_or_create(&dir).expect("a home");
    shell.lock = Some(app::lock::take(&home).expect("the lock"));
    shell.home = Some(home);
    (shell, dir)
}

fn opened_test_home(dir: &std::path::Path) -> app::shell::Shell {
    let ctx = eravon_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(eravon_ui::skin::dress(&ctx));
    super::seated(&mut shell, dir);
    answers!(apply(&mut shell, Action::OpenHome { root: dir.display().to_string() }), Applied::Homed { .. });
    shell
}

fn refused(a: Applied) -> String {
    match a {
        Applied::Trouble(f) => f.said().split([' ', ':']).next().unwrap_or_default().to_string(),
        other => panic!("refused by name: {other:?}"),
    }
}

#[test]
fn nodes_set_for_a_chain_leave_every_other_chains_nodes_as_they_are() {
    let (mut shell, dir) = shell_with_home("nodes");
    shell
        .commit_settings(|s| {
            s.put_write(31337, app::key::Address(REG), 0, vec!["http://127.0.0.1:1".into()]);
            s.put_chain(Chain { nodes: vec!["http://127.0.0.1:2".into()], ..Chain::new(10, Standing::Watch, [0x22; 20], 0) });
        })
        .expect("two chains");
    assert!(matches!(apply(&mut shell, Action::SetEndpoints { specs: "31337=http://127.0.0.1:3".into() }), Applied::Endpoints(1)));
    assert_eq!(shell.settings.chain(31337).map(|c| c.nodes.clone()), Some(vec!["http://127.0.0.1:3".to_string()]));
    assert_eq!(shell.settings.chain(10).map(|c| c.nodes.clone()), Some(vec!["http://127.0.0.1:2".to_string()]), "a chain not named is not touched");
    assert!(matches!(apply(&mut shell, Action::SetEndpoints { specs: "10=".into() }), Applied::Endpoints(1)));
    assert_eq!(shell.settings.chain(10).map(|c| c.nodes.len()), Some(0), "a chain named with no node: its nodes emptied");
    assert_eq!(refused(apply(&mut shell, Action::SetEndpoints { specs: "5=http://127.0.0.1:4".into() })), "CHAIN_NOT_ADDED");
    assert_eq!(refused(apply(&mut shell, Action::SetEndpoints { specs: String::new() })), "FIELD_MISSING");
    assert_eq!(shell.settings.chain(31337).map(|c| c.nodes.len()), Some(1), "nothing written by a refusal");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rest_row_is_its_chains_and_removing_it_keeps_the_key_another_chain_uses() {
    let (mut shell, dir) = shell_with_home("rest");
    shell
        .commit_settings(|s| {
            s.put_write(31337, app::key::Address(REG), 0, vec!["http://127.0.0.1:1".into()]);
            s.put_chain(Chain::new(10, Standing::Watch, [0x22; 20], 0));
            s.rest_on = true;
        })
        .expect("two chains");
    let base = "https://api.etherscan.io/v2/api";
    let key = app::secret::Secret::of("ETHERSCAN-CHAIN-KEY-4c1d");
    for chain in ["31337", "10"] {
        assert!(matches!(apply(&mut shell, Action::AddRest { chain: chain.into(), base: base.into(), key: key.clone() }), Applied::RestAdded { .. } | Applied::RestKeyed { .. }), "{chain}");
    }
    assert_eq!(shell.settings.rest_rows(), vec![(31337, base.to_string()), (10, base.to_string())], "one row a chain, the same service on two");
    let g = shell.settings.ground();
    assert_eq!(eravon_send::node::nodes_of(&g, 10).len(), 1, "a chain is given its own rows alone");
    assert_eq!(eravon_send::node::nodes_of(&g, 5).len(), 0, "a chain not added is given none");
    assert!(matches!(apply(&mut shell, Action::RemoveRest { chain: "10".into(), base: base.into() }), Applied::RestRemoved { left: 0 }));
    assert!(app::machine::read().expect("machine").rest_keys.of("api.etherscan.io").is_some(), "another chain still uses the service: its key stays");
    assert!(matches!(apply(&mut shell, Action::RemoveRest { chain: "31337".into(), base: base.into() }), Applied::RestRemoved { left: 0 }));
    assert!(app::machine::read().expect("machine").rest_keys.of("api.etherscan.io").is_none(), "the last row gone: the key with it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_rest_key_stays_while_any_home_of_this_machine_has_a_row_of_its_service_or_is_not_read() {
    let base = "https://api.etherscan.io/v2/api";
    let with = |rows: &[&str]| {
        let mut s = app::settings::Settings::default();
        let mut c = Chain::new(10, Standing::Watch, [0x22; 20], 0);
        c.rest = rows.iter().map(|r| r.to_string()).collect();
        s.chains.push(c);
        s
    };
    let service = "api.etherscan.io";
    assert!(!app::action::key_read_in(service, &with(&[]), Some(vec![Ok(with(&[]))])), "no home reads it: it goes");
    assert!(app::action::key_read_in(service, &with(&[base]), Some(Vec::new())), "this home still has a row of it");
    assert!(app::action::key_read_in(service, &with(&[]), Some(vec![Ok(with(&[])), Ok(with(&[base]))])), "another home's row reads it");
    assert!(app::action::key_read_in(service, &with(&[]), Some(vec![Err(app::fault::Fault::known(app::fault::Known::SettingsShape, String::new()))])), "a home not read keeps it");
    assert!(app::action::key_read_in(service, &with(&[]), None), "the homes not listed keep it");
    assert!(!app::action::key_read_in(service, &with(&["https://api.basescan.org/api"]), Some(Vec::new())), "a row of another service does not read it");
}

#[test]
fn a_log_index_node_is_added_and_removed_beside_the_public_nodes_and_no_road_to_the_public_nodes_hands_it_out() {
    let (mut shell, dir) = shell_with_home("log-index");
    shell
        .commit_settings(|s| {
            s.put_write(31337, app::key::Address(REG), 0, vec!["http://127.0.0.1:1".into(), "http://127.0.0.1:2".into()]);
            s.put_chain(Chain::new(10, Standing::Watch, [0x22; 20], 0));
        })
        .expect("two chains");
    let url = "http://127.0.0.1:3/logs/x";
    assert!(matches!(apply(&mut shell, Action::AddLogIndex { chain: "31337".into(), url: url.into() }), Applied::LogIndexAdded { added: true, .. }));
    assert!(matches!(apply(&mut shell, Action::AddLogIndex { chain: "31337".into(), url: url.into() }), Applied::LogIndexAdded { added: false, .. }), "listed once");
    assert_eq!(shell.settings.chain(31337).map(|c| (c.log_indexes.clone(), c.nodes.len())), Some((vec![url.to_string()], 2)), "kept beside the public nodes, which are as they were");
    let g = shell.settings.ground();
    let public: Vec<String> = eravon_send::node::settings_nodes(&g).iter().chain(eravon_send::node::nodes_of(&g, 31337).iter()).chain(app::chainx::nodes_of(&shell.settings).iter()).map(|e| e.url.for_transport().to_string()).collect();
    assert!(!public.is_empty() && public.iter().all(|u| !u.contains("/logs/")), "no road to the public nodes hands out a log index node; victim: one whose receipts and balances are asked of a node that only reads logs: {public:?}");
    assert!(app::chainx::chain_nodes(&g, 31337).iter().all(|u| !u.contains("/logs/")));
    assert_eq!(eravon_send::node::log_indexes_of(&g), vec![(31337, url.to_string())]);
    assert_eq!(refused(apply(&mut shell, Action::AddLogIndex { chain: "5".into(), url: url.into() })), "CHAIN_NOT_ADDED");
    assert_eq!(refused(apply(&mut shell, Action::AddLogIndex { chain: "31337".into(), url: "not a node".into() })), "SETTINGS_SHAPE");
    assert_eq!(refused(apply(&mut shell, Action::RemoveLogIndex { chain: "10".into(), url: url.into() })), "NOT_IN_LIST", "not listed on that chain: named as such, not as a malformed setting; victim: one who removes a node already gone and is sent to check how the address is written");
    assert_eq!(refused(apply(&mut shell, Action::RemoveLogIndex { chain: "31337".into(), url: "not a node".into() })), "SETTINGS_SHAPE", "an address that does not read is still a malformed setting");
    assert!(matches!(apply(&mut shell, Action::RemoveLogIndex { chain: "31337".into(), url: eravon_net::sayable(url) }), Applied::LogIndexRemoved { left: 0 }), "removed by the form the list shows; victim: one who copies the address the list says and cannot remove it");
    assert!(shell.settings.chain(31337).is_some_and(|c| c.log_indexes.is_empty() && c.nodes.len() == 2));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_old_home_on_a_preset_row_takes_its_log_index_node_on_opening_and_one_removed_stays_removed() {
    if super::alone_in(module_path!(), "an_old_home_on_a_preset_row_takes_its_log_index_node_on_opening_and_one_removed_stays_removed") {
        return;
    }
    vault_open();
    let dir = std::env::temp_dir().join(format!("eravon-chains-old-index-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let row = app::deploy::named("mainnet").expect("the mainnet row");
    let (own, public) = (dir.join("own"), dir.join("public"));
    for (at, nodes) in [(&dir, vec![row.nodes[0].to_string()]), (&own, vec!["http://127.0.0.1:9".to_string()]), (&public, vec!["https://own.example".to_string()])] {
        let h = app::home::Home::open_or_create(at).expect("a home");
        let mut s = app::settings::Settings::read(&h).expect("reads");
        let logic: [u8; 20] = eravon::hexfmt::decode(eravon_literals::constants::STANDARD_TABLE.logic).and_then(|b| b.try_into().ok()).expect("an address");
        s.chains = vec![Chain { nodes, ..Chain::new(row.chain_id, Standing::Write, logic, row.from_block) }];
        s.write(&h).expect("a home written before log index nodes");
    }
    let indexes = |shell: &app::shell::Shell| shell.settings.chain(row.chain_id).map(|c| c.log_indexes.clone()).unwrap_or_default();
    let shell = opened_test_home(&dir);
    assert_eq!(indexes(&shell), vec![row.log_indexes[0].to_string()], "opened, the old home takes the row's log index node; victim: one whose wide log reads the public nodes refuse");
    assert_eq!(shell.settings.chain(row.chain_id).map(|c| c.nodes.clone()), Some(vec![row.nodes[0].to_string()]), "its public nodes as they were");
    let on_disk = app::settings::Settings::read(shell.home.as_ref().expect("a home")).expect("reads");
    assert_eq!(on_disk.chain(row.chain_id).map(|c| c.log_indexes.clone()), Some(vec![row.log_indexes[0].to_string()]), "kept on disk");
    drop(shell);
    let mut shell = opened_test_home(&dir);
    assert_eq!(indexes(&shell), vec![row.log_indexes[0].to_string()], "taken once");
    let read = |shell: &app::shell::Shell| app::chainx::log_indexes_of(&shell.settings).into_iter().map(|(_, u)| u).collect::<Vec<_>>();
    assert_eq!(read(&shell), vec![row.log_indexes[0].to_string()], "read while the chain reads a public node");
    let put = |shell: &mut app::shell::Shell, nodes: Vec<String>| shell.commit_settings(|s| if let Some(c) = s.chain_mut(row.chain_id) { c.nodes = nodes }).expect("saved");
    put(&mut shell, vec!["http://127.0.0.1:9".into()]);
    assert!(read(&shell).is_empty(), "the public nodes all the owner's: the seeded log index node is not read; victim: one on a fork whose own anchors would read as not on chain");
    assert_eq!(indexes(&shell), vec![row.log_indexes[0].to_string()], "and still listed");
    let hand = "http://127.0.0.1:11/logs";
    assert!(matches!(apply(&mut shell, Action::AddLogIndex { chain: row.chain_id.to_string(), url: hand.into() }), Applied::LogIndexAdded { added: true, .. }));
    assert_eq!(read(&shell), vec![hand.to_string()], "one added by hand is read");
    assert!(matches!(apply(&mut shell, Action::RemoveLogIndex { chain: row.chain_id.to_string(), url: hand.into() }), Applied::LogIndexRemoved { left: 1 }));
    put(&mut shell, vec![row.nodes[0].to_string()]);
    assert_eq!(read(&shell), vec![row.log_indexes[0].to_string()], "a public node put back: read again");
    assert!(matches!(apply(&mut shell, Action::RemoveLogIndex { chain: row.chain_id.to_string(), url: row.log_indexes[0].into() }), Applied::LogIndexRemoved { left: 0 }));
    drop(shell);
    let shell = opened_test_home(&dir);
    assert!(indexes(&shell).is_empty(), "one the owner removed is not put back at the next opening; victim: one whose removal is undone each time");
    drop(shell);
    let shell = opened_test_home(&own);
    assert!(indexes(&shell).is_empty(), "a home reading through nodes on this machine alone takes none; victim: one on a local fork whose logs would come from the real chain");
    drop(shell);
    let mut shell = opened_test_home(&public);
    assert_eq!(indexes(&shell), vec![row.log_indexes[0].to_string()], "a home reading a known chain through its own public node takes it too; victim: one whose node refuses a wide log read");
    assert!(matches!(apply(&mut shell, Action::RemoveLogIndex { chain: row.chain_id.to_string(), url: row.log_indexes[0].into() }), Applied::LogIndexRemoved { left: 0 }));
    drop(shell);
    let shell = opened_test_home(&public);
    assert!(indexes(&shell).is_empty(), "and one removed there stays removed");
    drop(shell);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_test_home_adds_a_custom_chain_and_still_no_main_network() {
    if super::alone_in(module_path!(), "a_test_home_adds_a_custom_chain_and_still_no_main_network") {
        return;
    }
    vault_open();
    let dir = std::env::temp_dir().join(format!("eravon-chains-test-add-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    {
        let h = app::home::Home::open_or_create(&dir).expect("a home");
        let mut s = app::settings::Settings::read(&h).expect("reads");
        eravon_vault::chains::lay_factory(&mut s, true);
        s.write(&h).expect("a test home written");
    }
    let mut shell = opened_test_home(&dir);
    assert!(shell.settings.test_mode());
    let main = eravon_vault::chains::of_preset_cells(&eravon_literals::constants::NETWORK_MAINNET);
    assert_eq!(refused(apply(&mut shell, Action::AddChain { cells: main })), "TEST_MODE_FIXED", "a main network stays out of a test home");
    let mut cells = eravon_vault::chains::blank_cells();
    cells[eravon_vault::chains::CELL_NAME] = "rehearsal".into();
    cells[eravon_vault::chains::CELL_CHAIN] = "4242".into();
    cells[eravon_vault::chains::CELL_FROM] = "0".into();
    cells[eravon_vault::chains::CELL_NODES] = "http://127.0.0.1:9".into();
    cells[eravon_vault::chains::CELL_TOKEN] = format!("0x{}", "22".repeat(20));
    let added = apply(&mut shell, Action::AddChain { cells });
    assert!(!matches!(&added, Applied::Trouble(f) if f.said().starts_with("TEST_MODE_FIXED")), "victim: one testing on a chain beside the preset test chains, refused for test mode: {added:?}");
    assert!(matches!(added, Applied::Started(app::task::Kind::ChainCheck)), "the custom chain goes to its contract check as in an ordinary home");
    let _ = std::fs::remove_dir_all(&dir);
}

const OWN_PUBLIC: &str = "https://own.example";

fn index_cells(nodes: &str, index: Option<&str>) -> (eravon_literals::constants::Network, Vec<String>) {
    use app::chainpages as cp;
    let row = eravon_literals::constants::NETWORK_MAINNET;
    let mut cells = eravon_vault::chains::of_preset_cells(&row);
    cells[cp::NODES] = nodes.to_string();
    cells[cp::INDEXES] = index.map_or_else(|| app::own::index_prefilled(&cells), str::to_string);
    (row, cells)
}

#[test]
fn the_add_network_card_shows_the_log_index_filled_in_follows_the_nodes_typed_and_leaves_one_cleared_alone() {
    use app::chainpages as cp;
    use app::lang::{t, Key};
    use app::window::Walk;
    let (shell, dir) = shell_with_home("index-card");
    let (row, mut cells) = index_cells(OWN_PUBLIC, None);
    let given = row.log_indexes[0].to_string();
    cells[cp::CHAIN] = "12345".into();
    cells[cp::INDEXES] = app::own::index_prefilled(&cells);
    assert!(cells[cp::INDEXES].is_empty(), "a chain off the table has none to fill in");
    let retype = |from: &str, to: &str| Walk::Retype(from.to_string(), to.to_string());
    let ctx = eravon_ui::egui::Context::default();
    eravon_ui::skin::dress(&ctx);
    let steps = [
        Walk::Press(t(Key::ChainAddNetwork).to_string()),
        Walk::Press(t(Key::SetTokensCustom).to_string()),
        Walk::Cells(cells),
        retype("12345", &row.chain_id.to_string()),
        retype(OWN_PUBLIC, "http://127.0.0.1:8545"),
        retype("http://127.0.0.1:8545", "https://two.example"),
        retype(&given, ""),
        retype("https://two.example", "https://three.example"),
    ];
    let (_, said) = app::window::probe_walk(&ctx, shell, app::nav::Place::Settings(app::nav::Section::Network), &steps, 1100.0, 900.0);
    let shows = |i: usize| said[i].contains(&given);
    let has = |i: usize, w: &str| said[i].iter().any(|x| x == w);
    assert!(shows(0) && has(0, t(Key::NetLogIndexTitle)), "a preset opens with its log index in sight: {:?}", said[0]);
    assert!(!shows(2), "a chain off the table shows none");
    assert!(has(3, &row.chain_id.to_string()) && shows(3), "the chain id of a known chain typed fills it in; victim: one never told a log index is used: {:?}", said[3]);
    assert!(has(4, "http://127.0.0.1:8545") && !shows(4), "nodes on this machine alone take it away: {:?}", said[4]);
    assert!(has(5, "https://two.example") && shows(5), "a public node brings it back");
    assert!(!shows(6), "it can be cleared");
    assert!(has(7, "https://three.example") && !shows(7), "one cleared is not filled in again by the next edit; victim: one who cleared it and finds it kept: {:?}", said[7]);
    let _ = std::fs::remove_dir_all(&dir);
}
