use eravon_chain::endpoints::Table;
use eravon_chain::transport::Auto;
use eravon_store::settings;
use eravon_vault::store::{self, Store};
use eravon_store::vault::Seat;
use eravon_vault::vault::Vault;

use crate::fault::{Fault, R};
use crate::seam;
use eravon_vault as h2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opened {
    Open,
    Failed(Fault),
    Closed,
}

pub struct Ctx {
    _reads: Option<eravon_chain::action::Opened>,
    pub data: String,
    pub now: u64,
    pub writer: String,
    pub seat: Seat,
    pub sess: std::cell::RefCell<h2::session::Session>,
    pub unlock_err: std::cell::RefCell<Option<Fault>>,
    pub chain: u64,
    pub nodes_on: u64,
    pub asked: Option<u64>,
    pub chains: Vec<u64>,
    pub trade: Vec<u64>,
}

std::thread_local! {
    static SIGNS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static ALONE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub fn opened_alone() -> bool {
    ALONE.with(std::cell::Cell::get)
}

pub const E_CREDENTIAL_DESKTOP_HOLDS: &str = "E_CREDENTIAL_DESKTOP_HOLDS";

pub fn desktop_holds(v: &eravon_literals::json::Out) -> Option<Fault> {
    use eravon_literals::json::Out;
    let Out::O(m) = v else { return None };
    let said = |k: &str| m.iter().find(|(n, _)| *n == k).and_then(|(_, x)| match x {
        Out::S(s) => Some(s.as_str()),
        _ => None,
    });
    let locked = said("downToken").or(said("token")) == Some("E_STORE_LOCKED");
    (opened_alone() && locked).then(|| Fault::Down {
        layer: "desk",
        token: E_CREDENTIAL_DESKTOP_HOLDS.to_string(),
        why: crate::out::Said::Words(
            "桌面开着并握着这一家的笔,经程序钥的命令行写不成:先退出桌面再写,或在桌面上关掉「经凭据操作」后加 --desktop 经桌面写",
            "The desktop is open and holds this data root, so a write through a program key cannot be made: quit the desktop first, or turn \"With a credential\" off on the desktop and write through it with --desktop",
        )
        .text()
        .to_string(),
    })
}

pub fn run_signs(signs: bool) {
    SIGNS.with(|s| s.set(signs));
}

pub const E_QUEUE_ONLY: &str = "E_CLI_QUEUE_ONLY";

pub fn anchor_live(m: &eravon_vault::machine::Machine) -> bool {
    m.cli_path() == eravon_vault::machine::CliPath::Desktop
}

pub fn anchor_now(m: &eravon_vault::machine::Machine) -> eravon_seal::machine::CliAnchor {
    if anchor_live(m) { m.cli_anchor } else { eravon_seal::machine::CliAnchor::Send }
}

fn held_for_desktop() -> Option<Fault> {
    if !SIGNS.with(std::cell::Cell::get) || crate::deskwire::lent() {
        return None;
    }
    let cell = anchor_now(&eravon_vault::machine::read().ok()?);
    match eravon_seal::machine::turn(cell, 1) {
        eravon_seal::machine::Turn::Leave => Some(Fault::Down {
            layer: "desk",
            token: E_QUEUE_ONLY.to_string(),
            why: crate::out::Said::Words(
                "桌面的「命令行上链」是仅加入队列:不经桌面一笔也不签不发;请加 --desktop <数据夹> 交给桌面,在卡上同意后签发",
                "The desktop's command-line send is queue only: nothing is signed or sent without the desktop; add --desktop <folder> to hand it there and approve it on the card",
            )
            .text()
            .to_string(),
        }),
        _ => None,
    }
}

pub fn open_ctx(data: String, now: u64, writer: String, seat: Seat, passcode: Option<&str>) -> Ctx {
    if let Some(s) = crate::deskwire::lent_session(&data) {
        return Ctx { _reads: None, data, now, writer, seat, sess: std::cell::RefCell::new(s), unlock_err: std::cell::RefCell::new(None), chain: DEFAULT_CHAIN, nodes_on: DEFAULT_CHAIN, asked: None, chains: Vec::new(), trade: Vec::new() };
    }
    let reads = eravon_chain::action::open(eravon_chain::action::keeper());
    eravon_scan::floor::seed_here();
    let mut s = h2::session::Session::locked(&data);
    let unlock_err = match passcode {
        Some(p) => {
            let e = s.unlock(p).err().map(down);
            if e.is_none() {
                keep_reads_sealed(&data);
            }
            e
        }
        None if machine_of(&data).is_ok_and(|m| crate::desk::writes_alone(&m)) => {
            let e = open_session(&mut s, now).err();
            if e.is_none() {
                keep_reads_sealed(&data);
                ALONE.with(|a| a.set(true));
            }
            e
        }
        None if crate::sealed::by_credential(now, |_, pass| Ok::<bool, eravon_seal::Trouble>(pass.is_some())).unwrap_or(false) => {
            let at = machine_of(&data).map_or_else(|e| crate::sealed::unfound(&e), |m| m.display().to_string());
            crate::named::credential(&eravon_seal::Trouble::new(eravon_seal::Code::CredentialMissing, at))
        }
        None => None,
    };
    if s.is_open()
        && let Some(f) = held_for_desktop()
    {
        crate::out::emit(crate::verbwire::answer_of(&crate::answer::refuse(&f)));
    }
    Ctx { _reads: Some(reads), data, now, writer, seat, sess: std::cell::RefCell::new(s), unlock_err: std::cell::RefCell::new(unlock_err), chain: DEFAULT_CHAIN, nodes_on: DEFAULT_CHAIN, asked: None, chains: Vec::new(), trade: Vec::new() }
}

pub fn session_ctx(data: String, now: u64, writer: String, seat: Seat, session: h2::session::Session) -> Ctx {
    Ctx { _reads: None, data, now, writer, seat, sess: std::cell::RefCell::new(session), unlock_err: std::cell::RefCell::new(None), chain: DEFAULT_CHAIN, nodes_on: DEFAULT_CHAIN, asked: None, chains: Vec::new(), trade: Vec::new() }
}

const DEFAULT_CHAIN: u64 = eravon_literals::constants::default_network().chain_id;

impl Ctx {
    pub fn read(&self) -> R<Store> {
        Ok(store::open_read(&self.data)?)
    }

    pub fn write(&self) -> R<Store> {
        Ok(store::open_write(&self.data, &self.writer, self.now)?)
    }

    pub fn vault(&self) -> R<Vault> {
        h2::vault::read(&self.data).map_err(down)
    }

    pub fn active(&self) -> R<String> {
        let a = h2::accounts::active(&self.data, self.seat).map_err(down)?;
        a.ok_or_else(|| {
            Fault::State(format!("{} 这一席还没有当前钥:先跑 vault-init", self.seat.word()))
        })
    }

    pub fn who(&self, given: Option<&str>) -> R<String> {
        match given {
            Some(a) => Ok(a.to_string()),
            None => self.active(),
        }
    }

    pub fn identity(&self, addr: &str) -> R<settings::Identity> {
        Ok(eravon_vault::store::read_identity(&self.data, addr)?)
    }

    pub fn endpoints(&self, addr: &str) -> R<Vec<String>> {
        Ok(eravon_vault::store::endpoints(&self.data, addr, self.nodes_on)?)
    }

    pub fn facts(&self, addr: &str) -> R<eravon_literals::constants::Facts> {
        Ok(eravon_vault::store::reach(&self.data, addr, self.nodes_on)?.1)
    }

    pub fn settle_chain(&mut self, asked: Option<u64>, own: bool, who: Option<&str>) {
        let set = who.and_then(|w| store::home_settings(&self.data, w).ok().flatten());
        let home = set.as_ref().map_or(DEFAULT_CHAIN, eravon_vault::chains::home_chain);
        self.chains = set.as_ref().map(eravon_vault::chains::all_chains).unwrap_or_default();
        self.trade = set.as_ref().map(eravon_vault::chains::trade_chains).unwrap_or_default();
        self.asked = asked;
        self.chain = asked.unwrap_or(home);
        self.nodes_on = asked.filter(|c| !own && (self.chains.contains(c) || eravon_literals::constants::network_of(*c).is_some())).unwrap_or(home);
    }

    pub fn stand_on(&mut self, chain: u64) {
        self.chain = chain;
        self.nodes_on = chain;
    }

    pub fn beside(&self, chain: u64) -> Option<Ctx> {
        Some(Ctx {
            _reads: None,
            data: self.data.clone(),
            now: self.now,
            writer: self.writer.clone(),
            seat: self.seat,
            sess: std::cell::RefCell::new(self.sess.borrow().fork().ok()?),
            unlock_err: std::cell::RefCell::new(self.unlock_err.borrow().clone()),
            chain,
            nodes_on: chain,
            asked: self.asked,
            chains: self.chains.clone(),
            trade: self.trade.clone(),
        })
    }

    pub fn opened(&self) -> Opened {
        if let Some(e) = self.unlock_err.borrow().as_ref() {
            return Opened::Failed(e.clone());
        }
        if self.sess.borrow().is_open() { Opened::Open } else { Opened::Closed }
    }

    pub fn session(&self, _passcode: Option<&str>) -> R<std::cell::Ref<'_, h2::session::Session>> {
        if let Some(e) = self.unlock_err.borrow().as_ref() {
            return Err(e.clone());
        }
        Ok(self.sess.borrow())
    }

    pub fn open_now(&self, passcode: &str) -> R<()> {
        self.sess.borrow_mut().unlock(passcode).map_err(down)?;
        *self.unlock_err.borrow_mut() = None;
        keep_reads_sealed(&self.data);
        Ok(())
    }

    pub fn session_mut(&self) -> R<std::cell::RefMut<'_, h2::session::Session>> {
        if let Some(e) = self.unlock_err.borrow().as_ref() {
            return Err(e.clone());
        }
        Ok(self.sess.borrow_mut())
    }

    pub fn why_locked(&self, e: Fault) -> Fault {
        match (&e, self.unlock_err.borrow().as_ref()) {
            (Fault::Down { token, .. }, Some(u)) if token == "E_VAULT_LOCKED" => u.clone(),
            _ => e,
        }
    }

    pub fn key(&self, addr: &str, passcode: Option<&str>) -> R<[u8; 32]> {
        let s = self.session(passcode)?;
        let k = s.key_for(addr).map_err(down);
        k
    }
}

