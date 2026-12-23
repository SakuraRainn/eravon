use super::bench::{address, alone, Bench, CASE_ID, INSTANCE, NOW, SELLER};
use super::bench_chain::stub::{Parties, Stub};
use super::bench_live::FLAG;
use super::evidence::{asked, run};
use crate::house::act::Act;
use crate::house::action::Action;
use crate::house::i18n::Lang;
use eravon_casepost::host::Host;
use eravon_casepost::post;
use eravon_literals::json::Out;
use eravon_store::vault::Seat;

pub(super) struct Desk {
    pub(super) b: Bench,
    pub(super) chain: Stub,
    seat: Seat,
}

fn text(o: &Out, k: &str) -> String {
    super::rows::text(o, k)
}

impl Desk {
    pub(super) fn new(tag: &str, seat: Seat) -> Desk {
        let b = Bench::new(tag);
        let other = address(&SELLER);
        let case_id = eravon_standard::order::b32_of("case", &format!("0x{:0>64}", CASE_ID.trim_start_matches("0x"))).expect("a case id");
        let (seller, buyer) = if seat == Seat::Buyer { (other, b.me.clone()) } else { (b.me.clone(), other) };
        let chain = Stub::start(Parties { seller: seller.clone(), buyer: buyer.clone(), sender: b.me.clone(), instance: INSTANCE.into(), case_id });
        eravon_vault::store::found_home(&b.data, &b.me, 1, false).expect("the home stands on chain 1");
        eravon_vault::store::write_endpoints(&b.data, &b.me, std::slice::from_ref(&chain.url)).expect("the stub is the node");
        eravon_vault::store::change_home(&b.data, &b.me, |s| {
            if let Some(c) = s.chain_mut(1) {
                c.log_indexes.clear();
                c.log_indexes_seeded.clear();
            }
        })
        .expect("no log index here");
        let facts = super::facts::CaseFacts {
            chain: 1,
            venue: INSTANCE.into(),
            case_id: format!("0x{:0>64}", CASE_ID.trim_start_matches("0x")),
            roles: "buyer,seller".into(),
            parties: vec![buyer.clone(), seller.clone()],
            seats: vec![(b.chain.judge.clone(), eravon_casepost::member::SEATED)],
            accepted: 0,
            current: vec![(buyer.clone(), buyer), (seller.clone(), seller)],
            phase: 3,
            events: Vec::new(),
            block: 9,
            read: NOW,
            ev_read: NOW,
        };
        super::facts::keep_case(&b.data, &b.me, &facts).expect("the case is read here");
        chain.on(|t| t.seats = vec![(b.chain.judge.clone(), 0, 1)]);
        Desk { b, chain, seat }
    }

    pub(super) fn say(&self, words: &str) -> String {
        post::send(&self.b.here(), &self.b.me, &self.b.case().kept(), "all", words, None).expect("this home sends").id
    }

    fn give(&self, now: u64, ids: &[&str], more: &[(&str, &str)]) -> Result<Out, String> {
        let joined = ids.join(",");
        let mut args = vec![("instance", INSTANCE), ("messages", joined.as_str()), ("wait", "1")];
        args.extend_from_slice(more);
        let q = asked(&Act::with(Action::MsgEvidence, &args)).expect("asked");
        let x = super::page::Ask { s: self.b.session.fork().expect("open"), data: self.b.data.clone(), me: self.b.me.clone(), seat: self.seat, now, one_act: true, live: false, pulled_once: std::sync::OnceLock::new() };
        run(x, &q)
    }

    fn lodge(&self, now: u64, ids: &[&str]) -> Out {
        self.give(now, ids, &[("send", "true")]).expect("submitted")
    }

    fn first(&self, now: u64, ids: &[&str]) -> Out {
        let sent = self.chain.sent();
        let one = self.lodge(now, ids);
        assert_eq!((super::rows::flag(&one, "ok"), super::rows::flag(&one, "already"), self.chain.sent()), (true, false, sent + 1), "{}", said(&one));
        one
    }

    fn again(&self, now: u64, ids: &[&str], one: &Out, when: &str) {
        let sent = self.chain.sent();
        let two = self.lodge(now, ids);
        assert_eq!(
            (super::rows::flag(&two, "already"), text(&two, "txHash"), text(&two, "manifest"), self.chain.sent()),
            (true, text(one, "txHash"), text(one, "manifest"), sent),
            "victim: a party who presses submit once more ({when}), pays a second fee and leaves the judge two copies on chain: {}",
            said(&two)
        );
        assert!(super::rows::flag(&two, "ok"), "{}", said(&two));
    }

    fn resign(&self, now: u64) {
        let h = self.b.here_at(now);
        assert!(post::publish(&h, &self.b.me, &h.set().expect("set up"), true).iter().all(|(_, ok)| *ok), "the binding is signed again");
    }
}

