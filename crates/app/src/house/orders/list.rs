use super::*;

impl Orders {
    pub fn open(data: &str, addr: &str, now: u64, key: &Key) -> Orders {
        let mut o = Orders { me: addr.to_string(), ..Orders::default() };
        o.scan(data, addr, now, key);
        o.list(data, addr);
        o
    }

    pub fn table_only(data: &str, addr: &str) -> Orders {
        let mut o = Orders { me: addr.to_string(), ..Orders::default() };
        o.list(data, addr);
        o
    }

    pub fn table_only_on(data: &str, addr: &str, chain: u64) -> Orders {
        let mut o = Orders { me: addr.to_string(), ..Orders::default() };
        o.list_tables(data, addr, &[(chain, String::new(), None)]);
        o
    }

    pub fn list_tables(&mut self, data: &str, addr: &str, views: &[(u64, String, Option<std::sync::Arc<eravon_chain::recall::Recall>>)]) {
        let chains: Vec<u64> = views.iter().map(|(c, _, _)| *c).collect();
        let got = crate::house::sync::by_chain(
            &chains,
            |chain| {
                let view = views.iter().find(|(c, _, _)| *c == chain).and_then(|(_, _, v)| v.clone());
                let one = || match wire_on(data, addr, chain) {
                    Ok(w) => eravon_orders::table::table(data, addr, eravon_scan::scan::Side::Seller, &sw(&w)).inspect(|t| crate::house::post::facts::noted_table(data, addr, &w, t.rows.iter())).map_err(said),
                    Err(s) if s.name == eravon_watch::E_NO_ENDPOINT => eravon_orders::table::table_unread(data, addr, eravon_scan::scan::Side::Seller, chain, (s.name.clone(), s.detail.clone())).map_err(said),
                    Err(s) => Err(s),
                };
                match view {
                    Some(v) => crate::house::refresh::draw(std::slice::from_ref(&v), one),
                    None => one(),
                }
            },
            |t| t.unscanned.as_ref().map(|(n, d)| Said::bad(n, d.clone())),
        );
        self.foreign = got.read.iter().map(|(_, t)| t.foreign).sum();
        match (got.read.is_empty(), got.said) {
            (true, Some(s)) => {
                self.unscanned = None;
                self.table = Some(Err(s));
            }
            (_, s) => {
                self.unscanned = s;
                self.table = Some(Ok(got.read.into_iter().flat_map(|(_, t)| t.rows).collect()));
            }
        }
    }

    pub fn fresh_for(&self, addr: &str) -> bool {
        self.me.eq_ignore_ascii_case(addr)
    }


    pub fn backstop(data: &str, addr: &str, now: u64, key: &Key, shown: &[std::sync::Arc<eravon_chain::recall::Recall>]) -> Orders {
        let mut o = Orders { me: addr.to_string(), ..Orders::default() };
        o.scan(data, addr, now, key);
        crate::house::refresh::draw(shown, || o.list_table(data, addr));
        o
    }

    pub(crate) fn landed_now(&self, data: &str, addr: &str) {
        let mut now = self.clone();
        if let Some(fresh) = now.order.as_ref().and_then(|o| order::load(data, addr, &o.id).ok()) {
            now.order = Some(fresh);
        }
        now.list(data, addr);
        super::shown_now(&now);
    }

    pub fn list(&mut self, data: &str, addr: &str) {
        self.list_table(data, addr);
        if self.sel.is_some() {
            self.read_detail(data, addr);
        }
    }

    pub fn list_table(&mut self, data: &str, addr: &str) {
        let views = home_views(data, addr);
        self.list_tables(data, addr, &views);
    }

    pub(crate) fn chain(&self) -> u64 {
        self.sel_chain.or_else(|| self.row().map(|r| r.chain_id)).unwrap_or(eravon_literals::constants::default_network().chain_id)
    }

    pub(crate) fn wire_sel(&self, data: &str, addr: &str) -> Result<eravon_cli::shared::Wire, Said> {
        match self.sel_chain.or_else(|| self.row().map(|r| r.chain_id)) {
            Some(c) => super::wire_on(data, addr, c),
            None => super::wire(data, addr),
        }
    }

    pub(crate) fn row(&self) -> Option<&Row> {
        let sel = self.sel.as_ref()?;
        self.table.as_ref()?.as_ref().ok()?.iter().find(|r| r.instance.eq_ignore_ascii_case(sel))
    }

    pub(crate) fn write(&self) -> crate::house::shell::Write {
        crate::house::shell::Write::order(self.company, self.chain())
    }

    pub(crate) fn key_write(&self) -> crate::house::shell::Write {
        crate::house::shell::Write::Chain(self.chain())
    }

    pub fn open_past(&self) -> bool {
        self.row().is_some_and(|r| r.past)
    }

