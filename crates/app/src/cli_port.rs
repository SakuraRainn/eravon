use crate::action::{Action, Applied};
use crate::shell::Shell;
use eravon_cli::deskport::{Asked, Port};
use eravon_cli::fault::{Fault as Cf, R};
use eravon_literals::json::Out;

pub fn install() {
    static DESK: Desk = Desk;
    eravon_cli::deskport::install(&DESK);
}

struct Desk;

impl Port for Desk {
    fn act(&self, a: &Asked) -> R<Out> {
        by_data(a)
    }
}

fn down(f: crate::fault::Fault) -> Cf {
    crate::cli_local::refused(&f)
}

fn side_of(seat: eravon_store::vault::Seat) -> eravon_scan::scan::Side {
    match seat {
        eravon_store::vault::Seat::Seller => eravon_scan::scan::Side::Seller,
        eravon_store::vault::Seat::Buyer => eravon_scan::scan::Side::Buyer,
    }
}

fn read_left(shell: &mut Shell, a: &Asked, act: &Action) {
    if let Action::RemoveChain { chain } = act {
        if let Some(c) = chain.trim().parse::<u64>().ok().filter(|c| !eravon_vault::chains::is_wallet(&shell.settings, *c)) {
            shell.desk.sh.on_mut(c).left = Some(eravon_cli::deskops::chain::left_live(&a.data, &a.who, side_of(a.seat), c));
        }
    }
}

pub const E_DESK_OTHER_SEAT: &str = "E_DESK_OTHER_SEAT";

const HEADLESS_MS: u64 = 4000;

const LANDS_WITHIN: std::time::Duration = std::time::Duration::from_secs(600);

fn page_kind(sh: &Shell, page: &str) -> Option<crate::task::Kind> {
    match crate::house::seller::Page::of(page)? {
        Some(crate::house::seller::Page::Wallet) => Some(crate::task::Kind::Wallet),
        Some(crate::house::seller::Page::Addrbook) => Some(crate::task::Kind::Addrbook),
        None if sh.desk.seat() == crate::house::shell::Seat::Buyer => Some(crate::task::Kind::BHome),
        None => Some(crate::task::Kind::Home),
        Some(_) => None,
    }
}

fn wait_kinds(sh: &Shell, act: &crate::house::act::Act) -> Vec<crate::task::Kind> {
    let mut v: Vec<crate::task::Kind> = act.step.opens().and_then(|p| page_kind(sh, p)).or(act.step.waits()).into_iter().collect();
    if act.step == crate::house::action::Action::HomeRefresh {
        v.push(crate::task::Kind::Flows);
    }
    v
}

fn landed(sh: &mut Shell, kinds: &[crate::task::Kind]) {
    let until = std::time::Instant::now() + LANDS_WITHIN;
    crate::house::drive::settle(sh, HEADLESS_MS);
    while kinds.iter().any(|k| sh.house_in_flight(*k)) && std::time::Instant::now() < until {
        crate::house::drive::settle(sh, HEADLESS_MS);
    }
}

fn page_said(page: &str) -> crate::house::act::Act {
    crate::house::act::Act::with(crate::house::action::Action::Page, &[("to", page)])
}

fn other_seat(sh: &Shell, a: &Asked) -> Option<Cf> {
    (crate::house::shell::Seat::of_store(a.seat) != sh.desk.seat()).then(|| Cf::Down { layer: "desk", token: E_DESK_OTHER_SEAT.into(), why: if a.seat == eravon_store::vault::Seat::Buyer { eravon_cli::seam::SEAT_BUYER } else { eravon_cli::seam::SEAT_SELLER }.to_string() })
}