fn said(o: &Out) -> String {
    String::from_utf8(eravon_literals::json::write(o)).unwrap_or_default()
}

#[test]
fn the_same_messages_again_after_the_binding_was_signed_again_answer_the_first_transaction() {
    if !alone("house::post::evidence_live::the_same_messages_again_after_the_binding_was_signed_again_answer_the_first_transaction", FLAG) {
        return;
    }
    let d = Desk::new("again", Seat::Buyer);
    let id = d.say("交付包缺授权书");
    let one = d.first(NOW + 10, &[&id]);
    d.resign(NOW + 40);
    d.again(NOW + 50, &[&id], &one, "after a re-signed binding");
}

#[test]
fn the_same_messages_again_in_another_language_or_a_day_later_answer_the_first_transaction() {
    if !alone("house::post::evidence_live::the_same_messages_again_in_another_language_or_a_day_later_answer_the_first_transaction", FLAG) {
        return;
    }
    let d = Desk::new("lang", Seat::Buyer);
    let id = d.say("交付包缺授权书");
    crate::house::i18n::set(Lang::Zh);
    let one = d.first(NOW + 10, &[&id]);
    crate::house::i18n::set(Lang::En);
    d.again(NOW + 20, &[&id], &one, "in the other language");
    d.again(NOW + 20 + eravon_casepost::REPUBLISH_AFTER, &[&id], &one, "a day later");
    d.again(NOW + 30 + 2 * eravon_casepost::REPUBLISH_AFTER, &[&id], &one, "two days later");
}

#[test]
fn a_relay_that_takes_no_binding_makes_no_second_submission_and_only_it_is_tried_again() {
    if !alone("house::post::evidence_live::a_relay_that_takes_no_binding_makes_no_second_submission_and_only_it_is_tried_again", FLAG) {
        return;
    }
    let d = Desk::new("relay", Seat::Buyer);
    let mut s = eravon_casepost::table::stations();
    s.directory.push("ws://127.0.0.1:9".into());
    eravon_casepost::table::set_stations(Some(s));
    let id = d.say("交付包缺授权书");
    let one = d.first(NOW + 10, &[&id]);
    let key = eravon_casepost::book::Me::of(&d.b.here(), &d.b.me).expect("the messaging key").key;
    let there = || post::bindings_of(&[key], NOW).first().map(|b| (b.created_at, b.id_hex())).expect("a binding stands");
    let was = there();
    d.again(NOW + 200, &[&id], &one, "with a relay down");
    super::ops::card_out(&super::ops::laid(Some(&d.b.session), &d.b.data, NOW + 300, true), &d.b.me);
    assert_eq!(there(), was, "victim: a party whose binding is signed again by every command because one relay does not take it");
    let mine = post::mine_of(&d.b.here(), &d.b.me);
    assert_eq!(mine.published.len(), 1, "the relay that did not take it is still owed: {:?}", mine.published);
    let up = super::bench::stand::start(&super::bench::stand::Knobs::default()).expect("another relay");
    let mut s = eravon_casepost::table::stations();
    s.directory.pop();
    s.directory.push(up.relay.clone());
    eravon_casepost::table::set_stations(Some(s));
    super::ops::card_out(&super::ops::laid(Some(&d.b.session), &d.b.data, NOW + 400, true), &d.b.me);
    let mine = post::mine_of(&d.b.here(), &d.b.me);
    let mut when: Vec<u64> = mine.published.iter().map(|(_, t)| *t).collect();
    when.sort_unstable();
    assert_eq!(when, vec![NOW, NOW + 400], "only the one owed is given a binding: {:?}", mine.published);
}

#[test]
fn a_submission_sent_and_not_yet_in_a_block_is_answered_and_not_sent_again() {
    if !alone("house::post::evidence_live::a_submission_sent_and_not_yet_in_a_block_is_answered_and_not_sent_again", FLAG) {
        return;
    }
    let d = Desk::new("pending", Seat::Buyer);
    let id = d.say("交付包缺授权书");
    d.chain.hold();
    let stop = d.give(NOW + 10, &[&id], &[("send", "true")]).expect_err("no block takes it");
    let (tx, manifest) = d.chain.on(|t| t.commits[0].clone());
    assert!(stop.contains(&tx) && d.chain.sent() == 1, "{stop}");
    d.resign(NOW + 40);
    let two = d.lodge(NOW + 50, &[&id]);
    assert_eq!((super::rows::flag(&two, "already"), text(&two, "txHash"), text(&two, "manifest"), d.chain.sent()), (true, tx.clone(), format!("0x{manifest}"), 1), "victim: a party on a slow network whose second press sends a second transaction: {}", said(&two));
    let quote = d.give(NOW + 55, &[&id], &[]).expect("quoted");
    assert_eq!((super::rows::flag(&quote, "already"), text(&quote, "txHash")), (true, tx.clone()), "{}", said(&quote));
    d.chain.mine();
    let three = d.lodge(NOW + 60, &[&id]);
    assert_eq!((super::rows::flag(&three, "already"), text(&three, "txHash"), d.chain.sent()), (true, tx, 1), "{}", said(&three));
}

