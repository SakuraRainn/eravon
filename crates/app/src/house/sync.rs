use eravon_chain as a2;
use eravon_chain::endpoints::Table;
use eravon_chain::transport::Auto;

use crate::house::shell::{Shell, Sync, Toast};

#[derive(Clone, Debug)]
pub struct Tick {
    pub block: u64,
    pub chain_time: u64,
    pub agreement: &'static str,
    pub endpoints: usize,
    pub at: u64,
    pub pass: Option<Box<crate::house::refresh::Pass>>,
}

pub enum Endpoints {
    Unset,
    Unreadable(String, String),
    Bad(a2::fault::Fault),
    Ready(Table),
}

pub fn table(data: &str, addr: &str) -> Endpoints {
    table_on(data, addr, crate::house::coin::here(data, addr))
}

pub fn table_on(data: &str, addr: &str, chain: u64) -> Endpoints {
    let (nodes, facts) = match eravon_vault::store::reach(data, addr, chain) {
        Ok(n) => n,
        Err(e) => return Endpoints::Unreadable(e.name().to_string(), e.detail()),
    };
    if nodes.is_empty() {
        return Endpoints::Unset;
    }
    match Table::new(chain, nodes) {
        Ok(t) => Endpoints::Ready(t.with_facts(facts).with_kin(eravon_vault::store::kin(data, addr)).with_indexes(eravon_vault::store::indexes(data, addr))),
        Err(e) => Endpoints::Bad(e),
    }
}


pub fn mark_configured(sh: &mut Shell, chain: u64, n: usize) {
    let s = &mut sh.on_mut(chain).sync;
    s.configured = true;
    s.endpoints = n;
    if s.block.is_none() {
        s.table = crate::house::shell::Table::Unread;
    }
}

pub const ALL: Option<eravon_vault::chains::Kind> = None;
pub const TRADE: Option<eravon_vault::chains::Kind> = Some(eravon_vault::chains::Kind::Trade);

pub fn chains_of(data: &str, addr: &str, kind: Option<eravon_vault::chains::Kind>) -> Vec<u64> {
    match eravon_vault::store::home_settings(data, addr) {
        Ok(Some(h)) if !h.chains.is_empty() => eravon_vault::chains::of_kind(&h, kind),
        Ok(Some(_)) if unplaced(data, addr) => Vec::new(),
        _ => vec![crate::house::coin::here(data, addr)],
    }
}

fn unplaced(data: &str, addr: &str) -> bool {
    eravon_vault::store::written_settings(data, addr).ok().flatten().is_some_and(|h| h.chains.is_empty())
}

pub fn wallet_chains_of(data: &str, addr: &str) -> Vec<u64> {
    eravon_vault::store::home_settings(data, addr).ok().flatten().map(|h| eravon_vault::chains::wallet_chains(&h)).unwrap_or_default()
}

pub fn forget(sh: &mut Shell, data: &str, addr: &str, reads: bool, only: Option<u64>) {
    let chains = chains_of(data, addr, ALL);
    if only.is_none() {
        sh.chains_are(&chains);
    }
    for chain in chains.into_iter().filter(|c| only.is_none_or(|o| o == *c)) {
        forget_on(sh, data, addr, reads, chain);
    }
}

fn forget_on(sh: &mut Shell, data: &str, addr: &str, reads: bool, chain: u64) {
    let o = sh.on_mut(chain);
    o.sync.block = None;
    o.sync.chain_time = None;
    o.sync.agreement = None;
    o.sync.read_at = None;
    o.late = false;
    if !reads {
        o.sync.table = crate::house::shell::Table::Unread;
        return;
    }
    match table_on(data, addr, chain) {
        Endpoints::Ready(t) => mark_configured(sh, chain, t.len()),
        Endpoints::Bad(_) => mark_bad(sh, chain),
        Endpoints::Unreadable(..) => sh.on_mut(chain).sync = Sync { configured: false, table: crate::house::shell::Table::Unreadable, ..Sync::default() },
        Endpoints::Unset => sh.on_mut(chain).sync = Sync { configured: false, table: crate::house::shell::Table::Unset, ..Sync::default() },
    }
}

pub fn mark_bad(sh: &mut Shell, chain: u64) {
    let s = &mut sh.on_mut(chain).sync;
    s.configured = false;
    s.endpoints = 0;
    s.table = crate::house::shell::Table::Bad;
}

