mod common;
use common::*;

#[test]
fn a_flow_written_while_another_setting_is_changed_is_not_lost() {
    let (data, _s) = home("turn");
    let rounds = 24;
    let threads: Vec<_> = (0..rounds)
        .map(|n| {
            let data = data.clone();
            std::thread::spawn(move || {
                if n % 2 == 0 {
                    eravon_vault::store::change_identity(&data, SELLER, |t| t.flows.push(eravon_store::settings::Flow { id: format!("f-{n}"), kind: "eth-deposit".into(), from: 1, to: 10, ..Default::default() })).expect("the flow lands");
                } else {
                    eravon_vault::store::change_identity(&data, SELLER, |t| t.company = format!("/d/{n}")).expect("the setting lands");
                }
            })
        })
        .collect();
    for t in threads {
        t.join().expect("no thread panicked");
    }
    let back = eravon_vault::store::read_identity(&data, SELLER).expect("reads back");
    let mut ids: Vec<String> = back.flows.iter().map(|f| f.id.clone()).collect();
    ids.sort();
    let mut want: Vec<String> = (0..rounds).filter(|n| n % 2 == 0).map(|n| format!("f-{n}")).collect();
    want.sort();
    assert_eq!(ids, want, "victim: a person whose in-flight move vanishes because a settings change at the same moment wrote over it");
    assert!(back.company.starts_with("/d/"));
    let _ = std::fs::remove_dir_all(&data);
}