pub fn words_asked(f: &crate::shared::Flags) -> R<(Option<String>, Option<String>)> {
    match (f.opt("--phrase"), f.opt("--mnemonic-out")) {
        (Some(_), Some(_)) => Err(Fault::Arg("--phrase 与 --mnemonic-out 只给一个".into())),
        (None, None) => Err(Fault::Arg("要 --phrase(十二个词),或用 --mnemonic-out 给一个档名,新生成的十二个词写进那一档".into())),
        (Some(p), None) => Ok((Some(p), None)),
        (None, Some(out)) => {
            let at = std::path::Path::new(&out);
            if !at.is_absolute() {
                return Err(Fault::Arg(format!("--mnemonic-out 要从根目录写起的完整路径(给了 {} 字节)", out.len())));
            }
            if std::fs::symlink_metadata(at).is_ok() {
                return Err(Fault::Exists(out));
            }
            Ok((None, Some(out)))
        }
    }
}

pub fn words_out(at: &str, phrase: &str) -> R<()> {
    use std::io::Write;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    let mut file = o.open(at).map_err(|e| Fault::Io(format!("{at}:{e}")))?;
    file.write_all(format!("{phrase}\n").as_bytes()).and_then(|()| file.sync_all()).map_err(|e| Fault::Io(format!("{at}:{e}")))
}

