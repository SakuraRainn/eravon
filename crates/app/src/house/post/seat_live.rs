use super::bench::{address, INSTANCE, NOW};
use super::bench_live::FLAG;
use super::door_live::{alone, flag, word, Door};
use super::facts;
use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::refresh::Cause;
use crate::task::Kind;
use eravon::json::Value;
use eravon_casepost::outbox::Outbox;
use eravon_casepost::post;
use eravon_store::vault::Seat;

const NEXT: [u8; 32] = [0x62; 32];
const RESIGNED: u8 = eravon_casepost::member::RESIGNED;

fn name(test: &str) -> String {
    format!("house::post::seat_live::{test}")
}

fn next_judge() -> String {
    address(&NEXT)
}

fn kept(s: &Door) -> facts::CaseFacts {
    facts::load_case(&s.d.b.data, &s.d.b.me, Some(1), INSTANCE).expect("the case is kept")
}

fn judges(s: &Door) -> Vec<String> {
    kept(s).members().expect("the members").judges.into_iter().map(|j| j.address).collect()
}

fn read_round(s: &mut Door) {
    s.quiet();
    s.sh.refresh_for(Cause::Period, None);
    s.quiet();
}

fn settles(s: &mut Door, what: &str, done: impl Fn(&Door) -> bool) {
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !done(s) {
        assert!(std::time::Instant::now() < end, "{what}: {:?}", kept(s));
        s.frame();
    }
}

fn opened(tag: &str, seat: Seat) -> Door {
    let mut s = Door::open(tag, seat);
    read_round(&mut s);
    settles(&mut s, "the case is read as it stands", |s| kept(s).accepted == 1);
    s.quiet();
    assert_eq!(judges(&s), vec![s.d.b.chain.judge.clone()], "the first judge sits");
    s
}

fn replaced(s: &Door, accepted: u64) {
    let first = s.d.b.chain.judge.clone();
    s.d.chain.on(|t| t.seats = vec![(first, RESIGNED, 1), (next_judge(), 0, accepted)]);
}

fn handed_to_the_first(s: &mut Door) -> eravon_dispute::outbox::Staged {
    s.sh.post_unlisten();
    let (data, me) = (&s.d.b.data, &s.d.b.me);
    let mut x = eravon_dispute::outbox::stage(data, crate::house::seam::WRITER, NOW, me, INSTANCE, 1, &kept(s).case_id, b"{}", &Default::default(), &[], None, "").expect("a submission kept here");
    (x.state, x.judge) = (eravon_casepost::outbox::DELIVERED.into(), s.d.b.chain.judge.clone());
    eravon_dispute::outbox::save(data, crate::house::seam::WRITER, NOW, me, &x).expect("kept as delivered");
    s.sh.post_listen();
    x
}

fn follows_the_seat(tag: &str, seat: Seat) {
    let mut s = opened(tag, seat);
    let given = handed_to_the_first(&mut s);
    replaced(&s, 0);
    read_round(&mut s);
    settles(&mut s, "victim: a party whose window still names the judge who resigned", |s| judges(s) == vec![next_judge()]);
    assert_eq!(kept(&s).accepted, 0, "invited, not yet accepted");
    replaced(&s, NOW);
    read_round(&mut s);
    settles(&mut s, "the judge accepted: the same judge, the same phase, no new event", |s| kept(s).accepted == NOW);
    let lines = s.ask("message-lines", &[("instance", INSTANCE)]);
    let judge = lines.member("members").and_then(|m| m.as_arr()).and_then(|m| m.iter().find(|x| word(x, "seat") == "judge").cloned()).expect("a judge on the line");
    assert_eq!(word(&judge, "address"), next_judge(), "the command through the desktop says the same judge: {lines:?}");
    settles(&mut s, "victim: a party whose evidence stays with the judge who left while the time to give it runs", |s| {
        let now = eravon_dispute::outbox::list(&s.d.b.data, &s.d.b.me).expect("the submissions").into_iter().find(|x| x.id == given.id).expect("the submission");
        now.state != given.state && !now.why.is_empty()
    });
    let ob = super::ops::Evidence { data: &s.d.b.data, now: NOW, inline: false };
    match ob.reading(&s.d.b.me, &given) {
        eravon_casepost::host::Known::Is((_, judge)) => assert_eq!(judge, next_judge(), "it is sealed again for the judge who sits"),
        _ => panic!("the judge the evidence goes to is known"),
    }
}

