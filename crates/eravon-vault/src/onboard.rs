use eravon_store::settings;
use crate::store;
use eravon_store::vault::Seat;

use crate::vfault::{Fault, R};
use crate::session::Session;
use crate::{accounts, keyfile, payout, restore, vault, words};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    First,
    Seat,
}

impl Mode {
    pub const fn name(self) -> &'static str {
        match self {
            Mode::First => "first",
            Mode::Seat => "seat",
        }
    }

    pub fn of(s: &str) -> Option<Mode> {
        match s {
            "first" => Some(Mode::First),
            "seat" => Some(Mode::Seat),
            _ => None,
        }
    }
}

pub enum Source<'a> {
    Words(&'a str),
    KeyFile {
        bytes: &'a [u8],
        file_passcode: &'a str,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed {
    pub address: String,
    pub seat: Seat,
    pub endpoints_from: &'static str,
    pub endpoints: usize,
    pub payout: String,
    pub identities: usize,
}

pub const FROM_SAMPLE: &str = "k7-sample";
pub const FROM_UNSET: &str = "unset";
pub const FROM_KEPT: &str = "kept";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Born {
    pub endpoints: usize,
    pub from: &'static str,
}

fn write_sample(data: &str, address: &str, ground: crate::chains::Ground, then: impl FnOnce(&mut settings::Identity)) -> R<(usize, &'static str)> {
    let sample: Vec<String> = eravon_literals::constants::endpoint_table_factory_sample()
        .get()
        .map(|v| v.iter().map(|x| (*x).to_string()).collect())
        .unwrap_or_default();
    let from = if eravon_literals::constants::endpoint_table_factory_sample().get().is_some() { FROM_SAMPLE } else { FROM_UNSET };
    let sealed_as_new = |d: &str, a: &str| match crate::store::read_identity(d, a) {
        Err(eravon_store::fault::Fault::Sealed(_)) => Ok(settings::Identity::default()),
        other => other,
    };
    crate::store::identity_turn(data, address, sealed_as_new, |ident| {
        then(ident);
        (true, Ok(()))
    })
    .map_err(Fault::from)?;
    if !crate::store::write_factory_endpoints(data, address, ground).map_err(Fault::from)? {
        return Ok((crate::store::endpoints(data, address, crate::store::network(data, address).map_err(Fault::from)?).map_err(Fault::from)?.len(), FROM_KEPT));
    }
    Ok((sample.len(), from))
}

pub fn born(s: &store::Store, data: &str, address: &str, ground: crate::chains::Ground, now: u64) -> R<Born> {
    crate::records::bind(data)?;
    let on_disk = crate::records::single_path(address, crate::local::Doc::IdentitySettings)?.exists();
    match s.init_identity(address, now) {
        Ok(()) | Err(eravon_store::fault::Fault::Exists(_)) => {}
        Err(e) => return Err(Fault::from(e)),
    }
    if on_disk {
        let n = crate::store::endpoints(data, address, crate::store::network(data, address).map_err(Fault::from)?).map_err(Fault::from)?.len();
        return Ok(Born { endpoints: n, from: FROM_KEPT });
    }
    let (endpoints, from) = write_sample(data, address, ground, |_| {})?;
    Ok(Born { endpoints, from })
}


pub fn born_unplaced(s: &store::Store, data: &str, address: &str, now: u64) -> R<()> {
    crate::records::bind(data)?;
    unplaced(s, data, address, now)?;
    if let Ok((row, role)) = crate::records::seat_of(address) {
        for other in row.seats().into_iter().filter(|r| *r != role).filter_map(|r| row.address(r)).map(|a| a.hex()) {
            unplaced(s, data, &other, now)?;
        }
    }
    crate::firstseat::mark(data, address)
}

fn unplaced(s: &store::Store, data: &str, address: &str, now: u64) -> R<()> {
    match s.init_identity(address, now) {
        Ok(()) | Err(eravon_store::fault::Fault::Exists(_)) => {}
        Err(e) => return Err(Fault::from(e)),
    }
    let sealed_as_new = |d: &str, a: &str| match crate::store::read_identity(d, a) {
        Err(eravon_store::fault::Fault::Sealed(_)) => Ok(settings::Identity::default()),
        other => other,
    };
    crate::store::identity_turn(data, address, sealed_as_new, |_| (true, Ok(()))).map_err(Fault::from)?;
    if let Ok((_, seat)) = crate::records::seat_of(address) {
        crate::store::home_born_of(data, address, seat).map_err(Fault::from)?;
    }
    crate::store::change_home(data, address, crate::chains::none).map_err(Fault::from)
}

pub struct Births {
    pub own: R<Born>,
    pub others: Vec<R<(Seat, String, Born)>>,
}

pub fn born_added(s: &store::Store, data: &str, address: &str, ground: crate::chains::Ground, now: u64) -> Births {
    let own = born(s, data, address, ground, now);
    let mut others = Vec::new();
    match crate::records::seat_of(address) {
        Ok((row, role)) => {
            for r in row.seats().into_iter().filter(|r| *r != role) {
                let Some(other) = row.address(r).map(|a| a.hex()) else { continue };
                let seat = vault::seat_of(r);
                match seat_ready(data, seat) {
                    Ok(false) => {}
                    Ok(true) => others.push(born(s, data, &other, ground, now).map(|b| (seat, other, b))),
                    Err(e) => others.push(Err(Fault::from(e))),
                }
            }
        }
        Err(e) => others.push(Err(Fault::from(e))),
    }
    Births { own, others }
}

pub fn new_defaults(data: &str, address: &str) -> R<()> {
    crate::records::bind(data)?;
    let (row, _) = crate::records::seat_of(address)?;
    let Some(seller) = row.current(crate::roles::Role::Author).map(|a| a.hex()) else { return Ok(()) };
    if crate::store::read_identity(data, &seller).is_err() {
        return Ok(());
    }
    payout::set_own(data, &seller, true).map(|_| ())
}

pub fn found_row(data: &str, address: &str, ground: crate::chains::Ground, testing: bool, custom: Option<(eravon_seal::ground::Chain, crate::chains::Measured)>) -> R<()> {
    crate::records::bind(data)?;
    let (row, _) = crate::records::seat_of(address)?;
    for r in row.seats() {
        let Some(a) = row.current(r).map(|a| a.hex()) else { continue };
        let held = crate::store::home_settings(data, &a).map_err(Fault::from)?;
        if custom.is_none() && held.as_ref().is_some_and(|h| stands_on(h, ground, testing)) {
            continue;
        }
        let custom = custom.clone();
        crate::store::change_home(data, &a, |s| match custom {
            Some((c, m)) if !testing => {
                let id = c.chain_id;
                crate::chains::only(s, c);
                crate::chains::settle_one(s, id, m);
                s.testing = false;
            }
            _ => crate::store::found_on(s, ground, testing),
        })
        .map_err(Fault::from)?;
    }
    Ok(())
}

pub fn stands_on(h: &crate::settings::Settings, ground: crate::chains::Ground, testing: bool) -> bool {
    match ground {
        crate::chains::Ground::Factory => crate::chains::is_factory_set(h, testing),
        crate::chains::Ground::On(_) if testing => crate::chains::is_factory_set(h, true),
        crate::chains::Ground::On(chain) => h.testing == testing && crate::chains::all_chains(h) == [chain],
    }
}

pub struct Landing {
    pub ground: crate::chains::Ground,
    pub testing: bool,
    pub custom: Option<(eravon_seal::ground::Chain, crate::chains::Measured)>,
    pub defaults: bool,
}

pub fn testing_of(data: &str, address: &str) -> bool {
    crate::store::home_settings(data, address).ok().flatten().is_some_and(|h| h.test_mode())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unlanded {
    OutsideTestSet(u64),
    Wallet(u64),
    Unknown(u64),
}

pub fn landing_of(data: &str, was: Option<&str>, asked: Option<u64>, test: Option<bool>) -> Result<Landing, Unlanded> {
    use crate::chains::{Ground, Kind};
    use eravon_literals::constants as k7;
    let held = was.and_then(|w| crate::store::home_settings(data, w).ok().flatten());
    let testing = test.unwrap_or_else(|| held.as_ref().is_some_and(|h| h.test_mode()));
    let laid = Landing { ground: Ground::Factory, testing, custom: None, defaults: true };
    let Some(c) = asked else { return Ok(laid) };
    if testing {
        return if k7::factory_set(true).iter().any(|n| n.chain_id == c) { Ok(laid) } else { Err(Unlanded::OutsideTestSet(c)) };
    }
    if let Some(n) = k7::network_of(c) {
        return if n.kind.trades() { Ok(Landing { ground: Ground::On(c), ..laid }) } else { Err(Unlanded::Wallet(c)) };
    }
    let Some(h) = held.as_ref() else { return Err(Unlanded::Unknown(c)) };
    match crate::chains::record(h, c) {
        Some(_) if crate::chains::kind_of(h, c) == Kind::Wallet => Err(Unlanded::Wallet(c)),
        Some(r) => Ok(Landing { custom: Some((r.chain, r.measured)), ..laid }),
        None => Err(Unlanded::Unknown(c)),
    }
}

pub fn land_key(s: &store::Store, data: &str, me: &str, l: Landing, now: u64) -> (Births, R<()>) {
    let ground = if l.testing { crate::chains::Ground::On(eravon_literals::constants::NETWORK_SEPOLIA.chain_id) } else if l.custom.is_some() { crate::chains::Ground::On(eravon_literals::constants::default_network().chain_id) } else { l.ground };
    let b = born_added(s, data, me, ground, now);
    let fresh = match &b.own {
        Ok(x) => x.from != FROM_KEPT,
        Err(_) => return (b, Ok(())),
    };
    let then = (|| {
        if fresh && (l.testing || l.custom.is_some()) {
            found_row(data, me, crate::chains::Ground::Factory, l.testing, l.custom)?;
        }
        if l.defaults && fresh {
            new_defaults(data, me)?;
        }
        crate::firstseat::mark(data, me)
    })();
    (b, then)
}


pub fn seat(data: &str, seat: Seat, address: &str, ground: crate::chains::Ground, now: u64) -> R<Born> {
    let s = store::open_write(data, WRITER, now).map_err(Fault::from)?;
    let existing = crate::store::read_global(data);
    let mut g = match &existing {
        Ok(g) => g.clone(),
        Err(eravon_store::fault::Fault::Missing(_)) | Err(eravon_store::fault::Fault::Sealed(_)) => fresh_global(),
        Err(e) => return Err(Fault::from(e.clone())),
    };
    match seat {
        Seat::Seller => g.seller_ready = true,
        Seat::Buyer => g.buyer_ready = true,
    }
    g.last_writer = WRITER.to_string();
    match existing {
        Err(eravon_store::fault::Fault::Missing(_)) => s.init(&g).map_err(Fault::from)?,
        _ => crate::store::write_global(data, &g).map_err(Fault::from)?,
    }
    let b = born(&s, data, address, ground, now)?;
    accounts::switch(data, seat, address)?;
    drop(s);
    Ok(b)
}

pub fn seat_ready(data: &str, seat: Seat) -> Result<bool, eravon_store::fault::Fault> {
    match crate::store::read_global(data) {
        Ok(g) => Ok(match seat {
            Seat::Seller => g.seller_ready,
            Seat::Buyer => g.buyer_ready,
        }),
        Err(eravon_store::fault::Fault::Missing(_)) => Ok(false),
        Err(e) => Err(e),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn land(
    data: &str,
    mode: Mode,
    seat: Seat,
    label: &str,
    named: bool,
    source: Source<'_>,
    passcode: &str,
    open: Option<&Session>,
    payout_addr: Option<&str>,
    now: u64,
) -> R<Landed> {
    let payout_ok = match payout_addr {
        Some(a) if !a.trim().is_empty() => Some(payout::accept(a)?),
        _ => None,
    };

    let s = store::open_write(data, WRITER, now).map_err(Fault::from)?;

    let mut holder: Option<Session> = None;
    let address = match mode {
        Mode::First => {
            let a = first_run(data, seat, label, source, passcode, now)?;
            let mut h = Session::locked(data);
            h.unlock(passcode)?;
            holder = Some(h);
            a
        }
        Mode::Seat => {
            let open = open.filter(|s| s.is_open()).ok_or(Fault::Locked)?;
            seat_wizard(open, seat, label, named, source, now)?
        }
    };

    let existing = crate::store::read_global(data);
    let mut g = match &existing {
        Ok(g) => g.clone(),
        Err(eravon_store::fault::Fault::Missing(_)) | Err(eravon_store::fault::Fault::Sealed(_)) => fresh_global(),
        Err(e) => return Err(Fault::from(e.clone())),
    };
    match seat {
        Seat::Seller => g.seller_ready = true,
        Seat::Buyer => g.buyer_ready = true,
    }
    g.last_writer = WRITER.to_string();
    match existing {
        Err(eravon_store::fault::Fault::Missing(_)) => s.init(&g).map_err(Fault::from)?,
        _ => crate::store::write_global(data, &g).map_err(Fault::from)?,
    }
    s.init_identity(&address, now).map_err(Fault::from)?;
    accounts::switch(data, seat, &address)?;

    let (endpoints, from) = write_sample(data, &address, crate::chains::Ground::On(eravon_literals::constants::default_network().chain_id), |ident| {
        if let Some(p) = &payout_ok {
            ident.payout = p.clone();
        }
    })?;
    let identities = vault::count(data)?;
    drop(s);
    drop(holder);

    Ok(Landed {
        address,
        seat,
        endpoints_from: from,
        endpoints,
        payout: payout_ok.unwrap_or_default(),
        identities,
    })
}

pub const WRITER: &str = "first-run";

fn fresh_global() -> settings::Global {
    settings::Global::default()
}

fn first_run(
    data: &str,
    seat: Seat,
    label: &str,
    source: Source<'_>,
    passcode: &str,
    now: u64,
) -> R<String> {
    if vault::exists(data) {
        return Err(Fault::Exists(format!(
            "{data} 里已经有一本密钥库了;要用这一份换掉它,先把现有的身份导出备份"
        )));
    }
    build(data, seat, label, source, passcode, now)
}

fn build(
    data: &str,
    seat: Seat,
    label: &str,
    source: Source<'_>,
    passcode: &str,
    now: u64,
) -> R<String> {
    match source {
        Source::Words(p) => {
            let mut born = vault::create(passcode, seat, label, Some(p), now)?;
            let addr = born.address.clone();
            born.write(data)?;
            Ok(addr)
        }
        Source::KeyFile { bytes, file_passcode } => {
            let (addr, _) = restore::rebuild(
                data,
                bytes,
                file_passcode,
                passcode,
                passcode,
                seat,
                label,
                now,
            )?;
            Ok(addr)
        }
    }
}

fn seat_wizard(
    s: &Session,
    seat: Seat,
    label: &str,
    named: bool,
    source: Source<'_>,
    now: u64,
) -> R<String> {
    match source {
        Source::Words(p) => accounts::import_words_as(s, seat, label, named, p, now),
        Source::KeyFile { bytes, file_passcode } => {
            restore::add_as(s, bytes, file_passcode, seat, label, named, now).map(|(a, _)| a)
        }
    }
}

pub fn self_check(data: &str, seat: Seat) -> R<String> {
    let v = vault::read(data)?;
    let who = accounts::who(data, seat)?;
    let one = accounts::find(&v, &who)?;
    for box_ in eravon_store::seam::Box_::ALL {
        let p = crate::records::box_dir(&who, box_)?;
        if !p.is_dir() {
            return Err(Fault::Store(format!("身份的家缺一处收纳:{}", p.display())));
        }
    }
    let ident = crate::store::read_identity(data, &who).map_err(Fault::from)?;
    let nodes = crate::store::endpoints(data, &who, crate::store::network(data, &who).map_err(Fault::from)?).map_err(Fault::from)?;
    Ok(format!(
        "自检过:密钥库 {} 枚身份 · 当前钥 {} · 四收纳处齐 · 端点 {} 个 · 收款地址 {}",
        v.identities.len(),
        one.address,
        nodes.len(),
        if ident.payout.is_empty() { "稍后设置" } else { &ident.payout }
    ))
}


pub fn fresh_phrase() -> R<String> {
    words::fresh()
}

pub fn peek(bytes: &[u8], file_passcode: &str) -> R<String> {
    keyfile::accept(bytes, file_passcode).map(|o| o.address)
}

#[cfg(test)]
mod tests {
    use super::*;
    const PIN: &str = "48261537";
    const PIN2: &str = "71639482";
    const PHRASE: &str = "test test test test test test test test test test test junk";
    const SELLER: &str = "0x98e503f35d0a019cb0a251ad243a4ccfcf371f46";

    fn home(_tag: &str) -> String {
        crate::testing::fresh()
    }

    #[test]
    fn an_added_key_is_born_with_the_factory_table() {
        let d = home("born");
        land(&d, Mode::First, Seat::Seller, "主钥", false, Source::Words(PHRASE), PIN, None, None, 900).unwrap();
        let mut open = Session::locked(&d);
        open.unlock(PIN).unwrap();
        let sample = eravon_literals::constants::endpoint_table_factory_sample().get().map_or(0, |v| v.len());
        let added = crate::add::made(&open, Seat::Buyer, "后加的钥", false).unwrap();
        let st = store::open_write(&d, WRITER, 900).unwrap();
        assert_eq!(born(&st, &d, &added, crate::chains::Ground::On(eravon_literals::constants::default_network().chain_id), 900).unwrap(), Born { endpoints: sample, from: FROM_SAMPLE });
        assert_eq!(crate::store::endpoints(&d, &added, crate::store::network(&d, &added).unwrap()).unwrap().len(), sample);
        crate::store::write_endpoints(&d, &added, &[]).unwrap();
        assert_eq!(born(&st, &d, &added, crate::chains::Ground::On(eravon_literals::constants::default_network().chain_id), 900).unwrap(), Born { endpoints: 0, from: FROM_KEPT });
        assert!(crate::store::endpoints(&d, &added, crate::store::network(&d, &added).unwrap()).unwrap().is_empty());
    }

    #[test]
    fn a_seat_with_nodes_of_its_own_keeps_them_through_its_wizard() {
        let d = home("born-own");
        land(&d, Mode::First, Seat::Seller, "主钥", false, Source::Words(PHRASE), PIN, None, None, 900).unwrap();
        let mut open = Session::locked(&d);
        open.unlock(PIN).unwrap();
        let (row, _) = crate::records::seat_of(SELLER).unwrap();
        let buyer = row.address(crate::vault::role_of(Seat::Buyer)).unwrap().hex();
        let own = vec!["http://127.0.0.1:9".to_string()];
        crate::store::write_endpoints(&d, &buyer, &own).unwrap();
        let written = crate::store::home_settings(&d, &buyer).unwrap().expect("the buyer seat's home").chains;
        assert!(!crate::records::single_path(&buyer, crate::local::Doc::IdentitySettings).unwrap().exists(), "no identity settings yet");
        let b = seat(&d, Seat::Buyer, &buyer, crate::chains::Ground::On(eravon_literals::constants::default_network().chain_id), 901).unwrap();
        assert_eq!(b, Born { endpoints: 1, from: FROM_KEPT });
        assert_eq!(crate::store::home_settings(&d, &buyer).unwrap().expect("home").chains, written, "the table as written, byte for byte");
        assert_eq!(crate::store::endpoints(&d, &buyer, crate::store::network(&d, &buyer).unwrap()).unwrap(), own);
        assert!(!crate::store::write_factory_endpoints(&d, &buyer, crate::chains::Ground::On(eravon_literals::constants::default_network().chain_id)).unwrap());
        assert_eq!(crate::store::home_settings(&d, &buyer).unwrap().expect("home").chains, written);
    }

    #[test]
    fn an_added_key_is_born_on_each_laid_out_seat_of_its_identity() {
        let d = home("born-seats");
        land(&d, Mode::First, Seat::Seller, "主钥", false, Source::Words(PHRASE), PIN, None, None, 900).unwrap();
        let mut open = Session::locked(&d);
        open.unlock(PIN).unwrap();
        let sample = eravon_literals::constants::endpoint_table_factory_sample().get().map_or(0, |v| v.len());
        let (first, _) = crate::accounts::new_words(&open, Seat::Seller, "后加一", 900).unwrap();
        let st = store::open_write(&d, WRITER, 900).unwrap();
        let b = born_added(&st, &d, &first, crate::chains::Ground::On(eravon_literals::constants::default_network().chain_id), 900);
        assert_eq!(b.own.unwrap(), Born { endpoints: sample, from: FROM_SAMPLE });
        assert!(b.others.is_empty(), "the buyer seat is not laid out: nothing born there");
        drop(st);
        let (row, _) = crate::records::seat_of(SELLER).unwrap();
        let buyer_primary = row.address(crate::vault::role_of(Seat::Buyer)).unwrap().hex();
        seat(&d, Seat::Buyer, &buyer_primary, crate::chains::Ground::On(eravon_literals::constants::default_network().chain_id), 900).unwrap();
        let (second, _) = crate::accounts::new_words(&open, Seat::Seller, "后加二", 900).unwrap();
        let st = store::open_write(&d, WRITER, 900).unwrap();
        let b = born_added(&st, &d, &second, crate::chains::Ground::On(eravon_literals::constants::default_network().chain_id), 900);
        assert!(b.own.is_ok());
        let others: Vec<(Seat, String)> = b.others.into_iter().map(|o| o.map(|(s, a, _)| (s, a)).unwrap()).collect();
        assert_eq!(others.len(), 1, "the identity's buyer key, on the laid-out buyer seat");
        assert_eq!(others[0].0, Seat::Buyer);
        assert_eq!(crate::store::endpoints(&d, &others[0].1, crate::store::network(&d, &others[0].1).unwrap()).unwrap().len(), sample, "born with the factory table");
    }

    #[test]
    fn a_key_is_born_on_the_row_chosen_with_that_rows_factory_nodes() {
        for n in eravon_literals::constants::PRESETS.iter().filter(|n| n.kind != eravon_literals::constants::PresetKind::Wallet) {
            let chain = n.chain_id;
            let d = home(&format!("net-{}", n.name));
            let got = land(&d, Mode::First, Seat::Seller, "主钥", false, Source::Words(PHRASE), PIN, None, None, 900).unwrap();
            let head = eravon_literals::constants::default_network();
            assert_eq!(got.endpoints, head.factory.len(), "a first run: the head row's factory sample");
            let mut open = Session::locked(&d);
            open.unlock(PIN).unwrap();
            assert_eq!(crate::store::network(&d, SELLER).unwrap(), head.chain_id);
            let added = crate::add::made(&open, Seat::Buyer, "后加", false).unwrap();
            let st = store::open_write(&d, WRITER, 900).unwrap();
            born(&st, &d, &added, crate::chains::Ground::On(chain), 900).unwrap();
            assert_eq!(crate::store::network(&d, &added).unwrap(), chain, "{}: the row chosen", n.name);
            let nodes = crate::store::endpoints(&d, &added, crate::store::network(&d, &added).unwrap()).unwrap();
            assert_eq!(nodes, eravon_literals::constants::factory_of(&n).iter().map(|u| u.to_string()).collect::<Vec<_>>(), "{}: that row's factory nodes", n.name);
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn one_place_answers_where_a_new_key_lands_and_a_home_already_on_disk_is_not_laid_again() {
        use crate::chains::{Ground, Measured};
        let d = home("landing");
        land(&d, Mode::First, Seat::Seller, "主钥", false, Source::Words(PHRASE), PIN, None, None, 900).unwrap();
        let mut open = Session::locked(&d);
        open.unlock(PIN).unwrap();
        let at = |was: Option<&str>, asked: Option<u64>, test: Option<bool>| landing_of(&d, was, asked, test).map(|l| (l.ground, l.testing, l.custom.map(|(c, _)| c.chain_id)));
        assert_eq!(at(Some(SELLER), None, None), Ok((Ground::Factory, false, None)));
        crate::store::change_home(&d, SELLER, |s| crate::chains::put(s, crate::chains::custom(4242, 40), Measured::default())).unwrap();
        crate::store::change_home(&d, SELLER, |s| crate::chains::put(s, crate::chains::custom(59_144, 0), Measured { wallet: true, ..Measured::default() })).unwrap();
        assert_eq!(at(Some(SELLER), Some(4242), None), Ok((Ground::Factory, false, Some(4242))), "victim: one on a private chain whose new key landed off it");
        assert_eq!(at(Some(SELLER), Some(59_144), None), Err(Unlanded::Wallet(59_144)));
        assert_eq!(at(Some(SELLER), Some(42_161), None), Err(Unlanded::Wallet(42_161)), "victim: a script handed a home it cannot order on");
        assert_eq!(at(Some(SELLER), Some(8453), None), Ok((Ground::On(8453), false, None)), "Base is a trade chain");
        assert_eq!(at(Some(SELLER), Some(77), None), Err(Unlanded::Unknown(77)));
        assert_eq!(at(None, Some(4242), None), Err(Unlanded::Unknown(4242)), "no home to read: a chain no preset names is unknown");
        assert_eq!(at(Some(SELLER), Some(4242), Some(true)), Err(Unlanded::OutsideTestSet(4242)), "victim: one who asked a chain in test mode and was laid elsewhere without a word");
        crate::store::change_home(&d, SELLER, |s| crate::chains::lay_factory(s, true)).unwrap();
        assert_eq!(at(Some(SELLER), None, None), Ok((Ground::Factory, true, None)), "no test bit given: the current home's");
        assert_eq!(at(Some(SELLER), Some(1), Some(false)), Ok((Ground::On(1), false, None)));
        let added = crate::add::made(&open, Seat::Buyer, "后加", false).unwrap();
        let st = store::open_write(&d, WRITER, 900).unwrap();
        born(&st, &d, &added, Ground::On(eravon_literals::constants::default_network().chain_id), 900).unwrap();
        let before = crate::store::home_settings(&d, &added).unwrap().expect("the key's home");
        let (b, then) = land_key(&st, &d, &added, Landing { ground: Ground::Factory, testing: true, custom: None, defaults: false }, 901);
        assert!(b.own.is_ok() && then.is_ok());
        let after = crate::store::home_settings(&d, &added).unwrap().expect("the key's home");
        assert_eq!((after.chains, after.testing), (before.chains, before.testing), "victim: one who brings a key back into a test home and finds its own home laid over");
    }

    #[test]
    fn a_first_run_lands_every_piece_in_one_go() {
        let d = home("first");
        let got = land(&d, Mode::First, Seat::Seller, "主钥", false, Source::Words(PHRASE), PIN, None, Some("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed"), 900)
        .unwrap();
        assert_eq!(got.address, SELLER);
        assert_eq!(got.identities, 2, "an identity made from words holds both seats");
        assert_eq!(got.endpoints_from, FROM_SAMPLE);
        assert_eq!(got.endpoints, eravon_literals::constants::endpoint_table_factory_sample().get().map_or(0, |v| v.len()));
        assert_eq!(got.payout, "0x5aaeb6053f3e94c9b9a09f33669435e7ef1beaed");

        let mut open = Session::locked(&d);
        open.unlock(PIN).unwrap();
        let g = crate::store::read_global(&d).unwrap();
        assert_eq!(accounts::active(&d, Seat::Seller).unwrap().as_deref(), Some(SELLER));
        assert!(g.seller_ready, "所选席就绪");
        assert!(!g.buyer_ready, "另一席未就绪");
        assert!(vault::unlock(&d, PIN).is_ok());
        assert!(self_check(&d, Seat::Seller).unwrap().contains("四收纳处齐"));
    }

    #[test]
    fn a_home_that_already_has_a_vault_refuses_a_first_run() {
        let d = home("zero");
        land(&d, Mode::First, Seat::Seller, "主钥", false, Source::Words(PHRASE), PIN, None, None, 900)
            .unwrap();
        let e = land(&d, Mode::First, Seat::Seller, "又一次", false, Source::Words(PHRASE), PIN2, None, None, 901)
        .unwrap_err();
        assert_eq!(e.name(), "E_VAULT_EXISTS", "零金库时才建库");
        assert!(vault::unlock(&d, PIN).is_ok());
    }

    #[test]
    fn the_seat_wizard_adds_the_other_seat_without_touching_the_passcode() {
        let d = home("seat");
        land(&d, Mode::First, Seat::Seller, "主钥", false, Source::Words(PHRASE), PIN, None, None, 900)
            .unwrap();
        let other = "zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo zoo wrong";
        let _ = other;
        let second = words::fresh().unwrap();
        let mut open = Session::locked(&d);
        open.unlock(PIN).unwrap();
        let got = land(
            &d,
            Mode::Seat,
            Seat::Buyer,
            "买家钥",
            false,
            Source::Words(&second),
            "",
            Some(&open),
            None,
            901,
        )
        .unwrap();
        let g = crate::store::read_global(&d).unwrap();
        assert!(g.seller_ready && g.buyer_ready, "两席都就绪了");
        assert_eq!(accounts::active(&d, Seat::Buyer).unwrap().as_deref(), Some(got.address.as_str()), "置为当前钥");
        assert_eq!(got.identities, 4, "two identities made from words, two seats each");
        assert!(vault::unlock(&d, PIN).is_ok());
        let v = vault::read(&d).unwrap();
        let one = accounts::find(&v, &got.address).unwrap();
        assert!(!one.primary && !crate::keybox::has_recovery(&one.id).unwrap());
    }

    #[test]
    fn a_label_the_person_gave_a_new_primary_is_checked_against_the_seat() {
        let d = home("primary-named");
        land(&d, Mode::First, Seat::Seller, "工作室", true, Source::Words(PHRASE), PIN, None, None, 900).unwrap();
        let read_now = || {
            let mut open = Session::locked(&d);
            open.unlock(PIN).unwrap();
            vault::read(&d).unwrap()
        };
        let before = read_now();
        let mut s = Session::locked(&d);
        s.unlock(PIN).unwrap();
        let e = accounts::new_primary(&mut s, Seat::Seller, "工作室", true, None, PIN, 902).unwrap_err();
        assert_eq!(e.name(), "IDENTITY_NAME_TAKEN");
        assert_eq!(read_now(), before, "refused: nothing written");
        accounts::new_primary(&mut s, Seat::Seller, "工作室", false, None, PIN, 903).expect("the product's label repeats by design");
    }

    #[test]
    fn a_new_primary_keeps_the_other_keys_and_the_passcode() {
        let d = home("new-primary");
        land(&d, Mode::First, Seat::Seller, "主钥", false, Source::Words(PHRASE), PIN, None, None, 900).unwrap();
        let second = words::fresh().unwrap();
        let mut open = Session::locked(&d);
        open.unlock(PIN).unwrap();
        land(&d, Mode::Seat, Seat::Buyer, "买家钥", false, Source::Words(&second), "", Some(&open), None, 901).unwrap();
        let (address, words, trouble) = accounts::new_primary(&mut open, Seat::Seller, "新主钥", true, None, PIN, 902).unwrap();
        assert!(trouble.is_empty(), "{trouble:?}");
        let words = words.expect("words made here are handed back");
        drop(open);
        let mut open = Session::locked(&d);
        open.unlock(PIN).expect("the passcode is the one it was");
        let v = vault::read(&d).unwrap();
        assert_eq!(v.identities.len(), 6, "其他钥一律保留(每个助记词身份占两席)");
        assert!(accounts::find(&v, &address).unwrap().primary);
        let old = accounts::find(&v, SELLER).unwrap();
        assert!(!old.primary, "the former primary is secondary now");
        assert_eq!(old.label, "主钥", "under its own label");
        let g = crate::store::read_global(&d).unwrap();
        assert!(g.seller_ready && g.buyer_ready, "两席就绪不变");
        assert_eq!(accounts::active(&d, Seat::Seller).unwrap().as_deref(), Some(address.as_str()), "the new identity is current, as the family's add leaves it");
        drop(open);
        vault::recover(&d, &words, PIN2, PIN2).expect("the new primary's words recover the vault");
    }

    #[test]
    fn a_bad_payout_is_refused_before_anything_lands() {
        let d = home("payout");
        let e = land(&d, Mode::First, Seat::Seller, "主钥", false, Source::Words(PHRASE), PIN, None, Some("0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAEd"), 900)
        .unwrap_err();
        assert_eq!(e.name(), "E_VAULT_ADDRESS");
        assert!(!vault::exists(&d), "错了就一个字节也不落:盘上不该有半个家");
    }

    #[test]
    fn a_new_identitys_network_and_test_mode_are_laid_on_every_seat_of_its_row() {
        let d = home("found-row");
        land(&d, Mode::First, Seat::Seller, "主钥", false, Source::Words(PHRASE), PIN, None, None, 900).unwrap();
        let mut open = Session::locked(&d);
        open.unlock(PIN).unwrap();
        let (row, _) = crate::records::seat_of(SELLER).unwrap();
        let buyer = row.address(crate::vault::role_of(Seat::Buyer)).unwrap().hex();
        let sepolia = eravon_literals::constants::NETWORK_SEPOLIA.chain_id;
        found_row(&d, &buyer, crate::chains::Ground::On(sepolia), true, None).unwrap();
        for a in [SELLER.to_string(), buyer.clone()] {
            let h = crate::store::home_settings(&d, &a).unwrap().expect("the seat's home");
            assert!(h.testing && crate::chains::home_chain(&h) == sepolia, "victim: a test-mode phone identity whose other seat is listed on the main network: {a} {:?}", h.chains.iter().map(|c| c.chain_id).collect::<Vec<_>>());
        }
        let main = eravon_literals::constants::default_network().chain_id;
        found_row(&d, SELLER, crate::chains::Ground::On(main), false, None).unwrap();
        for a in [SELLER.to_string(), buyer] {
            let h = crate::store::home_settings(&d, &a).unwrap().expect("the seat's home");
            assert!(!h.testing && crate::chains::home_chain(&h) == main, "out of test mode on both seats alike: {a}");
        }
    }

    #[test]
    fn a_key_landed_without_a_chain_stands_on_the_factory_set_or_on_the_test_set_in_test_mode_and_takes_the_defaults() {
        let d = home("land-key");
        land(&d, Mode::First, Seat::Seller, "主钥", false, Source::Words(PHRASE), PIN, None, None, 900).unwrap();
        let mut open = Session::locked(&d);
        open.unlock(PIN).unwrap();
        let st = store::open_write(&d, WRITER, 901).unwrap();
        let (plain, _) = crate::accounts::new_words(&open, Seat::Seller, "二号", 901).unwrap();
        let (b, then) = land_key(&st, &d, &plain, Landing { ground: crate::chains::Ground::Factory, testing: false, custom: None, defaults: true }, 901);
        assert!(b.own.is_ok() && then.is_ok());
        let h = crate::store::home_settings(&d, &plain).unwrap().expect("a home");
        assert_eq!((h.chains.iter().map(|c| c.chain_id).collect::<Vec<_>>(), h.testing), (vec![1, 10, 8453], false), "victim: a key added from the command line standing on another set than the window's");
        assert!(payout::own(&d, &plain).unwrap(), "victim: a key added from the command line whose payout default differs from the window's");
        let (row, _) = crate::records::seat_of(&plain).unwrap();
        assert!(crate::firstseat::of(&d, &row.id).unwrap().is_some(), "the first seat is kept for every key landed");
        let (test, _) = crate::accounts::new_words(&open, Seat::Seller, "三号", 902).unwrap();
        land_key(&st, &d, &test, Landing { ground: crate::chains::Ground::Factory, testing: true, custom: None, defaults: false }, 902).1.unwrap();
        let h = crate::store::home_settings(&d, &test).unwrap().expect("a home");
        assert_eq!((h.chains.iter().map(|c| c.chain_id).collect::<Vec<_>>(), h.testing), (vec![11_155_111, 11_155_420, 84_532], true));
        assert!(!payout::own(&d, &test).unwrap(), "no defaults asked, none laid");
        let (on, _) = crate::accounts::new_words(&open, Seat::Seller, "四号", 903).unwrap();
        land_key(&st, &d, &on, Landing { ground: crate::chains::Ground::On(1), testing: false, custom: None, defaults: false }, 903).1.unwrap();
        let h = crate::store::home_settings(&d, &on).unwrap().expect("a home");
        assert_eq!(h.chains.iter().map(|c| c.chain_id).collect::<Vec<_>>(), vec![1], "a chain asked: that chain alone");
    }

    #[test]
    fn a_key_born_before_the_network_is_chosen_holds_no_chain_until_the_choice_lays_that_one_alone() {
        let d = home("unplaced");
        land(&d, Mode::First, Seat::Seller, "主钥", false, Source::Words(PHRASE), PIN, None, None, 900).unwrap();
        let mut open = Session::locked(&d);
        open.unlock(PIN).unwrap();
        let st = store::open_write(&d, WRITER, 901).unwrap();
        let ids = |a: &str| crate::store::home_settings(&d, a).unwrap().expect("a home").chains.iter().map(|c| c.chain_id).collect::<Vec<_>>();
        let (custom, _) = crate::accounts::new_words(&open, Seat::Seller, "自定义链", 901).unwrap();
        born_unplaced(&st, &d, &custom, 901).unwrap();
        assert!(ids(&custom).is_empty(), "victim: one who will choose his own chain, whose list already holds the factory chains and is read on them");
        let (row, _) = crate::records::seat_of(&custom).unwrap();
        assert!(crate::firstseat::of(&d, &row.id).unwrap().is_some(), "the first seat is kept for a key born unplaced");
        for other in row.seats().into_iter().filter_map(|r| row.address(r)).map(|a| a.hex()) {
            assert!(ids(&other).is_empty(), "victim: one who opens another seat of the key before choosing a network and finds a chain laid there");
        }
        let own = eravon_seal::ground::Chain { chain_id: 777_001, ..crate::chains::factory(&eravon_literals::constants::default_network()) };
        crate::store::change_home(&d, &custom, |h| {
            crate::chains::only(h, own.clone());
            h.testing = false;
        })
        .unwrap();
        assert_eq!(ids(&custom), vec![777_001], "the custom chain chosen in the wizard is the list, nothing laid before it");
        let (picked, _) = crate::accounts::new_words(&open, Seat::Seller, "测试网", 902).unwrap();
        born_unplaced(&st, &d, &picked, 902).unwrap();
        assert!(ids(&picked).is_empty());
        let sepolia = eravon_literals::constants::NETWORK_SEPOLIA.chain_id;
        found_row(&d, &picked, crate::chains::Ground::On(sepolia), false, None).unwrap();
        assert_eq!(ids(&picked), vec![sepolia], "the network step lays the chain it chose and no other");
    }
}
