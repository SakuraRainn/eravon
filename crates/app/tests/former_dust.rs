mod common;

use common::*;
use eravon_cli::shared::Leaves;

const OFFICE: &str = "0x00000000000000000000000000000000000000a1";
const FORMER: &str = "0x00000000000000000000000000000000000000a2";

const BASE: u128 = 1_000_000_000;
const TIP: u128 = 100_000_000;

fn wire(chain: u64, scene: Scene) -> (Node, eravon_cli::shared::Wire) {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let n = node();
    n.set(scene);
    let w = eravon_cli::shared::Wire {
        t: eravon_chain::transport::Auto::web_roots().expect("a transport"),
        table: eravon_chain::table::Table::new(chain, vec![n.url.clone()]).expect("a table"),
        source: eravon_cli::home::Source::Inline,
        chain_id: chain,
        logic: String::new(),
        registries: Vec::new(),
    };
    (n, w)
}

fn scene(chain: u64, native: u128) -> Scene {
    Scene { chain: Some(chain), natives: vec![(FORMER.to_string(), format!("\"0x{native:x}\""))], ..Scene::default() }
}

#[test]
fn what_a_move_out_leaves_on_the_former_key_is_dust_on_an_l1_and_on_an_op_chain_and_no_fee_is_asked() {
    const HAD: u128 = 5_000_000_000_000_000;
    for chain in [1u64, 10] {
        let (n, w) = wire(chain, scene(chain, HAD));
        let mut sent: Option<(u128, u128)> = None;
        let mut post = |p: &eravon_cli::former::Post<'_>| -> eravon_cli::fault::R<String> {
            sent = Some((p.value.parse().expect("an amount"), p.opts.l1_fee.as_deref().unwrap_or("0").parse().expect("a fee")));
            Ok(format!("0x{:064x}", 1))
        };
        let m = eravon_cli::former::run(&w, FORMER, OFFICE, &[], true, &eravon_cli::send::Opts::default(), &mut post, &|| true);
        assert!(m.stop.is_none(), "{chain}: {:?}", m.stop);
        let (value, l1) = sent.expect("sent");
        let dust = HAD - value - 21_000 * (BASE + TIP) - l1;
        assert!(dust > 21_000 * BASE, "{chain}: more than a plain transfer's base fee is left: {dust}");
        n.set(scene(chain, dust));
        let before = n.asked("eth_feeHistory");
        assert_eq!(eravon_cli::shared::former_leaves(&w, None, &Ok::<_, ()>(dust.to_string())), Leaves::Cannot, "{chain}: victim: a seller shown coin on a former key that no move can take out, {dust} wei, after every move out");
        assert_eq!(eravon_cli::shared::former_leaves(&w, None, &Ok::<_, ()>(HAD.to_string())), Leaves::Can, "{chain}: a refund paid to the former key is listed");
        assert_eq!(eravon_cli::shared::former_leaves(&w, Some(TOKEN), &Ok::<_, ()>("1".to_string())), Leaves::Can, "{chain}: a token always is");
        assert_eq!(eravon_cli::shared::former_leaves(&w, Some(TOKEN), &Ok::<_, ()>("0".to_string())), Leaves::Cannot);
        assert_eq!(n.asked("eth_feeHistory"), before, "{chain}: no fee is asked to tell it");
    }
}

#[test]
fn a_row_the_move_would_refuse_for_its_fee_is_not_listed() {
    let have = 31_500 * (2 * BASE + TIP) - 1;
    for chain in [1u64, 10] {
        let (_n, w) = wire(chain, scene(chain, have));
        let m = eravon_cli::former::run(&w, FORMER, OFFICE, &[], true, &eravon_cli::send::Opts::default(), &mut |_| Ok(String::new()), &|| true);
        assert!(m.sent.is_empty() && m.stop.is_some(), "{chain}: the move is refused: {:?}", m.moved);
        assert_eq!(eravon_cli::shared::former_leaves(&w, None, &Ok::<_, ()>(have.to_string())), Leaves::Cannot, "{chain}: victim: one shown a row on a former key whose move is refused every time");
    }
}

