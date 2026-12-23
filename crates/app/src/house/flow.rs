use crate::house::desk::{wall_now, Duty, Flying, Site};
use crate::house::landed::Landed;
use crate::house::seller::{Page, Said, Tone};
use crate::house::shell::{Seat, Toast};
use crate::shell::Shell;
use crate::task::{Done, Kind, Spawned};

const PAGE_READS: [Kind; 6] = [Kind::Home, Kind::Orders, Kind::BHome, Kind::Bo, Kind::Wallet, Kind::Export];
pub const WAIT_TURN_SECS: u64 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Ask {
    Read,
    Asked,
    Act,
}

pub(crate) fn watch_due(done: bool, focused: bool, unlocked: bool, reading: bool, since: u64) -> bool {
    !done && focused && unlocked && !reading && since >= eravon_literals::constants::DETAIL_READ_SECS
}

pub(crate) fn seat_entered(was: Option<crate::house::shell::Seat>, now: crate::house::shell::Seat, rekeyed: bool) -> bool {
    was != Some(now) || !rekeyed
}

pub(crate) fn pass_kind(kind: Kind, ask: Ask) -> Kind {
    if ask == Ask::Read { kind.read_of().unwrap_or(kind) } else { kind }
}

pub const CHAIN_READS: [Kind; 9] = [Kind::PayLink, Kind::History, Kind::BoRead, Kind::OrdersRead, Kind::WalletRead, Kind::CandsRead, Kind::ExportRead, Kind::GoodsRead, Kind::BHome];

impl From<bool> for Ask {
    fn from(act: bool) -> Ask {
        if act { Ask::Act } else { Ask::Read }
    }
}

impl Ask {
    pub(crate) fn writes(self) -> bool {
        self == Ask::Act
    }

    pub(crate) fn asked(self) -> bool {
        self != Ask::Read
    }
}

impl Shell {
    pub(crate) fn busy(&mut self, ask: Ask, running: Kind) {
        self.desk.retry_next = None;
        self.desk.busy_on = Some(running);
        if let Some(s) = self.desk.slip_on(running.page_of()) {
            s.hand(Err(crate::cli_local::in_flight(running)));
        }
        if ask.asked() {
            self.desk.busy_said();
            self.desk.not_started = Some(format!("{}:{}", crate::house::i18n::t(crate::house::i18n::Key::ErrBusy), running.as_str()));
        }
    }

    pub(crate) fn refused(&mut self, ask: Ask, s: &crate::house::seller::Said) {
        self.desk.retry_next = None;
        self.desk.hand(|_| Err(crate::cli_local::said_no(s)));
        if ask.asked() {
            self.desk.not_started = Some(format!("{}:{}", s.name, s.detail));
        }
    }

    pub(crate) fn started(&mut self, go: bool) -> Result<(), String> {
        let why = self.desk.not_started.take();
        if go {
            return Ok(());
        }
        Err(why.unwrap_or_else(|| crate::house::i18n::t(crate::house::i18n::Key::ErrBusy)))
    }

    pub(crate) fn house_spawn(&mut self, kind: Kind, site: Site, ask: impl Into<Ask>, f: impl FnOnce(&crate::house::Ticket) -> Landed + Send + 'static) -> bool {
        let ask = ask.into();
        if ask == Ask::Read && PAGE_READS.contains(&kind) && self.seat_pending() {
            return false;
        }
        let slip = self.desk.slip_on(kind);
        let kept = slip.clone();
        let kind = self.kind_for(kind, ask);
        let word = kind.doing(ask.writes(), std::mem::take(&mut self.desk.act_company));
        let work = move || {
            #[cfg(test)]
            crate::house::slip::crash_if(kind);
            let own = f(&crate::house::Ticket);
            Ok(Done::House(Box::new(match slip {
                Some(s) => Landed::For(s, Box::new(own)),
                None => own,
            })))
        };
        match crate::action::spawn_for(self, kind, work) {
            Spawned::Started => {
                self.desk.flying.retain(|(k, _)| *k != kind);
                self.desk.flying.push((kind, Flying { site, act: ask.writes(), shown: ask != Ask::Read && !self.desk.quiet, word }));
                self.desk.launched(kind);
                true
            }
            Spawned::InFlight => {
                self.desk.slip = kept.or(self.desk.slip.take());
                self.busy(ask, kind);
                false
            }
        }
    }

    pub(crate) fn seat_pending(&self) -> bool {
        (self.desk.wizard_up.is_some() || self.desk.wizard_due)
            && !self.desk.ready.seat
            && eravon_vault::store::nodes_in(&self.settings, crate::house::coin::home(&self.settings)).is_empty()
    }


    pub(crate) fn kind_for(&self, page: Kind, ask: Ask) -> Kind {
        match (ask, self.desk.acting) {
            (Ask::Read, _) | (_, None) => pass_kind(page, ask),
            (_, Some(step)) => Kind::of_act(page, step),
        }
    }

    pub(crate) fn page_waits(&self) -> Option<Kind> {
        if self.desk.addr.is_empty() || self.seat_pending() {
            return None;
        }
        let d = &self.desk.sh;
        let k = match (self.desk.seat(), d.seller.page()) {
            (_, Some(Page::Addrbook)) if d.addrbook.is_none() => Kind::Addrbook,
            (_, Some(Page::Export)) if d.export.is_none() => Kind::Export,
            (_, Some(Page::Wallet)) if d.wallet.is_none() => Kind::Wallet,
            (Seat::Seller, None | Some(Page::Alerts)) if d.seller.home.is_none() => Kind::Home,
            (Seat::Buyer, None | Some(Page::Alerts)) if d.buyer_home.is_none() => Kind::BHome,
            (Seat::Seller, Some(Page::Orders)) if d.seller.orders.as_ref().is_none_or(|o| o.table.is_none()) => Kind::Orders,
            (Seat::Buyer, Some(Page::Orders)) if d.buyer_orders.as_ref().is_none_or(|b| b.rows.is_none()) => Kind::Bo,
            (Seat::Seller, Some(Page::Cands)) if d.seller.cands.is_none() => Kind::Cands,
            _ => return None,
        };
        (!self.page_in_flight(k)).then_some(k)
    }

    pub(crate) fn loading_turn(&mut self) {
        self.bo_intent_turn();
        self.order_wish_turn();
        let Some(k) = self.page_waits() else { return };
        let now = self.desk.pace_now();
        if self.desk.waits_turned.iter().any(|(x, at)| *x == k && now.saturating_sub(*at) < WAIT_TURN_SECS) {
            return;
        }
        self.desk.waits_turned.retain(|(x, _)| *x != k);
        self.desk.waits_turned.push((k, now));
        self.reenter_read(k);
    }

    pub(crate) fn bo_waiting(&self) -> bool {
        self.desk.bo_opening.is_some() && (self.page_in_flight(Kind::Bo) || self.desk.bo_open_owed)
    }


    pub(crate) fn bo_intent_turn(&mut self) {
        if self.desk.bo_opening.is_none() || self.page_in_flight(Kind::Bo) {
            return;
        }
        self.desk.bo_open_owed = true;
        if self.desk.seat() == Seat::Buyer && !crate::house::exec::core::bo_open_read(self) && !self.seat_pending() && !self.page_in_flight(Kind::Bo) {
            self.desk.bo_opening = None;
            self.desk.bo_open_owed = false;
            self.desk.bo_open_kind = None;
        }
    }

    pub(crate) fn house_in_flight(&self, kind: Kind) -> bool {
        self.tasks.in_flight(kind) || Kind::ALL.iter().any(|a| a.act_page() == Some(kind) && self.tasks.in_flight(*a))
    }

    pub(crate) fn act_in_flight(&self, page: Kind, step: crate::house::action::Action) -> bool {
        self.tasks.in_flight(Kind::of_act(page, step))
    }

    pub(crate) fn sheet_acting(&self) -> bool {
        self.desk.flying.iter().any(|(k, f)| f.act && matches!(f.site, Site::Sheet(_)) && self.tasks.in_flight(*k))
    }

    pub(crate) fn key_phase(&self, page: Kind, step: crate::house::action::Action) -> eravon_ui::button::Phase {
        let own = Kind::of_act(page, step);
        if own != page && self.tasks.in_flight(own) { eravon_ui::button::Phase::Busy { frac: None } } else { eravon_ui::button::Phase::Idle }
    }

    pub(crate) fn key_busy(&self, page: Kind, step: crate::house::action::Action) -> bool {
        self.act_in_flight(page, step) || self.tasks.in_flight(page)
    }

    pub(crate) fn opening_now(&self, r: &eravon_orders::table::Row) -> bool {
        let Ok(s) = r.status.as_ref() else { return false };
        if s.word != eravon_orders::status::Word::PaidAwaitOpen {
            return false;
        }
        let picked = self.desk.sh.seller.orders.as_ref().and_then(|o| o.sel.as_deref()).is_some_and(|i| i.eq_ignore_ascii_case(&r.instance));
        (picked && self.act_in_flight(Kind::Orders, crate::house::action::Action::OrderDeploy)) || (r.note.is_empty() && (self.tasks.in_flight(Kind::OrdersPaste) || self.house_in_flight(Kind::Sync) || self.house_acting(Kind::Orders)))
    }

    pub(crate) fn seen_now(&self, mut r: eravon_orders::table::Row) -> eravon_orders::table::Row {
        if self.opening_now(&r) {
            r.status = Ok(eravon_orders::status::Status::of(eravon_orders::status::Word::Opening));
        }
        r
    }

    pub(crate) fn page_in_flight(&self, kind: Kind) -> bool {
        self.house_in_flight(kind) || kind.read_of().is_some_and(|r| self.house_in_flight(r))
    }

    pub(crate) fn house_acting(&self, kind: Kind) -> bool {
        self.tasks.in_flight(kind) && self.desk.flying(kind).is_some_and(|f| f.act)
    }

    pub(crate) fn house_doing(&self, kind: Kind) -> bool {
        self.tasks.in_flight(kind) && self.desk.flying(kind).is_some_and(|f| f.shown)
    }

    pub(crate) fn doing_line(&self, lang: crate::house::i18n::Lang) -> String {
        let doing: Vec<Kind> = Kind::ALL.iter().copied().filter(|k| self.house_doing(*k)).collect();
        match doing.last() {
            Some(k) => crate::house::sync::say_words_by(lang, &crate::house::sync::Say::Doing { kind: *k, others: doing.len() - 1 }, &|k| self.doing_word(lang, k)).0,
            None => String::new(),
        }
    }

    pub(crate) fn page_acting(&self, page: Kind) -> bool {
        self.house_acting(page) || Kind::ALL.iter().any(|a| a.act_page() == Some(page) && self.house_acting(*a))
    }

    pub(crate) fn moved(&mut self) {
        self.desk.waits_turned.clear();
        self.tasks.new_epoch();
        self.desk.refresh_again = None;
        self.desk.reshow_owed.clear();
        self.desk.trip = None;
        self.desk.trip_tail = false;
        self.desk.sync_asked = false;
        self.desk.sync_said_at = None;
        self.desk.catch_up_due = false;
        self.drop_parked();
    }

    pub(crate) fn drop_parked(&mut self) {}

    pub(crate) fn covered(&self) -> bool {
        self.desk.wizard_up.is_some() || self.vault.gate_up()
    }

    pub(crate) fn write_why(&self, w: crate::house::shell::Write) -> Option<String> {
        self.write_cause(w).map(|k| crate::house::i18n::get_named(crate::lang::lang(), k).0)
    }

    pub(crate) fn send_why(&self, chain: u64) -> Option<String> {
        self.send_cause(chain).map(|k| crate::house::i18n::get_named(crate::lang::lang(), k).0)
    }

    pub(crate) fn send_why_reached(&self, chain: u64) -> Option<String> {
        self.write_cause_at(crate::house::shell::Write::Chain(chain), crate::house::shell::Table::Ready).map(|k| crate::house::i18n::get_named(crate::lang::lang(), k).0)
    }