pub fn machine_of(data: &str) -> Result<std::path::PathBuf, eravon_os::machine::Unread> {
    crate::desk::machine_of(std::path::Path::new(data))
}

fn keep_reads_sealed(data: &str) {
    if crate::deskwire::lent() {
        return;
    }
    if let Ok(m) = machine_of(data) {
        eravon_chain::action::keep_in(std::sync::Arc::new(eravon_send::checked::Logs(eravon_send::checked::Sealed(m.clone()))));
        eravon_scan::judged::keep_in(Some(std::sync::Arc::new(eravon_send::checked::Sealed(m))));
    }
}

pub fn keep_bare_reads(data: &str) {
    if crate::deskwire::lent() {
        return;
    }
    eravon_scan::bare::keep_reads_in(machine_of(data).ok());
}

pub fn down(e: h2::vfault::Fault) -> Fault {
    match e {
        h2::vfault::Fault::Rule(rule) => Fault::Rule { rule, why: e.detail() },
        _ => Fault::Down { layer: "H2", token: e.name().to_string(), why: e.detail() },
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Inline,
    File,
    Identity,
    Factory,
}

impl Source {
    pub const fn word(self) -> &'static str {
        match self {
            Source::Inline => "inline",
            Source::File => "file",
            Source::Identity => "identity",
            Source::Factory => "factory",
        }
    }
}

