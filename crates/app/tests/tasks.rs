#[test]
fn every_task_kind_has_a_progress_slot() {
    for k in app::task::Kind::ALL {
        app::task::stage_at(k, 1);
        assert_eq!(app::task::stage(k).map(|s| s.at), Some(1), "{} has no progress slot", k.as_str());
    }
}

#[derive(Clone, Default)]
struct Slow(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl eravon_chain::rpc::Endpoint for Slow {
    fn call(&mut self, _: &str, _: &eravon::json::Value) -> Result<eravon_chain::wire::W, eravon_chain::rpc::Trouble> {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        std::thread::sleep(std::time::Duration::from_millis(5));
        Ok(eravon_chain::wire::parse(b"\"0x1\"").expect("json"))
    }
    fn name(&self) -> String {
        "slow".into()
    }
    fn place(&self) -> String {
        "slow".into()
    }
}

const ASKS: usize = 200;

fn asking(t: &mut app::task::Tasks, kind: app::task::Kind) -> std::sync::mpsc::Receiver<usize> {
    let ep = Slow::default();
    let (asked, (done, ends)) = (ep.0.clone(), std::sync::mpsc::channel());
    let _ = t.spawn(kind, move || {
        let held = eravon_chain::action::current().map(|a| a.worker());
        let mut ep = ep;
        let helper = std::thread::spawn(move || eravon_chain::action::within(held, || (0..ASKS).take_while(|_| eravon_chain::patience::ask(&mut ep, "eth_blockNumber", &eravon::json::Value::Null).is_ok()).count()));
        let _ = done.send(helper.join().expect("asked"));
        Ok(app::task::Done::Path(None))
    });
    while asked.load(std::sync::atomic::Ordering::SeqCst) < 3 {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    ends
}

#[test]
fn a_reading_nobody_waits_for_any_more_stops_asking_and_one_that_may_send_asks_to_its_end() {
    use app::task::Kind;
    let wait = std::time::Duration::from_secs(60);
    for kind in [Kind::Sync, Kind::Home, Kind::BHome, Kind::WalletRead] {
        let mut t = app::task::Tasks::new();
        let ends = asking(&mut t, kind);
        t.new_epoch();
        assert!(ends.recv_timeout(wait).expect("it ended") < ASKS, "{}: victim: one who changed nodes, home or locked, with the old round still asking the nodes for nothing", kind.as_str());
    }
    for kind in [Kind::Orders, Kind::OrdersRead, Kind::BoRead, Kind::Goods, Kind::WalletSend, Kind::PayLinkPay, Kind::Door] {
        let mut t = app::task::Tasks::new();
        let ends = asking(&mut t, kind);
        t.new_epoch();
        assert_eq!(ends.recv_timeout(wait).expect("it ended"), ASKS, "{}: victim: one whose payment went out and whose receipt nobody waited for", kind.as_str());
    }
    let mut t = app::task::Tasks::new();
    let ends = asking(&mut t, Kind::Sync);
    assert_eq!(ends.recv_timeout(wait).expect("it ended"), ASKS, "a round still wanted asks to its end");
}

#[test]
fn a_window_that_is_woken_by_what_lands_is_not_drawn_on_a_clock_while_it_waits() {
    use app::task::{Done, Kind, Tasks};
    use std::sync::atomic::{AtomicUsize, Ordering};
    let woken = std::sync::Arc::new(AtomicUsize::new(0));
    let rung = woken.clone();
    let mut t = Tasks::new();
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let _ = t.spawn(Kind::Home, move || {
        let _ = wait.recv();
        Ok(Done::Path(None))
    });
    assert!(t.polled(), "with nobody to wake, the host looks again on its own clock, as the phone does");
    t.wake_with(Some(std::sync::Arc::new(move || {
        rung.fetch_add(1, Ordering::SeqCst);
    })));
    assert!(!t.polled(), "victim: one whose window stood open and drew ten frames a second for as long as anything was read");
    let (go2, wait2) = std::sync::mpsc::channel::<()>();
    let _ = t.spawn(Kind::Sync, move || {
        let _ = wait2.recv();
        Ok(Done::Path(None))
    });
    assert_eq!(woken.load(Ordering::SeqCst), 0, "nothing moved, nothing drawn");
    go.send(()).expect("the first ends");
    go2.send(()).expect("the second ends");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while woken.load(Ordering::SeqCst) == 0 && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(woken.load(Ordering::SeqCst), 1, "a landing wakes the window at once");
    while !t.flying().is_empty() && std::time::Instant::now() < until {
        let _ = t.drain();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert!(t.flying().is_empty());
}
