use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::shell::{Seat, Toast};
use crate::shell::Shell;

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    Some(match a.step {
        Step::WlReload => {
            if sh.desk.sh.wallet.is_none() {
                return Some(Err("先打开钱包页".to_string()));
            }
            if sh.desk.slip.is_some() {
                sh.reread_wallet();
            }
            let table = super::core::refresh(sh);
            sh.desk.tr.push(Step::WlReload, eravon_wallet::mark::FEATURE, table.clone());
            Ok(format!("wl-reload · {table}"))
        }
        Step::WlSend => send(sh, a),
        Step::FlowDeposit => crate::house::cross::deposit(sh, a),
        Step::FlowNext => crate::house::cross::next(sh, a),
        Step::FlowList if a.opt("tx").is_some() => find(sh, a),
        Step::FlowList => {
            let scan = a.opt("scan") == Some("true");
            sh.load_flows(scan);
            sh.desk.tr.push(Step::FlowList, eravon_literals::trace::Feature::P9, if scan { "scan".to_string() } else { "judge".to_string() });
            Ok(Step::FlowList.name().to_string())
        }
        Step::WlFormerMove => former_move(sh, a),
        Step::WlAll => all(sh, a),
        Step::WlVaultSetup => vault_setup(sh, a),
        Step::WlVaultClose => match sh.desk.sh.wallet.as_mut() {
            Some(wl) => {
                wl.vault_set = None;
                Ok("wl-vault-close".into())
            }
            None => Err("先打开钱包页".to_string()),
        },
        Step::WlFund => fund(sh, a),
        Step::WlFundOwn => fund_own(sh, a),
        Step::WlSheet | Step::WlTx | Step::WlTxs | Step::WlCopy => local(sh, a),
        _ => return crate::house::swap::run(sh, a),
    })
}

fn find(sh: &mut Shell, a: &Act) -> Said {
    let tx = a.arg("tx")?.trim().to_ascii_lowercase();
    if tx.len() != 66 || !tx.starts_with("0x") || !tx[2..].bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("E_ARG:交易号要是 0x 加六十四位十六进制:{tx}"));
    }
    let chain = a.arg("from-chain")?.trim().parse::<u64>().map_err(|_| "E_ARG:from-chain 要链号".to_string())?;
    if !crate::house::sync::chains_of(&sh.desk.data, &sh.desk.addr, crate::house::sync::ALL).contains(&chain) {
        return Err(format!("{}:{chain}", eravon_cli::deskops::chain::E_CHAIN_NOT_ADDED));
    }
    sh.load_flows_finding(chain, tx.clone());
    sh.desk.tr.push(Step::FlowList, eravon_literals::trace::Feature::P9, format!("find {chain} {tx}"));
    Ok(Step::FlowList.name().to_string())
}

fn chain_asked(sh: &Shell, a: &Act) -> Result<u64, String> {
    let asked = match a.opt("chain") {
        None => None,
        Some(x) => Some(x.trim().parse::<u64>().map_err(|_| format!("chain 要链号,给的是 {x:?}"))?),
    };
    let w = sh.desk.sh.wallet.as_ref().ok_or_else(|| "先打开钱包页".to_string())?;
    w.chain_of(asked).map_err(|e| format!("{}:{}", e.name, e.detail))
}

pub(crate) fn coin_asked(w: &crate::house::wallet::Wallet, a: &Act) -> Result<(u64, Option<String>), String> {
    let chain = match a.opt("chain").map(str::trim).filter(|x| !x.is_empty()) {
        None => w.chains().first().copied().ok_or_else(|| "钱包里还没有一条链".to_string())?,
        Some(x) => {
            let c = x.parse::<u64>().map_err(|_| format!("chain 要链号,给的是 {x:?}"))?;
            w.chain_of(Some(c)).map_err(|e| format!("{}:{}", e.name, e.detail))?
        }
    };
    let token = a.opt("token").map(str::trim).filter(|x| !x.is_empty()).map(str::to_ascii_lowercase);
    Ok((chain, token))
}