pub const FILE_BOUND: u64 = 16 * 1024 * 1024;

pub fn landing_of(data: &str, was: Option<&str>, asked: Option<u64>, test: Option<bool>) -> Result<h2::onboard::Landing, (&'static str, String)> {
    use h2::onboard::Unlanded;
    h2::onboard::landing_of(data, was, asked, test).map_err(|u| match u {
        Unlanded::OutsideTestSet(c) => (crate::deskops::chain::E_TEST_MODE_FIXED, format!("测试模式的家只建在预置的测试网上,链 {c} 不是预置的测试网")),
        Unlanded::Wallet(c) => (crate::deskops::chain::E_WALLET_CHAIN, format!("链 {c} 是钱包链,不能单独建家")),
        Unlanded::Unknown(c) => (crate::deskops::network::NETWORK_UNKNOWN, format!("链 {c} 既不是已知的网,也不在这个家")),
    })
}

pub fn birth_on(data: &str, asked: Option<u64>) -> R<h2::chains::Ground> {
    landing_of(data, None, asked, Some(false)).map(|l| l.ground).map_err(|(name, why)| Fault::Named { name, why })
}

pub fn test_flag(f: &crate::shared::Flags) -> R<Option<bool>> {
    match f.one("--test-mode") {
        None => Ok(None),
        Some("on") => Ok(Some(true)),
        Some("off") => Ok(Some(false)),
        Some(v) => Err(Fault::Arg(format!("--test-mode 只收 on 或 off,给的是 {v:?}"))),
    }
}

pub fn landing_on(c: &Ctx, f: &crate::shared::Flags, was: Option<&str>, asked: Option<u64>) -> R<h2::onboard::Landing> {
    landing_of(&c.data, was, asked, test_flag(f)?).map_err(|(name, why)| Fault::Named { name, why })
}

pub fn landing(c: &Ctx, f: &crate::shared::Flags, was: Option<&str>) -> R<h2::onboard::Landing> {
    landing_on(c, f, was, c.asked)
}

pub fn read_bounded(path: &str) -> R<Vec<u8>> {
    let m = std::fs::metadata(path).map_err(|e| Fault::Io(format!("看不到 {path}:{e}")))?;
    if m.len() > FILE_BOUND {
        return Err(Fault::Io(format!("{path} 有 {} 字节,过了一读的界 {FILE_BOUND}", m.len())));
    }
    std::fs::read(path).map_err(|e| Fault::Io(format!("读不动 {path}:{e}")))
}

pub fn table(
    chain: u64,
    pinned: Option<u64>,
    inline: &[String],
    file: Option<&str>,
    nodes: Option<&[String]>,
) -> R<(Table, Source)> {
    if !inline.is_empty() {
        return Ok((Table::new(chain, inline.to_vec())?, Source::Inline));
    }
    if let Some(p) = file {
        return Ok((Table::open(chain, &read_bounded(p)?)?, Source::File));
    }
    match nodes {
        Some(n) if !n.is_empty() => {
            Ok((Table::new(chain, n.to_vec())?, Source::Identity))
        }
        _ => Err(Fault::State(match pinned {
            Some(c) => format!("没有端点表:这一趟照 --chain {c} 跑,身份设置里没有这条网的节点;给这条网配节点(settings-endpoints --chain {c}),或用 --endpoint、--table 给"),
            None => "没有端点表:用 --endpoint 逐个给、--table 给一份档,或先把端点写进身份设置".into(),
        })),
    }
}

