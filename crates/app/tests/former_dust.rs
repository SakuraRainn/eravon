mod common;

use common::*;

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
        assert!(!eravon_cli::shared::former_movable(&w, None, &Ok::<_, ()>(dust.to_string())), "{chain}: victim: a seller shown coin on a former key that no move can take out, {dust} wei, after every move out");
        assert!(eravon_cli::shared::former_movable(&w, None, &Ok::<_, ()>(HAD.to_string())), "{chain}: a refund paid to the former key is listed");
        assert!(eravon_cli::shared::former_movable(&w, Some(TOKEN), &Ok::<_, ()>("1".to_string())), "{chain}: a token always is");
        assert!(!eravon_cli::shared::former_movable(&w, Some(TOKEN), &Ok::<_, ()>("0".to_string())));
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
        assert!(!eravon_cli::shared::former_movable(&w, None, &Ok::<_, ()>(have.to_string())), "{chain}: victim: one shown a row on a former key whose move is refused every time");
    }
}
