use app::chainpages as cp;

fn home_of(registry: &str, id: &str) -> Vec<String> {
    let at = registry.find(&format!("\"id\": \"{id}\"")).unwrap_or_else(|| panic!("the {id} component"));
    let home = &registry[at..];
    let home = &home[home.find("\"home\"").expect("its home")..];
    let home = &home[..home.find(']').expect("its home's end")];
    home.split('"').filter(|x| x.ends_with(".rs") && x.contains("/src/")).map(str::to_string).collect()
}

#[test]
fn the_chain_pages_files_carry_no_content_of_this_product() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let registry = std::fs::read_to_string(root.join("family-components.json")).expect("the component registry");
    let files = home_of(&registry, "chain-pages");
    for f in ["crates/app/src/chainpages.rs", "crates/app/src/window/chainpages.rs", "crates/eravon-send/src/fingerprint.rs", "crates/eravon-literals/src/factory.rs"] {
        assert!(files.iter().any(|x| x == f), "{f} is in the piece's home: {files:?}");
    }
    const NAMES: [&str; 13] = ["ground::Chain", "Standing", "own::Contract", "Contract::", "Known::", "Action::", "deploy::", "readnets::", "eravon/2", "Sepolia", "sepolia", "Optimism", "Ethereum"];
    for f in &files {
        let code = super::code_only(&std::fs::read_to_string(root.join(f)).unwrap_or_else(|_| panic!("{f} reads")));
        for name in NAMES {
            assert!(!code.contains(name), "{f} names `{name}`");
        }
    }
}

#[test]
fn a_judgement_stands_only_over_the_very_cells_it_judged() {
    let cells = cp::blank(&["0xaa".to_string(), "0xbb".to_string()]);
    assert_eq!(cells.len(), cp::CONTRACTS + 2, "the fixed cells and one per contract");
    let j = cp::Judged { cells: cells.clone(), each: vec![true, false] };
    assert!(j.stands(&cells), "the same cells");
    for i in 0..cells.len() {
        let mut edited = cells.clone();
        edited[i].push('1');
        assert!(!j.stands(&edited), "cell {i} edited: the judgement no longer stands");
    }
}

#[test]
fn each_check_runs_once_in_order_and_the_failed_make_one_sentence() {
    let mut ran = Vec::new();
    let got = cp::each(&[3u8, 1, 2], |k| {
        ran.push(k);
        k * 10
    });
    assert_eq!(ran, vec![3, 1, 2], "each in the order given, once");
    assert_eq!(got, vec![(3, 30), (1, 10), (2, 20)]);
    assert_eq!(cp::said(&[]), None, "nothing failed, nothing said");
    assert_eq!(cp::said(&[("A".into(), "x".into()), ("C".into(), "z".into())]).as_deref(), Some("A: x \u{b7} C: z"), "one sentence, each failed one by name");
    assert!(!cp::may_next(true, false), "a failure over these cells holds the next step");
    assert!(!cp::may_next(false, true), "a check under way holds it");
    assert!(cp::may_next(false, false));
}

#[test]
fn the_count_online_takes_only_chains_read_and_up() {
    let read = |c: u64| match c {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    };
    let o = cp::Online::of(&[1, 2, 3], read);
    assert_eq!((o.chains, o.read, o.up, o.all()), (3, 2, 1, false), "a chain not read is neither read nor counted up");
    assert_eq!(cp::Online::of(&[3], read).read, 0, "nothing read yet");
    assert!(cp::Online::of(&[1], read).all());
    assert!(!cp::Online::of(&[], read).all(), "no chain is not all online");
    assert_eq!(cp::order(vec![(7, 2u8), (5, 0), (6, 1), (8, 2)], |c| c.1), vec![(5, 0), (6, 1), (7, 2), (8, 2)], "ranked, and kept in their order within a rank");
}

