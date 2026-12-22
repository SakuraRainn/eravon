use eravon_goods::next;
use eravon_link as k3;
use eravon_literals::json::Out;

use super::paypage::{Opened, State, PL_STEP_EXPIRY, PL_STEP_REVOKED};

pub const E_FOLLOW_UNREAD: &str = "E_FOLLOW_UNREAD";
pub const MOVED: [&str; 3] = [eravon_cands::act::E_JUDGE_AMANAH, eravon_cands::act::E_GUILD_AMANAH, eravon_watch::act::E_QUOTE];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Followed {
    pub from_hash: String,
    pub from_version: u64,
    pub to_hash: String,
    pub to_version: u64,
    pub hops: usize,
    pub link: String,
    pub from_listing: Vec<u8>,
}

impl Followed {
    pub fn out(&self) -> Out {
        Out::O(vec![
            ("from", Out::O(vec![("termsHash", Out::S(self.from_hash.clone())), ("version", Out::N(self.from_version))])),
            ("hops", Out::N(self.hops as u64)),
            ("link", Out::S(self.link.clone())),
            ("to", Out::O(vec![("termsHash", Out::S(self.to_hash.clone())), ("version", Out::N(self.to_version))])),
        ])
    }
}

pub fn stale(o: &Opened, now: u64) -> bool {
    let failed = |step: &str| o.steps.iter().any(|(n, s)| *n == step && matches!(s, State::Fail(..)));
    let expired = failed(PL_STEP_EXPIRY) || (o.expiry != 0 && o.expiry <= now);
    let moved = o.cands.iter().any(|c| MOVED.contains(&c.refusal.as_str()));
    failed(PL_STEP_REVOKED) || expired || moved
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub followed: Followed,
    pub link: Vec<u8>,
    pub listing: Vec<u8>,
}

fn sought(book: &eravon_galeed::book::Logs, seller: &str) -> bool {
    eravon_galeed::book::current(book, seller).eq_ignore_ascii_case(seller)
}

fn same(old: &eravon_terms::doc::Terms, new: &eravon_terms::doc::Terms) -> bool {
    next::same_content(old, new)
}

fn higher(new: u64, old: u64, row: u64) -> bool {
    new > old && new == row
}

pub fn after(o: &Opened, w: &crate::shared::Wire, listing: &[u8], at: u64, now: u64) -> Result<Vec<Found>, (String, String)> {
    if !stale(o, now) {
        return Ok(Vec::new());
    }
    follow(w, &o.link, listing, at)
}

pub fn payable(o: &Opened, now: u64) -> bool {
    let failed = |step: &str| o.steps.iter().any(|(n, s)| *n == step && matches!(s, State::Fail(..)));
    !failed(PL_STEP_REVOKED) && !failed(PL_STEP_EXPIRY) && !(o.expiry != 0 && o.expiry <= now) && o.cands.iter().any(|c| c.choosable)
}

pub fn chosen<'a>(old: &'a Opened, tried: &'a [Opened], now: u64) -> Option<usize> {
    if let Some(i) = tried.iter().position(|n| payable(n, now)) {
        return Some(i);
    }
    if payable(old, now) || tried.is_empty() {
        return None;
    }
    Some(0)
}

fn theirs(r: &next::Record, seller: &str, chain: u64, board: &str) -> bool {
    r.chain == chain && r.board.eq_ignore_ascii_case(board) && r.signed_by(seller)
}


pub fn records(posts: &[eravon_scan::board::Post], seller: &str, chain: u64, board: &str) -> Vec<next::Posted> {
    let mut at: Vec<&eravon_scan::board::Post> = posts.iter().collect();
    at.sort_by_key(|p| (p.block, p.log_index));
    let mut seen: Vec<[u8; 32]> = Vec::new();
    let mut out = Vec::new();
    for p in at {
        let Ok(r) = next::read(&p.document) else { continue };
        if !theirs(&r, seller, chain, board) || seen.contains(&p.hash) {
            continue;
        }
        seen.push(p.hash);
        out.push(next::Posted { block: p.block, log_index: p.log_index, chain: r.chain, rows: r.rows });
    }
    out
}