#[test]
fn a_new_judge_is_followed_by_the_buyers_window_without_a_letter_sent() {
    if alone(&name("a_new_judge_is_followed_by_the_buyers_window_without_a_letter_sent"), FLAG) {
        follows_the_seat("seat-buyer", Seat::Buyer);
    }
}

#[test]
fn a_new_judge_is_followed_by_the_sellers_window_without_a_letter_sent() {
    if alone(&name("a_new_judge_is_followed_by_the_sellers_window_without_a_letter_sent"), FLAG) {
        follows_the_seat("seat-seller", Seat::Seller);
    }
}

fn names(s: &Door) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = eravon_orders::label::all(&s.d.b.data, &s.d.b.me).expect("the book").into_iter().map(|e| (e.address.to_ascii_lowercase(), e.label)).collect();
    all.sort();
    all
}

fn named(s: &mut Door, to: &str, label: &str) -> Result<String, String> {
    let r = crate::house::exec::run(&mut s.sh, &Act::with(Step::OrderLabel, &[("instance", INSTANCE), ("to", to), ("label", label)]));
    s.quiet();
    r
}

fn a_name_lands_on_the_address_shown(tag: &str, seat: Seat) {
    let mut s = opened(tag, seat);
    let (me, judge) = (s.d.b.me.to_ascii_lowercase(), s.d.b.chain.judge.to_ascii_lowercase());
    let other = kept(&s).parties.iter().take(2).map(|p| p.to_ascii_lowercase()).find(|p| *p != me).expect("the other party");
    let sorted = |mut v: Vec<(String, String)>| {
        v.sort();
        v
    };
    named(&mut s, &judge, "甲判官").expect("the judge is on the order");
    assert_eq!(names(&s), vec![(judge.clone(), "甲判官".into())], "victim: one who names the judge and finds the name on the other party");
    eravon_orders::label::change(&s.d.b.data, crate::house::seam::WRITER, NOW, &s.d.b.me, eravon_orders::label::Change::Remove { to: &judge }).expect("taken out");
    named(&mut s, &other, "对方甲").expect("the other party is on the order");
    assert_eq!(names(&s), vec![(other.clone(), "对方甲".into())]);
    named(&mut s, &judge, "甲判官").expect("beside a named party");
    named(&mut s, &judge, "判官甲").expect("named again");
    let both = sorted(vec![(other.clone(), "对方甲".into()), (judge.clone(), "判官甲".into())]);
    assert_eq!(names(&s), both, "the other party's name is as it was, letter for letter");
    let no = named(&mut s, "0x00000000000000000000000000000000000000ee", "路人").expect_err("nobody on this order");
    assert!(no.contains(eravon_orders::label::E_NO_ORDER) && names(&s) == both, "refused by name and written on no one else: {no}");
    replaced(&s, NOW);
    read_round(&mut s);
    settles(&mut s, "the next judge sits", |s| judges(s) == vec![next_judge()]);
    named(&mut s, &judge, "前任判官").expect("a judge who left is still one of the order");
    assert_eq!(names(&s), sorted(vec![(other.clone(), "对方甲".into()), (judge.clone(), "前任判官".into())]));
    crate::house::exec::run(&mut s.sh, &Act::with(Step::OrderLabel, &[("instance", INSTANCE), ("label", "老主顾")])).expect("no address given: the other party, as before");
    assert_eq!(names(&s), sorted(vec![(other, "老主顾".into()), (judge, "前任判官".into())]));
}