    pub(super) fn read_detail(&mut self, data: &str, addr: &str) {
        let Some(r) = self.row().cloned() else {
            self.open.detail = None;
            return;
        };
        let w = match self.wire_sel(data, addr) {
            Ok(w) => w,
            Err(s) => {
                self.said = Some(s);
                return;
            }
        };
        let o = eravon_orders::detail::order_of(data, addr, &r);
        let s = sw(&w);
        let (mut d, refused) = eravon_cli::deskops::orderpage::read_detail(data, addr, &s, &r);
        if let Some(e) = refused {
            self.said = Some(e);
        }
        d.chosen = chosen_of(data, addr, &r, o.as_ref());
        d.advance = advance_of(&s, &r);
        self.open.detail = Some(d);
    }

    pub(crate) fn open_row_shape(&self) -> Option<String> {
        self.sel.as_ref()?;
        self.row().map(|r| format!("{r:?}"))
    }

    pub(crate) fn open_follow(&self) -> Option<(String, Option<String>)> {
        Some((self.sel.clone()?, self.open_row_shape()))
    }

    pub(crate) fn read_whole(&self) -> bool {
        matches!(self.table, Some(Ok(_))) && self.unscanned.is_none()
    }

    pub(crate) fn readvance(&mut self, data: &str, addr: &str) {
        let (Some(r), true) = (self.row().cloned(), self.open.detail.is_some()) else { return };
        let Ok(w) = self.wire_sel(data, addr) else { return };
        let due = advance_of(&sw(&w), &r);
        if let Some(d) = self.open.detail.as_mut() {
            d.advance = due;
        }
    }

    pub(crate) fn reread_detail(&mut self, data: &str, addr: &str) {
        if let Some(fresh) = self.order.as_ref().and_then(|o| order::load(data, addr, &o.id).ok()) {
            self.order = Some(fresh);
        }
        self.read_face(data, addr);
        self.read_detail(data, addr);
    }

    pub fn advance_send(&mut self, data: &str, addr: &str, key: &Key) {
        let Some(r) = self.row().cloned() else {
            self.said = Some(Said::bad("E_ORDERS_NONE", crate::house::i18n::t(crate::house::i18n::Key::OrdersNotInTable)));
            return;
        };
        let Some(k) = key.get() else {
            self.said = Some(locked());
            return;
        };
        let w = match self.wire_sel(data, addr) {
            Ok(w) => w,
            Err(s) => {
                self.said = Some(s);
                return;
            }
        };
        let sent = (|| -> Result<String, Said> {
            let not_due = || Said::bad(eravon_watch::pool::ADVANCE_NOT_DUE, eravon_watch::pool::ADVANCE_NOT_DUE_SAYS);
            let v = r.chain.as_ref().filter(|v| v.phase != 0).ok_or_else(not_due)?;
            let case_id = eravon_standard::order::b32_of("案号", &r.case_id).map_err(|f| Said::bad(&f.name(), f.detail()))?;
            let seat = v.seats.saturating_sub(1);
            if !eravon_watch::pool::advance_due(&sw(&w), &r.instance, &case_id, seat).map_err(said)?.moves() {
                return Err(not_due());
            }
            eravon_standard::chain::code_matches(&w.t, &w.table, &r.instance, &w.logic).map_err(|f| Said::bad(&f.name(), f.detail()))?;
            let call = eravon_standard::call::Action::Advance { case_id, seat }.call(&r.instance).map_err(|f| Said::bad(&f.name(), f.detail()))?;
            let mut p = ShellPost { key: k, addr, w: &w, sent: None, opts: Default::default(), ours: crate::house::orders::ours_of(data, addr, w.chain_id), moved: None };
            p.post(&call).map_err(said)
        })();
        self.said = Some(match sent {
            Ok(tx) => Said::ok(format!("{} · {tx}", crate::house::i18n::t(crate::house::i18n::Key::BoAdvanceSaid))),
            Err(s) => s,
        });
        self.list(data, addr);
    }

    pub fn open_buyer(&self) -> Option<String> {
        let sel = self.sel.as_ref()?;
        let rows = self.table.as_ref()?.as_ref().ok()?;
        rows.iter().find(|r| r.instance.eq_ignore_ascii_case(sel)).map(|r| r.buyer.clone()).filter(|b| !b.is_empty())
    }

    pub fn open_row_on(&mut self, data: &str, addr: &str, now: u64, instance: &str, chain: u64) {
        let held = self.table.as_ref().and_then(|t| t.as_ref().ok()).is_some_and(|t| t.iter().any(|r| crate::house::link::same_order(instance, chain, &r.instance, r.chain_id)));
        if !held {
            self.said = Some(Said::bad("E_ORDERS_NONE", crate::house::i18n::t(crate::house::i18n::Key::OrdersNotInTable)));
            return;
        }
        self.open_row(data, addr, now, instance);
    }