    pub(crate) fn send_cause(&self, chain: u64) -> Option<&'static str> {
        self.write_cause(crate::house::shell::Write::Chain(chain))
    }

    pub(crate) fn write_cause(&self, w: crate::house::shell::Write) -> Option<&'static str> {
        match w {
            crate::house::shell::Write::Chain(_) if self.desk.one_act => self.write_cause_at(w, crate::house::shell::Table::Ready),
            crate::house::shell::Write::Chain(chain) => self.write_cause_on(chain),
            crate::house::shell::Write::Vault | crate::house::shell::Write::Local => self.write_cause_at(w, crate::house::shell::Table::Unread),
        }
    }

    fn write_cause_on(&self, chain: u64) -> Option<&'static str> {
        self.write_cause_at(crate::house::shell::Write::Chain(chain), self.desk.sh.table_on(chain))
    }


    pub(crate) fn pay_write(&self) -> crate::house::shell::Write {
        self.pay_write_on(self.desk.sh.paylink.as_ref().and_then(|p| p.chain))
    }

    pub(crate) fn pay_write_on(&self, chain: Option<u64>) -> crate::house::shell::Write {
        let sh = &self.desk.sh;
        match chain {
            Some(c) if sh.on.is_empty() || sh.on(c).is_some() => crate::house::shell::Write::Chain(c),
            _ => crate::house::shell::Write::Local,
        }
    }

    pub(crate) fn chains_to_write(&self, chains: &[u64]) -> Vec<u64> {
        if chains.is_empty() {
            self.desk.sh.on.iter().map(|o| o.chain).collect()
        } else {
            chains.to_vec()
        }
    }

    pub(crate) fn chains_open(&self, chains: &[u64]) -> Vec<u64> {
        self.chains_to_write(chains).into_iter().filter(|c| self.write_cause(crate::house::shell::Write::Chain(*c)).is_none()).collect()
    }

    pub(crate) fn write_said_each(&self, chains: &[u64]) -> Option<String> {
        let lang = crate::lang::lang();
        if chains.is_empty() {
            return self.write_cause(crate::house::shell::Write::Local).map(|k| crate::house::shown::said::write_why(lang, k));
        }
        let blocked: Vec<(u64, &'static str)> = chains.iter().filter_map(|c| self.write_cause(crate::house::shell::Write::Chain(*c)).map(|k| (*c, k))).collect();
        let (_, first) = *blocked.first()?;
        if blocked.len() == chains.len() && blocked.iter().all(|(_, k)| *k == first) {
            return Some(crate::house::shown::said::write_why(lang, first));
        }
        let named = |c: u64| crate::house::coin::chain_name_in(lang, c, self.settings.chain(c).and_then(|x| x.name.as_deref()));
        Some(blocked.iter().map(|(c, k)| format!("{} · {}", named(*c), crate::house::shown::said::write_why(lang, k))).collect::<Vec<_>>().join("\n"))
    }

    fn write_cause_at(&self, w: crate::house::shell::Write, table: crate::house::shell::Table) -> Option<&'static str> {
        crate::house::shell::write_block(!self.unlocked(), self.writer(), self.mark_unread(), self.unheld(), !self.desk.addr.is_empty(), table, w)
    }

    pub(crate) fn writer(&self) -> Option<eravon_store::lock::Mode> {
        self.lock.as_ref().map(|l| l.mode())
    }

    pub(crate) fn mark_unread(&self) -> bool {
        self.lock.as_ref().and_then(|l| l.mark_trouble()).is_some()
    }

    pub(crate) fn unheld(&self) -> bool {
        self.home.is_none() && self.unlocked()
    }

    pub fn refresh_addr(&mut self) {
        if self.take_addr() {
            self.refresh_for(crate::house::refresh::Cause::Switch, None);
        }
    }

    pub(crate) fn zone_follow(&self) {
        let z = crate::when::chosen(self.settings.zone);
        crate::when::set(z);
        eravon_orders::when::set(crate::house::settings::zone_of(z.as_str()));
    }

    pub(crate) fn take_addr(&mut self) -> bool {
        let seat = crate::house::shell::Seat::of_store(eravon_vault::vault::seat_of(self.settings.role));
        self.desk.sh.set_seat(seat);
        let was = std::mem::take(&mut self.desk.addr);
        let was_seat = self.desk.addr_seat.replace(seat);
        self.desk.addr = crate::house::shell::current_key(&self.desk.data, seat).unwrap_or_default();
        self.reread_ready();
        if !was.eq_ignore_ascii_case(&self.desk.addr) || was_seat.is_some_and(|s| s != seat) {
            self.moved();
            self.sync_forget();
            self.zone_follow();
            if was_seat.is_some_and(|s| s != seat) {
                self.desk.sh.export = None;
            }
            self.desk.bridge_form = None;
            self.load_books();
            let rekeyed = !was.is_empty() && eravon_vault::accounts::same_row(&self.desk.data, &was, &self.desk.addr);
            if self.unlocked() && self.seat_unready() && seat_entered(was_seat, seat, rekeyed) {
                self.desk.wizard_due = true;
            }
            self.reshow();
            if !was.is_empty() && was_seat == Some(seat) {
                self.reenter_shown();
            }
            return true;
        }
        false
    }

    pub(crate) fn reenter_shown(&mut self) {
        if self.desk.sh.seller.page() == Some(Page::Addrbook) {
            self.load_book();
            return;
        }
        let d = &self.desk.sh;
        let detail = d.seller.orders.as_ref().is_some_and(|o| o.sel.is_some())
            || d.buyer_orders.as_ref().is_some_and(|b| b.open.is_some())
            || d.seller.goods.as_ref().is_some_and(|g| g.edit.is_some() || g.shown.is_some())
            || d.seller.cands.as_ref().is_some_and(|c| c.detail.is_some());
        if !detail {
            let (goto, card) = (self.desk.goto.take(), self.desk.set_card.take());
            self.go_page_now(self.desk.sh.seller.page());
            self.desk.goto = goto;
            if self.desk.set_card.is_none() {
                self.desk.set_card = card;
            }
        }
    }

    fn page_stale(&self) -> bool {
        let (d, addr) = (&self.desk.sh, &self.desk.addr);
        if d.seller.page() == Some(Page::Addrbook) {
            return !addr.is_empty() && d.addrbook.as_ref().is_some_and(|b| !b.me.is_empty() && !b.me.eq_ignore_ascii_case(addr)) && !self.house_in_flight(Kind::Addrbook);
        }
        if addr.is_empty() || self.desk.seat() != Seat::Seller {
            return false;
        }
        match d.seller.page() {
            Some(Page::Goods) => d.seller.goods.as_ref().is_some_and(|g| !g.me.is_empty() && g.me != *addr && g.edit.is_none() && g.shown.is_none()) && !self.house_in_flight(Kind::Goods),
            Some(Page::Cands) => d.seller.cands.as_ref().is_some_and(|c| !c.me.is_empty() && c.me != *addr && c.detail.is_none()) && !self.page_in_flight(Kind::Cands),
            _ => false,
        }
    }

    pub(crate) fn load_book(&mut self) {
        let (data, me, seat) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.seat());
        if data.is_empty() || me.is_empty() {
            return;
        }
        let side = if seat == Seat::Buyer { eravon_scan::scan::Side::Buyer } else { eravon_scan::scan::Side::Seller };
        let owners = crate::house::addrbook::owners(&self.desk.session, &data, &me, side);
        if self.desk.sh.addrbook.as_ref().is_some_and(|b| !b.me.eq_ignore_ascii_case(&me)) {
            self.desk.sh.addrbook = None;
        }
        self.house_spawn(Kind::Addrbook, Site::Page, Ask::Read, move |_| Landed::Book(Box::new(crate::house::addrbook::Book::kept(&data, &me, &owners, side))));
    }

    pub(crate) fn reread_after(&mut self, kind: Kind) {
        let (chains, flows): (Vec<u64>, bool) = match kind {
            Kind::WalletDeposit => (self.settings.chains.iter().map(|c| c.chain_id).collect(), true),
            Kind::WalletSwap | Kind::WalletRevoke | Kind::WalletSwapCancel => (self.settings.chains.iter().map(|c| c.chain_id).collect(), true),
            Kind::WalletWrap => (self.settings.chains.iter().map(|c| c.chain_id).collect(), false),
            _ => return,
        };
        self.reread_gas(&chains);
        if flows {
            self.load_flows(false);
        }
    }

    pub(crate) fn reread_gas(&mut self, chains: &[u64]) {
        for chain in chains {
            self.chain_gas.void(*chain);
        }
        let _ = self.ensure(crate::house::run::Due::NetGas);
    }

    pub(crate) fn load_flows_finding(&mut self, chain: u64, tx: String) {
        let data = self.desk.data.clone();
        let me = crate::house::shell::current_key(&data, self.desk.seat()).unwrap_or_default();
        if data.is_empty() || me.is_empty() || !self.unlocked() {
            return;
        }
        let now = self.desk.pace_now();
        let from = self.desk.sh.flows.clone();
        self.house_spawn(Kind::Flows, Site::Page, Ask::Read, move |_| Landed::Flows(Box::new(crate::house::flows::load_finding(&data, &me, false, true, now, from, Some((chain, tx))))));
    }

    pub(crate) fn load_flows(&mut self, scan: bool) {
        let data = self.desk.data.clone();
        let me = crate::house::shell::current_key(&data, self.desk.seat()).unwrap_or_default();
        if data.is_empty() || me.is_empty() || !self.unlocked() {
            return;
        }
        let now = self.desk.pace_now();
        let from = self.desk.sh.flows.clone();
        self.house_spawn(Kind::Flows, Site::Page, Ask::Read, move |_| Landed::Flows(Box::new(crate::house::flows::load(&data, &me, scan, true, now, from))));
    }

    pub(crate) fn open_pay(&mut self) {
        let now = self.desk.now();
        self.desk.sh.seller.pay = Some(crate::house::seller::Pay::open(&self.desk.data, &self.desk.addr, now));
    }

    pub(crate) fn house_door_landed(&mut self) {
        let moved = self.settings_written_on();
        if !self.unlocked() || self.desk.addr.is_empty() {
            return;
        }
        if !moved.is_empty() {
            self.endpoints_landed_on(&moved);
        }
        if crate::action::follow_register(self) == crate::action::Followed::Moved {
            self.seat_follow();
        }
        let moved = self.take_addr();
        if !moved {
            self.reenter_shown();
        }
        self.desk.sh.read_forget();
        self.refresh_for(if moved { crate::house::refresh::Cause::Switch } else { crate::house::refresh::Cause::Key }, None);
    }

    pub(crate) fn settings_written(&mut self) -> bool {
        !self.settings_written_on().is_empty()
    }

    pub(crate) fn settings_written_on(&mut self) -> Vec<u64> {
        if let Ok(m) = crate::machine::read() {
            self.machine = m;
        }
        let Some(h) = self.home.as_ref() else { return Vec::new() };
        let Ok(now) = crate::settings::Settings::read(h) else { return Vec::new() };
        let nodes = |s: &crate::settings::Settings, c: u64| s.chain(c).map(|x| (x.nodes.clone(), x.rest.clone()));
        let mut moved: Vec<u64> = now.chains.iter().map(|c| c.chain_id).chain(self.settings.chains.iter().map(|c| c.chain_id)).filter(|c| nodes(&self.settings, *c) != nodes(&now, *c)).collect();
        moved.dedup();
        if moved.is_empty() && crate::chainx::nodes_of(&self.settings) != crate::chainx::nodes_of(&now) {
            moved = now.chains.iter().map(|c| c.chain_id).collect();
        }
        self.settings = now;
        self.zone_follow();
        if !moved.is_empty() {
            crate::chainx::forget_serving();
        }
        moved
    }

    fn seat_unready(&self) -> bool {
        !self.desk.ready.seat && !self.desk.addr.is_empty()
    }


    pub(crate) fn home_landed(&mut self) {
        self.reread_ready();
        if self.unlocked() && !self.desk.addr.is_empty() && self.desk.ready.seat && !self.desk.ready.chained {
            self.desk.net_due = true;
        }
        if self.unlocked() && (self.seat_unready() || self.desk.net_due) {
            self.desk.wizard_due = true;
        }
    }

    pub(crate) fn reread_ready(&mut self) {
        self.desk.ready = if self.unlocked() { crate::house::first::Ready::read(&self.desk.data, self.desk.seat().store(), &self.desk.addr) } else { crate::house::first::Ready::default() };
        if self.desk.ready.chained {
            self.desk.net_due = false;
        }
    }

    pub(crate) fn sync_forget(&mut self) {
        self.sync_forget_on(None);
    }

    pub(crate) fn sync_forget_on(&mut self, only: Option<u64>) {
        self.desk.sync_done_at = None;
        let reads = self.desk.seat_reads();
        let (data, addr) = (self.desk.data.clone(), self.desk.addr.clone());
        crate::house::sync::forget(&mut self.desk.sh, &data, &addr, reads, only);
    }

    pub(crate) fn refresh_for(&mut self, cause: crate::house::refresh::Cause, only: Option<String>) {
        if cause == crate::house::refresh::Cause::Period {
            self.period_now();
        }
        self.reads_for(cause, only);
    }

    fn period_now(&mut self) {
        if self.period_draw() {
            self.desk.period_at = Some(self.desk.pace_now());
        }
    }

    pub(crate) fn period_turn(&mut self) {
        if self.unlocked() && !self.covered() && !self.house_in_flight(Kind::Sync) && crate::house::refresh::due(self.desk.period_at, self.desk.pace_now(), self.desk.sh.refresh_every) {
            self.period_now();
        }
    }

    fn reads_for(&mut self, cause: crate::house::refresh::Cause, only: Option<String>) {
        use crate::house::action::Action as Step;
        if matches!(cause, crate::house::refresh::Cause::Endpoints | crate::house::refresh::Cause::Switch) {
            self.desk.chased.clear();
        }
        self.desk.sh.refresh_at = Some(self.desk.pace_now());
        let quiet = cause == crate::house::refresh::Cause::Period;
        if !self.unlocked() {
            self.desk.refresh_again = None;
            self.desk.tr.push(Step::Refresh, crate::house::mark::FEATURE, "锁着,不读".into());
            return;
        }
        let now = self.desk.pace_now();
        self.desk.period_at.get_or_insert(now);
        if !self.desk.seat_reads() {
            for o in &mut self.desk.sh.on {
                o.sync.table = crate::house::shell::Table::Unread;
            }
            self.desk.tr.push(Step::Refresh, crate::house::mark::FEATURE, "这一席还没有钥,不读".into());
            return;
        }
        self.load_flows(false);
        let (data, addr) = (self.desk.data.clone(), self.desk.addr.clone());
        let chains = crate::house::sync::chains_of(&data, &addr, crate::house::sync::ALL);
        let wallets = crate::house::sync::wallet_chains_of(&data, &addr);
        self.desk.sh.chains_are(&chains);
        let mut legs: Vec<eravon_chain::endpoints::Table> = Vec::new();
        for chain in chains {
            let name = self.house_chain_named(chain);
            match crate::house::sync::table_on(&data, &addr, chain) {
                crate::house::sync::Endpoints::Unset if !self.desk.ready.seat => {
                    self.desk.sh.on_mut(chain).sync.table = crate::house::shell::Table::Unread;
                    self.desk.tr.push(Step::Refresh, crate::house::mark::FEATURE, "这一席还没就绪,不读".into());
                }
                crate::house::sync::Endpoints::Unset => {
                    if !quiet {
                        crate::house::sync::unconfigured(&mut self.desk.sh, chain);
                    } else {
                        self.desk.sh.on_mut(chain).sync = crate::house::shell::Sync { configured: false, table: crate::house::shell::Table::Unset, ..Default::default() };
                    }
                    self.desk.tr.push(Step::Refresh, crate::house::mark::FEATURE, format!("链 {chain} 未配置端点"));
                }
                crate::house::sync::Endpoints::Unreadable(n, detail) => {
                    if quiet {
                        self.desk.sh.on_mut(chain).sync = crate::house::shell::Sync { configured: false, table: crate::house::shell::Table::Unreadable, ..Default::default() };
                    } else {
                        crate::house::sync::unreadable(&mut self.desk.sh, chain, &n, &detail);
                    }
                    self.desk.tr.push(Step::Refresh, crate::house::mark::FEATURE, format!("设置读不成:{n}"));
                }
                crate::house::sync::Endpoints::Bad(e) => {
                    let n = e.name().to_string();
                    if !quiet {
                        self.desk.sh.toast(crate::house::sync::fault_toast_on(&e, &name));
                    }
                    self.desk.tr.push(Step::Refresh, crate::house::mark::FEATURE, format!("端点表不认:{n}"));
                }
                crate::house::sync::Endpoints::Ready(t) => {
                    crate::house::sync::mark_configured(&mut self.desk.sh, chain, t.len());
                    legs.push(t);
                }
            }
        }
        if let Some(only) = self.desk.reads_only {
            legs.retain(|t| t.on == only);
        }
        if legs.is_empty() {
            return;
        }
        let reading = self.desk.reading.lock().map(|r| r.clone()).unwrap_or_default();
        let me = addr.to_ascii_lowercase();
        let joining = self.house_in_flight(Kind::Sync) && self.desk.trip.is_some() && self.desk.trip_me == me;
        if self.house_in_flight(Kind::Sync) && (!joining || legs.iter().any(|t| reading.iter().any(|(k, c)| *k == me && *c == t.on))) {
            self.desk.refresh_again = Some(match self.desk.refresh_again.take() {
                None => (cause, only.clone()),
                Some((c, o)) if c == cause && o == only => (c, o),
                Some(_) => (crate::house::refresh::Cause::Key, None),
            });
            if !joining {
                return;
            }
        }
        legs.retain(|t| !reading.iter().any(|(k, c)| *k == me && *c == t.on));
        if legs.is_empty() {
            self.desk.tr.push(Step::Refresh, crate::house::mark::FEATURE, "各链都还在读".into());
            return;
        }
        let mut trip = Vec::new();
        let many = self.desk.sh.on.iter().filter(|o| !wallets.contains(&o.chain)).count() > 1;
        self.desk.refresh_cause = None;
        for t in legs {
            let wallet = wallets.contains(&t.on);
            let plan = crate::house::refresh::plan(&self.desk.session, &data, &addr, self.desk.seat(), cause, only.clone(), self.desk.pace_now(), crate::house::Ticket::standing()).ok().map(|mut p| {
                p.left = many && !wallet;
                p.wallet = wallet;
                p
            });
            let prior = plan.as_ref().and_then(|_| self.desk.sh.book_on(t.on).cloned().filter(|b| crate::house::book::same_book(b, &addr, t.on)));
            if !wallet && self.desk.refresh_cause.is_none() {
                self.desk.refresh_cause = plan.as_ref().map(|p| (p.cause, p.only.clone()));
            }
            let name = self.house_chain_named(t.on);
            trip.push(crate::house::refresh::Leg { table: t, refresh: plan.map(|p| (p, prior)), name });
        }
        if joining {
            if let Ok(mut m) = self.desk.trip_more.lock() {
                m.extend(trip);
            }
            self.desk.sync_done_at = None;
            self.desk.tr.push(Step::Refresh, crate::house::mark::FEATURE, "并进在读的那一趟".into());
            return;
        }
        self.desk.trip = Some(crate::house::refresh::Trip::begun(self.desk.pace_now()));
        self.desk.trip_me = me;
        if self.sync_start(trip) {
            self.desk.sync_done_at = None;
        } else {
            self.desk.trip = None;
        }
        self.desk.tr.push(Step::Refresh, crate::house::mark::FEATURE, "起了一趟后台读".into());
    }

    pub(crate) fn doing_word(&self, lang: crate::house::i18n::Lang, kind: Kind) -> String {
        crate::house::i18n::get(lang, self.desk.flying(kind).map_or_else(|| kind.doing(false, false), |f| f.word)).0
    }

    pub(crate) fn chain_reading(&self) -> bool {
        self.house_in_flight(Kind::Sync) || CHAIN_READS.iter().any(|k| self.tasks.in_flight(*k) && !self.house_acting(*k))
    }

    pub(crate) fn rail_say(&self, doing: &[Kind], syncing: bool, status: bool, wall: u64) -> crate::house::sync::Say {
        let d = &self.desk.sh;
        let sync = d.sync();
        let failed = d.failed_any();
        let say = crate::house::sync::say(sync.table, doing, syncing || self.desk.trip_tail, failed.is_some() || status, sync.read_at, wall);
        match (say, failed) {
            (crate::house::sync::Say::Failed, Some((chain, _))) if d.on.len() > 1 => crate::house::sync::Say::FailedOn(self.house_chain_named(chain)),
            (crate::house::sync::Say::ReadAt { .. }, _) if self.desk.sync_said_at.is_some_and(|at| wall.saturating_sub(at) < crate::house::refresh::SYNC_SAID_SECS) => crate::house::sync::Say::Done,
            (s, _) => s,
        }
    }

    pub(crate) fn trip_settled(&mut self, wall: u64) {
        if !self.desk.trip_tail || self.desk.trip.is_some() || self.house_in_flight(Kind::Sync) || !self.desk.reshow_owed.is_empty() || PAGE_READS.iter().any(|k| self.page_in_flight(*k)) {
            return;
        }
        self.desk.trip_tail = false;
        if std::mem::take(&mut self.desk.sync_asked) {
            self.desk.sync_said_at = Some(wall);
        }
    }

    pub(crate) fn skeleton_due(&self, kind: Kind, rows: usize) -> bool {
        let read = match kind {
            Kind::Home => self.desk.sh.seller.home.is_some(),
            Kind::BHome => self.desk.sh.buyer_home.as_ref().is_some_and(|h| h.active.is_some()),
            _ => false,
        };
        rows == 0 && !read && self.page_in_flight(kind)
    }

    pub(crate) fn load_books(&mut self) {
        let (data, addr) = (self.desk.data.clone(), self.desk.addr.clone());
        let chains = crate::house::sync::chains_of(&data, &addr, crate::house::sync::ALL);
        self.desk.sh.chains_are(&chains);
        for chain in chains {
            self.desk.sh.on_mut(chain).book = if self.unlocked() { crate::house::book::load(&data, &addr, chain) } else { None };
        }
    }

    pub(crate) fn house_chain_named(&self, chain: u64) -> String {
        crate::house::coin::chain_name(chain, self.settings.chain(chain).and_then(|c| c.name.as_deref()))
    }

    fn sync_start(&mut self, trip: Vec<crate::house::refresh::Leg>) -> bool {
        let (reading, me) = (self.desk.reading.clone(), self.desk.addr.to_ascii_lowercase());
        let within = crate::house::refresh::trip_within();
        let more = self.desk.trip_more.clone();
        if let Ok(mut m) = more.lock() {
            m.clear();
        }
        self.house_spawn(Kind::Sync, Site::Page, false, move |t| {
            crate::house::refresh::trip(trip, within, reading, me, more, &|| t.live(), |chain, name, tick, failed, late| {
                crate::task::land_part(Done::House(Box::new(Landed::SyncOn(chain, name, tick.map(Box::new), failed, late))));
            });
            Landed::Sync(None, None)
        })
    }


    pub(crate) fn entered(&mut self) {
        let book = self.desk.sh.book().filter(|b| b.key.eq_ignore_ascii_case(&self.desk.addr));
        if self.unlocked() && !self.house_in_flight(Kind::Sync) && crate::house::refresh::aged(book, self.desk.pace_now()) {
            self.refresh_for(crate::house::refresh::Cause::Page, None);
        }
    }

    pub(crate) fn reshow(&mut self) {
        self.reshow_only(&PAGE_READS);
    }

    pub(crate) fn reread_home_after_setting(&mut self) {
        let kind = if self.desk.seat() == Seat::Buyer { Kind::BHome } else { Kind::Home };
        if self.page_in_flight(kind) {
            if !self.desk.reshow_owed.contains(&kind) {
                self.desk.reshow_owed.push(kind);
            }
            return;
        }
        if kind == Kind::BHome {
            self.spawn_bhome();
        } else {
            self.spawn_home();
        }
    }

    fn reshow_only(&mut self, kinds: &[Kind]) {
        self.desk.probes.clear();
        if !self.unlocked() || self.desk.addr.is_empty() || self.desk.data.is_empty() {
            self.desk.reshow_owed.clear();
            return;
        }
        let owed: Vec<Kind> = kinds.iter().copied().filter(|k| self.page_in_flight(*k)).collect();
        let due = |k: Kind| kinds.contains(&k) && !owed.contains(&k);
        self.desk.reshow_owed = owed.clone();
        self.quietly(|sh| {
            match sh.desk.seat() {
                Seat::Seller => {
                    if due(Kind::Home) {
                        sh.spawn_home();
                    }
                    if due(Kind::Orders) {
                        sh.orders_load_as(sh.desk.reshow_open);
                        if sh.desk.sh.seller.goods.is_some() {
                            sh.duty(Duty::Sweep);
                        }
                    }
                    if due(Kind::Wallet) && sh.desk.sh.wallet.is_some() {
                        sh.reread_wallet();
                    }
                }
                Seat::Buyer => {
                    if due(Kind::BHome) {
                        sh.spawn_bhome();
                    }
                    if due(Kind::Bo) {
                        let shown = sh.desk.shown();
                        let reread = sh.desk.reshow_open;
                        let sweep = std::mem::take(&mut sh.desk.bo_sweep_due);
                        let went = sh.spawn_bo_at(Site::Page, false, move |s, data, me, mut cur| {
                            let b = crate::house::refresh::draw(&shown, || crate::house::buyer_orders::BOrders::load(s, data, me));
                            if !cur.fresh_for(me) {
                                return b;
                            }
                            let before = cur.open_follow();
                            cur.take_readings(b);
                            let (whole, shape) = (cur.read_whole(), cur.open_follow());
                            if cur.follow.moved(whole, before, shape, reread) {
                                cur.reopen(data, me);
                            } else {
                                cur.readvance(data, me);
                            }
                            if sweep {
                                cur.sweep_read(data, me);
                            }
                            cur
                        });
                        sh.desk.bo_sweep_due |= sweep && !went;
                    }
                    if due(Kind::Wallet) {
                        sh.reread_wallet();
                    }
                }
            }
            if due(Kind::Export) && sh.desk.sh.seller.page() == Some(Page::Export) {
                let shown = sh.desk.shown();
                sh.spawn_export_at(Site::Page, false, move |s, data, me, mut cur, _| {
                    crate::house::refresh::draw(&shown, || cur.reload(s, data, me));
                    cur
                });
            }
        });
        let book = self.desk.sh.book().cloned();
        let books: Vec<(u64, Option<crate::house::book::Book>)> = self.desk.sh.on.iter().map(|o| (o.chain, o.book.clone())).collect();
        if let Some(s) = self.desk.sh.seller.settings.as_mut() {
            s.from_book(book.as_ref());
            s.from_books(&books);
        }
    }

    pub(crate) fn quietly<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let was = std::mem::replace(&mut self.desk.quiet, true);
        let r = f(self);
        self.desk.quiet = was;
        r
    }

    pub(crate) fn duty(&mut self, d: Duty) {
        if self.desk.one_act {
            return;
        }
        if self.duty_waits(d) {
            if !self.desk.owed.contains(&d) {
                self.desk.owed.push(d);
                self.desk.tr.push(d.step(), crate::house::mark::FEATURE, "槽忙,欠着,槽空即起".into());
            }
            return;
        }
        self.duty_start(d);
    }

    pub(crate) fn sweep_due(&self) -> bool {
        let now = self.desk.now();
        now >= self.desk.swept_at.saturating_add(eravon_cli::deskops::relist::SINCE_SWEEP) && crate::house::seller::relist::sweep_wanted(&self.desk.data, &self.desk.addr)
    }


    fn duty_waits(&self, d: Duty) -> bool {
        match d {
            Duty::Backstop => self.page_in_flight(Kind::Orders) || (self.covered() && self.unlocked()),
            Duty::Sweep => self.house_in_flight(Kind::Goods),
        }
    }

    fn duty_start(&mut self, d: Duty) {
        match d {
            Duty::Backstop => self.orders_backstop(),
            Duty::Sweep => {
                let now = self.desk.now();
                let views = self.chain_views().into_iter().filter_map(|(c, _, v)| v.map(|v| (c, v))).collect::<Vec<_>>();
                self.quietly(|sh| sh.spawn_goods(move |gd, data, addr, field, signer| {
                    gd.sweep(data, addr, field, now, signer, &views);
                    gd.updates_reread(data, addr);
                }));
            }
        }
    }

    pub(crate) fn pay_owed(&mut self) {
        if self.desk.owed.is_empty() {
            return;
        }
        for d in std::mem::take(&mut self.desk.owed) {
            if self.duty_waits(d) {
                self.desk.owed.push(d);
            } else {
                self.duty_start(d);
            }
        }
    }

    pub(crate) fn go_page_now(&mut self, p: Option<Page>) -> bool {
        use crate::house::action::Action as Step;
        if p.is_some() && p != Some(Page::Settings) && p != Some(Page::PayLink) && self.desk.addr.is_empty() {
            self.refresh_addr();
            if self.desk.addr.is_empty() {
                let why = crate::house::shell::current_key(&self.desk.data, self.desk.seat()).err().unwrap_or_default();
                self.desk.sh.toast(Toast { tone: Tone::Bad, head: crate::house::i18n::t(crate::house::i18n::Key::ErrNoKey), next: String::new(), detail: Some(why) });
                return false;
            }
        }
        let was = self.desk.sh.seller.page();
        if !self.desk.sh.go(crate::house::seller::Leave::Page(p)) {
            return false;
        }
        self.desk.add_form = None;
        self.desk.rename = None;
        self.desk.confirm_remove = false;
        self.desk.book_form = None;
        self.desk.book_bad = None;
        self.desk.goto = Some(p);
        if matches!(p, None | Some(Page::Alerts | Page::Orders | Page::Wallet | Page::Export)) {
            self.entered();
        }
        let seat = self.desk.seat();
        match p {
            Some(Page::PayLink) => {
                let addr = self.desk.addr.clone();
                if !crate::house::paylink::stays(was, self.desk.sh.paylink.as_ref(), &addr) {
                    self.desk.sh.paylink = Some(crate::house::paylink::PayLink::open(&self.desk.sh.seller.field.home, &self.desk.data, &addr));
                }
                self.desk.tr.push(Step::Page, crate::house::mark::FEATURE_P1, crate::house::seam::PAGE_PAYLINK.into());
            }
            Some(Page::Orders) if seat == Seat::Buyer => {
                self.load_bo();
                self.desk.tr.push(Step::Page, crate::house::mark::FEATURE_P5, crate::house::seam::PAGE_ORDERS.into());
            }
            Some(Page::Cands) => {
                let tab = self.desk.sh.seller.cands.as_ref().map_or(eravon_cands::table::Side::Judge, |c| c.tab);
                let (data, addr) = (self.desk.data.clone(), self.desk.addr.clone());
                crate::house::seller::Cands::entered(&mut self.desk.sh.seller.cands, &addr);
                if self.desk.sh.seller.cands.is_none() {
                    let (d, a, f, now) = (data.clone(), addr.clone(), self.desk.sh.seller.field.clone(), self.desk.now());
                    let shown = self.desk.shown();
                    self.house_spawn(Kind::CandsLocal, Site::Page, Ask::Read, move |_| Landed::Cands(Box::new(crate::house::merge::Pass::new(None, crate::house::seller::Cands::kept(&d, &a, &f, now, tab, &shown), true))));
                }
                self.load_cands(tab);
                self.desk.tr.push(Step::Page, eravon_cands::mark::FEATURE, crate::house::seam::PAGE_CANDS.into());
            }
            Some(Page::Settings) => {
                self.open_settings();
                self.desk.tr.push(Step::Page, eravon_literals::trace::Feature::S9, crate::house::seam::PAGE_SETTINGS.into());
            }
            Some(Page::Goods) => {
                let (data, addr, field) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.sh.seller.field.clone());
                crate::house::seller::Goods::entered(&mut self.desk.sh.seller.goods, &addr);
                if self.desk.sh.seller.goods.is_none() {
                    let (d, a) = (data.clone(), addr.clone());
                    self.house_spawn(Kind::Goods, Site::Page, Ask::Read, move |_| Landed::Goods(Box::new(crate::house::merge::Pass::new(None, crate::house::seller::Goods::local(&d, &a), true))));
                }
                if !self.house_in_flight(Kind::Goods) {
                    let from = self.desk.sh.seller.goods.clone();
                    let signer = eravon_goods::sign::Signer::of(Some(&self.desk.session), &self.desk.addr);
                    let now = self.desk.now();
                    let views = self.chain_views().into_iter().filter_map(|(c, _, v)| v.map(|v| (c, v))).collect::<Vec<_>>();
                    self.house_spawn(Kind::Goods, Site::Page, Ask::Asked, move |t| {
                        let t = *t;
                        let mut g = from.clone().unwrap_or_else(|| crate::house::seller::Goods::local(&data, &addr));
                        g.said = None;
                        let bound = signer.bound(std::sync::Arc::new(move || t.live()));
                        g.sweep(&data, &addr, &field, now, &bound, &views);
                        g.updates_reread(&data, &addr);
                        let rereads = g.bundle.is_some();
                        g.bundle_refresh(&data, &addr, &field, now, &bound);
                        Landed::Goods(Box::new(crate::house::merge::Pass::new(from, g, !rereads)))
                    });
                }
                self.desk.tr.push(Step::Page, eravon_goods::mark::FEATURE, crate::house::seam::PAGE_GOODS.into());
            }
            Some(Page::Orders) => {
                self.orders_load();
                self.desk.tr.push(Step::Page, eravon_watch::mark::FEATURE, crate::house::seam::PAGE_ORDERS.into());
            }
            Some(Page::Wallet) => {
                if seat == Seat::Seller {
                    self.open_pay();
                }
                self.load_wallet();
                self.desk.tr.push(Step::Page, eravon_wallet::mark::FEATURE, crate::house::seam::PAGE_WALLET.into());
            }
            Some(Page::Addrbook) => {
                self.load_book();
                self.desk.tr.push(Step::Page, eravon_literals::trace::Feature::H6, crate::house::seam::PAGE_ADDRBOOK.into());
            }
            Some(Page::Export) => {
                self.load_export();
                self.desk.tr.push(Step::Page, eravon_export::mark::FEATURE, crate::house::seam::PAGE_EXPORT.into());
            }
            Some(Page::Queue) => {
                let (data, me) = (self.desk.data.clone(), self.desk.addr.clone());
                let direct = Some(crate::house::queue::direct_of(&self.desk.session, &me));
                let orders = (!data.is_empty() && !me.is_empty()).then(|| crate::house::queue::orders_of(&data, &me));
                self.desk.sh.queue = Some(crate::house::queue::View { direct, orders, open_direct: None, said: None });
                self.desk.tr.push(Step::Page, crate::house::mark::FEATURE, crate::house::seam::PAGE_QUEUE.into());
            }
            Some(Page::Alerts) | None if seat == Seat::Buyer => {
                self.spawn_bhome();
                self.desk.tr.push(Step::Page, crate::house::mark::FEATURE_P8, if p.is_some() { crate::house::seam::PAGE_ALERTS } else { crate::house::seam::PAGE_HOME }.into());
            }
            Some(Page::Alerts) => {
                self.spawn_home();
                self.desk.tr.push(Step::Page, eravon_home::mark::FEATURE, crate::house::seam::PAGE_ALERTS.into());
            }
            None => {
                if seat == Seat::Seller {
                    self.spawn_home();
                }
            }
        }
        self.desk.flush();
        true
    }

    fn born_unplaced(&self) -> bool {
        self.desk.wizard_up.is_some() && !self.desk.wiz_chain_done
    }


    pub(crate) fn landing_now(&self) -> Result<eravon_vault::onboard::Landing, (&'static str, String)> {
        let data = if self.desk.data.is_empty() { crate::house::data().unwrap_or_default() } else { self.desk.data.clone() };
        let was = Some(self.desk.addr.as_str()).filter(|a| !a.is_empty());
        eravon_cli::home::landing_of(&data, was, self.desk.new_chain, self.desk.new_test)
    }

    pub(crate) fn land_before_birth(&mut self) {
        self.desk.new_landing = self.landing_now().ok();
    }

    pub(crate) fn key_born(&mut self, row: &crate::identity::Row) {
        use crate::house::action::Action as Step;
        let data = if self.desk.data.is_empty() { crate::house::data().unwrap_or_default() } else { self.desk.data.clone() };
        if data.is_empty() {
            return;
        }
        let here = eravon_vault::vault::role_of(self.desk.seat().store());
        let Some(me) = row.address(here).or_else(|| row.seats().into_iter().find_map(|r| row.address(r))).map(|a| a.hex()) else { return };
        if self.born_unplaced() {
            self.desk.new_landing = None;
            match crate::house::first::land_unplaced(&data, &me, self.desk.now()) {
                Ok(()) => self.desk.tr.push(Step::Seat, eravon_vault::mark::FEATURE, "添钥出生 · 网络未选,不落链".into()),
                Err(s) => {
                    self.desk.tr.push(Step::Seat, eravon_vault::mark::FEATURE, format!("添钥出生没成 · {}", s.name));
                    self.desk.sh.toast(Toast { tone: Tone::Bad, head: s.detail.clone(), next: String::new(), detail: Some(s.name.clone()) });
                }
            }
            return;
        }
        let landing = self.desk.new_landing.take().unwrap_or(eravon_vault::onboard::Landing { ground: eravon_vault::chains::Ground::Factory, testing: false, custom: None, defaults: true });
        let landing = eravon_vault::onboard::Landing { defaults: self.desk.wizard_up.is_none(), ..landing };
        self.desk.new_chain = None;
        self.desk.new_test = None;
        let born = crate::house::first::land_key(&data, &me, landing, self.desk.now());
        match born {
            Ok(n) => {
                if self.settings_written() {
                    self.endpoints_landed();
                }
                self.desk.tr.push(Step::Seat, eravon_vault::mark::FEATURE, format!("添钥出生 · {n}"));
            }
            Err(s) => {
                self.desk.tr.push(Step::Seat, eravon_vault::mark::FEATURE, format!("添钥出生没成 · {}", s.name));
                self.desk.sh.toast(Toast { tone: Tone::Bad, head: s.detail.clone(), next: String::new(), detail: Some(s.name.clone()) });
            }
        }
    }

    pub(crate) fn seat_follow(&mut self) {
        use crate::house::action::Action as Step;
        let seat = crate::house::shell::Seat::of_store(eravon_vault::vault::seat_of(self.settings.role));
        let from = (self.desk.seat(), self.desk.sh.seller.page());
        if seat != from.0 {
            if !self.desk.sh.go(crate::house::seller::Leave::Seat(seat)) {
                self.desk.role_landed = None;
                if let crate::action::Applied::Trouble(f) = crate::action::apply(self, crate::action::Action::SwitchRole { to: eravon_vault::vault::role_of(from.0.store()) }) {
                    self.desk.tr.push(Step::Seat, crate::house::mark::FEATURE, format!("{} · {}", f.said(), f.tail()));
                }
                self.desk.goto = Some(self.desk.sh.seller.page());
                self.desk.flush();
                return;
            }
        }
        self.refresh_addr();
        crate::house::exec::first::role_landed(self);
        if let Some(p) = self.desk.goto_landed.take() {
            if self.desk.seat() == crate::house::shell::Seat::Buyer {
                self.desk.goto = Some(Some(p));
            }
        }
        if self.desk.sh.seller.page() == Some(Page::Settings) {
            self.open_settings();
        }
        let label = crate::house::i18n::get_named(crate::lang::lang(), &format!("seat.{}", seat.name())).0;
        self.desk.tr.push(Step::Seat, crate::house::mark::FEATURE, label);
        if self.unlocked() && self.seat_unready() {
            self.desk.wizard_due = true;
            self.desk.tr.push(Step::First, crate::house::mark::FEATURE, "这一席还没就绪".into());
        }
        self.desk.flush();
    }

    pub(crate) fn unlock_house(&mut self) {
        use crate::house::action::Action as Step;
        if self.desk.data.is_empty() {
            self.desk.data = crate::house::data().unwrap_or_default();
            self.desk.session = eravon_vault::session::Session::locked(&self.desk.data);
        }
        let _ = self.desk.session.opened();
        let data = self.desk.data.clone();
        crate::notifier::clear_stale(std::path::Path::new(&data));
        self.desk.sh.adopt(&data);
        self.moved();
        self.take_addr();
        self.desk.sh.last_input = wall_now();
        let seat = self.desk.seat();
        self.home_landed();
        self.load_books();
        self.refresh_for(crate::house::refresh::Cause::Unlock, None);
        self.reshow();
        if seat == Seat::Seller && !self.desk.addr.is_empty() {
            self.duty(Duty::Backstop);
            self.desk.tr.push(Step::OrderScan, eravon_watch::mark::FEATURE, "解锁后补扫".into());
            self.spawn_home();
        }
        if self.desk.sh.seller.goods.is_some() {
            self.duty(Duty::Sweep);
        }
        if seat == Seat::Buyer && self.desk.sh.buyer_orders.as_ref().is_some_and(|b| b.rows.as_ref().is_none_or(|r| r.is_err())) {
            self.desk.sh.buyer_orders = None;
        }
        if seat == Seat::Buyer && crate::house::buyer_home::resumes(self.desk.sh.home_asked || self.desk.sh.stash.bhome, self.desk.sh.buyer_home.is_some()) {
            self.desk.sh.home_asked = false;
            self.spawn_bhome();
        }
        let stash = std::mem::take(&mut self.desk.sh.stash);
        if stash.bo.is_some() && seat == Seat::Buyer {
            self.load_bo();
        }
        if stash.wallet {
            self.load_wallet();
        }
        if stash.addrbook && self.desk.sh.seller.page() == Some(Page::Addrbook) {
            self.load_book();
        }
        if stash.export.is_some() {
            self.load_export();
        }
        if stash.cands.is_some() && self.desk.sh.seller.page() == Some(Page::Cands) {
            self.go_page_now(Some(Page::Cands));
        }
        self.post_listen();
        if let Some(at) = crate::house::post::page::unlocked() {
            self.desk.post.lock = Some((at, crate::house::post::clock(self.desk.clock)));
        }
        self.desk.flush();
    }

    pub(crate) fn post_listen(&mut self) {
        if self.desk.one_act || self.desk.post_listener.is_some() || crate::house::post::ops::set_of(&self.desk.data).is_none() {
            return;
        }
        crate::house::post::facts::forget_picks();
        let Ok(fork) = self.desk.session.fork() else { return };
        let fixed = self.desk.clock;
        self.desk.post_listener = crate::house::post::listen::Listener::start(fork, self.desk.data.clone(), std::sync::Arc::new(move || crate::house::post::clock(fixed)));
    }

    pub(crate) fn post_tick(&mut self, open: bool) {
        let g = crate::house::post::listen::generation();
        if !open || self.desk.one_act || self.desk.post_listener.is_none() || self.desk.post.inbox_gen == Some(g) || self.house_in_flight(Kind::Post) {
            return;
        }
        let before = self.desk.post.inbox.as_ref().and_then(|r| r.as_ref().ok()).map(|(n, _)| *n);
        self.desk.post.inbox_gen = Some(g);
        self.desk.post.inbox_before = before;
        let quiet = vec![(crate::house::post::page::QUIET.to_string(), "true".to_string())];
        let _ = crate::house::exec::run(self, &crate::house::act::Act { step: crate::house::action::Action::MsgInbox, args: quiet });
        crate::house::post::page::after_write(self);
    }

    pub(crate) fn post_relisten(&mut self) {
        self.post_unlisten();
        self.post_listen();
    }

    pub(crate) fn post_unlisten(&mut self) {
        if let Some(mut l) = self.desk.post_listener.take() {
            l.stop();
        }
    }

    pub(crate) fn lock_house(&mut self) {
        use crate::house::action::Action as Step;
        self.post_unlisten();
        crate::cli_port::locking(self);
        crate::house::post::page::locked(crate::house::post::clock(self.desk.clock));
        self.desk.post = crate::house::post::page::Page::default();
        self.desk.web = None;
        self.desk.session.lock();
        self.moved();
        self.desk.sh.lock_reads();
        self.desk.drop_typed();
        self.desk.probes.clear();
        self.desk.missed_at = None;
        self.desk.chased.clear();
        self.desk.period_at = None;
        eravon_chain::read::forget_checked();
        crate::house::audits::renew();
        if let Some(c) = self.desk.pay_cancel.take() {
            c.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        let word = crate::house::i18n::t(crate::house::i18n::Key::PinLockedTitle);
        self.desk.tr.push(Step::Lock, crate::house::mark::FEATURE, word);
        self.desk.flush();
    }

    fn period_draw(&mut self) -> bool {
        if self.desk.addr.is_empty() || !self.unlocked() {
            return true;
        }
        if self.desk.seat() == Seat::Buyer {
            if self.page_in_flight(Kind::Bo) {
                return false;
            }
            self.spawn_bo_at(Site::Page, false, |s, data, me, mut cur| {
                cur.draw_due(s, data, me);
                cur
            });
            return true;
        }
        if self.desk.seat() != Seat::Seller {
            return true;
        }
        if self.page_in_flight(Kind::Orders) {
            return false;
        }
        let (data, addr) = (self.desk.data.clone(), self.desk.addr.clone());
        let key = crate::house::orders::Key::of(&self.desk.session, &addr);
        let now = self.desk.now();
        let sweep = self.sweep_due();
        let was = self.desk.swept_at;
        if sweep {
            self.desk.swept_at = now;
        }
        let (signer, field) = (eravon_goods::sign::Signer::of(Some(&self.desk.session), &addr), self.desk.sh.seller.field.clone());
        let went = self.spawn_orders(Site::Page, false, move |mut cur, t| {
            let key = key.bound(t);
            let tt = *t;
            let signer = signer.bound(std::sync::Arc::new(move || tt.live()));
            if let Some(s) = crate::house::orders::draw_round(&data, &addr, now, &key, &cur) {
                cur.said = Some(s);
            }
            if let Some(s) = crate::house::orders::period_round(&data, &addr, now, &key, &cur) {
                cur.said = Some(s);
                if cur.fresh_for(&addr) && cur.table.is_some() {
                    cur.list_table(&data, &addr);
                }
            }
            if sweep && let Some(s) = crate::house::seller::relist::period(&data, &addr, now, &field, &signer, &key, sweep) {
                cur.said = Some(s);
            }
            cur
        });
        if sweep {
            if went {
                self.desk.sweep_flying = true;
            } else {
                self.desk.swept_at = was;
            }
        }
        went
    }

    pub(crate) fn relist_turn(&mut self) {
        if self.desk.sweep_flying && !self.page_in_flight(Kind::Orders) {
            self.desk.sweep_flying = false;
        }
        let open = self.desk.sh.seller.goods.as_ref().is_some_and(|g| g.updates.is_some());
        match relist_turn_of(self.desk.relist_owed, open, self.desk.sweep_flying, self.sweep_due(), self.page_in_flight(Kind::Orders), self.page_in_flight(Kind::Goods)) {
            RelistTurn::Idle => self.desk.relist_owed = false,
            RelistTurn::Wait => {}
            RelistTurn::Sweep => self.period_now(),
            RelistTurn::Ask => {
                let key = crate::house::orders::Key::of(&self.desk.session, &self.goods_key());
                if self.spawn_goods_at(Site::Sheet("relist"), move |gd, data, addr, _field, _signer| gd.updates_after_sweep(data, addr, &key)) {
                    self.desk.relist_owed = false;
                }
            }
        }
    }

    pub fn house_wake_in(&self) -> Option<std::time::Duration> {
        if self.desk.data.is_empty() || !self.unlocked() {
            return None;
        }
        let now = self.desk.pace_now();
        let left = |last: Option<u64>, every: u64| -> Option<u64> {
            let t = last.filter(|_| every > 0)?;
            Some(if now < t { 0 } else { t.saturating_add(every).saturating_sub(now) })
        };
        let period = left(self.desk.sh.refresh_at, self.desk.sh.refresh_every);
        let round = left(self.desk.period_at, self.desk.sh.refresh_every);
        let missed = (!self.desk.misses().is_empty()).then(|| left(self.desk.missed_at, eravon_literals::constants::READ_REFRESH_SECS).unwrap_or(0));
        let door = crate::house::approve::next_due(self).map(|t| t.saturating_sub(now));
        let watch = self.desk.watch.as_ref().filter(|_| self.desk.focused).map(|w| w.at.saturating_add(eravon_literals::constants::DETAIL_READ_SECS).saturating_sub(now));
        let said = said_left(self.desk.sync_said_at, crate::house::desk::wall_now());
        [period, round, missed, door, watch, said].into_iter().flatten().min().map(|s| std::time::Duration::from_secs(s.max(1)))
    }

    fn open_row(&self) -> Option<eravon_orders::table::Row> {
        match self.desk.seat() {
            Seat::Seller => {
                let o = self.desk.sh.seller.orders.as_ref()?;
                let i = o.sel.as_ref()?;
                o.table.as_ref()?.as_ref().ok()?.iter().find(|r| r.instance.eq_ignore_ascii_case(i)).cloned()
            }
            Seat::Buyer => {
                let b = self.desk.sh.buyer_orders.as_ref()?;
                let i = &b.open.as_ref()?.instance;
                b.rows.as_ref()?.as_ref().ok()?.iter().find(|r| r.row.instance.eq_ignore_ascii_case(i)).map(|r| r.row.clone())
            }
        }
    }

    pub(crate) fn names_fresh(&mut self) {
        let (round, me) = (self.desk.rows_gen, self.desk.addr.to_ascii_lowercase());
        if self.desk.cand_names.0 == round && self.desk.cand_names.1 == me {
            return;
        }
        let names = if me.is_empty() || self.desk.data.is_empty() { Vec::new() } else { eravon_goods::goods::names(&self.desk.data, &me).unwrap_or_default() };
        self.desk.cand_names = (round, me, names);
    }

    pub(crate) fn cand_label(&self, a: &str) -> String {
        crate::house::shown::order::label_of(&self.desk.cand_names.2, a, None)
    }

    fn open_said(&self) -> Option<String> {
        match self.desk.seat() {
            Seat::Seller => self.desk.sh.seller.orders.as_ref()?.said.as_ref().map(|s| s.detail.clone()),
            Seat::Buyer => self.desk.sh.buyer_orders.as_ref()?.said_here().map(|s| s.detail.clone()),
        }
    }

    pub(crate) fn watch_open(&mut self, now: u64) -> bool {
        let Some(r) = self.open_row() else {
            self.desk.watch = None;
            return false;
        };
        let word = crate::house::shown::order::state_say(&r, crate::lang::lang());
        let reading = self.house_in_flight(Kind::Sync) || self.page_in_flight(Kind::Orders) || self.page_in_flight(Kind::Bo);
        let mut said = self.open_said();
        let Some(w) = self.desk.watch.as_mut().filter(|w| w.instance.eq_ignore_ascii_case(&r.instance)) else {
            self.desk.watch = Some(crate::house::desk::Watch { instance: r.instance.clone(), word, at: now, asked: false, said });
            return false;
        };
        let mut told = false;
        let mut stale = false;
        if w.word != word {
            let from_reading = w.word == crate::house::i18n::order_word(crate::lang::lang(), eravon_orders::status::Word::Reading);
            w.word = word.clone();
            told = std::mem::take(&mut w.asked) && !from_reading;
            stale = said.is_some() && said == w.said;
        } else if w.asked && !reading {
            w.asked = false;
        }
        if stale {
            said = None;
        }
        w.said = said;
        if stale {
            match self.desk.seat() {
                Seat::Seller => {
                    if let Some(o) = self.desk.sh.seller.orders.as_mut() {
                        o.said = None;
                    }
                }
                Seat::Buyer => {
                    if let Some(b) = self.desk.sh.buyer_orders.as_mut() {
                        b.said = None;
                    }
                }
            }
        }
        if told {
            self.desk.sh.toast(Toast { tone: Tone::Note, head: crate::house::i18n::filln(crate::house::i18n::Key::OrdersNowState, &[&word]), next: String::new(), detail: None });
        }
        let since = self.desk.watch.as_ref().map_or(0, |w| now.saturating_sub(w.at));
        if !watch_due(eravon_orders::table::done(&r), self.desk.focused, self.unlocked(), reading, since) {
            return false;
        }
        let Some(w) = self.desk.watch.as_mut() else { return false };
        w.at = now;
        w.asked = true;
        if self.watch_round(&r.instance) {
            return true;
        }
        self.desk.watch_read = true;
        self.refresh_for(crate::house::refresh::Cause::Landed, Some(r.instance));
        true
    }

    pub fn house_tick(&mut self) {
        if self.desk.data.is_empty() || self.swapping {
            return;
        }
        let now = self.desk.pace_now();
        self.names_fresh();
        self.watch_open(now);
        for u in crate::house::openurl::drain() {
            self.take_url(&u);
        }
        let open = self.unlocked();
        self.post_tick(open);
        if open && !self.covered() && !self.house_in_flight(Kind::Sync) && crate::house::refresh::due(self.desk.sh.refresh_at, self.desk.pace_now(), self.desk.sh.refresh_every) {
            self.reads_for(crate::house::refresh::Cause::Period, None);
        }
        self.period_turn();
        if open && !self.house_in_flight(Kind::Sync) && (self.desk.missed_at.is_none() || crate::house::refresh::due(self.desk.missed_at, self.desk.pace_now(), eravon_literals::constants::READ_REFRESH_SECS)) {
            let new = self.desk.misses();
            if !new.is_empty() {
                self.desk.probes.clear();
                self.desk.chased.extend(new);
                self.desk.missed_at = Some(self.desk.pace_now());
                self.refresh_for(crate::house::refresh::Cause::Page, None);
            }
        }
        self.pay_owed();
        if open {
            self.relist_turn();
            self.loading_turn();
        }
        self.rotate_list_due();
        if open && self.page_stale() {
            self.reenter_shown();
        }
        if !self.desk.reshow_owed.is_empty() && !self.desk.reshow_owed.iter().any(|k| self.page_in_flight(*k)) {
            let owed = std::mem::take(&mut self.desk.reshow_owed);
            self.reshow_only(&owed);
        }
        if open && self.desk.trip.as_mut().is_some_and(|t| t.take_due()) {
            self.reshow();
        }
        let wall = crate::house::desk::wall_now();
        self.trip_settled(wall);
        if self.desk.sync_said_at.is_some_and(|at| wall >= at.saturating_add(crate::house::refresh::SYNC_SAID_SECS)) {
            self.desk.sync_said_at = None;
        }
        if !self.desk.pending_url.is_empty() && !self.house_in_flight(Kind::PayLink) && !self.page_in_flight(Kind::Bo) && !self.covered() && !crate::house::web::waits_for_a_person(self) {
            if let Some(u) = self.desk.pending_url.pop_front() {
                self.take_url(&u);
            }
        }
        self.remind();
    }

    pub(crate) fn rotate_list_due(&mut self) {
        let owed = matches!(self.desk.set_card, Some(crate::house::cards::SetCard::Rotate { .. })) && self.desk.sh.seller.settings.as_ref().is_some_and(|s| s.rotate.is_none());
        if !owed || !self.unlocked() || self.house_in_flight(Kind::Settings) {
            return;
        }
        let now = self.desk.now();
        self.spawn_settings_keyed(crate::house::action::Action::SetRotate, move |s, ses, data| s.rotate_list(data, ses, now));
    }

    pub fn house_busy(&self) -> bool {
        Kind::ALL.iter().any(|k| self.desk.flying(*k).is_some() && self.tasks.in_flight(*k)) || !self.desk.reshow_owed.is_empty() || self.desk.trip_tail || !self.desk.owed.is_empty() || self.desk.door_local.is_some()
    }

    pub fn page_opening(&self) -> bool {
        let f = |k: Kind| self.house_in_flight(k);
        match (self.desk.seat(), self.desk.sh.seller.page()) {
            (_, Some(Page::Settings)) => f(Kind::Settings) || f(Kind::Vault) || f(Kind::CliPath),
            (_, Some(Page::Export)) => f(Kind::Export),
            (_, Some(Page::Addrbook)) => f(Kind::Addrbook),
            (Seat::Seller, Some(Page::Cands)) => f(Kind::Cands),
            (Seat::Seller, Some(Page::Goods)) => f(Kind::Goods),
            (Seat::Seller, Some(Page::Orders)) => f(Kind::Orders),
            (Seat::Seller, None | Some(Page::Alerts)) => f(Kind::Home),
            (Seat::Buyer, Some(Page::PayLink)) => f(Kind::PayLink),
            (Seat::Buyer, Some(Page::Orders)) => f(Kind::Bo),
            (_, Some(Page::Wallet)) => f(Kind::Wallet),
            (Seat::Buyer, None | Some(Page::Alerts)) => f(Kind::BHome),
            _ => false,
        }
    }

    fn remind(&mut self) {
        if self.covered() || self.desk.remind.is_empty() || self.house_in_flight(Kind::Remind) {
            return;
        }
        let items = self.desk.take_remind();
        let title = crate::house::i18n::t(crate::house::i18n::Key::NavAlerts);
        let to = crate::notifier::notifier(std::path::Path::new(&self.desk.data));
        if !self.quietly(|sh| sh.house_spawn(Kind::Remind, Site::Page, true, move |_| {
            Landed::Remind(
                items
                    .into_iter()
                    .map(|r| {
                        let id = if r.title.is_some() { r.key.clone() } else { format!("{}:{}", r.owner, r.key) };
                        let e = crate::notifier::notify(&to, &id, r.title.as_deref().unwrap_or(&title), &r.say).err();
                        (r, e)
                    })
                    .collect(),
            )
        })) {
            self.desk.remind_unsent();
        }
    }

    pub(crate) fn house_landed(&mut self, kind: Kind, got: Landed, stale: bool, failed: Option<crate::fault::Fault>) {
        let fl = self.desk.flying(kind).unwrap_or(Flying { site: Site::Page, act: false, shown: false, word: kind.doing(false, false) });
        if !self.tasks.in_flight(kind) {
            self.desk.flying.retain(|(k, _)| *k != kind);
        }
        let failed = failed.map(|f| eravon_chain::fault::Fault::Execution(format!("{} · {}", f.said(), f.tail())));
        let Landed::For(slip, own) = got else { return crate::house::landed::land(self, kind, got, stale, fl, failed) };
        crate::house::landed::land(self, kind, (*own).clone(), stale, fl, failed);
        if !(stale && crate::cli_local::page_read(slip.asked())) {
            let r = crate::cli_local::brought(self, slip.asked(), &own);
            slip.hand(r);
        }
    }

    pub(crate) fn house_failed(&mut self, kind: Kind, f: &crate::fault::Fault) {
        if kind == Kind::Remind {
            self.desk.reminding.clear();
        }
        if !self.tasks.in_flight(kind) {
            self.desk.flying.retain(|(k, _)| *k != kind);
        }
        if kind == Kind::Settings && !self.tasks.in_flight(kind) {
            self.rekeying = false;
        }
        self.desk.sh.toast(Toast { tone: Tone::Bad, head: f.human().to_string(), next: f.next().to_string(), detail: Some(f.shown()) });
    }

    pub(crate) fn chains_moved(&mut self) {
        let data = self.desk.data.clone();
        if let Some(st) = self.desk.sh.seller.settings.as_mut() {
            st.chains_follow(&data);
        }
    }

    pub(crate) fn endpoints_landed(&mut self) {
        let touched = std::mem::take(&mut self.desk.nodes_touched);
        self.endpoints_landed_on(&touched);
    }

    pub(crate) fn endpoints_landed_on(&mut self, chains: &[u64]) {
        self.desk.nodes_touched.clear();
        let (data, addr) = (self.desk.data.clone(), self.desk.addr.clone());
        let all = crate::house::sync::chains_of(&data, &addr, crate::house::sync::ALL);
        let moved: Vec<u64> = if chains.is_empty() { all.clone() } else { chains.to_vec() };
        if chains.is_empty() {
            self.sync_forget();
        }
        for chain in moved.into_iter().filter(|c| all.contains(c)) {
            if !chains.is_empty() {
                self.sync_forget_on(Some(chain));
            }
            let ends = match crate::house::sync::table_on(&data, &addr, chain) {
                crate::house::sync::Endpoints::Ready(t) => crate::house::refresh::endpoints_of(&t),
                _ => String::new(),
            };
            if let Some(b) = self.desk.sh.on_mut(chain).book.as_mut() {
                b.void_provenance(&ends);
            }
        }
        self.refresh_for(crate::house::refresh::Cause::Endpoints, None);
    }

    pub(crate) fn land_stale(&mut self, kind: Kind, act: bool, said: Option<Said>) {
        let again = self.desk.retry.iter().position(|(k, _)| *k == kind).map(|i| self.desk.retry.remove(i).1);
        if !act {
            self.reenter_read(kind.page_of());
            return;
        }
        match said {
            Some(s) if s.tone == Tone::Ok => self.desk.sh.toast(Toast { tone: Tone::Ok, head: s.detail, next: String::new(), detail: None }),
            other => self.reenter_act(again, other),
        }
    }

    fn reenter_act(&mut self, again: Option<crate::house::act::Act>, said: Option<Said>) {
        match (again, said) {
            (Some(a), _) => crate::house::act::apply_said(self, a),
            (None, Some(s)) => self.desk.sh.toast(Toast { tone: s.tone, head: s.detail.clone(), next: crate::house::sync::next_of(&s), detail: Some(s.name) }),
            (None, None) => self.desk.sh.toast(Toast { tone: Tone::Bad, head: crate::house::i18n::t(crate::house::i18n::Key::ErrESTORESTALE), next: String::new(), detail: Some("E_STORE_STALE".to_string()) }),
        }
    }


    pub(crate) fn load_cands(&mut self, tab: eravon_cands::table::Side) {
        let (data, addr, field) = (self.desk.data.clone(), self.desk.addr.clone(), self.desk.sh.seller.field.clone());
        let now = self.desk.now();
        self.spawn_cands(Site::Page, Ask::Read, move |_| crate::house::seller::Cands::open(&data, &addr, &field, now, tab));
    }

    pub(crate) fn reenter_read(&mut self, kind: Kind) {
        let page = self.desk.sh.seller.page();
        match (kind, self.desk.seat(), page) {
            (Kind::Sync, ..) => self.refresh_for(crate::house::refresh::Cause::Key, None),
            (Kind::Orders, Seat::Seller, Some(Page::Orders)) => self.orders_load(),
            (Kind::Home, Seat::Seller, None | Some(Page::Alerts)) => self.spawn_home(),
            (Kind::BHome, Seat::Buyer, None | Some(Page::Alerts)) => self.spawn_bhome(),
            (Kind::Wallet, _, Some(Page::Wallet)) if self.desk.sh.wallet.is_some() => self.reread_wallet(),
            (Kind::Wallet, _, Some(Page::Wallet)) => self.load_wallet(),
            (Kind::Cands, Seat::Seller, Some(Page::Cands)) => self.load_cands(self.desk.sh.seller.cands.as_ref().map_or(eravon_cands::table::Side::Judge, |c| c.tab)),
            (Kind::Bo, Seat::Buyer, Some(Page::Orders)) => self.load_bo(),
            (Kind::Export, _, Some(Page::Export)) => self.load_export(),
            (Kind::Addrbook, _, Some(Page::Addrbook)) => self.load_book(),
            _ => {}
        }
    }

    pub(crate) fn site_done(&mut self, site: Site, ok: bool) {
        if !ok {
            return;
        }
        let d = &mut self.desk;
        match site {
            Site::Sheet("wallet-send") => {
                if let Some(w) = d.sh.wallet.as_mut() {
                    w.sheet = false;
                }
                d.wl_form = crate::house::desk::WlForm::default();
                d.wl_again.clear();
            }
            Site::Sheet(crate::house::swap::SWAP_SHEET) => {
                d.swap_form = None;
                if let Some(w) = d.sh.wallet.as_mut() {
                    w.quote = None;
                    w.swap_all = None;
                }
            }
            Site::Sheet(crate::house::wallet::VAULT_SEND) => {
                d.vault_adjust = None;
                if let Some(w) = d.sh.wallet.as_mut() {
                    w.vault_set = None;
                }
            }
            Site::Sheet("settle") => d.settle_form = None,
            Site::Sheet("bo-act") => {
                d.bo_sheet = None;
                d.bo_input.clear();
                d.bo_kit = None;
                d.bo_first.clear();
            }
            Site::Sheet("cands-add") => d.add_form = None,
            Site::Sheet("cands-rename") => d.rename = None,
            Site::Sheet("cands-remove") => d.confirm_remove = false,
            Site::Sheet("pl-payout") => d.pl_payout = None,
            _ => {}
        }
    }

}

