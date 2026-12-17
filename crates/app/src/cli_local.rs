use crate::action::{Action, Applied};
use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::shell::Shell;
use eravon_cli::deskport::Asked;
use eravon_cli::fault::{Fault as Cf, R};
use eravon_literals::json::Out;

fn arg<'a>(a: &'a Asked, k: &str) -> Option<&'a str> {
    a.args.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str()).filter(|v| !v.trim().is_empty())
}

fn need<'a>(a: &'a Asked, k: &str) -> R<&'a str> {
    arg(a, k).ok_or_else(|| Cf::Arg(format!("要 --{k}")))
}

fn whole(a: &Asked, k: &str) -> R<Option<u64>> {
    arg(a, k).map(|v| v.trim().parse::<u64>().map_err(|_| Cf::Arg(format!("--{k} 要整数:{v}")))).transpose()
}

pub fn bare(verb: &str) -> &str {
    eravon_cli::verbwire::split(verb).map_or(verb, |(_, v)| v)
}

pub fn action_of(a: &Asked) -> R<Action> {
    Ok(match bare(&a.verb) {
        "chain-list" => Action::ListChains,
        v @ ("chain-check" | "chain-add") => {
            let nodes = eravon_cli::deskops::home::nodes_of(arg(a, "nodes").unwrap_or_default());
            let coins = eravon_cli::deskops::home::nodes_of(arg(a, "coins").unwrap_or_default());
            let cells = eravon_cli::deskops::chain::cells_of(arg(a, "preset"), arg(a, "chain-kind"), whole(a, "chain")?, arg(a, "label"), whole(a, "from-block")?, &nodes, arg(a, "token"), &coins).map_err(|n| n.fault())?;
            if v == "chain-add" { Action::AddChain { cells } } else { Action::CheckChain { cells } }
        }
        "chain-remove" => Action::RemoveChain { chain: need(a, "chain")?.to_string() },
        "chain-home" => Action::House(Act::with(Step::SetChainHome, &[("chain", need(a, "chain")?)])),
        "settings-endpoints" => {
            let on = endpoints_chain(a)?;
            let specs = eravon_cli::deskops::home::endpoint_specs(on, &eravon_cli::deskops::home::nodes_of(need(a, "nodes")?)).map_err(|n| n.fault())?;
            Action::SetEndpoints { specs }
        }
        "settings-rest-add" => {
            let path = need(a, "rest-key-file")?;
            let key = std::fs::read_to_string(path).map_err(|e| Cf::Io(format!("{path}:{e}")))?;
            Action::AddRest { chain: need(a, "chain")?.to_string(), base: need(a, "base")?.to_string(), key: crate::secret::Secret::of(key.trim()) }
        }
        "settings-rest-remove" => Action::RemoveRest { chain: need(a, "chain")?.to_string(), base: need(a, "base")?.to_string() },
        "settings-log-index-add" => Action::AddLogIndex { chain: need(a, "chain")?.to_string(), url: need(a, "url")?.to_string() },
        "settings-log-index-remove" => Action::RemoveLogIndex { chain: need(a, "chain")?.to_string(), url: need(a, "url")?.to_string() },
        "settings-rest-mode" => Action::SetRestMode { on: match need(a, "on")? {
            "true" => true,
            "false" => false,
            x => return Err(Cf::Arg(format!("--on 只收 true 或 false,给的是 {x:?}"))),
        } },
        "settings-log-asks" => Action::SetLogAsks { n: whole(a, "asks")?.ok_or_else(|| Cf::Arg("要 --asks".into()))? },
        "face-consent" => Action::FaceConsent { identity: need(a, "identity")?.to_string(), role: role_of(need(a, "role")?)?, pin: crate::secret::Secret::default() },
        "home-measure" => Action::Measure,
        "home-change" => Action::ChangeHome { root: need(a, "new-home")?.to_string() },
        "home-move" => Action::MigrateHome { to: need(a, "new-home")?.to_string() },
        "self-check" => Action::SelfCheck,
        "update-check" => Action::CheckUpdate,
        "update-fetch" => Action::FetchUpdate,
        "update-cancel" => Action::CancelUpdate,
        "update-install" => Action::OpenUpdate,
        v @ ("settings-update-check" | "settings-update-fetch") => {
            let on = match need(a, "on")? {
                "true" => true,
                "false" => false,
                x => return Err(Cf::Arg(format!("--on 只收 true 或 false,给的是 {x:?}"))),
            };
            if v == "settings-update-check" { Action::SetUpdateCheck { on } } else { Action::SetUpdateFetch { on } }
        }
        "wallet-balance" | "wallet-tx" => Action::House(Act::of(Step::WlReload)),
        "note-list" => Action::House(Act::of(Step::HomeRefresh)),
        "wallet-send" | "withdraw-to" => Action::House(send_act(a)),
        "wallet-bridge" => Action::House(bridge_act(a)),
        "wallet-bridge-next" => Action::House(next_act(a)),
        "wallet-quote" => Action::House(swap_act(a, Step::WlQuote)?),
        "wallet-swap" => Action::House(swap_act(a, Step::WlSwap)?),
        "wallet-wrap" => Action::House(swap_act(a, Step::WlWrap)?),
        "wallet-unwrap" => Action::House(swap_act(a, Step::WlUnwrap)?),
        "wallet-allowance-revoke" => Action::House(swap_act(a, Step::WlRevoke)?),
        "wallet-swap-cancel" => Action::House(cancel_act(a)),
        "wallet-flows" => Action::House(match (arg(a, "tx"), arg(a, "scan")) {
            (Some(tx), _) => Act::with(Step::FlowList, &[("tx", tx), ("from-chain", need(a, "from-chain")?)]),
            (None, Some(v)) => Act::with(Step::FlowList, &[("scan", v)]),
            (None, None) => Act::of(Step::FlowList),
        }),
        "receipt-paste" if a.seat == eravon_store::vault::Seat::Seller => {
            let file = |n: &str| -> R<Option<String>> {
                match arg(a, n) {
                    None => Ok(None),
                    Some(p) => {
                        let b = eravon_cli::home::read_bounded(p).map_err(|e| Cf::Arg(format!("--{n} {p}:{}", e.detail())))?;
                        String::from_utf8(b).map(Some).map_err(|_| Cf::Arg(format!("--{n} {p} 不是文本")))
                    }
                }
            };
            match (arg(a, "listing"), arg(a, "terms")) {
                (Some(_), None) => return Err(Cf::Arg("要 --terms(条款档),与 --listing 一起给;两份都不给时取本机商品归档".into())),
                (None, Some(_)) => return Err(Cf::Arg("要 --listing(清单档),与 --terms 一起给;两份都不给时取本机商品归档".into())),
                _ => {}
            }
            let text = need(a, "receipt")?;
            let v = match eravon_cli::home::read_bounded(&text) {
                Ok(b) => String::from_utf8(b).map_err(|_| Cf::Arg(format!("--receipt {text} 不是文本")))?,
                Err(_) => text.to_string(),
            };
            let mut ps = vec![("v", v)];
            for (n, x) in [("listing", file("listing")?), ("terms", file("terms")?), ("id", arg(a, "id").map(str::to_string)), ("wait", arg(a, "wait").map(str::to_string)), ("gas-limit", arg(a, "gas-limit").map(str::to_string)), ("max-fee", arg(a, "max-fee").map(str::to_string)), ("priority-fee", arg(a, "priority-fee").map(str::to_string))] {
                if let Some(x) = x {
                    ps.push((n, x));
                }
            }
            let refs: Vec<(&str, &str)> = ps.iter().map(|(k, v)| (*k, v.as_str())).collect();
            Action::House(Act::with(Step::OrderPaste, &refs))
        }
        "order-label" => {
            let mut v = vec![("instance", need(a, "instance")?), ("label", arg(a, "label").unwrap_or_default())];
            if let Some(r) = arg(a, "role") {
                v.push(("role", r));
            }
            Action::House(Act::with(Step::OrderLabel, &v))
        }
        v @ ("book-list" | "book-add" | "book-rename" | "book-readdress" | "book-remove") => {
            let step = Step::of(v).ok_or_else(|| Cf::Arg(format!("不是本机动词:{v}")))?;
            let names: &[&str] = match v {
                "book-list" => &["q"],
                "book-add" => &["to", "instance", "label"],
                "book-rename" => &["to", "label"],
                "book-readdress" => &["was", "to"],
                _ => &["to"],
            };
            let pairs: Vec<(&str, &str)> = names.iter().filter_map(|k| a.args.iter().find(|(n, _)| n == k).map(|(_, x)| (*k, x.as_str()))).collect();
            Action::House(Act::with(step, &pairs))
        }
        v if v.starts_with("message-") || v.starts_with("settings-messages") || v.starts_with("settings-inbox-") || v.starts_with("settings-files-") => {
            let step = match v {
                "message-lines" => Step::MsgLines,
                "message-list" => Step::MsgList,
                "message-inbox" => Step::MsgInbox,
                "message-status" => Step::MsgStatus,
                "message-read" => Step::MsgRead,
                "message-send" => Step::MsgSend,
                "message-send-file" => Step::MsgSendFile,
                "message-resend" => Step::MsgResend,
                "message-fetch" => Step::MsgFetch,
                "message-mute" => Step::MsgMute,
                "message-receiving" => Step::MsgReceiving,
                "message-evidence" => Step::MsgEvidence,
                "settings-messages" => Step::SetMessages,
                "settings-inbox-add" => Step::SetInboxAdd,
                "settings-inbox-remove" => Step::SetInboxRemove,
                "settings-files-add" => Step::SetFilesAdd,
                "settings-files-remove" => Step::SetFilesRemove,
                other => return Err(Cf::Arg(format!("不是本机动词:{other}"))),
            };
            let names = ["instance", "line", "text", "file", "message", "messages", "after", "count", "unread", "through", "out", "on", "url", "check", "send", "gas-limit", "max-fee", "priority-fee", "wait"];
            let pairs: Vec<(&str, &str)> = names.iter().filter_map(|k| a.args.iter().find(|(n, _)| n == k).map(|(_, x)| (*k, x.as_str()))).collect();
            Action::House(Act::with(step, &pairs))
        }
        other => return Err(Cf::Arg(format!("不是本机动词:{other}"))),
    })
}

