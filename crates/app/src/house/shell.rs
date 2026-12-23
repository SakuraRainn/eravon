use crate::house::seam;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Seat {
    Seller,
    Buyer,
}

impl Seat {
    pub const fn name(self) -> &'static str {
        match self {
            Seat::Seller => seam::SEAT_SELLER,
            Seat::Buyer => seam::SEAT_BUYER,
        }
    }

    pub fn of(s: &str) -> Option<Seat> {
        match s {
            seam::SEAT_SELLER => Some(Seat::Seller),
            seam::SEAT_BUYER => Some(Seat::Buyer),
            _ => None,
        }
    }

    pub const fn store(self) -> eravon_store::vault::Seat {
        match self {
            Seat::Seller => eravon_store::vault::Seat::Seller,
            Seat::Buyer => eravon_store::vault::Seat::Buyer,
        }
    }

    pub const fn of_store(s: eravon_store::vault::Seat) -> Seat {
        match s {
            eravon_store::vault::Seat::Seller => Seat::Seller,
            eravon_store::vault::Seat::Buyer => Seat::Buyer,
        }
    }


    pub const ALL: [Seat; 2] = [Seat::Seller, Seat::Buyer];
}

pub fn current_key(data: &str, seat: Seat) -> Result<String, String> {
    eravon_vault::accounts::who(data, seat.store()).map_err(|e| format!("{}:{}", e.name(), e.detail()))
}

pub fn not_read_yet(name: &str) -> bool {
    name.starts_with(eravon_chain::fault::Fault::Unread(String::new()).name())
}


#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    List,
    Sub,
    Sheet,
}

impl Mode {
    pub const fn name(self) -> &'static str {
        match self {
            Mode::List => seam::MODE_LIST,
            Mode::Sub => seam::MODE_SUB,
            Mode::Sheet => seam::MODE_SHEET,
        }
    }

    pub fn of(s: &str) -> Option<Mode> {
        match s {
            seam::MODE_LIST => Some(Mode::List),
            seam::MODE_SUB => Some(Mode::Sub),
            seam::MODE_SHEET => Some(Mode::Sheet),
            _ => None,
        }
    }

    pub const ALL: [Mode; 3] = [Mode::List, Mode::Sub, Mode::Sheet];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    pub tone: crate::house::seller::Tone,
    pub head: String,
    pub next: String,
    pub detail: Option<String>,
}

pub(crate) struct Stands {
    seat: Seat,
    prev: Option<Seat>,
    page: Option<crate::house::seller::Page>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Table {
    #[default]
    Unread,
    Unset,
    Unreadable,
    Bad,
    Ready,
    WrongChain,
}

impl Table {
    pub const fn name(self) -> &'static str {
        match self {
            Table::Unread => "unread",
            Table::Unset => "unset",
            Table::Unreadable => "unreadable",
            Table::Bad => "bad",
            Table::Ready => "ready",
            Table::WrongChain => "wrong-chain",
        }
    }

