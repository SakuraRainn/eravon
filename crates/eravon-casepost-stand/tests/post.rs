#[path = "../src/stand/mod.rs"]
#[allow(dead_code)]
mod stand;

use eravon_casepost::book::{self, Find, Me, Unwrapped};
use eravon_casepost::letter::{Case, Draft, Line, Type};
use eravon_casepost::member::{self, Reading, SeatRead};
use eravon_casepost::relay::Put;
use eravon_casepost::{blossom, refuse};

const NOW: u64 = 1_765_000_000;
const BUYER: [u8; 32] = [0x41; 32];
const SELLER: [u8; 32] = [0x42; 32];
const JUDGE: [u8; 32] = [0x43; 32];

fn up(k: stand::Knobs) -> stand::Running {
    stand::start(&k).expect("the local stand listens")
}

fn publish(me: &[u8; 32], open: bool, relay: &str, files: &str) {
    let m = Me::of(&stand::keys::Raw(*me), "").unwrap();
    let mut s = book::Session::new(&[relay.to_string()], NOW);
    for e in book::statements(&stand::keys::Raw(*me), "", &m, open, &[relay.to_string()], &[files.to_string()], NOW).unwrap() {
        for (_, r) in s.publish_all(&e, Some(&m.comm)) {
            assert_eq!(r.unwrap(), Put::Taken);
        }
    }
    s.close();
}

fn reading() -> Reading {
    let a = |k: &[u8; 32]| stand::keys::address(k);
    Reading {
        case: Case::new(31337, "0x00000000000000000000000000000000000000aa", "0x7").unwrap(),
        roles: "buyer,seller".into(),
        parties: vec![a(&BUYER), a(&SELLER), "0x00000000000000000000000000000000000000f1".into()],
        seats: vec![SeatRead { judge: a(&JUDGE), state: member::SEATED }],
        current: vec![],
    }
}

#[test]
fn a_message_reaches_each_member_once_and_only_on_its_line() {
    let st = up(stand::Knobs::default());
    for k in [BUYER, SELLER, JUDGE] {
        publish(&k, true, &st.relay, &st.files);
    }
    let (b, s, j) = (Me::of(&stand::keys::Raw(BUYER), "").unwrap(), Me::of(&stand::keys::Raw(SELLER), "").unwrap(), Me::of(&stand::keys::Raw(JUDGE), "").unwrap());
    let r = reading();
    let m = r.members().unwrap();
    let mut dir = book::Session::new(&[st.relay.clone()], NOW);
    let seller = dir.find(&s.address);
    assert!(matches!(seller, Find::Open { .. }), "{seller:?}");
    dir.close();
    let line = Line::Party(b.address.clone());
    let on = m.sendable(&line, &b.address).unwrap();
    assert_eq!(on.len(), 2, "the buyer's judge line holds the buyer and the judge");
    let mut d = Draft::new(&r.case, &line, Type::Note);
    d.content = "只给判官看".into();
    d.to = vec![b.key, j.key];
    let letter = d.sign(&b.comm, NOW).unwrap();
    for to in [j.key, b.key] {
        assert!(book::deliver(&letter, &[], &to, &[st.relay.clone()], &b.comm, NOW).unwrap().delivered());
    }
    let pulled = book::pull(&[j.comm], &[st.relay.clone()], &|_| NOW, NOW);
    assert_eq!(pulled.reached, 1);
    let mine: Vec<_> = pulled.wraps.iter().filter_map(|w| match book::unwrap(w, &[j.comm]) {
        Unwrapped::Letter { letter, .. } => Some(letter),
        Unwrapped::Drop(_) => None,
    }).collect();
    assert_eq!(mine.len(), 1);
    let mut dir = book::Session::new(&[st.relay.clone()], NOW);
    let (senders, _) = dir.senders(&[mine[0].event.pubkey]);
    dir.close();
    assert_eq!(senders.get(&mine[0].event.pubkey).cloned(), Some(vec![b.address.clone()]));
    assert_eq!(member::judge(&mine[0], &b.address, &j.address, &m), Ok(()));
    let theirs = book::pull(&[s.comm], &[st.relay.clone()], &|_| NOW, NOW);
    assert!(theirs.wraps.iter().all(|w| matches!(book::unwrap(w, &[s.comm]), Unwrapped::Drop(_))), "victim: a seller who reads words meant for the judge alone");
}

