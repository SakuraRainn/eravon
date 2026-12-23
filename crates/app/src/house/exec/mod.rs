use crate::house::act::{Act, Said};
use crate::shell::Shell;

mod addrbook;
mod bo;
mod cands;
mod complaint;
pub(crate) mod core;
mod export;
pub(crate) mod first;
mod goods;
mod inner;
mod orders;
mod paylink;
mod payways;
mod queue;
pub(crate) mod settings;
pub(crate) mod post;
mod terms;
pub(crate) mod wallet;

pub(crate) use goods::follow;

pub fn run(sh: &mut Shell, a: &Act) -> Said {
    let was = sh.desk.acting.replace(a.step);
    let said = domains(sh, a);
    sh.desk.acting = was;
    said
}

fn domains(sh: &mut Shell, a: &Act) -> Said {
    sh.desk.rows_gen += 1;
    let domains: [fn(&mut Shell, &Act) -> Option<Said>; 17] = [core::run, complaint::run, first::run, settings::run, addrbook::run, orders::run, goods::run, inner::run, cands::run, payways::run, wallet::run, export::run, queue::run, bo::run, paylink::run, terms::run, post::run];
    for d in domains {
        if let Some(said) = d(sh, a) {
            return said;
        }
    }
    Err(format!("{} 在这一层没有执行处", a.step.name()))
}

pub(crate) fn need_seller(sh: &Shell) -> Result<(), String> {
    if sh.desk.seat() == crate::house::shell::Seat::Seller { Ok(()) } else { Err("买家席没有这一页".to_string()) }
}

pub(crate) fn said_of(s: &Option<crate::house::seller::Said>) -> String {
    s.as_ref().map_or(String::new(), |x| format!("{} · {}", x.name, x.detail))
}

#[cfg(test)]
mod gate_on_chain_tests {
    use crate::house::act::Act;
    use crate::house::action::Action as Step;
    use crate::house::seller::goods::{Goods, Shown, ShownPiece};
    use crate::house::shell::{Seat, Table, Write};
    use eravon_goods::goods as g1;

    const SECOND: u64 = 11_155_111;

    fn two_chains(first: Table, second: Table) -> crate::shell::Shell {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.vault = crate::shell::Vault::Read(crate::keybox::State::Open);
        sh.home = Some(crate::home::Home::open(std::env::temp_dir()).expect("the temp dir is a directory"));
        sh.desk.addr = "0x00000000000000000000000000000000000000a1".to_string();
        sh.desk.sh.on_mut(1).sync.table = first;
        sh.desk.sh.on_mut(SECOND).sync.table = second;
        sh
    }

    fn view(chain: u64, id: &str) -> g1::View {
        let row = g1::Row { id: id.into(), name: "x".into(), description: String::new(), price: String::new(), token: String::new(), draft: false, cands: Vec::new(), version: 1, updated: 0, listed: true, pending: vec![g1::POST.to_string()], series: None, chain, group: "g".into(), every: false, created: 0, revoked: false, posted_before: false, revoking: false, editing: false, fees_new: false, company: false, fault: None };
        g1::View { row, draft: eravon_goods::draft::Draft::default(), links: Vec::new(), rekeyed: 0, revoked: None, link_state: String::new(), pending: vec![g1::POST.to_string()], company: None, editing: false, fees_signed: Vec::new(), fees_new: Vec::new(), fault: None, sent: None }
    }

    fn goods_on(sh: &mut crate::shell::Shell) {
        sh.desk.sh.set_seat(Seat::Seller);
        let piece = |chain: u64, id: &str| ShownPiece { chain, id: id.into(), state: g1::PieceState::Unsent, view: Ok(view(chain, id)) };
        let shown = Shown { id: "a".into(), group: "g".into(), every: false, pieces: vec![piece(1, "a"), piece(SECOND, "b")], waiting: Vec::new(), state: (g1::PieceState::Unsent, 0, 2), qr_chain: None, view: Ok(view(1, "a")), qr: None, opened: None, copied: None, hashes: Vec::new(), taken: None, regs: None, exported: None, inner: None, checked: None, left: None, left_open: None };
        let mut g = Goods::blank("0x00000000000000000000000000000000000000a1");
        g.shown = Some(shown);
        sh.desk.sh.seller.goods = Some(g);
    }