#[test]
fn a_name_saved_from_the_buyers_window_lands_on_the_address_the_sheet_shows() {
    if alone(&name("a_name_saved_from_the_buyers_window_lands_on_the_address_the_sheet_shows"), FLAG) {
        a_name_lands_on_the_address_shown("name-buyer", Seat::Buyer);
    }
}

#[test]
fn a_name_saved_from_the_sellers_window_lands_on_the_address_the_sheet_shows() {
    if alone(&name("a_name_saved_from_the_sellers_window_lands_on_the_address_the_sheet_shows"), FLAG) {
        a_name_lands_on_the_address_shown("name-seller", Seat::Seller);
    }
}

#[test]
fn a_judge_or_a_party_that_hands_over_its_key_is_followed_on_the_next_round() {
    if !alone(&name("a_judge_or_a_party_that_hands_over_its_key_is_followed_on_the_next_round"), FLAG) {
        return;
    }
    let mut s = opened("seat-key", Seat::Buyer);
    let (judge, seller) = (s.d.b.chain.judge.clone(), s.d.b.seller.me.clone());
    let other = "0x00000000000000000000000000000000000000e7".to_string();
    s.d.chain.on(|t| t.rekeyed = vec![(judge, next_judge()), (seller, other.clone())]);
    read_round(&mut s);
    settles(&mut s, "victim: a party whose letters still name keys handed over", |s| judges(s) == vec![next_judge()]);
    assert_eq!(kept(&s).members().expect("the members").parties[1].address, other, "a party's key is followed the same way");
}

#[test]
fn a_seat_that_did_not_move_costs_no_question_more_than_an_order_whose_case_is_not_kept() {
    if !alone(&name("a_seat_that_did_not_move_costs_no_question_more_than_an_order_whose_case_is_not_kept"), FLAG) {
        return;
    }
    let mut s = opened("seat-still", Seat::Buyer);
    read_round(&mut s);
    let read = kept(&s).read;
    let round = |s: &mut Door| {
        (0..3)
            .map(|_| {
                let was = s.d.chain.on(|t| t.asked);
                read_round(s);
                s.d.chain.on(|t| t.asked) - was
            })
            .min()
    };
    let with = round(&mut s);
    assert_eq!(kept(&s).read, read, "nothing moved: the case is not read again");
    facts::forget_case(&s.d.b.data, &s.d.b.me, 1, INSTANCE);
    assert!(facts::load_case(&s.d.b.data, &s.d.b.me, Some(1), INSTANCE).is_none());
    read_round(&mut s);
    assert_eq!(with, round(&mut s), "victim: a home whose every round asks its node more for each order it holds");
}

fn to(v: &Value) -> Vec<String> {
    v.member("to").and_then(|t| t.as_arr()).map(|a| a.iter().map(|x| word(x, "address")).collect()).unwrap_or_default()
}

#[test]
fn the_first_letter_after_a_new_judge_is_sealed_to_that_judge_and_is_not_stopped() {
    if !alone(&name("the_first_letter_after_a_new_judge_is_sealed_to_that_judge_and_is_not_stopped"), FLAG) {
        return;
    }
    let mut s = opened("seat-letter", Seat::Buyer);
    replaced(&s, NOW);
    let v = s.ask("message-send", &[("instance", INSTANCE), ("line", "judge"), ("text", "请看新的说明")]);
    assert_eq!((flag(&v, "ok"), to(&v)), (Some(true), vec![next_judge()]), "victim: a buyer told ok for a letter addressed to the judge who left: {v:?}");
    let id = word(&v, "id");
    settles(&mut s, "the letter leaves", |s| {
        let c = super::case_ref(&s.d.b.data, &s.d.b.me, Seat::Buyer, INSTANCE).expect("the case");
        super::ops::book_of(&s.d.b.data, &s.d.b.me, &c).expect("the book").deliveries(&id).iter().all(|d| d.state != post::SENDING)
    });
    let c = super::case_ref(&s.d.b.data, &s.d.b.me, Seat::Buyer, INSTANCE).expect("the case");
    let rows = super::ops::book_of(&s.d.b.data, &s.d.b.me, &c).expect("the book").deliveries(&id);
    assert!(rows.iter().all(|d| d.why.as_deref() != Some(post::WHY_JUDGE_CHANGED)), "{rows:?}");
}

