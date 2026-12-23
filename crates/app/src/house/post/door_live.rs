use super::bench::{INSTANCE, NOW, PIN};
use super::bench_live::FLAG;
use super::evidence_live::Desk;
use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::flow::Ask;
use crate::house::landed::Landed;
use crate::house::post::page::Done;
use crate::shell::Shell;
use crate::task::Kind;
use eravon::json::Value;
use eravon_cli::door::{Reply, Request};
use eravon_store::vault::Seat;
use std::sync::mpsc::{channel, Sender};

const MARK: &str = "an-earlier-answer";
const TO: &str = "0x00000000000000000000000000000000000000b7";

pub(super) struct Door {
    pub(super) d: Desk,
    pub(super) sh: Shell,
}

pub(super) struct Told(std::thread::JoinHandle<Option<Vec<u8>>>);

impl Told {
    pub(super) fn done(&self) -> bool {
        self.0.is_finished()
    }

    pub(super) fn reply(self) -> Option<Reply> {
        self.0.join().ok().flatten().and_then(|b| Reply::of_bytes(&b))
    }

    fn value(self) -> Value {
        match self.reply() {
            Some(Reply::Answered { body }) => eravon::json::parse(body.as_bytes()).expect("a body of json"),
            other => panic!("the door answers with a body: {other:?}"),
        }
    }
}

pub(super) fn flag(v: &Value, k: &str) -> Option<bool> {
    match v.member(k) {
        Some(Value::Bool(b)) => Some(*b),
        _ => None,
    }
}

pub(super) fn word(v: &Value, k: &str) -> String {
    v.member(k).and_then(|x| x.as_str()).unwrap_or_default().to_string()
}

fn earlier() -> eravon_literals::json::Out {
    use eravon_literals::json::Out;
    Out::O(vec![("mark", Out::S(MARK.into())), ("ok", Out::B(true))])
}

impl Door {
    pub(super) fn open(tag: &str, seat: Seat) -> Door {
        let d = Desk::new(tag, seat);
        let run = crate::house::drive::Run { data: &d.b.data, lang: crate::house::i18n::Lang::Zh, budget_ms: 20_000, now: NOW, door_tallied: Default::default(), registries: Vec::new(), home: String::new(), passcode: Some(PIN.into()) };
        let mut sh = crate::house::drive::booted(&run).expect("the home opens unlocked");
        sh.desk.addr = d.b.me.clone();
        sh.desk.sh.set_seat(crate::house::shell::Seat::of_store(seat));
        (sh.desk.wizard_due, sh.desk.wizard_up, sh.desk.ready.seat) = (false, None, true);
        let on = crate::action::apply(&mut sh, crate::action::Action::SetCliDesktop { on: true });
        assert_eq!(on, crate::action::Applied::CliDesktopSet(true));
        let mut s = Door { d, sh };
        s.until("the first reads land and the door opens", |sh| sh.door.is_some() && !sh.house_in_flight(Kind::Sync) && !sh.house_in_flight(Kind::Post) && sh.desk.post.queued.is_empty());
        s
    }

    pub(super) fn frame(&mut self) {
        let _ = self.sh.drain_at(0.0);
        self.sh.house_tick();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }

    pub(super) fn until(&mut self, what: &str, done: impl Fn(&Shell) -> bool) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while !done(&self.sh) {
            assert!(std::time::Instant::now() < end, "{what}: flying {:?}, door {:?}", self.sh.tasks.flying(), self.sh.door_why());
            self.frame();
        }
    }

    pub(super) fn quiet(&mut self) {
        self.until("everything lands", |sh| sh.tasks.flying().is_empty() && sh.desk.post.queued.is_empty());
    }

    pub(super) fn put(&self, verb: &str, args: &[(&str, &str)]) -> Told {
        let home = crate::house::seam::door_machine().expect("the machine folder");
        let (here, _) = eravon_os::machine::here().expect("this machine");
        let place = eravon_cli::door::place(&here, &home);
        let seat = if self.sh.desk.seat() == crate::house::shell::Seat::Buyer { "buyer" } else { "seller" };
        let req = Request { verb: format!("{seat}-{verb}"), home: home.display().to_string(), args: args.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() };
        Told(std::thread::spawn(move || {
            let mut s = eravon_os::door::connect(&place).ok()?;
            eravon_cli::door::put(&mut s, &req.to_bytes()).ok()?;
            eravon_cli::door::take(&mut s).ok()
        }))
    }

    pub(super) fn taken(&mut self, args_of: &str, told: &Told) {
        let came = self.sh.door.as_ref().map_or(0, |d| d.came());
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while self.sh.door.as_ref().map_or(0, |d| d.came()) == came && !told.done() && self.sh.desk.door_local.is_none() {
            assert!(std::time::Instant::now() < end, "{args_of}: the request never reached the door");
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    pub(super) fn answered(&mut self, told: Told) -> Value {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(90);
        while !told.done() {
            assert!(std::time::Instant::now() < end, "victim: an agent whose command through the desktop is never answered: flying {:?}", self.sh.tasks.flying());
            self.frame();
        }
        told.value()
    }

    pub(super) fn refused(&mut self, told: Told) -> String {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(90);
        while !told.done() {
            assert!(std::time::Instant::now() < end, "never answered");
            self.frame();
        }
        match told.reply() {
            Some(Reply::Refused { code, .. }) => code,
            other => panic!("the door refuses: {other:?}"),
        }
    }

    pub(super) fn ask(&mut self, verb: &str, args: &[(&str, &str)]) -> Value {
        let told = self.put(verb, args);
        self.answered(told)
    }

    pub(super) fn sent(&mut self, words: &str) -> Value {
        self.ask("message-send", &[("instance", INSTANCE), ("line", "all"), ("text", words)])
    }

    pub(super) fn hold(&mut self, kind: Kind, landing: Landed) -> Sender<()> {
        let (go, wait) = channel::<()>();
        let up = self.sh.house_spawn(kind, Site::Page, Ask::Read, move |_| {
            let _ = wait.recv();
            landing
        });
        assert!(up, "a step already reaching a station holds the turn");
        go
    }

    pub(super) fn holding_the_relay(&mut self, answer: Result<eravon_literals::json::Out, String>) -> Sender<()> {
        self.quiet();
        self.hold(Kind::Post, Landed::Post(Box::new(Done::of(Step::MsgStatus, answer))))
    }

    pub(super) fn an_earlier_send(&mut self) {
        let me = self.d.b.me.clone();
        self.sh.desk.sh.wallet.get_or_insert_with(|| crate::house::wallet::Wallet { me, ..Default::default() }).sent_out = Some(Ok(earlier()));
    }

    pub(super) fn ready_to_send(&mut self) {
        self.quiet();
        self.sh.desk.sh.on_mut(1).sync.table = crate::house::shell::Table::Ready;
        assert_eq!(self.sh.send_why(1), None, "this home can send on chain 1");
    }
}

fn own_letter(v: &Value, what: &str) -> i64 {
    assert_eq!(flag(v, "ok"), Some(true), "{what}: {v:?}");
    assert!(!word(v, "id").is_empty() && v.member("to").is_some() && v.member("seq").is_some(), "{what}: victim: an agent that sent one letter through the desktop, is handed something else as the answer and sends it again: {v:?}");
    assert!(v.member("conversations").is_none() && v.member("messages").is_none(), "{what}: {v:?}");
    v.member("seq").and_then(|x| x.as_int()).map(|x| x as i64).unwrap_or(-1)
}

fn name(test: &str) -> String {
    format!("house::post::door_live::{test}")
}

pub(super) fn alone(name: &str, flag: &str) -> bool {
    if std::env::var(flag).is_ok() {
        return true;
    }
    let me = std::env::current_exe().expect("this test binary");
    let short = if cfg!(windows) || std::env::temp_dir().as_os_str().len() <= 20 { std::env::temp_dir() } else { std::path::PathBuf::from("/tmp") };
    let out = std::process::Command::new(me).args([name.to_string(), format!("--{}", "exact"), "--test-threads=1".to_string()]).env(flag, "1").env(eravon_os::DATA_VAR, short.join(format!("eravon-door-{}", std::process::id()))).env("TMPDIR", &short).output().expect("the child runs");
    assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    false
}

fn letters(seat: Seat, tag: &str) {
    let mut s = Door::open(tag, seat);
    assert!(s.sh.desk.post.instance.is_empty() && s.sh.desk.post.list.is_none(), "no conversation has been read since the window opened");
    let v: Vec<i64> = ["第一封", "第二封", "第三封"].iter().map(|w| own_letter(&s.sent(w), w)).collect();
    assert!(v.windows(2).all(|w| w[0] < w[1]), "each answer carries its own number: {v:?}");
    s.quiet();
    let _ = crate::action::apply_settled(&mut s.sh, crate::action::Action::Lock);
    s.until("the door closes with the lock", |sh| sh.door.is_none());
    let pin = crate::secret::Secret::of(PIN);
    assert_eq!(crate::action::apply_settled(&mut s.sh, crate::action::Action::Unlock { pin }), crate::action::Applied::Unlocked);
    s.sh.after_unlock();
    s.until("the door opens again", |sh| sh.door.is_some());
    assert!(own_letter(&s.sent("解锁之后"), "after a lock") > v[2]);
}

#[test]
fn a_letter_sent_through_the_door_before_any_conversation_was_read_is_answered_with_that_letter() {
    if alone(&name("a_letter_sent_through_the_door_before_any_conversation_was_read_is_answered_with_that_letter"), FLAG) {
        letters(Seat::Buyer, "door-buyer");
    }
}

#[test]
fn a_seller_letter_sent_through_the_door_is_answered_with_that_letter_too() {
    if alone(&name("a_seller_letter_sent_through_the_door_is_answered_with_that_letter_too"), FLAG) {
        letters(Seat::Seller, "door-seller");
    }
}

#[test]
fn a_letter_sent_while_the_window_reads_the_same_conversation_is_answered_with_that_letter() {
    if !alone(&name("a_letter_sent_while_the_window_reads_the_same_conversation_is_answered_with_that_letter"), FLAG) {
        return;
    }
    let mut s = Door::open("door-page", Seat::Buyer);
    let list = Act::with(Step::MsgList, &[("instance", INSTANCE), ("line", "all")]);
    let _ = crate::house::exec::run(&mut s.sh, &list);
    s.quiet();
    for w in ["开着消息页发的第一封", "第二封"] {
        let told = s.put("message-send", &[("instance", INSTANCE), ("line", "all"), ("text", w)]);
        s.taken(w, &told);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let mut waited = false;
        while !told.done() {
            assert!(std::time::Instant::now() < end, "victim: an agent whose letter went out and is never answered");
            let g = super::listen::generation();
            if s.sh.desk.post.seen_gen != g || (!waited && s.sh.desk.door_local.is_some()) {
                waited = s.sh.desk.door_local.is_some();
                s.sh.desk.post.seen_gen = g;
                let _ = crate::house::exec::run(&mut s.sh, &list);
            }
            s.frame();
        }
        own_letter(&told.value(), w);
    }
}

#[test]
fn evidence_submitted_through_the_door_is_answered_with_the_submission() {
    if !alone(&name("evidence_submitted_through_the_door_is_answered_with_the_submission"), FLAG) {
        return;
    }
    let mut s = Door::open("door-evidence", Seat::Buyer);
    let id = s.d.say("交付包缺授权书");
    s.ready_to_send();
    let v = s.ask("message-evidence", &[("instance", INSTANCE), ("messages", &id), ("send", "true"), ("wait", "1")]);
    assert_eq!(s.d.chain.sent(), 1, "one transaction: {v:?}");
    assert_eq!((flag(&v, "ok"), v.member("messages").and_then(|m| m.as_arr()).is_some()), (Some(true), false), "victim: a party told a list of messages for evidence just paid for: {v:?}");
    assert!(!word(&v, "txHash").is_empty() && !word(&v, "manifest").is_empty(), "{v:?}");
}

#[test]
fn a_mute_through_the_door_while_the_window_sends_a_letter_is_answered_as_a_mute() {
    if !alone(&name("a_mute_through_the_door_while_the_window_sends_a_letter_is_answered_as_a_mute"), FLAG) {
        return;
    }
    let mut s = Door::open("door-other", Seat::Buyer);
    let go = s.holding_the_relay(Ok(earlier()));
    let told = s.put("message-mute", &[("instance", INSTANCE), ("on", "true")]);
    s.until("the request waits its turn", |sh| sh.desk.door_local.is_some());
    let _ = go.send(());
    let muted = |s: &Door| matches!(&s.sh.desk.post.said, Some(Ok(o)) if super::rows::flag(o, "muted"));
    let mut sent = false;
    let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !told.done() && std::time::Instant::now() < end {
        if muted(&s) && !sent {
            sent = true;
            let _ = crate::house::exec::run(&mut s.sh, &Act::with(Step::MsgSend, &[("instance", INSTANCE), ("line", "all"), ("text", "窗里同时发的一封")]));
        }
        s.frame();
    }
    let v = told.value();
    assert_eq!((flag(&v, "muted"), v.member("id").is_none()), (Some(true), true), "victim: an agent answered with another person's letter: {v:?}");
}

#[test]
fn a_refused_message_command_stays_refused_when_the_inbox_is_read_after_it() {
    if !alone(&name("a_refused_message_command_stays_refused_when_the_inbox_is_read_after_it"), FLAG) {
        return;
    }
    let mut s = Door::open("door-refused", Seat::Buyer);
    let go = s.holding_the_relay(Ok(earlier()));
    let told = s.put("message-fetch", &[("instance", INSTANCE), ("message", "no-such-letter"), ("out", &s.d.b.root.display().to_string())]);
    s.until("the request waits its turn", |sh| sh.desk.door_local.is_some());
    let _ = crate::house::exec::run(&mut s.sh, &Act::of(Step::MsgInbox));
    let _ = go.send(());
    let v = s.answered(told);
    assert_eq!((flag(&v, "ok"), v.member("conversations").is_none()), (Some(false), true), "victim: an agent told its file is here when the command was refused: {v:?}");
}

#[test]
fn a_letter_that_went_out_is_not_refused_because_a_read_after_it_failed() {
    if !alone(&name("a_letter_that_went_out_is_not_refused_because_a_read_after_it_failed"), FLAG) {
        return;
    }
    let mut s = Door::open("door-readfail", Seat::Buyer);
    let go = s.holding_the_relay(Err("E_UNREADABLE: the inbox does not read".into()));
    let told = s.put("message-send", &[("instance", INSTANCE), ("line", "all"), ("text", "发成了的一封")]);
    s.taken("message-send", &told);
    for _ in 0..20 {
        s.frame();
    }
    let _ = go.send(());
    let v = s.answered(told);
    own_letter(&v, "a send whose later read fails");
}

#[test]
fn money_sent_through_the_door_is_answered_with_its_own_hash_though_the_settings_were_saved_meanwhile() {
    if !alone(&name("money_sent_through_the_door_is_answered_with_its_own_hash_though_the_settings_were_saved_meanwhile"), FLAG) {
        return;
    }
    let mut s = Door::open("door-epoch", Seat::Buyer);
    s.ready_to_send();
    s.an_earlier_send();
    s.d.chain.hold();
    let told = s.put("wallet-send", &[("to", TO), ("chain", "1"), ("amount", "5"), ("send", "true")]);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while s.d.chain.sent() == 0 && !told.done() && std::time::Instant::now() < end {
        s.frame();
    }
    assert_eq!(s.d.chain.sent(), 1, "the money left once: {:?}", told.done().then(|| "answered before it left"));
    s.sh.moved();
    s.frame();
    s.frame();
    s.d.chain.mine();
    let v = s.answered(told);
    let tx = s.d.chain.on(|t| t.commits[0].0.clone());
    assert_ne!(word(&v, "mark"), MARK, "victim: a person whose payment is answered with the hash of an earlier one: {v:?}");
    assert_eq!(flag(&v, "ok"), Some(true), "the payment went through: {v:?}");
    assert!(format!("{v:?}").contains(&tx), "victim: a person who is not told the hash of the payment that left: {v:?}");
}

#[test]
fn a_payment_through_the_door_is_answered_with_its_own_when_another_wallet_job_lands_after_it() {
    if !alone(&name("a_payment_through_the_door_is_answered_with_its_own_when_another_wallet_job_lands_after_it"), FLAG) {
        return;
    }
    let mut s = Door::open("door-quote", Seat::Buyer);
    s.ready_to_send();
    let (go, wait) = channel::<()>();
    s.sh.desk.acting = Some(Step::WlQuote);
    s.an_earlier_send();
    assert!(s.sh.spawn_wallet_at(Site::Page, Ask::Asked, move |_, _, _, mut w, _| {
        let _ = wait.recv();
        w.sent_out = Some(Ok(earlier()));
        w
    }));
    s.sh.desk.acting = None;
    let told = s.put("wallet-send", &[("to", TO), ("chain", "1"), ("amount", "5"), ("send", "true")]);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while (s.d.chain.sent() == 0 || s.sh.tasks.in_flight(Kind::WalletSend)) && std::time::Instant::now() < end {
        s.frame();
    }
    let _ = go.send(());
    let v = s.answered(told);
    let tx = s.d.chain.on(|t| t.commits[0].0.clone());
    assert!(word(&v, "mark").is_empty() && format!("{v:?}").contains(&tx), "victim: a person whose payment is answered by whatever landed last: {v:?}");
}

#[test]
fn a_receipt_through_the_door_is_never_answered_with_the_one_before() {
    if !alone(&name("a_receipt_through_the_door_is_never_answered_with_the_one_before"), FLAG) {
        return;
    }
    let mut s = Door::open("door-paste", Seat::Seller);
    s.ready_to_send();
    let me = s.d.b.me.clone();
    let paste = |s: &mut Door, moved: bool| {
        let mut o = crate::house::orders::Orders { me: me.clone(), ..Default::default() };
        o.said = Some(crate::house::seller::Said::bad("E_UNREADABLE", MARK));
        s.sh.desk.sh.seller.orders = Some(o);
        let told = s.put("receipt-paste", &[("receipt", "not a receipt")]);
        s.taken("receipt-paste", &told);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while s.sh.desk.door_local.is_none() && !told.done() && std::time::Instant::now() < end {
            let _ = s.sh.drain_at(0.0);
        }
        if moved {
            s.sh.moved();
        }
        s.answered(told)
    };
    let own = paste(&mut s, false);
    s.quiet();
    let moved = paste(&mut s, true);
    for (v, when) in [(&own, "alone"), (&moved, "with a setting saved meanwhile")] {
        assert!(word(v, "detail").contains("E_RECEIPT_PREFIX"), "{when}: victim: a seller told of an earlier receipt, or of nothing: {v:?}");
    }
}

#[test]
fn a_quote_through_the_door_is_never_answered_with_the_one_before() {
    if !alone(&name("a_quote_through_the_door_is_never_answered_with_the_one_before"), FLAG) {
        return;
    }
    let mut s = Door::open("door-price", Seat::Buyer);
    s.ready_to_send();
    let me = s.d.b.me.clone();
    let bad = crate::house::seller::Said::bad("E_UNREADABLE", MARK);
    let w = s.sh.desk.sh.wallet.get_or_insert_with(|| crate::house::wallet::Wallet { me: me.clone(), ..Default::default() });
    w.quote = Some(crate::house::swap::QuoteRead { key: crate::house::swap::QuoteKey { chain: 1, pay: None, get: None, amount: "1".into() }, at: NOW, got: Err(bad) });
    let usdc = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";
    let told = s.put("wallet-quote", &[("chain", "1"), ("from-token", eravon_literals::constants::FLOW_COIN_NATIVE), ("to-token", usdc), ("amount", "5")]);
    s.taken("wallet-quote", &told);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while s.sh.desk.door_local.is_none() && !told.done() && std::time::Instant::now() < end {
        let _ = s.sh.drain_at(0.0);
    }
    s.sh.moved();
    let v = s.answered(told);
    assert_eq!(word(&v, "downToken"), "E_SWAP_NO_POOL", "victim: a person shown the price of an earlier quote: {v:?}");
}

#[test]
fn a_payment_that_did_not_start_or_crashed_is_named_and_never_answered_with_an_earlier_one() {
    if !alone(&name("a_payment_that_did_not_start_or_crashed_is_named_and_never_answered_with_an_earlier_one"), FLAG) {
        return;
    }
    let mut s = Door::open("door-lost", Seat::Buyer);
    s.ready_to_send();
    let pay = [("to", TO), ("chain", "1"), ("amount", "5"), ("send", "true")];
    s.an_earlier_send();
    crate::task::pretend_thread_fails(true);
    let told = s.put("wallet-send", &pay);
    let mut told = Some(told);
    for _ in 0..200 {
        s.frame();
        if told.as_ref().is_some_and(|t| t.done()) {
            break;
        }
    }
    crate::task::pretend_thread_fails(false);
    let v = s.answered(told.take().expect("asked"));
    assert_eq!((word(&v, "downToken").as_str(), word(&v, "mark").as_str()), ("E_OUTCOME_LOST", ""), "victim: a person told an earlier payment's hash for one that never started: {v:?}");
    assert!(word(&v, "detail").contains("wallet-tx"), "it names where to look before paying again: {v:?}");
    s.quiet();
    s.an_earlier_send();
    let (go, wait) = channel::<()>();
    s.sh.desk.acting = Some(Step::WlSend);
    assert!(s.sh.spawn_wallet_at(Site::Page, true, move |_, _, _, mut w, _| {
        let _ = wait.recv();
        w.sent_out = Some(Ok(earlier()));
        w
    }));
    s.sh.desk.acting = None;
    let told = s.put("wallet-send", &pay);
    for _ in 0..100 {
        s.frame();
    }
    let _ = go.send(());
    let v = s.answered(told);
    assert_eq!((word(&v, "downToken").as_str(), s.d.chain.sent()), ("E_IN_FLIGHT", 0), "victim: a person handed the window's payment as the answer to theirs: {v:?}");
}

#[test]
fn a_payment_held_for_approval_is_answered_with_its_own_once_the_person_approves() {
    if !alone(&name("a_payment_held_for_approval_is_answered_with_its_own_once_the_person_approves"), FLAG) {
        return;
    }
    let mut s = Door::open("door-approve", Seat::Buyer);
    let to = crate::machine::CliAnchor::Queue;
    assert_eq!(crate::action::apply(&mut s.sh, crate::action::Action::SetCliAnchor { to }), crate::action::Applied::CliAnchorSet(to));
    s.ready_to_send();
    s.an_earlier_send();
    let told = s.put("wallet-send", &[("to", TO), ("chain", "1"), ("amount", "5"), ("send", "true"), ("wait", "60")]);
    s.until("the card stands", |sh| crate::house::approve::awaiting(sh).is_some());
    assert_eq!(s.d.chain.sent(), 0, "nothing leaves before a person approves");
    crate::house::approve::approve(&mut s.sh);
    let v = s.answered(told);
    let tx = s.d.chain.on(|t| t.commits[0].0.clone());
    assert!(word(&v, "mark").is_empty() && format!("{v:?}").contains(&tx), "{v:?}");
}

#[test]
fn the_lines_of_an_order_of_others_are_refused_as_not_this_seats_and_not_as_not_read_yet() {
    if !alone(&name("the_lines_of_an_order_of_others_are_refused_as_not_this_seats_and_not_as_not_read_yet"), FLAG) {
        return;
    }
    let mut s = Door::open("door-others", Seat::Buyer);
    for (verb, args) in [("message-lines", vec![("instance", OTHERS)]), ("message-list", vec![("instance", OTHERS), ("line", "all")])] {
        let v = format!("{:?}", s.ask(verb, &args));
        assert!(v.contains("E_MSG_NO_CASE") && !v.contains("E_MSG_CHAIN_UNREAD"), "victim: one who asks for an order that is not theirs, is told it is not read yet, and asks again without end: {verb} {v}");
    }
}

const OTHERS: &str = "0x00000000000000000000000000000000000000ee";

#[test]
fn a_command_through_the_door_with_nothing_else_going_on_is_answered_as_it_always_was() {
    if !alone(&name("a_command_through_the_door_with_nothing_else_going_on_is_answered_as_it_always_was"), FLAG) {
        return;
    }
    let mut s = Door::open("door-same", Seat::Buyer);
    s.d.say("一封留着的信");
    s.ready_to_send();
    let usdc = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";
    let asks: [(&str, &[(&str, &str)], &str); 20] = [
        ("message-lines", &[("instance", INSTANCE)], "company instance lines live members muted ok on pulledAt receiving setUp unread"),
        ("message-list", &[("instance", INSTANCE), ("line", "all")], "cursor instance line live messages more ok pulledAt"),
        ("message-inbox", &[], "conversations count live ok pulledAt setUp"),
        ("message-status", &[], "address currentKey files inbox key live ok on pulledAt setUp setUpAt"),
        ("message-read", &[("instance", INSTANCE), ("line", "all")], "instance line ok through unread"),
        ("message-send", &[("instance", INSTANCE), ("line", "all"), ("text", "又一封")], "id ok seq to"),
        ("message-mute", &[("instance", INSTANCE), ("on", "true")], "instance muted ok"),
        ("settings-inbox-add", &[("url", "wss://relay.example")], "files inbox ok published"),
        ("settings-inbox-remove", &[("url", "wss://relay.example")], "files inbox ok published"),
        ("settings-files-add", &[("url", "not a station")], "E_MSG_STATION_URL"),
        ("wallet-balance", &[], "chains coins formers me native nativeText ok worth"),
        ("wallet-tx", &[], "ok txs"),
        ("wallet-flows", &[], "flows ok"),
        ("wallet-send", &[("to", TO), ("chain", "1"), ("amount", "5")], "amount available balance endpointCount endpointSource feeKept ok sent to token tx why"),
        ("wallet-quote", &[("chain", "1"), ("from-token", eravon_literals::constants::FLOW_COIN_NATIVE), ("to-token", usdc), ("amount", "5")], "E_SWAP_NO_POOL"),
        ("note-list", &[], "messages notes ok"),
        ("book-add", &[("to", TO), ("label", "林")], "address label ok"),
        ("order-label", &[("instance", INSTANCE), ("label", "老主顾")], "address label ok"),
        ("book-list", &[("q", "林")], "entries ok"),
        ("wallet-swap-cancel", &[("flow", "f-1")], "E_FLOW_NO_FLOW"),
    ];
    let mut lines = Vec::new();
    for (verb, args, want) in asks {
        s.quiet();
        let told = s.put(verb, args);
        let v = s.answered(told);
        let mut members: Vec<&str> = match &v {
            Value::Obj(m) => m.iter().map(|(k, _)| k.as_str()).collect(),
            _ => Vec::new(),
        };
        members.sort_unstable();
        let got = if flag(&v, "ok") == Some(true) { members.join(" ") } else { word(&v, "downToken") };
        assert_eq!(got, want, "{verb}: victim: a script that reads the members this command always had: {v:?}");
        for (k, n) in [("messages", 1), ("conversations", 1), ("entries", 1), ("chains", 1)] {
            if let Some(l) = v.member(k).and_then(|x| x.as_arr()) {
                assert_eq!(l.len(), n, "{verb}: {k}: {v:?}");
            }
        }
        lines.push(format!("{verb} {}", format!("{v:?}").replace(&s.d.b.root.display().to_string(), "<root>")));
    }
    if let Ok(at) = std::env::var("ERAVON_DOOR_BODIES") {
        std::fs::write(at, lines.join("\n")).expect("the bodies kept");
    }
}

#[test]
fn a_relay_refused_on_the_phone_still_says_why_on_its_settings_page() {
    if !alone(&name("a_relay_refused_on_the_phone_still_says_why_on_its_settings_page"), FLAG) {
        return;
    }
    let mut s = Door::open("door-phone", Seat::Buyer);
    let _ = crate::house::exec::run(&mut s.sh, &Act::with(Step::SetInboxAdd, &[("url", "not a relay")]));
    s.quiet();
    super::listen::poke();
    let now = super::listen::generation();
    s.until("the inbox is read again behind the page", |sh| sh.desk.post.inbox_gen.is_some_and(|g| g >= now));
    s.quiet();
    let page = crate::house::handset::shown_out(&s.sh, "settings");
    assert!(!super::rows::text(&page, "postSaid").is_empty(), "victim: a person on the phone whose relay is not added and who is not told why");
}

#[test]
fn a_measure_of_the_home_cut_short_by_a_saved_setting_is_never_answered_with_the_last_one() {
    if !alone(&name("a_measure_of_the_home_cut_short_by_a_saved_setting_is_never_answered_with_the_last_one"), FLAG) {
        return;
    }
    let mut s = Door::open("door-measure", Seat::Buyer);
    s.quiet();
    let v = s.ask("home-measure", &[]);
    assert_eq!(flag(&v, "ok"), Some(true), "measured: {v:?}");
    s.quiet();
    s.sh.archive = Some(crate::shell::ArchiveRead { bytes: 4242, records: 1 });
    let told = s.put("home-measure", &[]);
    s.taken("home-measure", &told);
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while s.sh.desk.door_local.is_none() && !told.done() && std::time::Instant::now() < end {
        s.sh.door_turn(&[]);
    }
    s.sh.moved();
    let v = s.answered(told);
    assert_eq!(word(&v, "downToken"), "E_OUTCOME_LOST", "victim: a person told last week's size of the home as today's: {v:?}");
}

impl Door {
    fn held(&mut self, told: &Told) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while self.sh.desk.door_local.is_none() && !told.done() && std::time::Instant::now() < end {
            self.sh.door_turn(&[]);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(self.sh.desk.door_local.is_some(), "the request stands at the door");
    }

    fn sent_out(&mut self, n: usize, told: &Told) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while self.d.chain.sent() < n && !told.done() && std::time::Instant::now() < end {
            self.frame();
        }
        assert_eq!(self.d.chain.sent(), n, "it left");
    }

    fn lock(&mut self) {
        assert_eq!(crate::action::apply(&mut self.sh, crate::action::Action::Lock), crate::action::Applied::LockedUp);
    }

    fn queue_only(&mut self) {
        let to = crate::machine::CliAnchor::Queue;
        assert_eq!(crate::action::apply(&mut self.sh, crate::action::Action::SetCliAnchor { to }), crate::action::Applied::CliAnchorSet(to));
    }

    fn queued(&mut self, verb: &str, args: &[(&str, &str)]) {
        let told = self.put(verb, args);
        let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while !told.done() && std::time::Instant::now() < end {
            self.frame();
        }
        assert!(matches!(told.reply(), Some(Reply::Queued { .. })), "{verb} waits for a person");
    }

    fn approved(&mut self, n: usize) -> Vec<(bool, String)> {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
        let mut said = Vec::new();
        while said.len() < n && std::time::Instant::now() < end {
            self.sh.desk.sh.toasts.clear();
            self.frame();
            said.extend(self.sh.desk.door_lines.drain(..).chain(self.sh.desk.sh.toasts.drain(..)).filter(|t| t.head.contains("buyer-")).map(|t| (t.tone == crate::house::seller::Tone::Ok, format!("{} {}", t.head, t.detail.unwrap_or_default()))));
        }
        said
    }
}