    pub fn open_row(&mut self, data: &str, addr: &str, now: u64, instance: &str) {
        let Some(r) = self.table.as_ref().and_then(|t| t.as_ref().ok()).and_then(|t| t.iter().find(|r| r.instance.eq_ignore_ascii_case(instance))).cloned() else {
            self.said = Some(Said::bad("E_ORDERS_NONE", crate::house::i18n::t(crate::house::i18n::Key::OrdersNotInTable)));
            return;
        };
        self.pick(&r.instance);
        crate::house::post::facts::noted_row(data, addr, &r);
        self.open.tab = Tab::Overview;
        self.open.terms_open = false;
        self.open.inner = None;
        self.open.history = None;
        self.open.papers = None;
        self.open.bench = None;
        self.open.saved = None;
        self.open.complaint = None;
        if r.record.is_empty() {
            self.order = None;
            self.open.face = None;
            self.open.entries = None;
            self.sel = Some(r.instance.clone());
            self.sel_chain = Some(r.chain_id);
            self.read_detail(data, addr);
        } else {
            self.open_one(data, addr, now, &r.record);
        }
    }

    pub fn back(&mut self) {
        self.sel = None;
        self.sel_chain = None;
        self.order = None;
        left_open(&mut self.open);
    }

    pub(super) fn pick(&mut self, instance: &str) {
        open_for(&mut self.open, instance);
    }

    pub fn list_tab(&mut self, done: bool) {
        self.done_tab = done;
    }

    pub fn set_tab(&mut self, t: Tab) {
        self.open.tab = t;
    }

    pub fn search_set(&mut self, q: &str, from: &str, to: &str) {
        self.search = Search { on: true, q: q.to_string(), from: from.to_string(), to: to.to_string() };
        if let Err(e) = eravon_orders::day::bound(from).and_then(|_| eravon_orders::day::bound(to)) {
            self.said = Some(said(e));
        }
    }

    pub fn search_off(&mut self) {
        self.search = Search::default();
    }

    pub fn shown(&self) -> Vec<&Row> {
        let Some(Ok(rows)) = &self.table else { return Vec::new() };
        let s = &self.search;
        let hits = if s.on { eravon_orders::table::search(rows, &s.q, &s.from, &s.to).unwrap_or_else(|_| rows.iter().collect()) } else { rows.iter().collect() };
        hits.into_iter().filter(|r| eravon_orders::table::done_in(rows, r) == self.done_tab).collect()
    }

    pub fn save_originals(&mut self, data: &str, addr: &str, dir: &str) {
        let Some(o) = self.order.clone() else {
            self.said = Some(Said::bad("E_ORDERS_NONE", crate::house::i18n::t(crate::house::i18n::Key::OrdersNoOriginal)));
            return;
        };
        let Some(d) = deliver::delivery(data, addr, &o) else {
            self.said = Some(Said::bad("E_DELIVER_ORIGINAL", crate::house::i18n::t(crate::house::i18n::Key::OrdersNoDelivery)));
            return;
        };
        match deliver::save_originals(&d, dir) {
            Ok(paths) => {
                self.said = Some(Said::ok(crate::fill!(crate::house::i18n::Key::OrdersSavedN; paths.len().to_string())));
                self.open.saved = Some(paths);
            }
            Err(e) => self.said = Some(said(e)),
        }
    }

    pub fn open_own(&mut self, n: u64) -> Option<String> {
        let d = self.open.detail.as_ref()?.dispute.as_ref()?;
        match d.evidence.iter().filter(|e| e.ours).nth(n.saturating_sub(1) as usize) {
            Some(e) if !e.source.is_empty() => {
                self.open.opened = Some(e.source.clone());
                Some(e.source.clone())
            }
            _ => {
                self.said = Some(Said::bad("E_ORDERS_OWN", crate::fill!(crate::house::i18n::Key::OrdersNoEvidenceOriginal; n.to_string())));
                None
            }
        }
    }

