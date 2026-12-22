use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::settings::Section;
use crate::shell::Shell;

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    let s = a.step;
    if !matches!(
        s,
        Step::SetSection
            | Step::SetTokenAdd
            | Step::SetToken
            | Step::SetTokenClose
            | Step::SetTokenRemove
            | Step::SetTokenDecimals
            | Step::SetZkLink
            | Step::SetCompany
            | Step::SetTimeCheck
            | Step::SetPastCases
            | Step::SetNotifyAll
            | Step::SetNotifyOthers
            | Step::SetRotate
            | Step::SetRotateGo
            | Step::SetCompanyCheck
            | Step::SetEndpoints
            | Step::SetGas
            | Step::SetZikaron
            | Step::SetResetup
            | Step::SetChainHome
    ) {
        return None;
    }
    if sh.desk.sh.seller.settings.is_none() {
        sh.open_settings();
    }
    Some(match s {
        Step::SetResetup => wizard(sh, s),
        Step::SetChainHome => chain_home(sh, a),
        _ => act(sh, a),
    })
}

fn chain_home(sh: &mut Shell, a: &Act) -> Said {
    sh.desk.chain_homed = None;
    use eravon_cli::deskops::chain as dc;
    use eravon_vault::chains as cs;
    let refuse = |n: eravon_cli::deskops::No| format!("{}: {}", n.name, n.detail());
    let typed = a.arg("chain")?;
    let chain = typed.trim().parse::<u64>().map_err(|_| format!("{}: {typed}", dc::E_CHAIN_NOT_ADDED))?;
    let mut probe = sh.settings.clone();
    let moved = cs::set_home(&mut probe, chain).map_err(|u| refuse(dc::unhomed_no(u)))?;
    let (data, me) = (sh.desk.data.clone(), sh.desk.addr.clone());
    if moved && cs::trade_chains(&sh.settings).iter().any(|c| cs::rotating_on(&data, &me, *c)) {
        return Err(refuse(dc::kept_no(chain, cs::Kept::Rotating)));
    }
    if moved {
        sh.commit_settings(|s| {
            let _ = cs::set_home(s, chain);
        })
        .map_err(|f| {
            let s = crate::house::said_fault(&f);
            format!("{}: {}", s.name, s.detail)
        })?;
    }
    let others = others_homed(&data, &me, chain);
    if moved || others.iter().any(|o| o.moved) {
        sh.settings_written();
        sh.moved();
        sh.chains_moved();
        crate::chainx::forget_serving();
        sh.endpoints_landed();
    }
    let head = crate::fill!(crate::house::i18n::Key::ChainHomeSet; crate::house::coin::chain_name_in(crate::lang::lang(), chain, None));
    sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Ok, head: head.clone(), next: String::new(), detail: None });
    let homed = crate::house::desk::Homed { chain, moved, others };
    sh.desk.hand(|a| crate::cli_local::homed_out(Some(&homed), a));
    sh.desk.chain_homed = Some(homed);
    sh.desk.tr.push(a.step, eravon_literals::trace::Feature::S9, head.clone());
    sh.desk.flush();
    Ok(head)
}

fn others_homed(data: &str, me: &str, chain: u64) -> Vec<crate::house::desk::HomedOther> {
    use eravon_vault::chains as cs;
    let Ok((row, here)) = eravon_vault::records::seat_of(me) else { return Vec::new() };
    row.seats()
        .into_iter()
        .filter(|r| *r != here)
        .filter_map(|r| {
            let address = row.current(r)?.hex();
            let seat = eravon_vault::vault::seat_of(r).word();
            let mut probe = match eravon_vault::store::home_settings(data, &address) {
                Ok(p) => p?,
                Err(e) => return Some(crate::house::desk::HomedOther { seat, address, moved: false, skipped: Some(e.name().to_string()), failed: Some(e.detail()) }),
            };
            let (moved, skipped, failed) = match cs::set_home(&mut probe, chain) {
                Err(u) => (false, Some(eravon_cli::deskops::chain::unhomed_no(u).name), None),
                Ok(false) => (false, None, None),
                Ok(true) => match eravon_vault::store::change_home(data, &address, |s| {
                    let _ = cs::set_home(s, chain);
                }) {
                    Ok(()) => (true, None, None),
                    Err(e) => (false, Some(e.name().to_string()), Some(e.detail())),
                },
            };
            Some(crate::house::desk::HomedOther { seat, address, moved, skipped, failed })
        })
        .collect()
}