    #[test]
    fn a_write_onto_a_chain_is_judged_by_that_chains_own_table() {
        let sh = two_chains(Table::Unread, Table::Ready);
        assert_eq!(sh.write_cause(Write::Chain(SECOND)), None, "victim: a user of a two-chain home held from paying, posting or sending on the second chain because the first chain's node is down");
        assert_eq!(sh.write_cause(Write::Chain(1)), Some("write.unread"), "the chain not read is held");
        let sh = two_chains(Table::Ready, Table::Unread);
        assert_eq!(sh.write_cause(Write::Chain(SECOND)), Some("write.unread"), "victim: a user let through on a chain never read because the first chain read, refused only further down");
        assert_eq!((sh.write_cause(Write::Local), sh.write_cause(Write::Vault)), (None, None), "local and vault writes read no table");
    }

    #[test]
    fn a_send_from_the_command_line_meets_the_same_gate_and_reads_the_chain_itself() {
        let mut sh = two_chains(Table::Unread, Table::Bad);
        assert_eq!(sh.send_cause(1), Some("write.unread"), "the window holds a send on a chain it has not read");
        sh.desk.one_act = true;
        assert_eq!(sh.send_cause(1), None, "victim: a command-line sender told to refresh, a step it has none of, where the send's own read names the node");
        assert_eq!(sh.send_cause(SECOND), None, "victim: a command-line sender with --endpoint held by the node table it does not use; the send resolves its nodes and names their faults");
        sh.vault = crate::shell::Vault::Read(crate::keybox::State::LockedOut);
        assert_eq!(sh.send_cause(1), Some("write.locked"), "victim: a sender on the command line let through a gate the window keeps");
    }

    #[test]
    fn a_write_in_one_command_line_act_asks_no_window_table_and_the_lock_still_holds() {
        let mut sh = two_chains(Table::Unread, Table::Bad);
        sh.desk.sh.paylink = Some(crate::house::paylink::PayLink { chain: Some(1), ..Default::default() });
        assert_eq!(sh.write_cause(sh.pay_write()), Some("write.unread"), "the window still holds a payment on a chain it has not read");
        sh.desk.one_act = true;
        assert_eq!(sh.write_cause(sh.pay_write()), None, "victim: a buyer paying a link from the command line told to refresh, a step it has none of, while the payment's own reads name the node");
        assert_eq!(sh.write_cause(Write::Chain(SECOND)), None, "every step asking this gate takes the same rule: posting, orders, money moving");
        sh.vault = crate::shell::Vault::Read(crate::keybox::State::LockedOut);
        assert_eq!(sh.write_cause(sh.pay_write()), Some("write.locked"), "the lock still holds a write from the command line");
    }

    #[test]
    fn a_send_through_the_door_that_carries_its_own_nodes_is_not_held_by_the_windows_table() {
        let mut sh = two_chains(Table::Unset, Table::Ready);
        assert_eq!(sh.send_why_reached(1), None, "victim: a sender through the door who gave --endpoint, told to add nodes in Settings first while the same command without a window sends");
        assert!(sh.send_why(1).is_some(), "with no nodes of its own the send is held by the window's table");
        sh.vault = crate::shell::Vault::Read(crate::keybox::State::LockedOut);
        assert!(sh.send_why_reached(1).is_some(), "the lock still holds a send that carries its own nodes");
    }

