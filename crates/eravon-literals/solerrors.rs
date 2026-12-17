use std::path::{Path, PathBuf};

pub fn sol_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{} reads: {e}", dir.display()))
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "sol"))
        .collect();
    files.sort();
    files
}

pub struct Declared {
    pub contract: String,
    pub name: String,
    pub sig: String,
}

pub fn errors(sources: &[(String, String)]) -> Vec<Declared> {
    let mut out = Vec::new();
    for (_, text) in sources {
        let plain = crate::solsrc::blank(text);
        let mut contract = String::new();
        let words: Vec<&str> = plain.split(|c: char| c.is_whitespace()).filter(|w| !w.is_empty()).collect();
        let mut i = 0;
        while i < words.len() {
            if matches!(words[i], "contract" | "library" | "interface") && i + 1 < words.len() {
                contract = words[i + 1].trim_end_matches('{').to_string();
            }
            i += 1;
        }
        let mut rest = plain.as_str();
        let mut current = String::new();
        while let Some(at) = rest.find("error ") {
            let before = &rest[..at];
            for w in before.split(|c: char| c.is_whitespace()).collect::<Vec<_>>().windows(2) {
                if matches!(w[0], "contract" | "library" | "interface") {
                    current = w[1].trim_end_matches('{').to_string();
                }
            }
            let starts_word = before.chars().last().is_none_or(|c| c.is_whitespace() || c == ';' || c == '{' || c == '}');
            let tail = &rest[at + "error ".len()..];
            rest = tail;
            if !starts_word {
                continue;
            }
            let Some(open) = tail.find('(') else { continue };
            let name = tail[..open].trim();
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            let Some(close) = tail[open..].find(')') else { continue };
            if !tail[open + close + 1..].trim_start().starts_with(';') {
                continue;
            }
            let params: Vec<String> = tail[open + 1..open + close]
                .split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(|p| canonical(p.split_whitespace().next().unwrap_or_default()))
                .collect();
            let owner = if current.is_empty() { contract.clone() } else { current.clone() };
            out.push(Declared { contract: owner, name: name.to_string(), sig: format!("{name}({})", params.join(",")) });
        }
    }
    out
}

fn canonical(t: &str) -> String {
    match t {
        "uint" => "uint256".into(),
        "int" => "int256".into(),
        x => x.to_string(),
    }
}

pub fn group_rows(group: &str, sources: &[(String, String)]) -> (Vec<(String, String, String)>, Vec<(String, usize)>) {
    let mut seen: Vec<(String, String)> = Vec::new();
    let mut rows = Vec::new();
    let mut counts: Vec<(String, usize)> = Vec::new();
    for it in errors(sources) {
        let label = format!("{group}:{}", it.contract);
        match counts.iter_mut().find(|(l, _)| *l == label) {
            Some((_, n)) => *n += 1,
            None => counts.push((label.clone(), 1)),
        }
        if seen.contains(&(label.clone(), it.sig.clone())) {
            continue;
        }
        seen.push((label.clone(), it.sig.clone()));
        rows.push((label, it.name, it.sig));
    }
    (rows, counts)
}

pub fn kept_form(rows: &[(String, String, String)], counts: &[(String, usize)]) -> String {
    let mut out = String::new();
    for (l, n, s) in rows {
        out.push_str(&format!("E\t{l}\t{n}\t{s}\n"));
    }
    for (l, n) in counts {
        out.push_str(&format!("D\t{l}\t{n}\n"));
    }
    out
}

pub fn read_kept(text: &str) -> (Vec<(String, String, String)>, Vec<(String, usize)>) {
    let mut rows = Vec::new();
    let mut counts = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f.as_slice() {
            ["E", l, n, s] => rows.push((l.to_string(), n.to_string(), s.to_string())),
            ["D", l, n] => counts.push((l.to_string(), n.parse().unwrap_or(0))),
            _ => {}
        }
    }
    (rows, counts)
}
