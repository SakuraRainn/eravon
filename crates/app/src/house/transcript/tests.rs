use super::*;
use eravon_recheck::report::{Item, Name};

fn corpus(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/dossier-corpus/dossiers").join(name)
}

fn scratch(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("eravon-transcript-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("scratch");
    d
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).expect("dir");
    for e in std::fs::read_dir(from).expect("read").flatten() {
        std::fs::copy(e.path(), to.join(e.file_name())).expect("copy");
    }
}

fn facts(lang: Lang, report: Option<Result<Vec<Item>, Said>>) -> Facts {
    Facts { lang, buyer: true, now: 1_790_000_000, chain: 1, report }
}

fn flat(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn usdc() -> String {
    eravon_vault::tokens::on_chain(&eravon_vault::tokens::factory(), 1).into_iter().find(|r| r.label == "USDC").expect("usdc").address
}

#[test]
fn every_dossier_cell_reads_its_value_from_the_original_bytes() {
    let dir = corpus("d001_ok_ruled");
    let index = std::fs::read(dir.join("dossier.json")).expect("index");
    let v: eravon_galeed::Value = eravon_galeed::canon::accept(&index).expect("canon");
    let s = |x: &eravon_galeed::Value, k: &str| x.get(k).and_then(eravon_galeed::Value::as_str).unwrap_or_default().to_string();
    let items = vec![Item::pass(Name::RowTx, "l", String::new()).at(0, "post"), Item::pass(Name::EntryJudge, "l", String::new())];
    for lang in [Lang::Zh, Lang::En] {
        let (doc, title) = dossier::compose(&dir, &facts(lang, Some(Ok(items.clone()))), "d001.zip").expect("composes");
        let text = doc.text();
        let mut want = vec![s(&v, "caseId"), s(&v, "instance"), sha_shown(&eravon_galeed::hash::hex_encode(&eravon_galeed::hash::sha256(&index))), title.clone(), "d001.zip".to_string()];
        let posted = v.get("posted").expect("posted");
        want.push(s(posted, "tx"));
        let seat = v.get("seat").expect("seat");
        want.extend([s(seat, "judge"), s(seat, "entryId")]);
        for f in ["listing", "receipt", "entry"] {
            let r = v.get("files").and_then(|x| x.get(f)).expect("file");
            want.extend([s(r, "name"), sha_shown(&s(r, "sha256"))]);
        }
        for t in v.get("transactions").and_then(eravon_terms::form::as_arr).expect("rows") {
            want.push(s(t, "tx"));
        }
        let cmp = v.get("compliance").expect("compliance");
        want.extend([flat(&s(cmp, "buyer_md")), flat(&s(cmp, "seller_md")), s(cmp, "serial")]);
        let conv = cmp.get("conversions").and_then(eravon_terms::form::as_arr).expect("conv");
        want.extend([s(&conv[0], "source"), s(&conv[0], "tx"), s(&conv[0], "rate")]);
        let listing = eravon_link::listing::listing(&std::fs::read(dir.join("listing.json")).expect("listing")).expect("listing reads");
        want.extend([listing.order.seller_key.to_ascii_lowercase(), listing.terms_hash.to_ascii_lowercase()]);
        let receipt = eravon_link::receipt::receipt(&std::fs::read(dir.join("receipt.json")).expect("receipt")).expect("receipt reads");
        want.push(receipt.buyer_key.to_ascii_lowercase());
        for w in want.iter().filter(|w| !w.is_empty()) {
            assert!(text.contains(w.as_str()), "victim: a party handing over a transcript that drops or alters {w} ({lang:?})");
        }
        assert!(text.contains(&flat(&super::w(lang, Key::TrSigJudge))), "the ruling signature row reads the same-run report");
        let head = text.split(&format!("01{}", flat(&super::w(lang, Key::TrSecCase)))).next().unwrap_or_default();
        assert!(!head.contains("序号") && !head.contains("No.") && flat(head).contains(&flat(&seat_said(lang, true, 1_790_000_000))), "the masthead carries no serial: {head}");
    }
}

#[test]
fn a_cell_without_a_source_is_left_out_not_invented() {
    let dir = corpus("d002_ok_open");
    let (doc, _) = dossier::compose(&dir, &facts(Lang::Zh, None), "x.zip").expect("composes");
    let text = doc.text();
    assert!(text.contains(&flat(&w(Lang::Zh, Key::ExResEntryNone))), "no ruling: said so");
    assert!(text.contains(&flat(&w(Lang::Zh, Key::ExResCompNone))), "no compliance block: said so");
    for absent in [Key::TrRulingId, Key::TrBuyerId, Key::TrSecFiat, Key::TrChainAll] {
        assert!(!text.contains(&flat(&w(Lang::Zh, absent))), "{absent:?} printed without a source");
    }
}

#[test]
fn the_pack_holds_each_original_byte_for_byte_and_the_pdf_is_a_pdf() {
    let root = scratch("pack");
    let dir = root.join("dossier-494dac978063fdd6-1790000000");
    copy_dir(&corpus("d001_ok_ruled"), &dir);
    let made = super::dossier(dir.to_str().expect("utf8"), &facts(Lang::En, None));
    let pdf = made.pdf.expect("pdf tried").expect("pdf written");
    let zip = made.zip.expect("zip tried").expect("zip written");
    assert!(made.csv.is_none());
    assert_eq!(std::path::Path::new(&pdf), root.join("dossier-494dac978063fdd6-1790000000.pdf"));
    assert!(std::fs::read(&pdf).expect("pdf").starts_with(b"%PDF-"));
    let got = pack::entries(&std::fs::read(&zip).expect("zip")).expect("reads");
    let mut want: Vec<(String, Vec<u8>)> = std::fs::read_dir(&dir).expect("dir").flatten().map(|e| (format!("dossier-494dac978063fdd6-1790000000/{}", e.file_name().to_string_lossy()), std::fs::read(e.path()).expect("file"))).collect();
    want.sort();
    assert_eq!(got, want, "victim: a party whose pack differs from the originals the transcript cites");
    assert!(!std::path::Path::new(&zip).file_name().expect("name").to_string_lossy().contains("compliance-"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_transcript_that_cannot_be_written_is_named_and_the_original_stays() {
    let root = scratch("fail");
    let dir = root.join("dossier-a-1");
    copy_dir(&corpus("d002_ok_open"), &dir);
    std::fs::create_dir_all(root.join("dossier-a-1.pdf").join("x")).expect("a folder in the way");
    let made = super::dossier(dir.to_str().expect("utf8"), &facts(Lang::Zh, None));
    let err = made.pdf.expect("tried").expect_err("not written");
    assert_eq!(err.name, E_TRANSCRIPT, "victim: a buyer told the PDF was made when it was not");
    assert!(made.zip.expect("tried").is_ok(), "the pack is still made");
    assert!(dir.join("dossier.json").is_file(), "the original stays on disk");
    let line = crate::house::refusal::line(Lang::En, &err.name, &err.detail);
    assert!(!line.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)), "{line}");
    let _ = std::fs::remove_dir_all(&root);
}

fn statement_files(root: &std::path::Path, with_compliance: bool) -> Vec<String> {
    statement_files_in(root, with_compliance, &usdc(), "1200000000", "1380000000")
}

fn statement_files_in(root: &std::path::Path, with_compliance: bool, token: &str, price: &str, out: &str) -> Vec<String> {
    let st = eravon_statement::Statement {
        case_id: "0x494dac978063fdd68d908ae50b1ecc5d6fe537ce6dd79e74c1b5fc779cc2884e".into(),
        instance: "0x622b076b538fe6532d966c47a744c05f4a6d0cf3".into(),
        state: "Ruled".into(),
        cause: None,
        token: token.to_string(),
        price: price.into(),
        premium: "60000000".into(),
        deposit: "120000000".into(),
        lf: "60000000".into(),
        lf_source: "Priced",
        judge_fee: "90000000".into(),
        split: Some(["870000000".into(), "420000000".into(), "90000000".into(), "30000000".into()]),
        received: vec![("judge", "0xdc870685b6451795dfb586fe24c4d543e3320aa2".into(), "90000000".into())],
        rows: vec![
            ("post".into(), "0x1f8a6c2e94b07d35a1c8e6f4027b9d53c0a7e1f6482b5d93c7a0e4f18b62d9c5".into(), 26210418, 1_793_000_000, None, false),
            ("init".into(), "0x5a0c7e2f94d1b6835c0a7e9f2d4b61850c3e7a9f1d5b2084c6e3a1f97d0b5248".into(), 26215917, 1_793_000_100, Some("120000000".into()), false),
            ("withdraw".into(), "0xd5f7092b4c6e8a1d3f507294b6c8ea0d2f4163850a7c9e1b3d5f70924b6c8ea1".into(), 26356040, 1_793_900_000, Some(out.into()), false),
        ],
    };
    let at = root.join("statement-494dac978063fdd6-1790000000.json");
    std::fs::write(&at, eravon_statement::statement_bytes(&st)).expect("statement");
    let mut files = vec![at.to_string_lossy().into_owned()];
    if with_compliance {
        let c = root.join("compliance-494dac978063fdd6-1790000000.json");
        let text = format!(
            r#"{{"buyer_md":"Buyer Co","caseId":"0x494dac978063fdd68d908ae50b1ecc5d6fe537ce6dd79e74c1b5fc779cc2884e","conversions":[{{"at":1793000100,"rate":"99980000/100000000","source":"Priced@0x622b076b538fe6532d966c47a744c05f4a6d0cf3#26215917","tx":"0x5a0c7e2f94d1b6835c0a7e9f2d4b61850c3e7a9f1d5b2084c6e3a1f97d0b5248","unit":"{}"}}],"serial":"7","v":"eravon.compliance/1"}}"#,
            usdc()
        );
        std::fs::write(&c, text).expect("compliance");
        files.push(c.to_string_lossy().into_owned());
    }
    files
}

#[test]
fn the_statement_prints_each_rows_own_amount_and_the_fiat_value_from_that_row() {
    let root = scratch("st");
    let files = statement_files(&root, true);
    for lang in [Lang::Zh, Lang::En] {
        let f = facts(lang, None);
        let read = statement::read(&files[0], files.get(1).map(String::as_str), &f).expect("reads");
        let (doc, _) = statement::compose(&read, &f).expect("composes");
        let text = doc.text();
        for want in ["0x622b076b538fe6532d966c47a744c05f4a6d0cf3", "0xdc870685b6451795dfb586fe24c4d543e3320aa2", "120.00", "1,380.00", "1,200.00", "870.00", "1,380.00", "0.9998", "119.97", "Priced@0x622b076b538fe6532d966c47a744c05f4a6d0cf3#26215917"] {
            assert!(text.contains(want), "victim: a seller whose accountant reads a statement without {want} ({lang:?})");
        }
        assert!(!text.contains("26571002") && !text.contains("0x494dac97"), "no block reached and no case id on the statement");
        let csv = String::from_utf8(statement::csv(&read, &f)).expect("utf8");
        let lines: Vec<&str> = csv.trim_start_matches('\u{feff}').split("\r\n").filter(|l| !l.is_empty()).collect();
        assert_eq!(lines.len(), read.rows.len() + 1, "one line per transaction row and a head");
        assert!(lines[2].contains(",120.000000,USDC,26215917,") && lines[2].ends_with(",USDC,0.9998,119.97,Priced@0x622b076b538fe6532d966c47a744c05f4a6d0cf3#26215917"), "{}", lines[2]);
        assert!(lines[1].contains(",,,26210418,"), "a row without an amount leaves amount and token empty: {}", lines[1]);
        assert!(lines[3].contains(",1380.000000,USDC,"), "full decimals, no thousands separator: {}", lines[3]);
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_statement_without_conversions_prints_no_fiat_table() {
    let root = scratch("st2");
    let files = statement_files(&root, false);
    let f = facts(Lang::Zh, None);
    let made = super::statement(&files, &f);
    let pdf = made.pdf.expect("tried").expect("written");
    let csv = made.csv.expect("tried").expect("written");
    assert!(made.zip.is_none());
    assert!(pdf.ends_with("statement-494dac978063fdd6-1790000000.pdf") && csv.ends_with("statement-494dac978063fdd6-1790000000.csv"));
    let read = statement::read(&files[0], None, &f).expect("reads");
    let (doc, _) = statement::compose(&read, &f).expect("composes");
    assert!(!doc.text().contains(&flat(&w(Lang::Zh, Key::TrSecFiat))), "no conversion: no fiat table");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn figures_and_ratios_hold_their_digits() {
    assert_eq!(money("1200000000", Some(6), Lang::Zh), "1,200.00");
    assert_eq!(money("1234567", Some(6), Lang::Zh), "1.234567");
    assert_eq!(plain("1200000000", Some(6)), "1200.000000");
    assert_eq!(plain("5", Some(0)), "5");
    assert_eq!(ratio("99980000", "100000000", 8).as_deref(), Some("0.9998"));
    assert_eq!(ratio("1", "0", 8), None);
    assert_eq!(times("1200000000", Some(6), "99980000", "100000000").as_deref(), Some("1,199.76"));
    assert_eq!(std::path::Path::new(&named("/o/dossier-ab-1", Ext::Zip)), std::path::Path::new("/o/dossier-ab-1.zip"));
    assert_eq!(std::path::Path::new(&named("/o/statement-ab-1.json", Ext::Csv)), std::path::Path::new("/o/statement-ab-1.csv"));
}

#[test]
fn a_figure_is_never_broken_between_its_digits_and_a_sha256_prints_bare_on_one_line() {
    let root = scratch("unlisted");
    let big = "1312500000000000000";
    let files = statement_files_in(&root, false, "0x00000000000000000000000000000000000000ee", big, big);
    for lang in [Lang::Zh, Lang::En] {
        let f = facts(lang, None);
        let read = statement::read(&files[0], None, &f).expect("reads");
        let (doc, _) = statement::compose(&read, &f).expect("composes");
        let runs = doc.runs();
        assert!(runs.iter().filter(|r| r.contains(big)).count() >= 2, "victim: a lawyer or accountant reading an amount of a coin this machine does not list, broken over two lines where the second reads as another number ({lang:?}): {runs:?}");
        assert!(runs.iter().any(|r| r.contains("26356040")), "a block number stays whole");
        let finger = sha_shown(&read.finger);
        assert!(finger.len() == 64 && runs.iter().any(|r| r.contains(&finger)) && !doc.text().contains(&format!("0x{finger}")), "the footer prints the statement's sha256 as shasum does");
    }
    let dir = corpus("d001_ok_ruled");
    let index = std::fs::read(dir.join("dossier.json")).expect("index");
    let v: eravon_galeed::Value = eravon_galeed::canon::accept(&index).expect("canon");
    let (doc, _) = dossier::compose(&dir, &facts(Lang::Zh, None), "d001.zip").expect("composes");
    let runs = doc.runs();
    let mut shas = vec![sha_shown(&eravon_galeed::hash::hex_encode(&eravon_galeed::hash::sha256(&index)))];
    for f in ["listing", "receipt", "entry"] {
        let r = v.get("files").and_then(|x| x.get(f)).and_then(|x| x.get("sha256")).and_then(eravon_galeed::Value::as_str).expect("sha");
        shas.push(sha_shown(r));
    }
    for h in &shas {
        assert!(h.len() == 64 && runs.iter().any(|r| r == h), "victim: a party comparing shasum output against a file-list sha256 that is broken over two lines or prefixed 0x: {h}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_transcript_is_written_from_the_faces_the_program_carries_with_no_font_installed() {
    for f in super::pdf::Face::ALL {
        assert!(eravon_ui::fonts::embedded(f.file()).is_some(), "victim: one running the headless command line on a server with no font installed, whose PDF verb would fail: {}", f.file());
    }
    let root = scratch("no-fonts");
    let dir = root.join("dossier-494dac978063fdd6-1790000000");
    copy_dir(&corpus("d001_ok_ruled"), &dir);
    let made = super::dossier(dir.to_str().expect("utf8"), &facts(Lang::Zh, None));
    let pdf = made.pdf.expect("pdf tried").expect("pdf written from the carried faces alone");
    assert!(std::fs::read(&pdf).expect("pdf").starts_with(b"%PDF-"));
    let _ = std::fs::remove_dir_all(&root);
}
