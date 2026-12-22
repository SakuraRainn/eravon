use eravon_home::notes::{self, Kind, Note};
use eravon_literals::json::Out;
use eravon_orders::status::Word;
use eravon_orders::table;

use crate::house::buyer_orders::BRow;
use crate::house::seam;
use crate::house::seller::Said;

fn said((n, d): eravon_home::Why) -> Said {
    Said::bad(&n, d)
}

pub const ORDER_ROWS: usize = 6;

#[derive(Clone, Debug, Default)]
pub struct BHome {
    pub me: String,
    pub chain: u64,
    pub anchor: String,
    pub others: Vec<(String, String, u64)>,
    pub stopped: bool,
    pub now: u64,
    pub active: Option<Result<u64, Said>>,
    pub done: Option<Result<u64, Said>>,
    pub balance: Option<Result<eravon_wallet::balance::Balances, Said>>,
    pub balances: Vec<(u64, Option<Result<eravon_wallet::balance::Balances, Said>>)>,
    pub orders: Vec<BRow>,
    pub activity: Option<Result<Vec<eravon_home::activity::Act>, Said>>,
    pub notes: Option<Result<Vec<Note>, Said>>,
    pub marks: Vec<(String, bool, bool)>,
    pub badge: u64,
    pub system: Vec<Note>,
    pub toast: Option<Said>,
    pub copied: Option<String>,
    pub notify_failed: Vec<String>,
    pub short: Vec<u64>,
    pub watched: Vec<crate::house::lookout::Seen>,
    pub reach: Vec<crate::house::lookout::Reach>,
    pub sent: Vec<(String, String)>,
    pub notify_all: bool,
    pub flows_watch: Vec<crate::house::lookout::FlowWatch>,
}

fn active_of(rows: &[BRow]) -> u64 {
    crate::house::shown::order::counts(rows).0 as u64
}


fn confirm(out: &mut Vec<Note>, name: &str, r: &BRow) {
    for end in confirm_ends(r) {
        out.push(notes::note(Kind::Confirm, name, &r.row.instance, crate::fill!(crate::house::i18n::Key::BhNoteConfirm; name.to_string(), eravon_orders::when::day(end).to_string()), end));
    }
}


fn confirm_ends(r: &BRow) -> Vec<u64> {
    vec![r.row.deadline]
}


pub fn resumes(asked: bool, had: bool) -> bool {
    asked || had
}


fn product_of(r: &BRow) -> &str {
    if r.row.product.is_empty() { &r.product } else { &r.row.product }
}

fn with_product(r: &BRow) -> table::Row {
    table::Row { product: product_of(r).to_string(), ..r.row.clone() }
}

fn name_of(r: &BRow) -> String {
    if !crate::house::shown::order::opened(&r.row) && !r.product.is_empty() { r.product.clone() } else { table::name(&r.row) }
}

impl BHome {
    pub fn open(s: &eravon_vault::session::Session, data: &str, me: &str) -> BHome {
        BHome::merge(crate::house::sync::chains_of(data, me, crate::house::sync::ALL).into_iter().map(|c| BHome::open_on(s, data, me, c)).collect(), &crate::house::sync::chains_of(data, me, crate::house::sync::TRADE)).with_claims(s, data, crate::lang::lang())
    }

    pub fn with_claims(mut self, s: &eravon_vault::session::Session, data: &str, lang: crate::house::i18n::Lang) -> BHome {
        if self.stopped || self.me.is_empty() {
            return self;
        }
        let at = crate::house::desk::wall_now();
        let mine = eravon_wallet::flows::read(data, &self.me).unwrap_or_default();
        let claims = crate::house::flows::claims_of(lang, &mine, at);
        let mut watch: Vec<crate::house::lookout::FlowWatch> = mine.iter().flat_map(|f| crate::house::flows::watch_of(lang, f, None)).collect();
        let others = if eravon_vault::store::others_on(data) { crate::house::flows::others_due(s, data, &self.me, eravon_store::vault::Seat::Buyer, at, lang) } else { Vec::new() };
        let mut v = match self.notes.take() {
            Some(Ok(v)) => v,
            Some(Err(e)) if claims.is_empty() && others.is_empty() => {
                self.notes = Some(Err(e));
                return self;
            }
            Some(Err(e)) => vec![notes::chain_unread(self.chain, &e.name, &e.detail, crate::house::i18n::filln)],
            None => Vec::new(),
        };
        v.extend(claims);
        for o in others {
            watch.extend(o.watch);
            if o.due == 0 {
                continue;
            }
            let n = self.others.iter().find(|(id, _, _)| *id == o.id).map_or(0, |x| x.2) + o.due;
            match self.others.iter_mut().find(|(id, _, _)| *id == o.id) {
                Some(x) => x.2 = n,
                None => self.others.push((o.id.clone(), o.name.clone(), n)),
            }
            v.retain(|x| x.key != format!("{OTHER_KEY}{}", o.id));
            v.push(other_note(&o.id, &o.name, n));
        }
        let v = notes::dedupe(v);
        self.badge = notes::badge(&v, &self.marks);
        self.system = notes::due(&v, self.now.max(1), &self.marks).into_iter().cloned().collect();
        self.notes = Some(Ok(v));
        self.flows_watch = watch;
        self
    }