pub(crate) fn origin_keeps(said: &mut Option<Said>) -> Option<Said> {
    said.clone()
}


fn said_left(at: Option<u64>, wall: u64) -> Option<u64> {
    at.map(|at| at.saturating_add(crate::house::refresh::SYNC_SAID_SECS)).filter(|end| *end > wall).map(|end| end - wall)
}

pub(crate) fn sync_done(ok: bool, at: u64) -> Option<u64> {
    ok.then_some(at)
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RelistTurn {
    Idle,
    Wait,
    Sweep,
    Ask,
}

pub(crate) fn relist_turn_of(owed: bool, open: bool, sweep_flying: bool, sweep_due: bool, orders_busy: bool, goods_busy: bool) -> RelistTurn {
    if !owed || !open {
        return RelistTurn::Idle;
    }
    if sweep_flying || (sweep_due && orders_busy) || (!sweep_due && goods_busy) {
        return RelistTurn::Wait;
    }
    if sweep_due {
        return RelistTurn::Sweep;
    }
    RelistTurn::Ask
}

#[cfg(test)]
mod seat_entered_tests {
    use crate::house::shell::Seat;

    #[test]
    fn a_key_changed_in_its_own_seat_opens_no_wizard_and_entering_a_seat_does() {
        assert!(!super::seat_entered(Some(Seat::Seller), Seat::Seller, true), "a rotation landing in the seat it was made in");
        assert!(super::seat_entered(Some(Seat::Buyer), Seat::Seller, true), "switching seat");
        assert!(super::seat_entered(None, Seat::Seller, false), "unlocking into a seat");
        assert!(super::seat_entered(Some(Seat::Seller), Seat::Seller, false), "another identity's key in the same seat");
    }
}

#[cfg(test)]
mod act_kinds_tests {
    use super::{Ask, Kind, Landed, Shell, Site};
    use crate::house::action::Action as Step;
    use std::sync::mpsc::{channel, Receiver};

    #[test]
    fn a_key_spins_while_its_own_action_runs_and_the_rail_says_what_it_does() {
        use eravon_ui::button::Phase;
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let (go, wait) = channel();
        sh.desk.acting = Some(Step::BoOpenCase);
        assert!(sh.house_spawn(Kind::Bo, Site::Sheet("bo-act"), Ask::Act, move |_| {
            let _ = wait.recv();
            Landed::Sync(None, None)
        }));
        sh.desk.acting = None;
        assert_eq!(sh.key_phase(Kind::Bo, Step::BoOpenCase), Phase::Busy { frac: None }, "victim: a buyer who pressed Open the case and saw nothing move");
        assert_eq!(sh.key_phase(Kind::Bo, Step::BoPay), Phase::Idle, "another key on the page does not spin");
        assert!(sh.sheet_acting(), "the sheet the action was sent from shows its key busy");
        assert_eq!(sh.doing_line(crate::house::i18n::Lang::Zh), "进行中:正在开案");
        let _ = go.send(());
    }

    fn press(sh: &mut Shell, step: Step, wait: Receiver<()>) -> bool {
        press_on(sh, Kind::Wallet, step, wait)
    }

    fn press_on(sh: &mut Shell, page: Kind, step: Step, wait: Receiver<()>) -> bool {
        sh.desk.acting = Some(step);
        let go = sh.house_spawn(page, Site::Page, Ask::Act, move |_| {
            let _ = wait.recv();
            Landed::Sync(None, None)
        });
        sh.desk.acting = None;
        go
    }

    #[test]
    fn another_action_on_the_page_starts_while_one_runs_and_the_same_one_answers_busy_by_its_name() {
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let (send_go, send_wait) = channel();
        let (move_go, move_wait) = channel();
        let (_again_go, again_wait) = channel();
        assert!(press(&mut sh, Step::WlSend, send_wait), "a send starts");
        assert!(press(&mut sh, Step::WlFormerMove, move_wait), "moving a former key's coins starts while the send runs: the person pressing two keys on the wallet page");
        assert!(sh.act_in_flight(Kind::Wallet, Step::WlSend) && sh.act_in_flight(Kind::Wallet, Step::WlFormerMove) && sh.house_in_flight(Kind::Wallet));
        assert!(!press(&mut sh, Step::WlSend, again_wait), "a second send while the first runs answers busy");
        let said = sh.desk.not_started.clone().unwrap_or_default();
        assert!(said.ends_with(Kind::WalletSend.as_str()), "busy names the run in flight: {said}");
        let word = crate::house::sync::task_word(crate::lang::lang(), Kind::WalletSend);
        assert!(!word.contains(Kind::WalletSend.as_str()) && sh.desk.sh.toasts.iter().any(|t| t.detail.as_deref() == Some(word.as_str())), "the window's busy line names it in words, not by the run's inner name: {word}");
        let _ = send_go.send(());
        let _ = move_go.send(());
    }

    #[test]
    fn on_every_page_a_key_is_busy_only_while_its_own_action_runs() {
        let pages = [
            (Kind::Goods, Step::PeSave, Step::PePublish),
            (Kind::Orders, Step::OrderPaste, Step::ComplaintWrite),
            (Kind::Bo, Step::BoConfirm, Step::ComplaintWrite),
            (Kind::Cands, Step::CandAdd, Step::CandRename),
            (Kind::Export, Step::ExRun, Step::ExPick),
            (Kind::First, Step::Role, Step::Payout),
            (Kind::PayLink, Step::PlPay, Step::TimeAsk),
            (Kind::Goods, Step::PdPost, Step::TimeAsk),
        ];
        for (page, running, other) in pages {
            let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
            let (go, wait) = channel();
            assert!(press_on(&mut sh, page, running, wait), "{running:?} starts on {page:?}");
            assert!(sh.key_busy(page, running), "{page:?}: the key of the action in flight is not pressable");
            assert!(!sh.key_busy(page, other), "{page:?}: {other:?} stays pressable while {running:?} runs (the person pressing a second key on the page)");
            let _ = go.send(());
        }
    }
}

#[cfg(test)]
mod watch_due_tests {
    use eravon_literals::constants::DETAIL_READ_SECS as DUE;

    #[test]
    fn an_open_detail_reads_itself_only_while_the_window_has_the_focus() {
        assert!(super::watch_due(false, true, true, false, DUE), "every other condition met: the open detail reads itself");
        assert!(!super::watch_due(false, false, true, false, DUE), "victim: a seller whose window sits in the background while the detail would act with nobody there");
    }
}

#[cfg(test)]
mod one_sync_tests {
    use super::{Ask, Kind, Landed, Shell, Site};
    use std::sync::mpsc::channel;

    fn boot() -> Shell {
        Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() })
    }

    #[test]
    fn what_a_sync_starts_on_its_own_is_not_named_on_the_rail_and_a_key_press_still_is() {
        let mut sh = boot();
        let (go, wait) = channel();
        assert!(sh.quietly(|sh| sh.house_spawn(Kind::Orders, Site::Page, Ask::Act, move |_| {
            let _ = wait.recv();
            Landed::Sync(None, None)
        })));
        assert!(!sh.house_doing(Kind::Orders), "victim: a seller who pressed Sync and reads «saving orders» on the rail though nothing was saved");
        assert!(sh.house_acting(Kind::Orders), "the catch-up still counts as a write in flight");
        let _ = go.send(());
        let mut sh = boot();
        let (go, wait) = channel();
        assert!(sh.house_spawn(Kind::Goods, Site::Page, Ask::Act, move |_| {
            let _ = wait.recv();
            Landed::Sync(None, None)
        }));
        assert!(sh.house_doing(Kind::Goods), "a write the person asked for keeps its name on the rail");
        let _ = go.send(());
    }

    #[test]
    fn a_sync_pressed_ends_with_synced_and_a_timed_one_does_not() {
        use crate::house::sync::Say;
        for (asked, said) in [(true, true), (false, false)] {
            let mut sh = boot();
            sh.desk.sh.on_mut(1).sync.read_at = Some(1_000);
            sh.desk.trip_tail = true;
            sh.desk.sync_asked = asked;
            assert_eq!(sh.rail_say(&[], false, false, 1_000), Say::Syncing, "the rail says syncing until what the sync started has landed");
            sh.trip_settled(1_000);
            assert!(!sh.desk.trip_tail);
            let say = sh.rail_say(&[], false, false, 1_001);
            assert_eq!(say == Say::Done, said, "victim: a person who pressed Sync and is never told it finished; a timed sync stays quiet");
            assert!(matches!(sh.rail_say(&[], false, false, 1_000 + crate::house::refresh::SYNC_SAID_SECS), Say::ReadAt { .. }), "back to the last sync time");
        }
    }

    #[test]
    fn synced_asks_for_a_wake_only_while_it_is_shown() {
        assert_eq!(super::said_left(Some(100), 101), Some(2));
        assert_eq!(super::said_left(Some(100), 103), None, "victim: a desktop or phone woken every second for good after one press of Sync");
        assert_eq!(super::said_left(None, 103), None);
    }

    #[test]
    fn the_skeleton_shows_only_a_page_never_read() {
        let mut sh = boot();
        let (go, wait) = channel();
        assert!(sh.house_spawn(Kind::BHome, Site::Page, Ask::Asked, move |_| {
            let _ = wait.recv();
            Landed::Sync(None, None)
        }));
        assert!(sh.skeleton_due(Kind::BHome, 0), "never read: the skeleton stands for what is coming");
        sh.desk.sh.buyer_home = Some(crate::house::buyer_home::BHome { active: Some(Ok(0)), ..Default::default() });
        assert!(!sh.skeleton_due(Kind::BHome, 0), "victim: a buyer whose home flickers between a skeleton and «none» on every sync");
        let _ = go.send(());
    }
}