pub fn follow(w: &crate::shared::Wire, link: &[u8], listing: &[u8], at: u64) -> Result<Vec<Found>, (String, String)> {
    let unread = |e: eravon_scan::fault::Fault| (E_FOLLOW_UNREAD.to_string(), format!("{}: {}", e.name(), e.detail()));
    let p = match k3::link::resolve(link, listing).map_err(|v| (v.name.to_string(), String::new()))? {
        k3::link::Resolved::Listing(s) => *s,
        k3::link::Resolved::Settle(_) => return Ok(Vec::new()),
    };
    let seller = p.order.seller_key.to_ascii_lowercase();
    let book = eravon_scan::records::book(&w.t, &w.table, std::slice::from_ref(&seller)).map_err(unread)?;
    if !sought(&book, &seller) {
        return Ok(Vec::new());
    }
    let posts = eravon_scan::board::by_key(&w.t, &w.table, &next::key(&seller), at, eravon_chain::seam::Upto::Latest).map_err(unread)?;
    let posted = records(&posts, &seller, p.chain_id, eravon_literals::constants::BOARD);
    let mut out = Vec::new();
    for hop in next::walks(&p.terms_hash, p.terms.nonce, p.chain_id, &posted) {
        let Ok(to_hash) = eravon_standard::order::b32_of("hash", &hop.row.hash) else { continue };
        let got = eravon_scan::board::by_tx(&w.t, &w.table, &hop.row.tx, &to_hash).map_err(unread)?;
        let Some(doc) = got.iter().find(|x| x.key == eravon_standard::order::b32_of("termsHash", &hop.row.to).unwrap_or([0; 32])).map(|x| x.document.clone()) else { continue };
        let Ok(new) = k3::listing::listing(&doc) else { continue };
        let fits = new.terms_hash.eq_ignore_ascii_case(&hop.row.to)
            && new.chain_id == p.chain_id
            && higher(new.terms.nonce, p.terms.nonce, hop.row.nonce)
            && new.order.seller_key.eq_ignore_ascii_case(&seller)
            && same(&p.terms, &new.terms);
        if !fits {
            continue;
        }
        let Ok(text) = eravon_goods::link::link_of(p.chain_id, &hop.row.tx, &doc) else { continue };
        let Ok((bytes, _)) = k3::transport::decode_link(text.as_bytes()) else { continue };
        out.push(Found {
            followed: Followed { from_hash: p.terms_hash.to_ascii_lowercase(), from_version: p.terms.nonce, to_hash: new.terms_hash.to_ascii_lowercase(), to_version: new.terms.nonce, hops: hop.hops, link: text, from_listing: listing.to_vec() },
            link: bytes,
            listing: doc,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(choosable: bool, revoked: bool) -> Opened {
        let cand = super::super::paypage::Cand { n: 0, kind: "judge", address: String::new(), amanah: String::new(), ruling_window: 0, premium: String::new(), lf: String::new(), deposit: String::new(), priced_at_open: false, priced_why: (String::new(), String::new()), by_call: false, choosable, refusal: String::new(), note: String::new(), joined: false, covenant: None, name: String::new(), unadded: Vec::new() };
        let steps = if revoked { vec![(PL_STEP_REVOKED, State::Fail("E_A1_REVOKED".into(), String::new()))] } else { vec![(PL_STEP_REVOKED, State::Pass)] };
        Opened { steps, title: String::new(), amount: "10".into(), token: String::new(), seller_key: String::new(), t1: 0, t2: 0, rungs: Vec::new(), terms_text: None, expiry: 0, cands: vec![cand], quotes: Vec::new(), chain_id: 1, logic: String::new(), open_window: 0, link: Vec::new(), listing: Vec::new(), source: String::new(), balance: None, decimals: None, gap: None, segments: Vec::new(), deposit_short: Vec::new(), stage_waits: false, series_held: None, followed: None, seeking: false, unfollowed: None }
    }

    #[test]
    fn the_page_moves_to_a_newer_version_only_where_it_pays_or_the_old_one_cannot_be_paid_at_all() {
        let (pays, dead, gone) = (page(true, false), page(false, false), page(true, true));
        assert_eq!(chosen(&pays, &[gone.clone()], 9), None, "victim: a buyer who could pay the link as it was, sent to a version taken down");
        assert_eq!(chosen(&pays, &[gone.clone(), pays.clone()], 9), Some(1), "the first version that pays is the one shown");
        assert_eq!(chosen(&dead, &[gone.clone()], 9), Some(0), "the old version pays for no one: the latest version is shown with its own refusal");
        assert_eq!(chosen(&dead, &[], 9), None);
        assert!(payable(&pays, 9) && !payable(&dead, 9) && !payable(&gone, 9));
        assert!(stale(&gone, 9), "a version taken down looks for its successor");
    }

    fn checked_page(revoked: bool) -> Opened {
        use super::super::paypage::{checked, page, Each, PayHooks, PayWords, PL_STEP_CURRENT};
        let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/dossier-corpus/dossiers/d033_ok_attachment/listing.json");
        let p = k3::listing::listing(&std::fs::read(at).expect("a listing")).expect("it reads");
        assert_eq!(p.candidate_count(), 1, "one candidate");
        let h = PayHooks::plain(PayWords::default());
        let taken = if revoked { Err((crate::buyer::E_REVOKED.to_string(), "taken down".to_string())) } else { Ok(()) };
        let standing = crate::buyer::Standing { book: Ok(()), place: Ok(()), revoked: taken, may_open: vec![(0, true, String::new())] };
        let read: Each = vec![(0, Err((eravon_cands::act::E_JUDGE_AMANAH.to_string(), "covenant changed".to_string())))];
        let priced = vec![(0, None)];
        let (steps, notes) = checked(&p, &[], &h, Some(&standing), None, Some(&read), Some(&priced), Some(&Ok(())), Some(&vec![(0, true, String::new())]));
        let o = page(&p, &[], steps, "0x00000000000000000000000000000000000000b9", Some((&notes, &[None])), &h);
        assert!(o.steps.iter().any(|(n, s)| *n == PL_STEP_CURRENT && matches!(s, State::Fail(..))), "the step the page counts every candidate under fails once the only candidate is refused");
        o
    }

    #[test]
    fn a_version_whose_only_candidate_changed_its_covenant_looks_for_its_successor_as_the_page_checks_it() {
        let gone = checked_page(true);
        assert_eq!(gone.cands[0].refusal, eravon_cands::act::E_JUDGE_AMANAH);
        assert!(stale(&gone, 9), "victim: a buyer with an old link to a version taken down when the judge changed the covenant, left on that version");
        assert!(stale(&checked_page(false), 9), "victim: a buyer whose only candidate moved, left on a version no one can pay");
    }

    #[test]
    fn a_seller_record_that_cannot_be_read_is_said_never_taken_for_no_successor() {
        let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/dossier-corpus/dossiers/d033_ok_attachment/listing.json");
        let listing = std::fs::read(at).expect("a listing");
        let p = k3::listing::listing(&listing).expect("it reads");
        let text = eravon_goods::link::link_of(p.chain_id, &format!("0x{}", "ab".repeat(32)), &listing).expect("a link");
        let (link, _) = k3::transport::decode_link(text.as_bytes()).expect("it decodes");
        let dead = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let url = format!("http://{}", dead.local_addr().expect("addr"));
        drop(dead);
        let w = crate::shared::Wire {
            t: eravon_chain::transport::Auto::web_roots().expect("a transport"),
            table: eravon_chain::endpoints::Table::new(p.chain_id, vec![url]).expect("a table"),
            source: crate::home::Source::Inline,
            chain_id: p.chain_id,
            logic: p.logic.clone(),
            registries: Vec::new(),
        };
        let got = follow(&w, &link, &listing, 0);
        assert!(matches!(&got, Err((n, _)) if n == E_FOLLOW_UNREAD), "victim: a buyer told an old link has no newer version when the seller's records could not be read: {got:?}");
    }

    #[test]
    fn a_successor_is_sought_only_while_the_sellers_key_is_still_current() {
        let (seller, next) = ("0x00000000000000000000000000000000000000a1", "0x00000000000000000000000000000000000000a2");
        assert!(sought(&eravon_galeed::book::Logs::default(), seller));
        let rotated = eravon_galeed::book::Logs {
            declarations: vec![eravon_galeed::book::Declaration { emitter: seller.into(), block_number: 10, log_index: 0, to: next.into() }],
            accessions: vec![eravon_galeed::book::Accession { emitter: next.into(), block_number: 11, log_index: 0, holder: seller.into(), root: seller.into() }],
            ..Default::default()
        };
        assert!(!sought(&rotated, seller), "victim: a buyer led past a key change to a version the new key signed; old links end with the key");
        assert!(sought(&rotated, next), "the key it changed to is current");
    }

    const KEY: [u8; 32] = [0x11; 32];
    const THIEF: [u8; 32] = [0x22; 32];
    const BOARD: &str = "0x00000000000000000000000000000000000000bd";

    fn seller(key: &[u8; 32]) -> String {
        eravon_terms::sig::sign_secp256k1(key, &[1; 32]).expect("a key").1
    }

    fn record(key: &[u8; 32], chain: u64, board: &str, to: char, nonce: u64) -> Vec<u8> {
        let x = |c: char| format!("0x{}", c.to_string().repeat(64));
        next::doc(chain, board, &[next::Row { from: x('1'), to: x(to), nonce, tx: x('3'), hash: x('4') }], |d| Ok(eravon_terms::sig::sign_secp256k1(key, d).expect("signs").0)).expect("a record")
    }

    fn post(poster: &str, document: Vec<u8>, block: u64) -> eravon_scan::board::Post {
        eravon_scan::board::Post { tx: "0x1".into(), block, log_index: 0, key: next::key(&seller(&KEY)), hash: eravon_galeed::hash::sha256(&document), poster: poster.into(), document }
    }

    fn taken(posts: &[eravon_scan::board::Post]) -> Vec<String> {
        records(posts, &seller(&KEY), 10, BOARD).into_iter().flat_map(|p| p.rows).map(|r| r.to[2..3].to_string()).collect()
    }

    #[test]
    fn a_record_counts_by_the_sellers_signature_whoever_the_board_says_posted_it() {
        let (me, relay) = (seller(&KEY), "0x00000000000000000000000000000000000000b2");
        assert_eq!(taken(&[post(&me, record(&THIEF, 10, BOARD, '9', u64::from(u32::MAX)), 9)]), Vec::<String>::new(), "victim: a buyer led by a board that names the seller as the poster of a record the seller never signed");
        let poured: Vec<_> = (0..40).map(|i| post(relay, record(&THIEF, 10, BOARD, '9', 100 + i), 10 + i)).chain([post(relay, record(&KEY, 10, BOARD, '2', 2), 9)]).collect();
        assert_eq!(taken(&poured), ["2"], "victim: a buyer whose old link stops being followed once anyone pours rows into the seller's topic");
        assert_eq!(taken(&[post(relay, record(&KEY, 10, BOARD, '2', 2), 9)]), ["2"], "a record another account carried to the board is still the seller's");
        for (what, doc) in [("another chain", record(&KEY, 1, BOARD, '2', 2)), ("another board", record(&KEY, 10, "0x00000000000000000000000000000000000000be", '2', 2))] {
            assert!(taken(&[post(&me, doc, 9)]).is_empty(), "{what}: victim: a buyer led by a record the seller signed for somewhere else");
        }
        let unsigned = {
            let b = String::from_utf8(record(&KEY, 10, BOARD, '2', 2)).expect("text");
            let sig = b.split("\"sig\":\"").nth(1).and_then(|x| x.split('"').next()).expect("a signature").to_string();
            b.replace(&format!("\"sig\":\"{sig}\","), "").into_bytes()
        };
        assert!(taken(&[post(&me, unsigned, 9), post(&me, b"{}".to_vec(), 9)]).is_empty(), "no signature, no record");
    }

    #[test]
    fn a_record_posted_again_keeps_the_place_it_first_took() {
        let (first, second) = (record(&KEY, 10, BOARD, '2', 2), record(&KEY, 10, BOARD, '3', 3));
        let posts = [post("0xanyone", first.clone(), 20), post(&seller(&KEY), second, 12), post(&seller(&KEY), first, 9)];
        let kept = records(&posts, &seller(&KEY), 10, BOARD);
        assert_eq!(kept.iter().map(|p| p.block).collect::<Vec<_>>(), [9, 12]);
        let x = |c: char| format!("0x{}", c.to_string().repeat(64));
        assert_eq!(next::walk(&x('1'), 1, 10, &kept).map(|h| h.row.to), Some(x('3')), "victim: a buyer led back to an older version by someone posting the seller's older record again");
    }
}
