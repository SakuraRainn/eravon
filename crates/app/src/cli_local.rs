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
        v @ ("settings-update-check" | "settings-update-fetch" | "settings-update-small") => {
            let on = match need(a, "on")? {
                "true" => true,
                "false" => false,
                x => return Err(Cf::Arg(format!("--on 只收 true 或 false,给的是 {x:?}"))),
            };
            match v {
                "settings-update-check" => Action::SetUpdateCheck { on },
                "settings-update-fetch" => Action::SetUpdateFetch { on },
                _ => Action::SetUpdateSmall { on },
            }
        }
        "wallet-balance" | "wallet-tx" => Action::House(Act::of(Step::WlReload)),
        "link-pay" => Action::House(pay_act(a)?),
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
            for k in ["role", "to"] {
                if let Some(x) = arg(a, k) {
                    v.push((k, x));
                }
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
            let names = ["instance", "line", "text", "file", "message", "messages", "after", "count", "unread", "through", "out", "on", "url", "check", "to", "send", "gas-limit", "max-fee", "priority-fee", "wait", crate::house::exec::post::ENTER_ONLY];
            let pairs: Vec<(&str, &str)> = names.iter().filter_map(|k| a.args.iter().find(|(n, _)| n == k).map(|(_, x)| (*k, x.as_str()))).collect();
            Action::House(Act::with(step, &pairs))
        }
        other => return Err(Cf::Arg(format!("不是本机动词:{other}"))),
    })
}

pub(crate) fn partly_sent(o: Out) -> Out {
    let text = |f: &[(&'static str, Out)], k: &str| f.iter().find(|(x, _)| *x == k).and_then(|(_, v)| match v {
        Out::S(s) => Some(s.clone()),
        _ => None,
    });
    let Out::O(m) = o else { return o };
    let undone: Vec<(String, String, String)> = m
        .iter()
        .filter(|(k, _)| *k == "to")
        .flat_map(|(_, v)| match v {
            Out::A(rows) => rows.clone(),
            _ => Vec::new(),
        })
        .filter_map(|r| match r {
            Out::O(f) if text(&f, "state").as_deref() == Some(eravon_casepost::post::FAILED) => Some((text(&f, "address").unwrap_or_default(), eravon_casepost::post::E_UNSENT.to_string(), format!("no relay took the message for this member{}", text(&f, "why").map(|w| format!(" ({w})")).unwrap_or_default()))),
            _ => None,
        })
        .collect();
    if undone.is_empty() {
        return Out::O(m);
    }
    eravon_cli::answer::undone("desk", &undone, m)
}