#[cfg(test)]
mod loading_turn_tests {
    use crate::house::seller::{Leave, Page};
    use crate::house::shell::Seat;
    use crate::shell::Shell;
    use crate::task::Kind;

    fn at(seat: Seat, page: Option<Page>) -> Shell {
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.desk.addr = "0x00000000000000000000000000000000000000b1".into();
        sh.desk.data = std::env::temp_dir().join("eravon-loading-turn-none").display().to_string();
        sh.desk.ready.seat = true;
        assert!(sh.desk.sh.go(Leave::Seat(seat)) && sh.desk.sh.go(Leave::Page(page)));
        sh
    }

    #[test]
    fn a_shown_page_whose_read_was_dropped_is_read_again_or_answers_by_name() {
        let pages: [(Seat, Option<Page>, Kind); 9] = [
            (Seat::Buyer, Some(Page::Orders), Kind::Bo),
            (Seat::Seller, Some(Page::Orders), Kind::Orders),
            (Seat::Seller, Some(Page::Alerts), Kind::Home),
            (Seat::Buyer, Some(Page::Alerts), Kind::BHome),
            (Seat::Buyer, None, Kind::BHome),
            (Seat::Seller, Some(Page::Wallet), Kind::Wallet),
            (Seat::Buyer, Some(Page::Export), Kind::Export),
            (Seat::Seller, Some(Page::Addrbook), Kind::Addrbook),
            (Seat::Seller, Some(Page::Cands), Kind::Cands),
        ];
        for (seat, page, kind) in pages {
            let mut sh = at(seat, page);
            assert_eq!(sh.page_waits(), Some(kind), "the page {page:?} starts with its data missing and no read behind it");
            sh.loading_turn();
            assert!(sh.page_in_flight(kind) || sh.page_waits().is_none(), "victim: one left on {page:?} answering loading with no read behind it after the read was dropped");
        }
        let mut sh = at(Seat::Buyer, Some(Page::Orders));
        sh.desk.sh.buyer_orders = Some(crate::house::buyer_orders::BOrders::default());
        sh.desk.bo_opening = Some("0x00000000000000000000000000000000000000ab".into());
        sh.desk.bo_open_kind = Some(Kind::Bo);
        assert!(!sh.page_in_flight(Kind::Bo));
        sh.loading_turn();
        assert!(sh.page_in_flight(Kind::Bo) || sh.desk.bo_opening.is_none(), "victim: a buyer whose order read was dropped when the nodes changed under it, left on the list with the order never opened");
        assert!(sh.bo_waiting() == sh.desk.bo_opening.is_some(), "waiting exactly while the wish stands and a read is behind it");
    }

