#![cfg(unix)]

mod common;

use common::{Home, PHRASE, PIN};

const NOW: &str = "1758412800";
const OP_USDC: &str = "0x0b2c639c533813f4aa9d7837caf62653d097ff85";

fn cells(h: &Home, id: &str) -> (Option<bool>, Option<bool>) {
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("the vault opens in this process");
    let d = eravon_goods::goods::load(h.data_s(), &h.address, id).unwrap_or_else(|e| panic!("{id} is kept on disk: {e:?}"));
    drop(s);
    eravon_store::writer::let_go(h.data_s());
    (d.auto_open, d.auto_relist)
}

#[test]
fn a_new_product_takes_its_own_open_and_relist_switches_and_keeps_them_with_its_save() {
    let mut h = Home::bare("goods-switches");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address").to_ascii_lowercase();
    // SAFETY: this test binary holds one test; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("the vault opens in this process");
    eravon_vault::store::change_home(h.data_s(), &h.address, |home| {
        let c = eravon_seal::ground::Chain { nodes: vec!["http://127.0.0.1:9".to_string()], ..eravon_seal::ground::Chain::new(10, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) };
        eravon_vault::chains::put(home, c, eravon_vault::chains::Measured::default());
    })
    .expect("a chain with a node nobody answers");
    drop(s);
    eravon_store::writer::let_go(h.data_s());
    let draft = h.root.join("draft.json");
    std::fs::write(&draft, format!(r#"{{"cands":[],"deliveryNote":"","description":"一件","ladder":[{{"name":"驳回","pct":"0"}},{{"name":"全额","pct":"100"}}],"name":"带开关的货","price":"1","t1":"7","t2":"3","token":"{OP_USDC}","v":"eravon.goods.draft/1"}}"#)).expect("a draft");
    let draft = draft.to_str().expect("utf-8").to_string();
    let run = |verb: &str, id: &str, more: &[&str]| {
        let mut args = vec![verb, "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", "10", "--id", id];
        if verb == "seller-product-new" {
            args.extend(["--draft-file", draft.as_str()]);
        }
        args.extend_from_slice(more);
        h.run(&args, |_| {})
    };
    for (id, more, want) in [
        ("p-relist", &["--auto-relist", "false"][..], (None, Some(false))),
        ("p-open", &["--auto-open", "true"][..], (Some(true), None)),
        ("p-both", &["--auto-open", "false", "--auto-relist", "true"][..], (Some(false), Some(true))),
    ] {
        let r = run("seller-product-new", id, more);
        assert_eq!(r.code, 0, "victim: a seller who creates {id} and sets its switches in the same command, and is told the product is missing: {} {}", r.text, r.err);
        assert_eq!(cells(&h, id), want, "{id}: the switches given at creation are the ones kept");
    }
    let r = run("seller-product-edit", "p-both", &["--auto-open", "true"]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(cells(&h, "p-both"), (Some(true), Some(true)), "an edit of a kept product changes the switch it names");
}