pub fn transport(pem: Option<&str>, proxy: Option<&str>, by_home: bool) -> R<Auto> {
    if by_home {
        eravon_chain::rest::hold_keys(machine_rest_keys());
    }
    let mut way = None;
    match proxy {
        Some(p) if windowed() => way = Some(eravon_chain::transport::choice_of(p)?),
        None if windowed() => {}
        Some(p) => {
            eravon_chain::rpc::follow_the_terminal();
            eravon_chain::transport::set_way(eravon_chain::transport::choice_of(p)?);
        }
        None if by_home => machine_route(),
        None => eravon_chain::rpc::follow_the_terminal(),
    }
    let t = match pem {
        Some(p) => Auto::with_pem_roots(&read_bounded(p)?)?,
        None => Auto::web_roots()?,
    };
    Ok(t.by(way))
}

static WINDOWED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn in_the_window() {
    WINDOWED.store(true, std::sync::atomic::Ordering::SeqCst);
}

fn windowed() -> bool {
    WINDOWED.load(std::sync::atomic::Ordering::SeqCst)
}

fn machine_route() {
    eravon_send::node::take_machine_route(machine_proxy().as_deref())
}


pub fn machine_proxy() -> Option<String> {
    eravon_vault::machine::read_face().ok().filter(|m| m.held()).and_then(|m| m.proxy)
}

pub fn machine_rest_keys() -> Vec<(String, String)> {
    eravon_vault::machine::rest_keys_now()
}

pub fn logic(given: Option<&str>) -> String {
    given.map(str::to_string).unwrap_or_else(|| eravon_literals::constants::STANDARD_TABLE.logic.to_string())
}

pub fn seat_of(word: &str) -> R<Seat> {
    match word {
        seam::SEAT_SELLER => Ok(Seat::Seller),
        seam::SEAT_BUYER => Ok(Seat::Buyer),
        _ => Err(Fault::Arg(format!("席只有 seller 与 buyer 两种,给的是 {word:?}"))),
    }
}

pub fn or_missing<T: Default>(r: R<T>) -> R<T> {
    match r {
        Ok(v) => Ok(v),
        Err(Fault::Down { layer: "A5", token, .. }) if token == "E_STORE_MISSING" => {
            Ok(T::default())
        }
        Err(e) => Err(e),
    }
}

pub const SEND_STEPS: [&str; 5] =
    ["nonce", "gas", "assemble", "sign", "send"];

#[derive(Default)]
pub struct After {
    trouble: Vec<String>,
}

impl After {
    pub fn note<T>(&mut self, r: R<T>) -> Option<T> {
        r.map_err(|e| self.trouble.push(format!("{}:{}", e.name(), e.detail()))).ok()
    }

    pub fn said(&mut self, line: String) {
        self.trouble.push(line);
    }

    pub fn land(&mut self, s: &eravon_vault::store::Store, data: &str, addr: &str, l: h2::onboard::Landing, now: u64) -> Vec<(&'static str, eravon_literals::json::Out)> {
        let (b, then) = h2::onboard::land_key(s, data, addr, l, now);
        for o in b.others {
            self.note(o.map_err(down));
        }
        self.note(then.map_err(down));
        self.born_of(b.own)
    }

    pub fn born_of(&mut self, got: Result<h2::onboard::Born, h2::vfault::Fault>) -> Vec<(&'static str, eravon_literals::json::Out)> {
        use eravon_literals::json::Out;
        match self.note(got.map_err(down)) {
            Some(b) => vec![("endpoints", Out::N(b.endpoints as u64)), ("endpointsFrom", Out::S(b.from.into()))],
            None => vec![("endpoints", Out::N(0)), ("endpointsFrom", Out::S(String::new()))],
        }
    }

    pub fn rows(self) -> Vec<(&'static str, eravon_literals::json::Out)> {
        use eravon_literals::json::Out;
        if self.trouble.is_empty() {
            Vec::new()
        } else {
            vec![("trouble", Out::A(self.trouble.into_iter().map(Out::S).collect()))]
        }
    }
}