    pub fn scan(&mut self, data: &str, addr: &str, now: u64, key: &Key) {
        let opens = opens();
        let keys = eravon_watch::scan::party_keys(data, addr).unwrap_or_default();
        let mut count = 0usize;
        let mut bad: Option<Said> = None;
        for (chain, name, _) in home_views(data, addr) {
            let named = |s: Said| if name.is_empty() { s } else { Said::bad(&s.name, format!("{name} · {}", s.detail)) };
            let w = match wire_on(data, addr, chain) {
                Ok(w) => w,
                Err(s) => {
                    bad.get_or_insert(named(s));
                    continue;
                }
            };
            let book = crate::house::book::load(data, addr, w.table.on).filter(|b| b.holds(addr, w.chain_id, &w.logic) && !keys.is_empty() && b.covers(&keys));
            let from = book.as_ref().map_or(0, |b| crate::house::refresh::scan_from(w.chain_id, b.cursor));
            let kept: Vec<eravon_scan::scan::Case> = book
                .map(|b| b.cases.into_iter().map(|c| eravon_scan::scan::Case { case_id: c.case_id, instance: c.instance, seller: c.seller, buyer: c.buyer, block: c.block, tx: c.tx }).collect())
                .unwrap_or_default();
            let got = match key.get() {
                Some(k) => {
                    let moved = || self.landed_now(data, addr);
                    let mut p = ShellPost { key: k, addr, w: &w, sent: None, opts: Default::default(), ours: crate::house::orders::ours_of(data, addr, w.chain_id), moved: Some(&moved) };
                    eravon_watch::scan::startup(data, seam::WRITER, now, addr, &sw(&w), from, &kept, opens, Some(&mut p))
                }
                None => eravon_watch::scan::startup(data, seam::WRITER, now, addr, &sw(&w), from, &kept, opens, None),
            };
            match got {
                Ok(s) => count += s.enrolled.len() + s.marked.len(),
                Err(e) => {
                    bad.get_or_insert(named(said(e)));
                }
            }
        }
        let clean = bad.is_none();
        self.scan = Some(match bad {
            None => Ok(crate::fill!(crate::house::i18n::Key::OrdersScanDone; count.to_string())),
            Some(s) => Err(s),
        });
        if let Some(Err(s)) = &self.scan {
            self.said = Some(s.clone());
        }
        let revoked = super::limits_round(data, addr, now, key);
        if !revoked.is_empty() && clean {
            self.said = super::with_revoked(None, &revoked);
        }
        if self.table.is_some() {
            self.list_table(data, addr);
        }
        self.reopen(data, addr, now);
    }

    pub(crate) fn reopen(&mut self, data: &str, addr: &str, now: u64) {
        if self.sel.is_none() {
            return;
        }
        let record = self.row().map(|r| r.record.clone()).filter(|x| !x.is_empty()).or_else(|| self.order.as_ref().map(|o| o.id.clone()));
        match record {
            Some(id) => self.open_one(data, addr, now, &id),
            None if self.table.is_some() => self.read_detail(data, addr),
            None => {}
        }
    }

    pub fn paste(&mut self, data: &str, addr: &str, now: u64, ask: &super::PasteAsk, key: &Key, part: &dyn Fn(&Self)) {
        if eravon_cli::deskops::batch::is_batch(&ask.text) && ask.docs.is_none() {
            let singles = match eravon_cli::deskops::batch::singles(&ask.text) {
                Ok(s) => s,
                Err(e) => {
                    self.pasted = None;
                    self.said = Some(Said::bad(eravon_cli::deskops::batch::E_RECEIPTS_FORM, e.0));
                    return;
                }
            };
            let mut all = Vec::new();
            let mut refused: Vec<(usize, Said)> = Vec::new();
            for (k, one) in singles.into_iter().enumerate() {
                self.said = None;
                self.paste(data, addr, now, &super::PasteAsk { text: one, id: None, ..ask.clone() }, key, part);
                if let Some(s) = self.said.clone().filter(|s| s.tone == crate::house::seller::Tone::Bad) {
                    refused.push((k + 1, s));
                }
                all.extend(self.pasted.clone());
            }
            self.said = Some(receipts_said(all.len(), &refused, crate::lang::lang()));
            self.pasted_all = all;
            return;
        }
        self.pasted = None;
        if !eravon_cli::deskops::batch::is_batch(&ask.text) && ask.id.is_some() {
            self.pasted_all.clear();
        }
        let t = ask.text.trim();
        let bytes = if t.starts_with('{') {
            Ok(t.as_bytes().to_vec())
        } else {
            eravon_cli::seller::decode_receipt_field(t).map_err(|e| Said::bad(e.name(), e.detail()))
        };
        let wire_of = |c: u64| wire_on(data, addr, c).ok().map(|w| super::sw(&w).held());
        let r = bytes.and_then(|b| {
            match &ask.docs {
                Some((listing, terms)) => eravon_watch::paste::paste(data, seam::WRITER, now, addr, listing.as_bytes(), &b, terms.as_bytes(), ask.id.as_deref(), &wire_of),
                None => eravon_watch::paste::paste_receipt(data, seam::WRITER, now, addr, &b, ask.id.as_deref(), &wire_of),
            }
            .map_err(said)
        });
        let o = match r {
            Ok(o) => o,
            Err(s) => {
                self.said = Some(s);
                return;
            }
        };
        let chain = eravon_watch::poll::order_chain(data, addr, &o);
        let took = Said::ok(crate::fill!(crate::house::i18n::Key::OrdersReceiptIn; eravon_literals::constants::order_number(chain, &o.instance)));
        self.paste.clear();
        self.paste_open = false;
        self.sel = Some(o.instance.to_ascii_lowercase());
        self.sel_chain = Some(chain);
        self.order = Some(o.clone());
        self.list(data, addr);
        part(self);
        let opens = if key.get().is_some() { super::opens() } else { eravon_watch::send::Opens::Read };
        let sent = self.round_sent(data, addr, now, key, opens, true, &ask.opts);
        let fresh = order::load(data, addr, &o.id).unwrap_or(o);
        let why = match fresh.state {
            State::Ready if fresh.note == eravon_watch::send::OPEN_OFF_NOTE => Some(crate::house::i18n::Key::OrdersWhyOpenOff),
            State::Ready if fresh.note == eravon_watch::limit::LIMIT_FULL_SAYS => Some(crate::house::i18n::Key::OrdersLimitFull),
            State::DepositShort => Some(crate::house::i18n::Key::OrdersWhyDeposit),
            _ => None,
        };
        if self.said.is_none() {
            self.said = Some(match why {
                Some(k) => Said::ok(format!("{} · {}", took.detail, crate::house::i18n::t(k))),
                None => took,
            });
        }
        self.pasted = Some(super::Pasted { order: fresh, chain, sent, opens: opens != eravon_watch::send::Opens::Read });
    }