pub type Refresh = Option<(crate::house::refresh::Plan, Option<crate::house::book::Book>)>;

pub fn read(table: Table, refresh: Refresh) -> (Option<Tick>, Option<a2::fault::Fault>) {
    if let Some((plan, prior)) = refresh {
        let pass = crate::house::refresh::run(&table, plan, prior);
        return match (pass.tick.clone(), pass.failed.clone()) {
            (Some(mut tick), failed) => {
                tick.pass = Some(Box::new(pass));
                (Some(tick), failed)
            }
            (None, failed) => (None, failed),
        };
    }
    let t = match Auto::web_roots() {
        Ok(t) => t,
        Err(e) => return (None, Some(e)),
    };
    match a2::clock::now(&t, &table) {
        Ok((now, r)) => (
            Some(Tick {
                block: now.block,
                chain_time: now.timestamp,
                agreement: r.agreement.word(),
                endpoints: r.endpoints,
                at: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
                pass: None,
            }),
            None,
        ),
        Err(e) => (None, Some(e)),
    }
}

pub fn land(sh: &mut Shell, data: &str, chain: u64, name: &str, got: Option<Tick>, failed: Option<&a2::fault::Fault>) -> bool {
    let read = got.is_some();
    sh.on_mut(chain).late = false;
    if let Some(t) = got {
        head(sh, data, chain, t);
    }
    if let Some(e) = failed {
        self::failed(sh, chain, name, e);
        return false;
    }
    read
}

fn head(sh: &mut Shell, data: &str, chain: u64, t: Tick) {
    sh.on_mut(chain).sync = Sync {
        table: crate::house::shell::Table::Ready,
        configured: true,
        endpoints: t.endpoints,
        block: Some(t.block),
        chain_time: Some(t.chain_time),
        agreement: Some(t.agreement),
        read_at: Some(t.at),
    };
    if let Some(p) = t.pass {
        crate::house::refresh::land(sh, chain, data, *p);
    }
}

fn failed(sh: &mut Shell, chain: u64, name: &str, e: &a2::fault::Fault) {
    if matches!(e, a2::fault::Fault::WrongChain(_)) {
        let o = sh.on_mut(chain);
        o.sync = Sync { table: crate::house::shell::Table::WrongChain, configured: true, endpoints: o.sync.endpoints, ..Sync::default() };
    }
    sh.toast(fault_toast_on(e, name));
}

pub fn late(sh: &mut Shell, chain: u64, name: &str) {
    let o = sh.on_mut(chain);
    o.late = true;
    o.sync.table = crate::house::shell::Table::Unread;
    o.failed = Some(a2::fault::Fault::Unread(format!("链 {chain} 在时限里没读完")));
    sh.toast(Toast { tone: crate::house::seller::Tone::Bad, head: crate::fill!(crate::house::i18n::Key::SyncReadFailOn; name), next: crate::house::i18n::t(crate::house::i18n::Key::SyncNextLate), detail: None });
}

pub fn fault_toast_on(e: &a2::fault::Fault, name: &str) -> Toast {
    let mut t = fault_toast(e);
    if !name.is_empty() {
        t.head = crate::fill!(crate::house::i18n::Key::SyncReadFailOn; name);
    }
    t
}

pub fn fault_toast(e: &a2::fault::Fault) -> Toast {
    let head = match e {
        a2::fault::Fault::Execution(_) => execution_head(e),
        a2::fault::Fault::LogIndex(_) => crate::house::i18n::t(crate::house::i18n::Key::TokLogIndexUnread),
        _ => crate::house::i18n::t(crate::house::i18n::Key::SyncReadFail),
    };
    Toast { tone: crate::house::seller::Tone::Bad, head, next: next_step(e), detail: Some(format!("{} · {}", e.name(), e.detail())) }
}

fn execution_head(e: &a2::fault::Fault) -> String {
    use crate::house::i18n::{t, Key};
    match a2::fault::contract_of(e) {
        Some(a2::fault::Contract::Named(n)) => crate::fill!(Key::ToastContractRefused; contract_words(n)),
        Some(a2::fault::Contract::NoData) => t(Key::ContractNoReasonLine),
        None if a2::fault::reverted(e) => t(Key::ToastContractRefusedBare),
        None => t(Key::ToastNodeRefused),
    }
}