#[test]
fn letters_sent_one_after_another_from_the_window_all_leave_in_order_and_the_window_does_not_wait() {
    if !alone(&name("letters_sent_one_after_another_from_the_window_all_leave_in_order_and_the_window_does_not_wait"), FLAG) {
        return;
    }
    let mut s = opened("seat-quick", Seat::Buyer);
    s.quiet();
    let c = super::case_ref(&s.d.b.data, &s.d.b.me, Seat::Buyer, INSTANCE).expect("the case");
    let words = ["好", "好", "收到"];
    for w in words {
        let said = crate::house::exec::run(&mut s.sh, &Act::with(Step::MsgSend, &[("instance", INSTANCE), ("line", "all"), ("text", w)]));
        assert!(said.is_ok(), "{said:?}");
    }
    assert!(s.sh.house_in_flight(Kind::Post), "the chain is read behind the window");
    let mine = |s: &Door| -> Vec<String> { super::ops::book_of(&s.d.b.data, &s.d.b.me, &c).expect("the book").entries.iter().filter(|e| e.mine).map(|e| e.letter.content.clone()).collect() };
    settles(&mut s, "victim: a person who says the same word twice and whose second never leaves", |s| mine(s).len() == words.len());
    assert_eq!(mine(&s), words);
}

#[test]
fn a_letter_whose_members_cannot_be_read_is_refused_and_its_words_stay_with_the_writer() {
    if !alone(&name("a_letter_whose_members_cannot_be_read_is_refused_and_its_words_stay_with_the_writer"), FLAG) {
        return;
    }
    let mut s = opened("seat-dark", Seat::Buyer);
    s.quiet();
    s.d.chain.on(|t| t.down = true);
    for w in ["第一句", "第二句"] {
        let _ = crate::house::exec::run(&mut s.sh, &Act::with(Step::MsgSend, &[("instance", INSTANCE), ("line", "all"), ("text", w)]));
    }
    settles(&mut s, "both are answered", |s| s.sh.desk.post.sends.is_empty() && !s.sh.house_in_flight(Kind::PostSend));
    let u = s.sh.desk.post.unsent.clone().expect("the words come back");
    assert_eq!(u.text, "第一句\n第二句", "victim: a person whose words vanish because a node did not answer");
    assert!(!s.sh.desk.post.unsent_said.is_empty(), "and is told why");
}

fn press(s: &mut Door, text: &str) {
    let said = crate::house::exec::run(&mut s.sh, &Act::with(Step::MsgSend, &[("instance", INSTANCE), ("line", "all"), ("text", text)]));
    assert!(said.is_ok(), "{said:?}");
}

fn reopened(s: &mut Door) {
    s.sh.desk.post = Default::default();
    let _ = crate::house::exec::run(&mut s.sh, &Act::with(Step::MsgList, &[("instance", INSTANCE), ("line", "all")]));
    settles(s, "the page is read again", |s| s.sh.desk.post.queued.is_empty() && !s.sh.house_in_flight(Kind::Post));
}

