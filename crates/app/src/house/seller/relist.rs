use eravon_cli::deskops::relist as rl;

use super::{Field, Goods, Said};

#[derive(Clone, Debug, Default)]
pub struct Updates {
    pub filter: rl::Filter,
    pub items: Vec<rl::Item>,
    pub gas: Vec<rl::Gas>,
    pub asking: bool,
    pub report: Option<rl::Report>,
    pub said: Option<Said>,
    pub waiting: bool,
}

impl Updates {
    pub fn picked(&self) -> Vec<&rl::Item> {
        self.items.iter().filter(|i| self.filter.takes(i)).collect()
    }

    pub fn owed(&self) -> Vec<&rl::Item> {
        self.picked().into_iter().filter(|i| i.owes()).collect()
    }

    pub fn sendable(&self) -> Vec<&rl::Item> {
        self.owed().into_iter().filter(|i| i.state != rl::State::Company).collect()
    }

    pub fn links(&self) -> Vec<String> {
        self.report.as_ref().map(|r| r.done.iter().filter_map(|d| d.got.as_ref().ok().and_then(|m| m.link.clone())).collect()).unwrap_or_default()
    }
}

pub(crate) struct HouseChains<'a> {
    pub data: &'a str,
    pub addr: &'a str,
    pub key: &'a crate::house::orders::Key,
    pub live: &'a dyn Fn() -> bool,
}

impl rl::Chains for HouseChains<'_> {
    fn wire(&self, chain: u64) -> Result<eravon_cli::shared::Wire, (String, String)> {
        crate::house::orders::wire_on(self.data, self.addr, chain).map_err(|s| (s.name, s.detail))
    }

    fn send(&self, _chain: u64, w: &eravon_cli::shared::Wire, call: &eravon_standard::call::Call) -> Result<String, (String, String)> {
        use eravon_goods::goods::Sender as _;
        crate::house::orders::GoodsSend { key: self.key, addr: self.addr, w, live: self.live, last: None }.send(call)
    }

    fn ready(&self) -> Result<(), (String, String)> {
        if self.key.is_open() { Ok(()) } else { Err(("E_VAULT_LOCKED".into(), crate::house::i18n::t(crate::house::i18n::Key::OrdersLockedFirst))) }
    }
}


pub fn note_rows(items: &[rl::Item], expiring: usize, cands: &[(String, String, String)], lang: crate::lang::Lang) -> Vec<eravon_home::notes::Goods> {
    let mut lines = rl::lines(items);
    if expiring > 0 {
        match lines.iter_mut().find(|l| l.reason == "expiry") {
            Some(l) => l.waiting += expiring,
            None => lines.push(rl::Line { reason: "expiry".into(), cand: None, waiting: expiring, done: 0, at: 0 }),
        }
    }
    lines
        .iter()
        .map(|l| {
            let head = reason_said(lang, &l.reason, l.cand.as_deref(), cands);
            let tail = if l.waiting > 0 { crate::house::i18n::filln_in(lang, crate::house::i18n::Key::RelistWaitN, &[&l.waiting.to_string()]) } else { crate::house::i18n::filln_in(lang, crate::house::i18n::Key::RelistAutoDoneN, &[&l.done.to_string()]) };
            let of_line: Vec<&rl::Item> = items.iter().filter(|i| i.has(&l.reason) && l.cand.as_ref().is_none_or(|c| i.cands().iter().any(|x| rl::tail(x) == *c))).collect();
            let marker = of_line.iter().map(|i| i.version).max().unwrap_or(0);
            let faults: Vec<String> = of_line.iter().filter_map(|i| i.fault.as_ref().map(|(n, _)| crate::house::i18n::filln_in(lang, crate::house::i18n::Key::RelistFaultN, &[&i.name, &crate::house::refusal::what(lang, n).unwrap_or_else(|| n.clone())]))).collect();
            let name = if faults.is_empty() { format!("{head} · {tail}") } else { format!("{head} · {tail} · {}", faults.join(" · ")) };
            eravon_home::notes::Goods { id: subject_of(&l.reason, l.cand.as_deref()), name, why: eravon_home::notes::RELIST.into(), expiry: marker.max(l.at) }
        })
        .collect()
}

pub fn subject_of(reason: &str, cand: Option<&str>) -> String {
    match cand {
        Some(c) => format!("{reason}:{c}"),
        None => reason.to_string(),
    }
}

pub fn subject_parts(subject: &str) -> (String, Option<String>) {
    match subject.split_once(':') {
        Some((r, c)) => (r.to_string(), Some(c.to_string())),
        None => (subject.to_string(), None),
    }
}

