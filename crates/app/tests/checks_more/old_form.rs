use super::vault_open;
use app::action::{apply, Action, Applied};
use eravon_literals::constants::{factory_of, NETWORK_MAINNET, NETWORK_SEPOLIA};
use eravon_seal::ground::Standing;

const ETHERSCAN: &str = "https://api.etherscan.io/v2/api";

fn fresh(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("eravon-old-form-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn released_endpoints() -> Vec<String> {
    let mut out = Vec::new();
    for n in [NETWORK_MAINNET, NETWORK_SEPOLIA] {
        out.extend(factory_of(&n).iter().map(|u| format!("{}={u}", n.chain_id)));
    }
    out
}

fn released_file(chain: Option<u64>, endpoints: Option<&[String]>, rest: &[&str]) -> String {
    let mut members = vec!["\"capBytes\":4294967296".to_string()];
    if let Some(c) = chain {
        members.push(format!("\"chainId\":{c}"));
    }
    if let Some(e) = endpoints {
        members.push(format!("\"endpoints\":[{}]", e.iter().map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(",")));
    }
    if !rest.is_empty() {
        members.push(format!("\"restApis\":[{}]", rest.iter().map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(",")));
    }
    members.push("\"role\":\"author\"".to_string());
    format!("{{{}}}", members.join(","))
}

fn lay(dir: &std::path::Path, text: &str) -> app::home::Home {
    let home = app::home::Home::open_or_create(dir).expect("a home");
    app::local::put(&home.dir(app::home::Slot::Settings), app::settings::FILE, app::local::Doc::Settings, text.as_bytes()).expect("the released settings laid");
    home
}

fn plain(home: &app::home::Home) -> Vec<u8> {
    app::local::read(&home.dir(app::home::Slot::Settings).join(app::settings::FILE), app::local::Doc::Settings).expect("opens").expect("written")
}

fn shape(s: &app::settings::Settings) -> Vec<(u64, Standing, [u8; 20], u64, Vec<String>, Vec<String>)> {
    s.chains.iter().map(|c| (c.chain_id, c.standing, c.registry, c.from_block, c.nodes.clone(), c.rest.clone())).collect()
}

fn standard() -> [u8; 20] {
    eravon::hexfmt::decode(eravon_literals::constants::STANDARD_TABLE.logic).and_then(|b| <[u8; 20]>::try_from(b.as_slice()).ok()).expect("the standard contract's address")
}

fn factory(n: &eravon_literals::constants::Network) -> Vec<String> {
    factory_of(n).iter().map(|u| (*u).to_string()).collect()
}

#[test]
fn a_released_home_reads_as_its_one_chain_with_its_own_nodes_and_its_rest_rows() {
    vault_open();
    for n in [NETWORK_MAINNET, NETWORK_SEPOLIA] {
        let chain = n.chain_id;
        let dir = fresh(&format!("read-{chain}"));
        let home = lay(&dir, &released_file(Some(chain), Some(&released_endpoints()), &[ETHERSCAN]));
        let s = app::settings::Settings::read(&home).expect("reads");
        assert_eq!(shape(&s), vec![(chain, Standing::Earlier, standard(), n.lowest_block(), factory(&n), vec![ETHERSCAN.to_string()])], "{}: the home's chain, the other network's nodes left behind", n.name);
        assert!(s.old_form, "{}: marked to be written once", n.name);
        assert_eq!(s.chains[0].name, None, "{}: the chain's name comes from its id", n.name);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_released_home_with_no_nodes_reads_none_and_one_with_no_or_an_unknown_chain_reads_mainnet() {
    vault_open();
    let dir = fresh("edges");
    let main = NETWORK_MAINNET;
    let home = lay(&dir, &released_file(Some(1), None, &[]));
    assert_eq!(shape(&app::settings::Settings::read(&home).expect("reads")), vec![(1, Standing::Earlier, standard(), main.lowest_block(), Vec::new(), Vec::new())], "nodes cleared by hand stay cleared: no factory node is put back");
    let home = lay(&dir, &released_file(None, Some(&released_endpoints()), &[]));
    assert_eq!(app::settings::Settings::read(&home).expect("reads").chains.iter().map(|c| (c.chain_id, c.nodes.clone())).collect::<Vec<_>>(), vec![(1, factory(&main))], "no chain id: mainnet, as the release read it");
    let odd = vec!["5=https://five.example".to_string(), "1=https://one.example".to_string(), "1=https://one.example".to_string()];
    let home = lay(&dir, &released_file(Some(5), Some(&odd), &[]));
    assert_eq!(app::settings::Settings::read(&home).expect("reads").chains.iter().map(|c| (c.chain_id, c.nodes.clone())).collect::<Vec<_>>(), vec![(1, vec!["https://one.example".to_string()])], "a chain id no network has: mainnet, its own nodes once each in their order");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_home_in_the_chain_set_form_is_read_as_written_and_a_home_with_no_file_reads_mainnet_bare() {
    vault_open();
    let dir = fresh("new");
    let home = lay(&dir, r#"{"chains":[{"chainId":11155111,"fromBlock":3,"nodes":["https://s.example"],"registry":"0x1111111111111111111111111111111111111111","standing":"earlier"}],"chainId":1,"endpoints":["1=https://ignored.example"],"role":"author"}"#);
    let s = app::settings::Settings::read(&home).expect("reads");
    assert_eq!(shape(&s), vec![(11155111, Standing::Earlier, [0x11; 20], 3, vec!["https://s.example".to_string()], Vec::new())], "the chain set is read as it stands, the flat members not");
    assert!(!s.old_form);
    let bare = fresh("bare");
    let none = app::settings::Settings::read(&app::home::Home::open_or_create(&bare).expect("a home")).expect("reads");
    assert_eq!(shape(&none), vec![(1, Standing::Earlier, standard(), NETWORK_MAINNET.lowest_block(), Vec::new(), Vec::new())], "no file yet: the default network, no node");
    assert!(!none.old_form, "nothing to write back");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&bare);
}

#[test]
fn every_chain_the_home_makes_stands_as_earlier() {
    for n in [NETWORK_MAINNET, NETWORK_SEPOLIA] {
        assert_eq!(eravon_vault::store::factory_record(&n).standing, Standing::Earlier, "{}", n.name);
        let mut s = app::settings::Settings::default();
        eravon_vault::chains::lay(&mut s, eravon_vault::chains::Ground::On(n.chain_id), false);
        assert_eq!(s.chains.iter().map(|c| (c.chain_id, c.standing)).collect::<Vec<_>>(), vec![(n.chain_id, Standing::Earlier)], "{}: switched to", n.name);
    }
    let v = eravon::json::parse(br#"{"chainId":11155111}"#).ok().expect("json");
    assert_eq!(eravon_vault::store::chain_of_old_form(&v).standing, Standing::Earlier);
}

#[test]
fn the_homes_own_files_reach_no_writing_chain_port() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest = std::fs::read_to_string(root.join("family-components.json")).expect("the family manifest reads");
    let v = eravon::json::parse(manifest.as_bytes()).ok().expect("json");
    let mut homes: Vec<String> = Vec::new();
    for c in v.member("components").and_then(|x| x.as_arr()).expect("components") {
        for h in c.member("home").and_then(|x| x.as_arr()).expect("home") {
            homes.push(h.as_str().expect("a home is a path").to_string());
        }
    }
    let banned: Vec<String> = [["write", "_chain"], ["put_", "write"], ["drop_", "write"], ["can_", "anchor"], ["Standing::", "Write"]].iter().map(|p| p.concat()).collect();
    let mut stack = vec![root.join("crates")];
    let mut seen = 0;
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).expect("a folder reads").flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n != "target") {
                    stack.push(p);
                }
                continue;
            }
            if p.extension().and_then(|x| x.to_str()) != Some("rs") {
                continue;
            }
            let rel = p.strip_prefix(&root).expect("under the root").to_string_lossy().replace('\\', "/");
            if homes.contains(&rel) {
                continue;
            }
            seen += 1;
            let text = std::fs::read_to_string(&p).expect("a source reads");
            for b in &banned {
                assert!(!text.contains(b.as_str()), "{rel} reaches {b}: this product reads every chain by its id");
            }
        }
    }
    assert!(seen > 100, "the product's own files were walked: {seen}");
}