const PAY: [(&str, &str); 4] = [("to", TO), ("chain", "1"), ("amount", "5"), ("send", "true")];

#[test]
fn a_balance_asked_through_the_door_leaves_the_quote_and_the_search_the_person_has_open() {
    if !alone(&name("a_balance_asked_through_the_door_leaves_the_quote_and_the_search_the_person_has_open"), FLAG) {
        return;
    }
    use eravon_terms::u256::U256;
    use eravon_wallet::swap as sw;
    let mut s = Door::open("door-sheet", Seat::Buyer);
    let _ = crate::house::exec::run(&mut s.sh, &Act::with(Step::Page, &[("to", "wallet")]));
    s.ready_to_send();
    let n = |x: &str| U256::from_dec(x).expect("a number");
    let usdc = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48".to_string();
    let form = crate::house::desk::SwapForm { chain: 1, pay: None, get: Some(usdc.clone()), amount: "0.1".into(), slippage: eravon_literals::constants::SLIPPAGE_DEFAULT_BPS, minutes: eravon_literals::constants::DEADLINE_DEFAULT_MINS, gasless: None };
    let got = sw::Quote { chain: 1, route: sw::Route::Pool, pay: None, get: Some(usdc), amount: n("100000000000000000"), fee: 500, out: n("341520000"), gas: 120_000, impact_bps: None, way: sw::Way::None, spender: String::new(), allowance: U256::ZERO, private: None, fee_need: Ok(n("20000000000000")), agreement: "agreed" };
    let dry = (crate::house::desk::BridgeKey { from: 1, to: 10, coin: None }, "0.01".to_string(), Ok(crate::house::wallet::BridgeDry::default()));
    let w = s.sh.desk.sh.wallet.as_mut().expect("the wallet page is open");
    let key = crate::house::swap::key_of(w, &form).expect("a quote key");
    w.quote = Some(crate::house::swap::QuoteRead { key, at: crate::house::desk::wall_now(), got: Ok(got) });
    w.bridge = Some(dry.clone());
    s.sh.desk.swap_form = Some(form);
    s.sh.desk.book_q = "小林".into();
    let lit = |s: &Door| crate::house::shown::swap::view(&s.sh, crate::house::i18n::Lang::Zh).is_some_and(|v| v.main.lit);
    assert!(lit(&s), "the swap key is lit before");
    for (verb, member) in [("wallet-balance", "native"), ("wallet-tx", "txs"), ("wallet-flows", "flows"), ("note-list", "notes"), ("book-list", "entries")] {
        let v = s.ask(verb, if verb == "book-list" { &[("q", "别人")] } else { &[] });
        assert!(flag(&v, "ok") == Some(true) && v.member(member).is_some(), "{verb}: its own answer: {v:?}");
        s.ready_to_send();
        let w = s.sh.desk.sh.wallet.as_ref().expect("the wallet");
        assert!(w.quote.is_some(), "{verb}: victim: a person swapping whose price vanishes each time an agent asks for a balance");
        assert_eq!(w.bridge, Some(dry.clone()), "{verb}: victim: a person bridging whose figures vanish");
        assert!(lit(&s), "{verb}: the swap key stays lit");
        assert_eq!(s.sh.desk.book_q, "小林", "{verb}: victim: a person whose search is replaced by an agent's");
    }
}

