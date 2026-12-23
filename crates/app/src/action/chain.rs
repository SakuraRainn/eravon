use super::*;
use crate::fault::{Fault, Known};
use eravon_standard::present::{Contract, Lack, Presence, Verdict};
use eravon_vault::chains::{self as cs, Asked, Kept, Refused};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    Add,
    Test,
    Home,
}

#[derive(Clone, Debug)]
pub struct Checked {
    pub cells: Vec<String>,
    pub asked: Asked,
    pub presence: Presence,
    pub then: Then,
    pub former_on: Option<Vec<String>>,
    pub wallet: Option<eravon_cli::deskops::chain::WalletCheck>,
}

pub fn open_here(shell: &mut Shell, root: &str) -> Result<crate::lock::Mode, crate::fault::Fault> {
    super::home::open_home_at(shell, root, false)
}

pub fn cell_name(i: usize) -> &'static str {
    match i {
        cs::CELL_NAME => "name",
        cs::CELL_CHAIN => "chain",
        cs::CELL_FROM => "from-block",
        cs::CELL_NODES => "endpoint",
        cs::CELL_REST => "rest",
        cs::CELL_INDEXES => "log-index",
        cs::CELL_TOKEN => "token",
        i => Contract::ALL.get(i.wrapping_sub(cs::CELL_CONTRACTS)).map_or("cell", |c| c.word()),
    }
}

pub fn cell_label(i: usize) -> String {
    use crate::lang::{t, Key};
    match i {
        cs::CELL_NAME => t(Key::GoodsName).to_string(),
        cs::CELL_CHAIN => t(Key::SetChainId).to_string(),
        cs::CELL_FROM => t(Key::BasisFrom).to_string(),
        cs::CELL_NODES => t(Key::NetRpcTitle).to_string(),
        cs::CELL_REST => t(Key::NetRestTitle).to_string(),
        cs::CELL_INDEXES => t(Key::NetLogIndexTitle).to_string(),
        i => Contract::ALL.get(i.wrapping_sub(cs::CELL_CONTRACTS)).map_or_else(String::new, |c| t(label(*c)).to_string()),
    }
}

pub fn fault_of(r: &Refused) -> Fault {
    match r {
        Refused::Missing(v) => Fault::known(Known::FieldMissing, v.iter().map(|i| cell_name(*i)).collect::<Vec<_>>().join(" ")),
        Refused::Whole(i) => Fault::known(Known::SettingsShape, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::ChainCellWhole, &[&cell_label(*i)]))),
        Refused::Address(i) => Fault::known(Known::AddressShape, cell_name(*i).to_string()),
        Refused::Fixed(i) => Fault::known(Known::SettingsShape, crate::lang::both_of(|| crate::lang::filln(crate::lang::Key::ChainCellFixed, &[&cell_label(*i)]))),
        Refused::Node(u) | Refused::Index(u) => Fault::known(Known::SettingsShape, crate::lang::both_of(|| crate::chainx::address_said(u))),
        Refused::Rest(b) => Fault::known(Known::SettingsShape, b.clone()),
        Refused::TestMode => Fault::known(Known::TestModeFixed, String::new()),
        Refused::Listed(c) => Fault::known(Known::NetworkListed, c.to_string()),
        Refused::Preset(c) => Fault::known(Known::SettingsShape, crate::lang::both_of(|| preset_words(*c))),
    }
}

pub fn preset_words(chain: u64) -> String {
    let name = crate::house::coin::chain_name(chain, None);
    if eravon_literals::constants::network_of(chain).is_some_and(|n| n.kind.trades()) {
        crate::lang::filln(crate::lang::Key::ChainPresetTrade, &[&name])
    } else {
        crate::lang::filln(crate::lang::Key::ChainPresetWallet, &[&name])
    }
}