#[test]
fn a_released_home_opened_writable_is_written_once_in_the_chain_set_form_and_a_reader_writes_nothing() {
    if super::alone_in(module_path!(), "a_released_home_opened_writable_is_written_once_in_the_chain_set_form_and_a_reader_writes_nothing") {
        return;
    }
    vault_open();
    let dir = fresh("open");
    let home = lay(&dir, &released_file(Some(NETWORK_SEPOLIA.chain_id), Some(&released_endpoints()), &[ETHERSCAN]));
    let before = plain(&home);
    let ctx = eravon_ui::egui::Context::default();
    let mut shell = app::shell::Shell::boot(eravon_ui::skin::dress(&ctx));
    super::seated(&mut shell, &dir);
    let holder = app::lock::take(&home).expect("another writer holds the home");
    let mut reader = app::shell::Shell::boot(eravon_ui::skin::dress(&ctx));
    let opened = apply(&mut reader, Action::OpenHome { root: dir.display().to_string() });
    assert!(matches!(opened, Applied::Homed { mode: app::lock::Mode::Reader, .. }), "{opened:?}");
    assert_eq!(plain(&home), before, "a reader leaves the released file as it is");
    assert_eq!(reader.settings.chains.iter().map(|c| c.chain_id).collect::<Vec<_>>(), vec![NETWORK_SEPOLIA.chain_id], "and reads it as its chain in memory");
    drop(reader);
    drop(holder);
    let opened = apply(&mut shell, Action::OpenHome { root: dir.display().to_string() });
    assert!(matches!(opened, Applied::Homed { mode: app::lock::Mode::Writer, .. }), "{opened:?}");
    let after = String::from_utf8(plain(&home)).expect("utf-8");
    assert!(after.contains("\"chains\":[") && !after.contains("\"endpoints\""), "written in the chain-set form: {after}");
    let s = app::settings::Settings::read(&home).expect("reads");
    assert!(!s.old_form, "written once: the file reads in the new form");
    assert_eq!(shape(&s), vec![(NETWORK_SEPOLIA.chain_id, Standing::Earlier, standard(), NETWORK_SEPOLIA.lowest_block(), factory(&NETWORK_SEPOLIA), vec![ETHERSCAN.to_string()])], "the chain it was on, its nodes and its REST row");
    drop(shell);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_the_chains_module_adds_or_drops_a_chain_of_the_home() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let manifest = std::fs::read_to_string(root.join("family-components.json")).expect("the family manifest reads");
    let v = eravon::json::parse(manifest.as_bytes()).ok().expect("json");
    let mut homes: Vec<String> = Vec::new();
    for c in v.member("components").and_then(|x| x.as_arr()).expect("components") {
        for h in c.member("home").and_then(|x| x.as_arr()).expect("home") {
            homes.push(h.as_str().expect("a home is a path").to_string());
        }
    }
    let the_one = "crates/eravon-vault/src/chains.rs";
    let mut banned: Vec<String> = vec![["put_", "chain("].concat()];
    for who in ["s", "h", "to", "home", "settings", "set", "self.settings", "shell.settings"] {
        for op in [" = ", ".push(", ".retain(", ".remove(", ".clear(", ".insert(", ".truncate(", ".extend("] {
            banned.push(format!(" {who}.{}{op}", "chains"));
        }
    }
    let mut stack = vec![root.join("crates")];
    let mut seen = 0;
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).expect("a folder reads").flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n != "target") {
                    stack.push(p);
                }
                continue;
            }
            if p.extension().and_then(|x| x.to_str()) != Some("rs") {
                continue;
            }
            let rel = p.strip_prefix(&root).expect("under the root").to_string_lossy().replace('\\', "/");
            if homes.contains(&rel) || rel == the_one {
                continue;
            }
            seen += 1;
            let text = std::fs::read_to_string(&p).expect("a source reads");
            for b in &banned {
                assert!(!text.contains(b.as_str()), "{rel} changes the home's chain set with {b}: only {the_one} adds or drops a chain");
            }
        }
    }
    assert!(seen > 100, "the product's own files were walked: {seen}");
    assert!(std::fs::read_to_string(root.join(the_one)).expect("the chains module reads").contains("fn settle("), "the one writer keeps the home's own cells in step with the chain set");
}
