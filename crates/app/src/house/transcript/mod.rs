mod dossier;
mod flow;
mod num;
pub mod pack;
mod pdf;
mod statement;

use crate::house::i18n::{Key, Lang};
use crate::house::seller::Said;

pub const E_TRANSCRIPT: &str = "E_S7_TRANSCRIPT";

#[derive(Clone, Debug)]
pub struct Facts {
    pub lang: Lang,
    pub buyer: bool,
    pub now: u64,
    pub chain: u64,
    pub report: Option<Result<Vec<eravon_recheck::report::Item>, Said>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coin {
    pub name: String,
    pub decimals: Option<u8>,
}

pub fn coin(chain: u64, lang: Lang, token: &str) -> Coin {
    let rows = crate::house::coin::rows();
    Coin { name: crate::house::coin::name(chain, lang, token), decimals: eravon_vault::tokens::decimals_of(&rows, chain, token, None) }
}

#[derive(Clone, Debug, Default)]
pub struct Made {
    pub pdf: Option<Result<String, Said>>,
    pub zip: Option<Result<String, Said>>,
    pub csv: Option<Result<String, Said>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ext {
    Pdf,
    Zip,
    Csv,
}

impl Ext {
    pub const fn word(self) -> &'static str {
        match self {
            Ext::Pdf => "pdf",
            Ext::Zip => "zip",
            Ext::Csv => "csv",
        }
    }

    pub const fn mime(self) -> &'static str {
        match self {
            Ext::Pdf => "application/pdf",
            Ext::Zip => "application/zip",
            Ext::Csv => "text/csv",
        }
    }
}

pub fn named(original: &str, ext: Ext) -> String {
    let p = std::path::Path::new(original);
    let stem = if p.is_dir() { p.file_name() } else { p.file_stem() }.map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = p.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    eravon_export::seam::join(&dir, &format!("{stem}.{}", ext.word()))
}

fn bad(detail: String) -> Said {
    Said::bad(E_TRANSCRIPT, detail)
}

fn put(at: &str, bytes: &[u8]) -> Result<String, Said> {
    let p = std::path::Path::new(at);
    let name = p.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let stage = p.with_file_name(format!(".{name}.partial"));
    std::fs::write(&stage, bytes).map_err(|e| {
        let _ = std::fs::remove_file(&stage);
        bad(format!("{at} 写不进:{e}"))
    })?;
    std::fs::rename(&stage, p).map_err(|e| {
        let _ = std::fs::remove_file(&stage);
        bad(format!("{at} 改不了名:{e}"))
    })?;
    Ok(at.to_string())
}

pub fn dossier(dir: &str, f: &Facts) -> Made {
    let pdf_at = named(dir, Ext::Pdf);
    let zip_at = named(dir, Ext::Zip);
    let zip_file = std::path::Path::new(&zip_at).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let pdf = dossier::render(std::path::Path::new(dir), f, &zip_file).map_err(bad).and_then(|b| put(&pdf_at, &b));
    let zip = pack_dir(dir, f.now).and_then(|b| put(&zip_at, &b));
    Made { pdf: Some(pdf), zip: Some(zip), csv: None }
}

pub fn statement(files: &[String], f: &Facts) -> Made {
    let Some(first) = files.first() else { return Made::default() };
    let compliance = files.get(1).map(String::as_str);
    let read = statement::read(first, compliance, f);
    let pdf = read.as_ref().map_err(|e| bad(e.clone())).and_then(|s| statement::render(s, f).map_err(bad)).and_then(|b| put(&named(first, Ext::Pdf), &b));
    let csv = read.as_ref().map_err(|e| bad(e.clone())).and_then(|s| put(&named(first, Ext::Csv), &statement::csv(s, f)));
    Made { pdf: Some(pdf), zip: None, csv: Some(csv) }
}

fn pack_dir(dir: &str, now: u64) -> Result<Vec<u8>, Said> {
    let root = std::path::Path::new(dir);
    let top = root.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut names: Vec<String> = std::fs::read_dir(root).map_err(|e| bad(format!("{dir} 读不出:{e}")))?.flatten().filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    let mut entries = Vec::with_capacity(names.len());
    for n in names {
        let b = std::fs::read(root.join(&n)).map_err(|e| bad(format!("{n} 读不出:{e}")))?;
        entries.push((format!("{top}/{n}"), b));
    }
    pack::stored(&entries, now).map_err(bad)
}