pub fn cell_of(r: &Refused) -> Option<usize> {
    match r {
        Refused::Missing(v) => v.first().copied(),
        Refused::Whole(i) | Refused::Address(i) | Refused::Fixed(i) => Some(*i),
        Refused::Node(_) => Some(cs::CELL_NODES),
        Refused::Rest(_) => Some(cs::CELL_REST),
        Refused::Index(_) => Some(cs::CELL_INDEXES),
        Refused::Listed(_) | Refused::Preset(_) => Some(cs::CELL_CHAIN),
        Refused::TestMode => None,
    }
}

pub(super) fn check_nodes(shell: &Shell, c: &eravon_seal::ground::Chain) -> Vec<String> {
    eravon_cli::deskops::chain::nodes_for(&shell.settings, c)
}

pub(super) fn check_chain(shell: &mut Shell, cells: &[String], then: Then) -> Result<Spawned, Fault> {
    if then != Then::Test {
        shell.may_save_settings()?;
    }
    let asked = cs::asked_of(cells).map_err(|r| fault_of(&r))?;
    match then {
        Then::Add => cs::may_add(&shell.settings, asked.chain.chain_id).map_err(|r| fault_of(&r))?,
        Then::Home => may_home(shell)?,
        Then::Test => {}
    }
    let nodes = check_nodes(shell, &asked.chain);
    let cells = cells.to_vec();
    shell.desk.chain_check = None;
    shell.desk.wallet_check = None;
    shell.desk.chain_saved = None;
    shell.desk.chain_last = None;
    let chain = asked.chain.chain_id;
    let token = asked.token.clone();
    let (data, me) = (shell.desk.data.clone(), shell.desk.addr.clone());
    let at = shell.desk.chain_at.clone();
    at.store(0, std::sync::atomic::Ordering::SeqCst);
    if asked.kind == cs::Kind::Wallet {
        if then == Then::Home {
            return Err(Fault::known(Known::SettingsShape, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::ErrEWALLETCHAIN).to_string())));
        }
        let coins = asked.coins.clone();
        let started = shell.house_spawn(Kind::ChainCheck, crate::house::desk::Site::Page, crate::house::flow::Ask::Act, move |_| {
            let wallet = eravon_cli::deskops::chain::wallet_check(chain, nodes, &coins, &|n| at.store(n, std::sync::atomic::Ordering::SeqCst));
            let presence = Presence { verdicts: Vec::new(), guild_lane: None, block_ms: wallet.block_ms, decimals: wallet.decimals() };
            crate::house::landed::Landed::ChainChecked(Box::new(Checked { cells, asked, presence, then, former_on: None, wallet: Some(wallet) }))
        });
        return Ok(if started { Spawned::Started } else { Spawned::InFlight });
    }
    let started = shell.house_spawn(Kind::ChainCheck, crate::house::desk::Site::Page, crate::house::flow::Ask::Act, move |_| {
        let presence = eravon_cli::deskops::chain::presence_each(chain, nodes.clone(), &token, &|n| at.store(n, std::sync::atomic::Ordering::SeqCst));
        let former_on = (then == Then::Add && !me.is_empty() && eravon_cli::deskops::chain::passed(&presence)).then(|| eravon_cli::vaultverbs::rotate::former_on_ask(&data, &me, chain, Some(&nodes)).ok()).flatten();
        crate::house::landed::Landed::ChainChecked(Box::new(Checked { cells, asked, presence, then, former_on, wallet: None }))
    });
    Ok(if started { Spawned::Started } else { Spawned::InFlight })
}

pub(super) fn fill_log_indexes(shell: &mut Shell) {
    if !shell.settings_writable() {
        return;
    }
    let mut next = shell.settings.clone();
    if eravon_vault::chains::fill_log_indexes(&mut next) {
        let _ = shell.commit_settings(|s| *s = next);
    }
}

pub fn may_home(shell: &Shell) -> Result<(), Fault> {
    shell.may_save_settings()
}