#[test]
fn the_four_answers_for_an_address() {
    let st = up(stand::Knobs::default());
    publish(&BUYER, true, &st.relay, &st.files);
    publish(&SELLER, false, &st.relay, &st.files);
    let mut dir = book::Session::new(&[st.relay.clone()], NOW);
    assert!(matches!(dir.find(&stand::keys::address(&BUYER)), Find::Open { .. }));
    assert!(matches!(dir.find(&stand::keys::address(&SELLER)), Find::Off { .. }), "victim: one who closed and is written to anyway");
    assert_eq!(dir.find(&stand::keys::address(&JUDGE)), Find::NotSetUp);
    dir.close();
    let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("ws://127.0.0.1:{}", dead.local_addr().unwrap().port());
    drop(dead);
    let mut none = book::Session::new(&[url], NOW);
    assert_eq!(none.find(&stand::keys::address(&BUYER)), Find::Unreachable, "victim: a sender told the other side never set up when it was the sender's own line that was down");
    none.close();
}

#[test]
fn a_file_goes_up_and_comes_back_only_with_both_hashes_right() {
    let st = up(stand::Knobs::default());
    let me = Me::of(&stand::keys::Raw(BUYER), "").unwrap();
    let (blob, key) = book::put_file("合同.pdf", b"contract bytes", &[st.files.clone()], &me.comm, NOW).unwrap();
    assert_eq!(book::get_file(&blob, &key, &[], &me.comm, NOW).unwrap(), b"contract bytes");
    let swapped = up(stand::Knobs { swap_bytes: true, ..Default::default() });
    let (b2, k2) = book::put_file("a.txt", b"other", &[swapped.files.clone()], &me.comm, NOW).unwrap();
    assert_eq!(book::get_file(&b2, &k2, &[], &me.comm, NOW).unwrap_err().name, refuse::FILE_HASH, "victim: a receiver handed other bytes");
    let gone = up(stand::Knobs { gone: true, ..Default::default() });
    let (b3, k3) = book::put_file("a.txt", b"x", &[gone.files.clone()], &me.comm, NOW).unwrap();
    assert_eq!(book::get_file(&b3, &k3, &[], &me.comm, NOW).unwrap_err().name, refuse::FILE_GONE);
}

#[test]
fn each_refusing_file_server_has_its_name_and_the_probe_reads_media_only() {
    let me = Me::of(&stand::keys::Raw(BUYER), "").unwrap();
    let media = up(stand::Knobs { media_only: true, ..Default::default() });
    assert_eq!(book::put_file("a.bin", b"x", &[media.files.clone()], &me.comm, NOW).unwrap_err().name, refuse::FILES_MEDIA);
    assert_eq!(blossom::probe(&media.files, &me.comm, NOW), blossom::Takes::MediaOnly);
    let small = up(stand::Knobs { files_max: Some(4), ..Default::default() });
    assert_eq!(book::put_file("a.bin", b"too many bytes", &[small.files.clone()], &me.comm, NOW).unwrap_err().name, refuse::FILES_TOO_LARGE, "victim: one told to shrink a file that only this file server will not take");
    let named = up(stand::Knobs { files_keys: vec!["00".repeat(32)], ..Default::default() });
    assert_eq!(book::put_file("a.bin", b"x", &[named.files.clone()], &me.comm, NOW).unwrap_err().name, refuse::FILES_REFUSED);
    let plain = up(stand::Knobs::default());
    assert_eq!(blossom::probe(&plain.files, &me.comm, NOW), blossom::Takes::Yes);
    assert_eq!(book::put_file("a.bin", &vec![0u8; eravon_casepost::FILE_MAX as usize + 1], &[plain.files.clone()], &me.comm, NOW).unwrap_err().name, refuse::TOO_LARGE);
}

#[test]
fn a_relay_that_asks_for_auth_is_answered_with_each_key() {
    let st = up(stand::Knobs { auth_wraps: true, ..Default::default() });
    let (b, j) = (Me::of(&stand::keys::Raw(BUYER), "").unwrap(), Me::of(&stand::keys::Raw(JUDGE), "").unwrap());
    let r = reading();
    let mut d = Draft::new(&r.case, &Line::Group, Type::Note);
    d.content = "hi".into();
    d.to = vec![b.key, j.key];
    let letter = d.sign(&b.comm, NOW).unwrap();
    assert!(book::deliver(&letter, &[], &j.key, &[st.relay.clone()], &b.comm, NOW).unwrap().delivered());
    let got = book::pull(&[j.comm, b.comm], &[st.relay.clone()], &|_| NOW, NOW);
    assert!(got.down.is_empty(), "{:?}", got.down.iter().map(|(_, r)| r.said()).collect::<Vec<_>>());
    assert_eq!(got.wraps.len(), 1, "victim: a receiver whose relay asks for auth and who silently gets nothing");
}