fn wizard(sh: &mut Shell, s: Step) -> Said {
    sh.reread_ready();
    if let Some((name, detail)) = sh.desk.ready.unread.clone() {
        return Err(crate::house::refusal::said(crate::lang::lang(), &name, &detail));
    }
    sh.desk.wizard_due = true;
    sh.desk.tr.push(s, eravon_literals::trace::Feature::S9, String::new());
    Ok("向导".into())
}

fn on_off(a: &Act, k: &str) -> Result<bool, String> {
    match a.arg(k)?.as_str() {
        "on" => Ok(true),
        "off" => Ok(false),
        other => Err(format!("开关只收 on 或 off:{other}")),
    }
}

fn act(sh: &mut Shell, a: &Act) -> Said {
    let (data, now) = (sh.desk.data.clone(), sh.desk.now());
    let env = crate::house::settings::Env { home: sh.desk.sh.seller.field.home.clone() };
    let w = |k: crate::house::i18n::Key| crate::house::i18n::t(k);
    let step = a.step;
    match step {
        Step::SetGas => {
            sh.spawn_settings(step, crate::house::flow::Ask::Asked, |s, d| s.read_gas(d));
            return Ok(step.name().to_string());
        }
        Step::SetCompanyCheck => {
            sh.spawn_settings(step, crate::house::flow::Ask::Asked, |s, d| s.company_check(d));
            return Ok(step.name().to_string());
        }
        Step::SetCompany if on_off(a, "on")? => {
            let addr = a.opt("a").unwrap_or_default().to_string();
            let me = sh.desk.sh.seller.settings.as_ref().map(|s| s.me.clone()).unwrap_or_default();
            if let Err(e) = crate::house::asked(crate::house::settings::company_plan(&data, &me, &addr)) {
                return Ok(settings_said(sh, e));
            }
            let word = w(crate::house::i18n::Key::CompanyOnSaid);
            sh.spawn_settings(step, true, move |s, d| s.set_company(d, &env, true, &addr, now, &word));
            return Ok(step.name().to_string());
        }
        Step::SetTokenAdd => {
            let chain = step_chain(sh, a)?;
            let (ad, l, d) = (a.arg("a")?, a.opt("label").unwrap_or_default().to_string(), a.opt("d").unwrap_or_default().to_string());
            sh.spawn_settings(step, true, move |s, data| s.token_add(data, chain, &ad, &l, &d, now));
            return Ok(step.name().to_string());
        }
        Step::SetSection => {
            let name = a.arg("s")?;
            let to = if name == "home" { None } else { Some(Section::of(&name).ok_or_else(|| format!("没有这一节:{name}"))?) };
            to_section(sh, to)?;
            return Ok(name);
        }
        _ => {}
    }
    if step == Step::SetRotate && a.opt("keep").is_some() {
        let on = on_off(a, "keep")?;
        let Some(crate::house::cards::SetCard::Rotate { keep, .. }) = sh.desk.set_card.as_mut() else { return Err("换钥卡没开".to_string()) };
        *keep = on;
        sh.desk.flush();
        return Ok(format!("{} · keep {}", step.name(), if on { "on" } else { "off" }));
    }
    if step == Step::SetRotate {
        sh.desk.set_card = Some(crate::house::cards::SetCard::Rotate { keep: false, let_expire: Vec::new(), revoke: Vec::new() });
        if let Some(x) = sh.desk.sh.seller.settings.as_mut() {
            x.rotate = None;
        }
        sh.rotate_list_due();
        return Ok(step.name().to_string());
    }
    if step == Step::SetRotateGo {
        let keep = on_off(a, "v")?;
        let ids = |k: &str| a.opt(k).map(|v| v.split(',').map(str::trim).filter(|x| !x.is_empty()).map(str::to_string).collect::<Vec<_>>()).unwrap_or_default();
        let (let_expire, revoke) = (ids("letExpire"), ids("revoke"));
        let leave = a.opt("leave").is_some_and(|v| v == "on");
        sh.spawn_settings_keyed(step, move |s, ses, data| s.rotate_go(data, ses, keep, &let_expire, &revoke, leave, now));
        return Ok(step.name().to_string());
    }
    if step == Step::SetEndpoints {
        let on = step_chain(sh, a)?;
        let got = crate::house::settings::Settings::endpoint_specs(on, &crate::house::settings::nodes_of(a.opt("v").unwrap_or_default()))
            .and_then(|specs| {
                match crate::action::apply_settled(sh, crate::action::Action::SetEndpoints { specs }) {
                    crate::action::Applied::Trouble(f) => Err(crate::house::said_fault(&f)),
                    _ => Ok(()),
                }
            });
        let x = sh.desk.sh.seller.settings.as_mut().ok_or_else(|| "先打开设置那一页".to_string())?;
        let n = crate::house::settings::nodes_of(a.opt("v").unwrap_or_default()).len();
        x.endpoints_set(&data, &env, got, &crate::fill!(crate::house::i18n::Key::EndpointsSaid; n.to_string()));
        let said = x.said.as_ref().map_or(String::new(), |s| format!("{} · {}", s.name, s.detail));
        set_after_on(sh, step, &[on]);
        return Ok(format!("{} · {said}", step.name()));
    }
    if step == Step::SetNotifyOthers {
        let on = on_off(a, "v")?;
        let x = sh.desk.sh.seller.settings.as_mut().ok_or_else(|| "先打开设置那一页".to_string())?;
        x.set_notify_others(&data, &env, on, &w(crate::house::i18n::Key::SettingSaved));
        let said = x.said.as_ref().map_or(String::new(), |s| format!("{} · {}", s.name, s.detail));
        if on {
            sh.refresh_for(crate::house::refresh::Cause::Page, None);
        } else {
            sh.reread_home_after_setting();
        }
        return Ok(format!("{} · {said}", step.name()));
    }
    if step == Step::SetNotifyAll {
        let on = on_off(a, "v")?;
        let x = sh.desk.sh.seller.settings.as_mut().ok_or_else(|| "先打开设置那一页".to_string())?;
        x.set_notify_all(&data, &env, on, &w(crate::house::i18n::Key::SettingSaved));
        let said = x.said.as_ref().map_or(String::new(), |s| format!("{} · {}", s.name, s.detail));
        if let Some((path, key)) = sh.desk.watch_at.clone() {
            if let Ok(mut list) = crate::house::lookout::read(&path, &key) {
                list.all = on;
                if let Err(e) = crate::house::lookout::write(&path, &key, &list) {
                    sh.desk.tr.push(step, crate::house::mark::FEATURE, format!("守望单写不成:{e}"));
                }
            }
        }
        sh.spawn_bhome();
        return Ok(format!("{} · {said}", step.name()));
    }
    let chain = step_chain(sh, a)?;
    let x = sh.desk.sh.seller.settings.as_mut().ok_or_else(|| "先打开设置那一页".to_string())?;
    match step {
        Step::SetToken => x.token_open(&data, chain, &a.arg("a")?),
        Step::SetTokenClose => x.token_close(),
        Step::SetTokenRemove => x.token_remove(&data, chain, &a.arg("a")?, now),
        Step::SetTokenDecimals => x.token_decimals(&data, chain, &a.arg("a")?, &a.arg("d")?, now),
        Step::SetZkLink => x.set_zk_link(&data, &env, on_off(a, "v")?, now, &w(crate::house::i18n::Key::SettingSaved)),
        Step::SetCompany => x.set_company(&data, &env, false, "", now, &w(crate::house::i18n::Key::CompanyOffSaid)),
        Step::SetTimeCheck => x.set_time_check(&data, &env, on_off(a, "v")?, now, &w(crate::house::i18n::Key::SettingSaved)),
        Step::SetPastCases => x.set_past_cases(&data, &env, on_off(a, "v")?, now, &w(crate::house::i18n::Key::SettingSaved)),
        _ => x.set_zikaron(&data, &env, a.opt("dir").unwrap_or_default(), now, &w(crate::house::i18n::Key::ZkDirSaid)),
    }
    let said = x.said.as_ref().map_or(String::new(), |s| format!("{} · {}", s.name, s.detail));
    set_after(sh, step);
    Ok(format!("{} · {said}", step.name()))
}