#[test]
fn money_in_flight_when_the_window_is_locked_is_answered_as_maybe_sent() {
    if !alone(&name("money_in_flight_when_the_window_is_locked_is_answered_as_maybe_sent"), FLAG) {
        return;
    }
    let mut s = Door::open("door-lock", Seat::Buyer);
    s.ready_to_send();
    s.d.chain.hold();
    let told = s.put("wallet-send", &PAY);
    s.sent_out(1, &told);
    s.lock();
    let v = s.answered(told);
    assert_eq!(word(&v, "downToken"), "E_OUTCOME_LOST", "victim: an agent told only that the desktop closed, that pays again: {v:?}");
    assert!(word(&v, "detail").contains("wallet-tx"), "{v:?}");
}

#[test]
fn evidence_in_flight_when_the_window_is_locked_is_answered_as_maybe_sent() {
    if !alone(&name("evidence_in_flight_when_the_window_is_locked_is_answered_as_maybe_sent"), FLAG) {
        return;
    }
    let mut s = Door::open("door-lock-ev", Seat::Buyer);
    let id = s.d.say("交付包缺授权书");
    s.ready_to_send();
    s.d.chain.hold();
    let told = s.put("message-evidence", &[("instance", INSTANCE), ("messages", &id), ("send", "true")]);
    s.sent_out(1, &told);
    s.lock();
    let v = s.answered(told);
    assert_eq!(word(&v, "downToken"), "E_OUTCOME_LOST", "victim: a party that pays for the same evidence again: {v:?}");
    assert!(word(&v, "detail").contains("evidence before sending it again"), "{v:?}");
}