    pub(super) fn show(&mut self, data: &str, addr: &str, o: Order) {
        self.pick(&o.instance);
        match order_company(data, addr, &o) {
            Ok(c) => {
                self.open.co = c;
                self.open.co_err = None;
            }
            Err(s) => {
                self.open.co = None;
                self.open.co_err = Some(s);
            }
        }
        self.open.todo = todo::stored(&o);
        self.open.offer = settle::remembered(&o).map(|(b, e, _)| (b, e));
        self.order = Some(o);
    }

    pub fn open_one(&mut self, data: &str, addr: &str, _now: u64, id: &str) {
        match order::load(data, addr, id) {
            Ok(o) => {
                self.sel = Some(o.instance.to_ascii_lowercase());
                self.sel_chain = Some(eravon_watch::poll::order_chain(data, addr, &o));
                self.show(data, addr, o);
                self.read_face(data, addr);
                if self.table.is_some() {
                    self.read_detail(data, addr);
                }
            }
            Err(e) => self.said = Some(said(e)),
        }
    }

    pub(super) fn read_face(&mut self, data: &str, addr: &str) {
        let Some(o) = self.order.clone() else { return };
        if o.state != State::Deployed {
            self.open.face = None;
            return;
        }
        let r = self.wire_sel(data, addr).and_then(|w| seat::face(&sw(&w), &o).map_err(said));
        self.open.face = Some(r.map(|f| face_view(&f, None, None)));
    }

    pub fn pending_bump(&mut self, data: &str, addr: &str, now: u64, key: &Key) {
        let Some(id) = self.order.as_ref().map(|o| o.id.clone()) else {
            self.said = Some(Said::bad("E_ORDERS_NONE", crate::house::i18n::t(crate::house::i18n::Key::OrdersPasteFirst)));
            return;
        };
        let w = match self.wire_sel(data, addr) {
            Ok(w) => w,
            Err(s) => {
                self.said = Some(s);
                return;
            }
        };
        let Some(k) = key.get() else {
            self.said = Some(Said::bad("E_VAULT_LOCKED", crate::house::i18n::t(crate::house::i18n::Key::OrdersBumpLocked)));
            return;
        };
        let mut p = ShellPost { key: k, addr, w: &w, sent: None, opts: Default::default(), ours: crate::house::orders::ours_of(data, addr, w.chain_id), moved: None };
        match eravon_watch::send::bump(data, seam::WRITER, now, addr, &sw(&w), &id, &mut p) {
            Ok(t) => {
                self.said = Some(match (&t.sent, &t.refused) {
                    (Some((what, tx)), _) => Said::ok(format!("{} · {tx}", sent_say(what))),
                    (None, Some((name, detail))) => Said::bad(name, detail.clone()),
                    (None, None) => Said::ok(t.order.note.clone()),
                });
                self.show(data, addr, t.order);
            }
            Err(e) => self.said = Some(said(e)),
        }
        self.list(data, addr);
    }

    pub fn pending_void(&mut self, data: &str, addr: &str, now: u64) {
        let Some(id) = self.order.as_ref().map(|o| o.id.clone()) else {
            self.said = Some(Said::bad("E_ORDERS_NONE", crate::house::i18n::t(crate::house::i18n::Key::OrdersPasteFirst)));
            return;
        };
        let w = match self.wire_sel(data, addr) {
            Ok(w) => w,
            Err(s) => {
                self.said = Some(s);
                return;
            }
        };
        match eravon_watch::send::void(data, seam::WRITER, now, addr, addr, &sw(&w), &id) {
            Ok(o) => {
                self.said = Some(Said::ok(o.note.clone()));
                self.show(data, addr, o);
            }
            Err(e) => self.said = Some(said(e)),
        }
        self.list(data, addr);
    }

    pub fn poll(&mut self, data: &str, addr: &str, now: u64, key: &Key) {
        self.round(data, addr, now, key, opens(), false);
    }

    pub fn poll_quiet(&mut self, data: &str, addr: &str, now: u64, key: &Key) {
        self.round(data, addr, now, key, opens(), true);
    }