pub fn open_session(s: &mut eravon_vault::session::Session, now: u64) -> Result<(), crate::fault::Fault> {
    let refused = |t: eravon_seal::Trouble| crate::named::credential(&t).unwrap_or_else(|| crate::home::down(eravon_vault::vfault::Fault::from(eravon_vault::fault::Fault::from(t))));
    let u = crate::sealed::unlocked(now, std::path::Path::new(s.data())).map_err(refused)?;
    if u.account != eravon_vault::places::key_account() {
        let at: std::path::PathBuf = machine_of(s.data()).unwrap_or_default();
        return Err(refused(eravon_seal::Trouble::new(eravon_seal::Code::CredentialShape, eravon_seal::credential::path(&at, &u.account).display().to_string())));
    }
    s.opened().map_err(crate::home::down)
}

pub fn store_refused(f: &eravon_store::fault::Fault) -> crate::out::Answer {
    let e = crate::deskops::No::store(f.clone()).fault();
    crate::deskwire::answered(String::from_utf8_lossy(&eravon_literals::json::write(&crate::answer::refuse(&e))).into_owned())
}

pub fn this_machines(home: &std::path::Path, machine: &std::path::Path) -> Result<(), eravon_store::fault::Fault> {
    use eravon_store::fault::Fault;
    eravon_store::writer::machine_at(Some(machine.to_path_buf()));
    let data = home.display().to_string();
    if let Some(f) = eravon_store::writer::mark_trouble(&data) {
        return Err(Fault::OtherMachine(format!("写者标读不懂:{};标原样留着,要在这台机器写,先改由本机写", f.detail())));
    }
    match eravon_store::writer::other_machine(&data)? {
        Some(m) => Err(Fault::OtherMachine(format!("这一家由另一台机器在写(那台机器的标 {m});要在这台机器写,先改由本机写"))),
        None => Ok(()),
    }
}

#[cfg(test)]
mod birth_tests {
    use super::h2;

    #[test]
    fn a_home_born_on_a_wallet_chain_is_named_the_same_at_every_door() {
        let data = std::env::temp_dir().join(format!("eravon-birth-{}", std::process::id())).display().to_string();
        let ground = |asked: Option<u64>, test: Option<bool>| super::landing_of(&data, None, asked, test).map(|l| (l.ground, l.testing)).map_err(|e| e.0);
        assert_eq!(ground(None, None), Ok((h2::chains::Ground::Factory, false)));
        assert_eq!(ground(Some(10), None), Ok((h2::chains::Ground::On(10), false)));
        assert_eq!(ground(Some(42_161), None), Err(crate::deskops::chain::E_WALLET_CHAIN), "victim: one told the file is damaged when he named a wallet chain");
        assert_eq!(ground(Some(8453), None), Ok((h2::chains::Ground::On(8453), false)), "Base is a trade chain");
        assert_eq!(ground(Some(5), None), Err(crate::deskops::network::NETWORK_UNKNOWN));
        assert_eq!(super::birth_on(&data, Some(42_161)).map_err(|f| f.name()), Err(crate::deskops::chain::E_WALLET_CHAIN));
        for n in eravon_literals::constants::PRESETS {
            assert_eq!(ground(Some(n.chain_id), Some(false)).is_ok(), n.kind.trades(), "{}: a home is born on a trade chain only", n.name);
        }
        assert_eq!(ground(Some(11_155_111), Some(true)), Ok((h2::chains::Ground::Factory, true)), "named in the test set, test mode lays the whole set");
        assert_eq!(ground(Some(11_155_420), Some(true)), Ok((h2::chains::Ground::Factory, true)));
        assert_eq!(ground(Some(10), Some(true)), Err(crate::deskops::chain::E_TEST_MODE_FIXED), "victim: one who asked for OP in test mode and was laid on Sepolia without a word");
        assert_eq!(ground(Some(11_155_420), Some(false)), Ok((h2::chains::Ground::On(11_155_420), false)), "named without test mode, OP Sepolia is a home of its own, as Sepolia is");
    }
}
