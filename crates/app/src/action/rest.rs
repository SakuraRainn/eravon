use super::*;

fn asked(shell: &Shell) -> (Vec<String>, Vec<String>, Vec<(String, String)>) {
    let g = shell.settings.ground();
    let rest: Vec<String> = g.chains().iter().flat_map(|c| g.rest_asked(*c).iter().map(move |b| format!("{c}={b}"))).collect();
    let mut keys: Vec<(String, String)> = shell.machine.rest_keys.0.clone();
    keys.sort();
    let services: Vec<String> = rest.iter().filter_map(|x| x.split_once('=')).filter_map(|(_, b)| eravon_chain::rest::service_key(b)).collect();
    keys.retain(|(s, _)| services.iter().any(|x| x.eq_ignore_ascii_case(s)));
    (g.endpoints(), rest, keys)
}

fn landed(shell: &mut Shell, before: &(Vec<String>, Vec<String>, Vec<(String, String)>)) {
    if asked(shell) != *before {
        shell.endpoints_landed();
    }
}

pub(super) fn set_rest_mode(shell: &mut Shell, on: bool) -> Result<bool, crate::fault::Fault> {
    let before = asked(shell);
    shell.commit_settings(|s| s.rest_on = on)?;
    landed(shell, &before);
    Ok(on)
}

pub enum Added {
    Row(String),
    Keyed(String),
}

fn chain_here(shell: &Shell, chain: &str) -> Result<u64, crate::fault::Fault> {
    let c = crate::fault::whole_within_ceiling(chain, crate::lang::Key::Tail024)?;
    if shell.settings.chain(c).is_none() {
        return Err(crate::fault::Fault::known(crate::fault::Known::ChainNotAdded, c.to_string()));
    }
    Ok(c)
}

fn rows_of(shell: &Shell, chain: u64) -> Vec<String> {
    shell.settings.chain(chain).map(|c| c.rest.clone()).unwrap_or_default()
}

pub fn add_refused(shell: &Shell, chain: u64, base: &str, key: &str) -> Option<crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    use crate::lang::Key as L;
    use eravon_chain::rest::NotABase;
    let target = match eravon_chain::rest::base_of(base) {
        Ok(t) => t,
        Err(why) => {
            let f = Fault::known(Known::SettingsShape, crate::lang::both_of(|| crate::chainx::address_said(&eravon_chain::rest::lane(base, 0))));
            return Some(match why {
                NotABase::Scheme | NotABase::Query => f.worded(Some(L::NetRestBaseBad), None),
                NotABase::Address(_) => f,
            });
        }
    };
    let key = key.trim();
    let service = target.authority();
    if (key.is_empty() && !eravon_chain::rest::file_gives(&service)) || key.chars().any(char::is_whitespace) {
        return Some(Fault::known(Known::SettingsShape, String::new()).worded(Some(L::NetRestKeyBad), None));
    }
    let listed = rows_of(shell, chain).iter().any(|b| eravon_chain::rest::service_key(b).is_some_and(|s| s == service));
    (listed && (key.is_empty() || shell.machine.rest_keys.of(&service).is_some_and(|k| !k.is_empty()))).then(|| Fault::known(Known::NetworkListed, service).worded(Some(L::NetRestListed), Some(L::NetRestListedNext)))
}

pub(super) fn add_rest(shell: &mut Shell, chain: &str, base: &str, key: &crate::secret::Secret) -> Result<Added, crate::fault::Fault> {
    let chain = chain_here(shell, chain)?;
    let added = add_rest_on(shell, chain, base, key)?;
    Ok(added)
}

