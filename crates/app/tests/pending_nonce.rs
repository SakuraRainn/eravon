mod common;

use common::{node, Home, Node, PHRASE, PIN, Ran, Scene};
use eravon_galeed as k1;
use k1::Value;

const NOW: &str = "1758412800";
const H0: &str = "0x00000000000000000000000000000000000000000000000000000000000000f0";

fn obj(members: &[(&str, Value)]) -> Value {
    let mut m: Vec<(String, Value)> = members.iter().map(|(k, v)| ((*k).to_string(), v.clone())).collect();
    m.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
    Value::Obj(m)
}

fn text(s: &str) -> Value {
    Value::Str(s.to_string())
}

fn seller_home(tag: &str) -> Home {
    let mut h = Home::bare(tag);
    let made = h.run(&["seller-vault-init", "--chain", "1", "--data", h.data_s(), "--writer", "t", "--now", NOW, "--passcode", PIN, "--phrase", PHRASE], |_| {});
    assert_eq!(made.code, 0, "the vault is made: {} {}", made.text, made.err);
    h.address = made.get("address");
    h
}

fn block(h: &Home) -> String {
    let ladder = vec![("驳回".to_string(), 0), ("全额退款".to_string(), 10_000)];
    let judges = vec![eravon_goods::resolve::JudgeEl { judge: "0x00000000000000000000000000000000000000b1".into(), amanah_hash: format!("0x{}", "11".repeat(32)), quote: "0x0102".into(), source: None }];
    let g = eravon_goods::terms::generate(&eravon_goods::terms::Parts {
        chain_id: 1,
        name: "海报",
        description: "一张 A2 海报",
        delivery_note: "PNG 一份",
        goods_private: false,
        delivery_private: false,
        seller_key: &h.address,
        seller_payout: &h.address,
        seller_fund: &h.address,
        token: "0x00000000000000000000000000000000000000a4",
        amount: "1000",
        t1_secs: 86_400,
        t2_secs: 3_600,
        open_window: 7_200,
        buyer_may_open: false,
        ladder: &ladder,
        judges: &judges,
        guilds: &[],
        nonce: 1,
        expiry: 2_000_000_000,
        series: None,
    });
    let doc = String::from_utf8(g.bytes).expect("utf-8");
    let p = h.root.join("block.json");
    std::fs::write(&p, doc.lines().nth(1).expect("the block line")).expect("a block file");
    p.display().to_string()
}

fn run(h: &Home, verb: &str, extra: &[&str]) -> Ran {
    let mut a = vec![verb, "--data", h.data_s(), "--now", NOW, "--writer", "t", "--passcode", PIN, "--address", &h.address];
    a.extend_from_slice(extra);
    h.run(&a, |_| {})
}

fn paste(h: &Home, id: &str, buyer: &str) -> String {
    let terms = h.root.join("terms.md").display().to_string();
    let listing = h.root.join("listing.json").display().to_string();
    if !std::path::Path::new(&listing).exists() {
        let b = block(h);
        let t = run(h, "seller-terms-build", &["--block", &b, "--out", &terms]);
        assert_eq!(t.code, 0, "the terms are built: {}", t.text);
        let l = run(h, "seller-product-link", &["--terms", &terms, "--judge-sig", "", "--out", &listing]);
        assert_eq!(l.code, 0, "the listing is built: {}", l.text);
    }
    let read = eravon_link::listing::listing(&std::fs::read(&listing).expect("the listing")).expect("the listing reads");
    let r = k1::canon::canonical(&obj(&[
        ("v", text("eravon.receipt/1")),
        ("termsHash", text(&read.terms_hash)),
        ("candidate", Value::Int(0)),
        ("buyerKey", text(buyer)),
        ("buyerPayout", text(buyer)),
        ("openBy", Value::Int(1_758_412_800 + 3_600)),
        ("prev", text(&format!("0x{}", "0".repeat(40)))),
        ("sig", text("")),
    ]))
    .expect("canonical receipt");
    let rp = h.root.join(format!("receipt-{id}.json"));
    std::fs::write(&rp, r).expect("a receipt file");
    let p = run(h, "seller-receipt-paste", &["--receipt", rp.to_str().expect("utf-8"), "--id", id, "--listing", &listing, "--terms", &terms]);
    assert_eq!(p.code, 0, "the receipt is pasted: {}", p.text);
    p.get("instance")
}

