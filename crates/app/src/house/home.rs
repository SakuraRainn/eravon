use eravon_home::notes::{self, Goods, Note};
use eravon_literals::json::Out;
use eravon_orders::table::{self, Row};

use crate::house::seam;
use crate::house::seller::Said;

fn said((n, d): eravon_home::Why) -> Said {
    Said::bad(&n, d)
}

#[derive(Clone, Debug)]
pub struct Home {
    pub me: String,
    pub chain: u64,
    pub now: u64,
    pub cards: eravon_home::cards::Cards,
    pub goods: Result<u64, Said>,
    pub cands: Result<u64, Said>,
    pub orders: Vec<Row>,
    pub cand_rows: Vec<(String, String, String)>,
    pub activity: Result<Vec<eravon_home::activity::Act>, Said>,
    pub notes: Result<Vec<Note>, Said>,
    pub marks: Vec<(String, bool, bool)>,
    pub badge: u64,
    pub system: Vec<Note>,
    pub toast: Option<eravon_home::toast::Said>,
    pub copied: Option<String>,
    pub notify_failed: Vec<String>,
    pub short: Vec<u64>,
    pub others: Vec<(String, String, u64)>,
}

pub const ORDER_ROWS: usize = 6;
pub const ACTIVITY_ROWS: usize = 10;

pub fn listed(v: Vec<Note>) -> Vec<Note> {
    notes::listed(v)
}

pub fn ranked(a: &mut [eravon_home::activity::Act]) {
    a.sort_by(eravon_home::activity::Act::order_of);
}

pub fn top(a: &[eravon_home::activity::Act]) -> &[eravon_home::activity::Act] {
    let unread = a.iter().filter(|x| x.unread.is_some()).count();
    &a[..a.len().min(ACTIVITY_ROWS + unread)]
}

pub fn more(a: &[eravon_home::activity::Act]) -> bool {
    a.len() > top(a).len()
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Find {
    pub q: String,
    pub from: String,
    pub to: String,
}

impl Find {
    pub fn week(now: u64) -> Find {
        const DAY: u64 = 86_400;
        Find { q: String::new(), from: eravon_orders::when::day(now.saturating_sub(6 * DAY)), to: eravon_orders::when::day(now) }
    }
}

pub fn bounds(f: &Find) -> Result<(Option<String>, Option<String>), Said> {
    Ok((eravon_orders::day::bound(&f.from).map_err(said)?, eravon_orders::day::bound(&f.to).map_err(said)?))
}

pub fn found<'a>(lang: crate::house::i18n::Lang, a: &'a [eravon_home::activity::Act], f: &Find) -> Result<Vec<&'a eravon_home::activity::Act>, Said> {
    let (from, to) = bounds(f)?;
    let q = f.q.trim().to_lowercase();
    let hit = |x: &eravon_home::activity::Act| {
        q.is_empty() || [x.order.clone(), x.product.clone(), x.say.clone(), crate::house::i18n::library(lang, &x.say)].iter().any(|w| w.to_lowercase().contains(&q))
    };
    Ok(a.iter().filter(|x| x.unread.is_none() && hit(x) && eravon_orders::when::within(x.at, from.as_deref(), to.as_deref())).collect())
}

pub fn short_of(parts: &[(u64, bool)], trade: &[u64]) -> Vec<u64> {
    let parts: Vec<(u64, bool)> = parts.iter().copied().filter(|(c, _)| trade.contains(c)).collect();
    if parts.iter().all(|(_, read)| !read) {
        return Vec::new();
    }
    parts.iter().filter(|(_, read)| !read).map(|(c, _)| *c).collect()
}

impl Home {
    pub fn open(data: &str, addr: &str) -> Home {
        Home::open_on(data, addr, eravon_vault::store::network(data, addr).unwrap_or(eravon_literals::constants::default_network().chain_id))
    }