    #[test]
    fn the_payment_page_asks_the_gate_for_the_chain_of_its_link() {
        let mut sh = two_chains(Table::Unread, Table::Ready);
        sh.desk.sh.paylink = Some(crate::house::paylink::PayLink { chain: Some(SECOND), ..Default::default() });
        assert_eq!(sh.pay_write(), Write::Chain(SECOND), "victim: a buyer paying a second-chain link held by the first chain");
        sh.desk.sh.paylink = Some(crate::house::paylink::PayLink { chain: Some(10), ..Default::default() });
        assert_eq!(sh.pay_write(), Write::Local, "a chain the home has not added is the link check's to name");
        sh.desk.sh.paylink = Some(crate::house::paylink::PayLink::default());
        assert_eq!(sh.pay_write(), Write::Local, "no link: only what holds on every chain is said");
        sh.desk.sh.on.clear();
        sh.desk.sh.paylink = Some(crate::house::paylink::PayLink { chain: Some(10), ..Default::default() });
        assert_eq!(sh.pay_write(), Write::Chain(10), "no chain read yet at all: the link's chain is asked and held as not read");
    }

    #[test]
    fn moving_a_former_keys_coins_asks_the_gate_for_the_chain_it_sends_on() {
        let mut sh = two_chains(Table::Unread, Table::Ready);
        sh.desk.sh.wallet = Some(crate::house::wallet::Wallet::default());
        let on = |sh: &mut crate::shell::Shell, chain: &str| super::wallet::run(sh, &Act::with(Step::WlFormerMove, &[("a", "0x00000000000000000000000000000000000000b2"), ("chain", chain)])).expect("a step");
        assert!(on(&mut sh, "1").is_err_and(|e| e.contains("E_APP_WRITE")), "the chain not read is held and answered refused");
        assert!(!on(&mut sh, &SECOND.to_string()).is_err_and(|e| e.contains("E_APP_WRITE")), "victim: a user moving a former key's coins on the second chain held by the first");
    }

    #[test]
    fn posting_asks_the_gate_for_the_pieces_chain_and_revoking_holds_only_the_chains_not_read() {
        let mut sh = two_chains(Table::Unread, Table::Ready);
        goods_on(&mut sh);
        let post = |sh: &mut crate::shell::Shell, args: &[(&str, &str)]| super::goods::run(sh, &Act::with(Step::PdPost, args)).expect("a step");
        let unread = sh.write_why(Write::Chain(1)).expect("the first chain is held");
        assert_eq!(post(&mut sh, &[("chain", "1")]), Err(unread.clone()), "the piece on the chain not read is held");
        assert!(post(&mut sh, &[("chain", &SECOND.to_string())]).is_ok(), "victim: a seller held from posting the second chain's piece because the first chain's node is down");
        assert_eq!(post(&mut sh, &[]), Err(unread.clone()), "no chain named: the piece shown first, on the first chain");
        assert!(post(&mut sh, &[("ask", "true")]).expect_err("one chain of several held").contains(&unread), "posting every unposted piece names the chain held");
        assert!(super::goods::run(&mut sh, &Act::of(Step::PdRevoke)).expect("a step").is_ok(), "victim: a seller unable to revoke on the second chain while the first chain's node is down");
        let mut sh = two_chains(Table::Unread, Table::Unread);
        goods_on(&mut sh);
        assert!(super::goods::run(&mut sh, &Act::of(Step::PdRevoke)).expect("a step").is_err(), "every chain held: revoking is held");
        let mut gd = sh.desk.sh.seller.goods.clone().expect("goods");
        let key = crate::house::orders::Key::of(&sh.desk.session, "0x00000000000000000000000000000000000000a1");
        let blocked = vec![(1, unread.clone()), (SECOND, unread.clone())];
        gd.revoke("", "0x00000000000000000000000000000000000000a1", 0, &key, &|| true, "w", Ok(String::new()), "at", &blocked);
        let said = gd.said.expect("said");
        assert!(said.name == "E_APP_WRITE" && said.detail.ends_with(&unread) && said.detail.starts_with(&crate::house::coin::chain_name(1, None)), "a piece on a chain held is named with its chain, not sent: {said:?}");
    }
}
