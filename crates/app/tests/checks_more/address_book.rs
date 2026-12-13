#[test]
fn the_address_book_window_names_no_seat_and_no_sidebar_place() {
    let text = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/window/house/addrbook.rs")).expect("the address book window");
    let code = super::code_only(&text);
    for word in ["Seat", "Seller", "Buyer", "seller", "buyer", "seat(", "Author", "Grantee", "Route::", "Place::", "View::", "HPage", "routing::", "house::action", "Step::"] {
        assert!(!code.contains(word), "the address book window names {word}: seats, the sidebar and the book's reads and writes are the product's ports");
    }
    for port in ["own_book()", "own_book_none_yet(", "own_book_party()", "own_book_write("] {
        assert!(code.contains(port), "the address book window reaches the product through {port}");
    }
}
