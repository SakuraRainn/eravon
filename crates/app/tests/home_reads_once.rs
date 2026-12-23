mod common;

use common::{node, Home, Scene, PIN};
use eravon_store::record::Kind;

const NOW: u64 = 1_758_412_900;

fn put(h: &Home, from: usize, to: usize) {
    let s = eravon_vault::store::open_write(h.data_s(), "t", NOW).expect("writable");
    let f = |k: &str, v: &str| (k.to_string(), v.to_string());
    let me = &h.address;
    let draft = eravon_goods::draft::Draft::default().seal();
    for n in from..to {
        let id = format!("p-{n:04}");
        for v in ["1", "2"] {
            s.put(me, Kind::TermsDocument, &format!("terms-{id}-v{v}"), &[f("termsHash", "0x01")], &[(eravon_goods::goods::PART_TERMS.into(), b"{}".to_vec())], NOW).expect("the terms");
            s.put(me, Kind::Payload, &eravon_goods::goods::listing_id(&id, v.parse().expect("a number")), &[f("expiry", "1958412900"), f("version", v), f("link", "eravon://pay"), f("postedTx", "0x02"), f("postedHash", "0x03")], &[], NOW).expect("the listing");
        }
        let fields = [f("title", "p"), f("draft", "false"), f("version", "2"), f("listed", "true"), f("chainId", "1"), f("termsHash", "0x01"), f("termsId", &format!("terms-{id}-v2")), f(eravon_goods::goods::relist::RELIST, "payout")];
        s.put(me, Kind::Product, &id, &fields, &[(eravon_goods::goods::PART_DRAFT.into(), draft.clone())], NOW).expect("the product");
    }
    drop(s);
    eravon_store::writer::let_go(h.data_s());
}

fn put_orders(h: &Home, me: &str, from: usize, to: usize) {
    let s = eravon_vault::store::open_write(h.data_s(), "t", NOW).expect("writable");
    let f = |k: &str, v: &str| (k.to_string(), v.to_string());
    let pack = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/link-corpus/packs/p001_ok.json")).expect("a pack");
    for n in from..to {
        s.put(me, Kind::OrderFile, &format!("o-{n:04}"), &[f("instance", &format!("0x{:040x}", n + 1)), f("mode", "key"), f("caseId", &format!("0x{:064x}", n + 1))], &[("pack.json".into(), pack.clone())], NOW).expect("the order");
    }
    drop(s);
    eravon_store::writer::let_go(h.data_s());
}

#[derive(Debug)]
struct Pass {
    page: &'static str,
    lists: u64,
    opens: u64,
    ms: u128,
}

fn passes(h: &Home, s: &eravon_vault::session::Session, seller: &str, buyer: &str) -> Vec<Pass> {
    let data = h.data_s();
    let _road = eravon_vault::reads::Road::begin();
    let mut out = Vec::new();
    let mut one = |page: &'static str, f: &dyn Fn()| {
        eprintln!("PAGE {page}");
        let (lists, opens, at) = (eravon_vault::reads::lists(), eravon_vault::reads::opens(), std::time::Instant::now());
        f();
        out.push(Pass { page, lists: eravon_vault::reads::lists() - lists, opens: eravon_vault::reads::opens() - opens, ms: at.elapsed().as_millis() });
    };
    one("seller home", &|| drop(app::house::home::Home::open_on(data, seller, 1)));
    one("goods", &|| drop(app::house::seller::Goods::read_on(data, seller, 1, NOW)));
    one("goods list", &|| drop(app::house::seller::Goods::local(data, seller)));
    one("seller orders", &|| drop(app::house::orders::Orders::table_only_on(data, seller, 1)));
    one("seller export", &|| drop(app::house::export::Export::open(s, data, seller, false)));
    one("seller wallet", &|| drop(app::house::wallet::Wallet::open(s, data, seller, true)));
    one("selling here", &|| drop(eravon_goods::goods::selling_on(data, seller, 1, NOW)));
    one("buyer home", &|| drop(app::house::buyer_home::BHome::open_on(s, data, buyer, 1)));
    one("buyer orders", &|| drop(app::house::buyer_orders::BOrders::load(s, data, buyer)));
    one("buyer export", &|| drop(app::house::export::Export::open(s, data, buyer, true)));
    one("buyer wallet", &|| drop(app::house::wallet::Wallet::open(s, data, buyer, false)));
    out
}

