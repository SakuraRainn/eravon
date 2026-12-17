use eravon_ethbridge::host::{Log, Said};
use eravon_ethbridge::table::OP_WITHDRAW;
use eravon_ethbridge::withdraw::{self as wd, Proves, Reach, Sent};
use eravon_literals::json::In;

fn sample() -> In {
    let b = std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/samples/op-withdraw.json")).expect("the sample is in the tree");
    eravon_literals::json::read(&b).expect("the sample reads")
}

fn hex(s: &str) -> Vec<u8> {
    eravon::hexfmt::decode(s.trim()).expect("hex in the sample")
}

fn word(s: &str) -> [u8; 32] {
    hex(s).try_into().expect("a word")
}

fn num(v: &In, k: &str) -> u64 {
    match v.get(k) {
        Some(In::Int(n)) => u64::try_from(*n).expect("a block number or time"),
        _ => panic!("{k} is not a number in the sample"),
    }
}

fn text<'a>(v: &'a In, k: &str) -> &'a str {
    v.get(k).and_then(In::as_str).unwrap_or_else(|| panic!("{k} is not text in the sample"))
}

fn list(v: &In, k: &str) -> Vec<Vec<u8>> {
    v.get(k).and_then(In::as_arr).unwrap_or_default().iter().filter_map(In::as_str).map(hex).collect()
}

struct Chain(In);

impl Proves for Chain {
    fn l1_call(&self, at: &str, data: &[u8]) -> Result<Vec<u8>, Said> {
        self.l1_answer(at, data)?.ok_or_else(|| ("E_CHAIN_EXECUTION".to_string(), "reverted".to_string()))
    }

    fn l1_answer(&self, at: &str, data: &[u8]) -> Result<Option<Vec<u8>>, Said> {
        let asked = eravon_ethbridge::abi::hex_of(data);
        if data[..4] == wd::GAME_COUNT.selector() {
            return Ok(Some(hex(text(&self.0, "l1_count"))));
        }
        for c in self.0.get("l1").and_then(In::as_arr).unwrap_or_default() {
            if text(c, "to").eq_ignore_ascii_case(at) && text(c, "data").eq_ignore_ascii_case(&asked) {
                return Ok(c.get("out").and_then(In::as_str).map(hex));
            }
        }
        Err(("E_CHAIN_UNREAD".to_string(), format!("the sample holds no answer for {at} {asked}")))
    }

    fn l1_now(&self) -> Result<u64, Said> {
        Ok(num(&self.0, "l1_now"))
    }

    fn l2_head(&self) -> Result<u64, Said> {
        Ok(num(&self.0, "l2_head"))
    }

    fn l2_header(&self, n: u64) -> Result<(Vec<(String, String)>, [u8; 32]), Said> {
        let h = self.0.get("headers").and_then(|x| x.get(&n.to_string())).ok_or_else(|| ("E_CHAIN_UNREAD".to_string(), format!("no header {n} in the sample")))?;
        let fields = match h.get("fields") {
            Some(In::Obj(m)) => m.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect(),
            _ => Vec::new(),
        };
        Ok((fields, word(text(h, "hash"))))
    }

    fn l2_proof(&self, addr: &str, _slot: &[u8; 32], n: u64) -> Result<(Vec<Vec<u8>>, Vec<Vec<u8>>), Said> {
        let p = self.0.get("proof").expect("a proof in the sample");
        assert_eq!((num(p, "block"), addr.to_ascii_lowercase()), (n, "0x4200000000000000000000000000000000000016".to_string()), "the proof is read at the block the game reaches, from the message passer");
        Ok((list(p, "account"), list(p, "storage")))
    }

    fn l1_cost(&self, gas: u64) -> Result<u128, Said> {
        Ok(u128::from(gas))
    }

    fn l1_balance(&self, _who: &str) -> Result<u128, Said> {
        Ok(u128::MAX)
    }

    fn l1_code(&self, _who: &str) -> Result<bool, Said> {
        Ok(false)
    }

    fn l1_limit(&self, _from: &str, _call: &eravon_ethbridge::abi::Call) -> Result<Result<u64, String>, Said> {
        Ok(Ok(0))
    }
}

#[test]
fn a_withdrawal_starts_only_when_a_game_can_prove_it_and_says_the_wait_before_the_claim() {
    let c = eravon_ethbridge::steps::check(&Chain(sample()), &OP_WITHDRAW, "0x00000000000000000000000000000000000000a1", true).expect("mainnet pays and a game covers the newest state");
    let facts = wd::facts(&Chain(sample()), &OP_WITHDRAW).expect("facts");
    assert_eq!(c.claim_after, facts.maturity + facts.finality, "victim: one told a claim opens sooner than the portal allows");
}