pub fn wallet_banner(lang: crate::house::i18n::Lang, w: &eravon_cli::deskops::chain::WalletCheck) -> Option<String> {
    use crate::house::i18n::{filln_in, get, Key};
    use eravon_cli::deskops::chain::WalletRow as R;
    Some(match w.first_failed()? {
        R::Chain => get(lang, Key::WcChainMismatch).0,
        R::Reach => get(lang, Key::ErrECHAINTRANSPORT).0,
        R::Agree => get(lang, Key::SetCoSingle).0,
        R::BaseFee => get(lang, Key::WcNoBaseFee).0,
        R::Coins => {
            let preset = eravon_literals::constants::network_of(w.chain);
            let named: Vec<String> = w
                .unread_coins()
                .iter()
                .map(|a| preset.and_then(|n| n.tokens.iter().find(|t| t.address.eq_ignore_ascii_case(a))).map_or_else(|| eravon_literals::units::short(a), |t| t.symbol.to_string()))
                .collect();
            filln_in(lang, Key::WcCoinsUnread, &[&named.join("\u{3001}")])
        }
    })
}

pub fn wallet_fault(w: &eravon_cli::deskops::chain::WalletCheck) -> Fault {
    use eravon_cli::deskops::chain::WalletRow as R;
    use crate::lang::{fill1, t, Key};
    let said = || wallet_banner(crate::house::i18n::current(), w).unwrap_or_else(|| t(Key::ErrECHAINTRANSPORT).to_string());
    match w.first_failed() {
        Some(R::Chain) => Fault::known(Known::ChainShape, crate::lang::both_of(|| format!("{} · {}", said(), fill1(Key::WcChainAnswered, &w.other.unwrap_or_default().to_string())))),
        Some(R::Reach | R::Agree) | None => Fault::known(Known::Unreachable, crate::lang::both_of(said)),
        Some(R::BaseFee | R::Coins) => Fault::known(Known::ChainShape, crate::lang::both_of(said)),
    }
}

fn wallet_checked(shell: &mut Shell, c: Checked, w: eravon_cli::deskops::chain::WalletCheck) {
    shell.desk.wallet_check = Some((c.cells.clone(), w.clone()));
    shell.desk.chain_last = Some((c.asked.chain.chain_id, c.presence.clone()));
    shell.desk.chain_saved = None;
    if !w.passed() {
        shell.faults.push(wallet_fault(&w));
        return;
    }
    if c.then != Then::Add {
        return;
    }
    let saved = add_wallet(shell, &c, &w);
    if let Err(f) = &saved {
        shell.faults.push(f.clone());
    }
    shell.desk.chain_saved = Some(saved.as_ref().map(|_| c.asked.chain.chain_id).map_err(|f| crate::house::said_fault(f)));
    if saved.is_ok() {
        shell.settings_written();
        shell.moved();
        shell.endpoints_landed();
        shell.chains_moved();
    }
}

fn add_wallet(shell: &mut Shell, c: &Checked, w: &eravon_cli::deskops::chain::WalletCheck) -> Result<(), Fault> {
    cs::may_add(&shell.settings, c.asked.chain.chain_id).map_err(|r| fault_of(&r))?;
    eravon_cli::deskops::tokens::put_rows(&shell.desk.data, crate::house::seam::WRITER, crate::house::desk::wall_now(), &eravon_cli::deskops::chain::wallet_token_rows(&c.asked, w)).map_err(|n| token_fault(&n))?;
    let (record, m) = (c.asked.chain.clone(), eravon_cli::deskops::chain::wallet_measured(w));
    shell.commit_settings(|s| cs::put(s, record, m))?;
    Ok(())
}