fn txs(sh: &mut Shell, a: &Act) -> Said {
    if sh.desk.sh.wallet.is_none() {
        return Err("先打开钱包页".to_string());
    }
    let now = sh.desk.now();
    match a.opt("open") {
        Some("true") => sh.desk.wl_txs = Some(crate::house::home::Find::week(now)),
        Some("false") => sh.desk.wl_txs = None,
        _ => {
            let f = sh.desk.wl_txs.as_mut().ok_or_else(|| "先打开更多交易记录".to_string())?;
            *f = crate::house::home::Find { q: a.opt("q").unwrap_or_default().to_string(), from: a.opt("from").unwrap_or_default().to_string(), to: a.opt("to").unwrap_or_default().to_string() };
        }
    }
    Ok(sh.desk.wl_txs.as_ref().map_or_else(|| "更多交易记录 · 收起".to_string(), |f| format!("{} · {} · {}", f.q, f.from, f.to)))
}

fn local(sh: &mut Shell, a: &Act) -> Said {
    if a.step == Step::WlTxs {
        return txs(sh, a);
    }
    let wl = sh.desk.sh.wallet.as_mut().ok_or_else(|| "先打开钱包页".to_string())?;
    if a.step == Step::WlTx && a.opt("open") == Some("false") {
        wl.open_tx = None;
        return Ok("false".to_string());
    }
    let say = match a.step {
        Step::WlSheet => {
            let open = a.opt("open") != Some("false");
            if open {
                let on = coin_asked(wl, a)?;
                if sh.desk.wl_form.on.as_ref() != Some(&on) {
                    sh.desk.wl_form = crate::house::desk::WlForm { on: Some(on), ..Default::default() };
                    sh.desk.wl_again.clear();
                    sh.desk.wl_from = None;
                }
                sh.load_book();
                let wl = sh.desk.sh.wallet.as_mut().ok_or_else(|| "先打开钱包页".to_string())?;
                wl.sheet = true;
                if wl.said.as_ref().is_some_and(|s| s.tone == crate::house::seller::Tone::Bad) {
                    wl.said = None;
                }
                "open".to_string()
            } else {
                wl.sheet = false;
                sh.desk.wl_form = crate::house::desk::WlForm::default();
                sh.desk.wl_again.clear();
                sh.desk.wl_from = None;
                "false".to_string()
            }
        }
        Step::WlTx => {
            let h = a.arg("hash")?;
            if wl.tx(&h).is_none() {
                return Err(format!("交易记录里没有 {h}"));
            }
            wl.open_tx = Some(h.clone());
            h
        }
        _ => {
            let item = a.arg("item")?;
            wl.copied = Some(match item.as_str() {
                "address" => wl.me.clone(),
                "hash" => wl.open_tx.clone().ok_or_else(|| "先点开一笔".to_string())?,
                x => return Err(format!("认不出这一项:{x}")),
            });
            item
        }
    };
    sh.desk.tr.push(a.step, eravon_wallet::mark::FEATURE, say.clone());
    Ok(say)
}

fn all(sh: &mut Shell, a: &Act) -> Said {
    if sh.desk.sh.wallet.is_none() {
        return Err("先打开钱包页".to_string());
    }
    let chain = chain_asked(sh, a)?;
    let token = a.opt("token").filter(|x| !x.is_empty()).map(str::to_string);
    let to = a.opt("to").unwrap_or_default().trim().to_string();
    let fill = a.opt("fill") != Some("false");
    let seller = sh.desk.seat() == crate::house::shell::Seat::Seller;
    sh.desk.wl_all_fill = fill;
    let go = sh.spawn_wallet_at(Site::Sheet("wallet-all"), crate::house::flow::Ask::Asked, move |_s, data, me, mut w, _t| {
        w.read_all(data, me, chain, token.as_deref(), &to, seller);
        w
    });
    if !go && fill {
        sh.desk.wl_all_fill = false;
    }
    sh.started(go)?;
    sh.desk.tr.push(Step::WlAll, eravon_wallet::mark::FEATURE, String::new());
    Ok("wl-all".into())
}