fn add_rest_on(shell: &mut Shell, chain: u64, base: &str, key: &crate::secret::Secret) -> Result<Added, crate::fault::Fault> {
    if let Some(f) = add_refused(shell, chain, base, key.expose()) {
        return Err(f);
    }
    let target = eravon_chain::rest::base_of(base).map_err(|_| crate::fault::Fault::known(crate::fault::Known::SettingsShape, String::new()))?;
    let was = asked(shell);
    let key = key.expose().trim();
    let service = target.authority();
    if let Some(listed) = rows_of(shell, chain).iter().find(|b| eravon_chain::rest::service_key(b).is_some_and(|s| s == service)).cloned() {
        let key = key.to_string();
        shell.machine = crate::machine::update(|m| {
            m.rest_keys.0.retain(|(s, _)| !s.eq_ignore_ascii_case(&service));
            m.rest_keys.0.push((service.clone(), key));
        })?;
        landed(shell, &was);
        return Ok(Added::Keyed(listed));
    }
    shell.may_save_settings()?;
    let written = target.url();
    let push = |s: &mut crate::settings::Settings| {
        if let Some(c) = s.chain_mut(chain) {
            c.rest.push(written.clone());
        }
    };
    if key.is_empty() {
        shell.commit_settings(push)?;
        landed(shell, &was);
        return Ok(Added::Row(written));
    }
    let key = key.to_string();
    let before = shell.machine.rest_keys.clone();
    shell.machine = crate::machine::update(|m| {
        m.rest_keys.0.retain(|(s, _)| !s.eq_ignore_ascii_case(&service));
        m.rest_keys.0.push((service.clone(), key));
    })?;
    if let Err(f) = shell.commit_settings(push) {
        if let Ok(m) = crate::machine::update(|m| m.rest_keys = before) {
            shell.machine = m;
        }
        return Err(f);
    }
    landed(shell, &was);
    Ok(Added::Row(written))
}

pub(super) fn remove_rest(shell: &mut Shell, chain: &str, base: &str) -> Result<usize, crate::fault::Fault> {
    use crate::fault::{Fault, Known};
    let chain = chain_here(shell, chain)?;
    let service = eravon_chain::rest::service_key(base).ok_or_else(|| Fault::known(Known::SettingsShape, crate::lang::both_of(|| crate::chainx::address_said(&eravon_chain::rest::lane(base, 0)))))?;
    let ours = |b: &String| eravon_chain::rest::service_key(b).is_some_and(|s| s == service);
    if !rows_of(shell, chain).iter().any(ours) {
        return Err(Fault::known(Known::NotInList, service));
    }
    let before = asked(shell);
    shell.commit_settings(|s| {
        if let Some(c) = s.chain_mut(chain) {
            c.rest.retain(|b| !ours(b));
        }
    })?;
    drop_unread_key(shell, &service)?;
    landed(shell, &before);
    Ok(rows_of(shell, chain).len())
}

pub fn key_read_in(service: &str, here: &crate::settings::Settings, others: Option<Vec<Result<crate::settings::Settings, crate::fault::Fault>>>) -> bool {
    let ours = |s: &crate::settings::Settings| s.chains.iter().any(|c| c.rest.iter().any(|b| eravon_chain::rest::service_key(b).is_some_and(|k| k == service)));
    ours(here) || others.is_none_or(|all| all.iter().any(|s| s.as_ref().map_or(true, ours)))
}

fn other_homes(shell: &Shell) -> Option<Vec<Result<crate::settings::Settings, crate::fault::Fault>>> {
    let here = shell.home.as_ref().map(|h| h.root().to_path_buf());
    let homes = crate::local::homes().ok()?;
    Some(
        homes
            .into_iter()
            .filter(|(_, h)| here.as_ref().is_none_or(|x| !crate::home::same_place(x, h)))
            .map(|(_, h)| crate::settings::Settings::read(&crate::home::Home::bare(h)))
            .collect(),
    )
}

pub(super) fn drop_unread_key(shell: &mut Shell, service: &str) -> Result<(), crate::fault::Fault> {
    if key_read_in(service, &shell.settings, other_homes(shell)) {
        return Ok(());
    }
    shell.machine = crate::machine::update(|m| m.rest_keys.0.retain(|(s, _)| !s.eq_ignore_ascii_case(service)))?;
    Ok(())
}