    pub fn merge(mut parts: Vec<BHome>, trade: &[u64]) -> BHome {
        let many = parts.len() > 1;
        let short = crate::house::home::short_of(&parts.iter().map(|h| (h.chain, matches!(h.active, Some(Ok(_))) && matches!(h.done, Some(Ok(_))))).collect::<Vec<_>>(), trade);
        let order: Vec<u64> = parts.iter().map(|h| h.chain).collect();
        let at = parts.iter().position(|h| trade.contains(&h.chain)).unwrap_or(0);
        if many {
            for h in &mut parts {
                if let Some(Err(e)) = &h.notes {
                    h.notes = Some(Ok(vec![notes::chain_unread(h.chain, &e.name, &e.detail, crate::house::i18n::filln)]));
                }
            }
        }
        let mut base = if parts.is_empty() { return BHome::default() } else { parts.remove(at) };
        base.short = short;
        base.balances = vec![(base.chain, base.balance.clone())];
        let sum = |a: Option<Result<u64, Said>>, b: Option<Result<u64, Said>>| match (a, b) {
            (Some(Ok(x)), Some(Ok(y))) => Some(Ok(x + y)),
            (Some(Ok(x)), _) | (_, Some(Ok(x))) => Some(Ok(x)),
            (a, b) => a.or(b),
        };
        for h in parts {
            base.active = sum(base.active.take(), h.active);
            base.done = sum(base.done.take(), h.done);
            base.balances.push((h.chain, h.balance));
            base.orders.extend(h.orders);
            base.activity = match (base.activity.take(), h.activity) {
                (Some(Ok(mut a)), Some(Ok(b))) => {
                    a.extend(b);
                    Some(Ok(a))
                }
                (Some(Err(e)), _) | (_, Some(Err(e))) => Some(Err(e)),
                (a, b) => a.or(b),
            };
            base.notes = match (base.notes.take(), h.notes) {
                (Some(Ok(mut a)), Some(Ok(b))) => {
                    a.extend(b);
                    Some(Ok(a))
                }
                (Some(Err(e)), _) | (_, Some(Err(e))) => Some(Err(e)),
                (a, b) => a.or(b),
            };
            base.now = base.now.max(h.now);
            base.toast = base.toast.or(h.toast);
            base.watched.extend(h.watched);
            base.reach.extend(h.reach);
            base.sent.extend(h.sent);
        }
        base.balances.sort_by_key(|(c, _)| order.iter().position(|x| x == c));
        if !many {
            return base;
        }
        base.notes = base.notes.map(|r| r.map(notes::dedupe));
        if let Some(Ok(v)) = &base.notes {
            base.badge = notes::badge(v, &base.marks);
            base.system = notes::due(v, base.now, &base.marks).into_iter().cloned().collect();
        }
        base.orders.sort_by(|a, b| b.row.placed.cmp(&a.row.placed));
        base.orders.truncate(ORDER_ROWS);
        if let Some(Ok(a)) = base.activity.as_mut() {
            crate::house::home::ranked(a);
        }
        base
    }