fn post_out(shell: &Shell, a: &Asked) -> R<Out> {
    match shell.desk.post.said.clone() {
        Some(Ok(o)) => Ok(o),
        Some(Err(e)) => {
            let (name, detail) = e.split_once(": ").unwrap_or((e.as_str(), ""));
            Err(Cf::Down { layer: "desk", token: name.to_string(), why: detail.to_string() })
        }
        None => Err(lost(bare(&a.verb))),
    }
}

fn send_act(a: &Asked) -> Act {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for (k, v) in &a.args {
        let name = match k.as_str() {
            "to-again" => "again",
            "amount" => "units",
            "amount-text" => "amount",
            x if crate::house::exec::wallet::SEND_FLAGS.contains(&x) || x == "chain" => x,
            _ => continue,
        };
        pairs.push((name.to_string(), v.clone()));
    }
    if !pairs.iter().any(|(k, _)| k == "send") {
        pairs.push(("send".to_string(), "false".to_string()));
    }
    Act { step: Step::WlSend, args: pairs }
}

pub const UNCARRIED: &str = "E_V_ARG";

fn swap_act(a: &Asked, step: Step) -> R<Act> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for (k, v) in &a.args {
        let name = match k.as_str() {
            "amount" => "units",
            "amount-text" => "amount",
            x @ ("chain" | "from-token" | "to-token" | "slippage-bps" | "deadline-mins" | "via" | "token" | "flow") => x,
            x @ "gasless" if matches!(step, Step::WlQuote | Step::WlSwap) => x,
            x if crate::house::exec::wallet::SEND_FLAGS.contains(&x) && x != "to" => x,
            x if CARRIED_ELSEWHERE.contains(&x) => continue,
            x => return Err(Cf::Down { layer: "desk", token: UNCARRIED.into(), why: format!("--{x} is not taken by {}", bare(&a.verb)) }),
        };
        pairs.push((name.to_string(), v.clone()));
    }
    if step != Step::WlQuote && !pairs.iter().any(|(k, _)| k == "send") {
        pairs.push(("send".to_string(), "false".to_string()));
    }
    Ok(Act { step, args: pairs })
}

const CARRIED_ELSEWHERE: [&str; 6] = ["address", "endpoint", "proxy", "roots", "table", "registry"];

fn cancel_act(a: &Asked) -> Act {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for k in ["flow", "send"] {
        if let Some(v) = arg(a, k) {
            pairs.push((k.to_string(), v.to_string()));
        }
    }
    if !pairs.iter().any(|(k, _)| k == "send") {
        pairs.push(("send".to_string(), "false".to_string()));
    }
    Act { step: Step::WlSwapCancel, args: pairs }
}

fn bridge_act(a: &Asked) -> Act {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for (k, v) in &a.args {
        let name = match k.as_str() {
            "amount" => "units",
            "amount-text" => "amount",
            x @ ("from-chain" | "to-chain") => x,
            x @ "token" => x,
            x if crate::house::exec::wallet::SEND_FLAGS.contains(&x) && x != "to" => x,
            _ => continue,
        };
        pairs.push((name.to_string(), v.clone()));
    }
    if !pairs.iter().any(|(k, _)| k == "send") {
        pairs.push(("send".to_string(), "false".to_string()));
    }
    Act { step: Step::FlowDeposit, args: pairs }
}

fn next_act(a: &Asked) -> Act {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for (k, v) in &a.args {
        let name = match k.as_str() {
            x @ "flow" => x,
            x if crate::house::exec::wallet::SEND_FLAGS.contains(&x) && x != "to" && x != "token" => x,
            _ => continue,
        };
        pairs.push((name.to_string(), v.clone()));
    }
    if !pairs.iter().any(|(k, _)| k == "send") {
        pairs.push(("send".to_string(), "false".to_string()));
    }
    Act { step: Step::FlowNext, args: pairs }
}