#[test]
fn words_pressed_and_not_entered_are_back_after_the_program_is_opened_again() {
    if !alone(&name("words_pressed_and_not_entered_are_back_after_the_program_is_opened_again"), FLAG) {
        return;
    }
    let mut s = opened("seat-held", Seat::Buyer);
    s.quiet();
    s.d.chain.on(|t| t.down = true);
    for w in ["举证请看第一份\n第二行", "第二句"] {
        press(&mut s, w);
    }
    settles(&mut s, "both are answered", |s| s.sh.desk.post.sends.is_empty() && !s.sh.house_in_flight(Kind::PostSend));
    reopened(&mut s);
    assert_eq!(s.sh.desk.post.unsent.clone().map(|u| u.text), Some("举证请看第一份\n第二行\n第二句".to_string()), "victim: a person who presses send before a deadline, closes the program, and whose words were never sent and are nowhere");
}

#[test]
fn words_on_their_way_are_on_disk_and_in_the_conversation_and_gone_from_disk_once_entered() {
    if !alone(&name("words_on_their_way_are_on_disk_and_in_the_conversation_and_gone_from_disk_once_entered"), FLAG) {
        return;
    }
    let mut s = opened("seat-going", Seat::Buyer);
    s.quiet();
    reopened(&mut s);
    let (data, me) = (s.d.b.data.clone(), s.d.b.me.clone());
    let kept = || super::held::on_disk(&data, &me).into_iter().map(|o| o.text).collect::<Vec<_>>();
    let shown = |s: &Door| -> Vec<(String, bool)> {
        let l = super::page::listed(&s.sh.desk.post).expect("a list").expect("read");
        super::rows::list(&l, "messages").iter().filter(|m| super::rows::flag(&super::rows::get(m, "from").cloned().unwrap_or(eravon_literals::json::Out::Null), "me")).map(|m| (super::rows::text(m, "text"), super::rows::text(m, "id").starts_with("pressed-"))).collect()
    };
    let before = shown(&s).len();
    press(&mut s, "在途的一句");
    assert_eq!(kept(), ["在途的一句"], "on disk as it is pressed, before any chain is read");
    assert_eq!(shown(&s)[before..], [("在途的一句".to_string(), true)], "victim: a person who pressed send and sees nothing for half a minute");
    settles(&mut s, "it is entered and the list read again", |s| s.sh.desk.post.pressed.is_empty() && !s.sh.house_in_flight(Kind::Post) && !s.sh.house_in_flight(Kind::PostSend));
    assert_eq!(shown(&s)[before..], [("在途的一句".to_string(), false)], "once, as the letter itself");
    assert_eq!(kept(), Vec::<String>::new());
    reopened(&mut s);
    assert_eq!(s.sh.desk.post.unsent, None, "a letter entered does not come back to the field");
    s.d.chain.on(|t| t.down = true);
    press(&mut s, "退回的一句");
    settles(&mut s, "it is refused", |s| s.sh.desk.post.unsent.is_some());
    assert!(shown(&s)[before..].iter().all(|(w, _)| w != "退回的一句") && kept() == ["退回的一句"]);
    let u = s.sh.desk.post.unsent.take().expect("back");
    super::page::took(&mut s.sh, &u);
    assert_eq!(kept(), Vec::<String>::new(), "back in the field, it is the writer's again");
}

#[test]
fn a_key_handed_over_elsewhere_twice_is_told_so_on_the_judges_line_too() {
    if !alone(&name("a_key_handed_over_elsewhere_twice_is_told_so_on_the_judges_line_too"), FLAG) {
        return;
    }
    let mut s = opened("seat-old", Seat::Buyer);
    let me = s.d.b.me.clone();
    let (first, last) = ("0x00000000000000000000000000000000000000f1".to_string(), "0x00000000000000000000000000000000000000f3".to_string());
    let mut f = kept(&s);
    f.parties = f.parties.iter().map(|p| if *p == me { first.clone() } else { p.clone() }).collect();
    f.current = f.current.iter().map(|(k, v)| if *k == me { (first.clone(), me.clone()) } else { (k.clone(), v.clone()) }).collect();
    s.d.chain.on(|t| {
        t.party = Some(first.clone());
        t.rekeyed = vec![(first.clone(), last.clone()), (me.clone(), last)];
    });
    facts::keep_case(&s.d.b.data, &me, &f).expect("the case read while this key was in office");
    let v = s.ask("message-send", &[("instance", INSTANCE), ("line", "judge"), ("text", "旧钥还想发")]);
    assert_eq!((flag(&v, "ok"), word(&v, "downToken")), (Some(false), post::E_NOT_CURRENT.into()), "victim: a person whose key was handed over on another machine and who is told the line is wrong: {v:?}");
}