pub fn contract_words(name: &str) -> String {
    crate::house::i18n::contract::said(crate::lang::lang(), name).map_or_else(|| name.to_string(), str::to_string)
}


pub fn said_toast(s: &crate::house::seller::Said) -> Toast {
    match unfold(&s.name, &s.detail) {
        Some(f) => {
            let mut t = fault_toast(&f);
            if t.detail.is_some() {
                t.detail = Some(format!("{} · {}", s.name, s.detail));
            }
            t
        }
        None => Toast { tone: crate::house::seller::Tone::Bad, head: s.detail.clone(), next: String::new(), detail: Some(s.name.clone()) },
    }
}

pub fn chain_class(name: &str) -> Option<a2::fault::Fault> {
    let every = [
        a2::fault::Fault::Transport(String::new()),
        a2::fault::Fault::Endpoint(String::new()),
        a2::fault::Fault::Execution(String::new()),
        a2::fault::Fault::Disagree(String::new()),
        a2::fault::Fault::WrongChain(String::new()),
        a2::fault::Fault::Usage(String::new()),
        a2::fault::Fault::Unread(String::new()),
        a2::fault::Fault::Echo(String::new()),
        a2::fault::Fault::OverAsks(String::new()),
        a2::fault::Fault::LogIndex(String::new()),
    ];
    every.into_iter().find(|f| f.name() == name)
}

pub fn unfold(name: &str, detail: &str) -> Option<a2::fault::Fault> {
    let (name, detail) = match eravon_cli::fault::down_of(detail) {
        Some((_, token, why)) if chain_class(name).is_none() => (token, why),
        _ => (name, detail),
    };
    chain_class(name).map(|f| match f {
        a2::fault::Fault::Transport(_) => a2::fault::Fault::Transport(detail.to_string()),
        a2::fault::Fault::Endpoint(_) => a2::fault::Fault::Endpoint(detail.to_string()),
        a2::fault::Fault::Execution(_) => a2::fault::Fault::Execution(detail.to_string()),
        a2::fault::Fault::Disagree(_) => a2::fault::Fault::Disagree(detail.to_string()),
        a2::fault::Fault::WrongChain(_) => a2::fault::Fault::WrongChain(detail.to_string()),
        a2::fault::Fault::Usage(_) => a2::fault::Fault::Usage(detail.to_string()),
        a2::fault::Fault::Unread(_) => a2::fault::Fault::Unread(detail.to_string()),
        a2::fault::Fault::Echo(_) => a2::fault::Fault::Echo(detail.to_string()),
        a2::fault::Fault::OverAsks(_) => a2::fault::Fault::OverAsks(detail.to_string()),
        a2::fault::Fault::LogIndex(_) => a2::fault::Fault::LogIndex(detail.to_string()),
    })
}

pub fn unsynced_next(s: &crate::house::seller::Said) -> crate::house::i18n::Key {
    match unfold(&s.name, &s.detail) {
        Some(a2::fault::Fault::LogIndex(_)) => crate::house::i18n::Key::FaultNextLogIndex,
        _ => crate::house::i18n::Key::HomeUnsyncedNext,
    }
}

pub fn said_next(s: &crate::house::seller::Said) -> Option<String> {
    unfold(&s.name, &s.detail).map(|f| next_step(&f))
}

pub fn next_of(s: &crate::house::seller::Said) -> String {
    said_next(s).unwrap_or_default()
}

fn wrong_chains(detail: &str) -> (Option<u64>, Option<u64>) {
    let num = |t: &str| t.split(|c: char| !c.is_ascii_digit()).find(|x| !x.is_empty()).and_then(|n| n.parse::<u64>().ok());
    let served = detail.split_once("节点在链 ").and_then(|(_, rest)| num(rest));
    let table = detail.rsplit_once("在链 ").and_then(|(_, rest)| num(rest));
    (served, table)
}

fn chain_word(chain: u64) -> String {
    match eravon_literals::constants::network_of(chain) {
        Some(n) => crate::house::i18n::t_named(n.word),
        None => crate::fill!(crate::house::i18n::Key::ChainNumbered; chain.to_string()),
    }
}