fn vault_setup(sh: &mut Shell, a: &Act) -> Said {
    if sh.desk.seat() != Seat::Seller {
        return Err("金库是卖家席的".to_string());
    }
    if sh.desk.sh.wallet.is_none() {
        return Err("先打开钱包页".to_string());
    }
    let (token, amount) = (a.arg("token")?, a.arg("amount")?.trim().to_string());
    let chain = chain_asked(sh, a)?;
    let say = format!("{token} · {amount}");
    let mut dir = String::new();
    let mut why = None;
    crate::house::orders::set_export_dir(&mut dir, &mut why, &sh.desk.sh.seller.field.home, &sh.desk.data);
    let now = sh.desk.now();
    let own = crate::house::wallet::own_vault(&sh.desk.data, &sh.desk.addr);
    if own {
        if let Some(w) = sh.write_why(crate::house::shell::Write::Chain(chain)) {
            let e = crate::house::seller::Said::bad("E_APP_WRITE", w);
            let line = format!("{}: {}", e.name, e.detail);
            sh.desk.sh.toast(Toast { tone: crate::house::seller::Tone::Bad, head: e.detail.clone(), next: String::new(), detail: Some(e.name.clone()) });
            return Err(line);
        }
        sh.spawn_wallet_at(Site::Sheet(crate::house::wallet::VAULT_SEND), true, move |s, data, me, mut w, t| {
            let t = *t;
            w.vault_setup(s, data, me, &dir, now, chain, &token, &amount, &move || t.live());
            w
        });
        sh.desk.tr.push(Step::WlVaultSetup, eravon_goods::mark::FEATURE, say.clone());
        return Ok(say);
    }
    let go = sh.spawn_wallet_at(Site::Sheet(crate::house::wallet::VAULT_SHEET), crate::house::flow::Ask::Asked, move |s, data, me, mut w, _t| {
        w.vault_setup(s, data, me, &dir, now, chain, &token, &amount, &|| true);
        w
    });
    sh.started(go)?;
    sh.desk.tr.push(Step::WlVaultSetup, eravon_goods::mark::FEATURE, say.clone());
    Ok(say)
}

fn fund(sh: &mut Shell, a: &Act) -> Said {
    if sh.desk.seat() != Seat::Seller {
        return Err("金库是卖家席的".to_string());
    }
    let v = a.arg("v")?;
    if sh.desk.sh.seller.pay.is_none() {
        sh.open_pay();
    }
    let (data, addr, now) = (sh.desk.data.clone(), sh.desk.addr.clone(), sh.desk.now());
    let pay = sh.desk.sh.seller.pay.as_mut().ok_or_else(|| "读不到付款方式设置".to_string())?;
    pay.fund = v.trim().to_string();
    pay.save_opening(&data, &addr, now, &crate::house::i18n::t(crate::house::i18n::Key::VaultSavedSaid), true);
    let said = pay.said.clone();
    let bad = said.as_ref().is_some_and(|s| s.tone == crate::house::seller::Tone::Bad);
    if let Some(s) = &said {
        sh.desk.sh.toast(Toast { tone: s.tone, head: s.detail.clone(), next: String::new(), detail: bad.then(|| s.name.clone()) });
    }
    if !bad {
        sh.load_wallet();
        super::payways::moved_after(sh, eravon_goods::resign::Reason::Fund);
    }
    sh.desk.tr.push(Step::WlFund, eravon_payways::mark::FEATURE, v.clone());
    Ok(said.map(|s| s.detail).unwrap_or_default())
}