#[test]
fn a_command_still_waiting_its_turn_when_the_window_is_locked_is_answered_as_not_done() {
    if !alone(&name("a_command_still_waiting_its_turn_when_the_window_is_locked_is_answered_as_not_done"), FLAG) {
        return;
    }
    let mut s = Door::open("door-lock-turn", Seat::Buyer);
    let go = s.holding_the_relay(Ok(earlier()));
    let told = s.put("message-mute", &[("instance", INSTANCE), ("on", "true")]);
    s.held(&told);
    s.lock();
    let _ = go.send(());
    let v = s.answered(told);
    assert_eq!(word(&v, "downToken"), "E_LOCKED", "victim: an agent not told that its command was never begun: {v:?}");
    eravon_vault::keybox::unlock(PIN).expect("the vault opens again");
    assert!(!s.d.b.book_here().mute, "nothing was done");
}

#[test]
fn a_person_approving_one_request_leaves_the_one_waiting_at_the_door_its_answer() {
    if !alone(&name("a_person_approving_one_request_leaves_the_one_waiting_at_the_door_its_answer"), FLAG) {
        return;
    }
    let mut s = Door::open("door-two", Seat::Buyer);
    s.queue_only();
    s.ready_to_send();
    s.queued("wallet-send", &PAY);
    let go = s.holding_the_relay(Ok(earlier()));
    let told = s.put("message-mute", &[("instance", INSTANCE), ("on", "true")]);
    s.held(&told);
    crate::house::approve::approve(&mut s.sh);
    s.frame();
    let _ = go.send(());
    let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !told.done() && std::time::Instant::now() < end {
        s.frame();
    }
    assert!(told.done(), "victim: an agent never answered, and every command after it shut out, because a person approved another");
    assert_eq!(flag(&told.value(), "muted"), Some(true));
    let said = s.approved(1);
    assert!(said.len() == 1 && said[0].0 && s.d.chain.sent() == 1, "the approved one ran after it: {said:?}");
    let v = s.ask("message-status", &[]);
    assert_eq!(flag(&v, "ok"), Some(true), "the door still takes requests: {v:?}");
}

