use app::house::home::Home;
use eravon_home::notes::{Kind, note_on};

#[test]
fn the_home_of_two_chains_keeps_each_chains_income_and_each_chains_note() {
    let usdc = |chain| eravon_home::cards::Income { chain, token: "usdc".into(), decimals: Some(6), total: "5000000".into(), count: 1 };
    let order = format!("0x{}", "aa".repeat(20));
    let data = eravon_vault::testing::fresh();
    let me = format!("0x{}", "bb".repeat(20));
    let mut parts = Vec::new();
    for chain in [1u64, 10] {
        let mut h = Home::open_on(&data, &me, chain);
        h.cards.income = Ok(vec![usdc(chain)]);
        h.notes = Ok(vec![note_on(chain, Kind::Deliver, "1", &order, String::new(), 10)]);
        h.marks = Vec::new();
        parts.push(h);
    }
    let home = Home::merge(parts, &[1, 10]);
    let income: Vec<(u64, String, String)> = home.cards.income.expect("both chains read").into_iter().map(|i| (i.chain, i.token, i.total)).collect();
    assert_eq!(income, vec![(1, "usdc".to_string(), "5000000".to_string()), (10, "usdc".to_string(), "5000000".to_string())], "victim: a seller whose income on two chains is summed into one coin");
    let notes = home.notes.expect("both chains read");
    assert_eq!(notes.iter().map(|n| n.chain).collect::<Vec<_>>(), vec![1, 10], "the same order's alert on two chains is two alerts");
    assert_eq!(home.badge, 2);
}