    pub fn deploy(&mut self, data: &str, addr: &str, now: u64, key: &Key) {
        if !self.planned(data, addr, key, Plan::Open) {
            return;
        }
        self.round(data, addr, now, key, eravon_watch::send::Opens::Yes, false);
    }

    fn round(&mut self, data: &str, addr: &str, now: u64, key: &Key, opens: eravon_watch::send::Opens, quiet: bool) {
        let _ = self.round_sent(data, addr, now, key, opens, quiet, &eravon_cli::send::Opts::default());
    }

    #[allow(clippy::too_many_arguments)]
    fn round_sent(&mut self, data: &str, addr: &str, now: u64, key: &Key, opens: eravon_watch::send::Opens, quiet: bool, opts: &eravon_cli::send::Opts) -> Option<String> {
        let Some(id) = self.order.as_ref().map(|o| o.id.clone()) else {
            self.said = Some(Said::bad("E_ORDERS_NONE", crate::house::i18n::t(crate::house::i18n::Key::OrdersPasteFirst)));
            return None;
        };
        let w = match self.wire_sel(data, addr) {
            Ok(w) => w,
            Err(s) => {
                self.said = Some(s);
                return None;
            }
        };
        let got = match key.get() {
            Some(k) => {
                let moved = || self.landed_now(data, addr);
                let mut p = ShellPost { key: k, addr, w: &w, sent: None, opts: opts.clone(), ours: crate::house::orders::ours_of(data, addr, w.chain_id), moved: Some(&moved) };
                eravon_watch::send::tick(data, seam::WRITER, now, addr, &sw(&w), &id, opens, Some(&mut p))
            }
            None => eravon_watch::send::tick(data, seam::WRITER, now, addr, &sw(&w), &id, opens, None),
        };
        match got {
            Ok(t) => {
                let sent = t.sent.as_ref().map(|(_, tx)| tx.clone());
                self.said = Some(match (&t.sent, &t.refused) {
                    (Some((what, tx)), _) => Said::ok(format!("{} · {tx}", sent_say(what))),
                    (None, Some((name, detail))) => Said::bad(name, detail.clone()),
                    (None, None) => Said::ok(t.order.state.say()),
                });
                if quiet && t.sent.is_none() && t.refused.is_none() {
                    self.said = None;
                }
                self.said = super::with_revoked(self.said.take(), &super::limits_round(data, addr, now, key));
                let o = t.order;
                if o.state == State::Deployed {
                    if let Err(e) = todo::check(data, seam::WRITER, now, addr, &sw(&w), &o, 0) {
                        self.said = Some(said(e));
                    }
                    self.dispute_tick(data, addr, now, key, &w, &o);
                }
                let fresh = order::load(data, addr, &o.id).unwrap_or(o);
                self.show(data, addr, fresh);
                self.list(data, addr);
                sent
            }
            Err(e) => {
                self.said = Some(said(e));
                None
            }
        }
    }

    pub fn todo_item(&self, which: &str) -> Option<String> {
        let t = self.open.todo.as_ref()?;
        match which {
            "grantee" => Some(t.grantee.clone()),
            "work" => Some(t.work.clone()),
            "terms" => Some(t.terms_hash.clone()),
            _ => None,
        }
    }