#[test]
fn a_relay_without_a_user_agent_line_would_refuse_and_ours_carries_one() {
    let st = up(stand::Knobs { need_agent: true, ..Default::default() });
    publish(&BUYER, true, &st.relay, &st.files);
}

#[test]
fn the_judge_actor_reads_its_line_fetches_with_both_checks_and_answers_with_a_receipt() {
    let st = up(stand::Knobs::default());
    for k in [BUYER, JUDGE] {
        publish(&k, true, &st.relay, &st.files);
    }
    let b = Me::of(&stand::keys::Raw(BUYER), "").unwrap();
    let r = reading();
    let text = format!(
        r#"{{"case":[{},"{}","{}"],"roles":"buyer,seller","parties":["{}","{}"],"seats":[{{"judge":"{}","state":0}}]}}"#,
        r.case.chain,
        r.case.venue,
        r.case.case_id,
        r.parties[0],
        r.parties[1],
        r.seats[0].judge
    );
    let jr = stand::judge::reading_of(&text).expect("the reading file reads");
    assert_eq!(jr, Reading { current: vec![], parties: r.parties[..2].to_vec(), ..r.clone() });
    let (blob, key) = book::put_file("账单.pdf", b"bill", &[st.files.clone()], &b.comm, NOW).unwrap();
    let line = Line::Party(b.address.clone());
    let j = Me::of(&stand::keys::Raw(JUDGE), "").unwrap();
    let mut d = Draft::new(&r.case, &line, Type::File);
    d.blobs = vec![blob];
    d.to = vec![b.key, j.key];
    let letter = d.sign(&b.comm, NOW).unwrap();
    assert!(book::deliver(&letter, &[key], &j.key, &[st.relay.clone()], &b.comm, NOW).unwrap().delivered());
    let desk = stand::judge::Desk { identity: JUDGE, directory: vec![st.relay.clone()], inbox: vec![st.relay.clone()], files: vec![st.files.clone()], now: NOW };
    let kept = desk.pull(&jr).unwrap();
    assert_eq!(kept.len(), 1, "the judge sees the buyer's file on the buyer's judge line");
    assert_eq!(stand::judge::kept_value(&kept[0]).member("line").and_then(eravon_casepost::json::Value::str), Some(b.address.as_str()));
    let out = std::env::temp_dir().join(format!("casepost-judge-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    let rows = desk.fetch(&kept[0], &out).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(std::fs::read(out.join("账单.pdf")).unwrap(), b"bill");
    let _ = std::fs::remove_dir_all(&out);
    desk.send(&jr, &line, Type::Receipt, "", Some(&kept[0]), None, None).unwrap();
    let back = book::pull(&[b.comm], &[st.relay.clone()], &|_| NOW, NOW);
    let receipts: Vec<_> = back.wraps.iter().filter_map(|w| match book::unwrap(w, &[b.comm]) {
        Unwrapped::Letter { letter, .. } if letter.kind == Type::Receipt => Some(letter),
        _ => None,
    }).collect();
    assert_eq!(receipts.len(), 1, "victim: a buyer who never learns the judge holds the file");
    assert_eq!(receipts[0].replies, Some(letter.id));
    assert_eq!(receipts[0].got, vec![d.blobs[0].ox]);
    assert!(desk.setup(true).is_ok());
}

#[test]
fn a_relay_that_did_not_answer_keeps_its_mark_and_a_letter_backdated_to_the_edge_still_arrives_later() {
    let st = up(stand::Knobs::default());
    let (b, j) = (Me::of(&stand::keys::Raw(BUYER), "").unwrap(), Me::of(&stand::keys::Raw(JUDGE), "").unwrap());
    let dead = "ws://127.0.0.1:9".to_string();
    let r = reading();
    let mut d = Draft::new(&r.case, &Line::Group, Type::Note);
    d.content = "offline".into();
    d.to = vec![j.key];
    let letter = d.sign(&b.comm, NOW).unwrap();
    assert!(book::deliver(&letter, &[], &j.key, &[st.relay.clone()], &b.comm, NOW).unwrap().delivered());
    let first = book::pull(&[j.comm], &[st.relay.clone(), dead.clone()], &|_| NOW, NOW);
    assert_eq!(first.answered, vec![st.relay.clone()], "victim: a judge whose mark moves for a relay that never answered, losing what reached it meanwhile");
    let later = NOW + 3 * 3600;
    let again = book::pull(&[j.comm], &[st.relay.clone()], &|_| NOW - 3 * 3600, later);
    assert!(again.wraps.iter().any(|w| matches!(book::unwrap(w, &[j.comm]), Unwrapped::Letter { .. })), "a wrap dated up to two days back is inside the window of the last answered mark");
}

#[test]
fn a_strangers_letter_fails_the_line_check_and_a_wrong_file_key_drops_the_whole_wrap() {
    let st = up(stand::Knobs::default());
    const STRANGER: [u8; 32] = [0x44; 32];
    for k in [BUYER, JUDGE, STRANGER] {
        publish(&k, true, &st.relay, &st.files);
    }
    let b = Me::of(&stand::keys::Raw(BUYER), "").unwrap();
    let r = reading();
    let m = r.members().unwrap();
    let desk = |k: [u8; 32]| stand::judge::Desk { identity: k, directory: vec![st.relay.clone()], inbox: vec![st.relay.clone()], files: vec![st.files.clone()], now: NOW };
    desk(STRANGER).send_as(&r, &Line::Group, Type::Note, "outsider", None, None, None, stand::judge::Odd::Stranger).unwrap();
    let path = std::env::temp_dir().join(format!("casepost-wrong-{}.txt", std::process::id()));
    std::fs::write(&path, b"proof").unwrap();
    desk(JUDGE).send_as(&r, &Line::Party(b.address.clone()), Type::File, "", None, None, None, stand::judge::Odd::File("proof.txt".into(), b"proof".to_vec(), stand::judge::Wrong::Key)).unwrap();
    desk(JUDGE).send_as(&r, &Line::Party(b.address.clone()), Type::File, "", None, None, None, stand::judge::Odd::File("proof.txt".into(), b"proof".to_vec(), stand::judge::Wrong::Ox)).unwrap();
    desk(JUDGE).send_as(&r, &Line::Party(b.address.clone()), Type::File, "", None, None, None, stand::judge::Odd::File("proof.txt".into(), b"proof".to_vec(), stand::judge::Wrong::None)).unwrap();
    let _ = std::fs::remove_file(&path);
    let got = book::pull(&[b.comm], &[st.relay.clone()], &|_| NOW, NOW);
    let mut verdicts = Vec::new();
    for w in &got.wraps {
        match book::unwrap(w, &[b.comm]) {
            Unwrapped::Letter { letter, opened, .. } => {
                let mut dir = book::Session::new(&[st.relay.clone()], NOW);
                let (who, _) = dir.senders(&[letter.event.pubkey]);
                dir.close();
                let from = who.get(&letter.event.pubkey).and_then(|v| v.first().cloned()).unwrap_or_default();
                let judged = member::judge(&letter, &from, &b.address, &m);
                if letter.kind == Type::File {
                    let blob = letter.blobs[0].clone();
                    let fetched = book::get_file(&blob, &opened.keys[0], &[], &b.comm, NOW);
                    verdicts.push(("file", judged.is_ok(), fetched.err().map(|e| e.name)));
                } else {
                    verdicts.push(("note", judged.is_ok(), None));
                }
            }
            Unwrapped::Drop(why) => verdicts.push((why, false, None)),
        }
    }
    assert!(verdicts.contains(&("note", false, None)), "victim: a buyer who reads an outsider's words as the seller's: {verdicts:?}");
    assert!(verdicts.contains(&("keys", false, None)), "a file letter whose key does not match its hash is dropped whole: {verdicts:?}");
    assert!(verdicts.contains(&("file", true, Some(refuse::FILE_HASH))), "a file whose opened bytes are not the hash in the letter is refused by name: {verdicts:?}");
    assert!(verdicts.contains(&("file", true, None)), "the same file sent right opens: {verdicts:?}");
}
