pub use eravon_casepost::post::{case_record, guard, Book, Delivery, Mine as Me, Stored, SEG, SEEN_MAX, SELF_ID};

fn home(data: &str) -> super::ops::Home<'_> {
    super::ops::Home { s: None, data, now: 0 }
}

pub fn books(data: &str, owner: &str) -> Result<Vec<Book>, String> {
    eravon_casepost::post::books(&home(data), owner).map_err(super::ops::said)
}

pub fn me_of(data: &str, owner: &str) -> Me {
    eravon_casepost::post::mine_of(&home(data), owner)
}

pub fn fresh(owner: &str, case: &eravon_casepost::letter::Case, seat: &str, title: &str) -> Book {
    eravon_casepost::post::fresh(owner, &eravon_casepost::post::CaseRef { case: case.clone(), title: title.to_string(), seat: seat.to_string() })
}