fn by_house(a: &Asked, step: crate::house::act::Act) -> R<Out> {
    match (a.passcode.as_deref(), &a.sealed) {
        (None, Err(f)) => return Err(f.clone()),
        (None, Ok(false)) => return Err(Cf::Arg("要 --passcode".into())),
        _ => {}
    }
    let given = |k: &str| a.args.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str());
    if let Some(p) = given("roots") {
        eravon_chain::transport::Auto::with_pem_roots(&eravon_cli::home::read_bounded(p)?)?;
    }
    let run = crate::house::drive::Run { data: &a.data, lang: crate::lang::lang(), budget_ms: HEADLESS_MS, now: a.now, door_tallied: Default::default(), registries: a.args.iter().filter(|(k, _)| k == "registry").map(|(_, v)| v.clone()).collect(), home: String::new(), passcode: a.passcode.clone() };
    let mut sh = crate::house::drive::booted_one(&run).map_err(|why| Cf::Down { layer: "desk", token: "E_DESK_BOOT".into(), why })?;
    if let Some(p) = given("proxy") {
        eravon_net::follow_the_terminal();
        eravon_chain::transport::set_way(eravon_chain::transport::choice_of(p)?);
    }
    if crate::house::shell::Seat::of_store(a.seat) != sh.desk.seat() {
        seat_here(&mut sh, a)?;
        sh.take_addr();
        crate::house::drive::settle(&mut sh, HEADLESS_MS);
    }
    if let Some(f) = other_seat(&sh, a) {
        return Err(f);
    }
    if !a.who.eq_ignore_ascii_case(&sh.desk.addr) {
        return Err(Cf::Down { layer: "desk", token: "E_DOOR_OTHER_KEY".into(), why: a.who.clone() });
    }
    let reads = reads_the_chain(step.step);
    let mut kinds = wait_kinds(&sh, &step);
    if reads {
        landed(&mut sh, &[crate::task::Kind::Sync]);
    }
    if let Some(page) = step.step.opens() {
        if let Err(why) = crate::house::drive::house_said(&mut sh, page_said(page)) {
            return Err(crate::cli_local::step_refused(&why));
        }
        landed(&mut sh, &kinds);
    }
    let page = kinds.first().copied();
    let got = Applied::House(crate::house::drive::house_said(&mut sh, step));
    if reads {
        kinds.push(crate::task::Kind::Sync);
    }
    let read_after = reads && sh.house_in_flight(crate::task::Kind::Sync);
    landed(&mut sh, &kinds);
    if let (true, Some(k)) = (read_after, page) {
        sh.reenter_read(k);
        landed(&mut sh, &kinds);
    }
    crate::cli_local::answer(&sh, a, &got)
}

fn seat_here(sh: &mut Shell, a: &Asked) -> R<()> {
    let dir = eravon_vault::store::home_at(&a.data, &a.who).map_err(crate::house::store_fault).map_err(down)?.ok_or_else(|| down(crate::fault::Fault::known(crate::fault::Known::NoHome, a.who.clone())))?;
    crate::action::chain::open_here(sh, &dir.display().to_string()).map_err(down)?;
    sh.settings.role = eravon_vault::vault::role_of(a.seat);
    Ok(())
}

fn reads_the_chain(step: crate::house::action::Action) -> bool {
    use crate::house::action::Action as S;
    matches!(step, S::WlReload | S::HomeRefresh | S::FlowList)
}

fn by_data(a: &Asked) -> R<Out> {
    let act = crate::cli_local::action_of(a)?;
    crate::places::set(crate::places::Places { key_account: crate::places::ACCOUNT.to_string(), machine_dir: Some(std::path::PathBuf::from(&a.data)), user_home: None });
    if let Action::House(step) = act {
        return by_house(a, step);
    }
    let mut shell = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
    if !matches!(act, Action::SelfCheck) {
        if let (None, Err(f)) = (&a.passcode, &a.sealed) {
            return Err(f.clone());
        }
        let dir = eravon_vault::store::home_at(&a.data, &a.who).map_err(crate::house::store_fault).map_err(down)?.ok_or_else(|| down(crate::fault::Fault::known(crate::fault::Known::NoHome, a.who.clone())))?;
        let mode = crate::action::chain::open_here(&mut shell, &dir.display().to_string()).map_err(down)?;
        if !mode.writable() && crate::cli_local::pen(&act) {
            let holder = shell.lock.as_ref().map(|l| l.holder().to_string()).unwrap_or_default();
            return Err(Cf::from(eravon_store::fault::Fault::Locked { holder }));
        }
    }
    shell.desk.data = a.data.clone();
    shell.desk.addr = a.who.clone();
    if matches!(act, Action::ChangeHome { .. }) {
        current_key(a)?;
    }
    if act.needs_key() {
        match (a.passcode.as_deref(), &a.sealed) {
            (Some(pin), _) => crate::keybox::unlock(pin).map_err(down)?,
            (None, Ok(true)) => {}
            (None, Err(f)) => return Err(f.clone()),
            (None, Ok(false)) => return Err(Cf::Arg("要 --passcode".into())),
        }
        shell.reread_vault();
        shell.refresh_anchor().map_err(down)?;
    }
    read_left(&mut shell, a, &act);
    let got = crate::cli_local::gate_apply(&mut shell, act.clone());
    let got = crate::cli_local::settle(&mut shell, got);
    crate::cli_local::answer(&shell, a, &got)
}