pub fn checked(shell: &mut Shell, mut c: Checked) {
    if let Some(w) = c.wallet.take() {
        wallet_checked(shell, c, w);
        return;
    }
    let judged = crate::chainpages::Judged { cells: c.cells.clone(), each: c.presence.verdicts.clone() };
    shell.desk.chain_check = Some(judged);
    shell.desk.chain_last = Some((c.asked.chain.chain_id, c.presence.clone()));
    shell.desk.chain_saved = None;
    if !eravon_cli::deskops::chain::passed(&c.presence) {
        shell.faults.push(said_fault(&c.presence.verdicts));
        return;
    }
    let saved = match c.then {
        Then::Test => return,
        Then::Add => add(shell, &c),
        Then::Home => home(shell, &c),
    };
    if let Err(f) = &saved {
        shell.faults.push(f.clone());
    }
    shell.desk.chain_saved = Some(saved.as_ref().map(|_| c.asked.chain.chain_id).map_err(|f| crate::house::said_fault(f)));
    if saved.is_ok() {
        shell.settings_written();
        shell.moved();
        shell.endpoints_landed();
        shell.chains_moved();
    }
}

fn token_fault(n: &eravon_cli::deskops::No) -> Fault {
    match Known::of_str(n.name.trim_start_matches("E_")) {
        Some(k) => Fault::known(k, n.detail()),
        None => Fault::unknown(format!("{} · {}", n.name, n.detail())),
    }
}

fn add(shell: &mut Shell, c: &Checked) -> Result<(), Fault> {
    cs::may_add(&shell.settings, c.asked.chain.chain_id).map_err(|r| fault_of(&r))?;
    if !shell.desk.addr.is_empty() {
        eravon_cli::deskops::chain::stamp_first(&shell.desk.data, crate::house::seam::WRITER, crate::house::desk::wall_now(), &shell.desk.addr).map_err(|n| token_fault(&n))?;
    }
    eravon_cli::deskops::tokens::put_rows(&shell.desk.data, crate::house::seam::WRITER, crate::house::desk::wall_now(), &eravon_cli::deskops::chain::token_rows(&c.asked, &c.presence)).map_err(|n| token_fault(&n))?;
    let (record, m) = (c.asked.chain.clone(), eravon_cli::deskops::chain::measured(&c.presence));
    shell.commit_settings(|s| cs::put(s, record, m))?;
    if let Some(held) = c.former_on.as_ref().filter(|_| !shell.desk.addr.is_empty()) {
        let _ = eravon_cli::vaultverbs::rotate::former_on_keep(&shell.desk.data, &shell.desk.addr, c.asked.chain.chain_id, held);
    }
    Ok(())
}

fn home(shell: &mut Shell, c: &Checked) -> Result<(), Fault> {
    may_home(shell)?;
    eravon_cli::deskops::tokens::put_rows(&shell.desk.data, crate::house::seam::WRITER, crate::house::desk::wall_now(), &eravon_cli::deskops::chain::token_rows(&c.asked, &c.presence)).map_err(|n| token_fault(&n))?;
    let record = eravon_seal::ground::Chain { standing: eravon_seal::ground::Standing::Earlier, ..c.asked.chain.clone() };
    let m = eravon_cli::deskops::chain::measured(&c.presence);
    shell.commit_settings(|s| {
        cs::only(s, record.clone());
        cs::settle_one(s, record.chain_id, m.clone());
        s.testing = false;
    })?;
    if !shell.desk.addr.is_empty() {
        let on = eravon_vault::chains::Ground::On(record.chain_id);
        eravon_vault::onboard::found_row(&shell.desk.data, &shell.desk.addr, on, false, Some((record, m)))?;
    }
    shell.desk.wiz_chain = Some(eravon_vault::chains::Ground::On(c.asked.chain.chain_id));
    shell.desk.wiz_test = false;
    Ok(())
}

pub fn said_fault(v: &[Verdict]) -> Fault {
    let (known, words) = said_of(v).unwrap_or((Known::ContractCheck, String::new()));
    Fault::known(known, words)
}