fn fund_own(sh: &mut Shell, a: &Act) -> Said {
    if sh.desk.seat() != Seat::Seller {
        return Err("金库是卖家席的".to_string());
    }
    let on = match a.arg("on")?.as_str() {
        "true" => true,
        "false" => false,
        x => return Err(format!("on 只收 true 或 false,给的是 {x:?}")),
    };
    if sh.desk.sh.seller.pay.is_none() {
        sh.open_pay();
    }
    let (data, addr, now) = (sh.desk.data.clone(), sh.desk.addr.clone(), sh.desk.now());
    let pay = sh.desk.sh.seller.pay.as_mut().ok_or_else(|| "读不到付款方式设置".to_string())?;
    pay.save_own(&data, &addr, now, on);
    let said = pay.said.clone();
    let kept = pay.ways.as_ref().map(|w| w.kept.clone()).unwrap_or_default();
    let bad = said.as_ref().is_some_and(|s| s.tone == crate::house::seller::Tone::Bad);
    use crate::house::i18n::{t, Key};
    let toast = match (&said, bad, on) {
        (Some(s), true, _) => Toast { tone: s.tone, head: s.detail.clone(), next: String::new(), detail: Some(s.name.clone()) },
        (_, _, true) => Toast { tone: crate::house::seller::Tone::Ok, head: t(Key::WlOwnOnSaid), next: String::new(), detail: None },
        (_, _, false) if !kept.is_empty() => Toast { tone: crate::house::seller::Tone::Ok, head: t(Key::WlOwnOffSaid), next: String::new(), detail: None },
        _ => Toast { tone: crate::house::seller::Tone::Note, head: t(Key::WlOwnOffBare), next: t(Key::WlOwnOffBareNext), detail: None },
    };
    let head = toast.head.clone();
    sh.desk.sh.toast(toast);
    if !bad {
        sh.load_wallet();
        super::payways::moved_after(sh, eravon_goods::resign::Reason::Fund);
    }
    sh.desk.tr.push(Step::WlFundOwn, eravon_payways::mark::FEATURE, on.to_string());
    Ok(head)
}

fn former_move(sh: &mut Shell, a: &Act) -> Said {
    if sh.desk.sh.wallet.is_none() {
        return Err("先打开钱包页".to_string());
    }
    let from = a.arg("a")?.trim().to_ascii_lowercase();
    let chain = chain_asked(sh, a)?;
    if let Some(w) = sh.write_why(crate::house::shell::Write::Chain(chain)) {
        let e = crate::house::seller::Said::bad("E_APP_WRITE", w);
        let line = format!("{}: {}", e.name, e.detail);
        sh.desk.sh.toast(Toast { tone: crate::house::seller::Tone::Bad, head: e.detail.clone(), next: String::new(), detail: Some(e.name.clone()) });
        return Err(line);
    }
    let said = from.clone();
    sh.spawn_wallet_at(Site::Page, true, move |s, data, me, mut w, t| {
        let t = *t;
        w.move_former(s, data, me, chain, &from, &move || t.live());
        w
    });
    sh.desk.tr.push(Step::WlFormerMove, eravon_wallet::mark::FEATURE, said.clone());
    Ok(said)
}

pub const SEND_FLAGS: [&str; 12] = ["to", "token", "units-text", "send", "wait", "table", "gas-limit", "max-fee", "priority-fee", "endpoint", "roots", "proxy"];

pub(crate) fn flags_of(a: &Act) -> Result<eravon_cli::shared::Flags, String> {
    eravon_cli::shared::Flags::read(&send_argv(a)).map_err(|m| format!("{m:?}"))
}

fn send_argv(a: &Act) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    let mut put = |k: &str, x: &str| {
        v.push(format!("--{k}"));
        v.push(x.to_string());
    };
    for (k, x) in &a.args {
        if SEND_FLAGS.contains(&k.as_str()) && !(k == "token" && x.trim().is_empty()) {
            put(k, x.trim());
        }
    }
    if let Some(x) = a.opt("again").or(a.opt("to-again")) {
        put("to-again", x.trim());
    }
    match (a.opt("units"), a.opt("amount")) {
        (Some(u), _) => put("amount", u.trim()),
        (None, Some(x)) if x != "all" => put("amount-text", x.trim()),
        _ => {}
    }
    if a.opt("send").is_none() {
        put("send", "true");
    }
    v
}


pub(crate) fn vouched(data: &str, me: &str, to: &str) -> bool {
    let book = eravon_orders::label::all(data, me).unwrap_or_default();
    let seats: Vec<String> = crate::house::addrbook::seats_here().into_iter().map(|(k, ..)| k).collect();
    eravon_addrbook::vouched(to, &book, &seats)
}