    pub fn open_on(s: &eravon_vault::session::Session, data: &str, me: &str, chain: u64) -> BHome {
        crate::house::mark::mark(crate::house::mark::FEATURE_P8);
        if !s.is_open() || me.is_empty() {
            return BHome { me: me.to_ascii_lowercase(), stopped: true, ..BHome::default() };
        }
        let mut h = BHome { me: me.to_ascii_lowercase(), chain, ..BHome::default() };
        if eravon_vault::store::home_settings(data, me).ok().flatten().is_some_and(|hs| eravon_vault::chains::is_wallet(&hs, chain)) {
            h.balance = Some(crate::house::orders::wire_on(data, me, chain).map(|w| eravon_wallet::balance::read_at(&w, data, me, &[], Some(crate::house::desk::wall_now()))));
            return h;
        }
        let bo = crate::house::buyer_orders::BOrders::load_on(s, data, me, chain);
        h.anchor = eravon_vault::keyset::root_of(s, me);
        let anchor = h.anchor.clone();
        let rows: Result<Vec<BRow>, Said> = match &bo.unscanned {
            Some(u) => Err(u.clone()),
            None => bo.rows.clone().unwrap_or_else(|| Err(Said::bad("E_APP_SCRIPT", crate::house::i18n::t(crate::house::i18n::Key::BhTableUnread)))),
        };
        let rows = rows.map(|v| v.into_iter().filter(|r| r.row.chain_id == chain).collect::<Vec<BRow>>());
        let wire = match crate::house::orders::wire_on(data, me, chain) {
            Ok(w) => w,
            Err(e) => {
                h.toast = (e.name != eravon_watch::E_NO_ENDPOINT).then(|| e.clone());
                h.active = Some(Err(e.clone()));
                h.done = Some(Err(e.clone()));
                h.balance = Some(Err(e.clone()));
                h.activity = Some(Err(e.clone()));
                h.notes = Some(Err(e));
                return h;
            }
        };
        let sw = crate::house::orders::sw(&wire);
        let now = eravon_home::chain_now(&sw).map(|x| x.0).map_err(said);
        h.now = now.clone().unwrap_or(0);
        let tokens = rows.as_ref().map(|v| crate::house::wallet::tokens_in(v.iter().map(|r| r.row.token.as_str()))).unwrap_or_default();
        let bal = eravon_wallet::balance::read_at(&wire, data, me, &tokens, Some(crate::house::desk::wall_now()));
        let rows = rows.map(|mut v| {
            for r in v.iter_mut().filter(|r| r.row.decimals.is_none()) {
                r.row.decimals = bal.coins.iter().find(|c| c.token.eq_ignore_ascii_case(&r.row.token)).and_then(|c| c.decimals);
            }
            v
        });
        h.balance = Some(Ok(bal));
        match &rows {
            Ok(v) => {
                h.active = Some(Ok(active_of(v)));
                h.done = Some(Ok(crate::house::shown::order::counts(v).1 as u64));
                let all: Vec<table::Row> = v.iter().map(|r| r.row.clone()).collect();
                h.orders = v.iter().filter(|r| !table::done_in(&all, &r.row)).take(ORDER_ROWS).cloned().collect();
            }
            Err(e) => {
                h.active = Some(Err(e.clone()));
                h.done = Some(Err(e.clone()));
                h.toast = Some(e.clone());
            }
        }
        h.activity = Some(activity(&sw, data, &bo.owners, &rows));
        let offered: Vec<(String, Result<Vec<(String, u64)>, Said>)> = rows.as_ref().map(|v| v.iter().filter(|r| r.row.status.as_ref().is_ok_and(|s| s.word == Word::Disputed)).map(|r| (r.row.instance.to_ascii_lowercase(), posted(&wire, r))).collect()).unwrap_or_default();
        let ns = rows.as_ref().map_err(Clone::clone).and_then(|v| now.clone().and_then(|t| gather(&wire, v, t, &offered)));
        let others = if eravon_vault::store::others_on(data) { others_pending(s, data, me, chain, &wire, now.as_ref().ok().copied()) } else { Others::default() };
        h.others = others.pending;
        let ns = ns.map(|v| crate::house::refresh::with_unread(v, chain));
        let unread = ns.as_ref().err().cloned();
        let ns = ns.or_else(|e| Ok::<Vec<Note>, Said>(vec![notes::chain_unread(chain, &e.name, &e.detail, crate::house::i18n::filln)]));
        let ns = ns.map(|mut v| {
            v.extend(h.others.iter().map(|(id, name, n)| other_note(id, name, *n)));
            v
        });
        if let Ok(v) = &rows {
            let all: Vec<table::Row> = v.iter().map(|r| r.row.clone()).collect();
            let live: Vec<&BRow> = v.iter().filter(|r| !table::done_in(&all, &r.row)).collect();
            h.watched = v.iter().map(|r| watched_of(r, offered.iter().find(|(i, _)| i.eq_ignore_ascii_case(&r.row.instance)).and_then(|(_, o)| o.as_ref().ok()), live.iter().any(|l| l.row.instance == r.row.instance))).map(|x| match &others.me_name { Some(n) => named_watch(x, n), None => x }).chain(others.watched).collect();
            let (nodes, facts) = eravon_vault::store::reach(data, me, chain).unwrap_or_else(|_| (Vec::new(), eravon_literals::constants::Facts::known(chain)));
            let indexes = eravon_vault::store::indexes(data, me);
            let on = |l: &[(u64, String)]| l.iter().filter(|(c, _)| *c == chain).map(|(_, u)| u.clone()).collect::<Vec<String>>();
            h.reach = vec![crate::house::lookout::Reach { chain, nodes, floor: facts.floor, pace_ms: facts.pace_ms, logic: wire.logic.clone(), log_indexes: on(&indexes.nodes), seeded: on(&indexes.seeded) }];
            let txs: Vec<eravon_wallet::tx::Tx> = bo.owners.iter().filter_map(|o| eravon_wallet::tx::list_on(data, o, chain).ok()).flatten().collect();
            h.sent = sent_of(&txs, v);
        }
        h.notify_all = eravon_vault::store::read_global(data).is_ok_and(|g| g.notify_all);
        let mut local_err: Option<Said> = None;
        let marks = notes::marks(data, &anchor).map_err(|e| local_err = Some(said(e))).ok();
        let (badge, system) = match (&ns, &marks) {
            (Ok(v), Some(m)) => (notes::badge(v, m), notes::due(v, h.now, m).into_iter().cloned().collect::<Vec<Note>>()),
            (Ok(v), None) => (v.len() as u64, Vec::new()),
            (Err(_), _) => (0, Vec::new()),
        };
        h.marks = match notes::marks(data, &anchor) {
            Ok(m) => m,
            Err(e) => {
                local_err = Some(said(e));
                marks.unwrap_or_default()
            }
        };
        h.badge = badge;
        h.system = system;
        if h.toast.is_none() {
            h.toast = unread.or(local_err);
        }
        h.notes = Some(ns);
        h
    }

    pub fn fresh_for(&self, addr: &str) -> bool {
        self.me.eq_ignore_ascii_case(addr)
    }

    pub fn handle(&mut self, data: &str, now: u64, key: &str) -> Result<(), Said> {
        notes::handle(data, seam::WRITER, now, &self.anchor, key).map_err(said)?;
        self.marks = notes::marks(data, &self.anchor).map_err(said)?;
        if let Some(Ok(v)) = &self.notes {
            self.badge = notes::badge(v, &self.marks);
        }
        Ok(())
    }