fn left_by_a_move_out(s: &Door, former: &str, had: u128) -> u128 {
    let w = crate::house::orders::wire_on(&s.d.b.data, &s.d.b.me, 1).expect("a wire");
    s.d.chain.on(|t| t.natives = vec![(former.to_string(), had)]);
    let mut sent = 0u128;
    let mut post = |p: &eravon_cli::former::Post<'_>| -> eravon_cli::fault::R<String> {
        sent = p.value.parse().expect("an amount");
        Ok(format!("0x{:064x}", 1))
    };
    let _a = eravon_chain::action::open(None);
    let m = eravon_cli::former::run(&w, former, &s.d.b.me, &[], true, &eravon_cli::send::Opts::default(), &mut post, &|| true);
    assert!(m.stop.is_none() && sent > 0, "the former key's coin goes to the key in office: {:?}", m.stop);
    let (base, tip) = (1_000_000_000u128, 100_000_000u128);
    had - sent - 21_000 * (base + tip)
}

fn a_round(s: &Door, prior: Option<crate::house::book::Book>) -> crate::house::refresh::Pass {
    let (data, me) = (&s.d.b.data, &s.d.b.me);
    let table = eravon_chain::endpoints::Table::new(1, vec![s.d.chain.url.clone()]).expect("a table");
    let plan = crate::house::refresh::plan(&s.sh.desk.session, data, me, crate::house::shell::Seat::Seller, crate::house::refresh::Cause::Start, None, NOW, crate::house::Ticket::standing()).expect("a plan");
    crate::house::refresh::run(&table, plan, prior)
}

#[test]
fn a_seat_whose_former_key_keeps_what_its_own_move_out_left_still_reads_its_orders() {
    if !alone(&name("a_seat_whose_former_key_keeps_what_its_own_move_out_left_still_reads_its_orders"), FLAG) {
        return;
    }
    let mut s = opened("seat-dust", Seat::Seller);
    s.quiet();
    let former = "0x00000000000000000000000000000000000000f7".to_string();
    eravon_vault::store::change_identity(&s.d.b.data, &s.d.b.me, |t| t.former = vec![former.clone()]).expect("a former key");
    let dust = left_by_a_move_out(&s, &former, 5_000_000_000_000_000);
    assert!(dust > 0);
    s.d.chain.on(|t| {
        t.natives = vec![(former.clone(), dust)];
        t.methods.clear();
    });
    let first = a_round(&s, None);
    assert!(first.failed.is_none() && first.keep, "victim: a seller who changed keys and whose every refresh fails, no order read and no way to deliver: {:?}", first.failed);
    let book = first.book.expect("a book");
    assert!(book.states.iter().any(|x| x.instance.eq_ignore_ascii_case(INSTANCE)), "the order on its way is read: {:?}", book.states.iter().map(|x| &x.instance).collect::<Vec<_>>());
    let again = a_round(&s, None);
    assert!(again.failed.is_none() && again.keep, "opened again: {:?}", again.failed);
    let asked: std::collections::BTreeSet<String> = s.d.chain.on(|t| t.methods.iter().cloned().collect());
    let beside = |m: &str| m.ends_with("_getLogs") || m.contains("trace");
    let unknown: Vec<&String> = asked.iter().filter(|m| eravon_chain::recall::method_of(m).is_none() && !beside(m)).collect();
    assert!(unknown.is_empty(), "a page asks only what the kept book knows: {unknown:?}");
    let w = crate::house::orders::wire_on(&s.d.b.data, &s.d.b.me, 1).expect("a wire");
    let formers = |n: u128| {
        s.d.chain.on(|t| t.natives = vec![(former.clone(), n)]);
        let _a = eravon_chain::action::open(None);
        eravon_wallet::balance::formers(&w, &s.d.b.data, &s.d.b.me, &[]).len()
    };
    assert_eq!((formers(dust), formers(5_000_000_000_000_000)), (0, 1), "what a move out leaves is not listed; what can be moved is");
}

