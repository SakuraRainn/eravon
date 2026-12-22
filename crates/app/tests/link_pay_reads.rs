#![cfg(unix)]
mod common;
use common::{node, Home, Node, Scene, PIN};
const LINK: &str = "eravon://open?e=eyJjaGFpbklkIjoxLCJoYXNoIjoiMHgwNTA1MDUwNTA1MDUwNTA1MDUwNTA1MDUwNTA1MDUwNTA1MDUwNTA1MDUwNTA1MDUwNTA1MDUwNTA1MDUwNTA1IiwidHgiOiIweDcxNzE3MTcxNzE3MTcxNzE3MTcxNzE3MTcxNzE3MTcxNzE3MTcxNzE3MTcxNzE3MTcxNzE3MTcxNzE3MTcxNzEiLCJ2IjoiZXJhdm9uLmxpbmsvMSJ9";
const M: [&str; 9] = ["eth_blockNumber", "eth_getLogs", "eth_call", "eth_getBlockByNumber", "eth_getTransactionReceipt", "eth_getCode", "eth_getBalance", "eth_chainId", "eth_getTransactionByHash"];
fn asked(n: &Node) -> usize {
    M.iter().map(|m| n.asked(m)).sum()
}

fn which(n: &Node) -> Vec<(&'static str, usize)> {
    M.iter().map(|m| (*m, n.asked(m))).filter(|(_, k)| *k > 0).collect()
}

#[test]
fn paying_a_link_from_the_command_line_reads_only_the_chain_of_the_link() {
    let h = Home::new("link-pay-reads");
    let (a, b, c) = (node(), node(), node());
    a.set(Scene { chain: Some(1), logs: Some("[]".into()), call: Some("0".repeat(64)), ..Scene::default() });
    b.set(Scene { chain: Some(10), logs: Some("[]".into()), call: Some("0".repeat(64)), ..Scene::default() });
    c.set(Scene { chain: Some(8453), logs: Some("[]".into()), call: Some("0".repeat(64)), ..Scene::default() });
    // SAFETY: this test binary holds one test; nothing else reads the environment meanwhile.
    unsafe { std::env::set_var(eravon_os::HOME_VAR, &h.home) };
    {
        let mut s = eravon_vault::session::Session::locked(h.data_s());
        s.unlock(PIN).expect("the vault opens in this process");
        for (ch, n) in [(10u64, &b), (8453, &c)] {
            eravon_vault::store::change_home(h.data_s(), &h.address, |home| {
                let cc = eravon_seal::ground::Chain { nodes: vec![n.url.clone()], ..eravon_seal::ground::Chain::new(ch, eravon_seal::ground::Standing::Earlier, [0x11; 20], 0) };
                eravon_vault::chains::put(home, cc, eravon_vault::chains::Measured::default());
            })
            .expect("a chain");
        }
        drop(s);
        eravon_store::writer::let_go(h.data_s());
    }
    let r = h.run(&["buyer-settings-endpoints", "--data", h.data_s(), "--writer", "t", "--now", "1758412900", "--passcode", PIN, "--chain", "1", "--nodes", &a.url], |_| {});
    assert_eq!(r.code, 0, "{} {}", r.text, r.err);
    for send in [false, true] {
        let mut args = vec!["buyer-link-pay", "--data", h.data_s(), "--writer", "t", "--now", "1758412900", "--passcode", PIN, "--link", LINK];
        if send {
            args.extend(["--send", "true"]);
        }
        let r = h.run(&args, |_| {});
        assert_eq!(r.get("downToken"), "E_V_DOWN", "the stub's link is not posted: {}", r.text);
        assert!(asked(&a) > 0, "the link's own chain is read");
        let synced = |n: &Node| n.asked("eth_getLogs") + n.asked("eth_call") + n.asked("eth_getBlockByNumber");
        assert_eq!((synced(&b), synced(&c)), (0, 0), "victim: a buyer paying a link from the command line who waits while every other chain of the home is synced and its home page read (send {send}): {:?} {:?}", which(&b), which(&c));
    }
}