fn next_step(e: &a2::fault::Fault) -> String {
    crate::house::i18n::t(match e {
        a2::fault::Fault::Transport(d) if d.starts_with("thread ") => crate::house::i18n::Key::SyncNextThread,
        a2::fault::Fault::Transport(_) => crate::house::i18n::Key::SyncNextTransport,
        a2::fault::Fault::Endpoint(_) => crate::house::i18n::Key::SyncNextEndpoint,
        a2::fault::Fault::Execution(_) if matches!(a2::fault::contract_of(e), Some(a2::fault::Contract::Named(_))) => crate::house::i18n::Key::ToastNotSent,
        a2::fault::Fault::Execution(_) => execution_step(e),
        a2::fault::Fault::Disagree(_) => crate::house::i18n::Key::SyncNextDisagree,
        a2::fault::Fault::WrongChain(d) => {
            let (served, table) = wrong_chains(d);
            let on = table.map(chain_word).unwrap_or_default();
            let said = served.map(|c| c.to_string()).unwrap_or_default();
            return crate::fill!(crate::house::i18n::Key::SyncNextWrongChain; on, said);
        }
        a2::fault::Fault::Usage(_) => crate::house::i18n::Key::SyncNextUsage,
        a2::fault::Fault::Unread(_) => crate::house::i18n::Key::SyncNextUnread,
        a2::fault::Fault::Echo(_) => crate::house::i18n::Key::SyncNextEcho,
        a2::fault::Fault::OverAsks(_) => crate::house::i18n::Key::FaultNextOverAsks,
        a2::fault::Fault::LogIndex(_) => crate::house::i18n::Key::FaultNextLogIndex,
    })
}

fn execution_step(e: &a2::fault::Fault) -> crate::house::i18n::Key {
    if a2::fault::reverted(e) { crate::house::i18n::Key::SyncNextExecution } else { crate::house::i18n::Key::SyncNextRefused }
}


pub fn unreadable(sh: &mut Shell, chain: u64, name: &str, detail: &str) {
    sh.on_mut(chain).sync = Sync { configured: false, table: crate::house::shell::Table::Unreadable, ..Sync::default() };
    sh.toast(Toast { tone: crate::house::seller::Tone::Bad, head: crate::house::i18n::t(crate::house::i18n::Key::SyncSettingsUnread), next: String::new(), detail: Some(format!("{name} · {detail}")) });
}

pub fn unconfigured(sh: &mut Shell, chain: u64) {
    sh.on_mut(chain).sync = Sync { configured: false, table: crate::house::shell::Table::Unset, ..Sync::default() };
    sh.toast(Toast {
        tone: crate::house::seller::Tone::Bad,
        head: crate::house::i18n::t(crate::house::i18n::Key::SyncNoEndpoints),
        next: crate::house::i18n::t(crate::house::i18n::Key::SyncAddNodes),
        detail: None,
    });
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Say {
    Doing { kind: crate::task::Kind, others: usize },
    Syncing,
    Done,
    Unconfigured,
    Unreadable,
    BadTable,
    WrongChain,
    Failed,
    FailedOn(String),
    ReadAt { at: u64, now: u64, stale: bool },
    Never,
}

pub fn say(table: crate::house::shell::Table, doing: &[crate::task::Kind], syncing: bool, failed: bool, read_at: Option<u64>, now: u64) -> Say {
    use crate::house::shell::Table as T;
    if let Some(k) = doing.last() {
        return Say::Doing { kind: *k, others: doing.len() - 1 };
    }
    if syncing {
        return Say::Syncing;
    }
    match table {
        T::Unset => return Say::Unconfigured,
        T::Unreadable => return Say::Unreadable,
        T::Bad => return Say::BadTable,
        T::WrongChain => return Say::WrongChain,
        T::Unread | T::Ready => {}
    }
    if failed {
        return Say::Failed;
    }
    last(read_at, now)
}

fn last(read_at: Option<u64>, now: u64) -> Say {
    match read_at {
        Some(at) => Say::ReadAt { at, now, stale: crate::house::book::stale(at, now) },
        None => Say::Never,
    }
}


pub const fn voice_word(v: eravon_ui::rail::Voice) -> &'static str {
    match v {
        eravon_ui::rail::Voice::Quiet => "quiet",
        eravon_ui::rail::Voice::Task => "task",
        eravon_ui::rail::Voice::Bad => "bad",
    }
}