    pub fn item(&self, key: &str, item: &str) -> Option<String> {
        let v = self.notes.as_ref()?.as_ref().ok()?;
        let n = v.iter().find(|n| n.key == key)?;
        match item {
            "instance" => Some(n.instance.clone()).filter(|x| !x.is_empty()),
            _ => n.items.iter().find(|(k, _)| k == item).map(|(_, x)| x.clone()),
        }
    }

    pub fn sums(&self) -> crate::house::wallet::Sums {
        let parts: Vec<(u64, Option<&eravon_wallet::balance::Balances>)> = if self.balances.is_empty() { vec![(self.chain, self.balance.as_ref().and_then(|b| b.as_ref().ok()))] } else { self.balances.iter().map(|(c, b)| (*c, b.as_ref().and_then(|b| b.as_ref().ok()))).collect() };
        crate::house::wallet::sums(parts)
    }

    pub fn rows(&self) -> Out {
        let s = |x: &str| Out::S(x.to_string());
        let mut m: Vec<(&'static str, Out)> = vec![("me", s(&self.me)), ("now", Out::N(self.now)), ("short", Out::A(self.short.iter().map(|c| Out::N(*c)).collect())), ("stopped", Out::B(self.stopped))];
        for (k, v) in [("active", &self.active), ("done", &self.done)] {
            match v {
                Some(Ok(n)) => m.push((k, Out::N(*n))),
                Some(Err(e)) => m.push((k, e.out())),
                None => {}
            }
        }
        match &self.balance {
            Some(Ok(b)) => {
                let one = |r: &Result<String, eravon_wallet::fault::Fault>| match r {
                    Ok(v) => Out::S(v.clone()),
                    Err(f) => Said::bad(&f.token, f.detail.clone()).out(),
                };
                let held: Vec<Out> = b
                    .coins
                    .iter()
                    .filter(|c| c.have.as_ref().is_ok_and(|x| x != "0"))
                    .map(|c| Out::O([vec![("have", one(&c.have)), ("token", s(&c.token)), ("word", s(&crate::house::coin::shown_word(self.chain, c.have.as_deref().unwrap_or("0"), c.decimals, &c.token)))], crate::house::wallet::worth_rows(c)].concat()))
                    .collect();
                let unread: Vec<Out> = b.coins.iter().filter(|c| c.have.is_err()).map(|c| s(&c.token)).collect();
                m.push(("balance", Out::O(vec![("coins", Out::A(held)), ("native", one(&b.native)), ("unread", Out::A(unread)), ("worth", self.sums().out())])));
            }
            Some(Err(e)) => m.push(("balance", e.out())),
            None => {}
        }
        if self.balances.len() > 1 {
            m.push(("chains", Out::A(self.balances.iter().map(|(c, b)| Out::O(vec![("balance", balance_out(*c, b)), ("chainId", Out::N(*c))])).collect())));
        }
        m.push(("orders", Out::A(self.orders.iter().map(|r| Out::O(vec![("instance", s(&r.row.instance)), ("name", s(&name_of(r)))])).collect())));
        match &self.activity {
            Some(Ok(v)) => m.push((
                "activity",
                Out::A(crate::house::home::top(v).iter().map(crate::house::home::act_out).collect()),
            )),
            Some(Err(e)) => m.push(("activity", e.out())),
            None => {}
        }
        match &self.notes {
            Some(Ok(v)) => m.push((
                "notes",
                Out::A(
                    v.iter()
                        .map(|n| {
                            let handled = self.marks.iter().any(|(k, h, _)| *k == n.key && *h);
                            Out::O(vec![
                                ("deadline", Out::N(n.deadline)),
                                ("flow", s(&n.flow)),
                                ("handled", Out::B(handled)),
                                ("instance", s(&n.instance)),
                                ("keeps", Out::B(n.kind.keeps())),
                                ("key", s(&n.key)),
                                ("kind", s(n.kind.word())),
                                ("say", s(&n.say)),
                                ("subject", s(&n.subject)),
                            ])
                        })
                        .collect(),
                ),
            )),
            Some(Err(e)) => m.push(("notes", e.out())),
            None => {}
        }
        m.push(("badge", Out::N(self.badge)));
        m.push(("others", Out::A(self.others.iter().map(|(id, name, n)| Out::O(vec![("count", Out::N(*n)), ("id", s(id)), ("name", s(name))])).collect())));
        m.push(("watch", Out::A(self.watched.iter().map(|w| Out::O(vec![("chainId", Out::N(w.entry.chain)), ("instance", s(&w.entry.instance)), ("name", s(&w.entry.name))])).collect())));
        m.push(("system", Out::A(self.system.iter().map(|n| Out::O(vec![("key", s(&n.key)), ("say", s(&n.say))])).collect())));
        if let Some(t) = &self.toast {
            m.push(("toast", t.out()));
        }
        if let Some(c) = &self.copied {
            m.push(("copied", s(c)));
        }
        m.sort_by(|a, b| a.0.cmp(b.0));
        Out::O(m)
    }
}

fn balance_out(chain: u64, b: &Option<Result<eravon_wallet::balance::Balances, Said>>) -> Out {
    let s = |x: &str| Out::S(x.to_string());
    match b {
        Some(Ok(b)) => {
            let one = |r: &Result<String, eravon_wallet::fault::Fault>| match r {
                Ok(v) => Out::S(v.clone()),
                Err(f) => Said::bad(&f.token, f.detail.clone()).out(),
            };
            let held: Vec<Out> = b
                .coins
                .iter()
                .filter(|c| c.have.as_ref().is_ok_and(|x| x != "0"))
                .map(|c| Out::O(vec![("have", one(&c.have)), ("token", s(&c.token)), ("word", s(&crate::house::coin::shown_word(chain, c.have.as_deref().unwrap_or("0"), c.decimals, &c.token)))]))
                .collect();
            let unread: Vec<Out> = b.coins.iter().filter(|c| c.have.is_err()).map(|c| s(&c.token)).collect();
            Out::O(vec![("coins", Out::A(held)), ("native", one(&b.native)), ("unread", Out::A(unread))])
        }
        Some(Err(e)) => e.out(),
        None => Out::Null,
    }
}

fn activity(w: &eravon_watch::Wire<'_>, data: &str, owners: &[String], rows: &Result<Vec<BRow>, Said>) -> Result<Vec<eravon_home::activity::Act>, Said> {
    let rows = rows.as_ref().map_err(Clone::clone)?;
    let t = table::Table { rows: rows.iter().map(with_product).collect(), foreign: 0, agreement: "agreed".into(), unscanned: None };
    let mut all = eravon_home::activity::recent(w, data, owners.first().map(String::as_str).unwrap_or_default(), &Ok(t), usize::MAX).map_err(said)?;
    for o in owners {
        for tx in eravon_wallet::tx::list_on(data, o, w.chain_id).map_err(|f| Said::bad(&f.token, f.detail))? {
            if tx.hash.is_empty() || all.iter().any(|a| a.tx.eq_ignore_ascii_case(&tx.hash)) {
                continue;
            }
            let row = rows.iter().find(|r| r.row.instance.eq_ignore_ascii_case(&tx.order));
            let order = row.map(name_of).unwrap_or_else(|| tx.order.clone());
            let product = row.map(|r| product_of(r).to_string()).unwrap_or_default();
            let say = crate::house::wallet::kind_words(crate::lang::lang(), &tx.kind);
            all.push(eravon_home::activity::Act { at: tx.at, block: tx.block.parse().unwrap_or(0), tx_index: tx.tx_index, pos: 0, order, product, say, tx: tx.hash.clone(), unread: None });
        }
    }
    crate::house::home::ranked(&mut all);
    Ok(all)
}

fn sent_of(txs: &[eravon_wallet::tx::Tx], rows: &[BRow]) -> Vec<(String, String)> {
    txs.iter().filter_map(|t| rows.iter().find(|r| r.row.instance.eq_ignore_ascii_case(&t.order)).map(|r| (r.row.instance.to_ascii_lowercase(), t.hash.clone()))).collect()
}

fn posted(w: &eravon_cli::shared::Wire, r: &BRow) -> Result<Vec<(String, u64)>, Said> {
    let posted = eravon_after::act::offers(w, &r.case()).map_err(|f| Said::bad(&f.token, f.detail))?;
    Ok(posted.into_iter().map(|(tx, st, _)| (tx, st.expiry)).collect())
}

fn watched_of(r: &BRow, offers: Option<&Vec<(String, u64)>>, live: bool) -> crate::house::lookout::Seen {
    use crate::house::lookout::{tail_cut, Entry, Now, Seen};
    let v = r.row.chain.as_ref();
    let name = if product_of(r).is_empty() { crate::house::i18n::t(crate::house::i18n::Key::PlGoodsPrivate) } else { product_of(r).to_string() };
    let entry = Entry {
        chain: r.row.chain_id,
        instance: r.row.instance.to_ascii_lowercase(),
        case_id: r.row.case_id.clone(),
        seller: r.case().seller,
        phase: v.map_or(0, |v| v.phase),
        guild: v.is_some_and(|v| v.events.iter().any(|e| e.name == "PanelFrozen")),
        name: tail_cut(&name),
        acts: acts_on(),
        ..Entry::default()
    };
    let now = Now { logs: v.map(|v| v.events.clone()).unwrap_or_default(), phase: v.map(|v| v.phase), seat: v.filter(|v| v.seats > 0).map(|v| (v.seats, v.accepted)), offers: offers.cloned().unwrap_or_default() };
    Seen { entry, now, live }
}

pub(crate) fn acts_on() -> Vec<crate::house::lookout::Ev> {
    use crate::house::lookout::Ev;
    let act = |k: Kind| notes::note(k, "", "", String::new(), 0).act;
    [(Ev::Delivered, Kind::Confirm), (Ev::Offer, Kind::Offer)].into_iter().filter(|(_, k)| act(*k)).map(|(e, _)| e).collect()
}

#[derive(Default)]
struct Others {
    pending: Vec<(String, String, u64)>,
    watched: Vec<crate::house::lookout::Seen>,
    me_name: Option<String>,
}

fn identity_name(i: &eravon_vault::vault::Identity) -> String {
    if i.label.is_empty() { eravon_orders::table::short(&i.address) } else { i.label.clone() }
}

fn named_watch(mut x: crate::house::lookout::Seen, who: &str) -> crate::house::lookout::Seen {
    x.entry.name = format!("{who} \u{b7} {}", x.entry.name);
    x
}

fn others_pending(s: &eravon_vault::session::Session, data: &str, me: &str, chain: u64, w: &eravon_cli::shared::Wire, now: Option<u64>) -> Others {
    let Ok(v) = s.vault() else { return Others::default() };
    let buyers: Vec<&eravon_vault::vault::Identity> = v.identities.iter().filter(|i| i.seat == eravon_store::vault::Seat::Buyer).collect();
    let mut out = Others { me_name: buyers.iter().find(|i| i.address.eq_ignore_ascii_case(me)).filter(|_| buyers.len() > 1).map(|i| identity_name(i)), ..Others::default() };
    for i in buyers.iter().filter(|i| !i.address.eq_ignore_ascii_case(me)) {
        let bo = crate::house::buyer_orders::BOrders::load_on(s, data, &i.address, chain);
        let Some(Ok(rows)) = bo.rows else { continue };
        let rows: Vec<BRow> = rows.into_iter().filter(|r| r.row.chain_id == chain).collect();
        let name = identity_name(i);
        let all: Vec<table::Row> = rows.iter().map(|r| r.row.clone()).collect();
        out.watched.extend(rows.iter().map(|r| named_watch(watched_of(r, None, !table::done_in(&all, &r.row)), &name)));
        let Some(Ok(ns)) = now.map(|t| gather(w, &rows, t, &[])) else { continue };
        let marks = notes::marks(data, &eravon_vault::keyset::root_of(s, &i.address)).unwrap_or_default();
        let n = notes::badge(&ns, &marks);
        if n > 0 {
            out.pending.push((i.id.clone(), name, n));
        }
    }
    out
}

pub const OTHER_KEY: &str = "identity:";

pub(crate) fn other_note(id: &str, name: &str, n: u64) -> Note {
    Note { key: format!("{OTHER_KEY}{id}"), ..notes::note(Kind::Identity, name, "", crate::fill!(crate::house::i18n::Key::BhNoteOtherIdentity; name.to_string(), n.to_string()), 0) }
}

fn lapsed(w: Word) -> bool {
    matches!(w, Word::DeliveryOverdue | Word::AcceptOverdue | Word::ConfirmPassed | Word::JudgeOverdue)
}

fn overdue_note(w: Word, name: &str, r: &BRow) -> Note {
    use crate::house::i18n::Key as K;
    let guild = r.row.chain.as_ref().is_some_and(eravon_orders::status::guild);
    let key = match w {
        Word::DeliveryOverdue => K::BhNoteDeliveryOverdue,
        Word::AcceptOverdue if guild => K::BhNoteAcceptOverdueGuild,
        Word::AcceptOverdue => K::BhNoteAcceptOverdue,
        Word::ConfirmPassed => K::BhNoteConfirmPassed,
        _ => K::NoteJudgeOverdue,
    };
    Note { ring_at: None, ..notes::note_on(r.row.chain_id, Kind::Overdue, name, &r.row.instance, crate::fill!(key; name.to_string()), r.row.deadline) }
}

fn gather(w: &eravon_cli::shared::Wire, rows: &[BRow], now: u64, offered: &[(String, Result<Vec<(String, u64)>, Said>)]) -> Result<Vec<Note>, Said> {
    let mut out = Vec::new();
    let a1s = |e: eravon_standard::fault::Fault| Said::bad(&e.name(), e.detail());
    for r in rows {
        let name = name_of(r);
        let day = eravon_orders::when::day;
        match r.row.status.as_ref().ok().map(|s| s.word) {
            Some(Word::AwaitConfirm) => confirm(&mut out, &name, r),
            Some(Word::Disputed) => {
                out.push(notes::note(Kind::Disputed, &name, &r.row.instance, crate::fill!(crate::house::i18n::Key::BhNoteDisputed; name, day(r.row.deadline).to_string()), r.row.deadline).waiting());
                out.extend(row_notes(&name, &r.row.instance, offer_until(offered, r, now).map(|o| o.map(|o| notes::note(Kind::Offer, &name, &r.row.instance, crate::fill!(crate::house::i18n::Key::BhNoteOffer; name, day(o).to_string()), o)).into_iter().collect())));
            }
            Some(Word::AwaitRedraw) => out.push(notes::note(Kind::Redraw, &name, &r.row.instance, crate::fill!(crate::house::i18n::Key::BhNoteRedraw; name, day(r.row.deadline).to_string()), r.row.deadline).waiting()),
            Some(w) if lapsed(w) => out.push(overdue_note(w, &name, r)),
            Some(Word::AwaitDeploy | Word::AwaitPay) => out.extend(row_notes(&name, &r.row.instance, (|| {
                let mut v = Vec::new();
                let at = eravon_standard::chain::erc20_balance(&w.t, &w.table, &r.row.token, &r.row.instance).map_err(a1s)?;
                let have = eravon_terms::u256::U256::from_be(&at.value);
                let want = eravon_terms::u256::U256::from_dec(&r.row.amount).ok_or_else(|| Said::bad("E_APP_AMOUNT", crate::fill!(crate::house::i18n::Key::BhAmountBad; name, format!("{:?}", r.row.amount))))?;
                let closed = eravon_after::act::closed(w, &r.case(), now).map_err(|f| Said::bad(&f.token, f.detail))?;
                if closed.is_none() {
                    if have.cmp_u(&want) != std::cmp::Ordering::Less {
                        v.push(paid_note(&name, &r.row.instance, crate::house::shown::bo::row_buyer_opens(r)));
                    } else if eravon_chain::recall::outside(|| crate::house::buyer_orders::deposit_short(w, r)) {
                        v.push(notes::note(Kind::Pay, &name, &r.row.instance, crate::fill!(crate::house::i18n::Key::BhNoteDepositShort; name), 0).waiting());
                    } else {
                        let gap = want.overflowing_sub(&have).0.to_dec();
                        v.push(notes::note(Kind::Pay, &name, &r.row.instance, crate::fill!(crate::house::i18n::Key::BhNotePay; name, crate::house::coin::shown_word(r.row.chain_id, &gap, r.row.decimals, &r.row.token)), 0));
                    }
                }
                if r.access == eravon_after::act::Access::Key && eravon_after::act::take_from(closed, !have.is_zero()) != eravon_after::act::Take::No {
                    v.push(notes::note(Kind::Expire, &name, &r.row.instance, crate::fill!(crate::house::i18n::Key::BhNoteExpired; name), 0));
                }
                Ok(v)
            })())),
            Some(x) if x.done() => {
                let held: Vec<String> = crate::house::buyer_orders::sweepable(w, r).iter().filter_map(|x| x.got.as_ref().ok()).map(|o| crate::house::coin::shown_word(r.row.chain_id, &o.amount, r.row.token.eq_ignore_ascii_case(&o.token).then_some(r.row.decimals).flatten(), &o.token)).collect();
                if !held.is_empty() {
                    out.push(notes::note(Kind::Owed, &name, &r.row.instance, crate::fill!(crate::house::i18n::Key::BhNoteOwed; name, held.join(" \u{b7} ")), 0));
                }
            }
            _ => {}
        }
    }
    Ok(crate::house::home::listed(notes::dedupe(out)))
}

fn paid_note(name: &str, instance: &str, buyer_opens: bool) -> Note {
    let n = notes::note(Kind::Deploy, name, instance, crate::fill!(crate::house::i18n::Key::BhNotePaid; name.to_string()), 0);
    if buyer_opens { n } else { n.waiting() }
}

fn row_notes(name: &str, instance: &str, r: Result<Vec<Note>, Said>) -> Vec<Note> {
    match r {
        Ok(v) => v,
        Err(e) => vec![notes::unread(0, name, instance, &e.name, &e.detail, crate::house::i18n::filln)],
    }
}

fn offer_until(offered: &[(String, Result<Vec<(String, u64)>, Said>)], r: &BRow, now: u64) -> Result<Option<u64>, Said> {
    let posted = offered.iter().find(|(i, _)| i.eq_ignore_ascii_case(&r.row.instance)).map(|(_, p)| p.clone()).unwrap_or_else(|| Ok(Vec::new()))?;
    Ok(open_offer(posted.iter().map(|(_, e)| *e), now))
}

fn open_offer(expiries: impl Iterator<Item = u64>, now: u64) -> Option<u64> {
    expiries.filter(|x| *x > now).max()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_keeps_the_trade_chains_marks_anchor_and_notify_switch_whatever_the_chain_order() {
        let wallet = || BHome { me: "0xme".into(), chain: 8453, ..BHome::default() };
        let trade = || BHome { me: "0xme".into(), chain: 1, anchor: "0xroot".into(), marks: vec![("k".into(), true, false)], notify_all: true, ..BHome::default() };
        let wallet_first = BHome::merge(vec![wallet(), trade()], &[1]);
        let trade_first = BHome::merge(vec![trade(), wallet()], &[1]);
        for h in [&wallet_first, &trade_first] {
            assert_eq!((h.anchor.as_str(), h.marks.clone(), h.notify_all, h.chain), ("0xroot", vec![("k".to_string(), true, false)], true, 1), "victim: a buyer who removed and re-added mainnet sees handled notes come back and marks written under an empty anchor");
        }
        assert_eq!(wallet_first.balances.iter().map(|(c, _)| *c).collect::<Vec<_>>(), vec![8453, 1]);
        assert_eq!(trade_first.balances.iter().map(|(c, _)| *c).collect::<Vec<_>>(), vec![1, 8453]);
    }

    #[test]
    fn each_overdue_word_is_its_own_note_and_never_the_confirm_note() {
        crate::house::i18n::set(crate::house::i18n::Lang::Zh);
        let words = [Word::DeliveryOverdue, Word::AcceptOverdue, Word::ConfirmPassed, Word::JudgeOverdue];
        let said: Vec<String> = words
            .iter()
            .map(|w| {
                assert!(lapsed(*w), "{w:?} is routed to its overdue note, not the confirm note");
                let n = overdue_note(*w, "钢笔", &crate::house::shown::bo::tests::row(*w, 1));
                assert!(n.kind == Kind::Overdue && n.ring_at.is_none(), "victim: a buyer rung for a deadline already past");
                n.say
            })
            .collect();
        let mut distinct = said.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), 4, "victim: a buyer told the same thing for four different deadlines: {said:?}");
        let mut out = Vec::new();
        confirm(&mut out, "钢笔", &crate::house::shown::bo::tests::row(Word::AwaitConfirm, 1));
        assert!(out.iter().all(|c| !said.contains(&c.say)), "the confirm note is not one of them");
        assert!(!lapsed(Word::AwaitConfirm) && !lapsed(Word::AwaitDelivery));
    }

    #[test]
    fn an_offer_on_the_board_still_open_is_a_note_and_a_lapsed_one_is_not() {
        assert_eq!(open_offer([5, 30, 20].into_iter(), 10), Some(30), "victim: a buyer in a dispute who never saw the seller's offer and lets it lapse");
        assert_eq!(open_offer([5, 10].into_iter(), 10), None, "an offer past its expiry asks nothing");
        assert_eq!(open_offer(std::iter::empty(), 10), None);
    }

    #[test]
    fn one_unreadable_row_is_one_note_and_the_rest_stay() {
        let ok = row_notes("甲", "0xaa", Ok(vec![notes::note(Kind::Owed, "甲", "0xaa", "甲 待取回 1".into(), 0)]));
        let bad = row_notes("乙", "0xbb", Err(Said::bad("E_CHAIN_ENDPOINT", "端点读不成")));
        assert_eq!(ok.len(), 1);
        assert_eq!(ok[0].kind, Kind::Owed);
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].kind, Kind::Unread);
        assert!(bad[0].say.contains("E_CHAIN_ENDPOINT") && bad[0].say.contains("乙"));
        assert_ne!(ok[0].key, bad[0].key);
    }
}

