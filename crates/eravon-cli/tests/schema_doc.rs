#[test]
fn every_column_home_stand_prints_is_in_the_key_table() {
    use eravon_cli::codes::Key;
    use eravon_store::mirror::{Mirror, Stand};
    let full = Stand {
        writable: false,
        holder: Some(eravon_store::writer::Words { pid: 7, since: 1, writer: "w".into() }),
        other: Some("m".into()),
        mark_unread: Some("x".into()),
        mirror: Some(Mirror { cut_at: 1, from: "f".into() }),
    };
    let known: Vec<&str> = Key::ALL.iter().map(|k| k.as_str()).collect();
    for (name, _) in full.rows() {
        assert!(known.contains(&name), "home-stand prints {name}, which codes::Key does not have");
    }
}

const UNDOCUMENTED: [&str; 0] = [];

fn section<'a>(doc: &'a str, head: &str, next: &str) -> &'a str {
    let at = doc.find(head).unwrap_or_else(|| panic!("the manual has no {head}"));
    let end = doc[at..].find(next).map_or(doc.len(), |e| at + e);
    &doc[at..end]
}

#[test]
fn every_verb_and_every_refusal_name_has_its_line_in_the_manual() {
    let doc = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../CLI-SCHEMA.md")).expect("the manual reads");
    let verbs = section(&doc, "## 5 ·", "## 6 ·");
    let missing_verbs: Vec<&str> = eravon_cli::verbs::VERBS
        .iter()
        .copied()
        .filter(|v| {
            let Some((seat, bare)) = v.split_once('-').filter(|(s, _)| *s == "seller" || *s == "buyer") else { return false };
            ![format!("`{seat}-{bare}`"), format!("`<seat>-{bare}`")].iter().any(|q| verbs.contains(q.as_str()))
        })
        .collect();
    assert!(missing_verbs.is_empty(), "victim: one who looks a verb up in the manual and does not find it: {missing_verbs:?}");
    let reasons = section(&doc, "## 4 ·", "## 5 ·");
    let lined = |n: &str| reasons.lines().any(|l| l.starts_with(&format!("- `{n}` ")));
    let mut names: Vec<&str> = eravon_cli::codes_own::Reason::ALL.iter().map(|r| r.as_str()).chain(eravon_cli::codes_own::desk_names()).chain(eravon_cli::codes_own::down_names().iter().copied()).collect();
    names.sort_unstable();
    names.dedup();
    let unlined: Vec<&str> = names.iter().copied().filter(|n| !lined(n) && !UNDOCUMENTED.contains(n)).collect();
    assert!(unlined.is_empty(), "a refusal name has its line in section 4 of the manual: {unlined:?}");
    let stale: Vec<&str> = UNDOCUMENTED.iter().copied().filter(|n| lined(n) || !names.contains(n)).collect();
    assert!(stale.is_empty(), "the list of names still missing from the manual only shrinks: take these out: {stale:?}");
}
