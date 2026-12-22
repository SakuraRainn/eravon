use eravon_galeed::Value;
use eravon_roster::adapter::{self, JudgeReading, Logs};

use crate::fault::Absent;
use crate::quote;
use crate::registry;
use crate::wire::Wire;

pub const E_LEDGER_UNDECIDED: &str = "E_ACT_LEDGER_UNDECIDED";
pub const E_LEDGER_BROKEN: &str = "E_ACT_LEDGER_BROKEN";
pub const E_JUDGE_LINEAGE: &str = "E_ACT_JUDGE_LINEAGE";
pub const E_GUILD_TRACK: &str = "E_ACT_GUILD_TRACK";
pub const TRACK_GUILD: &str = "guild";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Undecided {
    Unadded(Vec<u64>),
    Unread(Vec<u64>),
    Unproved(usize),
    Stopped(usize),
    Absent,
}

impl Undecided {
    pub fn word(&self) -> &'static str {
        match self {
            Undecided::Unadded(_) => "unadded",
            Undecided::Unread(_) => "unread",
            Undecided::Unproved(_) => "unproved",
            Undecided::Stopped(_) => "stopped",
            Undecided::Absent => "absent",
        }
    }

    pub fn says(&self) -> String {
        match self {
            Undecided::Unadded(cs) => format!("{UNADDED_SAYS}{}", cs.iter().map(|c| chain_said(*c)).collect::<Vec<_>>().join(CHAINS_JOIN)),
            Undecided::Unread(cs) => format!("{UNREAD_SAYS}{}", cs.iter().map(|c| chain_said(*c)).collect::<Vec<_>>().join(CHAINS_JOIN)),
            Undecided::Unproved(n) => format!("{}{n}{}", UNPROVED_SAYS.0, UNPROVED_SAYS.1),
            Undecided::Stopped(n) => format!("{}{n}{}", STOPPED_SAYS.0, STOPPED_SAYS.1),
            Undecided::Absent => ABSENT_SAYS.to_string(),
        }
    }

    pub fn of_said(detail: &str) -> Option<Undecided> {
        let count = |(head, tail): (&str, &str)| -> Option<usize> { detail[detail.find(head)? + head.len()..].split_once(tail)?.0.parse().ok() };
        let chains_after = |says: &str| -> Option<Vec<u64>> {
            let at = detail.find(says)?;
            let chains: Option<Vec<u64>> = detail[at + says.len()..].split(CHAINS_JOIN).map(|one| one.rsplit(CHAIN_WORD).next().map(|n| n.trim_end_matches(')')).and_then(|n| n.parse().ok())).collect();
            chains.filter(|c| !c.is_empty())
        };
        if detail.contains(UNADDED_SAYS) {
            return chains_after(UNADDED_SAYS).map(Undecided::Unadded);
        }
        if detail.contains(UNREAD_SAYS) {
            return chains_after(UNREAD_SAYS).map(Undecided::Unread);
        }
        if let Some(n) = count(UNPROVED_SAYS) {
            return Some(Undecided::Unproved(n));
        }
        if let Some(n) = count(STOPPED_SAYS) {
            return Some(Undecided::Stopped(n));
        }
        detail.contains(ABSENT_SAYS).then_some(Undecided::Absent)
    }
}

const UNADDED_SAYS: &str = "判官声明的基底里有这个家没添的链:";
const UNREAD_SAYS: &str = "判官声明的基底里有这个家读不到的链:";
const CHAINS_JOIN: &str = "、";
const CHAIN_WORD: &str = "链 ";
const UNPROVED_SAYS: (&str, &str) = ("决定这一判的 ", " 条锚取不到证据");
const STOPPED_SAYS: (&str, &str) = ("结构核要补证的 ", " 条锚补不完");
const ABSENT_SAYS: &str = "日志里没有一条带着这一判法条目且算数的锚";

pub fn unadded_out(chain: u64) -> eravon_literals::json::Out {
    use eravon_literals::json::Out;
    let mut m = vec![("chainId", Out::N(chain))];
    if let Some(n) = eravon_literals::constants::network_of(chain) {
        m.push(("name", Out::S(n.name.to_string())));
    }
    Out::O(m)
}