#[test]
fn a_submission_the_chain_reverted_goes_out_again() {
    if !alone("house::post::evidence_live::a_submission_the_chain_reverted_goes_out_again", FLAG) {
        return;
    }
    let d = Desk::new("reverted", Seat::Buyer);
    let id = d.say("交付包缺授权书");
    d.chain.hold();
    d.give(NOW + 10, &[&id], &[("send", "true")]).expect_err("no block takes it");
    d.chain.on(|t| t.reverted = vec![t.commits[0].0.clone()]);
    d.chain.mine();
    let quote = d.give(NOW + 20, &[&id], &[]).expect("quoted");
    assert!(!super::rows::flag(&quote, "already"), "a reverted submission is not one made: {}", said(&quote));
    let two = d.lodge(NOW + 30, &[&id]);
    assert_eq!((super::rows::flag(&two, "already"), d.chain.sent()), (false, 2), "victim: a party whose evidence never reached the chain and cannot be submitted: {}", said(&two));
}

#[test]
fn another_choice_of_messages_is_another_submission_and_their_order_is_not() {
    if !alone("house::post::evidence_live::another_choice_of_messages_is_another_submission_and_their_order_is_not", FLAG) {
        return;
    }
    let d = Desk::new("choice", Seat::Buyer);
    let (a, b) = (d.say("第一条"), d.say("第二条"));
    let one = d.first(NOW + 10, &[&a, &b]);
    d.again(NOW + 20, &[&b, &a], &one, "in the other order");
    d.again(NOW + 25, &[&b, &a, &b], &one, "one named twice");
    let two = d.first(NOW + 30, &[&a]);
    let three = d.first(NOW + 40, &[&b]);
    let all: std::collections::BTreeSet<String> = [&one, &two, &three].iter().map(|o| text(o, "manifest")).collect();
    assert_eq!((all.len(), d.chain.sent()), (3, 3), "victim: a party whose further evidence is taken for the one already given");
}

#[test]
fn a_seller_giving_the_same_messages_again_is_answered_with_the_first_transaction_too() {
    if !alone("house::post::evidence_live::a_seller_giving_the_same_messages_again_is_answered_with_the_first_transaction_too", FLAG) {
        return;
    }
    let d = Desk::new("seller", Seat::Seller);
    let id = d.say("已按约定交付");
    let one = d.first(NOW + 10, &[&id]);
    d.resign(NOW + 40);
    d.again(NOW + 50, &[&id], &one, "the seller");
}