fn current_key(a: &Asked) -> R<()> {
    let now = crate::register::now_row_listed().map_err(down)?.and_then(|(row, seat)| row.current(seat)).map(|k| k.hex());
    if now.as_deref().is_some_and(|k| k.eq_ignore_ascii_case(a.who.trim())) {
        return Ok(());
    }
    Err(Cf::Down { layer: "desk", token: "E_DOOR_OTHER_KEY".into(), why: a.who.clone() })
}

fn asked_at_desk(shell: &Shell, req: &eravon_cli::door::Request) -> Option<Asked> {
    let (seat, _) = eravon_cli::verbwire::split(&req.verb)?;
    let seat = if seat == eravon_cli::seam::SEAT_BUYER { eravon_store::vault::Seat::Buyer } else { eravon_store::vault::Seat::Seller };
    let who = req.args.iter().find(|(k, _)| k == "address").map(|(_, v)| v.clone()).unwrap_or_else(|| shell.desk.addr.clone());
    let args: Vec<(String, String)> = req.args.iter().filter(|(k, _)| eravon_cli::deskport::FLAGS.contains(&format!("--{k}").as_str())).cloned().collect();
    Some(Asked { seat, verb: req.verb.clone(), data: shell.desk.data.clone(), who, now: crate::house::desk::wall_now(), passcode: None, sealed: Ok(false), args, at_desk: true })
}

fn body(r: R<Out>) -> eravon_cli::door::Reply {
    let v = match r {
        Ok(v) => v,
        Err(f) => eravon_cli::answer::refuse(&f),
    };
    eravon_cli::door::Reply::Answered { body: String::from_utf8_lossy(&eravon_literals::json::write(&v)).into_owned() }
}

pub fn at_desk(shell: &mut Shell, req: &eravon_cli::door::Request, answer: &std::sync::mpsc::Sender<eravon_cli::door::Reply>) -> bool {
    if !eravon_cli::deskport::local_seated(&req.verb) {
        return false;
    }
    let Some(a) = asked_at_desk(shell, req) else { return false };
    if !a.who.eq_ignore_ascii_case(&shell.desk.addr) {
        shell.door_send(answer, body(Err(Cf::Down { layer: "desk", token: "E_DOOR_OTHER_KEY".into(), why: a.who.clone() })));
        return true;
    }
    let act = match crate::cli_local::action_of(&a) {
        Ok(x) => x,
        Err(f) => {
            shell.door_send(answer, body(Err(f)));
            return true;
        }
    };
    if let Action::House(step) = act {
        house_at_desk(shell, answer, a, step);
        return true;
    }
    match crate::cli_local::gate_apply(shell, act.clone()) {
        Applied::Started(kind) => shell.desk.door_local = Some(crate::house::desk::DoorLocal { answer: answer.clone(), asked: a, kind, also: Vec::new(), then: None, until: std::time::Instant::now() }),
        got => {
            let r = crate::cli_local::answer(shell, &a, &got);
            shell.door_send(answer, body(r));
        }
    }
    true
}

const PAGE_WITHIN: std::time::Duration = std::time::Duration::from_secs(30);