pub fn task_key(k: crate::task::Kind) -> crate::house::i18n::Key {
    use crate::house::i18n::Key;
    use crate::task::Kind;
    match k {
        Kind::SelfCheck => Key::TaskSelfCheck,
        Kind::Archive => Key::TaskArchive,
        Kind::Keystore => Key::TaskKeystore,
        Kind::Vault => Key::TaskVault,
        Kind::Backup => Key::WizBackupTitle,
        Kind::Path => Key::TaskPath,
        Kind::CliPath => Key::TaskCliPath,
        Kind::Sync => Key::TaskSync,
        Kind::Orders => Key::NavOrders,
        Kind::Goods => Key::NavGoods,
        Kind::Cands => Key::NavCands,
        Kind::Home => Key::NavHome,
        Kind::Remind => Key::TaskRemind,
        Kind::PayLink => Key::TaskPaylink,
        Kind::Bo => Key::TaskBo,
        Kind::History => Key::PlHistory,
        Kind::BHome => Key::TaskBhome,
        Kind::Wallet => Key::TaskWallet,
        Kind::Settings => Key::NavSettings,
        Kind::Export => Key::IdExportGroup,
        Kind::First => Key::TaskFirst,
        Kind::Door => Key::TaskDoor,
        Kind::Seat => Key::TaskSeat,
        Kind::Keep => Key::TaskKeep,
        Kind::ChainCheck => Key::TaskChainCheck,
        Kind::ChainGas => Key::TaskChainGas,
        Kind::Flows => Key::TaskFlows,
        Kind::UpdateCheck => Key::TaskUpdateCheck,
        Kind::UpdateFetch => Key::TaskUpdateFetch,
        Kind::Post => Key::BoTabMessages,
        Kind::Migrate => Key::TaskMigrate,
        Kind::Addrbook => Key::NavAddrbook,
        Kind::OrdersRead | Kind::CandsRead | Kind::BoRead | Kind::WalletRead | Kind::SettingsRead | Kind::ExportRead | Kind::GoodsRead | Kind::CandsLocal => task_key(k.page_of()),
        k => task_key(k.page_of()),
    }
}

pub fn task_word(lang: crate::house::i18n::Lang, k: crate::task::Kind) -> String {
    crate::house::i18n::get(lang, task_key(k)).0
}

pub fn say_words(lang: crate::house::i18n::Lang, s: &Say) -> (String, eravon_ui::rail::Voice) {
    say_words_by(lang, s, &|k| task_word(lang, k))
}

