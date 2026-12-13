use crate::chainx::Endpoint;
use crate::fault::Fault;
use eravon::json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facts {
    Bare,
}

pub struct Agreed {
    pub fragment: Value,
    pub unanswered: Vec<String>,
    pub unproven: Vec<eravon_send::Why>,
    pub asked: usize,
    pub single_source: bool,
}

pub enum Scan {
    Basis(Agreed),
    NoLabel { report: Value, unanswered: Vec<String>, asked: usize },
}

pub fn scan_agreed_bytes_picked(eps: &[Endpoint], basis_bytes: &[u8], facts: Facts, pick: &eravon_chain::scan::Pick) -> Result<Scan, Fault> {
    crate::chainx::speak();
    let got = match facts {
        Facts::Bare => eravon_send::agree::scan_picked(eps, basis_bytes, &eravon_send::Bare, pick),
    }?;
    let said = |w: &[eravon_send::Why]| w.iter().map(crate::chainx::said_of).collect::<Vec<String>>();
    Ok(match got {
        eravon_send::agree::Scan::Basis(a) => Scan::Basis(Agreed { fragment: a.fragment, unanswered: said(&a.unanswered), unproven: a.unproven, asked: a.asked, single_source: a.single_source }),
        eravon_send::agree::Scan::NoLabel { report, unanswered, asked } => Scan::NoLabel { report, unanswered: said(&unanswered), asked },
    })
}