#[test]
fn two_requests_approved_one_after_the_other_each_end_in_their_own_result() {
    if !alone(&name("two_requests_approved_one_after_the_other_each_end_in_their_own_result"), FLAG) {
        return;
    }
    let mut s = Door::open("door-twice", Seat::Buyer);
    let id = s.d.say("交付包缺授权书");
    s.queue_only();
    s.ready_to_send();
    s.queued("wallet-send", &PAY);
    s.queued("message-evidence", &[("instance", INSTANCE), ("messages", &id), ("send", "true")]);
    s.ready_to_send();
    crate::house::approve::approve(&mut s.sh);
    crate::house::approve::approve(&mut s.sh);
    let said = s.approved(2);
    assert_eq!((said.iter().filter(|(ok, _)| *ok).count(), s.d.chain.sent()), (2, 2), "victim: a person told a payment they approved failed while it is on chain, who approves it again: {said:?}");
    let v = s.ask("wallet-tx", &[]);
    let kept = format!("{v:?}");
    for tx in s.d.chain.on(|t| t.commits.iter().map(|(tx, _)| tx.clone()).collect::<Vec<_>>()) {
        assert!(kept.contains(&tx), "each has its own hash: {kept}");
    }
}

#[test]
fn an_update_check_that_never_ran_is_refused_and_not_answered_with_what_was_known_before() {
    if !alone(&name("an_update_check_that_never_ran_is_refused_and_not_answered_with_what_was_known_before"), FLAG) {
        return;
    }
    let mut s = Door::open("door-update", Seat::Buyer);
    s.quiet();
    s.sh.update.auto = true;
    crate::task::pretend_thread_fails(true);
    let told = s.put("update-check", &[]);
    s.held(&told);
    crate::task::pretend_thread_fails(false);
    let v = s.answered(told);
    assert!(flag(&v, "ok") == Some(false) && !word(&v, "downToken").is_empty(), "victim: a person told the check was made and nothing is new: {v:?}");
}

