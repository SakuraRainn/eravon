mod common;

use common::{tree, Home, PIN};

const NOW: &str = "1758412900";

#[test]
fn the_retired_network_verb_is_a_misuse_that_names_the_verb_to_use_and_writes_nothing() {
    let h = Home::new("net-retired");
    let before = (tree(&h.data), tree(&h.home));
    for seat in ["seller", "buyer"] {
        let r = h.run(&[&format!("{seat}-settings-network"), "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", "11155111"], |_| {});
        assert_eq!(r.code, 2, "{seat}: a misuse: {} {}", r.text, r.err);
        assert!(r.text.trim().is_empty(), "{seat}: a misuse prints no JSON: {}", r.text);
        assert!(r.err.contains(&format!("{seat}-chain-add")), "{seat}: names the verb to use: {}", r.err);
    }
    assert!(before == (tree(&h.data), tree(&h.home)), "a retired verb writes nothing");
}

#[test]
fn through_the_desktop_the_retired_network_verb_is_the_same_misuse_as_run_directly() {
    let h = Home::new("net-retired-desk");
    let before = (tree(&h.data), tree(&h.home));
    for seat in ["seller", "buyer"] {
        let verb = format!("{seat}-settings-network");
        let direct = h.run(&[&verb, "--data", h.data_s(), "--chain", "11155111"], |_| {});
        let desk = h.run(&[&verb, "--desktop", h.data_s(), "--chain", "11155111"], |_| {});
        assert_eq!((desk.code, desk.text.as_str()), (2, ""), "{seat}: victim: a 0.1.0 script with --desktop is told to use chain-add, not sent to look at the desktop: {} {}", desk.text, desk.err);
        assert_eq!(desk.err, direct.err, "{seat}: the same words as run directly");
        assert!(desk.err.contains(&format!("{seat}-chain-add")) && !desk.err.contains("E_DESKTOP"), "{seat}: {}", desk.err);
    }
    assert!(before == (tree(&h.data), tree(&h.home)), "nothing written");
}

#[test]
fn a_node_whose_query_follows_its_host_is_refused_where_it_is_added_and_said_without_its_key() {
    const KEY: &str = "k3yAfterTheHost77";
    for spec in [format!("8453=https://node.example?apikey={KEY}"), format!("8453=https://node.example#{KEY}")] {
        let said = app::house::settings::node_typed(&spec).expect_err("refused when added");
        assert!(!said.to_lowercase().contains(&KEY.to_lowercase()), "{spec}: {said}");
        assert!(said.contains("node.example"), "{spec}: names the node: {said}");
    }
    app::house::settings::node_typed(&format!("8453=https://node.example/?apikey={KEY}")).expect("the form with / after the host is taken");
}