pub fn cand_rows(data: &str, addr: &str) -> Vec<(String, String, String)> {
    eravon_cands::table::read(data, addr).map(|rows| rows.iter().map(|r| (r.row.label.clone(), r.row.kind.clone(), r.row.address.clone())).collect()).unwrap_or_default()
}

pub fn period(data: &str, addr: &str, now: u64, f: &Field, signer: &eravon_goods::sign::Signer, key: &crate::house::orders::Key, sweep: bool) -> Option<Said> {
    if !key.is_open() || !signer.is_open() || !signer.live() {
        return None;
    }
    if sweep {
        for chain in crate::house::sync::chains_of(data, addr, crate::house::sync::TRADE) {
            let c = super::goods::ctx(data, addr, f, now, signer, chain);
            let read = eravon_goods::goods::sweep_read(&c).ok().flatten();
            let _ = eravon_goods::goods::sweep_with(&c, read.as_ref());
        }
    }
    let items = rl::items(data, addr).ok()?;
    let picked = rl::clear_of_orders(data, addr, rl::auto_picked(&items));
    if picked.is_empty() {
        return None;
    }
    let make = |chain: u64| super::goods::ctx(data, addr, f, now, signer, chain);
    let live = || signer.live();
    let chains = HouseChains { data, addr, key, live: &live };
    let held = rl::held_by_orders(data, addr);
    let rep = rl::run(&rl::Run { data, me: addr, make: &make, chains: &chains, fees_seen: &[], held: &held }, &picked);
    Some(if rep.all_done() { done_said(crate::house::i18n::Key::RelistAutoDoneN, &rep) } else { first_bad(&rep).unwrap_or_else(|| Said::ok("")) })
}

pub fn sweep_wanted(data: &str, addr: &str) -> bool {
    let live = eravon_goods::goods::list(data, addr, "").is_ok_and(|rows| rows.iter().any(eravon_goods::goods::row_on_sale));
    live && eravon_cands::table::list(data, addr).is_ok_and(|t| !t.is_empty())
}

pub fn filter_of(reason: Option<&str>, cand: Option<&str>) -> rl::Filter {
    rl::Filter { reason: reason.filter(|x| !x.is_empty()).map(str::to_string), candidate: cand.filter(|x| !x.is_empty()).map(str::to_string), ids: Vec::new() }
}

impl Goods {
    pub fn updates_open(&mut self, data: &str, addr: &str, filter: rl::Filter) {
        let items = rl::items(data, addr).unwrap_or_default();
        self.edit = None;
        self.shown = None;
        self.bundle = None;
        self.updates = Some(Updates { filter, items, ..Updates::default() });
    }

    pub fn updates_after_sweep(&mut self, data: &str, addr: &str, key: &crate::house::orders::Key) {
        let Some(u) = self.updates.as_mut() else { return };
        u.waiting = false;
        u.items = rl::items(data, addr).unwrap_or_default();
        if !u.sendable().is_empty() {
            self.updates_ask(data, addr, key);
        }
    }

    pub fn updates_reread(&mut self, data: &str, addr: &str) {
        if let Some(u) = self.updates.as_mut() {
            u.items = rl::items(data, addr).unwrap_or_default();
        }
    }