pub fn said_of(v: &[Verdict]) -> Option<(Known, String)> {
    use crate::chainx::Checked as C;
    let failed: Vec<&Verdict> = v.iter().filter(|x| !x.checked.passed()).collect();
    if failed.is_empty() {
        return None;
    }
    if failed.iter().all(|x| matches!(x.checked, C::Down(_) | C::OtherChain(_))) {
        let one = failed.iter().find(|x| matches!(x.checked, C::OtherChain(_))).unwrap_or(&failed[0]);
        return Some((Known::Unreachable, verdict_word(one).unwrap_or_default()));
    }
    let words: Vec<(String, String)> = failed.iter().filter_map(|x| verdict_word(x).map(|w| (crate::lang::t(label(x.contract)).to_string(), w))).collect();
    Some((Known::ContractCheck, crate::chainpages::said(&words).unwrap_or_default()))
}

pub fn label(c: Contract) -> crate::lang::Key {
    use crate::lang::Key;
    match c {
        Contract::Deployer => Key::ContractDeployer,
        Contract::Multicall => Key::ContractMulticall,
        Contract::Standard => Key::SetStandardContract,
        Contract::Panel => Key::ContractPanel,
        Contract::Verifier => Key::ContractVerifier,
        Contract::Board => Key::ContractBoard,
        Contract::Book => Key::ContractBook,
        Contract::Registry => Key::SetJudgeRegistry,
        Contract::Token => Key::ContractToken,
    }
}

fn served(said: &str) -> String {
    let n = said.split_once("节点在链 ").and_then(|(_, n)| n.split(|c: char| !c.is_ascii_digit()).next()).filter(|n| !n.is_empty());
    n.map(str::to_string).unwrap_or_else(|| said.to_string())
}

pub fn verdict_word(x: &Verdict) -> Option<String> {
    use crate::chainx::Checked as C;
    use crate::lang::{fill1, t, Key};
    Some(match (&x.checked, x.lack) {
        (C::Pass(_), _) => return None,
        (C::OtherChain(said), _) => fill1(Key::CheckOtherChain, &served(said)),
        (C::Down(_), _) => t(Key::CheckDown).to_string(),
        (C::NotPinned, _) => t(Key::CheckNotPinned).to_string(),
        (C::NoContract, Some(Lack::NotToken)) => t(Key::CheckNotToken).to_string(),
        (C::NoContract, Some(Lack::NoDecimals)) => t(Key::CheckNoDecimals).to_string(),
        (C::NoContract, _) => t(Key::CheckNoContract).to_string(),
    })
}

pub fn kept_word(k: Kept) -> Option<String> {
    use crate::lang::{fill1, t, Key};
    match k {
        Kept::Orders(n) => Some(fill1(Key::ChainKeptOrders, &n.to_string())),
        Kept::Selling(n) => Some(fill1(Key::ChainKeptSelling, &n.to_string())),
        Kept::Owed => Some(t(Key::ChainKeptOwed).to_string()),
        Kept::Unread => Some(t(Key::ChainKeptUnread).to_string()),
        Kept::Rotating => Some(t(Key::ChainKeptRotating).to_string()),
        Kept::Records => Some(t(Key::ChainKeptRecords).to_string()),
        Kept::Flowing => Some(t(Key::ChainKeptFlowing).to_string()),
        Kept::Approved => Some(t(Key::ChainKeptApproved).to_string()),
        Kept::Only => Some(t(Key::ChainKeptOnly).to_string()),
        Kept::TestMode => Some(t(Key::FaultWhatTestModeFixed).to_string()),
        Kept::NotAdded => None,
    }
}

pub fn removable(shell: &Shell, chain: u64) -> Result<(), Kept> {
    cs::removable(&shell.settings, chain, shell.desk.sh.here_on(&shell.desk.addr, chain), shell.desk.sh.left_on(chain))
}