#[test]
fn a_page_read_overtaken_by_a_saved_setting_is_read_again_and_answered() {
    if !alone(&name("a_page_read_overtaken_by_a_saved_setting_is_read_again_and_answered"), FLAG) {
        return;
    }
    let mut s = Door::open("door-again", Seat::Buyer);
    let _ = crate::house::exec::run(&mut s.sh, &Act::with(Step::Page, &[("to", "wallet")]));
    s.quiet();
    let told = s.put("wallet-balance", &[]);
    s.held(&told);
    s.sh.moved();
    let v = s.answered(told);
    assert!(flag(&v, "ok") == Some(true) && !word(&v, "native").is_empty(), "victim: an agent told its balance is lost because a person saved a setting: {v:?}");
}

#[test]
fn a_command_that_came_before_the_first_read_waits_for_it_and_does_nothing_if_the_key_or_the_seat_changed() {
    if !alone(&name("a_command_that_came_before_the_first_read_waits_for_it_and_does_nothing_if_the_key_or_the_seat_changed"), FLAG) {
        return;
    }
    let mut s = Door::open("door-first", Seat::Buyer);
    let _ = crate::house::exec::run(&mut s.sh, &Act::with(Step::Page, &[("to", "wallet")]));
    let me = s.sh.desk.addr.clone();
    for want in ["", "E_DOOR_OTHER_KEY", "E_DESK_OTHER_SEAT"] {
        s.quiet();
        s.sh.desk.sh.on_mut(1).sync.table = crate::house::shell::Table::Unread;
        let go = s.hold(Kind::Sync, Landed::Remind(Vec::new()));
        let told = s.put("wallet-balance", &[]);
        s.held(&told);
        s.frame();
        assert!(!told.done(), "it waits for the first read");
        match want {
            "E_DOOR_OTHER_KEY" => s.sh.desk.addr = TO.into(),
            "E_DESK_OTHER_SEAT" => s.sh.desk.sh.set_seat(crate::house::shell::Seat::Seller),
            _ => {}
        }
        let _ = go.send(());
        let v = s.answered(told);
        assert_eq!(word(&v, "downToken"), want, "victim: a request made for one key and done with another: {v:?}");
        assert_eq!(flag(&v, "ok"), Some(want.is_empty()), "{v:?}");
        s.sh.desk.addr = me.clone();
        s.sh.desk.sh.set_seat(crate::house::shell::Seat::Buyer);
    }
}

#[test]
fn a_payment_whose_job_crashed_is_answered_as_maybe_sent() {
    if !alone(&name("a_payment_whose_job_crashed_is_answered_as_maybe_sent"), FLAG) {
        return;
    }
    let mut s = Door::open("door-crash", Seat::Buyer);
    s.ready_to_send();
    s.an_earlier_send();
    crate::house::slip::pretend_crash(Some(Kind::WalletSend));
    let v = s.ask("wallet-send", &PAY);
    assert_eq!((word(&v, "downToken").as_str(), word(&v, "mark").as_str()), ("E_OUTCOME_LOST", ""), "{v:?}");
    assert!(word(&v, "detail").contains("wallet-tx"), "victim: a person not told where to look before paying again: {v:?}");
}

fn socks_stub(to: u16) -> (u16, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use std::io::{Read, Write};
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("a port").port();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let kept = seen.clone();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let seen = kept.clone();
            std::thread::spawn(move || {
                let (mut hello, mut head) = ([0u8; 3], [0u8; 5]);
                if s.read_exact(&mut hello).is_err() || s.write_all(&[5, 0]).is_err() || s.read_exact(&mut head).is_err() {
                    return;
                }
                let mut rest = vec![0u8; head[4] as usize + 2];
                if s.read_exact(&mut rest).is_err() || s.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).is_err() {
                    return;
                }
                seen.lock().expect("seen").push(String::from_utf8_lossy(&rest[..rest.len() - 2]).to_string());
                let Ok(up) = std::net::TcpStream::connect(("127.0.0.1", to)) else { return };
                let (mut s2, mut up2) = (s.try_clone().expect("clone"), up.try_clone().expect("clone"));
                let mut up = up;
                std::thread::spawn(move || {
                    let _ = std::io::copy(&mut s2, &mut up2);
                });
                let _ = std::io::copy(&mut up, &mut s);
            });
        }
    });
    (port, seen)
}