fn in_process(h: &Home) {
    // SAFETY: this file has one test, so no other thread reads the environment while it is set.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    app::places::set(app::places::Places { key_account: app::places::ACCOUNT.to_string(), machine_dir: Some(h.data.clone()), user_home: None });
    app::keybox::unlock(PIN).expect("the vault opens in this process");
}

fn kept(h: &Home, id: &str, change: impl FnOnce(&mut eravon_watch::order::Order)) {
    let mut o = eravon_watch::order::load(h.data_s(), &h.address, id).expect("the pasted order");
    change(&mut o);
    eravon_watch::order::save(h.data_s(), "t", 1_758_412_801, &h.address, &o, &[]).expect("the order is kept");
    eravon_store::writer::let_go(h.data_s());
}


fn laid(h: &Home, id: &str, buyer: &str) -> String {
    let instance = paste(h, id, buyer);
    kept(h, id, |o| {
        o.state = eravon_watch::order::State::Ready;
        o.set_pending(eravon_watch::send::PENDING_DEPLOY, H0, &eravon_watch::order::Broadcast { nonce: 5, max_fee: "100".into(), priority_fee: "1".into(), gas_limit: 400_000 });
    });
    instance
}

fn on(a: &Node, b: &Node, latest: (u64, u64), pending: (u64, u64), holds: (bool, bool)) {
    a.set(Scene { chain: Some(1), latest: latest.0, pending: Some(pending.0), holds: holds.0, ..Scene::default() });
    b.set(Scene { chain: Some(1), latest: latest.1, pending: Some(pending.1), holds: holds.1, ..Scene::default() });
}

fn with(h: &Home, verb: &str, a: &Node, b: &Node, extra: &[&str]) -> Ran {
    let mut v = vec!["--chain", "1", "--endpoint", a.url.as_str(), "--endpoint", b.url.as_str(), "--send", "true"];
    v.extend_from_slice(extra);
    run(h, verb, &v)
}

fn pending(h: &Home, id: &str) -> Option<(String, u64)> {
    let o = eravon_watch::order::load(h.data_s(), &h.address, id).expect("the order");
    o.pending().map(|(_, tx)| (tx, o.pending_at().map_or(0, |b| b.nonce)))
}

fn deploy(h: &Home, id: &str, a: &Node, b: &Node) -> Ran {
    with(h, "seller-deploy", a, b, &["--id", id, "--wait", "0", "--max-fee", "100", "--priority-fee", "1"])
}

fn buyer(n: u8) -> String {
    format!("0x{}{n:02x}", "0".repeat(38))
}