fn flows_out(shell: &Shell, a: &Asked) -> R<Out> {
    let f = shell.desk.sh.flows.as_ref().ok_or_else(|| lost(bare(&a.verb)))?;
    let said = |s: &crate::house::seller::Said| Cf::Down { layer: "desk", token: s.name.clone(), why: s.detail.clone() };
    let rows = match &f.rows {
        Some(Ok(r)) => Out::A(
            r.iter()
                .map(|x| match x.out() {
                    Out::O(mut m) => {
                        m.push(("claim", crate::house::flows::claim_out(&crate::house::flows::row_view(shell, crate::lang::lang(), x))));
                        m.sort_by(|a, b| a.0.cmp(b.0));
                        Out::O(m)
                    }
                    other => other,
                })
                .collect(),
        ),
        Some(Err(s)) => return Err(said(s)),
        None => return Err(lost(bare(&a.verb))),
    };
    let mut m = vec![("flows", rows)];
    if let Some(tx) = arg(a, "tx") {
        match &f.found {
            Some((_, t, Ok(id))) if t.eq_ignore_ascii_case(tx.trim()) => m.push(("found", Out::S(id.clone()))),
            Some((_, t, Err(s))) if t.eq_ignore_ascii_case(tx.trim()) => return Err(said(s)),
            _ => return Err(lost(bare(&a.verb))),
        }
    }
    if arg(a, "scan") == Some("true") {
        match &f.scanned {
            Some(Ok(s)) => m.push(("scanned", Out::A(s.iter().map(eravon_wallet::flows::Scanned::out).collect()))),
            Some(Err(s)) => return Err(said(s)),
            None => return Err(lost(bare(&a.verb))),
        }
    }
    Ok(ok(m))
}

pub fn pen(act: &Action) -> bool {
    !matches!(act, Action::ListChains | Action::CheckChain { .. } | Action::FaceConsent { .. } | Action::Measure | Action::SelfCheck)
}

fn role_of(given: &str) -> R<String> {
    let roles = eravon_vault::sign::CONSENT_ROLES;
    roles.iter().find(|r| **r == given.trim()).map(|r| r.to_string()).ok_or_else(|| Cf::Arg(format!("--role 只收 {}:给的是 {given:?}", roles.join("、"))))
}

pub fn update_cancellable(shell: &Shell) -> bool {
    matches!(shell.update.phase, crate::update::Phase::Fetching(_)) && crate::task::stage(crate::task::Kind::UpdateFetch).unwrap_or_default().at != crate::update::VERIFYING
}

pub fn gate_apply(shell: &mut Shell, act: Action) -> Applied {
    if matches!(act, Action::CancelUpdate) && !update_cancellable(shell) {
        return Applied::Update(crate::update::Did::Nothing);
    }
    joined(&act, crate::action::apply(shell, act.clone()))
}

pub fn joined(act: &Action, got: Applied) -> Applied {
    match (act, got) {
        (Action::Measure, Applied::Refused(crate::task::Kind::Archive)) => Applied::Started(crate::task::Kind::Archive),
        (_, got) => got,
    }
}

pub fn process_word(at_desk: bool) -> &'static str {
    if at_desk { "desktop" } else { "command-line" }
}

pub fn refused(f: &crate::fault::Fault) -> Cf {
    let token = f.which().map_or_else(|| format!("E_{}", f.class().as_str()), |k| format!("E_{}", k.as_str()));
    Cf::Down { layer: "desk", token, why: if f.tail().is_empty() { f.human().to_string() } else { f.tail().to_string() } }
}

fn checked_out(shell: &Shell, add: bool) -> R<Out> {
    let lost = || Cf::Down { layer: "desk", token: "E_OUTCOME_LOST".into(), why: "chain-check".into() };
    let (chain, p) = shell.desk.chain_last.clone().ok_or_else(lost)?;
    let saved = || match &shell.desk.chain_saved {
        Some(Ok(_)) => Ok(()),
        Some(Err(s)) => Err(Cf::Down { layer: "desk", token: s.name.clone(), why: s.detail.clone() }),
        None => Err(lost()),
    };
    if let Some((_, w)) = shell.desk.wallet_check.as_ref().filter(|(_, w)| w.chain == chain) {
        if add && !w.passed() {
            let s = crate::house::said_fault(&crate::action::chain::wallet_fault(w));
            return Err(Cf::Down { layer: "desk", token: s.name, why: s.detail });
        }
        if add {
            saved()?;
        }
        return Ok(Out::O(vec![("added", Out::B(add)), ("blockMs", w.block_ms.map_or(Out::Null, Out::N)), ("chainId", Out::N(chain)), ("ok", Out::B(true)), ("passed", Out::B(w.passed())), ("wallet", w.out())]));
    }
    let passed = eravon_cli::deskops::chain::passed(&p);
    if add && !passed {
        let token = if eravon_cli::deskops::chain::unreached(&p) { "E_UNREACHABLE" } else { eravon_cli::deskops::chain::E_CONTRACT_CHECK };
        return Err(Cf::Down { layer: "desk", token: token.into(), why: eravon_cli::deskops::chain::failed_words(&p).join(" · ") });
    }
    if add {
        saved()?;
    }
    Ok(Out::O(vec![
        ("added", Out::B(add)),
        ("blockMs", p.block_ms.map_or(Out::Null, Out::N)),
        ("chainId", Out::N(chain)),
        ("contracts", eravon_cli::deskops::chain::verdicts_out(&p)),
        ("guildLane", p.guild_lane.map_or(Out::Null, Out::B)),
        ("ok", Out::B(true)),
        ("passed", Out::B(passed)),
    ]))
}

fn measured(shell: &Shell) -> R<Out> {
    if let Some(f) = shell.failed.get(&crate::task::Kind::Archive) {
        return Err(refused(f));
    }
    let read = shell.archive.as_ref().ok_or_else(|| Cf::Down { layer: "desk", token: "E_OUTCOME_LOST".into(), why: "home-measure".into() })?;
    Ok(ok(vec![("bytes", Out::N(read.bytes)), ("items", shell.items_now.map_or(Out::Null, Out::N)), ("records", Out::N(read.records as u64))]))
}

fn checked(shell: &Shell, a: &Asked) -> R<Out> {
    if let Some(f) = shell.failed.get(&crate::task::Kind::SelfCheck) {
        return Err(refused(f));
    }
    let r = shell.last.as_ref().ok_or_else(|| Cf::Down { layer: "desk", token: "E_OUTCOME_LOST".into(), why: "self-check".into() })?;
    let faces = r.faces.iter().map(|f| Out::O(vec![("bytes", Out::N(f.bytes)), ("file", Out::S(f.file.to_string())), ("place", Out::S(f.place.to_string())), ("role", Out::S(f.role.to_string()))])).collect();
    Ok(ok(vec![
        ("faces", Out::A(faces)),
        ("marks", Out::N(r.marks as u64)),
        ("missing", Out::A(r.missing.iter().map(|m| Out::S(m.to_string())).collect())),
        ("pid", Out::N(u64::from(std::process::id()))),
        ("process", Out::S(process_word(a.at_desk).to_string())),
        ("sink", Out::S(r.sink.clone())),
        ("traceLines", r.trace_lines.map_or(Out::Null, |n| Out::N(n as u64))),
    ]))
}

