use eravon_literals::json::Out;
use eravon_orders::table::{search, Row};
use eravon_orders::when;

const AT: u64 = 1_790_293_572;

fn row(placed: u64) -> Row {
    Row {
        chain_id: 1,
        instance: String::new(),
        case_id: String::new(),
        record: String::new(),
        number: "R-1".into(),
        buyer: String::new(),
        party: String::new(),
        label: String::new(),
        product: String::new(),
        amount: String::new(),
        token: String::new(),
        status: Err(eravon_orders::why("E_ORDERS_NONE", "-")),
        deadline: 0,
        placed,
        block: None,
        chain: None,
        local: None,
        handed: false,
        note: String::new(),
        seen: Default::default(),
        terms_hash: String::new(),
        decimals: None,
        past: false,
        logic: String::new(),
        series: None,
    }
}

fn placed(o: &Out) -> String {
    let Out::O(m) = o else { panic!("a row is an object") };
    m.iter().find_map(|(k, v)| match (*k, v) { ("placed", Out::S(s)) => Some(s.clone()), _ => None }).expect("the row says when it was placed")
}

#[test]
fn the_day_an_order_is_answered_with_is_the_day_a_date_search_files_it_under() {
    assert!(when::inject(when::Probe::Offset(8 * 3600)), "the stand-in zone is given before any read");
    for (zone, day) in [(when::Zone::Utc, "2026-09-24"), (when::Zone::System, "2026-09-25")] {
        when::set(zone);
        let rows = [row(AT)];
        let said = placed(&eravon_cli::deskops::orderpage::page_row(&rows[0], &[]));
        assert_eq!(said, day, "{zone:?}: the day of the zone chosen");
        assert_eq!(search(&rows, "", &said, &said).map(|v| v.len()).ok(), Some(1), "victim: a seller east of UTC who searches by the day the order shows, just after midnight: {zone:?}");
    }
}
