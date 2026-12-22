mod common;

use app::house::shell::{write_block, Shell, Table, Write};
use common::{node, Scene};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const GOOD: u64 = 31_337;
const HUNG: u64 = 4_242;

fn leg(on: u64, url: &str, name: &str) -> app::house::refresh::Leg {
    app::house::refresh::Leg { table: eravon_chain::endpoints::Table::new(on, vec![url.to_string()]).expect("a table"), refresh: None, name: name.to_string() }
}

fn gate(sh: &Shell, chain: u64) -> Option<&'static str> {
    write_block(false, Some(eravon_store::lock::Mode::Writer), false, false, true, sh.table_on(chain), Write::Chain(chain))
}

#[test]
fn a_hung_chain_lands_late_and_alone_while_the_other_lands_read_and_only_its_actions_are_held() {
    let good = node();
    good.set(Scene::default());
    let hung = node();
    hung.set(Scene { hang: vec!["eth_chainId", "eth_blockNumber", "eth_getBlockByNumber"], ..Scene::default() });
    let reading = Arc::new(Mutex::new(Vec::new()));
    let within = Duration::from_millis(800);
    let start = Instant::now();
    let mut landed = Vec::new();
    app::house::refresh::trip(vec![leg(GOOD, &good.url, "本机链"), leg(HUNG, &hung.url, "挂住的链")], within, reading.clone(), "0xme".to_string(), Arc::new(Mutex::new(Vec::new())), &|| true, |chain, name, tick, fault, late| {
        landed.push((chain, name, tick, fault, late, start.elapsed()));
    });
    let took = start.elapsed();
    assert_eq!(landed.len(), 2, "each chain lands once");
    let (_, _, tick, fault, late, at) = landed.iter().find(|l| l.0 == GOOD).cloned().expect("the good chain landed");
    assert!(tick.is_some() && fault.is_none() && !late, "victim: a seller whose good chain would wait on another chain's hung node: {fault:?}");
    assert!(at < within, "the good chain lands as soon as it is read, not at the time limit: {at:?}");
    let hung_landed = landed.iter().find(|l| l.0 == HUNG).cloned().expect("the hung chain landed");
    assert!(hung_landed.4 && hung_landed.2.is_none(), "the hung chain lands late, with nothing read");
    assert!(took < within + Duration::from_secs(3), "the trip ends at its time limit: {took:?}");
    let held: Vec<u64> = reading.lock().expect("the slots").iter().map(|(_, c)| *c).collect();
    assert_eq!(held, vec![HUNG], "the hung chain keeps its slot until its own read ends; the good chain's slot is free");

    let mut sh = Shell::default();
    let data = std::env::temp_dir().join(format!("ev-sync-each-{}", std::process::id())).display().to_string();
    assert!(app::house::sync::land(&mut sh, &data, GOOD, "本机链", tick, None), "the good chain lands read");
    app::house::sync::late(&mut sh, HUNG, &hung_landed.1);
    assert!(sh.failed_on(HUNG).is_some() && sh.failed_on(GOOD).is_none(), "the hung chain is the one said failed");
    assert!(sh.toasts.iter().any(|t| t.head.contains("挂住的链")), "the page names the hung chain: {:?}", sh.toasts);
    assert_eq!((sh.table_on(GOOD), sh.table_on(HUNG)), (Table::Ready, Table::Unread));
    assert_eq!(gate(&sh, GOOD), None, "an action on the good chain goes on");
    assert_eq!(gate(&sh, HUNG), Some("write.unread"), "victim: a buyer whose action would be judged on a chain read before it hung");
    assert!(app::house::sync::land(&mut sh, &data, HUNG, "挂住的链", landed.iter().find(|l| l.0 == GOOD).and_then(|l| l.2.clone()), None), "a later read of that chain");
    assert_eq!((gate(&sh, HUNG), sh.on(HUNG).map(|o| o.late)), (None, Some(false)), "once read again its actions go on");
}