fn ok(mut m: Vec<(&'static str, Out)>) -> Out {
    m.push(("ok", Out::B(true)));
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

pub const E_DESK_STEP: &str = "E_DESK_STEP";

pub fn step_refused(said: &str) -> Cf {
    let token = said.split_once(':').map(|(t, _)| t.trim()).filter(|t| t.len() > 2 && t.starts_with("E_") && t.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_'));
    Cf::Down { layer: "desk", token: token.unwrap_or(E_DESK_STEP).to_string(), why: said.to_string() }
}

fn lost(verb: &str) -> Cf {
    Cf::Down { layer: "desk", token: "E_OUTCOME_LOST".into(), why: verb.to_string() }
}

fn said_fault(o: &Out) -> Option<Cf> {
    let Out::O(m) = o else { return None };
    let s = |k: &str| m.iter().find(|(n, _)| *n == k).and_then(|(_, v)| if let Out::S(x) = v { Some(x.clone()) } else { None });
    let (name, detail) = (s("name")?, s("detail")?);
    Some(Cf::Down { layer: "desk", token: name, why: detail })
}

fn rows_of(o: Out) -> Vec<(&'static str, Out)> {
    match o {
        Out::O(m) => m,
        _ => Vec::new(),
    }
}

fn taken(m: &mut Vec<(&'static str, Out)>, k: &str) -> Option<Out> {
    m.iter().position(|(n, _)| *n == k).map(|i| m.remove(i).1)
}

const BALANCE_CELLS: [&str; 7] = ["chains", "coins", "formers", "me", "native", "nativeText", "worth"];

fn wallet_out(shell: &Shell, a: &Asked) -> R<Out> {
    let verb = bare(&a.verb);
    let w = shell.desk.sh.wallet.as_ref().ok_or_else(|| lost(verb))?;
    if verb == "wallet-tx" {
        let txs = w.txs_out(true).ok_or_else(|| lost(verb))?;
        let Out::A(list) = txs else { return Err(said_fault(&txs).unwrap_or_else(|| lost(verb))) };
        let list = match arg(a, "tx") {
            None => list,
            Some(h) => {
                let one: Vec<Out> = list.into_iter().filter(|t| matches!(t, Out::O(x) if x.iter().any(|(k, v)| *k == "hash" && matches!(v, Out::S(s) if s.eq_ignore_ascii_case(h.trim()))))).collect();
                if one.is_empty() {
                    return Err(Cf::Down { layer: "desk", token: eravon_cli::buyer::E_WALLET_NO_TX.into(), why: h.trim().to_string() });
                }
                one
            }
        };
        return Ok(ok(vec![("txs", Out::A(list))]));
    }
    let m = rows_of(w.rows());
    if w.purses.is_empty() {
        if let Some(f) = m.iter().find(|(k, _)| *k == "native").and_then(|(_, v)| said_fault(v)) {
            return Err(f);
        }
    }
    let token = arg(a, "token").map(|t| t.trim().to_ascii_lowercase());
    let cells: Vec<(&'static str, Out)> = m.into_iter().filter(|(k, _)| BALANCE_CELLS.contains(k)).map(|(k, v)| match token.as_deref() {
        Some(t) => only_coin(k, v, t),
        None => (k, v),
    }).collect();
    let asked = whole(a, "chain")?;
    let unread: Vec<u64> = unread_chains(&cells).into_iter().filter(|c| asked.is_none_or(|x| x == *c)).collect();
    if unread.is_empty() {
        return Ok(ok(cells));
    }
    let mut m = cells;
    m.push(("ok", Out::B(false)));
    m.push(("token", Out::S(eravon_cli::shared::E_UNCHECKED.to_string())));
    m.push(("detail", Out::S(eravon_cli::shared::unread_said(&unread))));
    m.sort_by(|a, b| a.0.cmp(b.0));
    Ok(Out::O(m))
}

const NO_COIN_HERE: &str = "E_A1_ABI";

fn unread_chains(cells: &[(&'static str, Out)]) -> Vec<u64> {
    let Some((_, Out::A(chains))) = cells.iter().find(|(k, _)| *k == "chains") else { return Vec::new() };
    let bad = |v: Option<&Out>| v.is_some_and(|x| said_fault(x).is_some());
    chains
        .iter()
        .filter_map(|c| {
            let Out::O(x) = c else { return None };
            let get = |k: &str| x.iter().find(|(n, _)| *n == k).map(|(_, v)| v);
            let id = match get("chainId") {
                Some(Out::N(n)) => *n,
                _ => 0,
            };
            let coins = match get("coins") {
                Some(Out::A(cs)) => cs.iter().any(|c| matches!(c, Out::O(m) if m.iter().find(|(n, _)| *n == "have").and_then(|(_, v)| said_fault(v)).is_some_and(|f| !matches!(&f, Cf::Down { token, .. } if token == NO_COIN_HERE)))),
                _ => false,
            };
            (bad(get("native")) || coins).then_some(id)
        })
        .collect()
}

fn is_coin(c: &Out, token: &str) -> bool {
    matches!(c, Out::O(x) if x.iter().any(|(k, v)| *k == "token" && matches!(v, Out::S(s) if s.eq_ignore_ascii_case(token))))
}

fn only_coin(k: &'static str, v: Out, token: &str) -> (&'static str, Out) {
    let is = |c: &Out| is_coin(c, token);
    let v = match (k, v) {
        ("coins", Out::A(cs)) => Out::A(cs.into_iter().filter(is).collect()),
        (_, Out::A(list)) => Out::A(list.into_iter().map(|x| only_coin("", x, token).1).collect()),
        (_, Out::O(m)) => Out::O(m.into_iter().map(|(k, x)| only_coin(k, x, token)).collect()),
        (_, other) => other,
    };
    (k, v)
}

fn notes_out(shell: &Shell, a: &Asked) -> R<Out> {
    let verb = bare(&a.verb);
    let rows = match a.seat {
        eravon_store::vault::Seat::Buyer => shell.desk.sh.buyer_home.as_ref().map(|h| h.rows()),
        eravon_store::vault::Seat::Seller => shell.desk.sh.seller.home.as_ref().map(|h| h.rows()),
    };
    let mut m = rows_of(rows.ok_or_else(|| lost(verb))?);
    let notes = taken(&mut m, "notes").ok_or_else(|| lost(verb))?;
    let messages = crate::house::post::page::count_here(&shell.desk.data, &shell.desk.addr);
    match notes {
        Out::A(_) => Ok(ok(vec![("messages", Out::N(messages)), ("notes", notes)])),
        other => Err(said_fault(&other).unwrap_or_else(|| lost(verb))),
    }
}

fn book_out(shell: &Shell, a: &Asked) -> R<Out> {
    let b = shell.desk.sh.addrbook.as_ref().ok_or_else(|| lost(bare(&a.verb)))?;
    if let Some(Err((n, d))) = &b.entries {
        return Err(Cf::Down { layer: "desk", token: n.clone(), why: d.clone() });
    }
    let q = arg(a, "q").unwrap_or_default();
    Ok(ok(vec![("entries", Out::A(b.hits(q).iter().map(crate::house::addrbook::hit_out).collect()))]))
}

fn wrote_out(shell: &Shell, a: &Asked) -> R<Out> {
    let (address, label) = shell.desk.book_wrote.clone().ok_or_else(|| lost(bare(&a.verb)))?;
    Ok(ok(vec![("address", Out::S(address)), ("label", Out::S(label))]))
}

fn homed_out(shell: &Shell, a: &Asked) -> R<Out> {
    let h = shell.desk.chain_homed.as_ref().ok_or_else(|| lost(bare(&a.verb)))?;
    let others = h.others.iter().map(|o| Out::O(vec![("address", Out::S(o.address.clone())), ("moved", Out::B(o.moved)), ("seat", Out::S(o.seat.to_string())), ("skipped", o.skipped.clone().map_or(Out::Null, Out::S))])).collect();
    Ok(ok(vec![("chainId", Out::N(h.chain)), ("home", Out::B(true)), ("moved", Out::B(h.moved)), ("others", Out::A(others))]))
}

fn pasted_out(shell: &Shell, a: &Asked) -> R<Out> {
    let o = shell.desk.sh.seller.orders.as_ref();
    match o.and_then(|o| o.pasted.as_ref()) {
        Some(p) => Ok(ok(eravon_cli::seller::pasted_rows(&p.order, p.chain, p.sent.as_deref(), p.opens))),
        None => match o.and_then(|o| o.said.as_ref()).filter(|s| s.tone == eravon_cli::deskops::said::Tone::Bad) {
            Some(s) => Err(Cf::Down { layer: "desk", token: s.name.clone(), why: s.detail.clone() }),
            None => Err(lost(bare(&a.verb))),
        },
    }
}

fn quoted_out(shell: &Shell, a: &Asked) -> R<Out> {
    let Some(w) = shell.desk.sh.wallet.as_ref() else { return Err(lost("wallet-quote")) };
    if arg(a, "gasless") == Some("true") {
        return match &w.gl_quote {
            Some((_, Ok(o))) => Ok(eravon_cli::answer::ok(vec![("quote", o.out())])),
            Some((_, Err(e))) => Err(Cf::Down { layer: "desk", token: e.name.clone(), why: e.detail.clone() }),
            None => Err(lost("wallet-quote")),
        };
    }
    let bps = a.args.iter().find(|(k, _)| k == "slippage-bps").and_then(|(_, v)| v.parse::<u32>().ok()).unwrap_or(eravon_literals::constants::SLIPPAGE_DEFAULT_BPS);
    crate::house::swap::quote_out(w, bps).map(|o| eravon_cli::answer::ok(vec![("quote", o)])).map_err(|e| eravon_cli::fault::Fault::Down { layer: "desk", token: e.name, why: e.detail })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Took {
    Wallet,
    Notes,
    Sent,
    Quote,
    Flows,
    Book,
    Pasted,
    Wrote,
    Homed,
    Post,
}

fn took(verb: &str) -> Option<Took> {
    Some(match verb {
        "wallet-balance" | "wallet-tx" => Took::Wallet,
        "note-list" => Took::Notes,
        "wallet-send" | "withdraw-to" | "wallet-bridge" | "wallet-bridge-next" | "wallet-swap" | "wallet-wrap" | "wallet-unwrap" | "wallet-allowance-revoke" | "wallet-swap-cancel" => Took::Sent,
        "wallet-quote" => Took::Quote,
        "wallet-flows" => Took::Flows,
        "book-list" => Took::Book,
        "receipt-paste" => Took::Pasted,
        "book-add" | "book-rename" | "book-readdress" | "book-remove" | "order-label" => Took::Wrote,
        "chain-home" => Took::Homed,
        v if v.starts_with("message-") || v == "settings-messages" || v.starts_with("settings-inbox-") || v.starts_with("settings-files-") => Took::Post,
        _ => return None,
    })
}

fn house_out(shell: &Shell, a: &Asked) -> R<Out> {
    match took(bare(&a.verb)) {
        Some(Took::Wallet) => wallet_out(shell, a),
        Some(Took::Notes) => notes_out(shell, a),
        Some(Took::Sent) => shell.desk.sh.wallet.as_ref().and_then(|w| w.sent_out.clone()).unwrap_or_else(|| Err(lost(bare(&a.verb)))),
        Some(Took::Quote) => quoted_out(shell, a),
        Some(Took::Flows) => flows_out(shell, a),
        Some(Took::Book) => book_out(shell, a),
        Some(Took::Pasted) => pasted_out(shell, a),
        Some(Took::Homed) => homed_out(shell, a),
        Some(Took::Wrote) => wrote_out(shell, a),
        Some(Took::Post) => post_out(shell, a),
        None => Err(lost(bare(&a.verb))),
    }
}

pub const E_UPDATE_NONE: &str = "E_UPDATE_NONE";

fn update_phase(shell: &Shell) -> (&'static str, Option<crate::update::Version>, Option<String>) {
    use crate::update::Phase;
    match &shell.update.phase {
        Phase::Unknown => ("unknown", None, None),
        Phase::Current => ("current", None, None),
        Phase::Unreached => ("unreached", None, None),
        Phase::NoPackage(v) => ("noPackage", Some(*v), None),
        Phase::Found(r) => ("found", Some(r.version), None),
        Phase::Fetching(r) => ("fetching", Some(r.version), None),
        Phase::Ready(r) => ("ready", Some(r.version), Some(r.path.display().to_string())),
        Phase::Failed { release, sums: true } => ("sumsFailed", Some(release.version), None),
        Phase::Failed { release, sums: false } => ("chainFailed", Some(release.version), None),
        Phase::Unverified(r) => ("unverified", Some(r.version), None),
    }
}

fn update_checking(shell: &Shell) -> bool {
    shell.tasks.in_flight(crate::task::Kind::UpdateCheck)
}

pub fn update_rows(shell: &Shell) -> Vec<(&'static str, Out)> {
    let (phase, version, path) = update_phase(shell);
    vec![
        ("autoCheck", Out::B(shell.machine.update_check)),
        ("autoFetch", Out::B(shell.machine.update_fetch)),
        ("checking", Out::B(update_checking(shell))),
        ("package", path.map_or(Out::Null, Out::S)),
        ("phase", Out::S(phase.to_string())),
        ("version", version.map_or(Out::Null, |v| Out::S(crate::update::shown(v)))),
    ]
}

fn update_out(shell: &Shell, did: Option<&crate::update::Did>) -> Out {
    let mut m = update_rows(shell);
    if let Some(d) = did {
        m.push(("did", Out::S(d.word().to_string())));
    }
    ok(m)
}

fn endpoints_chain(a: &Asked) -> R<u64> {
    if let Some(c) = whole(a, "chain")? {
        return Ok(c);
    }
    let home = eravon_vault::store::home_settings(&a.data, &a.who).map_err(|e| Cf::Down { layer: "desk", token: e.name().to_string(), why: e.detail() })?.unwrap_or_default();
    eravon_vault::store::nodes_chain(&home, whole(a, "chain")?).map_err(|e| Cf::Down { layer: "desk", token: e.name().to_string(), why: e.detail() })
}

pub fn answer(shell: &Shell, a: &Asked, got: &Applied) -> R<Out> {
    let chain = || arg(a, "chain").and_then(|c| c.trim().parse::<u64>().ok()).unwrap_or_default();
    match got {
        Applied::House(Err(said)) => Err(step_refused(said)),
        Applied::House(Ok(_)) => house_out(shell, a),
        Applied::Trouble(f) => Err(refused(f)),
        Applied::Refused(k) => Err(Cf::Down { layer: "desk", token: "E_IN_FLIGHT".into(), why: k.as_str().to_string() }),
        Applied::ChainsListed(_) => Ok(ok(match eravon_cli::deskops::chain::list_out(&shell.settings, |c| eravon_vault::chains::here_on(&a.data, &a.who, c), |c| shell.desk.sh.left_on(c)) {
            Out::O(m) => m,
            other => vec![("chains", other)],
        })),
        Applied::Started(crate::task::Kind::ChainCheck) => checked_out(shell, bare(&a.verb) == "chain-add"),
        Applied::ChainRemoved { chain } => Ok(ok(vec![("chainId", Out::N(*chain)), ("removed", Out::B(true))])),
        Applied::RestAdded { base } | Applied::RestKeyed { base } => Ok(ok(vec![("base", Out::S(base.clone())), ("chainId", Out::N(chain())), ("added", Out::B(true))])),
        Applied::RestRemoved { left } => Ok(ok(vec![("chainId", Out::N(chain())), ("base", Out::S(arg(a, "base").unwrap_or_default().to_string())), ("left", Out::N(*left as u64))])),
        Applied::LogIndexAdded { url, added } => Ok(ok(vec![("added", Out::B(*added)), ("chainId", Out::N(chain())), ("url", Out::S(url.clone()))])),
        Applied::LogIndexRemoved { left } => Ok(ok(vec![("chainId", Out::N(chain())), ("left", Out::N(*left as u64)), ("url", Out::S(arg(a, "url").unwrap_or_default().to_string()))])),
        Applied::RestMode(on) => Ok(ok(vec![("on", Out::B(*on))])),
        Applied::LogAsks(n) => Ok(ok(vec![("asks", Out::N(*n))])),
        Applied::Endpoints(_) => {
            let on = endpoints_chain(a)?;
            Ok(ok(vec![("address", Out::S(a.who.clone())), ("endpointCount", Out::N(shell.settings.chain(on).map_or(0, |c| c.nodes.len()) as u64))]))
        }
        Applied::Consented { text } => Ok(ok(vec![("consent", Out::S(text.clone())), ("identity", Out::S(arg(a, "identity").unwrap_or_default().trim().to_string())), ("role", Out::S(arg(a, "role").unwrap_or_default().trim().to_string()))])),
        Applied::Homed { root, mode } => Ok(ok(vec![("fresh", Out::B(shell.home_fresh)), ("home", Out::S(root.clone())), ("mode", Out::S(mode.as_str().to_string()))])),
        Applied::Started(crate::task::Kind::Migrate) => moved_out(shell, a),
        Applied::Started(crate::task::Kind::Archive) => measured(shell),
        Applied::Started(crate::task::Kind::SelfCheck) => checked(shell, a),
        Applied::Started(crate::task::Kind::UpdateCheck | crate::task::Kind::UpdateFetch) => Ok(update_out(shell, None)),
        Applied::Update(crate::update::Did::Nothing) => Err(Cf::Down { layer: "desk", token: E_UPDATE_NONE.into(), why: if update_checking(shell) { "checking".to_string() } else { update_phase(shell).0.to_string() } }),
        Applied::Update(did) => Ok(update_out(shell, Some(did))),
        other => Err(Cf::Down { layer: "desk", token: "E_OUTCOME_LOST".into(), why: crate::house::handset::applied_name(other) }),
    }
}

fn moved_out(shell: &Shell, a: &Asked) -> R<Out> {
    let asked = arg(a, "new-home").map(|p| std::fs::canonicalize(p).unwrap_or_else(|_| std::path::PathBuf::from(p)));
    let now = shell.home.as_ref().map(|h| h.root().to_path_buf());
    match (asked, now) {
        (Some(to), Some(at)) if std::fs::canonicalize(&at).unwrap_or(at.clone()) == to => Ok(ok(vec![("home", Out::S(at.display().to_string())), ("moved", Out::B(true))])),
        _ => Err(shell.faults.last().map(refused).unwrap_or_else(|| Cf::Down { layer: "desk", token: "E_OUTCOME_LOST".into(), why: "migrate".into() })),
    }
}

pub fn settle(shell: &mut Shell, got: Applied) -> Applied {
    let Applied::Started(kind) = got else { return got };
    let until = std::time::Instant::now() + std::time::Duration::from_secs(600);
    while shell.tasks.in_flight(kind) && std::time::Instant::now() < until {
        let _ = shell.drain();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let _ = shell.drain();
    Applied::Started(kind)
}

#[cfg(test)]
mod tests {
    use crate::house::action::{Action as Step, Cli};
    use crate::house::drive::Routed;
    use eravon_literals::json::In;

    type Pairs = &'static [(&'static str, &'static str)];

    const KEY_FILE: &str = "@key";

    const SAME: [(&str, Pairs, Pairs); 51] = [
        ("wallet-swap-cancel", &[("flow", "f-1")], &[("flow", "f-1"), ("send", "false")]),
        ("wallet-quote", &[("chain", "1"), ("from-token", "eth"), ("to-token", "0x00000000000000000000000000000000000000a0"), ("amount", "5")], &[("chain", "1"), ("from-token", "eth"), ("to-token", "0x00000000000000000000000000000000000000a0"), ("units", "5")]),
        ("wallet-swap", &[("chain", "1"), ("from-token", "eth"), ("to-token", "0x00000000000000000000000000000000000000a0"), ("amount", "5"), ("slippage-bps", "30"), ("deadline-mins", "10"), ("via", "table")], &[("chain", "1"), ("from-token", "eth"), ("to-token", "0x00000000000000000000000000000000000000a0"), ("units", "5"), ("slippage-bps", "30"), ("deadline-mins", "10"), ("via", "table"), ("send", "false")]),
        ("wallet-wrap", &[("chain", "1"), ("amount", "5")], &[("chain", "1"), ("units", "5"), ("send", "false")]),
        ("wallet-unwrap", &[("chain", "1"), ("amount-text", "0.5")], &[("chain", "1"), ("amount", "0.5"), ("send", "false")]),
        ("wallet-allowance-revoke", &[("chain", "1"), ("token", "0x00000000000000000000000000000000000000a0")], &[("chain", "1"), ("token", "0x00000000000000000000000000000000000000a0"), ("send", "false")]),
        ("wallet-bridge", &[("from-chain", "1"), ("to-chain", "10"), ("amount", "5")], &[("from-chain", "1"), ("to-chain", "10"), ("units", "5"), ("send", "false")]),
        ("wallet-bridge-next", &[("flow", "f-1")], &[("flow", "f-1"), ("send", "false")]),
        ("wallet-flows", &[("scan", "true")], &[("scan", "true")]),
        ("wallet-send", &[("to", "0x00000000000000000000000000000000000000b1"), ("to-again", "0x00000000000000000000000000000000000000b1"), ("amount", "5")], &[("to", "0x00000000000000000000000000000000000000b1"), ("again", "0x00000000000000000000000000000000000000b1"), ("units", "5"), ("send", "false")]),
        ("receipt-paste", &[("receipt", "{\"order\":1}"), ("id", "o1")], &[("v", "{\"order\":1}"), ("id", "o1")]),
        ("order-label", &[("instance", "0x00000000000000000000000000000000000000c1"), ("label", "Lin")], &[("instance", "0x00000000000000000000000000000000000000c1"), ("label", "Lin")]),
        ("message-lines", &[("instance", "0x00000000000000000000000000000000000000c1")], &[("instance", "0x00000000000000000000000000000000000000c1")]),
        ("message-list", &[("instance", "0x00000000000000000000000000000000000000c1"), ("line", "all")], &[("instance", "0x00000000000000000000000000000000000000c1"), ("line", "all")]),
        ("message-inbox", &[], &[]),
        ("message-status", &[("check", "true")], &[("check", "true")]),
        ("message-read", &[("instance", "0x00000000000000000000000000000000000000c1"), ("line", "all")], &[("instance", "0x00000000000000000000000000000000000000c1"), ("line", "all")]),
        ("message-send", &[("instance", "0x00000000000000000000000000000000000000c1"), ("line", "all"), ("text", "hi")], &[("instance", "0x00000000000000000000000000000000000000c1"), ("line", "all"), ("text", "hi")]),
        ("message-send-file", &[("instance", "0x00000000000000000000000000000000000000c1"), ("line", "judge"), ("file", "/tmp/a.txt")], &[("instance", "0x00000000000000000000000000000000000000c1"), ("line", "judge"), ("file", "/tmp/a.txt")]),
        ("message-resend", &[("instance", "0x00000000000000000000000000000000000000c1"), ("message", "ab")], &[("instance", "0x00000000000000000000000000000000000000c1"), ("message", "ab")]),
        ("message-fetch", &[("instance", "0x00000000000000000000000000000000000000c1"), ("message", "ab")], &[("instance", "0x00000000000000000000000000000000000000c1"), ("message", "ab")]),
        ("message-mute", &[("instance", "0x00000000000000000000000000000000000000c1"), ("on", "true")], &[("instance", "0x00000000000000000000000000000000000000c1"), ("on", "true")]),
        ("message-receiving", &[("instance", "0x00000000000000000000000000000000000000c1"), ("on", "false")], &[("instance", "0x00000000000000000000000000000000000000c1"), ("on", "false")]),
        ("message-evidence", &[("instance", "0x00000000000000000000000000000000000000c1"), ("messages", "ab")], &[("instance", "0x00000000000000000000000000000000000000c1"), ("messages", "ab")]),
        ("settings-messages", &[("on", "true")], &[("on", "true")]),
        ("settings-inbox-add", &[("url", "wss://relay.example")], &[("url", "wss://relay.example")]),
        ("settings-inbox-remove", &[("url", "wss://relay.example")], &[("url", "wss://relay.example")]),
        ("settings-files-add", &[("url", "https://files.example")], &[("url", "https://files.example")]),
        ("settings-files-remove", &[("url", "https://files.example")], &[("url", "https://files.example")]),
        ("book-list", &[("q", "Lin")], &[("q", "Lin")]),
        ("book-add", &[("to", "0x00000000000000000000000000000000000000b1"), ("label", "Lin")], &[("to", "0x00000000000000000000000000000000000000b1"), ("label", "Lin")]),
        ("book-rename", &[("to", "0x00000000000000000000000000000000000000b1"), ("label", "Wu")], &[("to", "0x00000000000000000000000000000000000000b1"), ("label", "Wu")]),
        ("book-readdress", &[("was", "0x00000000000000000000000000000000000000b1"), ("to", "0x00000000000000000000000000000000000000b2")], &[("was", "0x00000000000000000000000000000000000000b1"), ("to", "0x00000000000000000000000000000000000000b2")]),
        ("book-remove", &[("to", "0x00000000000000000000000000000000000000b1")], &[("to", "0x00000000000000000000000000000000000000b1")]),
        ("settings-rest-mode", &[("on", "true")], &[("v", "on")]),
        ("settings-rest-add", &[("chain", "31337"), ("base", "https://rest.invalid"), ("rest-key-file", KEY_FILE)], &[("chain", "31337"), ("base", "https://rest.invalid"), ("key", "k-1")]),
        ("settings-rest-remove", &[("chain", "31337"), ("base", "https://rest.invalid")], &[("chain", "31337"), ("base", "https://rest.invalid")]),
        ("chain-add", &[("chain", "31337"), ("label", "Local"), ("from-block", "5"), ("nodes", "http://127.0.0.1:8545")], &[("chain", "31337"), ("label", "Local"), ("from", "5"), ("nodes", "http://127.0.0.1:8545")]),
        ("chain-check", &[("chain", "31337"), ("label", "Local"), ("from-block", "5"), ("nodes", "http://127.0.0.1:8545")], &[("chain", "31337"), ("label", "Local"), ("from", "5"), ("nodes", "http://127.0.0.1:8545")]),
        ("chain-remove", &[("chain", "31337")], &[("chain", "31337")]),
        ("chain-home", &[("chain", "10")], &[("chain", "10")]),
        ("settings-endpoints", &[("chain", "31337"), ("nodes", "http://127.0.0.1:8545")], &[("chain", "31337"), ("v", "http://127.0.0.1:8545")]),
        ("wallet-balance", &[], &[]),
        ("wallet-tx", &[("tx", "0xab")], &[]),
        ("note-list", &[], &[]),
        ("update-check", &[], &[]),
        ("update-fetch", &[], &[]),
        ("update-cancel", &[], &[]),
        ("update-install", &[], &[]),
        ("settings-update-check", &[("on", "false")], &[("v", "off")]),
        ("settings-update-fetch", &[("on", "true")], &[("v", "on")]),
    ];

    fn verbs_of(c: Cli) -> &'static [&'static str] {
        match c {
            Cli::Both(l) | Cli::Seller(l) | Cli::Buyer(l) | Cli::Read(l) => l,
            _ => &[],
        }
    }

    fn house_args(verb: &str, given: &[(&str, &str)]) -> (Step, Vec<(String, String)>) {
        let args = given.iter().map(|(k, x)| (k.to_string(), x.to_string())).collect();
        let asked = eravon_cli::deskport::Asked { seat: eravon_store::vault::Seat::Buyer, verb: format!("buyer-{verb}"), data: String::new(), who: String::new(), now: 0, passcode: None, sealed: Ok(false), args, at_desk: false };
        match super::action_of(&asked) {
            Ok(crate::action::Action::House(a)) => (a.step, a.args),
            other => panic!("{verb}: {other:?}"),
        }
    }

    #[test]
    fn a_balance_with_a_chain_not_read_names_that_chain_and_no_other() {
        use eravon_literals::json::Out;
        let fault = Out::O(vec![("detail", Out::S("down".into())), ("name", Out::S("E_CHAIN_TRANSPORT".into())), ("tone", Out::S("bad".into()))]);
        let chain = |id: u64, native: Out, have: Out| Out::O(vec![("chainId", Out::N(id)), ("coins", Out::A(vec![Out::O(vec![("have", have)])])), ("native", native)]);
        let cells = vec![("chains", Out::A(vec![chain(1, Out::S("0".into()), Out::S("5".into())), chain(10, Out::S("0".into()), fault.clone()), chain(8453, fault, Out::S("0".into()))]))];
        assert_eq!(super::unread_chains(&cells), vec![10, 8453], "victim: a script told a balance was read, exit 0, while a chain or one coin on it answered nothing");
        assert!(super::unread_chains(&[("chains", Out::A(vec![chain(1, Out::S("0".into()), Out::S("5".into()))]))]).is_empty(), "every chain read: answered as read");
        let no_contract = Out::O(vec![("detail", Out::S("empty".into())), ("name", Out::S(super::NO_COIN_HERE.into())), ("tone", Out::S("bad".into()))]);
        assert!(super::unread_chains(&[("chains", Out::A(vec![chain(1, Out::S("0".into()), no_contract)]))]).is_empty(), "a coin with no contract on this chain was answered by the node: said in its cell, not an unread chain");
    }

    #[test]
    fn a_usdc_address_on_the_command_line_is_never_bridged_as_eth() {
        let usdc = "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48";
        let (step, args) = house_args("wallet-bridge", &[("token", usdc), ("from-chain", "1"), ("to-chain", "10"), ("amount-text", "5")]);
        assert_eq!(step, Step::FlowDeposit);
        assert!(args.iter().any(|(k, x)| k == "token" && x == usdc), "victim: a person who names USDC and has ETH moved: {args:?}");
        let (step, args) = house_args("wallet-allowance-revoke", &[("flow", "f-1"), ("chain", "1")]);
        assert_eq!(step, Step::WlRevoke);
        assert!(args.iter().any(|(k, x)| k == "flow" && x == "f-1"), "victim: a person whose revoke of an in-flight approval lands on no record: {args:?}");
    }

    #[test]
    fn every_local_verb_that_lands_in_the_house_has_an_answer() {
        for seat in [eravon_store::vault::Seat::Seller, eravon_store::vault::Seat::Buyer] {
            let mine: &[&str] = if seat == eravon_store::vault::Seat::Seller { &eravon_cli::deskport::SELLER_LOCAL } else { &eravon_cli::deskport::BUYER_LOCAL };
            for v in eravon_cli::deskport::LOCAL.iter().chain(mine.iter()).copied() {
                let Some((_, given, _)) = SAME.iter().find(|(n, ..)| *n == v) else { continue };
                let args = given.iter().map(|(k, x)| (k.to_string(), x.to_string())).collect();
                let asked = eravon_cli::deskport::Asked { seat, verb: format!("x-{v}"), data: String::new(), who: String::new(), now: 0, passcode: None, sealed: Ok(false), args, at_desk: false };
                if matches!(super::action_of(&asked), Ok(crate::action::Action::House(_))) {
                    assert!(super::took(v).is_some(), "{v}: victim, a person whose transaction was sent and whose answer comes back E_OUTCOME_LOST");
                }
            }
        }
    }

    #[test]
    fn a_step_and_its_local_verb_reach_the_same_action() {
        let dir = std::env::temp_dir().join(format!("eravon-same-power-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let key = dir.join("rest.key");
        std::fs::write(&key, "k-1\n").expect("key file");
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let mut met = Vec::new();
        for step in Step::ALL.iter().copied() {
            for v in verbs_of(step.cli()).iter().copied().filter(|v| eravon_cli::deskport::local(v) || eravon_cli::deskport::SELLER_LOCAL.contains(v)) {
                let (_, given, said) = SAME.iter().find(|(n, ..)| *n == v).unwrap_or_else(|| panic!("{} → {v}: no pair of arguments to weigh it by", step.name()));
                met.push(v);
                let args = given.iter().map(|(k, x)| (k.to_string(), if *x == KEY_FILE { key.display().to_string() } else { x.to_string() })).collect();
                let asked = eravon_cli::deskport::Asked { seat: eravon_store::vault::Seat::Seller, verb: format!("seller-{v}"), data: String::new(), who: String::new(), now: 0, passcode: None, sealed: Ok(false), args, at_desk: false };
                let by_verb = super::action_of(&asked).unwrap_or_else(|f| panic!("{v}: {f:?}"));
                let st = In::Obj(said.iter().map(|(k, x)| (k.to_string(), In::Str(x.to_string()))).collect());
                let by_step = match crate::house::drive::route(&mut sh, step.name(), &st).unwrap_or_else(|e| panic!("{}: {e}", step.name())) {
                    Routed::Fam(f) => f,
                    Routed::House(a) if a.step == Step::SetEndpoints => {
                        let on = a.opt("chain").and_then(|c| c.parse::<u64>().ok()).expect("the step names its chain");
                        let nodes = crate::house::settings::nodes_of(a.opt("v").unwrap_or_default());
                        crate::action::Action::SetEndpoints { specs: crate::house::settings::Settings::endpoint_specs(on, &nodes).unwrap_or_else(|s| panic!("{}: {s:?}", step.name())) }
                    }
                    Routed::House(a) => crate::action::Action::House(a),
                    Routed::FamFace => panic!("{}: a face with no state", step.name()),
                };
                if let (crate::action::Action::House(x), Cli::Read(_)) = (&by_verb, step.cli()) {
                    if x.step != step && verbs_of(x.step.cli()).contains(&v) {
                        continue;
                    }
                }
                assert_eq!(by_verb, by_step, "{} and {v} part ways", step.name());
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        let mut want: Vec<&str> = SAME.iter().map(|(n, ..)| *n).collect();
        want.sort_unstable();
        met.sort_unstable();
        met.dedup();
        assert_eq!(met, want, "every pair weighs a step that names its verb");
    }

    #[test]
    fn a_cancel_with_no_download_running_is_refused_and_stops_nothing() {
        use crate::action::{Action, Applied};
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        assert!(!super::update_cancellable(&sh), "nothing is downloading");
        assert!(matches!(super::gate_apply(&mut sh, Action::CancelUpdate), Applied::Update(crate::update::Did::Nothing)), "victim: one told the download was cancelled when none ran");
        assert!(!sh.update.stop.load(std::sync::atomic::Ordering::SeqCst), "victim: one whose every later check answers unreachable until a restart");
        assert!(matches!(crate::house::drive::applied(&mut sh, Action::CancelUpdate), Applied::Update(crate::update::Did::Nothing)), "the drive door takes the same judgment");
        assert!(!sh.update.stop.load(std::sync::atomic::Ordering::SeqCst));
    }
}