crate::house::merge::lands!(BHome {
    whole: [me, chain],
    data: [anchor, others, stopped, now, active, done, balance, balances, orders, activity, notes, marks, badge, system, toast, copied, notify_failed, short, watched, reach, sent, notify_all, flows_watch],
    page: [],
    keyed(|_: &BHome| ()): [],
    nested: [],
    said: [],
});

#[cfg(test)]
mod paid_note_tests {
    use eravon_after::act::Access;

    #[test]
    fn a_paid_order_the_buyer_may_open_stays_in_the_notices_and_one_only_the_seller_opens_does_not() {
        let i = "0x00000000000000000000000000000000000000a7";
        assert!(crate::house::shown::bo::buyer_opens(true, Access::Key) && crate::house::shown::bo::buyer_opens(true, Access::Company));
        assert!(!crate::house::shown::bo::buyer_opens(false, Access::Key), "terms that leave opening to the seller");
        let kept = crate::house::home::listed(vec![super::paid_note("钢笔", i, crate::house::shown::bo::buyer_opens(true, Access::Key))]);
        assert_eq!(kept.len(), 1, "victim: a buyer whose paid order waits on an open only they can send, and is not told");
        let gone = crate::house::home::listed(vec![super::paid_note("钢笔", i, crate::house::shown::bo::buyer_opens(false, Access::Key))]);
        assert!(gone.is_empty(), "an order only the seller opens has nothing for the buyer to do");
    }
}

