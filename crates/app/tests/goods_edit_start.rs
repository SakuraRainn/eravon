#![cfg(unix)]

mod common;

use common::{Home, PHRASE, PIN};

const NOW: &str = "1758412800";
const OP_USDC: &str = "0x0b2c639c533813f4aa9d7837caf62653d097ff85";

fn opened<R>(h: &Home, f: impl FnOnce() -> R) -> R {
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("the vault opens in this process");
    let r = f();
    drop(s);
    eravon_store::writer::let_go(h.data_s());
    r
}

fn editing(h: &Home, id: &str) -> (String, String) {
    opened(h, || {
        let d = eravon_goods::goods::load_edit(h.data_s(), &h.address, id).unwrap_or_else(|e| panic!("{id} is kept: {e:?}"));
        (d.name, d.price)
    })
}

fn live(h: &Home, id: &str) -> (String, String) {
    opened(h, || {
        let d = eravon_goods::goods::load(h.data_s(), &h.address, id).unwrap_or_else(|e| panic!("{id} is kept: {e:?}"));
        (d.name, d.price)
    })
}

fn on_sale_with_an_edit(h: &Home, id: &str, name: &str) {
    opened(h, || {
        let mut d = eravon_goods::goods::load(h.data_s(), &h.address, id).expect("the product");
        d.name = name.to_string();
        let s = eravon_vault::store::open_write(h.data_s(), "t", 1_758_412_801).expect("writable");
        let rec = s.get(&h.address, eravon_store::seam::Box_::Products, id).expect("the record");
        let mut fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| k != "editing" && k != "draft").cloned().collect();
        fields.push(("draft".to_string(), "false".to_string()));
        fields.push(("editing".to_string(), "draft".to_string()));
        s.put(&h.address, eravon_store::record::Kind::Product, id, &fields, &[(eravon_goods::goods::PART_EDIT.to_string(), d.seal())], 1_758_412_801).expect("the edit is kept beside the product on sale");
    });
}

#[test]
fn a_change_of_a_product_from_the_command_line_starts_from_its_saved_edit_and_keeps_each_change() {
    let mut h = Home::bare("goods-edit-start");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address").to_ascii_lowercase();
    // SAFETY: this test binary holds one test; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    opened(&h, || {
        eravon_vault::store::change_home(h.data_s(), &h.address, |home| {
            let c = eravon_seal::ground::Chain { nodes: vec!["http://127.0.0.1:9".to_string()], ..eravon_seal::ground::Chain::new(10, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) };
            eravon_vault::chains::put(home, c, eravon_vault::chains::Measured::default());
        })
        .expect("a chain with a node nobody answers");
    });
    let draft = h.root.join("draft.json");
    std::fs::write(&draft, format!(r#"{{"cands":[],"deliveryNote":"","description":"一件","ladder":[{{"name":"驳回","pct":"0"}},{{"name":"全额","pct":"100"}}],"name":"旧名","price":"1","t1":"7","t2":"3","token":"{OP_USDC}","v":"eravon.goods.draft/1"}}"#)).expect("a draft");
    let draft = draft.to_str().expect("utf-8").to_string();
    let run = |verb: &str, id: &str, more: &[&str]| {
        let mut args = vec![verb, "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--chain", "10", "--id", id];
        args.extend_from_slice(more);
        h.run(&args, |_| {})
    };
    for id in ["on-sale", "plain"] {
        let r = run("seller-product-new", id, &["--draft-file", draft.as_str()]);
        assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    }
    on_sale_with_an_edit(&h, "on-sale", "存下的新名");
    let r = run("seller-product-edit", "on-sale", &["--price", "2"]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(editing(&h, "on-sale"), ("存下的新名".to_string(), "2".to_string()), "victim: a seller whose saved change to a product on sale is dropped by the next change from the command line");
    let r = run("seller-product-edit", "on-sale", &["--title", "再改的名"]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!(editing(&h, "on-sale"), ("再改的名".to_string(), "2".to_string()), "two changes one after the other: both stand");
    assert_eq!(live(&h, "on-sale").0, "旧名", "what is on sale stays as it was until it is published");
    let r = run("seller-product-edit", "plain", &["--price", "5"]);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!((live(&h, "plain"), editing(&h, "plain")), (("旧名".to_string(), "5".to_string()), ("旧名".to_string(), "5".to_string())), "a product with no saved edit changes as before");
}
