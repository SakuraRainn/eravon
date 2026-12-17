use eravon_casepost::relay::Relay;
use std::time::{Duration, Instant};

#[test]
fn a_relay_that_never_answers_lets_go_within_a_slice_once_halted() {
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("a local port");
    let url = format!("ws://{}", silent.local_addr().expect("its address"));
    let held = std::thread::spawn(move || {
        let kept = silent.accept().map(|(s, _)| s);
        std::thread::sleep(Duration::from_secs(15));
        drop(kept);
    });
    let halter = std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(400));
        eravon_casepost::halt::set(true);
    });
    let began = Instant::now();
    let r = Relay::open(&url);
    let took = began.elapsed();
    halter.join().expect("the halter ends");
    eravon_casepost::halt::set(false);
    assert!(r.is_err(), "a silent relay never completes its handshake");
    assert!(took < Duration::from_secs(2), "victim: a person who locks and waits on a window frozen for the whole open timeout, the key still in memory: {took:?}");
    drop(held);
}