    pub fn merge(mut parts: Vec<Home>, trade: &[u64]) -> Home {
        let short = short_of(&parts.iter().map(|h| (h.chain, h.cards.active.is_ok() && h.cards.income.is_ok())).collect::<Vec<_>>(), trade);
        if parts.len() > 1 {
            for h in &mut parts {
                if let Err(e) = &h.notes {
                    h.notes = Ok(vec![notes::chain_unread(h.chain, &e.name, &e.detail, crate::house::i18n::filln)]);
                }
            }
        }
        let mut base = if parts.is_empty() { return Home::open("", "") } else { parts.remove(0) };
        base.short = short;
        for h in parts {
            base.cards.active = match (base.cards.active, h.cards.active) {
                (Ok(a), Ok(b)) => Ok(a + b),
                (Ok(a), Err(_)) | (Err(_), Ok(a)) => Ok(a),
                (Err(e), Err(_)) => Err(e),
            };
            base.cards.income = match (base.cards.income, h.cards.income) {
                (Ok(mut a), Ok(b)) => {
                    a.extend(b);
                    Ok(a)
                }
                (Ok(a), Err(_)) | (Err(_), Ok(a)) => Ok(a),
                (Err(e), Err(_)) => Err(e),
            };
            base.orders.extend(h.orders);
            base.activity = match (base.activity, h.activity) {
                (Ok(mut a), Ok(b)) => {
                    a.extend(b);
                    Ok(a)
                }
                (Err(e), _) | (_, Err(e)) => Err(e),
            };
            base.notes = match (base.notes, h.notes) {
                (Ok(mut a), Ok(b)) => {
                    a.extend(b);
                    Ok(a)
                }
                (Err(e), _) | (_, Err(e)) => Err(e),
            };
            base.system.extend(h.system);
            base.toast = base.toast.or(h.toast);
        }
        base.notes = base.notes.map(notes::dedupe);
        base.system = notes::dedupe(std::mem::take(&mut base.system));
        if let Ok(v) = &base.notes {
            base.badge = notes::badge(v, &base.marks);
        }
        base.orders.sort_by(|a, b| b.placed.cmp(&a.placed));
        base.orders.truncate(ORDER_ROWS);
        if let Ok(a) = base.activity.as_mut() {
            ranked(a);
        }
        base
    }

    pub fn pending_on(data: &str, addr: &str, chain_id: u64) -> u64 {
        let Ok((t, table)) = eravon_watch::wire_parts(data, addr, chain_id) else { return 0 };
        let regs = crate::house::orders::injected();
        let w = eravon_watch::Wire { t: &t, table: &table, chain_id, logic: eravon_literals::constants::STANDARD_TABLE.logic, registries: &regs };
        let now = eravon_home::chain_now(&w);
        let tbl = match &now {
            Ok((at, _)) => eravon_orders::table::table_at(data, addr, eravon_scan::scan::Side::Seller, &w, *at).and_then(eravon_orders::table::Table::complete),
            Err(e) => Err(e.clone()),
        };
        let goods = goods_of(data, addr).1(now.as_ref().map(|x| x.0).unwrap_or(0));
        let (Ok(v), Ok(m)) = (notes::notes(&w, data, addr, &tbl, &goods).map(listed), notes::marks(data, addr)) else { return 0 };
        notes::badge(&v, &m)
    }