fn r39_author(tag: &str) -> (app::shell::Shell, std::path::PathBuf) {
    let at = std::env::temp_dir().join(format!("eravon-r39-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    std::fs::create_dir_all(&at).expect("a scratch folder");
    super::vault_open();
    let ctx = eravon_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(eravon_ui::skin::dress(&ctx));
    super::seated(&mut shell, &at.join("author"));
    assert!(matches!(app::action::apply(&mut shell, app::action::Action::OpenHome { root: at.join("author").display().to_string() }), app::action::Applied::Homed { .. }));
    (shell, at)
}

#[test]
fn each_chain_shows_its_own_gas_and_the_writing_chain_the_reading_the_sync_shows() {
    if super::alone_in(module_path!(), "each_chain_shows_its_own_gas_and_the_writing_chain_the_reading_the_sync_shows") {
        return;
    }
    use eravon_seal::ground::{Chain, Standing};
    let (mut s, _) = r39_author("gas");
    s.settings.put_chain(Chain::new(10, Standing::Watch, [0x11; 20], 0));
    s.settings.put_chain(Chain::new(777_777, Standing::Watch, [0x22; 20], 0));
    s.settings.put_chain(Chain::new(8453, Standing::Watch, [0x33; 20], 0));
    let who = s.anchor.expect("a signing key");
    s.chain_gas.landed(app::key::Address([0x99; 20]), 8453, app::chainpages::Gas::Held(7));
    s.chain_gas.landed(who, 1, app::chainpages::Gas::Held(0));
    s.chain_gas.landed(who, 10, app::chainpages::Gas::Held(0));
    s.chain_gas.landed(who, 777_777, app::chainpages::Gas::Held(1_500_000_000_000_000_000));
    s.chain_gas.landed(who, 8453, app::chainpages::Gas::Failed("refused".into()));
    let chains = s.settings.chains.len();
    let ctx = eravon_ui::egui::Context::default();
    let _ = eravon_ui::skin::dress(&ctx);
    let place = app::nav::Place::Settings(app::nav::Section::Network);
    let (s, g) = app::window::probe_face(&ctx, s, place, 1180.0, 4000.0);
    let texts: Vec<&str> = g.texts.iter().map(String::as_str).collect();
    assert_eq!(texts.iter().filter(|x| **x == app::lang::t(app::lang::Key::IdGas)).count(), chains, "one gas row on each chain: {texts:?}");
    assert!(texts.iter().any(|x| x.starts_with('0') && x.ends_with(" ETH")), "a preset chain with none says 0 in ETH: {texts:?}");
    assert!(texts.iter().any(|x| x.starts_with("1.5") && !x.contains("ETH")), "a chain added by hand: the bare number: {texts:?}");
    assert!(texts.iter().any(|x| *x == app::lang::fill1(app::lang::Key::SetReadFailedNow, "refused")), "a read that failed says why, and another key's reading on that chain is not this key's: {texts:?}");
    let mut s = s;
    s.anchor = None;
    let (_, g) = app::window::probe_face(&ctx, s, place, 1180.0, 4000.0);
    assert!(!g.texts.iter().any(|x| x == app::lang::t(app::lang::Key::IdGas)), "no key to pay gas: no gas row");
}

#[test]
fn a_chain_with_only_rest_rows_is_read_for_gas_through_the_table_its_contracts_are_read_through() {
    if super::alone_in(module_path!(), "a_chain_with_only_rest_rows_is_read_for_gas_through_the_table_its_contracts_are_read_through") {
        return;
    }
    use eravon_seal::ground::{Chain, Standing};
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let (mut s, _) = r39_author("rest-gas");
    s.settings.put_chain(Chain::new(777_777, Standing::Watch, [0x22; 20], 0));
    let added = app::action::apply(&mut s, app::action::Action::AddRest { chain: "777777".into(), base: "https://127.0.0.1:1/v2/api".into(), key: app::secret::Secret::of("r39-rest-gas") });
    assert!(matches!(added, app::action::Applied::RestAdded { .. }), "{added:?}");
    let no_nodes = app::lang::t(app::lang::Key::FaultWhatNoEndpoint).to_string();
    for on in [true, false] {
        s.commit_settings(|x| x.rest_on = on).expect("the REST switch");
        let _ = s.drain();
        assert!(matches!(app::action::apply(&mut s, app::action::Action::ReadChainGas), app::action::Applied::Started(app::task::Kind::ChainGas)));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while s.tasks.in_flight(app::task::Kind::ChainGas) && std::time::Instant::now() < deadline {
            let _ = s.drain();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let _ = s.drain();
        let got = s.chain_gas.each.iter().find(|(c, _)| *c == 777_777).map(|(_, g)| g.clone());
        let Some(app::chainpages::Gas::Failed(why)) = got else { panic!("REST {on}: the row says it was not read: {got:?}") };
        assert_eq!(why.spoken() == no_nodes, !on, "REST {on}: nodes unset is said only when the chain has no node in the table its contracts are read through: {why:?}");
    }
}

#[test]
fn a_gas_read_begun_before_a_chain_was_voided_does_not_write_that_chain_back() {
    let who = app::key::Address([0x99; 20]);
    let mut g = app::chainpages::GasReads::default();
    let before = g.begin();
    g.void(10);
    g.landed_in(who, 10, app::chainpages::Gas::Held(1), before);
    g.landed_in(who, 777_777, app::chainpages::Gas::Held(2), before);
    assert_eq!(g.of(10, &who), None, "begun before the void: not written back");
    assert_eq!(g.of(777_777, &who), Some(&app::chainpages::Gas::Held(2)), "another chain's cell from the same read lands");
    assert!(g.owed_since(before, None), "that read owes another");
    assert!(!g.owed_since(before, Some(10)), "a void of the writing chain owes no gas read");
    let after = g.begin();
    assert!(!g.owed_since(after, None), "a read begun after the void owes none");
    g.landed_in(who, 10, app::chainpages::Gas::Held(3), after);
    assert_eq!(g.of(10, &who), Some(&app::chainpages::Gas::Held(3)), "begun after the void: lands");
    g.clear();
    assert_eq!(g.begin(), after + 1, "the turns keep counting across a clear");
}

#[test]
fn a_test_home_draws_both_its_chains_and_offers_no_removal_on_either() {
    if super::alone_in(module_path!(), "a_test_home_draws_both_its_chains_and_offers_no_removal_on_either") {
        return;
    }
    let (mut s, _) = r39_author("test-home");
    eravon_vault::chains::lay_factory(&mut s.settings, true);
    let ctx = eravon_ui::egui::Context::default();
    let _ = eravon_ui::skin::dress(&ctx);
    let (_, g) = app::window::probe_face(&ctx, s, app::nav::Place::Settings(app::nav::Section::Network), 1180.0, 4000.0);
    let texts: Vec<&str> = g.texts.iter().map(String::as_str).collect();
    assert_eq!(texts.iter().filter(|x| **x == app::lang::t(app::lang::Key::IdGas)).count(), 3, "victim: one whose test home shows fewer chains than the three it writes to: {texts:?}");
    assert!(!texts.contains(&app::lang::t(app::lang::Key::KitRemove)), "a test home's preset chains are fixed: no removal offered: {texts:?}");
}