#[test]
fn a_window_one_of_whose_nodes_gives_nothing_reads_on_each_time_it_is_opened_beside_the_case_reads() {
    if !alone(&name("a_window_one_of_whose_nodes_gives_nothing_reads_on_each_time_it_is_opened_beside_the_case_reads"), FLAG) {
        return;
    }
    let mut s = opened("seat-cold", Seat::Seller);
    s.quiet();
    s.sh.commit_settings(|st| if let Some(c) = st.chain_mut(1) { c.nodes.push("http://127.0.0.1:9".into()) }).expect("a second node");
    let case = kept(&s).case().expect("a case");
    for round in 0..8 {
        eravon_chain::read::forget_checked();
        let began = std::time::Instant::now();
        facts::ask(&s.d.b.data, &s.d.b.me, &eravon_casepost::host::Want::Case(case.clone()));
        std::thread::sleep(std::time::Duration::from_millis(round * 3));
        s.sh.refresh_for(Cause::Period, None);
        s.quiet();
        assert!(began.elapsed() < std::time::Duration::from_secs(40), "round {round}");
        assert!(matches!(facts::fact_of(&s.d.b.data, &s.d.b.me, &case, 0, false), eravon_casepost::host::Known::Is(_)), "round {round}");
    }
    assert!(s.sh.desk.sh.on(1).is_some_and(|o| o.sync.table == crate::house::shell::Table::Ready), "victim: a seller whose window stands still on old orders within a minute of opening, one of the nodes limited");
}

#[test]
fn a_proof_and_a_sign_in_asked_through_the_desktop_wait_for_the_person_whatever_the_setting_and_are_answered_with_their_own() {
    if !alone(&name("a_proof_and_a_sign_in_asked_through_the_desktop_wait_for_the_person_whatever_the_setting_and_are_answered_with_their_own"), FLAG) {
        return;
    }
    let mut s = Door::open("web-door", Seat::Buyer);
    s.quiet();
    let me = s.d.b.me.to_ascii_lowercase();
    let back = eravon_terms::form::b64url_encode(b"https://market.example/p");
    let tail = format!("n=0123456789abcdef&x={}&back={back}", NOW + 600);
    for (verb, link) in [("address-prove", format!("eravon://prove?a={me}&u=me&{tail}")), ("login-sign", format!("eravon://login?{tail}"))] {
        let now = NOW.to_string();
        let args = [("link", link.as_str()), ("wait", "60"), ("now", now.as_str())];
        let told = s.put(verb, &args);
        s.until("the card stands", |sh| crate::house::approve::awaiting(sh).is_some());
        assert!(!told.done(), "victim: a person whose machine signs a stranger's sign-in because a script asked: {verb}");
        let q = crate::house::approve::awaiting(&s.sh).cloned().expect("waiting");
        let a = crate::house::web::asked(&s.sh, &q.verb, &q.args).expect("its own card");
        assert_eq!((a.site.as_str(), a.address.as_str(), a.login), ("market.example", me.as_str(), verb == "login-sign"));
        crate::house::approve::approve(&mut s.sh);
        let v = s.answered(told);
        assert_eq!((flag(&v, "ok"), word(&v, "address"), word(&v, "site")), (Some(true), me.clone(), "market.example".into()), "{v:?}");
        assert!(word(&v, "back").starts_with("https://market.example/p?eravon_status=") && word(&v, "sig").len() == 132, "{v:?}");
        let told = s.put(verb, &args);
        s.until("the card stands", |sh| crate::house::approve::awaiting(sh).is_some());
        crate::house::approve::decline(&mut s.sh);
        assert_eq!(s.refused(told), "E_APP_DENIED", "declined, nothing is signed");
    }
}

