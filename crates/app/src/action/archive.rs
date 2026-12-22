use super::*;

pub(super) fn set_log_asks(shell: &mut Shell, n: u64) -> Result<u64, crate::fault::Fault> {
    if !eravon_chain::action::asks_within(n) {
        return Err(crate::fault::Fault::known(crate::fault::Known::SettingsShape, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::LogAsksRange).to_string())));
    }
    shell.commit_settings(|s| s.log_asks = Some(n))?;
    eravon_chain::action::take_asks_cap(n);
    Ok(n)
}

pub(super) fn set_endpoints(shell: &mut Shell, specs: &str) -> Result<usize, crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    shell.may_save_settings()?;
    let mut named: Vec<(u64, Vec<String>)> = Vec::new();
    for one in specs.split_whitespace() {
        let shape = || Fault::known(Known::SettingsShape, one.to_string());
        let (c, u) = one.split_once('=').ok_or_else(shape)?;
        let c: u64 = c.trim().parse().map_err(|_| shape())?;
        let at = match named.iter().position(|(x, _)| *x == c) {
            Some(i) => i,
            None => {
                named.push((c, Vec::new()));
                named.len() - 1
            }
        };
        let u = u.trim().to_string();
        if !u.is_empty() {
            crate::house::settings::node_typed(one).map_err(|said| Fault::known(Known::SettingsShape, said))?;
            if !named[at].1.contains(&u) {
                named[at].1.push(u);
            }
        }
    }
    if named.is_empty() {
        return Err(Fault::known(Known::FieldMissing, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::TailReadNetNodes).to_string())));
    }
    if let Some((c, _)) = named.iter().find(|(c, _)| shell.settings.chain(*c).is_none()) {
        return Err(Fault::known(Known::ChainNotAdded, c.to_string()));
    }
    let touched: Vec<u64> = named.iter().map(|(c, _)| *c).collect();
    shell.commit_settings(|s| {
        for (c, urls) in named {
            if let Some(x) = s.chain_mut(c) {
                x.nodes = urls;
            }
        }
        s.network = None;
    })?;
    shell.desk.nodes_touched = touched;
    Ok(shell.settings.endpoints().len())
}

fn log_index_chain(shell: &Shell, chain: &str) -> Result<u64, crate::fault::Fault> {
    let c = crate::fault::whole_within_ceiling(chain, crate::lang::Key::Tail024)?;
    if shell.settings.chain(c).is_none() {
        return Err(crate::fault::Fault::known(crate::fault::Known::ChainNotAdded, c.to_string()));
    }
    Ok(c)
}

fn log_index_url(chain: u64, typed: &str) -> Result<String, crate::fault::Fault> {
    let text = typed.trim();
    let text = text.strip_prefix(&format!("{chain}=")).unwrap_or(text);
    if text.chars().any(char::is_whitespace) {
        return Err(crate::fault::Fault::known(crate::fault::Known::SettingsShape, crate::lang::both_of(|| crate::lang::t(crate::lang::Key::NetRpcSpace).to_string())));
    }
    if eravon_chain::rest::of_lane(text).is_some() {
        return Err(crate::fault::Fault::known(crate::fault::Known::SettingsShape, crate::lang::both_of(|| crate::chainx::address_said(text))));
    }
    let e = crate::chainx::typed(&format!("{chain}={text}")).map_err(|said| crate::fault::Fault::known(crate::fault::Known::SettingsShape, said))?;
    Ok(e.url.for_transport().to_string())
}

pub fn log_index_refused(chain: u64, typed: &str) -> Option<crate::fault::Fault> {
    log_index_url(chain, typed).err()
}

pub(super) fn add_log_index(shell: &mut Shell, chain: &str, url: &str) -> Result<(String, bool), crate::fault::Fault> {
    shell.may_save_settings()?;
    let c = log_index_chain(shell, chain)?;
    let url = log_index_url(c, url)?;
    if shell.settings.chain(c).is_some_and(|x| x.log_indexes.contains(&url)) {
        return Ok((url, false));
    }
    shell.commit_settings(|s| {
        if let Some(x) = s.chain_mut(c) {
            x.log_indexes.push(url.clone());
        }
    })?;
    shell.desk.nodes_touched = vec![c];
    Ok((url, true))
}

pub(super) fn remove_log_index(shell: &mut Shell, chain: &str, url: &str) -> Result<usize, crate::fault::Fault> {
    shell.may_save_settings()?;
    let c = log_index_chain(shell, chain)?;
    let url = log_index_url(c, url)?;
    let said = eravon_net::sayable(&url);
    let ours = |u: &String| *u == url || eravon_net::sayable(u) == said;
    if !shell.settings.chain(c).is_some_and(|x| x.log_indexes.iter().any(ours)) {
        return Err(crate::fault::Fault::known(crate::fault::Known::NotInList, said));
    }
    shell.commit_settings(|s| {
        if let Some(x) = s.chain_mut(c) {
            x.log_indexes.retain(|u| !ours(u));
        }
    })?;
    shell.desk.nodes_touched = vec![c];
    Ok(shell.settings.chain(c).map_or(0, |x| x.log_indexes.len()))
}

pub(super) fn remeasure(shell: &mut Shell) -> Option<crate::task::Spawned> {
    let root = shell.home.as_ref().map(|h| h.root().to_path_buf())?;
    Some(crate::action::spawn_for(shell, Kind::Archive, move || crate::house::measure(&root)))
}