#[test]
fn dust_is_let_be_where_one_node_refuses_every_question_and_two_stand_a_block_apart() {
    eravon_chain::patience::set_waits(Some(std::time::Duration::ZERO));
    let gwei_thousandth = "0xf4240";
    for (chain, dust) in [(11_155_111u64, 19_435_332_000u128), (11_155_420, 15_760_500_000), (84_532, 15_760_500_000)] {
        let (refuses, a, b) = (node(), node(), node());
        let at = |head: &str| Scene { head: ok(&format!("\"{head}\"")), base: Some(gwei_thousandth), ..scene(chain, dust) };
        a.set(at("0x40"));
        b.set(at("0x41"));
        refuses.set(Scene { fail: vec!["eth_blockNumber", "eth_getBlockByNumber", "eth_getCode", "eth_call", "eth_getBalance", "eth_feeHistory"], ..scene(chain, dust) });
        let w = eravon_cli::shared::Wire {
            t: eravon_chain::transport::Auto::web_roots().expect("a transport"),
            table: eravon_chain::table::Table::new(chain, vec![refuses.url.clone(), a.url.clone(), b.url.clone()]).expect("a table"),
            source: eravon_cli::home::Source::Inline,
            chain_id: chain,
            logic: String::new(),
            registries: Vec::new(),
        };
        let _action = eravon_chain::action::open(None);
        assert_eq!(eravon_cli::shared::former_leaves(&w, None, &Ok::<_, ()>(dust.to_string())), Leaves::Cannot, "{chain}: victim: one shown a row on a former key that nothing can move out");
    }
}

#[test]
fn dust_is_told_from_the_kept_readings_once_the_fee_is_in_them_and_until_then_it_is_said_unread() {
    use eravon_chain::recall::{within, Recall, Store};
    for chain in [1u64, 10, 11_155_420] {
        let (_n, w) = wire(chain, scene(chain, 1));
        let mut store = Store::fresh(chain);
        store.set_head(0x40, 1, Some(u64::try_from(BASE).expect("a fee")), eravon_chain::read::Agreement::Agreed, 2);
        let look = |store: &Store, have: u128| {
            let r = Recall::over(std::sync::Arc::new(store.clone()));
            let leaves = within(&r, || eravon_cli::shared::former_leaves(&w, None, &Ok::<_, ()>(have.to_string())));
            (leaves, r.take_wanted())
        };
        let (first, mut wants) = look(&store, 15_760_500_000);
        assert_eq!(first, Leaves::Unread, "{chain}: nothing kept yet: victim: one offered a button that is refused each time");
        for _ in 0..6 {
            for x in &wants {
                store.fetch(&w.t, &w.table, x).expect("read");
            }
            wants = look(&store, 15_760_500_000).1;
        }
        assert!(wants.is_empty(), "{chain}: every question it asks is one the kept readings hold: {wants:?}");
        assert_eq!(look(&store, 15_760_500_000).0, Leaves::Cannot, "{chain}: victim: one whose former key keeps a row nothing can move out");
        let (more, asked) = look(&store, 5_000_000_000_000_000);
        assert_eq!((more, asked.is_empty()), (Leaves::Can, true), "{chain}: another balance asks nothing new");
    }
}

#[test]
fn a_fee_no_node_answers_leaves_the_row_unread_and_not_movable() {
    let (_n, w) = wire(10, Scene { fail: vec!["eth_getBlockByNumber", "eth_call", "eth_feeHistory"], ..scene(10, 5) });
    assert_eq!(eravon_cli::shared::former_leaves(&w, None, &Ok::<_, ()>("5000000000000000".into())), Leaves::Unread);
    assert_eq!(eravon_cli::shared::former_leaves(&w, None, &Err::<String, _>(())), Leaves::Unread);
}