    pub fn rows(&self) -> Out {
        let mut m: Vec<(&'static str, Out)> = vec![("paste", Out::S(self.paste.clone()))];
        match &self.open.exported {
            Some(Ok(p)) => m.push(("exported", Out::S(p.clone()))),
            Some(Err(e)) => m.push(("exported", e.out())),
            None => {}
        }
        if let Some(x) = crate::house::ask::out(&self.open.ask) {
            m.push(("timeAsk", x));
        }
        if let Some(o) = &self.order {
            let (say, gap_row) = line(self.chain(), o);
            m.push((
                "order",
                Out::O(vec![
                    ("balance", Out::S(o.balance.clone())),
                    ("caseId", Out::S(o.case_id.clone())),
                    ("deployTx", Out::S(o.deploy_tx.clone())),
                    ("expireTx", Out::S(o.expire_tx.clone())),
                    ("gapRow", Out::S(gap_row.unwrap_or_default())),
                    ("id", Out::S(o.id.clone())),
                    ("instance", Out::S(o.instance.clone())),
                    ("line", Out::S(say)),
                    ("need", Out::S(o.need.clone())),
                    ("note", Out::S(o.note.clone())),
                    ("notice", Out::S(o.notice.clone())),
                    ("state", Out::S(o.state.word().to_string())),
                    ("verdict", Out::S(o.verdict.clone())),
                ]),
            ));
            if let (Some((_, tx)), Some(at)) = (o.pending(), o.pending_at()) {
                m.push((
                    "pending",
                    Out::O(vec![
                        ("gasLimit", Out::N(at.gas_limit)),
                        ("keys", Out::A(vec![Out::S(seam::STEP_PENDING_BUMP.into()), Out::S(seam::STEP_PENDING_VOID.into())])),
                        ("maxFee", Out::S(at.max_fee.clone())),
                        ("nonce", Out::N(at.nonce)),
                        ("priorityFee", Out::S(at.priority_fee.clone())),
                        ("tx", Out::S(tx)),
                    ]),
                ));
            }
        }
        if let Some(d) = &self.open.deliver {
            let mut x = vec![
                ("keyNote", Out::S(d.key_note.clone())),
                ("keyOn", Out::B(d.key_on)),
                ("method", Out::S(d.method.clone())),
                ("note", Out::S(d.note.clone())),
                ("path", Out::S(d.path.clone())),
                ("reading", Out::B(d.reading)),
            ];
            match &d.sheet {
                Some(Ok((h, files))) => {
                    x.push(("manifest", Out::S(h.clone())));
                    x.push((
                        "files",
                        Out::A(files.iter().map(|(n, b)| Out::O(vec![("bytes", Out::N(*b)), ("name", Out::S(n.clone()))])).collect()),
                    ));
                }
                Some(Err(s)) => x.push(("sheet", s.out())),
                None => {}
            }
            m.push(("deliver", Out::O(x)));
        }
        if let Some(t) = &self.open.todo {
            m.push((
                "todo",
                Out::O(vec![
                    ("grantee", Out::S(t.grantee.clone())),
                    ("say", Out::S(todo::TODO_SAY.to_string())),
                    ("terminal", Out::S(t.terminal.clone())),
                    ("terms", Out::S(t.terms_hash.clone())),
                    ("work", Out::S(t.work.clone())),
                ]),
            ));
        }
        match &self.scan {
            Some(Ok(s)) => m.push(("scan", Out::S(s.clone()))),
            Some(Err(s)) => m.push(("scan", s.out())),
            None => {}
        }
        if let Some(s) = &self.said {
            m.push(("said", s.out()));
        }
        if let Some(c) = &self.copied {
            m.push(("copied", Out::S(c.clone())));
        }
        self.dispute_rows(&mut m);
        self.s2_rows(&mut m);
        Out::O(m)
    }
}

pub(crate) fn home_views(data: &str, addr: &str) -> Vec<(u64, String, Option<std::sync::Arc<eravon_chain::recall::Recall>>)> {
    let chains = crate::house::sync::chains_of(data, addr, crate::house::sync::TRADE);
    let named = chains.len() > 1;
    chains.into_iter().map(|c| (c, if named { crate::house::coin::chain_name(c, None) } else { String::new() }, None)).collect()
}

#[cfg(test)]
mod reread_tests {
    #[test]
    fn reading_the_open_order_again_reads_its_seat_face_with_it() {
        let data = std::env::temp_dir().join(format!("eravon-reread-face-{}", std::process::id())).display().to_string();
        let order = eravon_watch::order::Order {
            id: "o1".into(),
            case_id: String::new(),
            instance: "0x00000000000000000000000000000000000000b1".into(),
            buyer_key: String::new(),
            buyer_payout: String::new(),
            verdict: String::new(),
            token: String::new(),
            need: "1".into(),
            open_by: 0,
            candidate: 0,
            expiry: 0,
            state: eravon_watch::order::State::Deployed,
            balance: String::new(),
            gap: String::new(),
            note: String::new(),
            notice: String::new(),
            notice_at: 0,
            deploy_tx: String::new(),
            expire_tx: String::new(),
            source: "paste".into(),
            opened: 0,
            extra: Vec::new(),
        };
        let stale = super::FaceView { word: "open", say: String::new(), phase: 2, refundable: true, disputed: false, redraw: None, sweep: None };
        let mut o = super::Orders { me: "0x00000000000000000000000000000000000000a1".into(), order: Some(order), open: super::Open { face: Some(Ok(stale)), ..Default::default() }, ..Default::default() };
        o.reread_detail(&data, "0x00000000000000000000000000000000000000a1");
        assert!(!matches!(&o.open.face, Some(Ok(f)) if f.phase == 2 && !f.disputed), "victim: a seller whose order turned disputed under a self-read and whose overview card lost its Submit evidence key to the face read before");
    }
}

#[cfg(test)]
mod deliver_plan_tests {
    use super::super::{DeliverModal, Key, Orders, Plan};

    fn order() -> eravon_watch::order::Order {
        eravon_watch::order::Order {
            id: "o1".into(),
            case_id: String::new(),
            instance: "0x00000000000000000000000000000000000000b1".into(),
            buyer_key: String::new(),
            buyer_payout: String::new(),
            verdict: String::new(),
            token: String::new(),
            need: "1".into(),
            open_by: 0,
            candidate: 0,
            expiry: 0,
            state: eravon_watch::order::State::Deployed,
            balance: String::new(),
            gap: String::new(),
            note: String::new(),
            notice: String::new(),
            notice_at: 0,
            deploy_tx: String::new(),
            expire_tx: String::new(),
            source: "paste".into(),
            opened: 0,
            extra: Vec::new(),
        }
    }

