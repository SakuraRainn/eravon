use eravon_chain::endpoints::Table;
use eravon_chain::transport::Auto;

use crate::fault::Absent;

#[derive(Clone)]
pub struct Wire {
    pub t: Auto,
    pub table: Table,
    pub registries: Vec<String>,
    pub now: u64,
}

pub fn registries(injected: &[String]) -> Result<Vec<String>, Absent> {
    if !injected.is_empty() {
        return Ok(injected.iter().map(|s| s.to_ascii_lowercase()).collect());
    }
    Ok(vec![eravon_literals::constants::judge_registry().to_ascii_lowercase()])
}

impl Wire {
    pub fn on(route: &Result<(Auto, Table), (String, String)>, injected: &[String], now: u64) -> Result<Wire, Absent> {
        let registries = registries(injected)?;
        let (t, table) = route.clone().map_err(|(n, d)| Absent::Unreachable(format!("{n}:{d}")))?;
        Ok(Wire { t, table, registries, now })
    }

    pub fn of(data: &str, addr: &str, injected: &[String], now: u64) -> Result<Wire, Absent> {
        let chain = eravon_vault::store::network(data, addr).map_err(|e| Absent::Unreachable(format!("无法读取身份设置:{}", e.name())))?;
        Wire::of_chain(data, addr, chain, injected, now)
    }

    pub fn of_chain(data: &str, addr: &str, chain: u64, injected: &[String], now: u64) -> Result<Wire, Absent> {
        let registries = registries(injected)?;
        let (nodes, facts) = match eravon_vault::store::reach(data, addr, chain) {
            Ok(t) => t,
            Err(e) => return Err(Absent::Unreachable(format!("无法读取身份设置:{}", e.name()))),
        };
        if nodes.is_empty() {
            return Err(Absent::Unreachable("尚未配置节点".into()));
        }
        let table = Table::new(chain, nodes).map_err(|e| Absent::Unreachable(e.name().to_string()))?.with_facts(facts).with_kin(eravon_vault::store::kin(data, addr)).with_indexes(eravon_vault::store::indexes(data, addr));
        let t = Auto::web_roots().map_err(|e| Absent::Unreachable(e.name().to_string()))?;
        Ok(Wire { t, table, registries, now })
    }
}