pub fn say_words_by(lang: crate::house::i18n::Lang, s: &Say, named: &dyn Fn(crate::task::Kind) -> String) -> (String, eravon_ui::rail::Voice) {
    use eravon_ui::rail::Voice;
    let t = |k: crate::house::i18n::Key| crate::house::i18n::get(lang, k).0;
    match s {
        Say::Doing { kind, others } => {
            let name = named(*kind);
            let words = if *others > 0 { crate::fill_in!(lang, crate::house::i18n::Key::SyncDoingMore; name, (others + 1).to_string()) } else { crate::fill_in!(lang, crate::house::i18n::Key::SyncDoing; name) };
            (words, Voice::Task)
        }
        Say::Syncing => (t(crate::house::i18n::Key::SyncSyncing), Voice::Quiet),
        Say::Done => (t(crate::house::i18n::Key::SyncDone), Voice::Quiet),
        Say::Unconfigured => (t(crate::house::i18n::Key::ErrEP4NOENDPOINT), Voice::Bad),
        Say::Unreadable => (t(crate::house::i18n::Key::SyncSettingsUnread), Voice::Bad),
        Say::BadTable => (t(crate::house::i18n::Key::SyncBad), Voice::Bad),
        Say::WrongChain => (t(crate::house::i18n::Key::SyncWrongChain), Voice::Bad),
        Say::Failed => (t(crate::house::i18n::Key::SyncFailed), Voice::Bad),
        Say::FailedOn(name) => (crate::fill_in!(lang, crate::house::i18n::Key::SyncReadFailOn; name), Voice::Bad),
        Say::ReadAt { at, now, stale } => {
            let words = crate::fill_in!(lang, crate::house::i18n::Key::SyncLastAt; eravon_orders::when::clock_or_day(*at, *now));
            let _ = stale;
            (words, Voice::Quiet)
        }
        Say::Never => (t(crate::house::i18n::Key::SyncNotYet), Voice::Quiet),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_run_on_the_rail_is_said_by_what_it_does_in_both_languages_and_never_by_its_inner_name() {
        use crate::house::i18n::{get, Lang};
        use crate::task::Kind;
        for k in Kind::ALL {
            let name = super::task_word(Lang::Zh, k);
            assert!(!name.is_empty() && !name.starts_with('\u{27e6}'), "{}: {name}", k.as_str());
            for (writes, company) in [(false, false), (true, false), (true, true)] {
                for lang in [Lang::Zh, Lang::En] {
                    let word = get(lang, k.doing(writes, company)).0;
                    let (words, _) = super::say_words_by(lang, &super::Say::Doing { kind: k, others: 0 }, &|_| word.clone());
                    assert!(!word.is_empty() && !word.starts_with('\u{27e6}'), "{} {lang:?}: {words}", k.as_str());
                    assert!(!Kind::ALL.iter().any(|x| x.as_str().contains('-') && words.contains(x.as_str())), "an action's inner name is never said: {} {lang:?}: {words}", k.as_str());
                    if lang == Lang::Zh {
                        assert!(words.starts_with("进行中:正在"), "victim: a person who sees the page's name and not what is being done: {} · {words}", k.as_str());
                        assert!(!Kind::ALL.iter().any(|x| words.contains(x.as_str())), "no inner name in the Chinese line: {} · {words}", k.as_str());
                    }
                }
            }
        }
        let zh = |k: Kind, writes: bool, company: bool| get(Lang::Zh, k.doing(writes, company)).0;
        for (k, want) in [
            (Kind::BoPay, "正在付款"),
            (Kind::PayLinkPay, "正在付款"),
            (Kind::BoOpenCase, "正在开案"),
            (Kind::OrdersDeploy, "正在开案"),
            (Kind::GoodsPublish, "正在发布商品"),
            (Kind::GoodsRevoke, "正在下架"),
            (Kind::SettingsRotateGo, "正在换钥"),
            (Kind::GoodsSave, "正在保存草稿"),
            (Kind::BoExpire, "正在退款"),
            (Kind::PayLinkOpen, "正在读取付款链接"),
            (Kind::OrdersRead, "正在读取订单"),
            (Kind::BoRead, "正在读取订单"),
        ] {
            assert_eq!(zh(k, true, false), want, "{}", k.as_str());
        }
        assert_eq!(zh(Kind::OrdersDeliverSend, true, true), "正在导出提案", "a company seat's key exports a proposal and is named so");
        assert_eq!(zh(Kind::Goods, false, false), "正在读取商品");
        assert_eq!(zh(Kind::Goods, true, false), "正在保存商品", "a write on the page that has no action of its own says it saves");
    }

    use super::*;

    #[test]
    fn a_refused_estimate_is_worded_by_whether_it_reverted() {
        let fail = crate::house::i18n::t(crate::house::i18n::Key::SyncNextExecution);
        let refused = crate::house::i18n::t(crate::house::i18n::Key::SyncNextRefused);
        let endpoint = crate::house::i18n::t(crate::house::i18n::Key::SyncNextEndpoint);
        let rows = [
            (r#"{"code":3,"message":"execution reverted: no"}"#, &fail),
            (r#"{"code":-32000,"message":"execution reverted"}"#, &fail),
            (r#"{"code":-32005,"message":"rate limit exceeded"}"#, &endpoint),
            (r#"{"code":-32000,"message":"header not found"}"#, &refused),
        ];
        for (error, want) in rows {
            let e = a2::fault::node_refusal(error);
            let detail = e.detail();
            assert_eq!(&fault_toast(&e).next, want, "{detail}");
            let folded = crate::house::seller::Said::bad(e.name(), &detail);
            assert_eq!(&next_of(&folded), want, "{detail}");
            let down = crate::house::seller::Said::bad("E_V_DOWN", &format!("A2 说 {}:{detail}", e.name()));
            assert_eq!(&next_of(&down), want, "{detail}");
        }
        assert_eq!(next_of(&crate::house::seller::Said::bad("E_V_ARG", "金额不对")), "");
    }

    #[test]
    fn a_read_the_log_index_did_not_serve_says_so_and_what_to_do_not_that_a_node_answered_wrongly() {
        use crate::house::i18n::{t, Key};
        let detail = "日志索引读不成,不带合约地址的日志未向公共节点读取:http://127.0.0.1:1 http://127.0.0.1:1 LOG_INDEX eth_getLogs HTTP_503";
        let folded = crate::house::seller::Said::bad("E_CHAIN_LOG_INDEX", detail);
        let toast = said_toast(&folded);
        assert_eq!((toast.head.as_str(), toast.next.as_str()), (t(Key::TokLogIndexUnread).as_str(), t(Key::FaultNextLogIndex).as_str()), "victim: one told a node answered abnormally and to change nodes while the log index node failed");
        assert_ne!(toast.next, t(Key::SyncNextEndpoint));
        let down = crate::house::seller::Said::bad("E_V_DOWN", &format!("A2 说 E_CHAIN_LOG_INDEX:{detail}"));
        assert_eq!(next_of(&down), t(Key::FaultNextLogIndex), "the same words through a lower layer");
        assert_eq!((unsynced_next(&folded), unsynced_next(&down)), (Key::FaultNextLogIndex, Key::FaultNextLogIndex), "an order list not scanned for this says what to do about the log index");
        assert_eq!(unsynced_next(&crate::house::seller::Said::bad("E_CHAIN_TRANSPORT", "connect")), Key::HomeUnsyncedNext);
    }

    #[test]
    fn a_refused_send_is_headed_by_what_happened_not_by_a_read() {
        use crate::house::i18n::{t, Key};
        let h = eravon::cryptox::keccak256(b"WindowClosed()");
        let named = a2::fault::node_refusal(&format!(r#"{{"code":3,"message":"execution reverted","data":"0x{}"}}"#, eravon::hexfmt::encode(&h[..4]).trim_start_matches("0x")));
        let toast = fault_toast(&named);
        assert_eq!(toast.head, crate::fill!(Key::ToastContractRefused; contract_words("WindowClosed")), "victim: a seller told the chain could not be read when the contract refused a late delivery");
        assert_eq!(toast.next, t(Key::ToastNotSent));
        assert!(toast.detail.is_some_and(|d| d.contains("WindowClosed")), "the detail keeps the node's words");
        let bare = fault_toast(&a2::fault::node_refusal(r#"{"code":3,"message":"execution reverted"}"#));
        assert_eq!(bare.head, t(Key::ContractNoReasonLine), "victim: a user told a reason the node never gave");
        let refused = fault_toast(&a2::fault::node_refusal(r#"{"code":-32000,"message":"insufficient funds"}"#));
        assert_eq!(refused.head, t(Key::ToastNodeRefused));
        assert_eq!(fault_toast(&a2::fault::Fault::Transport("x".into())).head, t(Key::SyncReadFail), "a read that failed is still a read");
        let folded = crate::house::seller::Said::bad(named.name(), &named.detail());
        assert_eq!(said_toast(&folded).head, toast.head, "the action's refusal folds back to the same head");
    }

    #[test]
    fn every_chain_class_comes_back_from_its_name() {
        let every = [
            a2::fault::Fault::Transport("x".into()),
            a2::fault::Fault::Endpoint("x".into()),
            a2::fault::Fault::Execution("x".into()),
            a2::fault::Fault::Disagree("x".into()),
            a2::fault::Fault::WrongChain("x".into()),
            a2::fault::Fault::Usage("x".into()),
            a2::fault::Fault::Unread("x".into()),
        ];
        let mut names = std::collections::BTreeSet::new();
        for f in &every {
            assert!(names.insert(f.name()), "{} 两类同名", f.name());
            let back = chain_class(f.name()).expect("链层的名该映得回");
            assert_eq!(std::mem::discriminant(&back), std::mem::discriminant(f));
        }
        let wrong = crate::house::seller::Said::bad("E_CHAIN_WRONG", "节点在链 1,所选的网在链 11155111");
        let net = crate::house::i18n::t_named(eravon_literals::constants::NETWORK_SEPOLIA.word);
        let next = said_toast(&wrong).next;
        assert!(next.contains(&net) && next.contains('1'), "异链折成 Said 之后,第二行点名哪条链的节点答成了哪条链:{next}");
        assert_eq!(said_next(&wrong).as_deref(), Some(said_toast(&wrong).next.as_str()));
    }

    #[test]
    fn no_endpoints_is_an_error_toast_in_human_words() {
        let mut sh = Shell::default();
        unconfigured(&mut sh, 1);
        let t = sh.toasts.first().expect("该有一条");
        assert_eq!(t.tone, crate::house::seller::Tone::Bad);
        assert!(t.next.contains("设置 › 网络") && !t.next.contains("settings"), "{}", t.next);
    }
}

#[cfg(test)]
mod say_tests {
    use super::{say, Say};
    use crate::task::Kind;
    use crate::house::shell::Table;

    const NOW: u64 = 1_800_000_000;

    #[test]
    fn each_state_is_the_first_that_holds() {
        let at = Some(NOW - 30);
        assert_eq!(say(Table::Ready, &[Kind::Vault, Kind::Export], true, true, at, NOW), Say::Doing { kind: Kind::Export, others: 1 });
        assert_eq!(say(Table::Ready, &[], true, true, at, NOW), Say::Syncing);
        assert_eq!(say(Table::Unset, &[], false, true, at, NOW), Say::Unconfigured);
        assert_eq!(say(Table::Bad, &[], false, true, at, NOW), Say::BadTable);
        assert_eq!(say(Table::WrongChain, &[], false, true, at, NOW), Say::WrongChain);
        assert_eq!(say(Table::Ready, &[], false, true, at, NOW), Say::Failed);
        assert_eq!(say(Table::Ready, &[], false, false, at, NOW), Say::ReadAt { at: NOW - 30, now: NOW, stale: false });
        assert_eq!(say(Table::Unread, &[], false, false, None, NOW), Say::Never);
    }

    #[test]
    fn the_last_sync_is_stale_past_ten_minutes() {
        let line = eravon_literals::constants::READ_STALE_SECS;
        assert_eq!(say(Table::Ready, &[], false, false, Some(NOW - line), NOW), Say::ReadAt { at: NOW - line, now: NOW, stale: false });
        assert_eq!(say(Table::Ready, &[], false, false, Some(NOW - line - 1), NOW), Say::ReadAt { at: NOW - line - 1, now: NOW, stale: true });
    }
}

pub struct ByChain<T> {
    pub read: Vec<(u64, T)>,
    pub short: Vec<u64>,
    pub said: Option<crate::house::seller::Said>,
}

pub fn by_chain<T>(chains: &[u64], mut one: impl FnMut(u64) -> Result<T, crate::house::seller::Said>, gap: impl Fn(&T) -> Option<crate::house::seller::Said>) -> ByChain<T> {
    let named = chains.len() > 1;
    let mut out = ByChain { read: Vec::new(), short: Vec::new(), said: None };
    let mut told: Vec<crate::house::seller::Said> = Vec::new();
    for &chain in chains {
        let got = one(chain);
        let miss = match &got {
            Ok(t) => gap(t),
            Err(s) => Some(s.clone()),
        };
        if let Some(s) = miss {
            out.short.push(chain);
            told.push(if named { crate::house::seller::Said::bad(&s.name, format!("{} · {}", crate::house::coin::chain_name(chain, None), s.detail)) } else { s });
        }
        if let Ok(t) = got {
            out.read.push((chain, t));
        }
    }
    let mut told = told.into_iter();
    out.said = told.next().map(|first| {
        let rest: Vec<String> = told.map(|s| s.detail).collect();
        if rest.is_empty() { first } else { crate::house::seller::Said::bad(&first.name, std::iter::once(first.detail).chain(rest).collect::<Vec<_>>().join("\n")) }
    });
    out
}

#[cfg(test)]
mod by_chain_tests {
    use crate::house::seller::Said;

    #[test]
    fn every_chain_not_read_is_named_and_the_read_ones_are_kept() {
        let got = super::by_chain(&[1, 10, 42], |c| if c == 10 { Err(Said::bad("E_X", "down")) } else { Ok(c) }, |c| (*c == 42).then(|| Said::bad("E_Y", "half")));
        assert_eq!(got.read.iter().map(|(c, _)| *c).collect::<Vec<_>>(), vec![1, 42], "a chain read in part keeps its rows");
        assert_eq!(got.short, vec![10, 42]);
        let said = got.said.expect("the chains not read are told");
        assert!(said.detail.contains("down") && said.detail.contains("half"), "victim: a buyer whose second failing chain was hidden behind the first: {}", said.detail);
    }
}
