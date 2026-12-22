mod common;

use common::{node, ok, Home, Scene};

fn included(status: u64) -> Option<String> {
    Some(format!("{{\"blockNumber\":\"0x40\",\"gasUsed\":\"0x5208\",\"status\":\"0x{status:x}\",\"transactionHash\":\"0x00\"}}"))
}

#[test]
fn a_write_of_this_home_that_landed_holds_the_next_commands_reads_to_its_block() {
    let h = Home::new("rerun-floor");
    let n = node();
    let plan = |head: &str| {
        n.set(Scene { head: ok(&format!("\"{head}\"")), ..Scene::default() });
        let mut a = h.send_args(&n);
        let at = a.iter().position(|x| *x == "--send").expect("the send flag");
        a.drain(at..at + 2);
        h.run(&a, |_| {})
    };
    let floor = h.machine().join("read-floor.json");
    let r = plan("0x3f");
    assert_eq!((r.code, floor.exists()), (0, false), "no write landed: a read answers at once and writes no floor: {} {}", r.text, r.err);
    n.set(Scene { holds: true, ..Scene::default() });
    let _ = h.send(&n);
    n.set(Scene { receipt: included(1), ..Scene::default() });
    let r = h.send(&n);
    assert_eq!(r.code, 0, "{}", r.text);
    let kept = std::fs::read_to_string(&floor).expect("the landed write leaves its block in this home");
    assert!(kept.contains("\"block\":64") && kept.contains("\"marks\":[\"0x") && kept.contains("\"salt\":\"0x") && !kept.contains("127.0.0.1") && kept.contains("\"chain\":31337"), "{kept}");
    let r = plan("0x3f");
    assert_ne!(r.code, 0, "victim: a buyer who confirmed and at once reads, shown the state before it from a node behind the block: {}", r.text);
    assert!(r.text.contains("behind") && r.text.contains("64"), "refused naming the node behind and the block: {}", r.text);
    assert_eq!(std::fs::read_to_string(&floor).expect("kept"), kept, "a read writes nothing to the floor");
    let r = plan("0x40");
    assert_eq!(r.code, 0, "the node at the block: answered: {} {}", r.text, r.err);
    let at = kept.split("\"at\":").nth(1).and_then(|x| x.split([',', '}']).next()).expect("the time it was kept").to_string();
    std::fs::write(&floor, kept.replacen(&format!("\"at\":{at}"), "\"at\":1000", 1)).expect("aged");
    let r = plan("0x3f");
    assert_eq!(r.code, 0, "a floor past its time holds nothing: {} {}", r.text, r.err);
}
