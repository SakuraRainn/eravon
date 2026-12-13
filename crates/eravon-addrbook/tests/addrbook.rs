use eravon_addrbook::*;

const A: &str = "0x1111111111111111111111111111111111111111";
const B: &str = "0x2222222222222222222222222222222222222222";
const C: &str = "0x3333333333333333333333333333333333333333";

fn e(address: &str, label: &str) -> Entry {
    Entry { address: address.to_string(), label: label.to_string() }
}

fn none(_: &str) -> Option<String> {
    None
}

#[test]
fn a_name_cleared_under_the_current_key_hides_the_same_address_kept_under_an_older_key() {
    let raw = vec![(A.to_string(), String::new()), (B.to_string(), "Lin".to_string()), (A.to_string(), "Old name".to_string())];
    assert_eq!(fold(raw), vec![e(B, "Lin")], "victim: a seller who removed an address after a key change sees it come back from the older key");
}

#[test]
fn the_first_record_of_an_address_wins_and_addresses_compare_without_case() {
    let upper = A.to_ascii_uppercase().replacen("0X", "0x", 1);
    let raw = vec![(upper, " Now ".to_string()), (A.to_string(), "Before".to_string())];
    assert_eq!(fold(raw), vec![e(A, "Now")]);
}

#[test]
fn an_address_must_be_forty_hex_after_0x_and_a_mixed_case_one_must_carry_its_checksum() {
    assert_eq!(address(&format!("  {A} "), none), Ok(A.to_string()));
    assert_eq!(address("0x1234", none), Err(Bad::Address));
    assert_eq!(address(&A[2..], none), Err(Bad::Address));
    assert_eq!(address("0xg111111111111111111111111111111111111111", none), Err(Bad::Address));
    let mixed = "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed";
    assert_eq!(address(mixed, |a| Some(a.to_string())), Ok(mixed.to_ascii_lowercase()));
    assert_eq!(address(mixed, none), Err(Bad::Address), "victim: a mistyped mixed-case address saved and later sent to without a second look");
}

#[test]
fn addresses_compare_trimmed_and_without_case() {
    assert!(same(A, &format!(" {} ", A.to_ascii_uppercase().replacen("0X", "0x", 1))));
    assert!(!same(A, B));
}

#[test]
fn adding_an_address_already_in_the_book_is_refused_by_its_name_not_turned_into_a_rename() {
    let book = vec![e(A, "Lin")];
    assert_eq!(add(&book, A, "Other", none), Err(Bad::Named("Lin".into())));
    assert_eq!(add(&book, B, "Wu", none), Ok(vec![(B.to_string(), "Wu".to_string())]));
}

#[test]
fn adding_takes_the_address_once_and_needs_a_name() {
    let book: Vec<Entry> = Vec::new();
    assert_eq!(add(&book, A, "  ", none), Err(Bad::Label));
    assert_eq!(add(&book, "0x12", "Lin", none).map_err(|b| b.field()), Err("address"));
    assert_eq!(Bad::Label.field(), "label");
    assert_eq!(add(&book, &format!(" {A} "), "Lin", none), Ok(vec![(A.to_string(), "Lin".to_string())]), "victim: someone saving a pasted address is asked for nothing more");
}

#[test]
fn changing_an_address_clears_the_old_and_writes_the_new_in_one_list() {
    let book = vec![e(A, "Lin"), e(C, "Wu")];
    assert_eq!(readdress(&book, A, B, none), Ok(vec![(A.to_string(), String::new()), (B.to_string(), "Lin".to_string())]));
    assert_eq!(readdress(&book, A, "0x12", none), Err(Bad::Address), "victim: the second half refused while the first half already removed the entry");
    assert_eq!(readdress(&book, A, C, none), Err(Bad::Named("Wu".into())));
    assert_eq!(readdress(&book, B, C, none), Err(Bad::NotIn));
}

#[test]
fn renaming_keeps_a_name_and_removing_writes_an_empty_one() {
    let book = vec![e(A, "Lin")];
    assert_eq!(rename(&book, A, " Lin Ji "), Ok(vec![(A.to_string(), "Lin Ji".to_string())]));
    assert_eq!(rename(&book, A, ""), Err(Bad::Label));
    assert_eq!(rename(&book, B, "x"), Err(Bad::NotIn));
    assert_eq!(remove(&book, A), Ok(vec![(A.to_string(), String::new())]));
    assert_eq!(remove(&book, B), Err(Bad::NotIn));
}

#[test]
fn a_name_given_from_an_order_saves_and_an_empty_one_removes_only_what_is_there() {
    let book = vec![e(A, "Lin")];
    assert_eq!(pin(&book, A, ""), vec![(A.to_string(), String::new())]);
    assert_eq!(pin(&book, B, ""), Vec::<Write>::new());
    assert_eq!(pin(&book, B, "Wu"), vec![(B.to_string(), "Wu".to_string())]);
}

#[test]
fn an_address_in_the_book_or_a_seat_of_this_machine_skips_the_second_pass() {
    let book = vec![e(A, "Lin")];
    let seats = vec![C.to_string()];
    assert!(vouched(&A.to_ascii_uppercase().replacen("0X", "0x", 1), &book, &seats));
    assert!(vouched(C, &book, &seats));
    assert!(!vouched(B, &book, &seats), "victim: a seller sending to an address seen once, pasted from a message");
}

#[test]
fn search_finds_names_and_addresses_and_from_four_characters_on_an_order_number_finds_its_party() {
    let book = vec![e(A, "Lin"), e(B, "Wu")];
    let related = vec![Related { address: B.to_string(), chain: 10, instance: "0x1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9f3c".into(), number: "OP \u{b7} 0x1a2b3c4d\u{2026}9f3c".into() }];
    assert_eq!(search(&book, &related, "").len(), 2);
    assert_eq!(search(&book, &related, "lin").iter().map(|h| h.entry.label.clone()).collect::<Vec<_>>(), ["Lin"]);
    assert_eq!(search(&book, &related, "0x2222").iter().map(|h| h.entry.label.clone()).collect::<Vec<_>>(), ["Wu"]);
    let by_number = search(&book, &related, "OP · 0x1a2b");
    assert_eq!(by_number.len(), 1);
    assert_eq!((by_number[0].entry.label.as_str(), by_number[0].orders.len()), ("Wu", 1));
    assert!(search(&book, &related, "9f3").is_empty(), "under four characters no order is searched");
    assert_eq!(search(&book, &related, "7e8f9f3c").len(), 1, "a slice of the full order address finds it");
}