#[test]
fn a_quote_says_the_messages_were_submitted_and_keeps_its_other_members() {
    if !alone("house::post::evidence_live::a_quote_says_the_messages_were_submitted_and_keeps_its_other_members", FLAG) {
        return;
    }
    let d = Desk::new("quote", Seat::Buyer);
    let id = d.say("交付包缺授权书");
    let names = |o: &Out| match o {
        Out::O(m) => m.iter().map(|(k, _)| k.to_string()).collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let fresh = d.give(NOW + 5, &[&id], &[]).expect("quoted");
    assert!(!names(&fresh).iter().any(|k| k == "already" || k == "txHash"), "{}", said(&fresh));
    assert!(!std::path::Path::new(&d.b.data).join("evidence").exists(), "a quote keeps nothing");
    let one = d.first(NOW + 10, &[&id]);
    d.resign(NOW + 40);
    let quote = d.give(NOW + 50, &[&id], &[]).expect("quoted");
    assert_eq!((super::rows::flag(&quote, "already"), super::rows::flag(&quote, "quote"), text(&quote, "txHash"), text(&quote, "manifest")), (true, true, text(&one, "txHash"), text(&one, "manifest")), "victim: a party shown a fee for evidence already submitted: {}", said(&quote));
    let kept: Vec<String> = names(&quote).into_iter().filter(|k| k != "already" && k != "txHash").collect();
    assert_eq!(kept, names(&fresh));
}

#[test]
fn four_copies_of_one_group_left_by_an_earlier_version_are_answered_with_the_first_on_chain() {
    if !alone("house::post::evidence_live::four_copies_of_one_group_left_by_an_earlier_version_are_answered_with_the_first_on_chain", FLAG) {
        return;
    }
    let d = Desk::new("four", Seat::Buyer);
    let id = d.say("交付包缺授权书");
    let one = d.first(NOW + 10, &[&id]);
    let root = std::path::Path::new(&d.b.data).join("evidence");
    let aside = d.b.root.join("aside");
    for (i, at) in [NOW + 40, NOW + 70, NOW + 90].into_iter().enumerate() {
        std::fs::create_dir_all(&aside).expect("a folder");
        for e in std::fs::read_dir(&root).expect("kept").flatten() {
            std::fs::rename(e.path(), aside.join(e.file_name())).expect("set aside");
        }
        d.resign(at);
        let other = d.first(at + 1, &[&id]);
        assert_ne!(text(&other, "manifest"), text(&one, "manifest"), "copy {i} is another package");
    }
    for e in std::fs::read_dir(&aside).expect("aside").flatten() {
        std::fs::rename(e.path(), root.join(e.file_name())).expect("back");
    }
    assert_eq!((std::fs::read_dir(&root).expect("kept").count(), d.chain.sent()), (4, 4));
    d.again(NOW + 200, &[&id], &one, "with four copies kept");
}

#[test]
fn a_kept_copy_changed_after_it_went_on_chain_is_refused_by_name_and_nothing_is_sent() {
    if !alone("house::post::evidence_live::a_kept_copy_changed_after_it_went_on_chain_is_refused_by_name_and_nothing_is_sent", FLAG) {
        return;
    }
    let d = Desk::new("changed", Seat::Buyer);
    let id = d.say("交付包缺授权书");
    let one = d.first(NOW + 10, &[&id]);
    std::fs::write(std::path::Path::new(&text(&one, "folder")).join("extra.txt"), b"more").expect("another file in the folder");
    let why = d.give(NOW + 20, &[&id], &[("send", "true")]).expect_err("refused");
    assert!(why.starts_with("E_EVIDENCE_CHANGED: ") && why.contains(&text(&one, "txHash")) && d.chain.sent() == 1, "victim: a party who pays again because the copy on this machine was changed: {why}");
}

#[test]
fn a_submission_already_with_the_judge_is_not_put_out_again() {
    if !alone("house::post::evidence_live::a_submission_already_with_the_judge_is_not_put_out_again", FLAG) {
        return;
    }
    let d = Desk::new("judge", Seat::Buyer);
    let id = d.say("交付包缺授权书");
    let one = d.first(NOW + 10, &[&id]);
    let mut s = eravon_dispute::outbox::list(&d.b.data, &d.b.me).expect("the outbox").remove(0);
    s.state = eravon_dispute::outbox::DELIVERED.into();
    s.letter = "ab".repeat(32);
    eravon_dispute::outbox::save(&d.b.data, "t", NOW + 11, &d.b.me, &s).expect("kept");
    d.again(NOW + 20, &[&id], &one, "once the judge has it");
    let now = eravon_dispute::outbox::list(&d.b.data, &d.b.me).expect("the outbox");
    assert_eq!((now.len(), now[0].state.as_str(), now[0].letter.as_str()), (1, eravon_dispute::outbox::DELIVERED, s.letter.as_str()), "victim: a judge sent the same evidence a second time");
}

#[test]
fn a_seller_whose_key_was_handed_on_is_answered_with_what_the_earlier_key_submitted() {
    if !alone("house::post::evidence_live::a_seller_whose_key_was_handed_on_is_answered_with_what_the_earlier_key_submitted", FLAG) {
        return;
    }
    let mut d = Desk::new("handed-on", Seat::Seller);
    let id = d.say("已按约定交付");
    let one = d.first(NOW + 10, &[&id]);
    let earlier = d.b.me.clone();
    let next = {
        use eravon_vault::{identity, register, roles::Role};
        let s = eravon_vault::key::Secret::take([0x57; 32]).expect("the next key");
        let row = register::change(|reg| identity::add_existing(reg, &s, Role::Grantee, false, "")).expect("the key is listed");
        let old = row.home(Role::Grantee).expect("a seated home");
        register::change_listed(|reg| Ok(identity::rehome(reg, &old, std::path::Path::new(&d.b.data)))).expect("the same home");
        let a = row.address(Role::Grantee).expect("a seated key").hex().to_ascii_lowercase();
        eravon_vault::store::open_write(&d.b.data, crate::house::seam::WRITER, NOW).expect("the store opens").init_identity(&a, NOW).expect("in the store");
        a
    };
    let carried = eravon_vault::store::read_identity(&d.b.data, &earlier).unwrap_or_default();
    eravon_vault::store::change_identity(&d.b.data, &next, |t| t.take_over(&earlier, &carried)).expect("the record taken over");
    d.b.me = next;
    d.again(NOW + 50, &[&id], &one, "after the key was handed on");
}
