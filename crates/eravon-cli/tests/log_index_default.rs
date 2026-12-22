use eravon_chain::table::Indexes;
use eravon_cli::shared::Flags;

fn flags(v: &[&str]) -> Flags {
    Flags::read(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>()).expect("flags")
}

fn known() -> (u64, String) {
    let n = eravon_literals::constants::PRESETS.iter().find(|n| !n.log_indexes.is_empty()).expect("a known chain with a log index");
    (n.chain_id, n.log_indexes[0].to_string())
}

const PUBLIC: &str = "https://own.example/v1";

fn reads(table: &eravon_chain::endpoints::Table, chain: u64) -> Vec<String> {
    let _a = eravon_chain::action::open(None);
    eravon_chain::action::read_logs_at(eravon_chain::action::LogIndexes { nodes: table.indexes.nodes.clone(), seeded: table.indexes.seeded.clone(), open: std::sync::Arc::new(|_| None) });
    let places: Vec<String> = table.list.iter().map(|n| eravon_chain::endpoints::place_of(n)).collect();
    eravon_chain::action::log_indexes_of(chain, &places.join(" "))
}

#[test]
fn a_command_given_nodes_alone_reads_logs_from_the_chains_own_log_index() {
    let (chain, preset) = known();
    let on = chain.to_string();
    let terms = |more: &[&str]| eravon_cli::deskops::terms::wire(&flags(&[&["--chain", on.as_str()], more].concat()), chain).expect("a wire").1;
    assert_eq!(reads(&terms(&["--endpoint", PUBLIC]), chain), vec![preset.clone()], "victim: a third party taking an order's terms from a node, eighty pages of logs from the chain's first block");
    let file = std::env::temp_dir().join(format!("eravon-index-table-{}.json", std::process::id()));
    std::fs::write(&file, format!(r#"{{"endpoints":["{PUBLIC}"],"v":"{}"}}"#, eravon_chain::table::V_TABLE)).expect("a table file");
    let by_file = eravon_chain::table::Table::open(chain, &std::fs::read(&file).expect("reads")).map(|t| reads(&t, chain));
    assert_eq!(by_file, Ok(vec![preset.clone()]));
    let _ = std::fs::remove_file(&file);
    let mine = "http://127.0.0.1:9/logs";
    assert_eq!(reads(&terms(&["--endpoint", PUBLIC, "--log-index", mine]), chain), vec![preset.clone(), mine.to_string()], "one given by hand is read beside it");
    assert_eq!(reads(&terms(&["--endpoint", "http://127.0.0.1:8545"]), chain), Vec::<String>::new(), "victim: one on a local fork whose logs would come from the real chain");
    assert_eq!(reads(&terms(&["--endpoint", "http://127.0.0.1:8545", "--log-index", mine]), chain), vec![mine.to_string()]);
    let r = eravon_cli::vaultverbs::rotate::Reach::of(&flags(&["--endpoint", PUBLIC, "--chain", on.as_str()]), chain).expect("reads");
    let none = std::env::temp_dir().join(format!("eravon-index-none-{}", std::process::id()));
    let w = eravon_cli::vaultverbs::rotate::wire_on(&r, none.to_str().expect("text"), &format!("0x{}", "11".repeat(20)), chain).expect("a wire").expect("nodes were given");
    assert_eq!(reads(&w.table, chain), vec![preset]);
}

#[test]
fn a_chain_no_one_presets_has_no_log_index_of_its_own() {
    assert_eq!(Indexes::preset(31_337), Indexes::default());
}

fn sources(at: &std::path::Path, out: &mut Vec<(String, String)>) {
    for e in std::fs::read_dir(at).expect("a folder reads").flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n != "tests") {
                sources(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "rs") {
            let text = std::fs::read_to_string(&p).expect("a source reads");
            let product = text.split("#[cfg(test)]\nmod ").next().unwrap_or_default().to_string();
            out.push((p.to_string_lossy().replace('\\', "/"), product));
        }
    }
}

#[test]
fn which_log_index_a_chain_uses_is_decided_in_one_place() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates");
    let mut all = Vec::new();
    for c in std::fs::read_dir(crates).expect("the crates read").flatten().filter(|c| c.path().join("src").is_dir()) {
        sources(&c.path().join("src"), &mut all);
    }
    assert!(all.len() > 200, "{}", all.len());
    let mut from_the_home = 0;
    let mut otherwise: Vec<String> = Vec::new();
    for (p, text) in &all {
        for part in text.split(".with_indexes(").skip(1) {
            match part.starts_with("eravon_vault::store::indexes(") {
                true => from_the_home += 1,
                false => otherwise.push(p.rsplit("/crates/").next().unwrap_or_default().to_string()),
            }
        }
    }
    otherwise.sort();
    assert!(from_the_home >= 8, "{from_the_home}");
    assert_eq!(otherwise, ["app/src/house/lookout.rs", "eravon-vault/src/store.rs"], "a table takes the chain's preset log index as it is made, or the home's own list; victim: whoever runs the next command that decides for itself and forgets it, waiting while the public nodes are read from the chain's first block");
    let made: Vec<&String> = all.iter().filter(|(p, t)| !p.ends_with("eravon-chain/src/table.rs") && (t.contains("Indexes::given(") || t.contains("indexes: Indexes"))).map(|(p, _)| p).collect();
    assert!(made.is_empty(), "{made:?}");
}
