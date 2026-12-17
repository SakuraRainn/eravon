#[path = "../eravon-standard/solsrc.rs"]
#[allow(dead_code)]
mod solsrc;
#[path = "solerrors.rs"]
#[allow(dead_code)]
mod solerrors;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

enum Group {
    Read(&'static str, Vec<PathBuf>),
    Kept(PathBuf),
}

fn main() {
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets the manifest dir"));
    let base = here.join("../../base");
    let mut groups: Vec<Group> = vec![
        Group::Read("eravon", solerrors::sol_files(&base.join("eravon-standard/src"))),
        Group::Read("galeed", vec![base.join("galeed-core/contracts/src/GaleedRegistry.sol"), base.join("galeed-core/contracts/src/GaleedRouter.sol"), base.join("galeed-core/contracts/src/GaleedSuccessionBook.sol")]),
        Group::Kept(here.join("chelek-errors.txt")),
    ];
    let past = here.join("../eravon-standard/past");
    println!("cargo:rerun-if-changed={}", past.display());
    let mut gens: Vec<PathBuf> = std::fs::read_dir(&past).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    gens.sort();
    for g in &gens {
        groups.push(Group::Read("past", solerrors::sol_files(&g.join("src"))));
    }
    println!("cargo:rerun-if-changed=../eravon-standard/solsrc.rs");
    println!("cargo:rerun-if-changed=solerrors.rs");
    let mut out = String::from("pub const ERRORS: &[(&str, &str, &str)] = &[\n");
    let mut counts: Vec<(String, usize)> = Vec::new();
    let mut seen: Vec<(String, String)> = Vec::new();
    for g in &groups {
        let (rows, n) = match g {
            Group::Read(group, files) => {
                let sources: Vec<(String, String)> = files
                    .iter()
                    .map(|p| {
                        println!("cargo:rerun-if-changed={}", p.display());
                        (p.display().to_string(), std::fs::read_to_string(p).unwrap_or_else(|e| panic!("{} reads: {e}", p.display())))
                    })
                    .collect();
                solerrors::group_rows(group, &sources)
            }
            Group::Kept(at) => {
                println!("cargo:rerun-if-changed={}", at.display());
                solerrors::read_kept(&std::fs::read_to_string(at).unwrap_or_else(|e| panic!("{} reads: {e}", at.display())))
            }
        };
        for (label, name, sig) in rows {
            if seen.contains(&(label.clone(), sig.clone())) {
                continue;
            }
            writeln!(out, "    ({label:?}, {name:?}, {sig:?}),").expect("writes");
            seen.push((label, sig));
        }
        for (l, k) in n {
            match counts.iter_mut().find(|(x, _)| *x == l) {
                Some((_, m)) => *m += k,
                None => counts.push((l, k)),
            }
        }
    }
    out.push_str("];\n\npub const DECLARED: &[(&str, usize)] = &[\n");
    for (l, n) in &counts {
        writeln!(out, "    ({l:?}, {n}),").expect("writes");
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("contract_errors.rs");
    std::fs::write(&dest, out).unwrap_or_else(|e| panic!("{} writes: {e}", dest.display()));
}