fn send(sh: &mut Shell, a: &Act) -> Said {
    let headless = a.opt("send").is_some();
    let seat = sh.desk.seat();
    let me = crate::house::shell::current_key(&sh.desk.data, seat).unwrap_or_default();
    if headless && sh.desk.sh.wallet.is_none() {
        sh.desk.sh.wallet = Some(crate::house::wallet::Wallet { me: me.to_ascii_lowercase(), ..Default::default() });
    }
    if sh.desk.sh.wallet.is_none() {
        return Err("先打开钱包页".to_string());
    }
    let to = a.arg("to")?.trim().to_string();
    let chain = match (headless, a.opt("chain").map(str::trim).filter(|x| !x.is_empty())) {
        (true, Some(x)) => x.parse::<u64>().map_err(|_| format!("chain 要链号,给的是 {x:?}"))?,
        (true, None) => crate::house::coin::here(&sh.desk.data, &me),
        (false, _) => chain_asked(sh, a)?,
    };
    let flags = flags_of(a)?;
    if headless && eravon_cli::send::asked(&flags) {
        let (inline, file) = eravon_cli::shared::nodes_given(&flags);
        let why = if inline.is_empty() && file.is_none() { sh.send_why(chain) } else { sh.send_why_reached(chain) };
        if let Some(w) = why {
            return Err(format!("E_APP_WRITE:{w}"));
        }
    }
    let seller = seat == Seat::Seller;
    let vouched = vouched(&sh.desk.data, &me, &to);
    if !headless {
        let token = a.opt("token").filter(|x| !x.is_empty());
        let amount = match a.opt("amount").unwrap_or("all") {
            "all" => eravon_wallet::send::Amount::All,
            x => eravon_wallet::send::Amount::Of(x.to_string()),
        };
        let again = (seller && !vouched).then(|| a.opt("again").unwrap_or_default().trim().to_string());
        let why = sh.write_why(crate::house::shell::Write::Chain(chain)).map(|w| crate::house::seller::Said::bad("E_APP_WRITE", w));
        let asked = sh.desk.sh.wallet.as_ref().map_or(Ok(()), |w| crate::house::asked(w.send_plan(&me, token, &amount, &to, again.as_deref()))).and_then(|()| why.map_or(Ok(()), Err));
        if let Err(e) = asked {
            let line = format!("{}: {}", e.name, e.detail);
            sh.desk.sh.toast(Toast { tone: crate::house::seller::Tone::Bad, head: e.detail.clone(), next: String::new(), detail: Some(e.name.clone()) });
            if let Some(w) = sh.desk.sh.wallet.as_mut() {
                w.said = Some(e);
            }
            return Err(line);
        }
        sh.desk.retry_on(crate::task::Kind::Wallet, a.clone());
    }
    let say = a.opt("units").or(a.opt("amount")).unwrap_or("all").to_string();
    sh.spawn_wallet_at(Site::Sheet("wallet-send"), true, move |s, data, me, mut w, t| {
        let t = *t;
        if headless && w.me.is_empty() {
            w.me = me.to_ascii_lowercase();
        }
        w.transfer(s, data, me, chain, &flags, seller, vouched, &move || t.live());
        w
    });
    sh.desk.tr.push(Step::WlSend, eravon_wallet::mark::FEATURE, say.clone());
    Ok(say)
}

#[cfg(test)]
mod tx_tests {
    use crate::house::act::Act;
    use crate::house::action::Action as Step;

    #[test]
    fn a_transaction_closed_leaves_no_step_behind() {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.desk.sh.wallet = Some(crate::house::wallet::Wallet { open_tx: Some("0xab".into()), ..Default::default() });
        let taken = sh.desk.tr.taken;
        assert_eq!(super::local(&mut sh, &Act::with(Step::WlTx, &[("open", "false")])), Ok("false".into()));
        assert_eq!(sh.desk.sh.wallet.as_ref().and_then(|w| w.open_tx.clone()), None);
        assert_eq!(sh.desk.tr.taken, taken, "closing writes no step, as the window's close did not");
    }
}