    #[test]
    fn the_turn_waits_two_seconds_before_it_starts_the_same_read_again() {
        let mut sh = at(Seat::Seller, Some(Page::Wallet));
        let now = sh.desk.pace_now();
        sh.desk.waits_turned.push((Kind::Wallet, now));
        sh.loading_turn();
        assert!(!sh.page_in_flight(Kind::Wallet), "victim: a machine reading the same page every frame when the read keeps failing fast");
    }
}

#[cfg(test)]
mod relist_after_sweep_tests {
    use super::{relist_turn_of, Ask, Kind, Landed, RelistTurn, Shell, Site};

    #[test]
    fn a_read_the_refresh_did_not_fill_is_chased_once_and_a_new_one_again() {
        use eravon_chain::recall::{Recall, Store, Want};
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let t = eravon_chain::transport::Auto::web_roots().expect("a transport");
        let table = eravon_chain::endpoints::Table::new(1, vec!["http://127.0.0.1:9".into()]).expect("a table");
        let drawn = |who: &str| {
            let r = Recall::over(std::sync::Arc::new(Store { chain: 1, ..Store::default() }));
            let _ = eravon_chain::recall::within(&r, || eravon_chain::read::balance(&t, &table, &format!("0x{who:0>40}"), "latest"));
            r
        };
        sh.desk.probes.push(drawn("1"));
        let first = sh.desk.misses();
        assert!(matches!(first.as_slice(), [(1, Want::Read(..))]), "a read the page did not find is chased: {first:?}");
        sh.desk.chased.extend(first);
        sh.desk.probes.clear();
        sh.desk.probes.push(drawn("1"));
        assert!(sh.desk.misses().is_empty() && sh.desk.probes.iter().any(|r| r.missed()), "victim: one whose window, left alone, reads every chain twice a minute for a read no refresh fills");
        sh.desk.probes.push(drawn("2"));
        assert_eq!(sh.desk.misses().len(), 1, "another read is chased as before");
    }