pub(crate) fn step_chain(sh: &Shell, a: &Act) -> Result<u64, String> {
    match a.opt("c").or_else(|| a.opt("chain")) {
        None => Ok(eravon_vault::store::chain_of(&sh.settings)),
        Some(c) => {
            let n = c.trim().parse::<u64>().map_err(|_| format!("链号不是整数:{c}"))?;
            if sh.settings.chain(n).is_none() {
                return Err(format!("{}:{n}", crate::fault::Known::ChainNotAdded.as_str()));
            }
            Ok(n)
        }
    }
}

fn settings_said(sh: &mut Shell, e: crate::house::seller::Said) -> String {
    let line = format!("{} · {}", e.name, e.detail);
    sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Bad, head: crate::house::refusal::said(crate::lang::lang(), &e.name, &e.detail), next: String::new(), detail: Some(e.name.clone()) });
    if let Some(s) = sh.desk.sh.seller.settings.as_mut() {
        s.said = Some(e);
    }
    line
}

fn set_after(sh: &mut Shell, step: Step) {
    set_after_on(sh, step, &[]);
}

fn set_after_on(sh: &mut Shell, step: Step, chains: &[u64]) {
    let writes = !matches!(step, Step::SetToken | Step::SetTokenClose);
    if writes && crate::house::settings::took(sh.desk.sh.seller.settings.as_ref().and_then(|s| s.said.as_ref())) {
        sh.moved();
    }
    if matches!(step, Step::SetEndpoints | Step::SetPastCases) {
        sh.endpoints_landed_on(chains);
    }
    let said = sh.desk.sh.seller.settings.as_ref().and_then(|s| s.said.clone());
    if let Some(x) = said {
        sh.desk.sh.toast(crate::house::shell::Toast { tone: x.tone, head: x.detail.clone(), next: String::new(), detail: if x.tone == crate::house::seller::Tone::Bad { Some(x.name.clone()) } else { None } });
        if x.tone == crate::house::seller::Tone::Ok {
            sh.desk.set_card = None;
        }
    }
    sh.refresh_addr();
    sh.desk.tr.push(step, eravon_literals::trace::Feature::S9, String::new());
    sh.desk.flush();
}


pub(crate) fn to_section(sh: &mut Shell, to: Option<Section>) -> Result<(), String> {
    let now = sh.desk.now();
    let x = sh.desk.sh.seller.settings.as_mut().ok_or_else(|| "先打开设置那一页".to_string())?;
    let moved = x.go_section(to);
    sh.desk.tr.push(Step::SetSection, eravon_literals::trace::Feature::S9, to.map_or("home", Section::name).to_string());
    if moved && to == Some(Section::Tokens) && x.tokens.iter().any(|r| r.source == eravon_vault::tokens::FROM_PENDING) {
        sh.spawn_settings(Step::SetSection, false, move |s, d| s.fill_pending(d, now));
    }
    if moved && to == Some(Section::Network) {
        let _ = sh.ensure(crate::house::run::Due::NetGas);
    }
    sh.desk.flush();
    Ok(())
}