    pub fn open_on(data: &str, addr: &str, chain_id: u64) -> Home {
        let parts = eravon_watch::wire_parts(data, addr, chain_id);
        let logic = eravon_literals::constants::STANDARD_TABLE.logic;
        let (goods, goods_notes) = goods_of(data, addr);
        let (cands, cand_rows) = cands_of(data, addr);
        let (t, table) = match parts {
            Ok(x) => x,
            Err(e) => {
                let err = e.clone();
                let mut h = Home::empty(addr, chain_id, goods, cands, cand_rows, &err);
                h.toast = (err.0 != eravon_watch::E_NO_ENDPOINT).then(|| eravon_home::toast::of(&err, &[]));
                return h;
            }
        };
        let regs = crate::house::orders::injected();
        let w = eravon_watch::Wire { t: &t, table: &table, chain_id, logic, registries: &regs };
        let now = eravon_home::chain_now(&w);
        let tbl = match &now {
            Ok((at, _)) => eravon_orders::table::table_at(data, addr, eravon_scan::scan::Side::Seller, &w, *at).and_then(eravon_orders::table::Table::complete),
            Err(e) => Err(e.clone()),
        };
        let chain_t = now.as_ref().map(|x| x.0).unwrap_or(0);
        let goods_notes = goods_notes(chain_t);
        let cards = eravon_home::cards::cards(&w, data, addr, &tbl, chain_t);
        let activity = eravon_home::activity::recent(&w, data, addr, &tbl, usize::MAX).map_err(said);
        if let Ok(t) = &tbl {
            let _ = notes::todos(data, seam::WRITER, crate::house::desk::wall_now(), addr, t);
        }
        let ns = notes::notes(&w, data, addr, &tbl, &goods_notes).map(listed).map_err(said).map(|v| crate::house::refresh::with_unread(v, chain_id));
        let mut local_err = None;
        let marks = notes::marks(data, addr).map_err(|e| local_err = Some(e)).ok();
        let (badge, system) = match (&ns, &marks) {
            (Ok(v), Some(m)) => (notes::badge(v, m), notes::due(v, chain_t, m).into_iter().cloned().collect::<Vec<Note>>()),
            (Ok(v), None) => (v.len() as u64, Vec::new()),
            (Err(_), _) => (0, Vec::new()),
        };
        let marks = match notes::marks(data, addr) {
            Ok(m) => m,
            Err(e) => {
                local_err = Some(e);
                marks.unwrap_or_default()
            }
        };
        let toast = match tbl.as_ref().err() {
            Some(e) => Some(read_failed(e, &table)),
            None => local_err.as_ref().map(eravon_home::toast::local),
        };
        let orders = tbl.as_ref().map(|t| t.rows.iter().filter(|r| !table::done(r)).take(ORDER_ROWS).cloned().collect()).unwrap_or_default();
        Home { me: addr.to_string(), chain: chain_id, now: chain_t, cards, goods, cands, orders, cand_rows, activity, notes: ns, marks, badge, system, toast, copied: None, notify_failed: Vec::new(), short: Vec::new(), others: Vec::new() }
    }

    fn empty(addr: &str, chain: u64, goods: Result<u64, Said>, cands: Result<u64, Said>, cand_rows: Vec<(String, String, String)>, e: &eravon_home::Why) -> Home {
        Home {
            me: addr.to_string(),
            chain,
            now: 0,
            cards: eravon_home::cards::Cards { active: Err(e.clone()), income: Err(e.clone()), month: String::new() },
            goods,
            cands,
            orders: Vec::new(),
            cand_rows,
            activity: Err(said(e.clone())),
            notes: Err(said(e.clone())),
            marks: Vec::new(),
            badge: 0,
            system: Vec::new(),
            toast: None,
            copied: None,
            notify_failed: Vec::new(),
            short: Vec::new(),
            others: Vec::new(),
        }
    }

    pub fn with_claims(mut self, s: Option<&eravon_vault::session::Session>, data: &str, lang: crate::house::i18n::Lang) -> Home {
        if self.me.is_empty() || data.is_empty() {
            return self;
        }
        let at = crate::house::desk::wall_now();
        let mine = eravon_wallet::flows::read(data, &self.me).unwrap_or_default();
        let mut add = crate::house::flows::claims_of(lang, &mine, at);
        self.others = Vec::new();
        if let Some(s) = s.filter(|_| eravon_vault::store::others_on(data)) {
            for o in crate::house::flows::others_due(s, data, &self.me, eravon_store::vault::Seat::Seller, at, lang) {
                let addr = s.vault().ok().and_then(|v| v.identities.iter().find(|i| i.id == o.id).map(|i| i.address.clone())).unwrap_or_default();
                let n = crate::house::sync::chains_of(data, &addr, crate::house::sync::TRADE).into_iter().map(|c| Home::pending_on(data, &addr, c)).sum::<u64>() + o.due;
                if n > 0 {
                    add.push(crate::house::buyer_home::other_note(&o.id, &o.name, n));
                    self.others.push((o.id, o.name, n));
                }
            }
        }
        let mut v = match std::mem::replace(&mut self.notes, Ok(Vec::new())) {
            Ok(v) => v,
            Err(e) if add.is_empty() => {
                self.notes = Err(e);
                return self;
            }
            Err(e) => vec![notes::chain_unread(self.chain, &e.name, &e.detail, crate::house::i18n::filln)],
        };
        v.extend(add);
        let v = notes::dedupe(v);
        self.badge = notes::badge(&v, &self.marks);
        self.system = notes::due(&v, self.now, &self.marks).into_iter().cloned().collect();
        self.notes = Ok(v);
        self
    }

    pub fn fresh_for(&self, addr: &str) -> bool {
        self.me.eq_ignore_ascii_case(addr)
    }