fn on_sale(h: &Home) -> u64 {
    app::house::home::Home::open_on(h.data_s(), &h.address, 1).goods.unwrap_or_else(|e| panic!("{e:?}"))
}

#[test]
fn every_page_lists_the_records_a_fixed_number_of_times_and_a_still_disk_is_not_read_again() {
    let mut h = Home::bare("reads-once");
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", "1758412800", "--passcode", PIN, "--phrase", common::PHRASE], |_| {});
    assert_eq!(made.code, 0, "{} {}", made.text, made.err);
    h.address = made.get("address");
    let n = node();
    n.set(Scene { chain: Some(1), ..Scene::default() });
    // SAFETY: this test is the only one in its process; every read below takes the home it names.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
    let buyer = eravon_vault::accounts::other_seat(h.data_s(), &h.address).expect("the identity's buyer seat");
    for me in [&h.address, &buyer] {
        eravon_vault::store::change_home(h.data_s(), me, |s| {
            let here = eravon_seal::ground::Chain { nodes: vec![n.url.clone()], ..eravon_vault::chains::factory(&eravon_literals::constants::NETWORK_MAINNET) };
            eravon_vault::chains::only(s, here);
        })
        .expect("one chain on a node of this machine");
    }
    let few: usize = std::env::var("ERAVON_READS_ONCE").ok().and_then(|x| x.parse().ok()).unwrap_or(20);
    let shown = |n: usize, p: &[Pass]| p.iter().for_each(|x| println!("{n} · {} · {} lists · {} opens · {} ms", x.page, x.lists, x.opens, x.ms));
    let lay = |from: usize, to: usize| {
        put(&h, from, to);
        put_orders(&h, &buyer, from, to);
    };
    lay(0, few);
    let mut s = eravon_vault::session::Session::locked(h.data_s());
    s.unlock(PIN).expect("the vault opens");
    let _ = passes(&h, &s, &h.address, &buyer);
    let still = passes(&h, &s, &h.address, &buyer);
    shown(few, &still);
    assert_eq!(on_sale(&h), few as u64, "the goods are all on sale");
    lay(few, 2 * few);
    let moved = passes(&h, &s, &h.address, &buyer);
    let twice = passes(&h, &s, &h.address, &buyer);
    shown(2 * few, &moved);
    shown(2 * few, &twice);
    assert_eq!(on_sale(&h), 2 * few as u64);
    let grows: Vec<String> = still.iter().zip(&twice).filter(|(a, b)| a.lists != b.lists).map(|(a, b)| format!("{}: {} then {}", a.page, a.lists, b.lists)).collect();
    assert!(grows.is_empty(), "victim: one with many records whose idle window keeps a core busy; listings grow with the records: {grows:?}");
    let read: Vec<String> = still.iter().chain(&twice).filter(|x| x.opens > 0).map(|x| format!("{}: {}", x.page, x.opens)).collect();
    assert!(read.is_empty(), "nothing on disk moved, and it was read again: {read:?}");

    let id = "p-0000";
    let w = eravon_vault::store::open_write(h.data_s(), "t", NOW + 1).expect("writable");
    let old = w.get(&h.address, eravon_store::seam::Box_::Products, id).expect("the product");
    let fields: Vec<(String, String)> = old.fields.iter().map(|(k, v)| (k.clone(), if k == "listed" { "false".to_string() } else { v.clone() })).collect();
    w.put(&h.address, Kind::Product, id, &fields, &[], NOW + 1).expect("taken off sale");
    drop(w);
    eravon_store::writer::let_go(h.data_s());
    assert_eq!(on_sale(&h), 2 * few as u64 - 1, "victim: a seller shown what was on disk before the last change");

    app::keybox::lock();
    let r = eravon_vault::store::open_read(h.data_s()).expect("the folder is there");
    assert!(r.get(&h.address, eravon_store::seam::Box_::Products, id).is_err() && r.list(&h.address, eravon_store::seam::Box_::Products).is_err(), "victim: one who locks and whose records are still answered from memory");
}