    pub const ALL: [Table; 6] = [Table::Unread, Table::Unset, Table::Unreadable, Table::Bad, Table::Ready, Table::WrongChain];
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sync {
    pub table: Table,
    pub configured: bool,
    pub endpoints: usize,
    pub block: Option<u64>,
    pub chain_time: Option<u64>,
    pub agreement: Option<&'static str>,
    pub read_at: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct On {
    pub chain: u64,
    pub sync: Sync,
    pub book: Option<crate::house::book::Book>,
    pub failed: Option<eravon_chain::fault::Fault>,
    pub late: bool,
    pub left: Option<eravon_vault::chains::Left>,
}

#[derive(Clone, Debug)]
pub struct Shell {
    seat: Seat,
    pub mode: Mode,
    pub sheet_open: bool,
    pub url_asked: Option<(String, String)>,
    pub back_out: Option<String>,
    pub toasts: Vec<Toast>,
    pub win: Option<eravon_literals::json::Out>,
    pub toast_bumps: u64,
    pub quitting: bool,
    pub clock: u64,
    pub toast_at: u64,
    pub read_said: Vec<(&'static str, String)>,
    pub last_input: u64,
    pub home_asked: bool,
    pub on: Vec<On>,
    pub links: Vec<(&'static str, usize)>,
    pub words: Vec<(String, bool, String)>,
    pub idle_ticks: u64,
    pub seller: crate::house::seller::Seller,
    pub prev_seat: Option<Seat>,
    pub paylink: Option<crate::house::paylink::PayLink>,
    pub buyer_orders: Option<crate::house::buyer_orders::BOrders>,
    pub wallet: Option<crate::house::wallet::Wallet>,
    pub buyer_home: Option<crate::house::buyer_home::BHome>,
    pub export: Option<crate::house::export::Export>,
    pub addrbook: Option<crate::house::addrbook::Book>,
    pub flows: Option<crate::house::flows::Flows>,
    pub queue: Option<crate::house::queue::View>,
    pub refreshes: Vec<crate::house::refresh::Seen>,
    pub refresh_at: Option<u64>,
    pub refresh_every: u64,
    pub book_gen: u64,
    pub reshow_due: bool,
    pub draw_asked: Option<u64>,
    pub stash: Stash,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stash {
    pub home: bool,
    pub orders: Option<Option<String>>,
    pub cands: Option<eravon_cands::table::Side>,
    pub bhome: bool,
    pub bo: Option<Option<(String, crate::house::buyer_orders::Tab)>>,
    pub wallet: bool,
    pub export: Option<(bool, Option<String>)>,
    pub addrbook: bool,
}

impl Shell {
    pub fn adopt(&mut self, data: &str) {
        let (zone, every) = crate::house::settings::reading_now(data);
        self.refresh_every = every;
        eravon_orders::when::set(zone);
    }


    pub fn here_on(&self, me: &str, chain: u64) -> eravon_vault::chains::Here {
        let Some(f) = &self.flows else { return eravon_vault::chains::Here::default() };
        let on = |swap: bool| f.mine(me).iter().any(|r| (r.flow.from == chain || r.flow.to == chain) && (eravon_literals::constants::FlowKind::of(&r.flow.kind) == Some(eravon_literals::constants::FlowKind::Swap)) == swap);
        eravon_vault::chains::Here {
            flowing: on(false),
            unread: matches!(&f.rows, Some(Err(s)) if s.name == eravon_wallet::flows::E_FLOW_UNREAD),
            approved: on(true),
        }
    }

    pub fn drop_reads(&mut self) {
        let mut s = std::mem::take(&mut self.stash);
        if self.seller.home.take().is_some() {
            s.home = true;
        }
        if let Some(o) = self.seller.orders.take() {
            s.orders = Some(o.order.map(|x| x.id));
        }
        if let Some(c) = self.seller.cands.take() {
            s.cands = Some(c.tab);
        }
        if self.buyer_home.take().is_some() {
            s.bhome = true;
        }
        if let Some(b) = self.buyer_orders.take() {
            s.bo = Some(b.open.map(|o| (o.instance, o.tab)));
        }
        if let Some(w) = self.wallet.as_mut() {
            w.drop_data();
            w.said = None;
            w.sent_out = None;
            s.wallet = true;
        }
        if self.addrbook.take().is_some() {
            s.addrbook = true;
        }
        self.flows = None;
        if let Some(e) = self.export.take() {
            s.export = Some((e.buyer, e.sel));
        }
        if let Some(st) = self.seller.settings.as_mut() {
            st.drop_reads();
        }
        self.stash = s;
        for o in &mut self.on {
            o.book = None;
            o.failed = None;
            o.late = false;
        }
    }

    pub fn lock_reads(&mut self) {
        self.drop_reads();
        self.on.clear();
    }

}

impl Default for Shell {
    fn default() -> Self {
        Shell {
            seat: Seat::Seller,
            mode: Mode::List,
            sheet_open: false,
            url_asked: None,
            back_out: None,
            toasts: Vec::new(),
            win: None,
            toast_bumps: 0,
            quitting: false,
            clock: 0,
            toast_at: 0,
            read_said: Vec::new(),
            last_input: 0,
            home_asked: false,
            on: Vec::new(),
            links: Vec::new(),
            words: Vec::new(),
            idle_ticks: 0,
            seller: crate::house::seller::Seller::default(),
            prev_seat: None,
            paylink: None,
            buyer_orders: None,
            wallet: None,
            buyer_home: None,
            export: None,
            addrbook: None,
            flows: None,
            queue: None,
            refreshes: Vec::new(),
            refresh_at: None,
            refresh_every: eravon_literals::constants::READ_REFRESH_SECS,
            book_gen: 0,
            reshow_due: false,
            draw_asked: None,
            stash: Stash::default(),
        }
    }
}

pub struct Door(());

impl Shell {
    pub fn sync(&self) -> Sync {
        self.on.first().map(|o| o.sync.clone()).unwrap_or_default()
    }

    pub fn book(&self) -> Option<&crate::house::book::Book> {
        self.on.first().and_then(|o| o.book.as_ref())
    }

    pub fn book_on(&self, chain: u64) -> Option<&crate::house::book::Book> {
        self.on(chain).and_then(|o| o.book.as_ref())
    }

    pub fn on(&self, chain: u64) -> Option<&On> {
        self.on.iter().find(|o| o.chain == chain)
    }

    pub fn on_mut(&mut self, chain: u64) -> &mut On {
        let i = match self.on.iter().position(|o| o.chain == chain) {
            Some(i) => i,
            None => {
                self.on.push(On { chain, ..On::default() });
                self.on.len() - 1
            }
        };
        &mut self.on[i]
    }

    pub fn chains_are(&mut self, chains: &[u64]) {
        self.on.retain(|o| chains.contains(&o.chain));
        for c in chains {
            let _ = self.on_mut(*c);
        }
        self.on.sort_by_key(|o| chains.iter().position(|c| *c == o.chain).unwrap_or(usize::MAX));
    }

    pub fn failed_on(&self, chain: u64) -> Option<&eravon_chain::fault::Fault> {
        self.on(chain).and_then(|o| o.failed.as_ref())
    }

    pub fn failed_any(&self) -> Option<(u64, &eravon_chain::fault::Fault)> {
        self.on.iter().find_map(|o| o.failed.as_ref().map(|f| (o.chain, f)))
    }

    pub fn table_on(&self, chain: u64) -> Table {
        self.on(chain).map_or(Table::Unread, |o| o.sync.table)
    }

    pub fn left_on(&self, chain: u64) -> Option<eravon_vault::chains::Left> {
        self.on(chain).and_then(|o| o.left)
    }

    pub fn forget_chain(&mut self, chain: u64) {
        self.on.retain(|o| o.chain != chain);
    }

    pub fn seat(&self) -> Seat {
        self.seat
    }

    pub fn set_seat(&mut self, s: Seat) {
        self.seat = s;
    }

    pub(crate) fn stands(&self) -> Stands {
        Stands { seat: self.seat, prev: self.prev_seat, page: self.seller.page() }
    }

    pub(crate) fn back_to(&mut self, was: Stands) {
        self.seat = was.seat;
        self.prev_seat = was.prev;
        self.seller.set_page(&Door(()), was.page);
    }

    pub fn go(&mut self, to: crate::house::seller::Leave) -> bool {
        use crate::house::seller::{Leave, Page};
        let leaving = match &to {
            Leave::Seat(s) => *s != self.seat,
            Leave::Page(_) => self.seller.page() == Some(Page::Goods),
            Leave::List | Leave::Close => true,
        };
        if leaving
            && let Some(gd) = self.seller.goods.as_mut()
            && !gd.request_leave(to.clone())
        {
            return false;
        }
        match to {
            Leave::Seat(s) => {
                if s != self.seat {
                    self.prev_seat = Some(self.seat);
                }
                self.seat = s;
                let page = self.seller.page();
                let keep = match s {
                    Seat::Buyer => matches!(page, None | Some(Page::Settings) | Some(Page::PayLink) | Some(Page::Orders) | Some(Page::Alerts) | Some(Page::Export) | Some(Page::Queue) | Some(Page::Addrbook)),
                    Seat::Seller => !matches!(page, Some(Page::PayLink) | Some(Page::Wallet)),
                };
                if !keep {
                    self.seller.set_page(&Door(()), None);
                }
            }
            Leave::Page(p) => self.seller.set_page(&Door(()), p),
            Leave::List | Leave::Close => {}
        }
        true
    }

    pub fn mode_to(&mut self, m: Mode) {
        self.mode = m;
        self.sheet_open = m == Mode::Sheet;
    }


    pub fn close_sheet(&mut self) {
        self.sheet_open = false;
        if self.mode == Mode::Sheet {
            self.mode = Mode::List;
        }
    }

    pub fn quit(&mut self, lang: crate::house::i18n::Lang, writing: &[crate::task::Kind]) -> bool {
        if writing.is_empty() {
            self.quitting = false;
            return true;
        }
        if !self.quitting {
            self.quitting = true;
            let mut what: Vec<String> = Vec::new();
            for w in writing.iter().map(|k| crate::house::sync::task_word(lang, *k)) {
                if !what.contains(&w) {
                    what.push(w);
                }
            }
            self.toast(Toast { tone: crate::house::seller::Tone::Note, head: crate::house::i18n::get(lang, crate::house::i18n::Key::QuitWriting).0, next: crate::house::i18n::get(lang, crate::house::i18n::Key::QuitWritingNext).0, detail: Some(what.join(" · ")) });
        }
        false
    }

    pub fn toast(&mut self, t: Toast) {
        if self.toasts.first().is_some_and(|x| x.head == t.head && x.next == t.next) {
            if t.tone != crate::house::seller::Tone::Bad {
                self.toast_bumps = self.toast_bumps.saturating_add(1);
                self.toast_at = self.clock;
            }
            return;
        }
        self.toasts = vec![t];
        self.toast_bumps = 0;
        self.toast_at = self.clock;
    }

    pub fn back_went(&mut self, opened: Result<(), String>) {
        let Some(shown) = self.paylink.as_mut().and_then(|p| p.back_went(opened.is_ok())) else { return };
        let t = match opened {
            Ok(()) => Toast { tone: crate::house::seller::Tone::Ok, head: crate::fill!(crate::house::i18n::Key::PlBacking; shown), next: String::new(), detail: None },
            Err(e) => Toast { tone: crate::house::seller::Tone::Bad, head: crate::fill!(crate::house::i18n::Key::PlBackFailed; shown), next: String::new(), detail: Some(e) },
        };
        self.toast(t);
    }

    pub fn toast_done(&mut self) {
        self.toasts.clear();
        self.toast_bumps = 0;
    }

    pub fn at(&mut self, now: u64) {
        self.clock = now;
        let secs = |t: &Toast| if t.tone == crate::house::seller::Tone::Bad { eravon_ui::metrics::TOAST_BAD_LIFE_SECONDS } else { eravon_ui::metrics::TOAST_LIFE_SECONDS };
        let life = |t: &Toast| std::time::Duration::from_secs_f64(secs(t)).as_millis() as u64;
        if self.toasts.first().is_some_and(|t| now.saturating_sub(self.toast_at) >= life(t)) {
            self.toasts.clear();
            self.toast_bumps = 0;
        }
    }

    pub fn toast_read(&mut self, from: &'static str, t: Toast) {
        if t.detail.as_deref().is_some_and(not_read_yet) {
            return;
        }
        let key = format!("{}\u{1f}{}", t.head, t.next);
        if self.read_said.iter().any(|(f, k)| *f == from && *k == key) {
            return;
        }
        self.read_said.retain(|(f, _)| *f != from);
        self.read_said.push((from, key));
        self.toast(t);
    }

    pub fn read_ok(&mut self, from: &'static str) {
        self.read_said.retain(|(f, _)| *f != from);
    }

    pub fn read_forget(&mut self) {
        self.read_said.clear();
    }


    pub fn rows(&self) -> Vec<(&'static str, eravon_literals::json::Out)> {
        use eravon_literals::json::Out;
        let mut m = vec![
            ("idleTicks", Out::N(self.idle_ticks)),
            (
                "links",
                Out::A(
                    self.links
                        .iter()
                        .map(|(k, n)| {
                            Out::O(vec![
                                ("bytes", Out::N(*n as u64)),
                                ("kind", Out::S((*k).to_string())),
                            ])
                        })
                        .collect(),
                ),
            ),
            ("mode", Out::S(self.mode.name().to_string())),
            ("paylink", self.paylink.as_ref().map_or(Out::O(Vec::new()), |p| p.rows())),
            ("buyerOrders", self.buyer_orders.as_ref().map_or(Out::O(Vec::new()), |p| p.rows())),
            ("buyerHome", self.buyer_home.as_ref().map_or(Out::O(Vec::new()), |p| p.rows())),
            ("wallet", self.wallet.as_ref().map_or(Out::O(Vec::new()), |p| p.rows())),
            ("flows", self.flows.as_ref().map_or(Out::O(Vec::new()), |p| p.rows())),
            ("export", self.export.as_ref().map_or(Out::O(Vec::new()), |p| p.rows())),
            ("seat", Out::S(self.seat.name().to_string())),
            ("sheetOpen", Out::B(self.sheet_open)),
            ("toastBumps", Out::N(self.toast_bumps)),
            (
                "toasts",
                Out::A(
                    self.toasts
                        .iter()
                        .map(|t| {
                            let mut r = vec![
                                ("head", Out::S(t.head.clone())),
                                ("next", Out::S(t.next.clone())),
                                ("tone", Out::S(t.tone.word().to_string())),
                            ];
                            if let Some(d) = &t.detail {
                                r.push(("detail", Out::S(d.clone())));
                            }
                            r.sort_by(|a, b| a.0.cmp(b.0));
                            Out::O(r)
                        })
                        .collect(),
                ),
            ),
        ];
        m.push((
            "words",
            Out::A(
                self.words
                    .iter()
                    .map(|(k, got, text)| {
                        Out::O(vec![
                            ("got", Out::B(*got)),
                            ("key", Out::S(k.clone())),
                            ("text", Out::S(text.clone())),
                        ])
                    })
                    .collect(),
            ),
        ));
        let sync = self.sync();
        m.push(("sync", sync_rows(&sync, self.clock / 1000)));
        m.push((
            "chains",
            Out::A(
                self.on
                    .iter()
                    .map(|o| {
                        let mut c = vec![("chainId", Out::N(o.chain)), ("late", Out::B(o.late)), ("sync", sync_rows(&o.sync, self.clock / 1000))];
                        if let Some(f) = &o.failed {
                            c.push(("failed", Out::S(f.name().to_string())));
                        }
                        if let Some(l) = o.left {
                            c.push(("left", Out::O(vec![("orders", Out::N(l.orders as u64)), ("owed", l.owed.map_or(Out::Null, Out::B)), ("selling", Out::N(l.selling as u64))])));
                        }
                        if let Some(b) = &o.book {
                            c.push(("book", b.rows(self.clock / 1000)));
                        }
                        c.sort_by(|a, b| a.0.cmp(b.0));
                        Out::O(c)
                    })
                    .collect(),
            ),
        ));
        if sync.read_at.is_some() {
            let say = crate::house::sync::say(sync.table, &[], false, self.failed_any().is_some(), sync.read_at, self.clock / 1000);
            let (line, voice) = crate::house::sync::say_words(crate::house::i18n::Lang::Zh, &say);
            m.push(("rail", Out::O(vec![("line", Out::S(line)), ("voice", Out::S(crate::house::sync::voice_word(voice).to_string()))])));
        }
        if let Some(b) = self.book() {
            m.push(("book", b.rows(self.clock / 1000)));
        }
        if let Some(n) = self.draw_asked {
            m.push(("drawAsked", Out::N(n)));
        }
        if !self.refreshes.is_empty() {
            m.push(("refresh", Out::A(self.refreshes.iter().map(crate::house::refresh::Seen::row).collect())));
        }
        m.extend(self.seller.rows());
        if let Some(w) = &self.win {
            m.push(("win", w.clone()));
        }
        if let Some((u, v)) = &self.url_asked {
            let opens = crate::house::platform::foreign_ok(u).map_or(Out::Null, Out::S);
            m.push(("urlOpen", Out::O(vec![("opens", opens), ("url", Out::S(u.clone())), ("verdict", Out::S(v.clone()))])));
        }
        if let Some(u) = &self.back_out {
            m.push(("backOut", Out::S(u.clone())));
        }
        m.sort_by(|a, b| a.0.cmp(b.0));
        m
    }
}

fn sync_rows(sync: &Sync, now: u64) -> eravon_literals::json::Out {
    use eravon_literals::json::Out;
    let mut s = vec![("configured", Out::B(sync.configured)), ("endpoints", Out::N(sync.endpoints as u64)), ("table", Out::S(sync.table.name().to_string()))];
    if let Some(b) = sync.block {
        s.push(("block", Out::N(b)));
    }
    if let Some(t) = sync.chain_time {
        s.push(("chainTime", Out::N(t)));
    }
    if let Some(a) = sync.agreement {
        s.push(("agreement", Out::S(a.to_string())));
    }
    if let Some(at) = sync.read_at {
        s.push(("readAt", Out::N(at)));
        s.push(("stale", Out::B(crate::house::book::stale(at, now))));
    }
    s.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(s)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Write {
    Vault,
    Local,
    Chain(u64),
}

impl Write {
    pub fn order(company: bool, chain: u64) -> Write {
        if company {
            Write::Local
        } else {
            Write::Chain(chain)
        }
    }
}

pub fn write_block(locked: bool, writer: Option<eravon_store::lock::Mode>, mark_unread: bool, unheld: bool, has_key: bool, table: Table, w: Write) -> Option<&'static str> {
    if locked {
        return Some("write.locked");
    }
    if unheld {
        return Some("write.unheld");
    }
    match writer {
        Some(eravon_store::lock::Mode::OtherMachine) if mark_unread => return Some("write.markUnread"),
        Some(eravon_store::lock::Mode::OtherMachine) => return Some("write.otherMachine"),
        Some(eravon_store::lock::Mode::Reader) => return Some("write.reader"),
        _ => {}
    }
    if w == Write::Vault {
        return None;
    }
    if !has_key {
        return Some("write.noKey");
    }
    match (w, table) {
        (Write::Chain(_), Table::Unset) => Some("write.noChain"),
        (Write::Chain(_), Table::Unreadable) => Some("write.unread"),
        (Write::Chain(_), Table::Bad) => Some("write.badChain"),
        (Write::Chain(_), Table::WrongChain) => Some("write.wrongChain"),
        (Write::Chain(_), Table::Unread) => Some("write.unread"),
        _ => None,
    }
}


#[cfg(test)]
mod write_block_tests {
    use super::*;

    #[test]
    fn one_place_answers_why_an_entry_cannot_write() {
        const W: Option<eravon_store::lock::Mode> = Some(eravon_store::lock::Mode::Writer);
        use eravon_store::lock::Mode;
        assert_eq!(write_block(false, Some(Mode::OtherMachine), false, false, true, Table::Ready, Write::Local), Some("write.otherMachine"));
        assert_eq!(write_block(false, Some(Mode::OtherMachine), true, false, true, Table::Ready, Write::Local), Some("write.markUnread"), "a mark that does not read is said apart");
        assert_eq!(write_block(false, Some(Mode::Reader), false, false, true, Table::Ready, Write::Vault), Some("write.reader"));
        assert_eq!(write_block(true, Some(Mode::OtherMachine), false, false, true, Table::Ready, Write::Local), Some("write.locked"));
        assert_eq!(write_block(true, W, false, false, true, Table::Ready, Write::Local), Some("write.locked"));
        assert_eq!(write_block(false, W, false, false, false, Table::Ready, Write::Local), Some("write.noKey"));
        assert_eq!(write_block(false, W, false, false, false, Table::Unset, Write::Vault), None);
        assert_eq!(write_block(true, W, false, false, false, Table::Unset, Write::Vault), Some("write.locked"));
        assert_eq!(write_block(false, W, false, false, true, Table::Unset, Write::Local), None);
        assert_eq!(write_block(false, W, false, false, true, Table::Unset, Write::Chain(1)), Some("write.noChain"));
        assert_eq!(write_block(false, W, false, false, true, Table::Bad, Write::Chain(1)), Some("write.badChain"));
        assert_eq!(write_block(false, W, false, false, true, Table::Unread, Write::Chain(1)), Some("write.unread"));
        assert_eq!(write_block(false, W, false, false, true, Table::Ready, Write::Chain(1)), None);
    }

    #[test]
    fn an_order_on_chain_asks_its_own_chain_and_a_company_order_the_local_gate() {
        assert_eq!(Write::order(false, 10), Write::Chain(10));
        assert_eq!(Write::order(true, 10), Write::Local, "a company order is written as a proposal here and sent from the company's wallet");
        assert_eq!(write_block(false, Some(eravon_store::lock::Mode::Writer), false, false, true, Table::Unread, Write::order(false, 10)), Some("write.unread"), "victim: a caller through the step door let send on a chain whose table was never read");
        let company = crate::house::orders::Orders { company: true, sel_chain: Some(10), ..Default::default() };
        assert_eq!((company.write(), company.key_write()), (Write::Local, Write::Chain(10)), "victim: a company-mode seller whose bump, void, open or advance is sent from the seat's own key on a chain whose write gate is shut");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_waits_for_the_writes_in_flight_and_says_so_once() {
        use crate::task::Kind;
        let mut sh = Shell::default();
        assert!(sh.quit(crate::house::i18n::Lang::Zh, &[]), "无写在飞即关");
        assert!(!sh.quit(crate::house::i18n::Lang::Zh, &[Kind::Goods, Kind::Export]), "写在飞即不关");
        assert!(sh.quitting);
        let said = sh.toasts.first().cloned().expect("说一次还在写");
        assert_eq!(said.head, crate::house::i18n::get(crate::house::i18n::Lang::Zh, crate::house::i18n::Key::QuitWriting).0);
        assert_eq!(said.detail, Some(format!("{} · {}", crate::house::sync::task_word(crate::house::i18n::Lang::Zh, Kind::Goods), crate::house::sync::task_word(crate::house::i18n::Lang::Zh, Kind::Export))), "the window says the runs in words, not by their inner names");
        assert!(!sh.quit(crate::house::i18n::Lang::Zh, &[Kind::Goods]));
        assert_eq!(sh.toasts.len(), 1, "只说一次");
        assert!(sh.quit(crate::house::i18n::Lang::Zh, &[]), "落完即关");
        assert!(!sh.quitting);
    }

    #[test]
    fn a_seat_is_one_of_exactly_two_and_the_judge_is_not_one() {
        assert_eq!(Seat::ALL.len(), 2);
        assert_eq!(Seat::of("judge"), None);
        assert_eq!(Seat::of("seller"), Some(Seat::Seller));
    }

    #[test]
    fn a_read_error_is_said_once_until_it_changes() {
        let mut s = Shell::default();
        let t = |h: &str| Toast { tone: crate::house::seller::Tone::Bad, head: h.into(), next: "下一步".into(), detail: None };
        s.toast_read("home", t("读链没成"));
        assert_eq!(s.toasts.len(), 1);
        s.toasts.clear();
        s.toast_read("home", t("读链没成"));
        assert!(s.toasts.is_empty(), "换页又读一趟,同一句错不该重弹");
        s.toast_read("orders", t("读链没成"));
        assert_eq!(s.toasts.len(), 1, "另一处读出的错照说");
        s.toasts.clear();
        s.read_ok("home");
        s.toast_read("home", t("读链没成"));
        assert_eq!(s.toasts.len(), 1, "读成过一回之后再错即照说");
        s.toasts.clear();
        s.read_forget();
        s.toast_read("home", t("读链没成"));
        assert_eq!(s.toasts.len(), 1, "人点了刷新即照说");
    }

    #[test]
    fn switching_to_the_sheet_opens_it_and_switching_away_closes_it() {
        let mut s = Shell::default();
        s.mode_to(Mode::Sheet);
        assert!(s.sheet_open);
        s.mode_to(Mode::Sub);
        assert!(!s.sheet_open);
    }

    #[test]
    fn a_new_sentence_replaces_the_one_on_screen() {
        let mut s = Shell::default();
        let t = |h: &str| Toast { tone: crate::house::seller::Tone::Note, head: h.into(), next: String::new(), detail: None };
        s.toast(t("一"));
        s.toast(t("二"));
        assert_eq!(s.toasts.len(), 1);
        assert_eq!(s.toasts[0].head, "二");
        s.toast(t("二"));
        assert_eq!(s.toast_bumps, 1);
    }

    #[test]
    fn the_same_error_neither_bumps_nor_lives_past_six_seconds() {
        let mut s = Shell::default();
        let bad = || Toast { tone: crate::house::seller::Tone::Bad, head: "尚未配置节点".into(), next: String::new(), detail: None };
        s.at(100_000);
        s.toast(bad());
        s.at(103_000);
        s.toast(bad());
        assert_eq!(s.toast_bumps, 0);
        s.at(105_999);
        assert_eq!(s.toasts.len(), 1);
        s.at(106_000);
        assert!(s.toasts.is_empty());
        s.toast(bad());
        assert_eq!(s.toasts.len(), 1);
    }

    #[test]
    fn the_same_sentence_does_not_stack_twice() {
        let mut s = Shell::default();
        let t = Toast {
            tone: crate::house::seller::Tone::Note,
            head: "收到一条链接".into(),
            next: "到页随后落".into(),
            detail: None,
        };
        s.toast(t.clone());
        s.toast(t);
        assert_eq!(s.toasts.len(), 1);
    }
}