pub(super) fn remove_chain(shell: &mut Shell, chain: &str) -> Result<u64, Fault> {
    shell.may_save_settings()?;
    let c = chain.trim().parse::<u64>().map_err(|_| fault_of(&Refused::Whole(cs::CELL_CHAIN)))?;
    if let Err(k) = cs::removable(&shell.settings, c, cs::here_on(&shell.desk.data, &shell.desk.addr, c), shell.desk.sh.left_on(c)) {
        return Err(match k {
            Kept::NotAdded => Fault::known(Known::ChainNotAdded, c.to_string()),
            Kept::TestMode => Fault::known(Known::TestModeFixed, c.to_string()),
            k => Fault::known(Known::ChainKept, crate::lang::both_of(|| format!("{} {}", k.word(), kept_word(k).unwrap_or_default()).trim().to_string())),
        });
    }
    eravon_cli::vaultverbs::rotate::chain_leaving(&shell.desk.data, &shell.desk.addr, c).map_err(|f| Fault::known(Known::ChainKept, f.detail()))?;
    let mut services: Vec<String> = Vec::new();
    shell.commit_settings(|s| services = cs::take_out(s, c))?;
    for service in services {
        super::rest::drop_unread_key(shell, &service)?;
    }
    shell.desk.sh.forget_chain(c);
    shell.settings_written();
    shell.moved();
    shell.chains_moved();
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sheet_cells_and_the_nine_kinds_stand_in_one_order() {
        assert_eq!((crate::chainpages::NAME, crate::chainpages::CHAIN, crate::chainpages::FROM, crate::chainpages::NODES, crate::chainpages::REST, crate::chainpages::INDEXES, crate::chainpages::CONTRACTS), (cs::CELL_NAME, cs::CELL_CHAIN, cs::CELL_FROM, cs::CELL_NODES, cs::CELL_REST, cs::CELL_INDEXES, cs::CELL_CONTRACTS));
        assert_eq!(cs::CELLS, cs::CELL_CONTRACTS + Contract::ALL.len());
        for (i, c) in Contract::ALL.iter().enumerate() {
            match c.at() {
                Some(at) => assert!(cs::fixed()[i].eq_ignore_ascii_case(at), "{} stands at cell {}", c.word(), cs::CELL_CONTRACTS + i),
                None => assert_eq!(cs::CELL_CONTRACTS + i, cs::CELL_TOKEN, "the token is the ninth cell"),
            }
        }
    }

    #[test]
    fn each_kind_is_said_by_its_own_word_and_a_down_chain_in_one_sentence() {
        use crate::chainx::Checked as C;
        let v = |c: Contract, checked: C, lack: Option<Lack>| Verdict { contract: c, at: String::new(), checked, lack };
        let all: Vec<Verdict> = Contract::ALL.iter().map(|c| v(*c, C::Pass(2), None)).collect();
        assert!(said_of(&all).is_none());
        let mut one = all.clone();
        one[5] = v(Contract::Board, C::NotPinned, Some(Lack::NotPinned));
        let (k, w) = said_of(&one).expect("one failed");
        assert_eq!(k, Known::ContractCheck);
        assert!(w.contains(crate::lang::t(crate::lang::Key::ContractBoard)) && w.contains(crate::lang::t(crate::lang::Key::CheckNotPinned)), "{w}");
        let mut coin = all.clone();
        coin[8] = v(Contract::Token, C::NoContract, Some(Lack::NotToken));
        assert!(said_of(&coin).expect("coin").1.contains(crate::lang::t(crate::lang::Key::CheckNotToken)));
        coin[8] = v(Contract::Token, C::NoContract, Some(Lack::NoDecimals));
        assert!(said_of(&coin).expect("coin").1.contains(crate::lang::t(crate::lang::Key::CheckNoDecimals)));
        let down: Vec<Verdict> = Contract::ALL.iter().map(|c| v(*c, C::Down(Vec::new()), Some(Lack::Down))).collect();
        assert_eq!(said_of(&down), Some((Known::Unreachable, crate::lang::t(crate::lang::Key::CheckDown).to_string())), "no node answers: one sentence");
        let mut other = down.clone();
        other[0] = v(Contract::Deployer, C::OtherChain("E_CHAIN_WRONG:节点在链 5,所选的网在链 10".into()), Some(Lack::OtherChain));
        assert_eq!(said_of(&other).map(|x| x.1), Some(crate::lang::fill1(crate::lang::Key::CheckOtherChain, "5")), "the chain the node answers is named");
    }
}