    #[test]
    fn reads_asked_through_the_desktop_do_not_put_the_periodic_round_off() {
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.desk.sh.refresh_every = 60;
        sh.desk.clock = Some(1_000);
        sh.desk.period_at = Some(1_000);
        for at in (1_015..1_060).step_by(15) {
            sh.desk.clock = Some(at);
            sh.refresh_for(crate::house::refresh::Cause::Key, None);
        }
        assert_eq!((sh.desk.sh.refresh_at, sh.desk.period_at), (Some(1_045), Some(1_000)), "victim: a seller whose script asks every fifteen seconds and whose products are never updated by themselves");
        sh.desk.clock = Some(1_060);
        assert!(crate::house::refresh::due(sh.desk.period_at, 1_060, 60) && !crate::house::refresh::due(sh.desk.sh.refresh_at, 1_060, 60));
    }

    #[test]
    fn the_one_key_waits_for_the_sweep_the_address_change_started_and_reads_only_after_it() {
        assert_eq!(relist_turn_of(true, true, true, false, false, false), RelistTurn::Wait, "victim: a seller whose one key reads the products while the sweep is still re-signing them");
        assert_eq!(relist_turn_of(true, true, false, true, false, false), RelistTurn::Sweep, "a sweep owed and not started is started now");
        assert_eq!(relist_turn_of(true, true, false, true, true, false), RelistTurn::Wait, "the orders slot is busy: wait, refuse nothing");
        assert_eq!(relist_turn_of(true, true, false, false, false, true), RelistTurn::Wait, "the products slot is busy: wait");
        assert_eq!(relist_turn_of(true, true, false, false, false, false), RelistTurn::Ask);
        assert_eq!(relist_turn_of(true, false, false, false, false, false), RelistTurn::Idle, "the page was closed: nothing is owed");
        assert_eq!(relist_turn_of(false, true, true, true, true, true), RelistTurn::Idle);

        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let mut gd = crate::house::seller::Goods::local("", "0xa");
        gd.updates_open("", "0xa", crate::house::seller::relist::filter_of(Some("payout"), None));
        if let Some(u) = gd.updates.as_mut() {
            u.waiting = true;
        }
        sh.desk.sh.seller.goods = Some(gd);
        sh.desk.relist_owed = true;
        sh.desk.sweep_flying = true;
        let (go, wait) = std::sync::mpsc::channel::<()>();
        assert!(sh.quietly(|sh| sh.house_spawn(Kind::Orders, Site::Page, Ask::Read, move |_| {
            let _ = wait.recv();
            Landed::Sync(None, None)
        })));
        sh.relist_turn();
        assert!(!sh.page_in_flight(Kind::Goods) && sh.desk.relist_owed, "victim: a seller shown «0 products» because the key read before the sweep landed");
        assert!(sh.desk.sh.seller.goods.as_ref().and_then(|g| g.updates.as_ref()).is_some_and(|u| u.waiting), "the page says it is reading");
        let _ = go.send(());
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while sh.page_in_flight(Kind::Orders) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(2));
            let _ = sh.drain_at(0.0);
        }
        sh.relist_turn();
        assert!(!sh.desk.sweep_flying && !sh.desk.relist_owed && sh.page_in_flight(Kind::Goods), "once the sweep landed the key reads and asks, without being pressed again");
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while sh.page_in_flight(Kind::Goods) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(2));
            let _ = sh.drain_at(0.0);
        }
        assert!(sh.desk.sh.seller.goods.as_ref().and_then(|g| g.updates.as_ref()).is_some_and(|u| !u.waiting), "the reading landed on the page");
    }
}