fn paying(tag: &str) -> Door {
    let mut s = Door::open(tag, Seat::Buyer);
    s.ready_to_send();
    crate::house::paylink::by_link::tests::stand(true);
    s
}

fn orders(v: &Value) -> Vec<(String, String, String)> {
    v.member("orders").and_then(|o| o.as_arr()).map(|a| a.iter().map(|x| (word(x, "instance"), word(x, "payTx"), word(x, "state"))).collect()).unwrap_or_default()
}

fn row(k: u64) -> (String, String, String) {
    (format!("0x{k:040x}"), format!("0xa{k}"), "opened".into())
}

#[test]
fn a_link_paid_through_the_door_is_answered_with_its_own_orders_and_leaves_the_windows_page_alone() {
    if !alone(&name("a_link_paid_through_the_door_is_answered_with_its_own_orders_and_leaves_the_windows_page_alone"), FLAG) {
        return;
    }
    let mut s = paying("pay-door");
    let link = crate::house::paylink::by_link::tests::link();
    let page = crate::house::paylink::PayLink { link: "eravon://theirs".into(), page: 9_000_001, count: 4, ..Default::default() };
    s.sh.desk.sh.paylink = Some(page);
    let quote = s.ask("link-pay", &[("link", &link)]);
    assert_eq!((flag(&quote, "ok"), word(&quote, "total"), quote.member("orders").is_none()), (Some(true), "5".into(), true), "a price is asked and nothing is paid: {quote:?}");
    let one = s.ask("link-pay", &[("link", &link), ("send", "true")]);
    assert_eq!((flag(&one, "ok"), orders(&one)), (Some(true), vec![row(1)]), "victim: a script that pays a link through the desktop and is refused: {one:?}");
    s.ready_to_send();
    let two = s.ask("link-pay", &[("link", &link), ("count", "2"), ("send", "true")]);
    assert_eq!((flag(&two, "ok"), orders(&two)), (Some(true), vec![row(1), row(2)]), "{two:?}");
    let live = s.sh.desk.sh.paylink.as_ref().expect("the window's page stays");
    assert_eq!((live.link.as_str(), live.count, live.paid.is_none()), ("eravon://theirs", 4, true), "victim: a person whose open payment page is replaced by a script's");
    let bad = s.ask("link-pay", &[("link", &link), ("count", "0")]);
    assert_eq!(word(&bad, "downToken"), eravon_cli::deskops::launch::E_COUNT_FORM, "{bad:?}");
}

#[test]
fn a_link_paid_through_the_door_while_the_window_is_paying_is_refused_by_name() {
    if !alone(&name("a_link_paid_through_the_door_while_the_window_is_paying_is_refused_by_name"), FLAG) {
        return;
    }
    let mut s = paying("pay-busy");
    let link = crate::house::paylink::by_link::tests::link();
    s.sh.desk.acting = Some(Step::PlPay);
    let (go, wait) = std::sync::mpsc::channel::<()>();
    assert!(s.sh.house_spawn(Kind::PayLink, crate::house::desk::Site::Page, crate::house::flow::Ask::Asked, move |_| {
        let _ = wait.recv();
        crate::house::landed::Landed::Sync(None, None)
    }));
    s.sh.desk.acting = None;
    let v = s.ask("link-pay", &[("link", &link), ("send", "true")]);
    let _ = go.send(());
    assert_eq!((flag(&v, "ok"), word(&v, "downToken")), (Some(false), "E_IN_FLIGHT".into()), "{v:?}");
}