#[test]
fn the_windows_way_out_is_the_setting_whatever_a_command_through_the_door_came_with() {
    if !alone(&name("the_windows_way_out_is_the_setting_whatever_a_command_through_the_door_came_with"), FLAG) {
        return;
    }
    let mut s = Door::open("door-proxy", Seat::Buyer);
    let far = eravon_net::parse("https://node.invalid").expect("an address");
    let way = || eravon_net::way_for(&far, std::time::Duration::ZERO).choice;
    let set = |s: &mut Door, to: &str| {
        s.quiet();
        assert!(matches!(crate::action::apply(&mut s.sh, crate::action::Action::SetProxy { choice: to.to_string() }), crate::action::Applied::ProxySet(_)), "{to}: saved");
    };
    let now = NOW.to_string();
    let mine = "socks5://127.0.0.1:9";
    let typed = eravon_net::Choice::Manual(eravon_net::proxy_of(mine).expect("a proxy"));
    for round in 0..2 {
        for (to, want) in [("system", eravon_net::Choice::System), (mine, typed.clone()), ("none", eravon_net::Choice::Off), (mine, typed.clone()), ("system", eravon_net::Choice::System)] {
            set(&mut s, to);
            assert_eq!(way(), want, "round {round}, {to}: the next read goes the way just saved; victim: a person who set a proxy and is still seen by the node at their own address");
            let v = s.ask("list", &[("now", &now)]);
            assert!(v.member("misused").is_none(), "the command ran: {v:?}");
            assert_eq!(way(), want, "round {round}, {to}: a command through the door changes nothing");
        }
    }
    let node = s.d.chain.url.rsplit(':').next().and_then(|p| p.parse::<u16>().ok()).expect("the stub's port");
    let (proxy, seen) = socks_stub(node);
    set(&mut s, "none");
    let through = format!("socks5://127.0.0.1:{proxy}");
    let endpoint = format!("http://node.invalid:{node}");
    let told = s.put("list", &[("now", &now), ("endpoint", &endpoint), ("chain", "1"), ("proxy", &through)]);
    let v = s.answered(told);
    assert!(seen.lock().expect("seen").iter().any(|h| h == "node.invalid"), "the command goes by the proxy it came with: {v:?}");
    assert_eq!(way(), eravon_net::Choice::Off, "and the window keeps to its own");
    fn machine() -> Option<eravon_net::SystemProxies> {
        Some(eravon_net::SystemProxies { socks: eravon_net::proxy_of("socks5://127.0.0.1:19").ok(), ..Default::default() })
    }
    eravon_net::read_system_with(machine);
    set(&mut s, "system");
    let out = || eravon_net::way_for(&far, std::time::Duration::from_secs(5)).way;
    let by_machine = eravon_net::Way::Through(eravon_net::proxy_of("socks5://127.0.0.1:19").expect("a proxy"));
    assert_eq!(out(), by_machine, "following the system goes by the system's proxy");
    for args in [vec![("now", now.as_str())], vec![("now", now.as_str()), ("endpoint", endpoint.as_str()), ("chain", "1")], vec![("now", now.as_str()), ("endpoint", endpoint.as_str()), ("chain", "1"), ("proxy", through.as_str())]] {
        let told = s.put("list", &args);
        let v = s.answered(told);
        assert!(v.member("misused").is_none(), "the command ran: {v:?}");
        assert_eq!(out(), by_machine, "{args:?}: still by the system's proxy; victim: one who follows the system's proxy and is seen at their own address after one command through the window");
    }
}

#[test]
fn a_former_keys_dust_leaves_the_windows_wallet_and_what_can_move_has_its_button() {
    if !alone(&name("a_former_keys_dust_leaves_the_windows_wallet_and_what_can_move_has_its_button"), FLAG) {
        return;
    }
    let mut s = Door::open("door-dust", Seat::Buyer);
    let former = format!("0x{}", "d1".repeat(20));
    eravon_vault::store::change_identity(&s.d.b.data, &s.d.b.me, |t| t.former.push(former.clone())).expect("a former key");
    let mut rows = |held: u128, base: u64, headless: bool| {
        s.d.chain.on(|t| (t.natives, t.base_fee, t.headless, t.methods) = (vec![(former.clone(), held)], Some(base), headless, Vec::new()));
        s.sh.load_wallet();
        for _ in 0..2 {
            s.quiet();
            s.sh.refresh_for(crate::house::refresh::Cause::Key, None);
        }
        s.quiet();
        assert!(s.sh.desk.sh.failed_any().is_none(), "a header not read fails no round: {:?}", s.sh.desk.sh.failed_any());
        let asked = s.d.chain.on(|t| std::mem::take(&mut t.methods));
        assert!(asked.iter().all(|m| m != "eth_feeHistory" && m != "eth_gasPrice"), "no fee is asked by a refresh: {asked:?}");
        let w = s.sh.desk.sh.wallet.clone().expect("the wallet page");
        w.purses.iter().flat_map(|p| p.formers.iter()).map(|b| (b.native.clone().ok(), b.fee_unread)).collect::<Vec<_>>()
    };
    let (gwei, some) = (1_000_000_000u64, 500_000_000_000_000u128);
    let row = |held: u128, unread: bool| vec![(Some(held.to_string()), unread)];
    assert_eq!(rows(some, gwei, false), row(some, false), "victim: one whose refund to a former key is told as not read yet, with nothing to press");
    assert_eq!(rows(19_435_332_000, gwei, false), Vec::new(), "victim: one shown a row on a former key whose every press is refused");
    assert_eq!(rows(some, 30 * gwei, false), Vec::new(), "victim: one on a costly day pressing for what covers the tip and not the base fee");
    assert_eq!(rows(some, gwei, true), row(some, true), "a header no node gave is a fee not read, never a fee of nothing");
    assert_eq!(rows(some, gwei, false), row(some, false), "and the next round that reads it has the button again");
}

#[test]
fn the_export_page_is_read_when_it_is_open_and_not_behind_another_page() {
    if !alone(&name("the_export_page_is_read_when_it_is_open_and_not_behind_another_page"), FLAG) {
        return;
    }
    let mut s = Door::open("door-export", Seat::Buyer);
    let reads = |s: &Door| s.sh.tasks.starts(Kind::ExportRead) + s.sh.tasks.starts(Kind::Export);
    let refreshed = |s: &mut Door| {
        s.sh.refresh_for(crate::house::refresh::Cause::Key, None);
        s.quiet();
    };
    assert!(s.sh.go_page_now(None));
    refreshed(&mut s);
    let before = reads(&s);
    refreshed(&mut s);
    assert_eq!(reads(&s), before, "victim: one whose machine warms over a page nobody opened");
    assert!(s.sh.go_page_now(Some(crate::house::seller::Page::Export)));
    s.quiet();
    assert!(reads(&s) > before && s.sh.desk.sh.export.is_some(), "opened, it is read then");
    let open = reads(&s);
    refreshed(&mut s);
    assert!(reads(&s) > open, "and while it is open every round reads it again");
}
