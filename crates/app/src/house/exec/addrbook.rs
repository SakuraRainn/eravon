use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::i18n::{t, Key};
use crate::house::seller::Tone;
use crate::house::shell::{Seat, Toast};
use crate::shell::Shell;
use eravon_orders::label::Change;
use eravon_scan::scan::Side;

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    Some(match a.step {
        Step::BookList => list(sh, a),
        Step::BookAdd => match a.opt("instance").filter(|i| !i.trim().is_empty()) {
            Some(i) => order_party(sh, a, i).and_then(|to| {
                let label = a.opt("label").unwrap_or_default().to_string();
                write(sh, a, Change::Add { to: &to, label: &label })
            }),
            None => {
                let (to, label) = (a.opt("to").unwrap_or_default().to_string(), a.opt("label").unwrap_or_default().to_string());
                write(sh, a, Change::Add { to: &to, label: &label })
            }
        },
        Step::BookRename => {
            let (to, label) = (a.opt("to").unwrap_or_default().to_string(), a.opt("label").unwrap_or_default().to_string());
            write(sh, a, Change::Rename { to: &to, label: &label })
        }
        Step::BookReaddress => {
            let (was, to) = (a.opt("was").unwrap_or_default().to_string(), a.opt("to").unwrap_or_default().to_string());
            write(sh, a, Change::Readdress { was: &was, to: &to })
        }
        Step::BookRemove => {
            let to = a.opt("to").unwrap_or_default().to_string();
            write(sh, a, Change::Remove { to: &to })
        }
        Step::OrderLabel => a.arg("instance").and_then(|i| match (a.opt("to").filter(|t| !t.trim().is_empty()), a.opt("role")) {
            (Some(to), _) => member_of(sh, &i, to.trim()),
            (None, Some("judge")) => judge_of(sh, &i),
            (None, _) => party_of(sh, &i),
        }).and_then(|to| {
            let label = a.opt("label").or_else(|| a.opt("v")).unwrap_or_default().to_string();
            write(sh, a, Change::Pin { to: &to, label: &label })
        }),
        _ => return None,
    })
}

fn side(sh: &Shell) -> Side {
    if sh.desk.seat() == Seat::Buyer { Side::Buyer } else { Side::Seller }
}

fn list(sh: &mut Shell, a: &Act) -> Said {
    let q = a.opt("q").unwrap_or_default().to_string();
    if sh.desk.slip.is_none() {
        sh.desk.book_q = q.clone();
    }
    if sh.desk.sh.seller.page() != Some(crate::house::seller::Page::Addrbook) || sh.desk.sh.addrbook.is_none() || sh.desk.slip.is_some() {
        sh.load_book();
    }
    sh.desk.tr.push(a.step, eravon_literals::trace::Feature::H6, q);
    Ok(t(Key::NavAddrbook))
}

pub(crate) fn party_in_tables(sh: &Shell, instance: &str) -> Option<String> {
    let i = instance.trim();
    let d = &sh.desk.sh;
    let seller = d.seller.orders.as_ref().and_then(|o| o.table.as_ref()).and_then(|t| t.as_ref().ok()).and_then(|rows| rows.iter().find(|r| r.instance.eq_ignore_ascii_case(i)).map(|r| r.party.clone()));
    let buyer = d.buyer_orders.as_ref().and_then(|b| b.rows.as_ref()).and_then(|t| t.as_ref().ok()).and_then(|rows| rows.iter().find(|r| r.row.instance.eq_ignore_ascii_case(i)).map(|r| r.row.party.clone()));
    match sh.desk.seat() {
        Seat::Seller => seller,
        Seat::Buyer => buyer,
    }
    .filter(|p| !p.is_empty())
}

fn order_party(sh: &Shell, _a: &Act, instance: &str) -> Result<String, String> {
    party_of(sh, instance)
}


fn party_of(sh: &Shell, instance: &str) -> Result<String, String> {
    let i = instance.trim().to_ascii_lowercase();
    if let Some(p) = party_in_tables(sh, &i) {
        return Ok(p);
    }
    let (data, me, side) = (sh.desk.data.clone(), sh.desk.addr.clone(), side(sh));
    let owners = crate::house::addrbook::owners(&sh.desk.session, &data, &me, side);
    if let Some(p) = eravon_orders::table::parties(&data, &owners, side).map_err(|(n, d)| format!("{n}: {d}"))?.into_iter().find(|p| p.instance == i) {
        return Ok(p.party);
    }
    let keys = eravon_orders::table::keys_of(&data, &me, side).map_err(|(n, d)| format!("{n}: {d}"))?;
    for chain in sh.desk.sh.on.iter().map(|o| o.chain).collect::<Vec<_>>() {
        let Ok(w) = crate::house::orders::wire_on(&data, &me, chain) else { continue };
        if let Ok(t) = eravon_orders::table::table_for(&data, &owners, &keys, side, &crate::house::orders::sw(&w), Some(&i)) {
            if let Some(r) = t.rows.iter().find(|r| r.instance == i && !r.party.is_empty()) {
                return Ok(r.party.clone());
            }
        }
    }
    Err(format!("{}: {i}", eravon_orders::label::E_NO_ORDER))
}