    #[test]
    fn pressing_submit_with_nothing_to_deliver_starts_the_delivery() {
        let data = std::env::temp_dir().join(format!("eravon-deliver-plan-{}", std::process::id())).display().to_string();
        let me = "0x00000000000000000000000000000000000000a1";
        let with = |note: &str| Orders { me: me.into(), order: Some(order()), open: super::super::Open { deliver: Some(DeliverModal { key_on: true, note: note.into(), ..Default::default() }), ..Default::default() }, ..Default::default() };
        for note in ["", "一句"] {
            let r = with(note).plan(&data, me, &Key::locked(), &Plan::Deliver).map_err(|s| s.name);
            assert!(!matches!(&r, Err(n) if n.starts_with("E_DELIVER")), "victim: a seller who delivered in person refused before the chain is asked: {note:?} {r:?}");
        }
        let mut reading = with("");
        if let Some(m) = reading.open.deliver.as_mut() {
            m.reading = true;
        }
        let r = reading.plan(&data, me, &Key::locked(), &Plan::Deliver).map_err(|s| (s.name, s.detail));
        assert_eq!(r, Err(("E_DELIVER_READING".to_string(), crate::house::i18n::t(crate::house::i18n::Key::OrdersItemsReading))), "victim: a caller told there is nothing to deliver while its files are still being read");
    }
}

fn open_for(open: &mut super::Open, instance: &str) {
    if !open.instance.eq_ignore_ascii_case(instance) || open.instance.is_empty() {
        *open = super::Open { instance: instance.to_ascii_lowercase(), ..super::Open::default() };
    }
}


fn left_open(open: &mut super::Open) {
    *open = super::Open::default();
}


#[cfg(test)]
mod picked_tests {
    use crate::house::seller::Said;

    #[test]
    fn the_judge_card_and_sealed_parts_belong_to_the_order_open_and_go_with_it() {
        let mut o = super::super::Orders::default();
        o.sel = Some("0xaa".into());
        o.pick("0xAA");
        o.open.judge = Some(Err(Said::bad("E_JUDGE_KEY", "甲的判官")));
        o.open.seal_next = Some(crate::house::judge_card::Sealable { origins: Default::default(), manifest: b"m".to_vec() });
        o.pick("0xaa");
        assert!(o.open.judge.is_some(), "the same order keeps what was read on it");
        o.back();
        assert!(o.open.judge.is_none() && o.open.seal_next.is_none() && o.open.instance.is_empty(), "back to the list leaves nothing of the order behind");
        o.pick("0xaa");
        o.open.judge = Some(Err(Said::bad("E_JUDGE_KEY", "甲的判官")));
        o.sel = Some("0xbb".into());
        o.pick("0xbb");
        assert!(o.open.judge.is_none() && o.open.seal_next.is_none(), "victim: a seller handling two disputed orders whose evidence is sealed to the other order's judge");
        o.sel = Some("0xcc".into());
        o.open.sealable = Some(crate::house::judge_card::Sealable { origins: Default::default(), manifest: b"m".to_vec() });
        o.seal_export("/nonexistent");
        assert_eq!(o.said.as_ref().map(|s| s.name.as_str()), Some("E_ORDERS_NONE"), "parts read on another order are not sealed");
        assert!(o.open.sealed.is_none());
    }
}

pub(crate) fn receipts_said(taken: usize, refused: &[(usize, Said)], lang: crate::house::i18n::Lang) -> Said {
    if refused.is_empty() {
        return Said::ok(crate::fill!(crate::house::i18n::Key::OrdersReceiptsIn; taken.to_string()));
    }
    let head = crate::house::i18n::filln_in(lang, crate::house::i18n::Key::OrdersReceiptsSome, &[&taken.to_string(), &refused.len().to_string()]);
    let each: Vec<String> = refused.iter().map(|(k, s)| crate::house::i18n::filln_in(lang, crate::house::i18n::Key::OrdersReceiptNth, &[&k.to_string(), &crate::house::refusal::line(lang, &s.name, &s.detail)])).collect();
    Said { tone: crate::house::seller::Tone::Bad, name: String::new(), detail: crate::house::i18n::joined(&head, &each.join("; ")) }
}

#[cfg(test)]
mod receipts_tests {
    #[test]
    fn a_batch_of_receipts_names_each_one_left_out_and_counts_the_rest() {
        use crate::house::i18n::Lang;
        let all_in = super::receipts_said(3, &[], Lang::En);
        assert_eq!(all_in.tone, crate::house::seller::Tone::Ok);
        let some = super::receipts_said(3, &[(2, super::Said::bad("E_X", "the second one")), (4, super::Said::bad("E_Y", "the fourth one"))], Lang::En);
        assert_eq!(some.tone, crate::house::seller::Tone::Bad, "victim: a seller told nothing about the orders after the first refusal");
        assert!(some.detail.contains('3') && some.detail.contains("the second one") && some.detail.contains("the fourth one"), "{}", some.detail);
    }
}