#[test]
fn an_order_send_in_flight_is_judged_held_lost_or_void_and_a_send_over_a_nonce_gap_is_refused() {
    let h = seller_home("pending-nonce");
    paste(&h, "seed", &buyer(0xc0));
    in_process(&h);

    laid(&h, "held", &buyer(0xc1));
    let (a, b) = (node(), node());
    on(&a, &b, (5, 5), (6, 5), (true, false));
    let r = deploy(&h, "held", &a, &b);
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    assert_eq!((a.broadcasts(), b.broadcasts()), (0, 0), "victim: a seller whose deploy sits in one node's pool and who gets a second deploy at the next nonce, leaving a gap: {}", r.text);
    assert_eq!(pending(&h, "held"), Some((H0.to_string(), 5)), "held: the send in flight and its nonce stay: {}", r.text);

    laid(&h, "lost", &buyer(0xc2));
    let (a, b) = (node(), node());
    on(&a, &b, (5, 5), (5, 5), (false, false));
    let r = deploy(&h, "lost", &a, &b);
    assert!(a.broadcasts() + b.broadcasts() > 0, "lost: the send goes out again: {} {}", r.text, r.err);
    let now = pending(&h, "lost").expect("a send in flight");
    assert_ne!(now.0, H0, "lost: the order now waits on the new hash: {}", r.text);
    assert_eq!(now.1, 5, "victim: a seller whose lost send is replaced at a fresh nonce and leaves a gap: {}", r.text);

    laid(&h, "void", &buyer(0xc3));
    let (a, b) = (node(), node());
    for n in [&a, &b] {
        n.set(Scene { chain: Some(1), latest: 6, pending: Some(6), call: Some("0".repeat(64)), ..Scene::default() });
    }
    let r = deploy(&h, "void", &a, &b);
    let now = pending(&h, "void");
    assert!(now.as_ref().is_none_or(|(tx, n)| tx != H0 && *n != 5), "void: the send is no longer waited on and nothing goes out at its nonce: {now:?} {}", r.text);

    let gap = laid(&h, "gap", &buyer(0xc4));
    let (a, b) = (node(), node());
    on(&a, &b, (3, 3), (3, 3), (false, false));
    let r = with(&h, "seller-pending-bump", &a, &b, &["--instance", &gap, "--wait", "0"]);
    assert_eq!((r.code, r.get("downToken")), (1, "E_NONCE_GAP".to_string()), "victim: a seller told a bump went out while it can never be included: {} {}", r.text, r.err);
    assert!(r.get("detail").contains('3') && r.get("detail").contains('5'), "gap: both nonces are named: {}", r.text);
    assert_eq!((a.broadcasts(), b.broadcasts()), (0, 0), "gap: nothing is sent");
    assert_eq!(pending(&h, "gap"), Some((H0.to_string(), 5)));
    laid(&h, "gap2", &buyer(0xc5));
    let (a, b) = (node(), node());
    on(&a, &b, (3, 3), (3, 3), (false, false));
    let r = deploy(&h, "gap2", &a, &b);
    assert_eq!(r.get("downToken"), "E_NONCE_GAP", "a lost send over a gap is not sent again either: {} {}", r.text, r.err);
    assert_eq!((a.broadcasts(), b.broadcasts()), (0, 0));

    let wait = laid(&h, "wait", &buyer(0xc6));
    let (a, b) = (node(), node());
    on(&a, &b, (5, 5), (6, 6), (true, true));
    let start = std::time::Instant::now();
    let r = with(&h, "seller-pending-bump", &a, &b, &["--instance", &wait, "--wait", "3"]);
    let took = start.elapsed();
    assert!(a.broadcasts() + b.broadcasts() > 0, "the bump goes out: {} {}", r.text, r.err);
    assert!(took >= std::time::Duration::from_secs(3) && took < std::time::Duration::from_secs(40), "victim: one who asked to wait 3 seconds and waited {took:?}: {}", r.text);

    let landed = laid(&h, "landed", &buyer(0xc8));
    let (a, b) = (node(), node());
    for n in [&a, &b] {
        n.set(Scene { chain: Some(1), latest: 6, pending: Some(6), receipt: Some(format!("{{\"blockNumber\":\"0x9\",\"gasUsed\":\"0x5208\",\"status\":\"0x1\",\"transactionHash\":\"{H0}\",\"logs\":[]}}")), ..Scene::default() });
    }
    let r = with(&h, "seller-pending-bump", &a, &b, &["--instance", &landed, "--wait", "0"]);
    assert_eq!((a.broadcasts(), b.broadcasts()), (0, 0), "victim: a seller whose landed deploy is bumped again at a used nonce: {} {}", r.text, r.err);
    assert_eq!(pending(&h, "landed"), None, "the landed send is taken as landed: {}", r.text);
    assert!(r.text.contains(H0), "the answer names the send that landed: {}", r.text);

    let refused = laid(&h, "refused", &buyer(0xc9));
    let (a, b) = (node(), node());
    for n in [&a, &b] {
        n.set(Scene { chain: Some(1), latest: 5, pending: Some(5), refuse: true, refused_with: Some("nonce too low: next nonce 6, tx nonce 5".into()), ..Scene::default() });
    }
    let r = with(&h, "seller-pending-bump", &a, &b, &["--instance", &refused, "--wait", "0"]);
    assert_eq!((r.code, r.get("downToken")), (1, "E_SEND_REFUSED".to_string()), "victim: a seller told a send every node refused might be out: {} {}", r.text, r.err);
    assert_eq!(pending(&h, "refused"), Some((H0.to_string(), 5)), "victim: a seller whose order now waits on a hash no node took: {}", r.text);

    let passed = laid(&h, "passed", &buyer(0xca));
    let (a, b) = (node(), node());
    on(&a, &b, (6, 6), (6, 6), (false, false));
    let r = with(&h, "seller-pending-bump", &a, &b, &["--instance", &passed, "--wait", "0"]);
    assert_eq!((r.code, r.get("downToken")), (1, "E_WATCH_NO_PENDING".to_string()), "{} {}", r.text, r.err);
    assert!(r.get("detail").contains("已作废") && r.get("detail").contains(H0), "the void send is named: {}", r.text);
    assert_eq!((a.broadcasts(), b.broadcasts()), (0, 0));
    assert_eq!(pending(&h, "passed"), None);

    let (a, b, c) = (node(), node(), node());
    a.set(Scene { chain: Some(1), latest: 5, pending: Some(6), holds: true, ..Scene::default() });
    for n in [&b, &c] {
        n.set(Scene { chain: Some(1), latest: 5, pending: Some(5), ..Scene::default() });
    }
    let r = run(&h, "seller-wallet-send", &["--chain", "1", "--endpoint", a.url.as_str(), "--endpoint", b.url.as_str(), "--endpoint", c.url.as_str(), "--to", "0x00000000000000000000000000000000000000b0", "--to-again", "0x00000000000000000000000000000000000000b0", "--amount", "1000", "--send", "true", "--wait", "0"]);
    let nonce = r.text.split("\"nonce\":").nth(1).and_then(|x| x.split([',', '}']).next()).and_then(|x| x.trim().parse::<u64>().ok());
    assert_eq!(nonce, Some(6), "victim: a seller whose own order send at 5 sits in one node's pool and whose next send takes 5 and pushes it out: {} {}", r.text, r.err);
    an_order_another_program_is_working_on(&h);
}