fn logs(v: &In) -> Vec<Log> {
    v.get("logs").and_then(In::as_arr).unwrap_or_default().iter().map(|l| Log { address: text(l, "address").to_string(), topics: l.get("topics").and_then(In::as_arr).unwrap_or_default().iter().filter_map(In::as_str).map(word).collect(), data: hex(text(l, "data")), index: 0, block_hash: [0; 32] }).collect()
}

#[test]
fn a_real_mainnet_proof_is_rebuilt_byte_for_byte_from_the_chain() {
    let s = sample();
    let input = hex(text(&s, "prove_input"));
    let w = wd::tuple_of(&input[4..]).expect("the proof's withdrawal reads");
    let start = s.get("withdrawal").expect("the withdrawal");
    assert_eq!(wd::passed_of(&OP_WITHDRAW, &logs(start)), Some(w.clone()), "victim: one whose withdrawal is found again from its OP transaction and must be the very one proven");
    let p = Chain(s.clone());
    let facts = wd::facts(&p, &OP_WITHDRAW).expect("the portal's facts read");
    assert_eq!(facts.game_type, 9, "the portal proves with super-root games");
    let sent = Sent { hash: w.hash(), block: num(start, "block"), time: num(start, "time") };
    let picked = wd::pick(&p, &OP_WITHDRAW, &facts, Some(&sent), true).expect("the game is picked").expect("a game covers it");
    assert_eq!((picked.game.index, picked.game.reach, picked.l2_block), (0, Reach::Time(1_797_260_263), 160_830_743), "the game reaches a time; the block is the last one not after it");
    let call = wd::prove_call(&OP_WITHDRAW, &w, picked.game.index, &picked.out, &picked.proof).expect("the call builds");
    assert_eq!(call.data, input, "victim: one whose proof on mainnet would revert, a fee paid for nothing");
    let ahead = wd::pick(&p, &OP_WITHDRAW, &facts, None, true).expect("the check before sending reads").expect("a game can be proven against");
    assert_eq!(ahead.game.index, 0);
}

#[test]
fn a_game_whose_claim_does_not_match_is_passed_over() {
    let mut s = sample();
    if let In::Obj(m) = &mut s {
        for (k, v) in m.iter_mut() {
            if k == "l1" {
                if let In::Arr(calls) = v {
                    for c in calls.iter_mut() {
                        if let In::Obj(f) = c {
                            if f.iter().any(|(k, v)| k == "data" && v.as_str().is_some_and(|d| d.starts_with("0x5e234947"))) {
                                for (k, v) in f.iter_mut() {
                                    if k == "out" {
                                        *v = In::Str(format!("0x{}", "11".repeat(32)));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let input = hex(text(&s, "prove_input"));
    let w = wd::tuple_of(&input[4..]).unwrap();
    let start = s.get("withdrawal").unwrap();
    let p = Chain(s.clone());
    let facts = wd::facts(&p, &OP_WITHDRAW).unwrap();
    let sent = Sent { hash: w.hash(), block: num(start, "block"), time: num(start, "time") };
    let e = wd::pick(&p, &OP_WITHDRAW, &facts, Some(&sent), true).unwrap_err();
    assert_eq!(e.0, wd::E_FLOW_PROOF_BAD, "victim: one who would prove against a game that claims a root no node proves");
}

#[test]
fn real_claims_are_rebuilt_and_their_hashes_are_the_portals() {
    let s = sample();
    let plain = s.get("finalize").unwrap();
    let input = hex(text(plain, "input"));
    let w = wd::tuple_of(&input[4..]).expect("the claim's withdrawal reads");
    assert_eq!(w.hash(), word(text(plain, "hash")), "the hash is the one the portal logged as finalized");
    assert_eq!(wd::finalize_call(&OP_WITHDRAW, &w).unwrap().data, input);
    let usdt = s.get("finalize_usdt").unwrap();
    let input = hex(text(usdt, "input"));
    let w = wd::tuple_of(&input[4..]).expect("the old USDT claim's withdrawal reads");
    assert_eq!(w.hash(), word(text(usdt, "hash")), "an old USDT withdrawal, sent by the L2 messenger with its message, hashes as the portal does");
    assert_eq!(&w.sender, &[0x42, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x07]);
    let prover = eravon_ethbridge::abi::hex_of(&input[4 + 32 + 12..4 + 64]);
    assert_eq!(wd::finalize_for_call(&OP_WITHDRAW, &w, &prover).unwrap().data, input, "the claim for another prover is the call the portal took");
}