    pub fn handle(&mut self, data: &str, addr: &str, now: u64, key: &str) -> Result<(), Said> {
        notes::handle(data, seam::WRITER, now, addr, key).map_err(said)?;
        self.marks = notes::marks(data, addr).map_err(said)?;
        if let Ok(v) = &self.notes {
            self.badge = notes::badge(v, &self.marks);
        }
        Ok(())
    }

    pub fn item(&self, key: &str, item: &str) -> Option<String> {
        let v = self.notes.as_ref().ok()?;
        v.iter().find(|n| n.key == key)?.items.iter().find(|(k, _)| k == item).map(|(_, x)| x.clone())
    }

    pub fn rows(&self) -> Out {
        let s = |x: &str| Out::S(x.to_string());
        let mut m: Vec<(&'static str, Out)> = vec![("me", s(&self.me)), ("month", s(&self.cards.month)), ("now", Out::N(self.now))];
        match &self.cards.active {
            Ok(n) => m.push(("active", Out::N(*n))),
            Err(e) => m.push(("active", said(e.clone()).out())),
        }
        match &self.cards.income {
            Ok(v) => m.push((
                "income",
                Out::A(
                    v.iter()
                        .map(|x| {
                            Out::O(vec![
                                ("chainId", Out::N(x.chain)),
                                ("count", Out::N(x.count)),
                                ("token", s(&x.token)),
                                ("total", s(&x.total)),
                                ("word", s(&crate::house::coin::shown_word(x.chain, &x.total, x.decimals, &x.token))),
                            ])
                        })
                        .collect(),
                ),
            )),
            Err(e) => m.push(("income", said(e.clone()).out())),
        }
        for (k, v) in [("goods", &self.goods), ("cands", &self.cands)] {
            match v {
                Ok(n) => m.push((k, Out::N(*n))),
                Err(e) => m.push((k, e.out())),
            }
        }
        m.push(("orders", Out::A(self.orders.iter().map(|r| Out::O(vec![("chainId", Out::N(r.chain_id)), ("instance", s(&r.instance)), ("number", s(&r.number))])).collect())));
        m.push(("candRows", Out::N(self.cand_rows.len() as u64)));
        m.push(("short", Out::A(self.short.iter().map(|c| Out::N(*c)).collect())));
        match &self.activity {
            Ok(v) => m.push((
                "activity",
                Out::A(top(v).iter().map(act_out).collect()),
            )),
            Err(e) => m.push(("activity", e.out())),
        }
        match &self.notes {
            Ok(v) => m.push((
                "notes",
                Out::A(
                    v.iter()
                        .map(|n| {
                            let handled = self.marks.iter().any(|(k, h, _)| *k == n.key && *h);
                            Out::O(vec![
                                ("deadline", Out::N(n.deadline)),
                                ("flow", s(&n.flow)),
                                ("handled", Out::B(handled)),
                                ("items", Out::O(n.items.iter().map(|(k, v)| (item_key(k), s(v))).collect())),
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
            Err(e) => m.push(("notes", e.out())),
        }
        m.push(("badge", Out::N(self.badge)));
        m.push(("others", Out::A(self.others.iter().map(|(id, name, n)| Out::O(vec![("count", Out::N(*n)), ("id", s(id)), ("name", s(name))])).collect())));
        m.push(("system", Out::A(self.system.iter().map(|n| Out::O(vec![("key", s(&n.key)), ("say", s(&n.say))])).collect())));
        if let Some(t) = &self.toast {
            m.push(("toast", Out::O(vec![("detail", s(t.detail.as_deref().unwrap_or(""))), ("head", s(&t.head))])));
        }
        if let Some(c) = &self.copied {
            m.push(("copied", s(c)));
        }
        Out::O(m)
    }
}

fn item_key(k: &str) -> &'static str {
    match k {
        "grantee" => "grantee",
        "work" => "work",
        "terms" => "terms",
        _ => "other",
    }
}

#[allow(clippy::type_complexity)]
fn goods_of(data: &str, addr: &str) -> (Result<u64, Said>, Box<dyn Fn(u64) -> Vec<Goods>>) {
    match eravon_goods::goods::list(data, addr, "") {
        Ok(rows) => {
            let order = crate::house::sync::chains_of(data, addr, crate::house::sync::TRADE);
            let groups = eravon_goods::goods::groups(rows, &order);
            let n = groups.iter().filter(|g| g.pieces.iter().any(|p| !p.row.draft && p.row.listed)).count() as u64;
            let shelf = eravon_goods::goods::relist::Shelf::of(data, addr).ok();
            let items = eravon_cli::deskops::relist::items(data, addr).unwrap_or_default();
            let cands = cands_of(data, addr).1;
            let make = move |now: u64| -> Vec<Goods> {
                let lead = u64::from(eravon_literals::constants::RESIGN_LEAD_DAYS) * 86_400;
                let mut out: Vec<Goods> = Vec::new();
                let mut expiring = 0usize;
                for g in &groups {
                    let live: Vec<&eravon_goods::goods::Row> = g.pieces.iter().map(|p| &p.row).filter(|r| !r.draft && r.listed).collect();
                    if live.is_empty() {
                        continue;
                    }
                    if live.iter().any(|r| items.iter().any(|i| i.id == r.id)) {
                        continue;
                    }
                    let name = g.lead_row().name.clone();
                    let expiries: Vec<u64> = live.iter().map(|r| shelf.as_ref().map_or(0, |s| s.first_expiry(&r.id, now))).collect();
                    let owed = live.iter().zip(&expiries).filter(|(r, _)| !r.pending.is_empty()).map(|(r, e)| (r.pending.iter().all(|p| p == eravon_goods::goods::POST), *e)).collect::<Vec<(bool, u64)>>();
                    if !owed.is_empty() {
                        let at = owed.iter().map(|(_, e)| *e).filter(|e| *e != 0).min().unwrap_or(0);
                        let why = if owed.iter().all(|(post, _)| *post) { "post" } else { "resign" };
                        out.push(Goods { id: g.id.clone(), name: name.clone(), why: why.into(), expiry: at });
                    } else if expiries.iter().any(|e| now != 0 && *e != 0 && *e >= now && *e - now <= lead) {
                        expiring += 1;
                    }
                }
                out.extend(crate::house::seller::relist::note_rows(&items, expiring, &cands, crate::lang::lang()));
                out
            };
            (Ok(n), Box::new(make))
        }
        Err(e) => (Err(Said::bad(e.name(), e.detail())), Box::new(|_| Vec::new())),
    }
}

fn cands_of(data: &str, addr: &str) -> (Result<u64, Said>, Vec<(String, String, String)>) {
    match eravon_cands::table::read(data, addr) {
        Ok(rows) => {
            let ok: Vec<(String, String, String)> = rows.iter().filter(|r| r.flaw.is_none()).map(|r| (r.row.label.clone(), r.row.kind.clone(), r.row.address.clone())).collect();
            (Ok(ok.len() as u64), ok)
        }
        Err(e) => (Err(Said::bad(e.name(), e.detail())), Vec::new()),
    }
}

pub fn delivered(data: &str, owner: &str, now: u64, keys: &[String]) -> Result<(), crate::house::seller::Said> {
    eravon_home::notes::sent(data, crate::house::seam::WRITER, now, owner, keys).map_err(said)
}

pub(crate) fn act_out(a: &eravon_home::activity::Act) -> Out {
    let s = |x: &str| Out::S(x.to_string());
    match &a.unread {
        None => Out::O(vec![("at", s(&eravon_orders::day::at(a.at))), ("order", s(&a.order)), ("say", s(&a.say)), ("tx", s(&a.tx))]),
        Some((n, d)) => Out::O(vec![("order", s(&a.order)), ("unread", Out::O(vec![("detail", s(d)), ("name", s(n))]))]),
    }
}

pub fn read_failed(e: &eravon_home::Why, table: &eravon_chain::endpoints::Table) -> eravon_home::toast::Said {
    let said: Vec<String> = table.nodes().iter().map(|n| n.said()).collect();
    eravon_home::toast::of(e, &said)
}

crate::house::merge::lands!(Home {
    whole: [me, chain],
    data: [now, cards, goods, cands, orders, cand_rows, activity, notes, marks, badge, system, toast, copied, notify_failed, short, others],
    page: [],
    keyed(|_: &Home| ()): [],
    nested: [],
    said: [],
});

#[cfg(test)]
mod merge_tests {
    use eravon_home::activity::Act;

    #[test]
    fn a_chain_not_read_is_kept_as_a_note_when_the_chains_are_merged() {
        let why = ("E_CHAIN_TRANSPORT".to_string(), "down".to_string());
        let mut read = super::Home::empty("0xme", 1, Ok(0), Ok(0), Vec::new(), &why);
        read.notes = Ok(Vec::new());
        read.activity = Ok(Vec::new());
        let down = super::Home::empty("0xme", 11_155_111, Ok(0), Ok(0), Vec::new(), &why);
        let m = super::Home::merge(vec![read, down], &[1, 11_155_111]);
        let notes = m.notes.expect("the notes stand");
        assert_eq!(notes.iter().map(|n| (n.kind, n.chain)).collect::<Vec<_>>(), vec![(eravon_home::notes::Kind::Unread, 11_155_111)], "victim: a seller on three chains told there is nothing to do while one chain was not read");
        assert!(m.activity.is_err(), "the activity of a chain not read is not dropped either");
    }

    fn act(at: u64, tx: &str) -> Act {
        Act { at, block: 0, tx_index: None, pos: 0, order: String::new(), product: String::new(), say: String::new(), tx: tx.to_string(), unread: None }
    }

    fn on(at: u64, block: u64, pos: u64, say: &str, tx: &str) -> Act {
        Act { at, block, tx_index: None, pos, order: String::new(), product: String::new(), say: say.to_string(), tx: tx.to_string(), unread: None }
    }

    fn at_tx(index: u64, pos: u64, say: &str, tx: &str) -> Act {
        Act { tx_index: Some(index), ..on(96, 106, pos, say, tx) }
    }

    fn says(a: &[Act]) -> Vec<&str> {
        a.iter().map(|x| x.say.as_str()).collect()
    }

    #[test]
    fn two_events_of_one_transaction_come_newest_log_first_whatever_the_hash() {
        for (h1, h2) in [("0x00", "0xff"), ("0xff", "0x00")] {
            let mut a = vec![on(96, 106, 3, "seated", h1), on(96, 106, 4, "opened", h2)];
            super::ranked(&mut a);
            assert_eq!(says(&a), ["opened", "seated"], "victim: a buyer on a chain with many blocks a second reading one transaction's events out of order");
        }
    }

    #[test]
    fn same_second_other_blocks_come_newest_block_first_whatever_the_hash() {
        for (pay, open) in [("0xff", "0x00"), ("0x00", "0xff")] {
            let mut a = vec![on(96, 104, 0, "pay", pay), on(96, 106, 1, "open", open), on(96, 105, 0, "deploy", "0x77")];
            super::ranked(&mut a);
            assert_eq!(says(&a), ["open", "deploy", "pay"], "victim: a buyer on a chain with many blocks a second seeing an older payment above the case it opened");
        }
    }

    #[test]
    fn two_records_of_one_block_come_in_the_chains_transaction_order_whatever_the_hash() {
        for (h1, h2) in [("0x00", "0xff"), ("0xff", "0x00")] {
            let mut a = vec![at_tx(1, 0, "pay", h1), at_tx(2, 0, "open", h2)];
            super::ranked(&mut a);
            assert_eq!(says(&a), ["open", "pay"], "victim: a buyer who sent two transactions in one block and sees them upside down on the home page");
        }
    }

    #[test]
    fn a_record_and_an_event_of_one_block_meet_on_the_transaction_order_then_the_log_order() {
        let mut a = vec![at_tx(5, 0, "deploy", "0xff"), at_tx(3, 7, "seated", "0x00"), at_tx(3, 8, "opened", "0x00")];
        super::ranked(&mut a);
        assert_eq!(says(&a), ["deploy", "opened", "seated"], "victim: a buyer whose later transaction is shown under events of an earlier one in the same block");
    }

    #[test]
    fn a_later_second_comes_first() {
        let mut a = vec![on(95, 104, 9, "pay", "0xff"), on(96, 105, 0, "open", "0x00")];
        super::ranked(&mut a);
        assert_eq!(says(&a), ["open", "pay"]);
    }

    #[test]
    fn the_cut_at_the_row_limit_drops_the_oldest_in_chain_order_whatever_the_hashes() {
        let n = super::ACTIVITY_ROWS as u64;
        for flip in [false, true] {
            let mut a: Vec<Act> = (0..=n).map(|i| on(96, 100 + i, 0, &format!("row-{i}"), &format!("0x{:02x}", if flip { i } else { 255 - i }))).collect();
            super::ranked(&mut a);
            assert!(super::more(&a), "victim: a buyer with one event past the home rows and no way to it");
            let a = super::top(&a).to_vec();
            assert_eq!(a.len(), super::ACTIVITY_ROWS);
            assert!(!a.iter().any(|x| x.say == "row-0") && a[0].say == format!("row-{n}"), "victim: a buyer whose newest event was cut behind an older one of the same second: {:?}", says(&a));
        }
    }

    #[test]
    fn activity_of_many_chains_is_ranked_before_it_is_cut() {
        let mut a: Vec<Act> = (0..10).map(|i| act(100 + i, &format!("a{i}"))).chain((0..3).map(|i| act(500 + i, &format!("b{i}")))).collect();
        super::ranked(&mut a);
        let a = super::top(&a).to_vec();
        assert_eq!(a.len(), super::ACTIVITY_ROWS);
        assert!(a.iter().take(3).all(|x| x.tx.starts_with('b')), "victim: a seller whose second chain's newer activity was cut behind a full first chain: {:?}", a.iter().map(|x| &x.tx).collect::<Vec<_>>());
    }

    #[test]
    fn more_activity_finds_by_order_item_or_event_within_the_days_and_starts_at_the_last_week() {
        const DAY: u64 = 86_400;
        let now = 1_780_000_000;
        let mut a = vec![
            Act { order: "N-0007".into(), product: "Tea set".into(), say: "部署".into(), ..act(now - 3 * DAY, "0x01") },
            Act { order: "N-0008".into(), product: "Lamp".into(), say: "部署".into(), ..act(now - 9 * DAY, "0x02") },
            Act { order: "N-0009".into(), unread: Some(("E_X".into(), "d".into())), ..act(0, "") },
        ];
        let lang = crate::house::i18n::Lang::Zh;
        let week = super::Find::week(now);
        assert_eq!((week.from.as_str(), week.to.as_str()), (eravon_orders::when::day(now - 6 * DAY).as_str(), eravon_orders::when::day(now).as_str()), "the page opens on the last seven days, today included");
        let tx = |v: Vec<&Act>| v.iter().map(|x| x.tx.clone()).collect::<Vec<_>>();
        assert_eq!(tx(super::found(lang, &a, &week).unwrap()), ["0x01"], "victim: a buyer shown last month's events under a this-week range");
        let all = super::Find::default();
        assert_eq!(tx(super::found(lang, &a, &all).unwrap()), ["0x01", "0x02"], "a cleared range keeps every event; the unreadable order stays on home only");
        for q in ["n-0008", "lamp"] {
            assert_eq!(tx(super::found(lang, &a, &super::Find { q: q.into(), ..all.clone() }).unwrap()), ["0x02"], "victim: a buyer whose search by {q} misses the order");
        }
        a[1].say = "seller-redrew".into();
        let shown = crate::house::i18n::library(lang, "seller-redrew");
        assert_eq!(tx(super::found(lang, &a, &super::Find { q: shown, ..all.clone() }).unwrap()), ["0x02"], "the event is found by the words on screen");
        let bad = super::found(lang, &a, &super::Find { from: "2026-1-1".into(), ..all });
        assert_eq!(bad.map(|_| ()).unwrap_err().name, "E_ORDERS_DATE", "a malformed day is named, not read as no range");
    }

    #[test]
    fn a_chain_not_read_is_named_only_when_another_was_read() {
        assert_eq!(super::short_of(&[(1, true), (10, false)], &[1, 10]), vec![10], "victim: one whose card counts one chain as if it were all");
        assert!(super::short_of(&[(1, false), (10, false)], &[1, 10]).is_empty(), "nothing read at all says so on its own");
        assert!(super::short_of(&[(1, true), (10, true)], &[1, 10]).is_empty());
        assert!(super::short_of(&[(1, true), (8453, false)], &[1]).is_empty(), "victim: a home told a wallet chain's orders were not read, though no order lives there");
        assert_eq!(super::short_of(&[(1, true), (10, false), (8453, false)], &[1, 10]), vec![10], "a trade chain really not read is still named");
    }
}
