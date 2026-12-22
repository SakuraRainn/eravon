use std::path::{Path, PathBuf};

const RAW: [&str; 3] = ["\"eth_getLogs\"", "M_GET_LOGS", "logs_rest"];

fn product(at: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            product(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") && !p.file_name().is_some_and(|n| n.to_string_lossy().ends_with("tests.rs")) {
            out.push(p);
        }
    }
}

fn shipped(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find("#[cfg(test)]") {
        out.push_str(&rest[..i]);
        let after = &rest[i..];
        let brace = after.find('{');
        let semi = after.find(';');
        match (brace, semi) {
            (Some(b), Some(s)) if s < b => rest = &after[s + 1..],
            (Some(b), _) => {
                let mut depth = 0usize;
                let mut end = after.len();
                let (mut quoted, mut escaped) = (false, false);
                for (j, ch) in after[b..].char_indices() {
                    if quoted {
                        match (escaped, ch) {
                            (true, _) => escaped = false,
                            (false, '\\') => escaped = true,
                            (false, '"') => quoted = false,
                            _ => {}
                        }
                        continue;
                    }
                    match ch {
                        '"' => quoted = true,
                        '{' => depth += 1,
                        '}' => {
                            depth -= 1;
                            if depth == 0 {
                                end = b + j + 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                rest = &after[end..];
            }
            _ => rest = "",
        }
    }
    out.push_str(rest);
    out
}

#[test]
fn every_log_read_outside_the_chain_crate_goes_through_the_one_door_that_names_its_subject() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates folder").to_path_buf();
    let root = crates.parent().expect("the repository").to_path_buf();
    let family = std::fs::read_to_string(root.join("family-components.json")).expect("the family list reads");
    let mut files = Vec::new();
    for e in std::fs::read_dir(&crates).expect("the crates read").flatten() {
        let src = e.path().join("src");
        if src.is_dir() && e.file_name() != "eravon-chain" {
            product(&src, &mut files);
        }
    }
    assert!(files.len() > 100, "the walk found the product: {}", files.len());
    let raw: Vec<String> = files
        .iter()
        .filter(|p| !p.strip_prefix(&root).is_ok_and(|r| family.contains(&format!("\"{}\"", r.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")))))
        .flat_map(|p| {
            let body = shipped(&std::fs::read_to_string(p).unwrap_or_default());
            RAW.iter().filter(|r| body.contains(**r)).map(|r| format!("{} {r}", p.display())).collect::<Vec<_>>()
        })
        .collect();
    assert!(raw.is_empty(), "victim: anyone on a slow link; a log read that does not name its subject asks the whole book. Read logs through eravon_chain::read::logs_asked: {raw:#?}");
    let planted = shipped("fn f() { t.call(\"eth_getLogs\", &q); }\n#[cfg(test)]\nmod tests { fn g() { t.call(\"eth_getLogs\", &q); } }");
    assert!(RAW.iter().any(|r| planted.contains(r)), "a raw read planted in shipped code is seen");
    assert!(!shipped("#[cfg(test)]\nmod tests { fn g() { t.call(\"eth_getLogs\", &q); } }").contains("eth_getLogs"), "test code is left out");
}

#[test]
fn a_log_read_whose_subject_is_empty_is_refused_before_any_question() {
    use eravon_chain::read::{Deployed, LogAsk, Subject};
    use eravon_chain::seam::Upto;
    let t0 = format!("0x{}", "ab".repeat(32));
    let who = format!("0x{}{}", "0".repeat(24), "cd".repeat(20));
    let named = |topics: Vec<Vec<String>>, at: usize| LogAsk::named(None, topics, at, 0, Upto::Latest).rest();
    assert!(named(vec![vec![t0.clone()], vec![who.clone()]], 1).is_ok());
    for (topics, at) in [(vec![vec![t0.clone()]], 1), (vec![vec![t0.clone()], Vec::new()], 1), (vec![vec![t0.clone()], vec![String::new()]], 1), (vec![vec![t0.clone()], vec![who.clone()]], 0), (vec![vec![t0.clone()], vec![who.clone()]], 2)] {
        assert_eq!(named(topics.clone(), at).map_err(|e| e.name().to_string()), Err("E_CHAIN_USAGE".to_string()), "victim: anyone on a slow link; a read naming no subject at {at} is refused: {topics:?}");
    }
    let bare = LogAsk { addrs: Vec::new(), topics: vec![vec![t0.clone()]], subject: Subject::Instance(Deployed::Look), from: 0, to: Upto::Latest };
    assert_eq!(bare.rest().map_err(|e| e.name().to_string()), Err("E_CHAIN_USAGE".to_string()), "an instance read names its instance");
    assert!(LogAsk::instance("0x00000000000000000000000000000000000000c1", Deployed::Look, 0, Upto::Latest).rest().is_ok());
}
