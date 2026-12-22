use eravon_literals::json::In;

use crate::action::{Action as Fam, ImportForm, RestoreHow};
use crate::secret::Secret;

pub const NAME: &str = "do";

fn text(st: &In, key: &str) -> Result<String, String> {
    st.get(key).and_then(In::as_str).map(str::to_string).ok_or_else(|| format!("{key} is missing or not text"))
}

fn text_or(st: &In, key: &str) -> String {
    st.get(key).and_then(In::as_str).unwrap_or_default().to_string()
}

fn secret(st: &In, key: &str) -> Result<Secret, String> {
    Ok(Secret::of(&text(st, key)?))
}

fn whole(st: &In, key: &str) -> Result<u64, String> {
    match st.get(key) {
        Some(In::Int(n)) if *n >= 0 => Ok(*n as u64),
        _ => Err(format!("{key} is missing or not a whole number")),
    }
}

fn flag(st: &In, key: &str) -> Result<bool, String> {
    match st.get(key) {
        Some(In::Bool(b)) => Ok(*b),
        _ => Err(format!("{key} is missing or not true or false")),
    }
}

fn texts(st: &In, key: &str) -> Result<Vec<String>, String> {
    let all = st.get(key).and_then(In::as_arr).ok_or_else(|| format!("{key} is missing or not a list"))?;
    all.iter().map(|x| x.as_str().map(str::to_string).ok_or_else(|| format!("{key} holds something that is not text"))).collect()
}

fn answers(st: &In) -> Result<Vec<(usize, Secret)>, String> {
    let all = st.get("answers").and_then(In::as_arr).ok_or_else(|| "answers is missing or not a list".to_string())?;
    all.iter()
        .map(|pair| match pair.as_arr() {
            Some([In::Int(at), In::Str(word)]) if *at >= 0 => Ok((*at as usize, Secret::of(word))),
            _ => Err("each answer is [place, word]".to_string()),
        })
        .collect()
}

fn role(st: &In) -> Result<crate::roles::Role, String> {
    let to = text(st, "to")?;
    crate::roles::Role::ALL.into_iter().find(|r| r.as_str() == to).ok_or_else(|| format!("to is not a seat: {to}"))
}

fn restore_how(st: &In) -> Result<RestoreHow, String> {
    match text(st, "how")?.as_str() {
        "first" => Ok(RestoreHow::FirstRun),
        "settings" => Ok(RestoreHow::Settings { pin: secret(st, "pin")? }),
        "locked" => Ok(RestoreHow::Locked { pin: secret(st, "pin")?, again: secret(st, "again")? }),
        other => Err(format!("how is first, settings or locked, not {other}")),
    }
}

fn import_form(st: &In) -> Result<ImportForm, String> {
    match st.get("words") {
        Some(_) => Ok(ImportForm::Words(secret(st, "words")?)),
        None => Ok(ImportForm::Keystore { path: text(st, "path")?, password: secret(st, "password")? }),
    }
}

fn phone_update(st: &In) -> Result<crate::update_phone::Do, String> {
    use crate::update_phone::Do;
    match text(st, "step")?.as_str() {
        "fetch" => Ok(Do::Fetch),
        "cancel" => Ok(Do::Cancel),
        "install" => Ok(Do::Install { again: st.get("again").is_some_and(|x| matches!(x, In::Bool(true))) }),
        "installed" => Ok(Do::Installed { status: whole(st, "status")?, message: text_or(st, "message") }),
        other => Err(format!("step is fetch, cancel, install or installed, not {other}")),
    }
}

