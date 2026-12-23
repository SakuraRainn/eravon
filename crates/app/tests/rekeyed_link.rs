mod common;

use common::board::{hex, opened, shop, Shop, Signed, ENDS, LATER, THIEF};
use common::{Home, PIN};

const NEXT: &str = "0x00000000000000000000000000000000000000d9";
const RETIRED: &str = "E_P3_OFFER_RETIRED";

fn wire(s: &Shop) -> eravon_cli::shared::Wire {
    let t = eravon_chain::transport::Auto::web_roots().expect("a transport").with_timeout(std::time::Duration::from_secs(5));
    eravon_cli::shared::Wire { t, table: eravon_chain::endpoints::Table::new(1, vec![s.url.clone()]).expect("a table"), source: eravon_cli::home::Source::Inline, chain_id: 1, logic: eravon_literals::constants::STANDARD_TABLE.logic.to_string(), registries: Vec::new() }
}

fn token(f: eravon_cli::fault::Fault) -> String {
    match f {
        eravon_cli::fault::Fault::Down { token, .. } => token,
        f => f.name().to_string(),
    }
}

fn put_out(s: &Shop, nonce: u64, buyer_may_open: bool) -> (Signed, String) {
    let sign = |b: &[u8]| eravon_goods::sign::sign_all(&s.signer(), b).expect("signed");
    posted(s, &s.h.address, nonce, buyer_may_open, &sign)
}

fn posted(s: &Shop, seller: &str, nonce: u64, buyer_may_open: bool, sign: &dyn Fn(&[u8]) -> Vec<String>) -> (Signed, String) {
    let v = s.version_as(seller, nonce, seller, ENDS, buyer_may_open, sign);
    let tx = s.board.lock().unwrap().put(seller, eravon_terms::doc::terms_hash(&v.terms), v.listing.clone());
    let link = eravon_goods::link::link_of(1, &tx, &v.listing).expect("a link");
    (v, link)
}

#[test]
fn once_the_seller_changed_the_key_no_link_sent_before_takes_a_new_order_on_any_road_and_no_money_moves() {
    let s = shop();
    let me = s.h.address.clone();
    let buyer = Home::new("rekeyed-buyer");
    let w = wire(&s);
    let sw = eravon_watch::Wire { t: &w.t, table: &w.table, chain_id: 1, logic: &w.logic, registries: &w.registries };
    let gate = |v: &Signed| {
        let p = eravon_link::listing::listing(&v.listing).expect("a listing");
        eravon_cli::buyer::stands(&sw, &v.listing, &p, &buyer.address, 0, &eravon_cli::buyer::Money::None).map_err(token)
    };
    let rows = [("a product in the default setting", put_out(&s, 1, false)), ("one a buyer may open", put_out(&s, 2, true)), ("one a former version registered at the key change", put_out(&s, 3, true))];
    for (what, (v, _)) in &rows {
        assert_eq!(gate(v), Ok(()), "{what}: the seller's key is in office, the link pays");
    }
    let digest = |v: &Signed| hex(&eravon_terms::derive::offer_digest_at(&eravon_terms::doc::terms(&v.terms).expect("terms"), 0).expect("an offer"));
    {
        let mut b = s.board.lock().unwrap();
        b.current.push((me.clone(), NEXT.into()));
        b.consented.push(digest(&rows[2].1 .0));
    }
    for (what, (v, link)) in &rows {
        assert_eq!(gate(v), Err(RETIRED.to_string()), "victim: a buyer holding the link of {what}, paying a key the seller has left");
        let p = eravon_link::listing::listing(&v.listing).expect("a listing");
        let o = eravon_cli::shared::order_of(p.terms_text.as_bytes(), 0, &buyer.address, &buyer.address, ENDS - 1, eravon_standard::order::NO_PREV).expect("an order");
        let said = |g: &eravon_cli::buyer::Gate| g.refusal().map(|r| r.name.clone()).unwrap_or_default();
        let unpaid = eravon_cli::buyer::pay_gate(&sw, &o);
        assert!(!unpaid.signs() && !unpaid.pays() && said(&unpaid) == RETIRED, "victim: one whose order on {what} was signed before the change and is paid after it: {unpaid:?}");
        let at = o.derive(1, &p.logic).expect("its budget address").instance;
        s.board.lock().unwrap().held.push((at, 400));
        let part = eravon_cli::buyer::pay_gate(&sw, &o);
        assert_ne!(said(&part), RETIRED, "victim: a buyer with money in an order on {what}, who cannot pay the rest");
        let signed = buyer.run(&["buyer-order-sign", "--data", buyer.data_s(), "--writer", "t", "--now", LATER, "--passcode", PIN, "--chain", "1", "--endpoint", &s.url, "--log-index", &s.url, "--link", link, "--candidate", "0"], |_| {});
        assert!(signed.code != 0 && format!("{}{}", signed.text, signed.err).contains(RETIRED), "{what}: {} {}", signed.text, signed.err);
        let shown = opened(&buyer, &s, link);
        assert_eq!(shown.out.member("choosable").and_then(|c| c.as_arr()).map(Vec::len), Some(0), "{what}: {}", shown.text);
    }
    let by_next = |d: &[u8; 32]| eravon_terms::sig::sign_secp256k1(&THIEF, d).expect("signs");
    let next = by_next(&[1; 32]).1.to_ascii_lowercase();
    s.board.lock().unwrap().current = vec![(me.clone(), next.clone())];
    let (again, _) = posted(&s, &next, 9, false, &|b| vec![by_next(&eravon_terms::derive::offer_digest_at(&eravon_terms::doc::terms(b).expect("terms"), 0).expect("an offer")).0]);
    assert_eq!(gate(&again), Ok(()), "victim: a seller who published again under the new key and whose new link takes no order");
    assert_eq!(gate(&rows[0].1 .0), Err(RETIRED.to_string()));
    assert!(s.board.lock().unwrap().sent.is_empty(), "not one transaction went out");
}