pub(crate) fn post_out(said: Option<&Result<Out, String>>, a: &Asked) -> R<Out> {
    match said {
        Some(Ok(o)) if matches!(bare(&a.verb), "message-send" | "message-send-file") => Ok(partly_sent(o.clone())),
        Some(Ok(o)) => Ok(o.clone()),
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

fn pay_act(a: &Asked) -> R<Act> {
    let given = |k: &str| a.args.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str());
    let link = need(a, "link")?;
    eravon_cli::deskops::launch::not_order(link)?;
    eravon_cli::deskops::web::not_web(link)?;
    let count = match given("count") {
        None => 1,
        Some(v) => eravon_cli::deskops::launch::count_of(v).map_err(|_| Cf::Down { layer: "P3", token: eravon_cli::deskops::launch::E_COUNT_FORM.into(), why: format!("--count is 1 to {}: {v}", eravon_literals::literals::COUNT_MAX) })?,
    };
    let mut pairs = vec![("link".to_string(), link.to_string()), ("count".to_string(), count.to_string()), ("send".to_string(), (given("send") == Some("true")).to_string())];
    pairs.extend(a.args.iter().filter(|(k, _)| matches!(k.as_str(), "candidate" | "payout" | "registry")).cloned());
    Ok(Act { step: Step::PlPay, args: pairs })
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

fn flows_out(shell: &Shell, f: Option<&crate::house::flows::Flows>, a: &Asked) -> R<Out> {
    let f = f.ok_or_else(|| lost(bare(&a.verb)))?;
    let said = said_no;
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
        let mut m = vec![("added", Out::B(add)), ("blockMs", w.block_ms.map_or(Out::Null, Out::N)), ("chainId", Out::N(chain)), ("passed", Out::B(w.passed())), ("wallet", w.out())];
        m.extend(add.then(|| ("logIndexes", log_indexes_out(shell, chain))));
        return Ok(ok(m));
    }
    let passed = eravon_cli::deskops::chain::passed(&p);
    if add && !passed {
        let token = if eravon_cli::deskops::chain::unreached(&p) { "E_UNREACHABLE" } else { eravon_cli::deskops::chain::E_CONTRACT_CHECK };
        return Err(Cf::Down { layer: "desk", token: token.into(), why: eravon_cli::deskops::chain::failed_words(&p).join(" · ") });
    }
    if add {
        saved()?;
    }
    let mut m = vec![
        ("added", Out::B(add)),
        ("blockMs", p.block_ms.map_or(Out::Null, Out::N)),
        ("chainId", Out::N(chain)),
        ("contracts", eravon_cli::deskops::chain::verdicts_out(&p)),
        ("guildLane", p.guild_lane.map_or(Out::Null, Out::B)),
        ("passed", Out::B(passed)),
    ];
    m.extend(add.then(|| ("logIndexes", log_indexes_out(shell, chain))));
    Ok(ok(m))
}

fn log_indexes_out(shell: &Shell, chain: u64) -> Out {
    Out::A(shell.settings.chain(chain).map(|c| c.log_indexes.iter().map(|u| Out::S(u.clone())).collect()).unwrap_or_default())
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

pub(crate) fn in_flight(k: crate::task::Kind) -> Cf {
    Cf::Down { layer: "desk", token: "E_IN_FLIGHT".into(), why: k.as_str().to_string() }
}

pub(crate) fn said_no(s: &crate::house::seller::Said) -> Cf {
    Cf::Down { layer: "desk", token: s.name.clone(), why: s.detail.clone() }
}

pub(crate) fn unstarted(a: &Asked) -> Cf {
    lost(bare(&a.verb))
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

fn wallet_out(w: Option<&crate::house::wallet::Wallet>, a: &Asked) -> R<Out> {
    let verb = bare(&a.verb);
    let w = w.ok_or_else(|| lost(verb))?;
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
    Ok(eravon_cli::answer::refused(eravon_cli::shared::E_UNCHECKED, eravon_cli::shared::unread_said(&unread), cells))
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

fn notes_here(shell: &Shell, a: &Asked) -> Option<Out> {
    match a.seat {
        eravon_store::vault::Seat::Buyer => shell.desk.sh.buyer_home.as_ref().map(|h| h.rows()),
        eravon_store::vault::Seat::Seller => shell.desk.sh.seller.home.as_ref().map(|h| h.rows()),
    }
}

fn notes_out(shell: &Shell, rows: Option<Out>, a: &Asked) -> R<Out> {
    let verb = bare(&a.verb);
    let mut m = rows_of(rows.ok_or_else(|| lost(verb))?);
    let notes = taken(&mut m, "notes").ok_or_else(|| lost(verb))?;
    let messages = crate::house::post::page::count_here(&shell.desk.data, &shell.desk.addr);
    match notes {
        Out::A(_) => Ok(ok(vec![("messages", Out::N(messages)), ("notes", notes)])),
        other => Err(said_fault(&other).unwrap_or_else(|| lost(verb))),
    }
}

fn book_out(b: Option<&crate::house::addrbook::Book>, a: &Asked) -> R<Out> {
    let b = b.ok_or_else(|| lost(bare(&a.verb)))?;
    if let Some(Err((n, d))) = &b.entries {
        return Err(Cf::Down { layer: "desk", token: n.clone(), why: d.clone() });
    }
    let q = arg(a, "q").unwrap_or_default();
    Ok(ok(vec![("entries", Out::A(b.hits(q).iter().map(crate::house::addrbook::hit_out).collect()))]))
}

pub(crate) fn wrote_out(wrote: Option<&(String, String)>, a: &Asked) -> R<Out> {
    let (address, label) = wrote.cloned().ok_or_else(|| lost(bare(&a.verb)))?;
    Ok(ok(vec![("address", Out::S(address)), ("label", Out::S(label))]))
}

pub(crate) fn homed_out(h: Option<&crate::house::desk::Homed>, a: &Asked) -> R<Out> {
    let h = h.ok_or_else(|| lost(bare(&a.verb)))?;
    Ok(homed_answer(h))
}

pub(crate) fn homed_answer(h: &crate::house::desk::Homed) -> Out {
    let others = h.others.iter().map(|o| Out::O(vec![("address", Out::S(o.address.clone())), ("moved", Out::B(o.moved)), ("seat", Out::S(o.seat.to_string())), ("skipped", o.skipped.clone().map_or(Out::Null, Out::S))])).collect();
    let rows = vec![("chainId", Out::N(h.chain)), ("home", Out::B(true)), ("moved", Out::B(h.moved)), ("others", Out::A(others))];
    let undone: Vec<(String, String, String)> = h.others.iter().filter_map(|o| o.failed.clone().map(|d| (format!("{}:{}", o.seat, o.address), o.skipped.clone().unwrap_or_default(), d))).collect();
    if !undone.is_empty() {
        return eravon_cli::answer::undone("desk", &undone, rows);
    }
    ok(rows)
}

fn pasted_out(o: Option<&crate::house::orders::Orders>, a: &Asked) -> R<Out> {
    if let Some(all) = o.map(|o| &o.pasted_all).filter(|v| eravon_cli::deskops::batch::is_batch(arg(a, "receipt").unwrap_or_default()) && !v.is_empty()) {
        if let Some(s) = o.and_then(|o| o.said.as_ref()).filter(|s| s.tone == eravon_cli::deskops::said::Tone::Bad) {
            return Err(Cf::Down { layer: "desk", token: s.name.clone(), why: s.detail.clone() });
        }
        let orders: Vec<Out> = all.iter().map(|p| Out::O(eravon_cli::seller::pasted_rows(&p.order, p.chain, p.sent.as_deref(), p.opens))).collect();
        return Ok(ok(vec![("count", Out::N(orders.len() as u64)), ("orders", Out::A(orders))]));
    }
    match o.and_then(|o| o.pasted.as_ref()) {
        Some(p) => Ok(ok(eravon_cli::seller::pasted_rows(&p.order, p.chain, p.sent.as_deref(), p.opens))),
        None => match o.and_then(|o| o.said.as_ref()).filter(|s| s.tone == eravon_cli::deskops::said::Tone::Bad) {
            Some(s) => Err(Cf::Down { layer: "desk", token: s.name.clone(), why: s.detail.clone() }),
            None => Err(lost(bare(&a.verb))),
        },
    }
}

fn quoted_out(w: Option<&crate::house::wallet::Wallet>, a: &Asked) -> R<Out> {
    let Some(w) = w else { return Err(lost("wallet-quote")) };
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
    Paid,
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
        "link-pay" => Took::Paid,
        v if v.starts_with("message-") || v == "settings-messages" || v.starts_with("settings-inbox-") || v.starts_with("settings-files-") => Took::Post,
        _ => return None,
    })
}

fn paid_out(shell: &Shell, a: &Asked) -> R<Out> {
    use crate::house::paylink::by_link::{paid_answer, stopped_of};
    match &shell.desk.link_paid {
        Some(r) => r.clone(),
        None if shell.house_in_flight(crate::task::Kind::PayLink) => Ok(paid_answer(whole(a, "count")?.unwrap_or(1), Vec::new(), None, stopped_of(true, 0, None, None))),
        None => Err(unbrought(a)),
    }
}

fn house_out(shell: &Shell, a: &Asked) -> R<Out> {
    let sh = &shell.desk.sh;
    match took(bare(&a.verb)) {
        Some(Took::Wallet) => wallet_out(sh.wallet.as_ref(), a),
        Some(Took::Notes) => notes_out(shell, notes_here(shell, a), a),
        Some(Took::Sent) => sh.wallet.as_ref().and_then(|w| w.sent_out.clone()).unwrap_or_else(|| Err(lost(bare(&a.verb)))),
        Some(Took::Quote) => quoted_out(sh.wallet.as_ref(), a),
        Some(Took::Flows) => flows_out(shell, sh.flows.as_ref(), a),
        Some(Took::Book) => book_out(sh.addrbook.as_ref(), a),
        Some(Took::Pasted) => pasted_out(sh.seller.orders.as_ref(), a),
        Some(Took::Homed) => homed_out(shell.desk.chain_homed.as_ref(), a),
        Some(Took::Wrote) => wrote_out(shell.desk.book_wrote.as_ref(), a),
        Some(Took::Post) => post_out(shell.desk.post.said.as_ref(), a),
        Some(Took::Paid) => paid_out(shell, a),
        None => Err(lost(bare(&a.verb))),
    }
}

pub(crate) fn page_read(a: &Asked) -> bool {
    matches!(took(bare(&a.verb)), Some(Took::Wallet | Took::Notes | Took::Flows | Took::Book))
}

pub(crate) fn brought(shell: &Shell, a: &Asked, own: &crate::house::landed::Landed) -> R<Out> {
    use crate::house::landed::Landed as L;
    match (took(bare(&a.verb)), own) {
        (Some(Took::Wallet), L::Wallet(p)) => wallet_out(Some(&p.got), a),
        (Some(Took::Notes), L::Home(p)) => notes_out(shell, Some(p.got.rows()), a),
        (Some(Took::Notes), L::BHome(p)) => notes_out(shell, Some(p.got.rows()), a),
        (Some(Took::Sent), L::Wallet(p)) => p.got.sent_out.clone().unwrap_or_else(|| Err(unbrought(a))),
        (Some(Took::Quote), L::Wallet(p)) => quoted_out(Some(&p.got), a),
        (Some(Took::Flows), L::Flows(f)) => flows_out(shell, Some(f), a),
        (Some(Took::Book), L::Book(b)) => book_out(Some(b), a),
        (Some(Took::Pasted), L::Orders(p)) => pasted_out(Some(&p.got), a),
        (Some(Took::Post), L::Post(d)) => post_out(Some(&d.answer), a),
        (Some(Took::Paid), L::PayLink(p)) => p.got.answer.clone().unwrap_or_else(|| Err(unbrought(a))),
        _ => Err(unbrought(a)),
    }
}

pub(crate) fn unbrought(a: &Asked) -> Cf {
    let verb = bare(&a.verb);
    let look = match took(verb) {
        Some(Took::Sent) => "wallet-tx",
        Some(Took::Post) => "the order's evidence",
        Some(Took::Paid) => "buyer-list",
        _ => return lost(verb),
    };
    if arg(a, "send") != Some("true") {
        return lost(verb);
    }
    lost(&format!("{verb}: the result did not come back and it may already have been sent; look at {look} before sending it again"))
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
        Phase::Summed(r) => ("summed", Some(r.version), Some(r.path.display().to_string())),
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
        ("takesSmall", Out::B(shell.machine.takes_small())),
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
        Applied::Refused(k) => Err(in_flight(*k)),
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
        Applied::Started(k @ (crate::task::Kind::UpdateCheck | crate::task::Kind::UpdateFetch)) => match shell.failed.get(k) {
            Some(f) => Err(refused(f)),
            None => Ok(update_out(shell, None)),
        },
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

    const SAME: [(&str, Pairs, Pairs); 52] = [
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
        ("settings-update-small", &[("on", "true")], &[("v", "on")]),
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

    const UI_ONLY: [(Step, &str, &str); 7] = [
        (Step::MsgList, crate::house::post::page::QUIET, "says only whether a toast is shown; the answer and what lands are the same"),
        (Step::MsgStatus, crate::house::post::page::QUIET, "says only whether a toast is shown"),
        (Step::MsgRead, crate::house::post::page::QUIET, "says only whether a toast is shown"),
        (Step::HomeInbox, "open", "whether the window's inbox panel is unfolded"),
        (Step::MsgPick, "on", "whether the window is in its picking mode"),
        (Step::FlowDeposit, "sheet", "opens or closes the window's bridge sheet; nothing is sent"),
        (Step::FlowDeposit, "entry", "which window page the bridge sheet was opened from"),
    ];

    fn window_sends(rust: &str, kotlin: &str) -> Vec<(Step, Vec<String>)> {
        let mut out: Vec<(Step, Vec<String>)> = Vec::new();
        let keys_of = |body: &str, lead: &str| -> Vec<String> { body.split(lead).skip(1).filter_map(|x| x.split('"').next().map(str::to_string)).filter(|k| !k.is_empty()).collect() };
        for part in rust.split("Step::").skip(1) {
            let name: String = part.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            let Some(step) = Step::ALL.iter().copied().find(|s| format!("{s:?}") == name) else { continue };
            let rest = &part[name.len()..];
            let Some(args) = rest.strip_prefix(", &[").and_then(|r| r.split("])").next()) else { continue };
            out.push((step, keys_of(args, "(\"")));
        }
        for part in kotlin.split("host.step(\"").skip(1) {
            let name = part.split('"').next().unwrap_or_default();
            let Some(step) = Step::of(name) else { continue };
            let call = part.split('\n').next().unwrap_or_default();
            let keys: Vec<String> = call.split("\" to ").filter_map(|x| x.rsplit('"').next().map(str::to_string)).collect::<Vec<_>>().split_last().map(|(_, k)| k.to_vec()).unwrap_or_default();
            out.push((step, keys));
        }
        out
    }

    fn sources(dir: &std::path::Path, ext: &str, into: &mut String) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                sources(&p, ext, into);
            } else if p.extension().and_then(|x| x.to_str()) == Some(ext) {
                into.push_str(&std::fs::read_to_string(&p).unwrap_or_default());
            }
        }
    }

    fn carried(verb: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (seat, word) in [(eravon_store::vault::Seat::Buyer, "buyer"), (eravon_store::vault::Seat::Seller, "seller")] {
            let Some(row) = eravon_cli::schema::args_at(word, verb) else { continue };
            let flags: Vec<String> = row.iter().map(|(f, _)| f.trim_start_matches("--").to_string()).collect();
            let mut tries: Vec<Vec<(String, String)>> = flags.iter().map(|f| vec![(f.clone(), "1".to_string())]).collect();
            tries.push(flags.iter().map(|f| (f.clone(), "1".to_string())).collect());
            for args in tries {
                let asked = eravon_cli::deskport::Asked { seat, verb: format!("{word}-{verb}"), data: String::new(), who: String::new(), now: 0, passcode: None, sealed: Ok(false), args, at_desk: false };
                if let Ok(crate::action::Action::House(a)) = super::action_of(&asked) {
                    out.extend(a.args.into_iter().map(|(k, _)| k));
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    fn window_only(rust: &str, kotlin: &str) -> Vec<String> {
        let mut red = Vec::new();
        for (step, keys) in window_sends(rust, kotlin) {
            for v in verbs_of(step.cli()).iter().copied().filter(|v| eravon_cli::deskport::local(v) || eravon_cli::deskport::SELLER_LOCAL.contains(v) || eravon_cli::deskport::BUYER_LOCAL.contains(v)) {
                let cli = carried(v);
                for k in &keys {
                    if !cli.contains(k) && !UI_ONLY.iter().any(|(s, u, _)| *s == step && u == k) {
                        red.push(format!("{} --{k} (via {v})", step.name()));
                    }
                }
            }
        }
        red.sort();
        red.dedup();
        red
    }

    #[test]
    fn what_the_window_sends_with_a_step_the_command_line_can_send_too() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let (mut rust, mut kotlin) = (String::new(), String::new());
        sources(&root.join("src/window"), "rs", &mut rust);
        sources(&root.join("../../android/app/src/main/kotlin"), "kt", &mut kotlin);
        assert!(!rust.is_empty() && !kotlin.is_empty(), "the window and the phone sources are read");
        let met: Vec<Step> = window_sends(&rust, &kotlin).into_iter().map(|(s, _)| s).collect();
        assert!(met.contains(&Step::MsgEvidence) && met.contains(&Step::MsgSend), "the scan finds the window's sends");
        assert_eq!(window_only(&rust, &kotlin), Vec::<String>::new(), "victim: an agent on the command line that cannot give what the window gives, and is answered something else");
        let then = r#"let _ = self.step(Step::MsgEvidence, &[("instance", instance), ("messages", &ids), ("quote", "true")]);"#;
        assert_eq!(window_only(then, ""), vec!["msg-evidence --quote (via message-evidence)".to_string()], "the counter-example: a quote only the window could ask for");
        let phone = r#"host.step("msg-evidence", "instance" to chatInstance(ui), "messages" to picked(ui).joinToString(","), "quote" to "true", face = "chat")"#;
        assert_eq!(window_only("", phone), vec!["msg-evidence --quote (via message-evidence)".to_string()], "the phone's sends are weighed the same way");
    }

    fn house_writes() -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for step in Step::ALL.iter().copied() {
            if !matches!(step.cli(), Cli::Both(_) | Cli::Seller(_) | Cli::Buyer(_)) {
                continue;
            }
            out.extend(verbs_of(step.cli()).iter().filter(|v| eravon_cli::deskport::local(v) || eravon_cli::deskport::SELLER_LOCAL.contains(v) || eravon_cli::deskport::BUYER_LOCAL.contains(v)).map(|v| v.to_string()));
        }
        out.sort();
        out.dedup();
        out
    }

    fn same_power_gaps(writes: &[String], measured: &[&str], named: &[&str]) -> Vec<String> {
        let (measured, named): (Vec<String>, Vec<String>) = (measured.iter().map(|v| v.to_string()).collect(), named.iter().map(|v| v.to_string()).collect());
        let mut gaps = Vec::new();
        for v in writes {
            match (measured.contains(v), named.contains(v)) {
                (false, false) => gaps.push(format!("{v}: neither measured nor named")),
                (true, true) => gaps.push(format!("{v}: both measured and named")),
                _ => {}
            }
        }
        for v in measured.iter().chain(named.iter()) {
            if !writes.contains(v) {
                gaps.push(format!("{v}: on the journey's table but no house write step names it"));
            }
        }
        gaps
    }

    #[test]
    fn every_house_write_verb_has_its_cold_shell_journey_row_or_is_named() {
        let measured: Vec<&str> = crate::same_power::MEASURED.iter().map(|(v, _)| *v).collect();
        let named: Vec<&str> = crate::same_power::NAMED.iter().map(|(v, _)| *v).collect();
        let writes = house_writes();
        assert!(writes.contains(&"message-evidence".to_string()) && writes.contains(&"wallet-send".to_string()), "the list is computed from the action table: {writes:?}");
        assert_eq!(same_power_gaps(&writes, &measured, &named), Vec::<String>::new(), "victim: an agent whose write verb only the window carries through, and no journey would notice");
        let mut more = writes.clone();
        more.push("window-only-write".to_string());
        assert_eq!(same_power_gaps(&more, &measured, &named), vec!["window-only-write: neither measured nor named".to_string()], "the counter-example: a write step added to the table and no row for it");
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

#[cfg(test)]
mod every_verb_tests {
    use eravon_cli::deskport::{Asked, BUYER_LOCAL, LOCAL, SELLER_LOCAL};
    use eravon_store::vault::Seat;

    #[test]
    fn every_verb_the_desktop_says_it_takes_has_an_action_and_an_answer_on_both_ways() {
        for (seat, word, own) in [(Seat::Seller, "seller", &SELLER_LOCAL[..]), (Seat::Buyer, "buyer", &BUYER_LOCAL[..])] {
            for v in LOCAL.iter().chain(own) {
                for args in [Vec::new(), ["link", "chain", "on", "instance", "receipt", "to", "label", "url", "nodes"].map(|k| (k.to_string(), "true".to_string())).to_vec()] {
                    let a = Asked { seat, verb: format!("{word}-{v}"), data: String::new(), who: String::new(), now: 0, passcode: None, sealed: Ok(false), args, at_desk: true };
                    match super::action_of(&a) {
                        Err(e) => assert!(!format!("{e:?}").contains("不是本机动词"), "{word}-{v}: victim: a script whose command the desktop lists and then says it does not know: {e:?}"),
                        Ok(crate::action::Action::House(_)) => assert!(super::took(v).is_some(), "{word}-{v}: victim: a script whose command is done and whose answer is lost"),
                        Ok(_) => {}
                    }
                }
            }
        }
        let paid = super::action_of(&Asked { seat: Seat::Buyer, verb: "buyer-link-pay".into(), data: String::new(), who: String::new(), now: 0, passcode: None, sealed: Ok(false), args: vec![("link".into(), "eravon://open?e=AA".into()), ("count".into(), "2".into())], at_desk: true });
        assert!(matches!(paid, Ok(crate::action::Action::House(a)) if a.step == crate::house::action::Action::PlPay && a.opt("count") == Some("2") && a.opt("send") == Some("false")), "a link is priced unless asked to pay");
    }
}

#[cfg(test)]
mod partly_sent_tests {
    use eravon_literals::json::Out;

    fn sent(states: &[&str]) -> Out {
        let to = states.iter().enumerate().map(|(i, s)| Out::O(vec![("address", Out::S(format!("0x{i}"))), ("state", Out::S((*s).to_string())), ("why", Out::Null)])).collect();
        Out::O(vec![("id", Out::S("m".into())), ("ok", Out::B(true)), ("seq", Out::N(1)), ("to", Out::A(to))])
    }

    fn said(v: &Out) -> String {
        String::from_utf8(eravon_literals::json::write(v)).unwrap_or_default()
    }

    #[test]
    fn a_message_one_member_never_got_is_refused_and_keeps_its_rows() {
        let v = super::partly_sent(sent(&["delivered", "failed"]));
        let s = said(&v);
        assert!(s.contains(r#""ok":false"#) && s.contains(r#""downToken":"E_MSG_UNSENT""#) && s.contains(r#""state":"delivered""#) && s.contains("0x1"), "victim: a script or an agent told a message went out while one member got nothing: {s}");
        assert_eq!(eravon_literals::schema::exit_of(&v), 4);
        let v = super::partly_sent(sent(&["delivered", "failed", "failed"]));
        let s = said(&v);
        assert!(s.contains(r#""downToken":"E_MSG_UNSENT""#) && s.contains("0x1:") && s.contains("0x2:"), "two members missed are the same refusal as one, each named: {s}");
        assert_eq!(eravon_literals::schema::exit_of(&v), 4);
        for fine in [&["delivered", "delivered"][..], &["delivered", "off"], &["delivered", "none"], &["sending", "sending"]] {
            assert!(said(&super::partly_sent(sent(fine))).contains(r#""ok":true"#), "{fine:?}: a member that closed receiving, never set up, or a message only kept is not a failure");
        }
    }
}

#[cfg(test)]
mod homed_tests {
    use crate::house::desk::{Homed, HomedOther};

    #[test]
    fn a_home_chain_set_whose_other_seat_could_not_be_written_is_refused() {
        let other = |failed: Option<&str>, skipped: Option<&str>| HomedOther { seat: "buyer", address: "0xb".into(), moved: failed.is_none() && skipped.is_none(), skipped: skipped.map(str::to_string), failed: failed.map(str::to_string) };
        let said = |h: &Homed| String::from_utf8(eravon_literals::json::write(&super::homed_answer(h))).unwrap_or_default();
        let bad = Homed { chain: 10, moved: true, others: vec![other(Some("disk full"), Some("E_STORE_IO"))] };
        let s = said(&bad);
        assert!(s.contains(r#""ok":false"#) && s.contains(r#""downToken":"E_STORE_IO""#) && s.contains(r#""others":"#), "victim: a user told every seat moved its home chain while one seat was never written: {s}");
        for fine in [other(None, None), other(None, Some("E_CHAIN_NOT_ADDED"))] {
            assert!(said(&Homed { chain: 10, moved: true, others: vec![fine.clone()] }).contains(r#""ok":true"#), "{fine:?}: a seat moved, or one the chain does not apply to, is not a failure");
        }
    }

    #[test]
    fn an_added_chain_says_which_log_index_it_reads_by_and_a_check_alone_says_none() {
        use eravon_literals::constants::{NETWORK_MAINNET, NETWORK_OP};
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let verdicts = eravon_standard::present::Contract::ALL.iter().map(|c| eravon_standard::present::Verdict { contract: *c, at: String::new(), checked: eravon_vault::chainx::Checked::Pass(1), lack: None }).collect();
        sh.desk.chain_last = Some((10, eravon_standard::present::Presence { verdicts, guild_lane: Some(true), block_ms: Some(2_000), decimals: Vec::new() }));
        sh.desk.chain_saved = Some(Ok(10));
        let said = |sh: &crate::shell::Shell, add: bool| match super::checked_out(sh, add).expect("answered") {
            super::Out::O(m) => m.into_iter().find(|(k, _)| *k == "logIndexes").map(|(_, v)| String::from_utf8(eravon_literals::json::write(&v)).expect("text")),
            _ => panic!("an object"),
        };
        for (node, want) in [("https://own.example/v2/key", format!("[\"{}\"]", NETWORK_OP.log_indexes[0])), ("http://127.0.0.1:8545", "[]".to_string())] {
            let mut s = eravon_vault::settings::Settings::default();
            eravon_vault::chains::only(&mut s, eravon_vault::chains::factory(&NETWORK_MAINNET));
            let c = eravon_seal::ground::Chain { nodes: vec![node.into()], ..eravon_vault::chains::factory(&NETWORK_OP) };
            eravon_vault::chains::put(&mut s, c, eravon_vault::chains::Measured::default());
            sh.settings = s;
            assert_eq!(said(&sh, true), Some(want), "{node}; victim: a script that adds a chain and is not told which service its log reads go to");
        }
        assert_eq!(said(&sh, false), None, "a check saves nothing and says none");
    }
}