pub fn of(st: &In) -> Result<Fam, String> {
    let name = text(st, NAME)?;
    Ok(match name.as_str() {
        "SelfCheck" => Fam::SelfCheck,
        "Measure" => Fam::Measure,
        "ReadIdentities" => Fam::ReadIdentities,
        "NewIdentity" => Fam::NewIdentity,
        "ConfirmIdentity" => Fam::ConfirmIdentity { answers: answers(st)?, label: text_or(st, "label") },
        "DropFresh" => Fam::DropFresh,
        "ImportIdentity" => Fam::ImportIdentity { form: import_form(st)?, label: text_or(st, "label") },
        "SwitchIdentity" => Fam::SwitchIdentity { id: text(st, "id")? },
        "DeleteIdentity" => Fam::DeleteIdentity { id: text(st, "id")?, pin: secret(st, "pin")? },
        "NameIdentity" => Fam::NameIdentity { id: text(st, "id")?, label: text_or(st, "label") },
        "SetPin" => Fam::SetPin { pin: secret(st, "pin")?, again: secret(st, "again")? },
        "Unlock" => Fam::Unlock { pin: secret(st, "pin")? },
        "Reseal" => Fam::Reseal { pin: secret(st, "pin")? },
        "ResetEmptyKeybox" => Fam::ResetEmptyKeybox,
        "SetMachineAside" => Fam::SetMachineAside,
        "Lock" => Fam::Lock,
        "ChangePin" => Fam::ChangePin { old: secret(st, "old")?, pin: secret(st, "pin")?, again: secret(st, "again")? },
        "RecoverWords" => Fam::RecoverWords { words: secret(st, "words")?, pin: secret(st, "pin")?, again: secret(st, "again")? },
        "RecoverKeystore" => Fam::RecoverKeystore { path: text(st, "path")?, password: secret(st, "password")?, pin: secret(st, "pin")?, again: secret(st, "again")? },
        "RevealWords" => Fam::RevealWords { pin: secret(st, "pin")? },
        "HideWords" => Fam::HideWords,
        "BackupKey" => Fam::BackupKey { pin: secret(st, "pin")?, password: secret(st, "password")?, again: secret(st, "again")?, dir: text(st, "dir")? },
        "SetAutoLock" => Fam::SetAutoLock { on: flag(st, "on")?, secs: whole(st, "secs")? },
        "SetPrimary" => Fam::SetPrimary { id: text(st, "id")?, pin: secret(st, "pin")? },
        "ExportBackup" => Fam::ExportBackup { pin: secret(st, "pin")?, password: secret(st, "password")?, again: secret(st, "again")?, dir: text(st, "dir")? },
        "PeekBackup" => Fam::PeekBackup { path: text(st, "path")?, password: secret(st, "password")? },
        "RestoreBackup" => Fam::RestoreBackup { path: text(st, "path")?, password: secret(st, "password")?, how: restore_how(st)? },
        "SetEndpoints" => Fam::SetEndpoints { specs: text(st, "specs")? },
        "SetLogAsks" => Fam::SetLogAsks { n: whole(st, "n")? },
        "SetLang" => {
            let v = text(st, "lang")?;
            Fam::SetLang { lang: crate::lang::Lang::ALL.into_iter().find(|l| l.as_str() == v).ok_or_else(|| format!("lang is zh or en, not {v}"))? }
        }
        "SetZone" => {
            let v = text(st, "zone")?;
            Fam::SetZone { zone: crate::when::Zone::parse(&v).ok_or_else(|| format!("zone is not known: {v}"))? }
        }
        "SetAppearance" => Fam::SetAppearance { appearance: text(st, "appearance")? },
        "AddChain" => Fam::AddChain { cells: texts(st, "cells")? },
        "ChooseChain" => Fam::ChooseChain { cells: texts(st, "cells")? },
        "CheckChain" => Fam::CheckChain { cells: texts(st, "cells")? },
        "RemoveChain" => Fam::RemoveChain { chain: text(st, "chain")? },
        "ListChains" => Fam::ListChains,
        "ReadChainGas" => Fam::ReadChainGas,
        "SetRefreshEvery" => Fam::SetRefreshEvery { typed: text(st, "typed")? },
        "SetProxy" => Fam::SetProxy { choice: text(st, "choice")? },
        "SetRestMode" => Fam::SetRestMode { on: flag(st, "on")? },
        "SetUpdateCheck" => Fam::SetUpdateCheck { on: flag(st, "on")? },
        "SetUpdateSmall" => Fam::SetUpdateSmall { on: flag(st, "on")? },
        "CheckPhoneUpdate" => Fam::CheckPhoneUpdate { code: whole(st, "code")?, auto: flag(st, "auto")? },
        "PhoneUpdate" => Fam::PhoneUpdate { what: phone_update(st)? },
        "AddRest" => Fam::AddRest { chain: text(st, "chain")?, base: text(st, "base")?, key: secret(st, "key")? },
        "RemoveRest" => Fam::RemoveRest { chain: text(st, "chain")?, base: text(st, "base")? },
        "AddLogIndex" => Fam::AddLogIndex { chain: text(st, "chain")?, url: text(st, "url")? },
        "RemoveLogIndex" => Fam::RemoveLogIndex { chain: text(st, "chain")?, url: text(st, "url")? },
        "SwitchRole" => Fam::SwitchRole { to: role(st)? },
        "House" => {
            let step = text(st, "step")?;
            let a = crate::house::action::Action::of(&step).ok_or_else(|| format!("step is not known: {step}"))?;
            let args = match st.get("args") {
                None => Vec::new(),
                Some(x) => crate::house::drive::args_of(x)?,
            };
            Fam::House(crate::house::act::Act { step: a, args })
        }
        other if Fam::NAMES.contains(&other) => return Err(super::buyer::refused(other)),
        other => return Err(format!("not an action: {other}")),
    })
}