pub fn chain_said(chain: u64) -> String {
    match eravon_literals::constants::network_of(chain) {
        Some(n) => format!("{}({CHAIN_WORD}{chain})", n.name),
        None => format!("{CHAIN_WORD}{chain}"),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LedgerState {
    pub in_lineage: bool,
    pub amanah_found: bool,
    pub amanah_discarded: bool,
    pub guild_track: bool,
    pub broken: bool,
    pub undecided: Option<Undecided>,
    pub unadded: Vec<u64>,
    pub unread: Vec<u64>,
}

impl LedgerState {
    pub fn of(f: &eravon_scan::fast::Fast, judge: &str, want: &str) -> LedgerState {
        let l = f.ledger();
        let lineage = in_lineage(l, judge);
        let amanah = l.entry(want).is_some_and(|e| is_amanah(&e.value));
        let guild = amanah && l.entry(want).is_some_and(|e| guild_track(&e.value));
        let found = amanah && !guild;
        let discarded = !amanah && l.discarded_entry(want).is_some();
        let unadded = l.unadded.clone();
        let unread = l.unread.clone();
        let fast = f.undecided();
        let undecided = match fast {
            Some(eravon_scan::fast::Undecided::Unproved(h)) => Some(Undecided::Unproved(h.len())),
            Some(eravon_scan::fast::Undecided::Stopped(h)) => Some(Undecided::Stopped(h.len())),
            None if (!lineage || (!amanah && !discarded)) && !unadded.is_empty() => Some(Undecided::Unadded(unadded.clone())),
            None if (!lineage || (!amanah && !discarded)) && !unread.is_empty() => Some(Undecided::Unread(unread.clone())),
            None if lineage && !amanah && !discarded => Some(Undecided::Absent),
            None => None,
        };
        let broken = f.undecided().is_none() && l.broken();
        LedgerState { in_lineage: lineage, amanah_found: found, amanah_discarded: discarded, guild_track: guild, broken, undecided, unadded, unread }
    }

    pub fn offers(&self) -> bool {
        !self.broken && self.undecided.is_none() && self.in_lineage && self.amanah_found
    }

    pub fn gate(&self, judge: &str, want: &str) -> Result<(), (&'static str, String)> {
        if self.broken {
            return Err((E_LEDGER_BROKEN, format!("判官 {judge} 的账本有硬伤(结构核坐实):不过")));
        }
        if let Some(u @ (Undecided::Unproved(_) | Undecided::Stopped(_))) = &self.undecided {
            return Err((E_LEDGER_UNDECIDED, format!("判官 {judge} 的账本未能判定:{}", u.says())));
        }
        if !self.in_lineage {
            return match &self.undecided {
                Some(u) => Err((E_LEDGER_UNDECIDED, format!("判官 {judge} 的账本未能判定:{}", u.says()))),
                None => Err((E_JUDGE_LINEAGE, format!("账本世系里没有 {judge}:这张资料不是此账本主人的"))),
            };
        }
        if self.guild_track {
            return Err((E_GUILD_TRACK, format!("判法条目 {want} 是行会约法的抄本:判官 {judge} 没有个人约法")));
        }
        if !self.amanah_found && self.amanah_discarded {
            return Err((crate::act::E_ACT_AMANAH_DISCARDED, format!("判法条目 {want} {}", eravon_scan::ledger::DISCARDED_SAYS)));
        }
        if !self.amanah_found {
            let u = self.undecided.clone().unwrap_or(Undecided::Absent);
            return Err((E_LEDGER_UNDECIDED, format!("判法条目 {want} 未能判定:{}", u.says())));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub at: Option<u64>,
    pub label: String,
    pub instance: String,
    pub tx: String,
    pub red: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attempt {
    pub block: u64,
    pub to: String,
}

pub fn attempts_of(id: &adapter::Identity) -> Vec<Attempt> {
    id.attempts.iter().map(|a| Attempt { block: a.block_number, to: a.to.clone() }).collect()
}

pub fn beyond(raw: &Value, keys: &[String]) -> Vec<(String, String)> {
    keys.iter().filter_map(|k| raw.get(k).map(|v| (k.clone(), eravon_galeed::canon::canonical(v).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_else(|t| t.name().to_string())))).collect()
}

#[derive(Clone, Debug)]
pub struct JudgeView {
    pub listed: String,
    pub address: String,
    pub trail: Vec<String>,
    pub attempts: Vec<Attempt>,
    pub word: String,
    pub bound: String,
    pub block: u64,
    pub published: Option<u64>,
    pub name: Option<String>,
    pub home: Option<String>,
    pub note_md: Option<String>,
    pub beyond: Vec<(String, String)>,
    pub amanah: String,
    pub root: String,
    pub basis: Value,
    pub version: Option<u64>,
    pub text: Option<String>,
    pub accepting: bool,
    pub ledger: Result<LedgerState, String>,
    pub quotes: Vec<quote::Row>,
    pub decimals: Vec<(String, Option<u64>)>,
    pub records: Option<Result<Vec<Record>, String>>,
    pub needs_resign: bool,
    pub resign_items: Vec<String>,
}

impl JudgeView {
    pub fn offers(&self) -> bool {
        self.ledger.as_ref().is_ok_and(LedgerState::offers)
    }

    pub fn selectable(&self) -> bool {
        self.accepting && self.offers() && self.quotes.iter().any(|q| q.usable)
    }

    pub fn law(&self) -> Result<u64, Unread> {
        let l = self.ledger.as_ref().map_err(|e| Unread::Ledger(e.clone()))?;
        if l.broken {
            return Err(Unread::Broken);
        }
        if matches!(l.undecided, Some(Undecided::Unproved(_) | Undecided::Stopped(_))) {
            return Err(Unread::Undecided);
        }
        if !l.in_lineage {
            return Err(if l.undecided.is_some() { Unread::Undecided } else { Unread::Stranger });
        }
        if l.guild_track {
            return Err(Unread::GuildTrack);
        }
        if !l.amanah_found {
            return Err(if l.amanah_discarded { Unread::Discarded } else { Unread::Undecided });
        }
        self.version.ok_or(Unread::NoVersion)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    Ledger(String),
    Stranger,
    Undecided,
    Broken,
    Discarded,
    GuildTrack,
    NoVersion,
}

impl Unread {
    pub fn name(&self) -> &'static str {
        match self {
            Unread::Ledger(_) => "ledger",
            Unread::Stranger => "stranger",
            Unread::Undecided => "undecided",
            Unread::Broken => "broken",
            Unread::Discarded => "discarded",
            Unread::GuildTrack => "guildTrack",
            Unread::NoVersion => "noVersion",
        }
    }
}

pub fn unverified(why: String) -> Absent {
    Absent::Unverified(why)
}


pub fn resign_due(signed: &str, fresh: &str) -> bool {
    !signed.is_empty() && !signed.eq_ignore_ascii_case(fresh)
}


pub fn open(w: &Wire, logs: &Logs, addr: &str, seen: &str) -> Result<JudgeView, Absent> {
    open_read(w, logs, addr, seen, None).map(|(v, _)| v)
}

pub fn name_of(logs: &Logs, addr: &str) -> Option<String> {
    latest(adapter::resolve_judge(logs, &addr.to_ascii_lowercase()).judge).ok().and_then(|(_, _, doc)| doc.name.clone())
}

fn latest(j: JudgeReading) -> Result<(u64, String, Box<eravon_roster::adapter::JudgeDoc>), Absent> {
    match j {
        JudgeReading::None => Err(Absent::NoDocument),
        JudgeReading::Unread(t) => Err(unverified(t.to_string())),
        JudgeReading::Mismatch => Err(unverified("E_JUDGE_MISMATCH 判官资料写的是别的地址".into())),
        JudgeReading::Judge { block_number, word, document } => Ok((block_number, word, document)),
    }
}

fn handed_or_latest(logs: &Logs, r: &adapter::ResolvedJudge) -> Result<(u64, String, Box<eravon_roster::adapter::JudgeDoc>), Absent> {
    match latest(r.judge.clone()) {
        Err(Absent::NoDocument) if !r.trail.is_empty() => {
            let block = logs.accessions.iter().filter(|x| x.emitter.eq_ignore_ascii_case(&r.final_addr)).map(|x| x.block_number).max().unwrap_or(0);
            Err(Absent::Succeeded { to: r.final_addr.clone(), block })
        }
        other => other,
    }
}

pub struct InCase {
    pub view: JudgeView,
    pub frozen: String,
    pub frozen_version: Option<u64>,
    pub frozen_text: Option<String>,
    pub frozen_discarded: bool,
}

fn is_amanah(v: &Value) -> bool {
    v.get("entryType").and_then(Value::as_str) == Some(eravon_galeed::body::AMANAH)
}


pub fn guild_track(v: &Value) -> bool {
    v.get("body").and_then(|b| b.get("track")).and_then(|t| t.get("kind")).and_then(Value::as_str) == Some(TRACK_GUILD)
}

pub fn personal(v: &Value) -> bool {
    is_amanah(v) && !guild_track(v)
}

fn text_sha(t: &str) -> String {
    eravon_galeed::hash::sha256(t.as_bytes()).iter().map(|b| format!("{b:02x}")).collect::<String>()
}

pub fn frozen_in(l: &eravon_scan::ledger::Ledger, amanah_hash: &str) -> Option<(Option<u64>, Option<String>)> {
    let of = |v: &Value| {
        let body = v.get("body");
        let version = body.and_then(|b| b.get("version")).and_then(|x| match x {
            Value::Int(n) => Some(*n),
            _ => None,
        });
        let text = body.and_then(|b| b.get("text_md")).and_then(Value::as_str).map(str::to_string);
        (version, text)
    };
    if let Some(e) = l.entry(amanah_hash).filter(|e| is_amanah(&e.value)) {
        return Some(of(&e.value));
    }
    let want = amanah_hash.trim_start_matches("0x").to_ascii_lowercase();
    l.entries.iter().rev().filter(|e| is_amanah(&e.value)).map(|e| of(&e.value)).find(|(_, text)| text.as_deref().is_some_and(|t| text_sha(t) == want))
}

pub fn frozen_wants(amanah_hash: &str) -> impl Fn(&eravon_scan::ledger::Untested) -> bool + '_ {
    let want = amanah_hash.trim_start_matches("0x").to_ascii_lowercase();
    move |u: &eravon_scan::ledger::Untested| {
        u.hash.eq_ignore_ascii_case(amanah_hash)
            || u.bytes.as_deref().and_then(|b| eravon_galeed::entry::accept(b).ok()).is_some_and(|e| is_amanah(&e.value) && e.value.get("body").and_then(|b| b.get("text_md")).and_then(Value::as_str).is_some_and(|t| text_sha(t) == want))
    }
}

pub fn in_case(w: &Wire, logs: &Logs, addr: &str, amanah_hash: &str) -> Result<InCase, Absent> {
    let wants = frozen_wants(amanah_hash);
    let (view, read) = open_read(w, logs, addr, "", Some(&wants))?;
    let decided = read.as_ref().ok().filter(|f| f.undecided().is_none()).map(|f| f.ledger());
    let (frozen_version, frozen_text) = decided.and_then(|l| frozen_in(l, amanah_hash)).unwrap_or((None, None));
    let frozen_discarded = frozen_text.is_none() && decided.is_some_and(|l| l.discarded_entry(amanah_hash).is_some());
    Ok(InCase { view, frozen: amanah_hash.to_ascii_lowercase(), frozen_version, frozen_text, frozen_discarded })
}

type Wants<'a> = &'a dyn Fn(&eravon_scan::ledger::Untested) -> bool;

fn open_read(w: &Wire, logs: &Logs, addr: &str, seen: &str, extra: Option<Wants<'_>>) -> Result<(JudgeView, Result<eravon_scan::fast::Fast, String>), Absent> {
    crate::mark::mark(crate::mark::FEATURE);
    let chain = w.table.on;
    let r = adapter::resolve_judge(logs, &addr.to_ascii_lowercase());
    let identity = adapter::resolve_identity(logs, &addr.to_ascii_lowercase());
    let (block, word, doc) = handed_or_latest(logs, &r)?;
    let want = bound_of(&doc.entry_id, seen).to_string();
    let wants = |u: &eravon_scan::ledger::Untested| u.hash.eq_ignore_ascii_case(&want) || extra.is_some_and(|f| f(u));
    let read = read_ledger(w, &doc.root, &doc.basis, &wants);
    let decided = read.as_ref().ok().filter(|f| f.undecided().is_none()).map(|f| f.ledger());
    let amanah = decided.and_then(|l| l.entry(&want)).filter(|e| personal(&e.value));
    let body = amanah.and_then(|e| e.value.get("body"));
    let version = body.and_then(|b| b.get("version")).and_then(|x| match x {
        Value::Int(n) => Some(*n),
        _ => None,
    });
    let text = body.and_then(|b| b.get("text_md")).and_then(Value::as_str).map(str::to_string);
    let quotes = if amanah.is_some() { quote::rows(body.and_then(|b| b.get("quotes")), chain, w.table.facts.pace_ms) } else { Vec::new() };
    let decimals = decimals_list(w, &quotes);
    let ledger = read.as_ref().map(|f| LedgerState::of(f, &doc.judge, &want)).map_err(|e| e.clone());
    let records = Some(read.as_ref().map(|f| records_of(w, f.ledger())).map_err(|e| e.clone()));
    let view = JudgeView {
        listed: addr.to_ascii_lowercase(),
        address: r.final_addr.clone(),
        trail: r.trail.clone(),
        attempts: attempts_of(&identity),
        word: word.clone(),
        block,
        published: registry::stamp(w, block),
        name: doc.name.clone(),
        home: doc.home.clone(),
        note_md: doc.note_md.clone(),
        beyond: beyond(&doc.raw, &doc.unknown_fields),
        amanah: doc.entry_id.clone(),
        bound: doc.entry_id.clone(),
        root: doc.root.clone(),
        basis: doc.basis.clone(),
        version,
        text,
        accepting: r.active,
        ledger,
        quotes,
        decimals,
        records,
        needs_resign: false,
        resign_items: Vec::new(),
    };
    Ok((view, read))
}

fn read_ledger(w: &Wire, root: &str, basis: &Value, wants: Wants<'_>) -> Result<eravon_scan::fast::Fast, String> {
    let (head, _) = eravon_chain::read::height(&w.t, &w.table).map_err(|e| format!("{}:{}", e.name(), e.detail()))?;
    let ev = eravon_scan::evidence::OnChain { t: &w.t, table: &w.table };
    eravon_scan::fast::read(&w.t, &w.table, &ev, head, root, basis, wants).map_err(|e| format!("{}:{}", e.name(), e.detail()))
}


pub fn fast(w: &Wire, root: &str, basis: &Value, wants: Wants<'_>) -> Result<eravon_scan::fast::Fast, String> {
    let (head, _) = eravon_chain::read::height(&w.t, &w.table).map_err(|e| format!("{}:{}", e.name(), e.detail()))?;
    let ev = eravon_scan::evidence::OnChain { t: &w.t, table: &w.table };
    eravon_scan::fast::read(&w.t, &w.table, &ev, head, root, basis, wants).map_err(|e| format!("{}:{}", e.name(), e.detail()))
}

pub fn whole(w: &Wire, root: &str, basis: &Value, progress: Option<&dyn Fn(u64, u64)>) -> Result<eravon_scan::ledger::Ledger, String> {
    let (head, _) = eravon_chain::read::height(&w.t, &w.table).map_err(|e| format!("{}:{}", e.name(), e.detail()))?;
    let ev = eravon_scan::evidence::OnChain { t: &w.t, table: &w.table };
    eravon_scan::ledger::Reader::over(&w.t, &w.table, &ev, head, root, basis).and_then(|mut r| r.judge(None, progress)).map_err(|e| format!("{}:{}", e.name(), e.detail()))
}

pub fn offered_word(logs: &Logs, addr: &str) -> Result<String, Absent> {
    let r = adapter::resolve_judge(logs, &addr.to_ascii_lowercase());
    handed_or_latest(logs, &r).map(|(_, _, doc)| doc.entry_id.clone())
}

pub fn doc_of(logs: &Logs, addr: &str) -> Result<(String, Value), Absent> {
    let r = adapter::resolve_judge(logs, &addr.to_ascii_lowercase());
    let (_, _, doc) = handed_or_latest(logs, &r)?;
    Ok((doc.root.clone(), doc.basis.clone()))
}

fn bound_of<'a>(offered: &'a str, _seen: &'a str) -> &'a str {
    offered
}


pub fn in_lineage(l: &eravon_scan::ledger::Ledger, judge: &str) -> bool {
    l.lineage.iter().any(|k| k.eq_ignore_ascii_case(judge))
}


pub struct Row {
    pub seq: u64,
    pub record: Record,
    pub chain: u64,
    pub block: u64,
}

pub fn record_rows(l: &eravon_scan::ledger::Ledger) -> Vec<Row> {
    let kind = |v: &Value| match v.get("entryType").and_then(Value::as_str) {
        Some(t) if t == eravon_galeed::body::JUDGMENT => Some("裁决".to_string()),
        Some(t) if t == eravon_galeed::body::RESIGNATION => Some("辞任".to_string()),
        _ => None,
    };
    let seq = |v: &Value| match v.get("seq") {
        Some(Value::Int(n)) => *n,
        _ => 0,
    };
    let in_line = |v: &Value| v.get("judge").and_then(Value::as_str).is_some_and(|j| l.lineage.iter().any(|k| k.eq_ignore_ascii_case(j)));
    let mut rows: Vec<Row> = Vec::new();
    let carried = l.records.iter().filter_map(|r| r.entry.as_ref().map(|b| (b.clone(), r.chain_id, r.block_number, r.tx.clone(), Some(r.block_timestamp), l.emitter_of(&r.tx).unwrap_or_default().to_string())));
    let left = l.untested.iter().filter_map(|u| u.bytes.as_ref().map(|b| (b.clone(), u.chain_id, u.block_number, u.tx.clone(), None, u.emitter.clone())));
    for (b, chain, block, tx, at, instance) in carried.chain(left) {
        let Ok(e) = eravon_galeed::entry::accept(&b) else { continue };
        let Some(label) = kind(&e.value) else { continue };
        if !in_line(&e.value) || rows.iter().any(|r| r.record.tx.eq_ignore_ascii_case(&tx)) {
            continue;
        }
        rows.push(Row { seq: seq(&e.value), record: Record { at, label, instance, tx, red: None }, chain, block });
    }
    rows.sort_by(|a, b| (a.seq, a.block).cmp(&(b.seq, b.block)));
    rows
}

fn records_of(w: &Wire, l: &eravon_scan::ledger::Ledger) -> Vec<Record> {
    let mut rows = record_rows(l);
    let mut chains: Vec<u64> = rows.iter().filter(|r| r.record.at.is_none()).map(|r| r.chain).collect();
    chains.sort_unstable();
    chains.dedup();
    for c in chains {
        let Some(table) = w.table.on_chain(c) else { continue };
        let blocks: Vec<u64> = rows.iter().filter(|r| r.record.at.is_none() && r.chain == c).map(|r| r.block).collect();
        eravon_scan::scan::ahead_stamps(&w.t, &table, &blocks);
        for r in rows.iter_mut().filter(|r| r.record.at.is_none() && r.chain == c) {
            r.record.at = eravon_scan::scan::block_stamp(&w.t, &table, r.block).ok();
        }
    }
    rows.into_iter().map(|r| r.record).collect()
}

pub fn decimals_of(w: &Wire, token: &str) -> Option<u64> {
    let rows = eravon_vault::tokens::current();
    eravon_vault::tokens::decimals_of(&rows, w.table.on, token, None)
        .map(u64::from)
        .or_else(|| eravon_standard::chain::erc20_decimals(&w.t, &w.table, token))
}

pub fn decimals_list(w: &Wire, quotes: &[crate::quote::Row]) -> Vec<(String, Option<u64>)> {
    let mut out: Vec<(String, Option<u64>)> = Vec::new();
    let units = quotes.iter().filter_map(|q| q.quote.as_ref().ok().filter(|x| !x.fee_unit_is_zero()).map(|x| x.fee_unit.clone()));
    let rows = eravon_vault::tokens::current();
    let unknown: Vec<String> = quotes
        .iter()
        .map(|q| q.token.clone())
        .chain(units.clone())
        .filter(|k| eravon_vault::tokens::decimals_of(&rows, w.table.on, k, None).is_none())
        .collect();
    eravon_standard::chain::ahead_decimals(&w.t, &w.table, &unknown);
    for t in quotes.iter().map(|q| q.token.clone()).chain(units) {
        if !out.iter().any(|(k, _)| k.eq_ignore_ascii_case(&t)) {
            let d = decimals_of(w, &t);
            out.push((t, d));
        }
    }
    out
}

#[cfg(test)]
mod frozen_tests {
    use super::*;

    fn held(id: &str, json: &str) -> eravon_scan::ledger::Held {
        eravon_scan::ledger::Held { entry_id: id.into(), bytes: json.as_bytes().to_vec(), value: eravon_galeed::canon::read(json.as_bytes()).expect("json"), block: 1, tx: String::new() }
    }

    fn ledger(entries: Vec<eravon_scan::ledger::Held>) -> eravon_scan::ledger::Ledger {
        eravon_scan::ledger::Ledger {
            root: String::new(),
            basis: Value::Null,
            narrow: vec![],
            records: vec![],
            not_anchors: vec![],
            unchecked: vec![],
            emitters: vec![],
            report: None,
            entries,
            lineage: Default::default(),
            discarded: vec![],
            untested: vec![],
            unadded: vec![],
            unread: vec![],
            unproved: vec![],
        }
    }

    #[test]
    fn a_judge_handed_on_to_a_key_with_no_document_reads_succeeded() {
        use eravon_galeed::book::{Accession, Declaration};
        let (old, new) = (format!("0x{}", "a1".repeat(20)), format!("0x{}", "c2".repeat(20)));
        let doc = format!(r#"{{"amanah":{{"entry_id":"0x{}"}},"issued":1790000000,"judge":"{old}","kind":"galeed.judge/1","ledger":{{"basis":{{"chains":[]}},"root":"{old}"}},"name":"乙","seal":[1,2]}}"#, "11".repeat(32));
        let document = doc.into_bytes();
        let word = format!("0x{}", eravon_galeed::hash::keccak256(&document).iter().map(|x| format!("{x:02x}")).collect::<String>());
        let logs = Logs {
            publications: vec![eravon_roster::adapter::Publication { emitter: old.clone(), block_number: 10, log_index: 0, word, document }],
            statuses: vec![],
            declarations: vec![Declaration { emitter: old.clone(), block_number: 20, log_index: 0, to: new.clone() }],
            accessions: vec![Accession { emitter: new.clone(), block_number: 21, log_index: 0, holder: old.clone(), root: old.clone() }],
        };
        let r = adapter::resolve_judge(&logs, &old);
        assert_eq!(handed_or_latest(&logs, &r).err(), Some(Absent::Succeeded { to: new.clone(), block: 21 }));
        let declared_only = Logs { accessions: vec![], ..logs.clone() };
        assert!(handed_or_latest(&declared_only, &adapter::resolve_judge(&declared_only, &old)).is_ok(), "declared only: its own document");
        let none = Logs::default();
        assert_eq!(handed_or_latest(&none, &adapter::resolve_judge(&none, &old)).err(), Some(Absent::NoDocument));
    }

    #[test]
    fn a_case_reads_the_covenant_it_froze_on_either_track() {
        let a = r#"{"body":{"text_md":"第四版","version":4},"entryType":"amanah"}"#;
        let b = r#"{"body":{"text_md":"第五版","version":5},"entryType":"amanah"}"#;
        let g = r#"{"body":{"text_md":"行会约法","version":2},"entryType":"amanah"}"#;
        let l = ledger(vec![held("0xaa", a), held("0xbb", b), held("0xcc", g)]);
        assert_eq!(frozen_in(&l, "0xAA"), Some((Some(4), Some("第四版".to_string()))), "named track: the entry the case froze, not the latest");
        let sha: String = eravon_galeed::hash::sha256("行会约法".as_bytes()).iter().map(|x| format!("{x:02x}")).collect();
        assert_eq!(frozen_in(&l, &format!("0x{sha}")), Some((Some(2), Some("行会约法".to_string()))), "guild track: the member's copy of that text");
        assert_eq!(frozen_in(&l, &format!("0x{}", "11".repeat(32))), None);
        let not_amanah = ledger(vec![held("0xaa", r#"{"body":{"text_md":"x"},"entryType":"judgment"}"#)]);
        assert_eq!(frozen_in(&not_amanah, "0xaa"), None, "only an amanah entry is a covenant");
    }
}

#[cfg(test)]
mod said_tests {
    use super::*;

    #[test]
    fn each_undecided_cause_reads_back_from_the_refusal_it_was_said_in() {
        for u in [Undecided::Unadded(vec![10]), Undecided::Unadded(vec![10, 424_242]), Undecided::Unread(vec![10]), Undecided::Unproved(3), Undecided::Stopped(12), Undecided::Absent] {
            let said = format!("判官 0x{} 的账本未能判定:{}", "ab".repeat(20), u.says());
            assert_eq!(Undecided::of_said(&said), Some(u.clone()), "victim: a buyer told a candidate is undecided without the cause or the chain to add: {said}");
        }
        assert_eq!(Undecided::of_said("判官账本存在严重错误"), None);
    }
}

#[cfg(test)]
mod law_tests {
    use super::*;

    fn view(ledger: Result<LedgerState, String>, version: Option<u64>) -> JudgeView {
        JudgeView {
            listed: String::new(),
            address: String::new(),
            trail: vec![],
            attempts: vec![],
            word: String::new(),
            bound: String::new(),
            block: 0,
            published: None,
            name: None,
            home: None,
            note_md: None,
            beyond: vec![],
            amanah: String::new(),
            root: String::new(),
            basis: Value::Null,
            version,
            text: None,
            accepting: true,
            ledger,
            quotes: vec![],
            decimals: vec![],
            records: None,
            needs_resign: false,
            resign_items: vec![],
        }
    }

    fn state(in_lineage: bool, amanah_found: bool) -> LedgerState {
        let undecided = (in_lineage && !amanah_found).then_some(Undecided::Absent);
        LedgerState { in_lineage, amanah_found, amanah_discarded: false, guild_track: false, broken: false, undecided, unadded: vec![], unread: vec![] }
    }

    fn ledger_holding(judge: &str, entry: &str, body: &str) -> eravon_scan::fast::Fast {
        let text = format!(r#"{{"body":{body},"entryType":"{}"}}"#, eravon_galeed::body::AMANAH);
        let value = eravon_galeed::canon::accept(text.as_bytes()).expect("a canonical entry");
        let held = eravon_scan::ledger::Held { entry_id: entry.to_string(), bytes: text.into_bytes(), value, block: 1, tx: String::new() };
        eravon_scan::fast::Fast::Read(eravon_scan::ledger::Ledger {
            root: String::new(),
            basis: Value::Null,
            narrow: vec![],
            records: vec![],
            not_anchors: vec![],
            unchecked: vec![],
            emitters: vec![],
            report: None,
            entries: vec![held],
            lineage: std::iter::once(judge.to_string()).collect(),
            discarded: vec![],
            untested: vec![],
            unadded: vec![],
            unread: vec![],
            unproved: vec![],
        })
    }

    #[test]
    fn a_covenant_that_says_it_is_a_guild_copy_is_no_personal_offer_and_a_personal_one_is_as_before() {
        let (judge, entry) = ("0x00000000000000000000000000000000000000d1", "0xaa");
        let personal = LedgerState::of(&ledger_holding(judge, entry, r#"{"quotes":[],"text_md":"rules","version":1}"#), judge, entry);
        assert_eq!((personal.amanah_found, personal.guild_track, personal.undecided.clone()), (true, false, None));
        assert!(personal.offers() && personal.gate(judge, entry).is_ok(), "victim: a judge with a personal covenant who is suddenly refused");
        let untracked_kind = LedgerState::of(&ledger_holding(judge, entry, r#"{"quotes":[],"text_md":"rules","track":{"kind":"personal"},"version":1}"#), judge, entry);
        assert!(untracked_kind.offers(), "only a track that says guild is a guild copy");
        let guild = LedgerState::of(&ledger_holding(judge, entry, r#"{"quotes":[],"text_md":"rules","track":{"kind":"guild","pointer":"galeed:guild:1:0x01"},"version":1}"#), judge, entry);
        assert!(guild.guild_track && !guild.offers(), "victim: a seller who signs a judge who sits only on a guild's track into terms, and a buyer who pays for it");
        assert_eq!(guild.undecided, None, "a guild copy is read, not undecided");
        assert_eq!(guild.gate(judge, entry).map_err(|e| e.0), Err(E_GUILD_TRACK));
        assert_eq!(view(Ok(guild), Some(1)).law(), Err(Unread::GuildTrack));
    }

    #[test]
    fn the_covenant_version_is_read_or_said_why_not() {
        assert_eq!(view(Ok(state(true, true)), Some(4)).law(), Ok(4));
        assert_eq!(view(Err("E_CHAIN_TRANSPORT:x".into()), None).law(), Err(Unread::Ledger("E_CHAIN_TRANSPORT:x".into())));
        assert_eq!(view(Ok(state(false, true)), Some(4)).law(), Err(Unread::Stranger), "a stranger's card offers nothing, its version included");
        assert_eq!(view(Ok(state(true, false)), None).law(), Err(Unread::Undecided), "the entry not found is undecided, never absent");
        assert_eq!(view(Ok(state(true, true)), None).law(), Err(Unread::NoVersion));
        let unadded = LedgerState { in_lineage: false, amanah_found: false, amanah_discarded: false, guild_track: false, broken: false, undecided: Some(Undecided::Unadded(vec![10])), unadded: vec![10], unread: vec![] };
        assert_eq!(view(Ok(unadded.clone()), None).law(), Err(Unread::Undecided), "a key the unadded chain may hand on to is not a stranger");
        assert_eq!(unadded.gate("0xj", "0xa").map_err(|e| e.0), Err(E_LEDGER_UNDECIDED));
        let broken = LedgerState { broken: true, ..state(true, true) };
        assert_eq!(view(Ok(broken.clone()), Some(4)).law(), Err(Unread::Broken));
        assert_eq!(broken.gate("0xj", "0xa").map_err(|e| e.0), Err(E_LEDGER_BROKEN));
        assert_eq!(state(false, true).gate("0xj", "0xa").map_err(|e| e.0), Err(E_JUDGE_LINEAGE));
        assert_eq!(state(true, false).gate("0xj", "0xa").map_err(|e| e.0), Err(E_LEDGER_UNDECIDED));
        assert!(state(true, true).gate("0xj", "0xa").is_ok());
    }
}