    pub fn updates_ask(&mut self, data: &str, addr: &str, key: &crate::house::orders::Key) {
        let Some(u) = self.updates.as_mut() else { return };
        u.items = rl::items(data, addr).unwrap_or_default();
        let live = || true;
        let chains = HouseChains { data, addr, key, live: &live };
        let on = u.sendable();
        let mut list: Vec<u64> = on.iter().map(|i| i.chain).collect();
        list.sort_unstable();
        list.dedup();
        let gas: Vec<rl::Gas> = list.iter().map(|c| rl::gas(data, addr, *c, &on, &chains)).collect();
        u.gas = gas;
        u.asking = true;
        u.report = None;
        u.said = None;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn updates_send(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, key: &crate::house::orders::Key) {
        let Some(u) = self.updates.as_mut() else { return };
        u.asking = false;
        let shown = rl::fees_shown(&u.items.iter().collect::<Vec<_>>());
        u.items = rl::items(data, addr).unwrap_or_default();
        let picked: Vec<rl::Item> = u.sendable().into_iter().cloned().collect();
        let refs: Vec<&rl::Item> = picked.iter().collect();
        let make = |chain: u64| super::goods::ctx(data, addr, f, now, signer, chain);
        let live = || signer.live();
        let chains = HouseChains { data, addr, key, live: &live };
        let held = rl::held_by_orders(data, addr);
        let rep = rl::run(&rl::Run { data, me: addr, make: &make, chains: &chains, fees_seen: &shown, held: &held }, &refs);
        u.said = Some(if rep.all_done() { done_said(crate::house::i18n::Key::RelistDoneN, &rep) } else { first_bad(&rep).unwrap_or_else(|| Said::ok("")) });
        u.report = Some(rep);
        u.items = rl::items(data, addr).unwrap_or_default();
        self.reload(data, addr);
    }

    pub fn updates_close(&mut self) {
        match self.updates.as_mut() {
            Some(u) if u.asking => u.asking = false,
            _ => self.updates = None,
        }
    }

}

fn done_said(k: crate::house::i18n::Key, rep: &rl::Report) -> Said {
    let mut line = vec![crate::house::i18n::filln(k, &[&rep.done.len().to_string()])];
    line.extend(super::goods::vaults_said(crate::lang::lang(), &rep.vaults(), &|c| crate::house::coin::chain_name(c, None)));
    Said::ok(&line.join(" · "))
}

fn first_bad(rep: &rl::Report) -> Option<Said> {
    rep.done.iter().find_map(|d| d.got.as_ref().err().map(|(n, w)| Said::bad(n, w.clone())))
}

pub fn reason_said(lang: crate::lang::Lang, reason: &str, cand: Option<&str>, cands: &[(String, String, String)]) -> String {
    let t = |k| crate::house::i18n::get(lang, k).0;
    match reason {
        "candidate" => {
            let who = cand.and_then(|c| cands.iter().find(|(_, _, a)| rl::tail(a) == rl::tail(c))).map(|(label, kind, a)| (if label.trim().is_empty() { eravon_orders::table::short(a) } else { label.clone() }, kind.as_str()));
            match who {
                Some((name, "guild")) => crate::house::i18n::filln_in(lang, crate::house::i18n::Key::RelistGuildMoved, &[&name]),
                Some((name, _)) => crate::house::i18n::filln_in(lang, crate::house::i18n::Key::RelistJudgeMoved, &[&name]),
                None => crate::house::i18n::filln_in(lang, crate::house::i18n::Key::RelistJudgeMoved, &[&cand.map(eravon_orders::table::short).unwrap_or_default()]),
            }
        }
        "expiry" => t(crate::house::i18n::Key::RelistExpiry),
        "payout" => t(crate::house::i18n::Key::RelistPayout),
        _ => t(crate::house::i18n::Key::RelistFund),
    }
}

pub fn state_said(lang: crate::lang::Lang, i: &rl::Item) -> String {
    let t = |k| crate::house::i18n::get(lang, k).0;
    t(match i.state {
        rl::State::Unsigned | rl::State::Ready => crate::house::i18n::Key::RelistStateReady,
        rl::State::Fees => crate::house::i18n::Key::GoodsFeesNewTitle,
        rl::State::Next | rl::State::Revoke => crate::house::i18n::Key::RelistStateFinish,
        rl::State::Company => crate::house::i18n::Key::RelistStateCompany,
        rl::State::Changed => crate::house::i18n::Key::GoodsWaiting,
        rl::State::Rekeyed => crate::house::i18n::Key::RelistStateRekeyed,
        rl::State::Done => crate::house::i18n::Key::GoodsLinkLive,
    })
}

pub fn out(u: &Updates) -> eravon_literals::json::Out {
    use eravon_literals::json::Out;
    let items = u.picked().iter().map(|i| Out::O(vec![("auto", Out::B(i.auto)), ("chainId", Out::N(i.chain)), ("id", Out::S(i.id.clone())), ("reasons", Out::A(i.reasons.iter().map(|r| Out::S(r.clone())).collect())), ("state", Out::S(i.state.word().into())), ("version", Out::N(i.version))])).collect();
    let mut m = vec![
        ("asking", Out::B(u.asking)),
        ("gas", Out::A(u.gas.iter().map(eravon_cli::seller::relist_gas_out).collect())),
        ("items", Out::A(items)),
        ("reason", u.filter.reason.clone().map_or(Out::Null, Out::S)),
        ("candidate", u.filter.candidate.clone().map_or(Out::Null, Out::S)),
    ];
    if u.waiting {
        m.push(("waiting", Out::B(true)));
    }
    if let Some(r) = &u.report {
        m.push(("done", Out::A(r.done.iter().map(eravon_cli::seller::relist_done_out).collect())));
        m.push(("allDone", Out::B(r.all_done())));
    }
    if let Some(s) = &u.said {
        m.push(("said", s.out()));
    }
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}