fn unopened(shell: &Shell, step: &crate::house::act::Act) -> Option<&'static str> {
    step.step.opens().filter(|p| match crate::house::seller::Page::of(p) {
        Some(Some(crate::house::seller::Page::Wallet)) => shell.desk.sh.wallet.is_none(),
        Some(Some(crate::house::seller::Page::Addrbook)) => shell.desk.sh.addrbook.is_none(),
        Some(None) if shell.desk.seat() == crate::house::shell::Seat::Buyer => shell.desk.sh.buyer_home.is_none(),
        Some(None) => shell.desk.sh.seller.home.is_none(),
        _ => false,
    })
}

fn first_read_owed(shell: &Shell) -> bool {
    shell.house_in_flight(crate::task::Kind::Sync) && shell.desk.sh.on.iter().any(|o| shell.desk.sh.table_on(o.chain) == crate::house::shell::Table::Unread)
}

fn house_at_desk(shell: &mut Shell, answer: &std::sync::mpsc::Sender<eravon_cli::door::Reply>, a: Asked, step: crate::house::act::Act) {
    if let Some(f) = other_seat(shell, &a) {
        shell.door_send(answer, body(Err(f)));
        return;
    }
    let (kind, also, plan) = door_plan(wait_kinds(shell, &step), unopened(shell, &step), first_read_owed(shell));
    let (now, then) = match plan {
        Plan::Hold => {
            if let Some(k) = kind {
                shell.desk.door_local = Some(crate::house::desk::DoorLocal { answer: answer.clone(), asked: a, kind: k, also, then: Some(step), until: std::time::Instant::now() + PAGE_WITHIN });
            }
            return;
        }
        Plan::PageFirst(page) => (page_said(page), Some(step)),
        Plan::Now => (step, None),
    };
    let said = crate::house::drive::house_said(shell, now);
    match (kind, said) {
        (_, Err(why)) => shell.door_send(answer, body(Err(crate::cli_local::step_refused(&why)))),
        (Some(kind), Ok(_)) => shell.desk.door_local = Some(crate::house::desk::DoorLocal { answer: answer.clone(), asked: a, kind, also, then, until: std::time::Instant::now() + PAGE_WITHIN }),
        (None, got) => {
            let r = crate::cli_local::answer(shell, &a, &Applied::House(got));
            shell.door_send(answer, body(r));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plan {
    Hold,
    PageFirst(&'static str),
    Now,
}

fn door_plan(kinds: Vec<crate::task::Kind>, unopened: Option<&'static str>, first_owed: bool) -> (Option<crate::task::Kind>, Vec<crate::task::Kind>, Plan) {
    let mut kinds = kinds.into_iter();
    let kind = kinds.next();
    let mut also: Vec<crate::task::Kind> = kinds.collect();
    if first_owed {
        also.push(crate::task::Kind::Sync);
    }
    let plan = match (unopened, kind) {
        (Some(page), _) => Plan::PageFirst(page),
        (None, Some(_)) if first_owed => Plan::Hold,
        (None, _) => Plan::Now,
    };
    (kind, also, plan)
}

fn door_held(kind: crate::task::Kind, also: &[crate::task::Kind], flying: impl Fn(crate::task::Kind) -> bool) -> bool {
    flying(kind) || also.iter().any(|k| flying(*k))
}

pub fn door_turn(shell: &mut Shell) {
    let Some(mut d) = shell.desk.door_local.take() else { return };
    if door_held(d.kind, &d.also, |k| shell.house_in_flight(k)) {
        shell.desk.door_local = Some(d);
        return;
    }
    if let Some(step) = d.then.take() {
        if unopened(shell, &step).is_some() && std::time::Instant::now() < d.until {
            shell.reenter_read(d.kind);
            d.then = Some(step);
            shell.desk.door_local = Some(d);
            return;
        }
        match crate::house::drive::house_said(shell, step) {
            Ok(_) => shell.desk.door_local = Some(d),
            Err(why) => shell.door_send(&d.answer, body(Err(crate::cli_local::step_refused(&why)))),
        }
        return;
    }
    let got = match crate::cli_local::action_of(&d.asked) {
        Ok(Action::House(_)) => Applied::House(Ok(String::new())),
        _ => Applied::Started(d.kind),
    };
    let r = crate::cli_local::answer(shell, &d.asked, &got);
    shell.door_send(&d.answer, body(r));
}

pub(crate) fn run(shell: &mut Shell, req: eravon_cli::door::Request, answer: std::sync::mpsc::Sender<eravon_cli::door::Reply>) {
    use crate::door::{refused, Doing};
    use crate::fault::{Fault, Known};
    use crate::task::{Done, Kind};
    use eravon_cli::door::Reply;
    let data = req.home.clone();
    let started = crate::action::spawn_for(shell, Kind::Door, move || {
        let session = eravon_vault::session::Session::borrowed(&data).map_err(Fault::from)?;
        let lent = eravon_cli::deskwire::Lent { session };
        Ok(Done::Door(match eravon_cli::deskwire::run_for_desktop(&req, lent) {
            Some(body) => Reply::Answered { body },
            None => refused(&Fault::known(Known::DoorUnread, req.verb.clone())),
        }))
    });
    match started {
        crate::task::Spawned::Started => match shell.tasks.serial_of(Kind::Door) {
            Some(serial) => shell.door_doing = Some(Doing::Verb { answer, serial }),
            None => shell.door_send(&answer, refused(&Fault::known(Known::OutcomeLost, Kind::Door.as_str().to_string()))),
        },
        crate::task::Spawned::InFlight => shell.door_send(&answer, refused(&Fault::known(Known::InFlight, Kind::Door.as_str().to_string()))),
    }
}

#[cfg(test)]
mod door_first_read_tests {
    use super::{door_held, door_plan, Plan};
    use crate::task::Kind;

    #[test]
    fn a_request_asked_through_the_door_before_the_first_read_lands_waits_for_it_on_both_ways() {
        let (kind, also, plan) = door_plan(vec![Kind::Wallet], None, true);
        assert_eq!((kind, plan), (Some(Kind::Wallet), Plan::Hold), "done at once: victim: an agent asking through a desktop just opened that is told the chain is not read yet and has nothing to refresh");
        assert!(also.contains(&Kind::Sync));
        assert!(door_held(Kind::Wallet, &also, |k| k == Kind::Sync), "held while the first read flies");
        assert!(!door_held(Kind::Wallet, &also, |_| false), "done once it lands");

        let (kind, also, plan) = door_plan(vec![Kind::Wallet], Some("wallet"), true);
        assert_eq!((kind, plan), (Some(Kind::Wallet), Plan::PageFirst("wallet")), "a page to open first is opened first");
        assert!(also.contains(&Kind::Sync), "the step after the page also waits for the first read");
        assert!(door_held(Kind::Wallet, &also, |k| k == Kind::Sync));

        let (_, also, plan) = door_plan(vec![Kind::Wallet], None, false);
        assert_eq!(plan, Plan::Now, "with the first read landed the step runs at once");
        assert!(!also.contains(&Kind::Sync));
        assert_eq!(door_plan(Vec::new(), None, true).2, Plan::Now, "a step that waits on no read answers at once");
    }
}

#[cfg(test)]
mod door_contract_tests {
    #[test]
    fn a_named_revert_crosses_the_door_with_the_same_contract_error_member() {
        let h = eravon::cryptox::keccak256(b"WindowClosed()");
        let node = eravon_chain::fault::node_refusal(&format!("{{\"code\":3,\"message\":\"execution reverted\",\"data\":\"{}\"}}", eravon::hexfmt::encode(&h[..4])));
        let f = crate::fault::Fault::known(crate::fault::Known::ChainExecution, node.detail());
        let direct = eravon_cli::answer::refuse(&crate::cli_local::refused(&f));
        let eravon_cli::door::Reply::Answered { body } = super::body(Err(crate::cli_local::refused(&f))) else { panic!("a verb's refusal crosses the door as its answer") };
        let through = eravon_cli::deskwire::answered(body);
        assert_eq!(through.value.member("contractError").and_then(|v| v.as_str()), Some("WindowClosed"), "victim: an agent working through the desktop that is told less than one run directly");
        assert!(String::from_utf8_lossy(&eravon_literals::json::write(&direct)).contains("\"contractError\":\"WindowClosed\""), "run directly the member is the same");
    }
}
