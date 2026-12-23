mod common;

use common::board::{ENDS, FIRST_ENDS, JUDGE, THIEF, hex, led_to, opened, shop};
use common::Home;
use eravon_goods::goods::relist;
use eravon_goods::next;

#[test]
fn a_link_to_a_version_that_ended_leads_to_the_one_the_seller_published_after_it_by_the_record_sent_to_the_board_and_read_back_from_it() {
    let s = shop();
    let me = s.h.address.clone();
    let (v1, v2) = (s.version(1, &me, FIRST_ENDS, true), s.version(2, "0x00000000000000000000000000000000000000d4", ENDS, true));
    s.keep("p1", 1, &v1, FIRST_ENDS);
    let post = s.on_chain("seller-product-post", &["--id", "p1"]);
    assert_eq!(post.code, 0, "the first version goes on the board: {} {}", post.text, post.err);
    let old = post.get("link");
    assert!(!old.is_empty(), "{}", post.text);
    s.keep("p1", 2, &v2, ENDS);
    let up = s.on_chain("seller-product-refresh", &[]);
    let sent = s.next_posts();
    assert_eq!(sent.len(), 1, "the update sends one successor record: {} {}", up.text, up.err);
    let record = next::read(&sent[0].doc).expect("the record on the board reads");
    assert!(record.signed_by(&me) && record.rows.len() == 1 && record.rows[0].from.eq_ignore_ascii_case(&v1.terms_hash) && record.rows[0].to.eq_ignore_ascii_case(&v2.terms_hash), "{record:?}");

    let buyer = Home::new("successor-buyer");
    let r = opened(&buyer, &s, &old);
    assert_eq!((r.code, led_to(&r)), (0, v2.terms_hash.clone()), "victim: a buyer holding the link of a version that ended, left at a dead page: {} {}", r.text, r.err);

    let forged = s.version(9, "0x00000000000000000000000000000000000000ee", ENDS, false);
    {
        let mut b = s.board.lock().unwrap();
        let tx = b.put(JUDGE, eravon_terms::doc::terms_hash(&forged.terms), forged.listing.clone());
        let row = next::Row { from: v1.terms_hash.clone(), to: forged.terms_hash.clone(), nonce: 9, tx, hash: hex(&eravon_galeed::hash::sha256(&forged.listing)) };
        let doc = next::doc(1, eravon_literals::constants::BOARD, &[row], |d| Ok(eravon_terms::sig::sign_secp256k1(&THIEF, d).expect("signs").0)).expect("a record");
        b.put(&me, next::key(&me), doc);
    }
    let r = opened(&buyer, &s, &old);
    assert_eq!(led_to(&r), v2.terms_hash, "victim: a buyer led to a listing the seller never published, by a record poured into the seller's topic: {}", r.text);

    let v3 = s.version(3, "0x00000000000000000000000000000000000000d5", ENDS, true);
    {
        let mut b = s.board.lock().unwrap();
        let tx = b.put(&me, eravon_terms::doc::terms_hash(&v3.terms), v3.listing.clone());
        let row = next::Row { from: v1.terms_hash.clone(), to: v3.terms_hash.clone(), nonce: 3, tx, hash: hex(&eravon_galeed::hash::sha256(&v3.listing)) };
        let signer = s.signer();
        let (_, doc) = relist::next_call(1, &me, &[row], |d| eravon_goods::sign::sign_next(&signer, d)).expect("the seller's own record");
        b.put(&me, next::key(&me), doc);
    }
    let r = opened(&buyer, &s, &old);
    assert_eq!(led_to(&r), v3.terms_hash, "the seller's later record leads on: {}", r.text);
    s.board.lock().unwrap().put(JUDGE, next::key(&me), sent[0].doc.clone());
    let r = opened(&buyer, &s, &old);
    assert_eq!(led_to(&r), v3.terms_hash, "victim: a buyer led back to an older version by someone posting the seller's older record again: {}", r.text);
}
