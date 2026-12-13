#![cfg(unix)]

mod common;

use common::{Home, PHRASE, PIN};
use eravon_goods::goods::Coin;

const NOW: &str = "1758412800";
const OWN: u64 = 99_992;
const OWN_COIN: &str = "0xacacacacacacacacacacacacacacacacacacacac";

fn page(h: &Home, id: &str) -> app::house::seller::GoodsEdit {
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("the vault opens in this process");
    let mut g = app::house::seller::Goods::blank(&h.address);
    g.open_one(h.data_s(), &h.address, id);
    let e = g.edit.clone().expect("the editor opens");
    drop(s);
    eravon_store::writer::let_go(h.data_s());
    e
}

#[test]
fn the_review_step_shows_each_other_pieces_coin_from_disk_as_soon_as_the_editor_opens() {
    let mut h = Home::bare("goods-piece-coin");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address").to_ascii_lowercase();
    // SAFETY: this test binary holds one test; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("the vault opens in this process");
    eravon_vault::store::change_home(h.data_s(), &h.address, |home| {
        let op = eravon_seal::ground::Chain { nodes: vec!["http://127.0.0.1:9".to_string()], ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_OP) };
        eravon_vault::chains::put(home, op, eravon_vault::chains::Measured::default());
        let own = eravon_seal::ground::Chain { nodes: vec!["http://127.0.0.1:9".to_string()], ..eravon_seal::ground::Chain::new(OWN, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) };
        eravon_vault::chains::put(home, own, eravon_vault::chains::Measured::default());
    })
    .expect("two more chains");
    let mut g = eravon_vault::store::read_global(h.data_s()).expect("the settings read");
    let mut table = eravon_vault::tokens::factory();
    table.push(eravon_store::settings::TokenRow { chain: OWN, address: OWN_COIN.into(), label: eravon_literals::units::short(OWN_COIN), decimals: Some(18), source: eravon_vault::tokens::FROM_CHAIN.into() });
    g.tokens = Some(table);
    eravon_vault::store::write_global(h.data_s(), &g).expect("the coin is listed on that chain");
    drop(s);
    eravon_store::writer::let_go(h.data_s());
    let usdc = |c: u64| eravon_vault::tokens::factory().into_iter().find(|r| r.chain == c && r.label == "USDC").map(|r| r.address).expect("USDC there");
    let draft = h.root.join("draft.json");
    std::fs::write(&draft, format!(r#"{{"cands":[],"deliveryNote":"","description":"一件","ladder":[{{"name":"驳回","pct":"0"}},{{"name":"全额","pct":"100"}}],"name":"三条链的货","price":"1","t1":"7","t2":"3","token":"{}","v":"eravon.goods.draft/1"}}"#, usdc(1))).expect("a draft");
    let save = |more: &[&str]| {
        let mut v = vec!["seller-product-save", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN];
        v.extend_from_slice(more);
        let r = h.run(&v, |_| {});
        assert_eq!(r.code, 0, "{} {}", r.text, r.err);
        r
    };
    let id = save(&["--draft-file", draft.to_str().expect("utf-8"), "--every-chain", "true"]).get("id");

    let e = page(&h, &id);
    assert_eq!(e.coin(h.data_s(), 1), None, "the lead piece's coin is the price cell's, not a cell of its own");
    assert_eq!(e.coin(h.data_s(), 10), Some(Coin::Follows(usdc(10))), "a coin the lead's symbol names there is shown and not picked");
    assert!(matches!(e.coin(h.data_s(), OWN), Some(Coin::Own(None, _))), "victim: a seller on a chain of their own; opened and not saved, that piece's coin can be picked: {:?}", e.coin(h.data_s(), OWN));

    save(&["--id", &id, "--chain-token", &format!("{OWN}={OWN_COIN}")]);
    let e = page(&h, &id);
    let got = e.coin(h.data_s(), OWN);
    assert!(matches!(&got, Some(Coin::Own(Some(a), _)) if a == OWN_COIN), "opened again: the coin set for that piece is shown and can still be changed: {got:?}");
}