pub(crate) fn w(lang: Lang, k: Key) -> String {
    crate::house::i18n::get(lang, k).0
}

pub(crate) fn wf(lang: Lang, k: Key, args: &[&str]) -> String {
    crate::house::i18n::filln_in(lang, k, args)
}

pub(crate) fn sha_shown(h: &str) -> String {
    h.trim_start_matches("0x").to_ascii_lowercase()
}

pub(crate) fn utc(ts: u64) -> String {
    eravon_orders::when::write(ts, 0, 16)
}

pub(crate) fn money(raw: &str, decimals: Option<u8>, lang: Lang) -> String {
    match decimals {
        Some(d) if !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit()) => {
            let t = eravon_literals::units::units_text(raw, d, true);
            pad_frac(t, usize::from(d).min(2))
        }
        _ => crate::house::coin::figure(lang, raw, decimals.map(u64::from), crate::house::coin::Form::Full),
    }
}

pub(crate) fn plain(raw: &str, decimals: Option<u8>) -> String {
    match decimals {
        Some(d) if !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit()) => pad_frac(eravon_literals::units::units_text(raw, d, false), usize::from(d)),
        _ => raw.to_string(),
    }
}

fn pad_frac(t: String, least: usize) -> String {
    if least == 0 {
        return t;
    }
    let (int, frac) = t.split_once('.').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((t.clone(), String::new()));
    if frac.len() >= least { format!("{int}.{frac}") } else { format!("{int}.{frac}{}", "0".repeat(least - frac.len())) }
}

pub(crate) fn ratio(num: &str, den: &str, places: usize) -> Option<String> {
    let n = num::Big::dec(num)?;
    let d = num::Big::dec(den)?;
    let q = n.mul(&num::Big::pow10(places)).div(&d)?.to_dec();
    let digits = if q.len() <= places { format!("{}{q}", "0".repeat(places + 1 - q.len())) } else { q };
    let (int, frac) = digits.split_at(digits.len() - places);
    let frac = frac.trim_end_matches('0');
    Some(if frac.is_empty() { int.to_string() } else { format!("{int}.{frac}") })
}

pub(crate) fn times(raw: &str, decimals: Option<u8>, num: &str, den: &str) -> Option<String> {
    let d = usize::from(decimals?);
    let a = num::Big::dec(raw)?;
    let n = num::Big::dec(num)?;
    let den = num::Big::dec(den)?;
    let q = a.mul(&n).mul(&num::Big::pow10(2)).div(&den.mul(&num::Big::pow10(d)))?.to_dec();
    Some(pad_frac(eravon_literals::units::units_text(&q, 2, true), 2))
}

pub(crate) fn terminal_word(lang: Lang, name: &str) -> String {
    let k = match name {
        "Refunded" => Key::OrdersWordRefunded,
        "Released" => Key::Done,
        "Settled" => Key::OrdersWordSettled,
        "Ruled" => Key::OrdersWordRuled,
        "Resigned" => Key::OrdersResignOther,
        "Lapsed" => Key::OrdersWordLapsed,
        "expired" => Key::OrdersStateExpired,
        "" | "open" => Key::ExNoTerminal,
        _ => return name.to_string(),
    };
    w(lang, k)
}

pub(crate) fn kind_word(lang: Lang, kind: &str) -> String {
    match crate::house::i18n::get_named(lang, &format!("ex.kind.{kind}")) {
        (k, true) => k,
        _ => w(lang, Key::SendTx),
    }
}

pub(crate) fn seat_said(lang: Lang, buyer: bool, now: u64) -> String {
    wf(lang, if buyer { Key::TrByBuyer } else { Key::TrBySeller }, &[&utc(now)])
}

pub(crate) fn short(x: &str) -> String {
    eravon_literals::units::short(x)
}

#[cfg(test)]
mod tests;