#[cfg(test)]
mod own_tx_tests {
    #[test]
    fn the_buyers_own_settlement_that_ended_the_order_is_not_told_on_the_next_read() {
        use crate::house::lookout::{advance, Entry, Now, Seen};
        let mut ended = crate::house::shown::bo::tests::row(eravon_orders::status::Word::Settled, 1);
        ended.row.instance = "0x00000000000000000000000000000000000000a7".into();
        let tx = |order: &str, hash: &str| eravon_wallet::tx::Tx { id: hash.into(), hash: hash.into(), from: String::new(), to: String::new(), kind: "settle".into(), order: order.into(), token: String::new(), amount: String::new(), block: "12".into(), status: "1".into(), gas_used: String::new(), gas_price: String::new(), fee: String::new(), at: 0, chain: 1, tx_index: None, l1_fee: String::new(), fee_whole: None, service_fee: String::new(), bought: String::new() };
        let sent = super::sent_of(&[tx(&ended.row.instance, "0xmine"), tx("0x00000000000000000000000000000000000000ff", "0xelse")], std::slice::from_ref(&ended));
        assert_eq!(sent, [(ended.row.instance.clone(), "0xmine".to_string())], "an order that ended still gives its transactions");
        let hashes: Vec<String> = sent.into_iter().map(|(_, h)| h).collect();
        let base = vec![Entry { chain: 1, instance: ended.row.instance.clone(), phase: 3, from: 10, name: "钢笔".into(), ..Entry::default() }];
        let log = |name: &str| eravon_dispute::view::Ev { name: name.into(), block: 12, log_index: 0, tx: "0xmine".into(), args: Vec::new() };
        let seen = Seen { entry: Entry { chain: 1, instance: ended.row.instance.clone(), name: "钢笔".into(), ..Entry::default() }, now: Now { logs: vec![log("Settled"), log("Closed")], ..Now::default() }, live: false };
        let (_, told) = advance(Some(&base), &[seen], &hashes, 100, crate::house::i18n::Lang::Zh, true);
        assert!(told.is_empty(), "victim: a buyer on all activity notified of the settlement they accepted themselves");
    }
}
