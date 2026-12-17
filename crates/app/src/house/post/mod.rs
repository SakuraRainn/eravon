pub mod keep;
pub mod evidence;
pub mod listen;
pub mod page;
pub mod ops;
pub mod rows;
pub mod words;
#[cfg(test)]
mod bench;
#[cfg(test)]
mod bench_live;

use eravon_casepost::letter::Case;
use eravon_store::vault::Seat;

fn side(seat: Seat) -> eravon_scan::scan::Side {
    match seat {
        Seat::Seller => eravon_scan::scan::Side::Seller,
        Seat::Buyer => eravon_scan::scan::Side::Buyer,
    }
}

pub fn local_case(data: &str, owner: &str, seat: Seat, instance: &str) -> Option<eravon_orders::table::LocalCase> {
    let owners = eravon_vault::store::archive_of(data, owner).unwrap_or_else(|_| vec![owner.to_string()]);
    eravon_orders::table::local_cases(data, &owners, side(seat)).ok()?.into_iter().find(|l| l.instance.eq_ignore_ascii_case(instance))
}

pub fn clock(fixed: Option<u64>) -> u64 {
    fixed.unwrap_or_else(crate::house::desk::wall_now)
}

pub fn title_of(c: &Case) -> String {
    eravon_literals::constants::order_number(c.chain, &c.venue)
}

pub fn case_ref(data: &str, owner: &str, seat: Seat, instance: &str) -> Result<ops::CaseRef, String> {
    let l = local_case(data, owner, seat, instance).ok_or_else(|| ops::no(ops::E_NO_CASE, format!("no order {instance} on this seat")))?;
    let case = Case::new(l.chain, &l.instance, &l.case_id).ok_or_else(|| ops::no(ops::E_NO_CASE, format!("order {instance} has no case yet")))?;
    Ok(ops::CaseRef { title: title_of(&case), case, seat })
}