fn member_of(sh: &Shell, instance: &str, to: &str) -> Result<String, String> {
    let same = |a: &str| a.eq_ignore_ascii_case(to);
    if party_in_tables(sh, instance).is_some_and(|p| same(&p)) || crate::house::post::facts::load_case(&sh.desk.data, &sh.desk.addr, None, &instance.trim().to_ascii_lowercase()).is_some_and(|f| f.has(to)) || party_of(sh, instance).is_ok_and(|p| same(&p)) {
        return Ok(to.to_ascii_lowercase());
    }
    Err(format!("{}: {to} is not on order {instance}", eravon_orders::label::E_NO_ORDER))
}

fn judge_of(sh: &Shell, instance: &str) -> Result<String, String> {
    let seat = sh.desk.seat().store();
    let c = crate::house::post::case_ref(&sh.desk.data, &sh.desk.addr, seat, instance)?;
    let m = crate::house::post::ops::members(&sh.desk.data, &sh.desk.addr, &c)?;
    m.judges.last().map(|j| j.address.clone()).ok_or_else(|| format!("{}: no judge has a seat yet", eravon_orders::label::E_NO_ORDER))
}

pub(crate) fn refusal_words(name: &str, detail: &str) -> String {
    match name {
        eravon_orders::label::E_ADDRESS => t(Key::BookBadAddress),
        eravon_orders::label::E_LABEL => t(Key::ErrECANDSLABEL),
        eravon_orders::label::E_NAMED => crate::fill!(Key::BookNamed; detail.to_string()),
        eravon_orders::label::E_NOT_IN => t(Key::BookNotIn),
        _ => crate::house::refusal::line(crate::lang::lang(), name, detail),
    }
}

fn write(sh: &mut Shell, a: &Act, c: Change<'_>) -> Said {
    let (data, me, now) = (sh.desk.data.clone(), sh.desk.addr.clone(), sh.desk.now());
    if me.is_empty() {
        return Err("这一席还没有当前钥".to_string());
    }
    match eravon_orders::label::change(&data, crate::house::seam::WRITER, now, &me, c).and_then(|w| if w.is_empty() { Err((eravon_orders::label::E_LABEL.to_string(), String::new())) } else { Ok(w) }) {
        Ok(writes) => {
            sh.desk.book_bad = None;
            sh.desk.book_form = None;
            sh.desk.book_wrote = writes.last().cloned();
            let wrote = sh.desk.book_wrote.clone();
            sh.desk.hand(|a| crate::cli_local::wrote_out(wrote.as_ref(), a));
            relabel(sh, &writes);
            let kept = writes.last().is_some_and(|(_, l)| !l.is_empty());
            let head = t(if kept { Key::BookSaved } else { Key::BookRemoved });
            sh.desk.sh.toast(Toast { tone: Tone::Ok, head: head.clone(), next: String::new(), detail: None });
            if sh.desk.sh.addrbook.is_some() || sh.desk.sh.seller.page() == Some(crate::house::seller::Page::Addrbook) {
                sh.load_book();
            }
            sh.desk.tr.push(a.step, eravon_literals::trace::Feature::H6, head.clone());
            Ok(head)
        }
        Err((name, detail)) => {
            let said = refusal_words(&name, &detail);
            let field = eravon_orders::label::field_of(&name).unwrap_or("address");
            sh.desk.book_bad = Some((field.to_string(), name.clone(), said.clone()));
            Err(format!("{name}: {said}"))
        }
    }
}

fn relabel(sh: &mut Shell, writes: &[eravon_addrbook::Write]) {
    let d = &mut sh.desk.sh;
    let put = |party: &str, label: &mut String| {
        if let Some((_, l)) = writes.iter().rev().find(|(a, _)| a.eq_ignore_ascii_case(party)) {
            *label = l.clone();
        }
    };
    if let Some(Ok(rows)) = d.seller.orders.as_mut().and_then(|o| o.table.as_mut()) {
        for r in rows.iter_mut() {
            put(&r.party.clone(), &mut r.label);
        }
    }
    if let Some(Ok(rows)) = d.buyer_orders.as_mut().and_then(|b| b.rows.as_mut()) {
        for r in rows.iter_mut() {
            put(&r.row.party.clone(), &mut r.row.label);
        }
    }
}