fn an_order_another_program_is_working_on(h: &Home) {
    laid(h, "busy", &buyer(0xd1));
    let (a, b) = (node(), node());
    on(&a, &b, (5, 5), (5, 5), (false, false));
    let home = eravon_vault::store::home_at(h.data_s(), &h.address).expect("read").expect("a home");
    let held = eravon_store::atomic::open_lock(&eravon_watch::send::turn_path(&home, "busy").to_string_lossy()).expect("the lock");
    assert!(eravon_os::lock_now(held.file()));
    let r = deploy(h, "busy", &a, &b);
    assert_eq!((r.code, r.get("downToken")), (1, "E_WATCH_ORDER_BUSY".to_string()), "victim: a seller whose script read `ok: true` for a case that was never opened: {} {}", r.text, r.err);
    assert_eq!((a.broadcasts(), b.broadcasts()), (0, 0));
    assert_eq!(pending(h, "busy"), Some((H0.to_string(), 5)), "nothing of the order is changed");
    let looked = with(h, "seller-watch", &a, &b, &["--id", "busy", "--send", "false"]);
    assert_ne!(looked.get("downToken"), "E_WATCH_ORDER_BUSY", "a look that sends nothing is no failure: {}", looked.text);
    drop(held);
    let r = deploy(h, "busy", &a, &b);
    assert!(a.broadcasts() + b.broadcasts() > 0, "victim: a seller whose program was cut off and who then waits ten minutes: {} {}", r.text, r.err);

    let items = |chain: u64| eravon_cli::deskops::relist::Item { id: "p".into(), chain, group: "p".into(), name: "p".into(), version: 1, reasons: vec!["payout".into()], state: eravon_cli::deskops::relist::State::Ready, fees_old: Vec::new(), fees_new: Vec::new(), auto: true, stage: None, done_at: None, fault: None };
    let (here, there) = (items(1), items(10));
    let clear: Vec<u64> = eravon_cli::deskops::relist::clear_of_orders(h.data_s(), &h.address, vec![&here, &there]).iter().map(|i| i.chain).collect();
    assert_eq!(clear, vec![10], "victim: a seller whose case being opened is pushed out by a product posted at its nonce");

    laid(h, "claimed", &buyer(0xd2));
    let (a, b) = (node(), node());
    for n in [&a, &b] {
        n.set(Scene { chain: Some(1), latest: 6, pending: Some(6), receipt: Some(format!("{{\"blockNumber\":\"0x9\",\"gasUsed\":\"0x5208\",\"status\":\"0x1\",\"transactionHash\":\"{H0}\",\"logs\":[]}}")), call: Some("0".repeat(64)), ..Scene::default() });
    }
    let r = deploy(h, "claimed", &a, &b);
    assert!(r.text.contains("\"landed\":{") && r.text.contains(H0), "victim: a seller whose program was cut off after sending and who is never told what became of it: {} {}", r.text, r.err);
}
