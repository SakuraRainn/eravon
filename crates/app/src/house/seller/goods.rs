use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Leave {
    List,
    Page(Option<Page>),
    Seat(crate::house::shell::Seat),
    Close,
}

impl Leave {
    pub fn name(&self) -> String {
        match self {
            Leave::List => "list".into(),
            Leave::Page(p) => format!("page:{}", p.map_or(seam::PAGE_HOME, Page::name)),
            Leave::Seat(s) => format!("seat:{}", s.name()),
            Leave::Close => "close".into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct GoodsEdit {
    pub chain: u64,
    pub chains: Vec<u64>,
    pub every: bool,
    pub id: Option<String>,
    pub draft: Draft,
    pub tab: usize,
    pub last: Option<Saved>,
    pub pieces: Vec<(u64, Result<Saved, Said>)>,
    pub ask: Option<Leave>,
    pub dirty: bool,
    pub stored: Option<Draft>,
    pub stored_chains: (Vec<u64>, bool),
    pub piece_tokens: Vec<(u64, String)>,
    pub piece_sets: Vec<(u64, String)>,
    pub chain_cands: Vec<(u64, Vec<String>)>,
    pub stored_cands: Vec<(u64, Vec<String>)>,
    pub session: u64,
    pub saving: bool,
    pub leave_after: Option<Leave>,
    pub home: eravon_goods::opening::Opening,
    pub open_cells: Option<[String; 3]>,
    pub orders_left: Option<eravon_watch::limit::Left>,
    pub left_cell: Option<String>,
    pub fees_moved: Option<Vec<(u64, Vec<crate::house::seller::fees::Shown>)>>,
}

pub const CONFIRM_TAB: usize = 4;

static SESSIONS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn next_session() -> u64 {
    SESSIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl crate::house::merge::Lands for GoodsEdit {
    fn land(live: &mut Self, from: &Self, got: Self, read: bool) {
        if read || live.session != from.session {
            return;
        }
        if live.id == from.id {
            live.id = got.id.clone();
        }
        Self::land_rest(live, from, got);
    }


    fn fresh(live: &mut Self, got: Self, read: bool) {
        if !read && live.session == got.session {
            Self::land(live, &live.clone(), got, read);
        }
    }
}

impl GoodsEdit {
    fn land_rest(live: &mut Self, from: &Self, got: Self) {
        live.saving = false;
        live.orders_left = got.orders_left;
        live.stored = got.stored;
        live.stored_chains = got.stored_chains;
        live.stored_cands = got.stored_cands;
        live.last = got.last;
        live.pieces = got.pieces;
        live.piece_sets = got.piece_sets;
        live.fees_moved = got.fees_moved;
        if live.piece_tokens == from.piece_tokens {
            live.piece_tokens = got.piece_tokens;
        }
    }

    pub fn cands_on(&self, chain: u64) -> &[String] {
        if chain == self.chain {
            return &self.draft.cands;
        }
        self.chain_cands.iter().find(|(c, _)| *c == chain).map_or(self.draft.cands.as_slice(), |(_, v)| v.as_slice())
    }

    pub fn toggle_on(&mut self, chain: Option<u64>, addr: &str) {
        let a = addr.to_ascii_lowercase();
        let flip = |v: &mut Vec<String>| match v.iter().position(|x| *x == a) {
            Some(i) => {
                v.remove(i);
            }
            None => v.push(a.clone()),
        };
        match chain {
            None => {
                let on = !self.draft.cands.contains(&a);
                let set = |v: &mut Vec<String>| {
                    v.retain(|x| *x != a);
                    if on {
                        v.push(a.clone());
                    }
                };
                set(&mut self.draft.cands);
                for (_, v) in &mut self.chain_cands {
                    set(v);
                }
            }
            Some(c) => {
                let others: Vec<u64> = self.chains.iter().copied().filter(|x| *x != self.chain).collect();
                for x in others {
                    if !self.chain_cands.iter().any(|(y, _)| *y == x) {
                        self.chain_cands.push((x, self.draft.cands.clone()));
                    }
                }
                if c == self.chain {
                    flip(&mut self.draft.cands);
                } else if let Some((_, v)) = self.chain_cands.iter_mut().find(|(y, _)| *y == c) {
                    flip(v);
                }
            }
        }
    }

    pub fn token_on(&self, data: &str, chain: u64) -> String {
        if chain == self.chain {
            return crate::house::coin::cell(chain, &self.draft.token).unwrap_or_else(|| self.draft.token.trim().to_ascii_lowercase());
        }
        let set = |l: &[(u64, String)]| l.iter().find(|(c, _)| *c == chain).map(|(_, a)| a.clone());
        let own = set(&self.piece_tokens).or_else(|| set(&self.piece_sets));
        eravon_goods::goods::piece_token(data, self.chain, chain, &self.draft.token, own.as_deref())
    }

    pub fn fees_shown(&self) -> Option<&[eravon_goods::resolve::Fee]> {
        let sv = self.last.as_ref()?;
        (!self.dirty && !sv.resolved.fees.is_empty()).then_some(sv.resolved.fees.as_slice())
    }

    pub fn left_out(&self, lang: crate::house::i18n::Lang) -> Vec<(String, String)> {
        match &self.last {
            Some(sv) if !self.dirty => left_out(lang, &sv.resolved.excluded),
            _ => Vec::new(),
        }
    }

    pub fn saved_on(&self, chain: u64) -> Option<&Result<Saved, Said>> {
        if self.dirty {
            return None;
        }
        self.pieces.iter().find(|(c, _)| *c == chain).map(|(_, r)| r)
    }

    pub fn moved(&self) -> bool {
        (self.chains.clone(), self.every) != self.stored_chains || !self.piece_tokens.is_empty() || self.cands_moved()
    }

    fn cands_moved(&self) -> bool {
        let sorted = |v: &[String]| {
            let mut v = v.to_vec();
            v.sort();
            v
        };
        let lead_was = self.stored.as_ref().map_or(&[][..], |d| d.cands.as_slice());
        self.chains.iter().filter(|c| **c != self.chain).any(|c| {
            let was = self.stored_cands.iter().find(|(x, _)| x == c).map_or(lead_was, |(_, v)| v.as_slice());
            sorted(self.cands_on(*c)) != sorted(was)
        })
    }

    pub fn set_piece_token(&mut self, chain: u64, address: &str) {
        self.piece_tokens.retain(|(c, _)| *c != chain);
        self.piece_tokens.push((chain, address.to_string()));
    }

    pub fn coin(&self, data: &str, chain: u64) -> Option<eravon_goods::goods::Coin> {
        if chain == self.chain {
            return None;
        }
        let set = |l: &[(u64, String)]| l.iter().find(|(c, _)| *c == chain).map(|(_, a)| a.clone());
        let own = set(&self.piece_tokens).or_else(|| set(&self.piece_sets));
        Some(eravon_goods::goods::coin(data, self.chain, chain, &self.draft.token, own.as_deref()))
    }

    pub fn set_chains(&mut self, data: &str, chains: Vec<u64>) {
        let mut seen: Vec<u64> = Vec::new();
        for c in chains {
            if !seen.contains(&c) {
                seen.push(c);
            }
        }
        if let Some(first) = seen.first().copied().filter(|c| *c != self.chain) {
            self.draft.token = eravon_goods::goods::fold(data, self.chain, first, &self.draft.token);
            if let Some(i) = self.chain_cands.iter().position(|(c, _)| *c == first) {
                let (_, theirs) = self.chain_cands.remove(i);
                let mine = std::mem::replace(&mut self.draft.cands, theirs);
                self.chain_cands.push((self.chain, mine));
            }
            self.chain = first;
        }
        self.chain_cands.retain(|(c, _)| seen.contains(c));
        self.chains = seen;
    }

    pub fn set_every(&mut self, data: &str, on: bool, home: &[u64]) {
        self.every = on;
        if on {
            self.set_chains(data, home.to_vec());
        }
    }
}

fn piece_sets(data: &str, addr: &str, pieces: &[eravon_goods::goods::Row]) -> Vec<(u64, String)> {
    pieces.iter().filter_map(|r| g1::token_set(data, addr, &r.id).map(|t| (r.chain, t))).collect()
}

pub fn left_out(lang: crate::house::i18n::Lang, excluded: &[eravon_goods::resolve::Excluded]) -> Vec<(String, String)> {
    excluded.iter().map(|x| (x.address.clone(), crate::house::refusal::line(lang, &x.name, &x.detail))).collect()
}

#[derive(Clone, Debug)]
pub struct Qr {
    pub link: String,
    pub fits: bool,
    pub modules: Option<(usize, Vec<bool>)>,
    pub saved: Option<Result<(String, usize), Said>>,
    pub image: Option<Result<(usize, Vec<u8>), Said>>,
}

fn unposted(s: &Shown, chain: Option<u64>) -> Vec<(u64, String)> {
    s.pieces.iter().filter(|p| chain.is_none_or(|c| c == p.chain)).filter(|p| p.view.as_ref().is_ok_and(|v| !v.row.draft && v.revoked.is_none() && v.company.is_none() && v.pending.iter().any(|x| x == g1::POST))).map(|p| (p.chain, p.id.clone())).collect()
}

fn revocable(s: &Shown) -> Vec<(u64, String)> {
    s.pieces.iter().filter(|p| p.view.as_ref().is_ok_and(|v| !v.row.draft && v.revoked.is_none())).map(|p| (p.chain, p.id.clone())).collect()
}

pub fn lands_on(s: &Shown, post: bool, ask: bool, chain: Option<u64>) -> Vec<u64> {
    let mut on: Vec<u64> = match (post, ask) {
        (true, false) => s.piece(chain).map(|p| vec![p.chain]).unwrap_or_default(),
        (true, true) => unposted(s, chain).into_iter().map(|(c, _)| c).collect(),
        (false, _) => revocable(s).into_iter().map(|(c, _)| c).collect(),
    };
    on.dedup();
    on
}

#[derive(Clone, Debug)]
pub struct ShownPiece {
    pub chain: u64,
    pub id: String,
    pub state: g1::PieceState,
    pub view: Result<g1::View, Said>,
}

#[derive(Clone, Debug)]
pub struct Shown {
    pub id: String,
    pub group: String,
    pub every: bool,
    pub pieces: Vec<ShownPiece>,
    pub waiting: Vec<u64>,
    pub state: (g1::PieceState, usize, usize),
    pub qr_chain: Option<u64>,
    pub view: Result<g1::View, Said>,
    pub qr: Option<Qr>,
    pub opened: Option<String>,
    pub copied: Option<String>,
    pub hashes: Vec<String>,
    pub taken: Option<Result<Vec<String>, Said>>,
    pub regs: Option<Result<Vec<eravon_goods::company::Reg>, Said>>,
    pub exported: Option<Result<String, Said>>,
    pub inner: Option<GoodsInner>,
    pub checked: Option<Result<String, Said>>,
    pub left: Option<eravon_watch::limit::Left>,
    pub left_open: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GoodsInner {
    Doc(bool),
    Lapse(String),
}

impl GoodsInner {
    pub fn word(&self) -> &'static str {
        match self {
            GoodsInner::Doc(true) => "goodsText",
            GoodsInner::Doc(false) => "deliveryText",
            GoodsInner::Lapse(_) => "lapse",
        }
    }
}

impl Shown {
    pub fn texts(&self) -> Option<(String, String)> {
        let v = self.view.as_ref().ok()?;
        let d = &v.draft;
        let secs = |c: &str, a: &str, b: &str, m: &str| eravon_goods::goods::secs_of(c, a, b, m, &mut eravon_goods::verdict::Verdict::default()).unwrap_or(0);
        Some((eravon_goods::terms::goods_text(&d.name, &d.description), eravon_goods::terms::delivery_text(secs("t1", &d.t1, &d.t1h, &d.t1m), secs("t2", &d.t2, &d.t2h, &d.t2m), &d.delivery_note)))
    }

    pub fn lapses(&self) -> Vec<(String, Result<eravon_cands::lapse::Clocks, String>)> {
        let Ok(v) = self.view.as_ref() else { return Vec::new() };
        let fees = if v.fees_signed.is_empty() { &v.fees_new } else { &v.fees_signed };
        fees.iter().map(|f| (f.candidate.clone(), eravon_cands::lapse::of_spelling(&f.quote))).collect()
    }

    pub fn check_image(&mut self, bytes: &[u8]) {
        self.checked = Some(image_check(self.texts().map(|(g, _)| g).as_deref(), bytes));
    }
}

impl Shown {
    pub fn wants_taken(&self) -> bool {
        self.view.as_ref().is_ok_and(|v| !v.row.draft && !v.row.listed)
    }

    pub fn fill_taken(&mut self, rows: Option<&Result<Vec<eravon_orders::table::Row>, Said>>) {
        if !self.wants_taken() {
            self.taken = None;
            return;
        }
        let Some(rows) = rows else { return };
        self.taken = Some(match rows {
            Ok(rows) => Ok(rows
                .iter()
                .filter(|r| self.hashes.iter().any(|h| h.eq_ignore_ascii_case(&r.terms_hash)) && eravon_orders::table::taken(r))
                .map(eravon_orders::table::name)
                .collect()),
            Err(e) => Err(e.clone()),
        });
    }
}

impl Shown {
    pub fn web_link(&self) -> Result<String, Said> {
        self.link()
    }

    pub fn piece(&self, chain: Option<u64>) -> Result<&ShownPiece, Said> {
        match chain {
            Some(c) => self.pieces.iter().find(|p| p.chain == c).ok_or_else(|| Said::bad("E_APP_SCRIPT", crate::fill!(crate::house::i18n::Key::GoodsNoPieceOn; c.to_string()))),
            None => self.pieces.iter().find(|p| p.id == self.id).or(self.pieces.first()).ok_or_else(|| Said::bad("E_APP_SCRIPT", crate::house::seam::PL_KEY_UNOPENED)),
        }
    }

    pub fn link_on(&self, chain: Option<u64>) -> Result<String, Said> {
        link_of(&self.piece(chain)?.view)
    }

    pub fn link(&self) -> Result<String, Said> {
        link_of(&self.view)
    }

    pub fn ids(&self) -> Vec<String> {
        self.pieces.iter().map(|p| p.id.clone()).collect()
    }
}

fn link_of(view: &Result<g1::View, Said>) -> Result<String, Said> {
        let v = view.as_ref().map_err(Clone::clone)?;
        if let Some(l) = v.current_link() {
            return Ok(l.link.clone());
        }
        if v.row.draft {
            return Err(Said::bad("E_GOODS_DRAFT", crate::house::i18n::t(crate::house::i18n::Key::GoodsDraftNoLink)));
        }
        if !v.row.listed {
            return Err(Said::bad("E_GOODS_UNLISTED", crate::house::i18n::t(crate::house::i18n::Key::GoodsLinkOff)));
        }
        if v.ended_with_the_key() {
            return Err(Said::bad(g1::E_GOODS_KEY_HANDED_ON, crate::house::i18n::t(crate::house::i18n::Key::RelistStateRekeyed)));
        }
        if !v.link_state.is_empty() {
            return Err(Said::bad(&v.link_state, crate::fill!(crate::house::i18n::Key::GoodsNoLinkTodo; v.pending.join(&crate::house::i18n::t(crate::house::i18n::Key::ListJoin)))));
        }
        if !v.pending.is_empty() {
            return Err(Said::bad("E_VAULT_LOCKED", crate::fill!(crate::house::i18n::Key::GoodsTodoUnlock; v.pending.join(&crate::house::i18n::t(crate::house::i18n::Key::ListJoin)))));
        }
        Err(Said::bad("E_GOODS_NO_LINK", crate::house::i18n::t(crate::house::i18n::Key::GoodsNoLink)))
}

#[derive(Clone, Debug)]
pub struct Goods {
    pub rows: Result<Vec<Row>, Said>,
    pub groups: Vec<g1::Group>,
    pub order: Vec<u64>,
    pub names: Vec<(String, String)>,
    pub query: String,
    pub stages: Vec<eravon_goods::series::Written>,
    pub shown: Option<Shown>,
    pub edit: Option<GoodsEdit>,
    pub said: Option<Said>,
    pub swept: Vec<(String, Vec<String>, bool)>,
    pub ask: Option<crate::house::ask::TimeAsk>,
    pub me: String,
    pub pass: Option<Pass>,
    pub bundle: Option<super::bundle::View>,
    pub bundle_again: Option<super::bundle::Again>,
    pub bundle_refused: Option<(String, Vec<String>)>,
    pub updates: Option<super::relist::Updates>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Short {
    pub chain: u64,
    pub deposit: String,
    pub token: String,
    pub decimals: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct ChainGas {
    pub chain: u64,
    pub pieces: usize,
    pub need: String,
    pub balance: String,
    pub failed: Option<Said>,
}

impl ChainGas {
    pub fn covered(&self) -> bool {
        let n = |x: &str| eravon_terms::u256::U256::from_dec(x);
        self.failed.is_none() && matches!((n(&self.balance), n(&self.need)), (Some(b), Some(w)) if w.cmp_u(&b) != std::cmp::Ordering::Greater)
    }
}

pub fn gas_by_chain(rows: &[GasRow]) -> Vec<ChainGas> {
    let mut out: Vec<ChainGas> = Vec::new();
    for r in rows {
        let at = match out.iter().position(|c| c.chain == r.chain) {
            Some(i) => i,
            None => {
                out.push(ChainGas { chain: r.chain, pieces: 0, need: "0".into(), balance: String::new(), failed: None });
                out.len() - 1
            }
        };
        let c = &mut out[at];
        c.pieces += 1;
        match &r.got {
            Ok(cost) => {
                let add = |a: &str, b: &str| {
                    let (x, y) = (eravon_terms::u256::U256::from_dec(a).unwrap_or(eravon_terms::u256::U256::ZERO), eravon_terms::u256::U256::from_dec(b).unwrap_or(eravon_terms::u256::U256::ZERO));
                    x.overflowing_add(&y).0.to_dec()
                };
                c.need = add(&c.need, &cost.need);
                c.balance = cost.balance.clone();
            }
            Err(s) => c.failed = c.failed.clone().or_else(|| Some(s.clone())),
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct GasRow {
    pub chain: u64,
    pub id: String,
    pub got: Result<eravon_cli::send::Cost, Said>,
    pub vault: Option<(String, Option<bool>)>,
}

pub fn vaults_of(rows: &[GasRow]) -> Vec<(u64, Option<bool>)> {
    rows.iter().filter_map(|r| r.vault.as_ref().map(|(_, held)| (r.chain, *held))).collect()
}

pub fn vaults_said(lang: crate::house::i18n::Lang, vaults: &[(u64, Option<bool>)], name: &dyn Fn(u64) -> String) -> Vec<String> {
    use crate::house::i18n::{filln_in, get, Key};
    let on = |want: Option<bool>| {
        let mut chains: Vec<u64> = vaults.iter().filter(|(_, held)| *held == want).map(|(c, _)| *c).collect();
        chains.sort_unstable();
        chains.dedup();
        chains.into_iter().map(name).collect::<Vec<_>>().join(&get(lang, Key::ListJoin).0)
    };
    [(Some(false), Key::GoodsVaultUnheld), (None, Key::GoodsVaultUnread)].into_iter().map(|(want, k)| (on(want), k)).filter(|(names, _)| !names.is_empty()).map(|(names, k)| filln_in(lang, k, &[&names])).collect()
}

#[derive(Clone, Debug)]
pub enum Pass {
    Gas { rows: Vec<GasRow>, short: Vec<Short> },
}

struct Hold(Option<eravon_standard::call::Call>);

impl g1::Sender for Hold {
    fn send(&mut self, call: &eravon_standard::call::Call) -> Result<String, (String, String)> {
        self.0 = Some(call.clone());
        Err((g1::HELD.to_string(), String::new()))
    }

    fn sent(&self) -> Option<String> {
        None
    }
}

pub fn still_missing(last: &[eravon_goods::verdict::Miss], d: &Draft, chain: u64) -> Vec<eravon_goods::verdict::Miss> {
    let now = g1::local(d, chain);
    let checked = |c: &str| matches!(c, "name" | "price" | "token" | "cands" | "description" | "deliveryNote" | "seriesId" | "stage" | "stages" | "openWindow") || ["t1", "t2", "ladder."].iter().any(|p| c.starts_with(p));
    last.iter().filter(|m| !checked(&m.cell) || now.missing.iter().any(|x| x.cell == m.cell)).cloned().collect()
}

pub fn tab_of(cell: &str) -> usize {
    match cell {
        "t1" | "t1h" | "t1m" | "t2" | "t2h" | "t2m" | "deliveryNote" => 1,
        c if c.starts_with("ladder") => 2,
        "cands" => 3,
        _ => 0,
    }
}

fn publishable(pieces: &[(u64, Result<Saved, Said>)]) -> bool {
    !pieces.is_empty() && pieces.iter().all(|(_, r)| r.as_ref().is_ok_and(|sv| sv.verdict.formal()))
}

fn deposit_short(data: &str, addr: &str, now: u64, pieces: &[(u64, Result<Saved, Said>)]) -> Vec<Short> {
    let k = eravon_goods::sign::Signer::locked();
    pieces
        .iter()
        .filter_map(|(chain, r)| match eravon_goods::fund::cover(&local_ctx(data, addr, now, &k, *chain), r.as_ref().ok()?)? {
            eravon_goods::fund::Cover::Short { deposit, token, decimals, .. } => Some(Short { chain: *chain, deposit: deposit.to_dec(), token, decimals }),
            eravon_goods::fund::Cover::Unread(_) => None,
        })
        .collect()
}

pub fn home_opening(data: &str, addr: &str) -> eravon_goods::opening::Opening {
    eravon_goods::opening::of(None, &eravon_goods::opening::home(data, addr).unwrap_or_else(|_| eravon_goods::opening::factory()))
}

pub fn publish_chain(data: &str, addr: &str) -> u64 {
    match eravon_vault::store::home_settings(data, addr) {
        Ok(Some(h)) if !h.chains.is_empty() => eravon_vault::chains::publish_chain(&h),
        _ => crate::house::coin::here(data, addr),
    }
}

fn shown_of(data: &str, addr: &str, id: &str, now: u64) -> Shown {
    let order = crate::house::sync::chains_of(data, addr, crate::house::sync::TRADE);
    let group = g1::pieces_of(data, addr, id).map(|rows| g1::groups(rows, &order).into_iter().next());
    let (lead, group, every, pieces, waiting, state) = match group {
        Ok(Some(g)) => {
            let lead = g.lead_row().id.clone();
            let pieces: Vec<ShownPiece> = g.pieces.iter().map(|p| ShownPiece { chain: p.row.chain, id: p.row.id.clone(), state: p.state, view: g1::view(data, addr, &p.row.id, now).map_err(|e| Said::bad(e.name(), e.detail())) }).collect();
            (lead, g.id.clone(), g.every, pieces, g.waiting.clone(), (g.state, g.count, g.total))
        }
        _ => (id.to_string(), id.to_string(), false, Vec::new(), Vec::new(), (g1::PieceState::Draft, 0, 0)),
    };
    let hashes = pieces.iter().flat_map(|p| g1::terms_hashes(data, addr, &p.id).unwrap_or_default()).collect();
    let left = eravon_watch::limit::left_of(data, addr, &lead).filter(|l| *l != eravon_watch::limit::Left::Cap(l.n()));
    Shown {
        left,
        left_open: None,
        view: pieces.iter().find(|p| p.id == lead).map(|p| p.view.clone()).unwrap_or_else(|| g1::view(data, addr, &lead, now).map_err(|e| Said::bad(e.name(), e.detail()))),
        id: lead,
        group,
        every,
        pieces,
        waiting,
        state,
        qr_chain: None,
        qr: None,
        opened: None,
        copied: None,
        hashes,
        taken: None,
        regs: None,
        exported: None,
        inner: None,
        checked: None,
    }
}

fn piece_word(e: &Said, chain: u64) -> Said {
    Said::bad(&e.name, format!("{} · {}", crate::house::coin::chain_name(chain, None), e.detail))
}

fn first_bad(all: &[(u64, Result<(), Said>)]) -> Option<Said> {
    all.iter().find_map(|(c, r)| r.as_ref().err().map(|e| if all.len() > 1 { piece_word(e, *c) } else { e.clone() }))
}

impl Goods {
    pub fn blank(addr: &str) -> Goods {
        Goods { rows: Ok(Vec::new()), groups: Vec::new(), order: Vec::new(), names: Vec::new(), query: String::new(), stages: Vec::new(), shown: None, edit: None, said: None, swept: Vec::new(), ask: None, me: addr.to_string(), pass: None, bundle: None, bundle_again: None, bundle_refused: None, updates: None }
    }

    pub fn open(data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer) -> Goods {
        let mut g = Goods::blank(addr);
        g.sweep(data, addr, f, now, signer, &[]);
        g
    }

    pub fn read_on(data: &str, addr: &str, chain: u64, now: u64) -> Option<eravon_goods::resign::Read> {
        let k = eravon_goods::sign::Signer::locked();
        g1::sweep_read(&local_ctx(data, addr, now, &k, chain)).ok().flatten()
    }

    pub fn entered(slot: &mut Option<Goods>, addr: &str) {
        match slot.as_mut() {
            Some(g) if g.me.eq_ignore_ascii_case(addr) => {
                g.edit = None;
                g.shown = None;
            }
            _ => *slot = None,
        }
    }

    pub fn local(data: &str, addr: &str) -> Goods {
        let mut g = Goods::blank(addr);
        g.reload(data, addr);
        g
    }

    pub fn sweep(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, views: &[(u64, std::sync::Arc<eravon_chain::recall::Recall>)]) {
        let chains = crate::house::sync::chains_of(data, addr, crate::house::sync::TRADE);
        let k = eravon_goods::sign::Signer::locked();
        let regs: &[String] = &f.registries;
        let kept: Vec<(u64, Option<eravon_goods::resign::Read>)> = if views.is_empty() {
            eravon_chain::endpoints::each_chain_here(chains.iter().map(|c| (*c, ())).collect(), |chain, ()| g1::sweep_read(&g1::Ctx { registries: regs, ..local_ctx(data, addr, now, &k, chain) }), |_, _| ())
                .into_iter()
                .map(|(c, g)| (c, match g {
                    eravon_chain::endpoints::Got::Read(r) => r,
                    _ => None,
                }))
                .collect()
        } else {
            chains
                .iter()
                .map(|c| {
                    let view: Vec<std::sync::Arc<eravon_chain::recall::Recall>> = views.iter().filter(|(v, _)| v == c).map(|(_, r)| r.clone()).collect();
                    let read = || g1::sweep_read(&g1::Ctx { registries: regs, ..local_ctx(data, addr, now, &k, *c) }).ok().flatten();
                    if view.is_empty() {
                        return (*c, eravon_chain::recall::outside(read));
                    }
                    let kept = crate::house::refresh::draw(&view, read);
                    (*c, if view.iter().any(|v| v.missed()) { eravon_chain::recall::outside(read) } else { kept })
                })
                .collect()
        };
        self.swept.clear();
        for chain in chains {
            let read = kept.iter().find(|(c, _)| *c == chain).and_then(|(_, r)| r.as_ref());
            match g1::sweep_with(&ctx(data, addr, f, now, signer, chain), read) {
                Ok(x) => self.swept.extend(x),
                Err(e) => self.said = Some(piece_word(&Said::bad(e.name(), e.detail()), chain)),
            }
        }
        let _ = eravon_payways::ways::mark_swept(data, crate::house::seam::WRITER, now, addr);
        self.reload(data, addr);
        self.refresh(data, addr, now);
    }

    pub(super) fn reload(&mut self, data: &str, addr: &str) {
        self.order = crate::house::sync::chains_of(data, addr, crate::house::sync::TRADE);
        self.rows = g1::list(data, addr, &self.query).map_err(|e| Said::bad(e.name(), e.detail()));
        self.groups = self.rows.as_ref().map(|r| g1::groups(r.clone(), &self.order)).unwrap_or_default();
        self.names = g1::names(data, addr).unwrap_or_default();
        self.stages = eravon_goods::series::stages(data, addr);
    }

    pub fn series_known(&self) -> Vec<eravon_goods::series::Known> {
        let own = self.edit.as_ref().and_then(|e| e.id.clone());
        eravon_goods::series::known(&self.stages, own.as_deref())
    }

    fn refresh(&mut self, data: &str, addr: &str, now: u64) {
        let Some(old) = self.shown.take() else { return };
        let mut s = shown_of(data, addr, &old.id, now);
        s.regs = old.regs;
        s.exported = old.exported;
        s.inner = old.inner;
        s.qr = old.qr;
        s.qr_chain = old.qr_chain;
        s.copied = old.copied;
        s.opened = old.opened;
        s.checked = old.checked;
        s.left_open = old.left_open;
        self.shown = Some(s);
    }

    pub fn search(&mut self, data: &str, addr: &str, q: &str) {
        self.query = q.to_string();
        self.reload(data, addr);
    }

    pub fn set_left(&mut self, data: &str, addr: &str, now: u64, v: &str) {
        let Some(id) = self.shown.as_ref().map(|s| s.id.clone()) else { return };
        match eravon_watch::limit::set_on_page(data, seam::WRITER, addr, now, &id, v) {
            Ok(_) => {
                if let Some(s) = self.shown.as_mut() {
                    s.left_open = None;
                }
                self.said = None;
            }
            Err((n, d)) => self.said = Some(Said::bad(&n, d)),
        }
        self.refresh(data, addr, now);
    }

    pub fn show(&mut self, data: &str, addr: &str, id: &str, now: u64) {
        self.edit = None;
        self.shown = Some(shown_of(data, addr, id, now));
    }

    fn company_pieces(&self, data: &str, addr: &str) -> Vec<(u64, String)> {
        self.shown.as_ref().map(|s| s.pieces.iter().filter(|p| g1::company_version(data, addr, &p.id)).map(|p| (p.chain, p.id.clone())).collect()).unwrap_or_default()
    }

    pub fn company_check(&mut self, data: &str, addr: &str, now: u64, done_word: &str) {
        let k = eravon_goods::sign::Signer::locked();
        let mut rows_all: Vec<eravon_goods::company::Reg> = Vec::new();
        let mut all_clear = true;
        let mut bad: Option<Said> = None;
        for (chain, id) in self.company_pieces(data, addr) {
            match g1::company_check(&local_ctx(data, addr, now, &k, chain), &id) {
                Ok((rows, clear)) => {
                    all_clear &= clear;
                    rows_all.extend(rows);
                }
                Err(e) => {
                    all_clear = false;
                    bad.get_or_insert(piece_word(&Said::bad(e.name(), e.detail()), chain));
                }
            }
        }
        self.said = Some(match &bad {
            Some(e) => e.clone(),
            None if all_clear => Said::ok(done_word),
            None => Said::bad("E_GOODS_AWAITING", crate::fill!(crate::house::i18n::Key::GoodsAwaitCompany; rows_all.iter().map(|x| format!("{} {}", &x.digest[..10.min(x.digest.len())], x.state)).collect::<Vec<_>>().join(&crate::house::i18n::t(crate::house::i18n::Key::ListJoin)))),
        });
        self.refresh(data, addr, now);
        if let Some(s) = self.shown.as_mut() {
            s.regs = Some(match bad {
                Some(e) => Err(e),
                None => Ok(rows_all),
            });
        }
    }

    pub fn export_proposal(&mut self, data: &str, addr: &str, dir: &str, ok_word: &str) {
        self.export_proposal_as(data, addr, dir, ok_word, false);
    }

    pub fn ask_answer(&mut self, data: &str, addr: &str, go: bool, ok_word: &str) {
        let Some(a) = self.ask.take() else { return };
        if !go {
            self.said = Some(Said::ok(crate::house::i18n::t(crate::house::i18n::Key::SaidCanceled)));
            return;
        }
        if let crate::house::ask::Replay::Goods { dir, .. } = a.replay {
            self.export_proposal_as(data, addr, &dir, ok_word, true);
        }
    }

    fn export_proposal_as(&mut self, data: &str, addr: &str, dir: &str, ok_word: &str, confirmed: bool) {
        let ids: Vec<String> = match &self.shown {
            Some(s) => {
                let c: Vec<String> = s.pieces.iter().filter(|p| g1::company_version(data, addr, &p.id)).map(|p| p.id.clone()).collect();
                if c.is_empty() { vec![s.id.clone()] } else { c }
            }
            None => return,
        };
        for id in &ids {
            match g1::proposal_time(data, addr, id) {
                Ok(Some((bound, short))) if eravon_cli::company::asks(confirmed) => {
                    let say = eravon_cli::company::ask_say(bound, &short);
                    self.said = Some(crate::house::ask::said(&say));
                    self.ask = Some(crate::house::ask::TimeAsk { say, replay: crate::house::ask::Replay::Goods { id: id.clone(), dir: dir.to_string() } });
                    return;
                }
                Err(e) => {
                    self.said = Some(Said::bad(e.name(), e.detail()));
                    return;
                }
                _ => {}
            }
        }
        self.ask = None;
        let mut got: Vec<String> = Vec::new();
        let mut bad: Option<Said> = None;
        for id in &ids {
            match g1::export_proposal(data, addr, id, dir) {
                Ok(p) => got.push(p),
                Err(e) => {
                    bad.get_or_insert(Said::bad(e.name(), e.detail()));
                }
            }
        }
        let r = match bad {
            Some(e) => Err(e),
            None => Ok(got.join("\n")),
        };
        self.said = Some(match &r {
            Ok(p) => Said::ok(format!("{ok_word} · {p}")),
            Err(e) => e.clone(),
        });
        if let Some(s) = self.shown.as_mut() {
            s.exported = Some(r);
        }
    }

    pub fn back(&mut self) {
        self.shown = None;
    }

    pub fn copy(&mut self, chain: Option<u64>, ok_word: &str) -> Option<String> {
        let s = self.shown.as_mut()?;
        match s.link_on(chain) {
            Ok(l) => {
                s.copied = Some(l.clone());
                self.said = Some(Said::ok(ok_word));
                Some(l)
            }
            Err(x) => {
                self.said = Some(x);
                None
            }
        }
    }

    pub fn preview(&mut self, chain: Option<u64>) -> Option<String> {
        let s = self.shown.as_mut()?;
        match s.link_on(chain) {
            Ok(l) => {
                s.opened = Some(l.clone());
                Some(l)
            }
            Err(x) => {
                self.said = Some(x);
                None
            }
        }
    }

    pub fn qr(&mut self, chain: Option<u64>) {
        let Some(s) = self.shown.as_mut() else { return };
        match s.link_on(chain) {
            Ok(l) => {
                let fits = eravon_goods::link::qr_fits(&l);
                let modules = if fits {
                    match eravon_goods::link::qr_made(&l) {
                        Ok(m) => Some(m),
                        Err((n, d)) => {
                            self.said = Some(Said::bad(&n, d));
                            None
                        }
                    }
                } else {
                    None
                };
                s.qr_chain = chain.or_else(|| s.piece(None).ok().map(|p| p.chain));
                s.qr = Some(Qr { link: l, fits, modules, saved: None, image: None });
            }
            Err(x) => self.said = Some(x),
        }
    }

    pub fn qr_close(&mut self) {
        if let Some(s) = self.shown.as_mut() {
            s.qr = None;
            s.qr_chain = None;
        }
    }

    pub fn qr_save(&mut self, path: &str, ok_word: &str) {
        let Some(q) = self.shown.as_mut().and_then(|s| s.qr.as_mut()) else { return };
        let r = if std::fs::symlink_metadata(path).is_ok() {
            Err(Said::bad("E_OCCUPIED", path.to_string()))
        } else {
            eravon_goods::link::qr_png(&q.link, path).map(|n| (path.to_string(), n)).map_err(|(n, d)| Said::bad(&n, d))
        };
        self.said = Some(match &r {
            Ok(_) => Said::ok(ok_word),
            Err(x) => x.clone(),
        });
        q.saved = Some(r);
    }

    pub fn qr_copy(&mut self) {
        let Some(q) = self.shown.as_mut().and_then(|s| s.qr.as_mut()) else { return };
        let r = eravon_goods::link::qr_pixels(&q.link).map_err(|(n, d)| Said::bad(&n, d));
        if let Err(x) = &r {
            self.said = Some(x.clone());
        }
        q.image = Some(r);
    }

    fn live_pieces(&self) -> Vec<(u64, String)> {
        self.shown.as_ref().map(|s| s.pieces.iter().filter(|p| p.view.as_ref().is_ok_and(|v| !v.row.draft)).map(|p| (p.chain, p.id.clone())).collect()).unwrap_or_default()
    }

    pub fn set_listed(&mut self, data: &str, addr: &str, now: u64, on: bool, word: &str) {
        let k = eravon_goods::sign::Signer::locked();
        let mut each = self.live_pieces();
        if each.is_empty() {
            each = self.shown.as_ref().map(|s| vec![(s.piece(None).map(|p| p.chain).unwrap_or(0), s.id.clone())]).unwrap_or_default();
        }
        let all: Vec<(u64, Result<(), Said>)> = each.into_iter().map(|(chain, id)| (chain, g1::set_listed(&local_ctx(data, addr, now, &k, chain), &id, on).map_err(|e| Said::bad(e.name(), e.detail())))).collect();
        self.said = Some(first_bad(&all).unwrap_or_else(|| Said::ok(word)));
        self.reload(data, addr);
        self.refresh(data, addr, now);
    }

    pub fn delete(&mut self, data: &str, addr: &str, now: u64, word: &str) {
        let Some(s) = self.shown.as_ref() else { return };
        let k = eravon_goods::sign::Signer::locked();
        if let Some(live) = s.pieces.iter().find(|p| p.view.as_ref().is_ok_and(|v| !v.row.draft)) {
            let e = g1::Fault::NotDraft(live.id.clone());
            self.said = Some(Said::bad(e.name(), e.detail()));
            return;
        }
        let each: Vec<(u64, String)> = if s.pieces.is_empty() { vec![(0, s.id.clone())] } else { s.pieces.iter().map(|p| (p.chain, p.id.clone())).collect() };
        let all: Vec<(u64, Result<(), Said>)> = each.into_iter().map(|(chain, id)| (chain, g1::delete(&local_ctx(data, addr, now, &k, chain), &id).map_err(|e| Said::bad(e.name(), e.detail())))).collect();
        match first_bad(&all) {
            None => {
                self.said = Some(Said::ok(word));
                self.shown = None;
            }
            Some(e) => self.said = Some(e),
        }
        self.reload(data, addr);
    }

    pub fn new_one(&mut self, chain: u64) {
        self.edit = Some(GoodsEdit {
            chain,
            chains: vec![chain],
            every: false,
            id: None,
            draft: Draft::default(),
            tab: 0,
            last: None,
            pieces: Vec::new(),
            ask: None,
            dirty: false,
            stored: Draft::open(&Draft::default().seal(), chain),
            stored_chains: (vec![chain], false),
            piece_tokens: Vec::new(),
            piece_sets: Vec::new(),
            chain_cands: Vec::new(),
            stored_cands: Vec::new(),
            session: next_session(),
            saving: false,
            leave_after: None,
            home: eravon_goods::opening::of(None, &eravon_goods::opening::factory()),
            open_cells: None,
            orders_left: None,
            left_cell: None,
            fees_moved: None,
        });
    }

    pub fn open_one(&mut self, data: &str, addr: &str, id: &str) {
        let pieces = g1::pieces_of(data, addr, id).unwrap_or_default();
        let lead = g1::lead_of(&pieces, &crate::house::sync::chains_of(data, addr, crate::house::sync::TRADE)).map(|i| pieces[i].id.clone()).unwrap_or_else(|| id.to_string());
        let live: Vec<u64> = pieces.iter().filter(|r| !r.revoked).map(|r| r.chain).collect();
        let mut chains: Vec<u64> = if live.is_empty() { pieces.iter().map(|r| r.chain).collect() } else { live };
        let chain = g1::piece_chain(data, addr, &lead).unwrap_or_else(|_| crate::house::sync::chains_of(data, addr, crate::house::sync::TRADE)[0]);
        chains.retain(|c| *c != chain);
        chains.insert(0, chain);
        let every = pieces.iter().any(|r| r.every);
        let piece_sets = piece_sets(data, addr, &pieces);
        match g1::load_edit(data, addr, &lead) {
            Ok(d) => {
                let cands = g1::own_cands(data, addr, &pieces, &lead, &d.cands);
                let orders_left = eravon_watch::limit::editing(data, addr, Some(&lead), &d);
                self.edit = Some(GoodsEdit {
                    chain,
                    chains: chains.clone(),
                    every,
                    id: Some(lead),
                    stored: Some(d.clone()),
                    draft: d,
                    tab: 0,
                    last: None,
                    pieces: Vec::new(),
                    ask: None,
                    dirty: false,
                    stored_chains: (chains, every),
                    piece_tokens: Vec::new(),
                    piece_sets,
                    chain_cands: cands.clone(),
                    stored_cands: cands,
                    session: next_session(),
                    saving: false,
                    leave_after: None,
                    home: home_opening(data, addr),
                    open_cells: None,
                    orders_left,
                    left_cell: None,
            fees_moved: None,
                })
            }
            Err(e) => self.said = Some(Said::bad(e.name(), e.detail())),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn save(
        &mut self,
        data: &str,
        addr: &str,
        f: &Field,
        now: u64,
        signer: &eravon_goods::sign::Signer,
        ok_word: &str,
        draft_word: &str,
    ) {
        self.store(data, addr, f, now, signer, ok_word, draft_word, false);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn publish(
        &mut self,
        data: &str,
        addr: &str,
        f: &Field,
        now: u64,
        signer: &eravon_goods::sign::Signer,
        key: &crate::house::orders::Key,
        board: bool,
        ok_word: &str,
        draft_word: &str,
        screen: &Option<Vec<(u64, Vec<crate::house::seller::fees::Shown>)>>,
    ) {
        self.pass = None;
        if self.left_refused(data, addr) {
            return;
        }
        self.store(data, addr, f, now, signer, ok_word, draft_word, false);
        let Some(e) = self.edit.as_mut() else { return };
        if !publishable(&e.pieces) {
            if let Some(cell) = e.last.as_ref().and_then(|sv| sv.verdict.missing.first()).map(|m| m.cell.clone()) {
                e.tab = tab_of(&cell);
            }
            return;
        }
        if self.fees_moved(screen) {
            return;
        }
        let Some(e) = self.edit.as_mut() else { return };
        let short = deposit_short(data, addr, now, &e.pieces);
        self.store(data, addr, f, now, signer, ok_word, draft_word, true);
        if !board || !key.is_open() {
            return;
        }
        let ready = self.ready(data, addr);
        if ready.is_empty() {
            return;
        }
        let rows = self.gas_rows(data, addr, f, now, signer, &ready);
        if !rows.is_empty() {
            self.said = None;
            self.pass = Some(Pass::Gas { rows, short });
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn publish_now(
        &mut self,
        data: &str,
        addr: &str,
        f: &Field,
        now: u64,
        signer: &eravon_goods::sign::Signer,
        key: &crate::house::orders::Key,
        board: bool,
        ok_word: &str,
        draft_word: &str,
        screen: &Option<Vec<(u64, Vec<crate::house::seller::fees::Shown>)>>,
    ) {
        self.pass = None;
        if self.left_refused(data, addr) {
            return;
        }
        self.store(data, addr, f, now, signer, ok_word, draft_word, false);
        let Some(e) = self.edit.as_ref() else { return };
        if !publishable(&e.pieces) {
            return;
        }
        if self.fees_moved(screen) {
            return;
        }
        self.store(data, addr, f, now, signer, ok_word, draft_word, true);
        if !board || !key.is_open() {
            return;
        }
        let ready = self.ready(data, addr);
        self.post_all(data, addr, f, now, signer, key, ready, ok_word);
    }

    fn fees_moved(&mut self, screen: &Option<Vec<(u64, Vec<crate::house::seller::fees::Shown>)>>) -> bool {
        let Some(screen) = screen else { return false };
        let Some(e) = self.edit.as_mut() else { return true };
        let signing: Vec<(u64, Vec<eravon_goods::resolve::Fee>)> = e.pieces.iter().filter_map(|(c, r)| r.as_ref().ok().map(|sv| (*c, sv.resolved.fees.clone()))).collect();
        let moved = crate::house::seller::fees::moved(screen, &signing);
        if moved.is_empty() {
            e.fees_moved = None;
            return false;
        }
        let unseen = moved.iter().all(|(_, v)| v.iter().all(|s| s.quote.is_none()));
        e.fees_moved = Some(moved);
        e.tab = CONFIRM_TAB;
        self.said = Some(Said { tone: crate::house::seller::Tone::Bad, name: if unseen { eravon_goods::goods::E_GOODS_FEES_UNSEEN } else { eravon_goods::goods::E_GOODS_FEES_MOVED }.into(), detail: String::new() });
        true
    }

    pub fn post_ask(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, chain: Option<u64>) {
        self.pass = None;
        let unposted: Vec<(u64, String)> = self.shown.as_ref().map(|s| unposted(s, chain)).unwrap_or_default();
        if unposted.is_empty() {
            self.said = Some(Said::bad("E_GOODS_NOTHING", String::new()));
            return;
        }
        let rows = self.gas_rows(data, addr, f, now, signer, &unposted);
        self.pass = Some(Pass::Gas { rows, short: Vec::new() });
    }

    pub fn post_cancel(&mut self, unposted_word: &str) {
        if self.pass.take().is_some() {
            self.said = Some(Said { tone: crate::house::seller::Tone::Note, name: eravon_goods::link::E_GOODS_LINK_UNPOSTED.into(), detail: unposted_word.into() });
        }
    }

    fn ready(&self, data: &str, addr: &str) -> Vec<(u64, String)> {
        self.edit
            .as_ref()
            .map(|e| e.pieces.iter().filter_map(|(c, r)| r.as_ref().ok().filter(|sv| !sv.draft && sv.company_refused.is_none() && sv.pending.iter().any(|p| p == g1::POST) && !g1::company_version(data, addr, &sv.id)).map(|sv| (*c, sv.id.clone()))).collect())
            .unwrap_or_default()
    }

    pub fn sending(&self) -> Vec<(u64, String)> {
        match &self.pass {
            Some(Pass::Gas { rows, .. }) => rows.iter().map(|r| (r.chain, r.id.clone())).collect(),
            _ => Vec::new(),
        }
    }

    pub fn gas_rows(&self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, pieces: &[(u64, String)]) -> Vec<GasRow> {
        pieces
            .iter()
            .cloned()
            .map(|(chain, id)| {
                let c = ctx(data, addr, f, now, signer, chain);
                let mut hold = Hold(None);
                let _ = g1::post(&c, &id, &mut hold);
                let mut vault = eravon_goods::fund::elsewhere(data, addr).map(|f| (f, None));
                let got = match hold.0 {
                    None => Err(Said::bad("E_GOODS_NOTHING", id.clone())),
                    Some(call) => crate::house::orders::wire_on(data, addr, chain).and_then(|w| {
                        crate::house::gasusd::read_on(&w, now);
                        if let Some((fund, held)) = vault.as_mut() {
                            *held = eravon_goods::fund::registered(&w.t, &w.table, &w.logic, addr, fund);
                        }
                        eravon_cli::send::cost(&w, addr, &call, "0", &eravon_cli::send::Opts::default()).map_err(|e| Said::bad(e.name(), e.detail()))
                    }),
                };
                GasRow { chain, id, got, vault }
            })
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn publish_send(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, key: &crate::house::orders::Key, ok_word: &str) {
        let ready = self.sending();
        self.pass = None;
        if ready.is_empty() {
            self.said = Some(Said::bad("E_GOODS_NOTHING", String::new()));
            return;
        }
        self.post_all(data, addr, f, now, signer, key, ready, ok_word);
        if self.bundle.is_some() && reopens() {
            let said = self.said.clone();
            self.bundle_refresh(data, addr, f, now, signer);
            self.said = said;
        }
    }


    #[allow(clippy::too_many_arguments)]
    fn post_all(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, key: &crate::house::orders::Key, ready: Vec<(u64, String)>, ok_word: &str) {
        let mut said = self.said.clone();
        let mut bad: Option<Said> = None;
        let total = ready.len();
        for (chain, id) in ready {
            self.post_on(data, addr, f, now, signer, key, chain, &id, ok_word);
            match self.said.clone() {
                Some(x) if x.tone == crate::house::seller::Tone::Bad => {
                    bad.get_or_insert(if total > 1 { piece_word(&x, chain) } else { x });
                }
                Some(x) => said = Some(if total > 1 { Said::ok(ok_word) } else { x }),
                None => {}
            }
        }
        self.said = bad.or(said);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn post(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, key: &crate::house::orders::Key, chain: Option<u64>, ok_word: &str) {
        let got = self.shown.as_ref().ok_or_else(|| Said::bad("E_APP_SCRIPT", crate::house::seam::PL_KEY_UNOPENED)).and_then(|s| s.piece(chain).map(|p| (p.chain, p.id.clone())));
        match got {
            Ok((c, id)) => self.post_on(data, addr, f, now, signer, key, c, &id, ok_word),
            Err(e) => self.said = Some(e),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn post_on(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, key: &crate::house::orders::Key, chain: u64, id: &str, ok_word: &str) {
        let c = ctx(data, addr, f, now, signer, chain);
        let got = crate::house::orders::wire_on(data, addr, chain).and_then(|w| {
            let live = || signer.live();
            let mut send = crate::house::orders::GoodsSend { key, addr, w: &w, live: &live, last: None };
            g1::post(&c, id, &mut send).map_err(|e| { let (n, d) = e.said(); Said::bad(&n, d) })
        });
        self.said = Some(match got {
            Ok(p) => Said::ok(&format!("{ok_word} · {}", p.tx)),
            Err(s) => s,
        });
        self.reload(data, addr);
        self.refresh(data, addr, now);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn confirm_fees(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, ok_word: &str) {
        let each: Vec<(u64, String)> = self.shown.as_ref().map(|s| s.pieces.iter().filter(|p| p.view.as_ref().is_ok_and(|v| !v.fees_new.is_empty())).map(|p| (p.chain, p.id.clone())).collect()).unwrap_or_default();
        let all: Vec<(u64, Result<(), Said>)> = each
            .into_iter()
            .map(|(chain, id)| {
                let r = match g1::confirm_fees(&ctx(data, addr, f, now, signer, chain), &id) {
                    Ok(sv) if sv.pending.iter().all(|p| p == g1::POST) => Ok(()),
                    Ok(sv) => {
                        let (n, d) = sv.link_state.unwrap_or_else(|| ("E_GOODS_PENDING".into(), sv.pending.join(",")));
                        Err(Said::bad(&n, d))
                    }
                    Err(e) => Err(Said::bad(e.name(), e.detail())),
                };
                (chain, r)
            })
            .collect();
        self.said = Some(first_bad(&all).unwrap_or_else(|| Said::ok(ok_word)));
        self.reload(data, addr);
        self.refresh(data, addr, now);
    }

    #[allow(clippy::too_many_arguments)]
    #[allow(clippy::too_many_arguments)]
    pub fn revoke(&mut self, data: &str, addr: &str, now: u64, key: &crate::house::orders::Key, live: &dyn Fn() -> bool, word: &str, dir: Result<String, Said>, at_word: &str, blocked: &[(u64, String)]) {
        let k = eravon_goods::sign::Signer::locked();
        let each: Vec<(u64, String)> = self.shown.as_ref().map(revocable).unwrap_or_default();
        let mut all: Vec<(u64, Result<(), Said>)> = Vec::new();
        let mut done: Vec<String> = Vec::new();
        for (chain, id) in each {
            if let Some((_, why)) = blocked.iter().find(|(c, _)| *c == chain) {
                all.push((chain, Err(Said::bad("E_APP_WRITE", why.clone()))));
                continue;
            }
            let c = local_ctx(data, addr, now, &k, chain);
            if g1::company_version(data, addr, &id) {
                let got = dir.clone().and_then(|d| g1::revoke_proposal(&c, &id, &d).map_err(|e| Said::bad(e.name(), e.detail())));
                if let Ok(p) = &got {
                    done.push(format!("{at_word} · {p}"));
                    if let Some(s) = self.shown.as_mut() {
                        s.exported = Some(Ok(p.clone()));
                    }
                }
                all.push((chain, got.map(|_| ())));
                continue;
            }
            let got = revoke_piece(&c, key, live, &id);
            if let Ok(tx) = &got {
                done.push(format!("{word} · {tx}"));
            }
            all.push((chain, got.map(|_| ())));
        }
        self.said = Some(first_bad(&all).unwrap_or_else(|| Said::ok(&done.join("\n"))));
        self.reload(data, addr);
        self.refresh(data, addr, now);
    }

    fn left_refused(&mut self, data: &str, addr: &str) -> bool {
        let Some(e) = self.edit.as_ref() else { return false };
        match eravon_watch::limit::publishable(data, addr, e.id.as_deref(), &e.draft) {
            Ok(()) => false,
            Err((n, d)) => {
                self.said = Some(Said::bad(&n, d));
                true
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn store(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, ok_word: &str, draft_word: &str, publish: bool) {
        let Some(e) = self.edit.as_mut() else { return };
        if publish {
            e.dirty = g1::dirty(e.stored.as_ref(), &e.draft) || e.moved();
        }
        let make = |chain: u64| ctx(data, addr, f, now, signer, chain);
        let act = if publish { g1::Act::PublishNow } else { g1::Act::Save };
        let cands_on: Vec<(u64, Vec<String>)> = e.chain_cands.iter().filter(|(c, _)| e.chains.contains(c) && *c != e.chain).cloned().collect();
        match g1::save_group(&make, e.id.as_deref(), &e.draft, e.chain, &e.chains, e.every, &e.piece_tokens, &cands_on, act) {
            Ok((done, _)) => {
                let lead = done.iter().find(|d| d.chain == e.chain).or(done.first());
                let lead_saved = lead.and_then(|d| d.got.as_ref().ok().cloned());
                let bad = done.iter().find_map(|d| d.got.as_ref().err().map(|x| (d.chain, Said::bad(x.name(), x.detail()))));
                e.pieces = done.iter().map(|d| (d.chain, d.got.clone().map_err(|x| Said::bad(x.name(), x.detail())))).collect();
                if bad.is_none() {
                    e.piece_tokens.clear();
                }
                if let Some(id) = done.iter().find_map(|d| d.id.clone()) {
                    e.piece_sets = piece_sets(data, addr, &g1::pieces_of(data, addr, &id).unwrap_or_default());
                }
                self.said = Some(match (&bad, &lead_saved) {
                    (Some((c, x)), _) => if done.len() > 1 { piece_word(x, *c) } else { x.clone() },
                    (None, Some(sv)) if sv.draft || done.iter().any(|d| d.got.as_ref().is_ok_and(|s| s.draft)) => Said { tone: crate::house::seller::Tone::Note, name: "draft".into(), detail: draft_word.into() },
                    _ => Said::ok(ok_word),
                });
                if let Some(sv) = lead_saved {
                    e.id = Some(sv.id.clone());
                    e.last = Some(sv);
                }
                e.stored = g1::stored(data, addr, e.id.as_deref());
                e.orders_left = eravon_watch::limit::editing(data, addr, e.id.as_deref(), &e.draft);
                e.stored_chains = (e.chains.clone(), e.every);
                if bad.is_none() {
                    e.stored_cands = cands_on;
                }
            }
            Err(x) => self.said = Some(Said::bad(x.name(), x.detail())),
        }
        self.reload(data, addr);
        self.refresh(data, addr, now);
    }

    pub fn dirty(&self) -> bool {
        self.edit.as_ref().is_some_and(|e| g1::dirty(e.stored.as_ref(), &e.draft) || e.moved())
    }

    pub fn mark_dirty(&mut self) {
        let d = self.dirty();
        if let Some(e) = self.edit.as_mut() {
            e.dirty = d;
        }
    }

    pub(crate) fn request_leave(&mut self, to: Leave) -> bool {
        if self.edit.is_none() {
            return true;
        }
        if let Some(e) = self.edit.as_mut().filter(|e| e.saving) {
            e.leave_after = Some(to);
            return false;
        }
        if self.dirty() {
            if let Some(e) = self.edit.as_mut() {
                e.ask = Some(to);
            }
            return false;
        }
        self.edit = None;
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub fn answer(
        &mut self,
        data: &str,
        addr: &str,
        f: &Field,
        now: u64,
        signer: &eravon_goods::sign::Signer,
        a: &str,
        ok_word: &str,
        draft_word: &str,
    ) -> Option<Leave> {
        let to = self.edit.as_ref().and_then(|e| e.ask.clone())?;
        match a {
            "save" => {
                self.save(data, addr, f, now, signer, ok_word, draft_word);
                if self.dirty() {
                    if let Some(e) = self.edit.as_mut() {
                        e.ask = None;
                    }
                    return None;
                }
                self.edit = None;
                Some(to)
            }
            "discard" => {
                self.edit = None;
                Some(to)
            }
            _ => {
                if let Some(e) = self.edit.as_mut() {
                    e.ask = None;
                }
                None
            }
        }
    }

    pub fn rows(&self) -> Out {
        let mut m = vec![(
            "rows",
            match &self.rows {
                Ok(list) => Out::A(
                    list.iter()
                        .map(|r| {
                            Out::O(vec![
                                ("candNames", Out::A(r.cands.iter().map(|n| Out::S(n.clone())).collect())),
                                ("cands", Out::N(r.cands.len() as u64)),
                                ("chainId", Out::N(r.chain)),
                                ("description", Out::S(r.description.clone())),
                                ("draft", Out::B(r.draft)),
                                ("group", Out::S(r.group.clone())),
                                ("id", Out::S(r.id.clone())),
                                ("listed", Out::B(r.listed)),
                                ("name", Out::S(r.name.clone())),
                                ("pending", Out::A(r.pending.iter().map(|p| Out::S(p.clone())).collect())),
                                ("price", Out::S(r.price.clone())),
                                ("token", Out::S(r.token.clone())),
                                ("updatedAt", Out::N(r.updated)),
                                ("version", Out::N(r.version)),
                            ])
                        })
                        .collect(),
                ),
                Err(s) => s.out(),
            },
        )];
        m.push(("groups", Out::A(self.groups.iter().map(group_out).collect())));
        if let Some(e) = &self.edit {
            let mut x = vec![
                ("chain", Out::N(e.chain)),
                ("chains", Out::A(e.chains.iter().map(|c| Out::N(*c)).collect())),
                ("dirty", Out::B(e.dirty)),
                ("draft", draft_out(&e.draft)),
                ("everyChain", Out::B(e.every)),
                ("id", Out::S(e.id.clone().unwrap_or_default())),
                ("pieces", Out::A(e.pieces.iter().map(|(c, r)| piece_saved_out(*c, r)).collect())),
                ("tab", Out::N(e.tab as u64)),
            ];
            if let Some(a) = &e.ask {
                x.push(("ask", Out::S(a.name())));
            }
            if let Some(l) = e.orders_left {
                x.push(("ordersLeft", orders_left_out(l)));
            }
            if let Some(sv) = &e.last {
                let mut l = vec![
                    ("cells", sv.verdict.rows()),
                    ("draft", Out::B(sv.draft)),
                    (
                        "excluded",
                        Out::A(
                            sv.resolved
                                .excluded
                                .iter()
                                .map(|o| Out::O(vec![("address", Out::S(o.address.clone())), ("detail", Out::S(o.detail.clone())), ("name", Out::S(o.name.clone()))]))
                                .collect(),
                        ),
                    ),
                    (
                        "guilds",
                        Out::A(
                            sv.resolved
                                .guilds
                                .iter()
                                .map(|g| {
                                    Out::O(vec![
                                        ("amanahHash", Out::S(g.amanah_hash.clone())),
                                        ("panelHash", Out::S(g.panel_hash.clone())),
                                        ("pointer", Out::S(g.pointer.clone())),
                                        ("seq", Out::N(g.seq)),
                                    ])
                                })
                                .collect(),
                        ),
                    ),
                    (
                        "judges",
                        Out::A(
                            sv.resolved
                                .judges
                                .iter()
                                .map(|j| {
                                    let mut r = vec![("amanahHash", Out::S(j.amanah_hash.clone())), ("judge", Out::S(j.judge.clone()))];
                                    if let Some(src) = &j.source {
                                        r.push(("source", Out::S(src.clone())));
                                    }
                                    Out::O(r)
                                })
                                .collect(),
                        ),
                    ),
                    ("fees", Out::A(sv.resolved.fees.iter().map(fee_out).collect())),
                    ("version", Out::N(sv.version)),
                ];
                if let Some(h) = &sv.terms_hash {
                    l.push(("termsHash", Out::S(h.clone())));
                }
                if let Some(k) = &sv.link {
                    l.push(("link", Out::S(k.clone())));
                }
                if let Some((n, d)) = &sv.company_refused {
                    l.push(("companyRefused", Out::O(vec![("detail", Out::S(d.clone())), ("name", Out::S(n.clone()))])));
                }
                if let Some((n, d)) = &sv.link_state {
                    l.push(("linkState", Out::O(vec![("detail", Out::S(d.clone())), ("name", Out::S(n.clone()))])));
                }
                l.push(("pending", Out::A(sv.pending.iter().map(|p| Out::S(p.clone())).collect())));
                x.push(("last", Out::O(l)));
            }
            m.push(("edit", Out::O(x)));
        }
        if let Some(Out::O(b)) = super::bundle::out(self) {
            m.extend(b);
        }
        m.push(("query", Out::S(self.query.clone())));
        if let Some(s) = &self.shown {
            m.push(("shown", shown_out(s)));
        }
        m.push((
            "swept",
            Out::A(
                self.swept
                    .iter()
                    .map(|(id, why, done)| {
                        Out::O(vec![
                            ("done", Out::B(*done)),
                            ("id", Out::S(id.clone())),
                            ("why", Out::A(why.iter().map(|w| Out::S(w.clone())).collect())),
                        ])
                    })
                    .collect(),
            ),
        ));
        if let Some(x) = crate::house::ask::out(&self.ask) {
            m.push(("timeAsk", x));
        }
        if let Some(u) = &self.updates {
            m.push(("relist", super::relist::out(u)));
        }
        if let Some(s) = &self.said {
            m.push(("said", s.out()));
        }
        m.sort_by(|a, b| a.0.cmp(b.0));
        Out::O(m)
    }
}

pub(super) fn ctx<'a>(data: &'a str, addr: &'a str, f: &'a Field, now: u64, signer: &'a eravon_goods::sign::Signer, chain: u64) -> g1::Ctx<'a> {
    g1::Ctx { data, writer: seam::WRITER, now, me: addr, registries: &f.registries, signer, route: eravon_watch::wire_parts(data, addr, chain), chain, mark: None }
}

pub(crate) fn revoke_piece(c: &g1::Ctx<'_>, key: &crate::house::orders::Key, live: &dyn Fn() -> bool, id: &str) -> Result<String, Said> {
    crate::house::orders::wire_on(c.data, c.me, c.chain).and_then(|w| {
        let mut send = crate::house::orders::GoodsSend { key, addr: c.me, w: &w, live, last: None };
        g1::revoke(c, id, &mut send).map_err(|e| {
            let (n, d) = e.said();
            Said::bad(&n, d)
        })
    })
}

pub(crate) fn local_ctx<'a>(data: &'a str, addr: &'a str, now: u64, signer: &'a eravon_goods::sign::Signer, chain: u64) -> g1::Ctx<'a> {
    g1::Ctx { data, writer: seam::WRITER, now, me: addr, registries: &[], signer, route: eravon_watch::wire_parts(data, addr, chain), chain, mark: None }
}

fn group_out(g: &g1::Group) -> Out {
    let lead = g.lead_row();
    let mut chains: Vec<Out> = g.pieces.iter().map(|p| Out::O(vec![("chainId", Out::N(p.row.chain)), ("id", Out::S(p.row.id.clone())), ("state", Out::S(p.state.word().into()))])).collect();
    chains.extend(g.waiting.iter().map(|c| Out::O(vec![("chainId", Out::N(*c)), ("state", Out::S(g1::PieceState::Waiting.word().into()))])));
    Out::O(vec![
        ("chains", Out::A(chains)),
        ("count", Out::N(g.count as u64)),
        ("everyChain", Out::B(g.every)),
        ("group", Out::S(g.id.clone())),
        ("lead", Out::S(lead.id.clone())),
        ("name", Out::S(lead.name.clone())),
        ("state", Out::S(g.state.word().into())),
        ("total", Out::N(g.total as u64)),
    ])
}

fn piece_saved_out(chain: u64, r: &Result<Saved, Said>) -> Out {
    match r {
        Ok(sv) => {
            let mut m = vec![
                ("cells", sv.verdict.rows()),
                ("chainId", Out::N(chain)),
                ("draft", Out::B(sv.draft)),
                ("excluded", Out::A(sv.resolved.excluded.iter().map(|o| Out::O(vec![("address", Out::S(o.address.clone())), ("detail", Out::S(o.detail.clone())), ("name", Out::S(o.name.clone()))])).collect())),
                ("fees", Out::A(sv.resolved.fees.iter().map(fee_out).collect())),
                ("id", Out::S(sv.id.clone())),
                ("pending", Out::A(sv.pending.iter().map(|p| Out::S(p.clone())).collect())),
                ("version", Out::N(sv.version)),
            ];
            if let Some((n, d)) = &sv.link_state {
                m.push(("linkState", Out::O(vec![("detail", Out::S(d.clone())), ("name", Out::S(n.clone()))])));
            }
            m.sort_by(|a, b| a.0.cmp(b.0));
            Out::O(m)
        }
        Err(e) => Out::O(vec![("chainId", Out::N(chain)), ("refused", e.out())]),
    }
}

pub(crate) fn orders_left_out(l: eravon_watch::limit::Left) -> Out {
    eravon_cli::shared::orders_left(l)
}

pub(super) fn shown_out(s: &Shown) -> Out {
    let mut m = vec![("id", Out::S(s.id.clone()))];
    if let Some(l) = s.left {
        m.push(("ordersLeft", orders_left_out(l)));
    }
    let pieces: Vec<Out> = s
        .pieces
        .iter()
        .map(|p| {
            let mut x = vec![("chainId", Out::N(p.chain)), ("id", Out::S(p.id.clone())), ("state", Out::S(p.state.word().into()))];
            if let Ok(v) = &p.view {
                x.push(("draft", Out::B(v.row.draft)));
                x.push(("link", Out::S(v.current_link().map(|l| l.link.clone()).unwrap_or_default())));
                x.push(("linkState", Out::S(v.link_state.clone())));
                x.push(("linksEnded", Out::N(v.rekeyed as u64)));
                x.push(("listed", Out::B(v.row.listed)));
                x.push(("pending", Out::A(v.pending.iter().map(|q| Out::S(q.clone())).collect())));
                x.push(("revoked", Out::S(v.revoked.clone().unwrap_or_default())));
                x.push(("version", Out::N(v.row.version)));
                if let Some(f) = &v.fault {
                    x.push(("sendFault", Out::O(vec![("detail", Out::S(f.detail.clone())), ("kind", Out::S(f.kind.word().into())), ("name", Out::S(f.name.clone()))])));
                }
                let cur = v.current_link().map(|c| c.link.clone());
                x.push(("older", Out::A(v.links.iter().filter(|l| Some(&l.link) != cur.as_ref()).map(|l| Out::S(l.link.clone())).collect())));
            }
            x.sort_by(|a, b| a.0.cmp(b.0));
            Out::O(x)
        })
        .chain(s.waiting.iter().map(|c| Out::O(vec![("chainId", Out::N(*c)), ("state", Out::S(g1::PieceState::Waiting.word().into()))])))
        .collect();
    m.push(("group", Out::O(vec![("everyChain", Out::B(s.every)), ("id", Out::S(s.group.clone())), ("pieces", Out::A(pieces)), ("state", Out::S(s.state.0.word().into())), ("stateCount", Out::N(s.state.1 as u64)), ("total", Out::N(s.state.2 as u64))])));
    if let Some(c) = s.qr_chain {
        m.push(("qrChain", Out::N(c)));
    }
    if let Some(i) = &s.inner {
        m.push(("inner", Out::S(i.word().into())));
        if let crate::house::seller::GoodsInner::Lapse(c) = i {
            m.push(("lapseOf", Out::S(c.clone())));
        }
    }
    if let Some(c) = &s.checked {
        m.push(("checked", match c {
            Ok(n) => Out::O(vec![("name", Out::S(n.clone()))]),
            Err(x) => Out::O(vec![("refused", x.out())]),
        }));
    }
    match &s.view {
        Err(x) => m.push(("view", x.out())),
        Ok(v) => {
            m.push(("draft", Out::B(v.row.draft)));
            m.push(("editing", Out::B(v.editing)));
            m.push(("listed", Out::B(v.row.listed)));
            m.push(("name", Out::S(v.row.name.clone())));
            m.push(("price", Out::S(v.row.price.clone())));
            m.push(("revoked", Out::S(v.revoked.clone().unwrap_or_default())));
            m.push(("linkState", Out::S(v.link_state.clone())));
            m.push(("pending", Out::A(v.pending.iter().map(|p| Out::S(p.clone())).collect())));
            m.push(("feesSigned", Out::A(v.fees_signed.iter().map(fee_out).collect())));
            if !v.fees_new.is_empty() {
                m.push(("feesNew", Out::A(v.fees_new.iter().map(fee_out).collect())));
            }
            m.push((
                "links",
                Out::A(
                    v.links
                        .iter()
                        .map(|l| {
                            Out::O(vec![
                                ("bytes", Out::N(l.link.len() as u64)),
                                ("expiry", Out::N(l.expiry)),
                                ("link", Out::S(l.link.clone())),
                                ("postedTx", Out::S(l.posted_tx.clone())),
                                ("qrFits", Out::B(eravon_goods::link::qr_fits(&l.link))),
                                ("version", Out::N(l.version)),
                            ])
                        })
                        .collect(),
                ),
            ));
            m.push(("version", Out::N(v.row.version)));
            if let Some((g, _)) = s.texts() {
                m.push(("goodsRefs", crate::house::case::refs_out(&eravon_goods::refs::read(&g))));
            }
            m.push((
                "lapses",
                Out::A(
                    s.lapses()
                        .iter()
                        .map(|(c, r)| match r {
                            Ok(x) => Out::O(vec![("candidate", Out::S(c.clone())), ("terms", crate::house::case::lapse_out(x, c.starts_with("galeed:")))]),
                            Err(e) => Out::O(vec![("candidate", Out::S(c.clone())), ("refused", Out::S(e.clone()))]),
                        })
                        .collect(),
                ),
            ));
            if let Some((state, address, digests)) = &v.company {
                m.push((
                    "company",
                    Out::O(vec![
                        ("address", Out::S(address.clone())),
                        ("awaiting", Out::B(v.awaiting_company())),
                        ("digests", Out::A(digests.iter().map(|d| Out::S(d.clone())).collect())),
                        ("state", Out::S(state.clone())),
                    ]),
                ));
            }
        }
    }
    match &s.regs {
        Some(Ok(rows)) => m.push((
            "regs",
            Out::A(rows.iter().map(|x| Out::O(vec![("digest", Out::S(x.digest.clone())), ("state", Out::S(x.state.clone())), ("why", Out::S(x.why.clone()))])).collect()),
        )),
        Some(Err(e)) => m.push(("regs", e.out())),
        None => {}
    }
    match &s.exported {
        Some(Ok(p)) => m.push(("exported", Out::S(p.clone()))),
        Some(Err(e)) => m.push(("exported", e.out())),
        None => {}
    }
    if let Some(q) = &s.qr {
        let mut x = vec![("fits", Out::B(q.fits)), ("side", Out::N(q.modules.as_ref().map_or(0, |(n, _)| *n as u64)))];
        match &q.saved {
            Some(Ok((p, n))) => x.push(("saved", Out::O(vec![("path", Out::S(p.clone())), ("px", Out::N(*n as u64))]))),
            Some(Err(e)) => x.push(("saved", e.out())),
            None => {}
        }
        match &q.image {
            Some(Ok((side, px))) => x.push(("image", Out::O(vec![("bytes", Out::N(px.len() as u64)), ("px", Out::N(*side as u64))]))),
            Some(Err(e)) => x.push(("image", e.out())),
            None => {}
        }
        m.push(("qr", Out::O(x)));
    }
    if let Some(o) = &s.opened {
        m.push(("opened", Out::S(o.clone())));
    }
    if let Some(c) = &s.copied {
        m.push(("copied", Out::S(c.clone())));
    }
    match &s.taken {
        Some(Ok(v)) => m.push(("taken", Out::A(v.iter().map(|x| Out::S(x.clone())).collect()))),
        Some(Err(e)) => m.push(("taken", e.out())),
        None => {}
    }
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

pub(crate) fn draft_out(d: &Draft) -> Out {
    let st = |x: &str| Out::S(x.to_string());
    let own = [
        (eravon_goods::draft::AUTO_OPEN, d.auto_open.map(Out::B)),
        (eravon_goods::draft::BUYER_MAY_OPEN, d.buyer_may_open.map(Out::B)),
        (eravon_goods::draft::OPEN_WINDOW, d.open_window.map(Out::N)),
        (eravon_goods::draft::LIMIT_ORDERS, d.limit_orders.then_some(Out::B(true))),
        (eravon_goods::draft::MAX_ORDERS, d.max_orders.map(Out::N)),
    ];
    let mut m = vec![
        ("cands", Out::A(d.cands.iter().map(|c| st(c)).collect())),
        ("deliveryNote", st(&d.delivery_note)),
        ("deliveryPrivate", Out::B(d.delivery_private)),
        ("description", st(&d.description)),
        ("goodsPrivate", Out::B(d.goods_private)),
        ("goodsRefs", crate::house::case::refs_out(&d.refs())),
        ("ladder", Out::A(d.ladder.iter().map(|t| Out::O(vec![("name", st(&t.name)), ("pct", st(&t.pct))])).collect())),
        ("name", st(&d.name)),
        ("price", st(&d.price)),
        ("t1", st(&d.t1)),
        ("t1h", st(&d.t1h)),
        ("t1m", st(&d.t1m)),
        ("t2", st(&d.t2)),
        ("t2h", st(&d.t2h)),
        ("t2m", st(&d.t2m)),
        ("token", st(&d.token)),
    ];
    m.extend(own.into_iter().filter_map(|(k, v)| v.map(|v| (k, v))));
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

fn fee_out(f: &eravon_goods::resolve::Fee) -> Out {
    let mut r = vec![("amount", Out::S(f.amount.to_dec())), ("candidate", Out::S(f.candidate.clone())), ("token", Out::S(f.token.clone()))];
    match &f.priced {
        Ok(q) => {
            r.push(("deposit", Out::S(q.deposit.to_dec())));
            r.push(("lf", Out::S(q.lf.to_dec())));
            r.push(("premium", Out::S(q.premium.to_dec())));
            r.push(("pricedAtOpen", Out::B(q.rate.is_some())));
            if let Some(x) = &q.rate {
                r.push(("rateAt", Out::N(x.rate_at)));
            }
        }
        Err((n, d)) => r.push(("why", Out::O(vec![("detail", Out::S(d.clone())), ("name", Out::S(n.clone()))]))),
    }
    r.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(r)
}

pub fn list_line(body: &str) -> String {
    use crate::md::Block;
    let blocks = crate::md::blocks(body);
    let para = blocks.iter().find_map(|b| match b {
        Block::Para(s) => Some(s.clone()),
        _ => None,
    });
    let first = para.or_else(|| {
        blocks.into_iter().find_map(|b| match b {
            Block::Heading(_, s) | Block::Item(s) | Block::Quote(s) | Block::Para(s) => Some(s),
            Block::Row(cells) => Some(cells.join(" ")),
            Block::Blank => None,
        })
    });
    first.map(|s| s.replace("**", "").replace('`', "").trim().to_string()).unwrap_or_default()
}

#[cfg(test)]
mod cands_by_chain {
    const B: &str = "0x00000000000000000000000000000000000000b1";

    fn edit(chains: &[u64]) -> super::GoodsEdit {
        let mut g = super::Goods::blank("0x00000000000000000000000000000000000000aa");
        g.new_one(chains[0]);
        let mut e = g.edit.expect("open");
        e.chains = chains.to_vec();
        e.stored_chains = (chains.to_vec(), false);
        e
    }

    #[test]
    fn a_candidate_ticked_without_naming_a_chain_ends_the_same_on_every_chain() {
        let mut e = edit(&[1, 10]);
        e.toggle_on(Some(1), B);
        assert_eq!((e.cands_on(1).len(), e.cands_on(10).len()), (1, 0));
        e.toggle_on(None, B);
        assert!(e.cands_on(1).is_empty() && e.cands_on(10).is_empty(), "victim: a seller ticking a judge off through the door finds it ticked on where it was off: {:?} {:?}", e.cands_on(1), e.cands_on(10));
        e.toggle_on(None, B);
        assert!(e.cands_on(1) == [B] && e.cands_on(10) == [B], "ticked on: on every chain");
    }

    #[test]
    fn ticking_on_another_chain_and_back_is_no_change_to_save() {
        let mut e = edit(&[1, 10]);
        assert!(!e.moved());
        e.toggle_on(Some(10), B);
        assert!(e.moved(), "a pick of its own on the second chain is a change");
        e.toggle_on(Some(10), B);
        assert!(!e.moved(), "victim: a seller asked whether to save a change that is not there: {:?}", e.chain_cands);
        e.toggle_on(Some(1), B);
        e.toggle_on(Some(1), B);
        assert!(!e.moved());
    }
}

#[cfg(test)]
mod left_out_says_why {
    use crate::house::i18n::Lang;

    #[test]
    fn a_candidate_kept_out_of_the_terms_says_why_in_the_pages_language() {
        let x = |name: &str| eravon_goods::resolve::Excluded { address: "0xab".into(), name: name.into(), detail: "0xab 暂停接单".into() };
        let rows = super::left_out(Lang::En, &[x("E_GOODS_NOT_ACCEPTING")]);
        assert_eq!(rows, vec![("0xab".to_string(), crate::house::refusal::what(Lang::En, "E_GOODS_NOT_ACCEPTING").expect("in the table"))]);
        assert!(!rows[0].1.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)), "{rows:?}");
        assert_eq!(super::left_out(Lang::Zh, &[x("E_GOODS_NOT_ACCEPTING")])[0].1, crate::house::refusal::what(Lang::Zh, "E_GOODS_NOT_ACCEPTING").expect("in the table"), "a Chinese page too says the table's words, not the sentence with the address");
        for n in ["E_GOODS_NOT_ACCEPTING", "E_GOODS_LEDGER_UNREAD", "E_GOODS_NOT_IN_TABLE", "E_GOODS_NO_QUOTE", "E_GOODS_QUOTE_UNREAD"] {
            for lang in [Lang::Zh, Lang::En] {
                assert!(crate::house::refusal::what(lang, n).is_some_and(|w| !w.is_empty()) && crate::house::refusal::next(lang, n).is_some_and(|w| !w.is_empty()), "{n} {lang:?}");
            }
        }
    }
}

pub(crate) fn image_check(goods: Option<&str>, bytes: &[u8]) -> Result<String, Said> {
    match goods.map(|g| eravon_goods::refs::read(g).refs) {
        Some(refs) if !refs.images.is_empty() => match eravon_goods::refs::check(&refs, bytes) {
            Some(i) => Ok(i.name.clone()),
            None => Err(Said::bad("E_GOODS_IMAGE_DIFFERS", crate::house::i18n::t(crate::house::i18n::Key::ErrEGOODSIMAGEDIFFERS))),
        },
        _ => Err(Said::bad("E_GOODS_NO_IMAGES", crate::house::i18n::t(crate::house::i18n::Key::ErrEGOODSNOIMAGES))),
    }
}

#[cfg(test)]
mod qr_way_out {
    use super::*;

    #[test]
    fn the_list_takes_one_plain_line_of_a_description_written_in_headings_and_items() {
        let said = list_line("### 规格\n\n- **重量** 3 克\n- 颜色:黑\n\n正文一段。");
        assert_eq!(said, "正文一段。");
        assert!(!said.contains('\n') && !said.contains('#') && !said.contains("- "), "{said}");
        assert_eq!(list_line("\n\n- **重量** 3 克\n- 颜色"), "重量 3 克");
        assert_eq!(list_line("  \n"), "");
    }

    fn with_qr(link: &str) -> Goods {
        let shown = Shown {
            id: "g1".into(),
            group: "g1".into(),
            every: false,
            pieces: Vec::new(),
            waiting: Vec::new(),
            state: (g1::PieceState::Draft, 0, 0),
            qr_chain: None,
            view: Err(Said::bad("E_TEST", "not read")),
            qr: Some(Qr { link: link.into(), fits: true, modules: None, saved: None, image: None }),
            opened: None,
            copied: None,
            hashes: Vec::new(),
            taken: None,
            regs: None,
            exported: None,
            inner: None,
            checked: None,
            left: None,
            left_open: None,
        };
        Goods { shown: Some(shown), ..Goods::blank("") }
    }

    #[test]
    fn a_save_where_that_name_is_taken_is_refused_and_overwrites_nothing() {
        let dir = std::env::temp_dir().join(format!("eravon-qr-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp folder");
        let at = crate::house::seam::qr_file(&dir.display().to_string(), "g1", 3);
        assert_eq!(std::path::Path::new(&at).file_name().and_then(|n| n.to_str()), Some("g1-v3.png"));
        let mut g = with_qr("eravon://open?e=abc");
        g.qr_save(&at, "saved");
        assert!(matches!(g.shown.as_ref().and_then(|s| s.qr.as_ref()).and_then(|q| q.saved.as_ref()), Some(Ok(_))), "{:?}", g.said);
        let first = std::fs::read(&at).expect("the image is there");
        std::fs::write(&at, b"an earlier picture").expect("stand-in");
        g.qr_save(&at, "saved");
        assert_eq!(g.said.as_ref().map(|s| s.name.as_str()), Some("E_OCCUPIED"));
        assert_eq!(std::fs::read(&at).expect("still there"), b"an earlier picture");
        assert!(first.starts_with(b"\x89PNG"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_copied_image_is_the_saved_one_and_the_step_claims_nothing() {
        let link = "eravon://open?e=abc";
        let mut g = with_qr(link);
        g.qr_copy();
        assert!(g.said.is_none());
        let image = g.shown.as_ref().and_then(|s| s.qr.as_ref()).and_then(|q| q.image.clone());
        let want = eravon_goods::link::qr_pixels(link).expect("fits");
        assert_eq!(image, Some(Ok(want.clone())));
        assert_eq!(want.1.len(), want.0 * want.0);
    }
}

crate::house::merge::lands!(Goods {
    whole: [me],
    data: [rows, groups, order, names, stages, swept, ask],
    page: [query, shown, pass, bundle, bundle_again, bundle_refused, updates],
    keyed(|_: &Goods| ()): [],
    nested: [edit],
    said: [said],
});

#[cfg(test)]
mod pass_tests {
    use eravon_terms::u256::U256;

    fn fee(deposit: Option<u64>, token: &str) -> eravon_goods::resolve::Fee {
        eravon_goods::resolve::Fee {
            candidate: "0x00000000000000000000000000000000000000d1".into(),
            quote: String::new(),
            token: token.into(),
            decimals: Some(6),
            amount: U256::from_u64(100),
            priced: match deposit {
                Some(d) => Ok(eravon_standard::precheck::Quoted { premium: U256::ZERO, lf: U256::ZERO, deposit: U256::from_u64(d), rate: None }),
                None => Err(("E_GOODS_NO_QUOTE".into(), "没有报价".into())),
            },
        }
    }

    fn saved(draft: bool, missing: bool) -> eravon_goods::goods::Saved {
        let mut verdict = eravon_goods::verdict::Verdict::default();
        if missing {
            verdict.miss("price", "E_GOODS_FORM", "要填价格");
        }
        eravon_goods::goods::Saved { id: "p1".into(), chain: 1, draft, version: 1, terms_hash: None, verdict, resolved: eravon_goods::resolve::Resolved::default(), link: None, link_state: None, company_refused: None, pending: Vec::new() }
    }

    #[test]
    fn a_cell_filled_after_publish_was_pressed_leaves_the_banner_and_its_frame_at_once() {
        let miss = |cell: &str| eravon_goods::verdict::Miss { cell: cell.into(), name: "E_GOODS_EMPTY".into(), detail: String::new() };
        let mut d = eravon_goods::draft::Draft::default();
        let last = vec![miss("name"), miss("price"), miss("chainOnly")];
        assert_eq!(super::still_missing(&last, &d, 1), last, "nothing filled: the banner as the press left it");
        assert!(d.set("name", "灯"));
        let cells: Vec<String> = super::still_missing(&last, &d, 1).into_iter().map(|m| m.cell).collect();
        assert_eq!(cells, vec!["price".to_string(), "chainOnly".to_string()], "victim: a seller who filled the name and still read it among the missing; a cell only the chain judges stays until the next save");
    }

    #[test]
    fn a_complete_product_saved_as_a_draft_goes_on_to_publish_and_one_missing_a_cell_stops() {
        assert!(super::publishable(&[(1, Ok(saved(true, false)))]), "victim: a seller pressing Publish on a complete new product; the save before it leaves a draft and the publish goes on");
        assert!(super::publishable(&[(1, Ok(saved(true, false))), (10, Ok(saved(false, false)))]), "a live product changed and saved as its next draft goes on, on every chain");
        assert!(!super::publishable(&[(1, Ok(saved(true, true)))]), "a cell missing: stops at the save, the cells marked");
        assert!(!super::publishable(&[(1, Ok(saved(true, false))), (10, Err(super::Said::bad("E_GOODS_CHAIN", String::new())))]), "a chain whose save failed stops the publish");
        assert!(!super::publishable(&[]), "nothing saved: nothing to publish");
    }

    fn send_from(rows: Vec<(u64, &str)>) -> super::Goods {
        let data = std::env::temp_dir().join(format!("eravon-pass-send-{}", std::process::id())).display().to_string();
        let addr = "0x00000000000000000000000000000000000000a1";
        let mut g = super::Goods::blank(addr);
        g.pass = Some(super::Pass::Gas { rows: rows.into_iter().map(|(chain, id)| super::GasRow { chain, id: id.to_string(), got: Err(super::Said::bad("E_TEST", String::new())), vault: None }).collect(), short: Vec::new() });
        let f = crate::house::seller::Field { registries: Vec::new(), home: String::new() };
        let key = crate::house::orders::Key::of(&eravon_vault::session::Session::locked(&data), addr);
        g.publish_send(&data, addr, &f, 1_790_000_000, &eravon_goods::sign::Signer::locked(), &key, "ok");
        g
    }

    #[test]
    fn a_post_cancelled_on_the_sheet_is_named_and_the_pieces_stay_off_the_board() {
        let addr = "0x00000000000000000000000000000000000000a1";
        let mut g = super::Goods::blank(addr);
        g.pass = Some(super::Pass::Gas { rows: vec![super::GasRow { chain: 1, id: "p1".into(), got: Err(super::Said::bad("E_TEST", String::new())), vault: None }], short: Vec::new() });
        g.post_cancel("这一版还没上公告板");
        let said = g.said.clone().expect("victim: a seller who closed the sheet and took the product for published");
        assert_eq!((said.name.as_str(), said.tone, g.pass.is_none()), (eravon_goods::link::E_GOODS_LINK_UNPOSTED, crate::house::seller::Tone::Note, true));
        g.said = None;
        g.post_cancel("这一版还没上公告板");
        assert!(g.said.is_none(), "no sheet open: nothing is said");
    }

    #[test]
    fn publish_with_a_cell_missing_turns_to_the_tab_of_the_first_one() {
        for (cell, tab) in [("name", 0), ("price", 0), ("token", 0), ("openWindow", 0), ("payout", 0), ("t1", 1), ("t2m", 1), ("deliveryNote", 1), ("ladder.1", 2), ("cands", 3)] {
            assert_eq!(super::tab_of(cell), tab, "victim: a seller sent to a tab without the missing cell: {cell}");
        }
    }

    #[test]
    fn a_post_failing_on_one_of_two_chains_names_that_chain() {
        let g = send_from(vec![(1, "p1"), (11155111, "p2")]);
        let said = g.said.clone().expect("said");
        assert!(said.detail.starts_with(&crate::house::coin::chain_name(1, None)), "victim: a seller of a two-chain product told a post failed without which chain: {said:?}");
    }

    #[test]
    fn the_gas_sheet_sends_the_pieces_it_was_shown_for_with_the_editor_closed_and_says_so() {
        let g = send_from(vec![(1, "p1"), (11155111, "p2")]);
        assert!(g.edit.is_none() && g.pass.is_none(), "the sheet is gone");
        let said = g.said.clone().expect("victim: a seller pressing Publish on the gas sheet after the editor closed; the send is tried and said, not dropped in silence");
        assert_eq!(said.tone, crate::house::seller::Tone::Bad, "no node here: each piece's send is tried and its failure said: {said:?}");
        assert_ne!(said.name, "E_GOODS_NOTHING", "{said:?}");
        let none = send_from(Vec::new());
        assert_eq!(none.said.map(|s| s.name), Some("E_GOODS_NOTHING".to_string()), "nothing to send is named");
    }

    #[test]
    fn the_deposit_a_product_needs_at_least_is_the_smallest_among_its_priced_candidates() {
        let got = eravon_goods::fund::least(&[fee(Some(750), "0xaa"), fee(None, "0xaa"), fee(Some(300), "0xaa"), fee(Some(900), "0xaa")]);
        assert_eq!(got, Some((U256::from_u64(300), "0xaa".to_string(), Some(6))), "victim: a seller told the least deposit an order can open with; an unpriced candidate is left out");
        assert_eq!(eravon_goods::fund::least(&[fee(None, "0xaa")]), None, "no priced candidate: nothing to check");
        assert_eq!(eravon_goods::fund::least(&[]), None);
    }
}

#[cfg(test)]
mod one_session {
    use crate::house::merge::Lands;

    fn open() -> super::GoodsEdit {
        let mut g = super::Goods::blank("0x00000000000000000000000000000000000000aa");
        g.new_one(1);
        g.edit.expect("open")
    }

    #[test]
    fn a_saves_landing_takes_its_record_into_the_edit_it_was_pressed_in_and_no_other() {
        let mut live = open();
        live.saving = true;
        let from = live.clone();
        let mut got = from.clone();
        got.id = Some("p1".into());
        <super::GoodsEdit as Lands>::land(&mut live, &from, got.clone(), false);
        assert_eq!((live.id.as_deref(), live.saving), (Some("p1"), false), "victim: a seller who saves a new product, changes a cell and saves again, and finds two products");
        let mut later = open();
        <super::GoodsEdit as Lands>::land(&mut later, &from, got.clone(), false);
        assert_eq!(later.id, None, "a landing from an edit since left does not land on the one opened after it");
        let mut read = open();
        let from = read.clone();
        <super::GoodsEdit as Lands>::land(&mut read, &from, got, true);
        assert_eq!(read.id, None, "a read lands nothing into the edit");
    }
}

fn reopens() -> bool {
    true
}


#[cfg(test)]
mod gas_tests {
    #[test]
    fn a_vault_that_has_not_registered_the_key_is_said_before_publishing_and_one_not_read_is_not_taken_as_registered() {
        use crate::house::i18n::Lang;
        let row = |chain: u64, vault: Option<(&str, Option<bool>)>| super::GasRow { chain, id: "p".into(), got: Err(super::Said::bad("E_TEST", String::new())), vault: vault.map(|(f, h)| (f.to_string(), h)) };
        let said = |rows: &[super::GasRow]| super::vaults_said(Lang::Zh, &super::vaults_of(rows), &|c| format!("chain-{c}"));
        let v = said(&[row(1, Some(("0xf7", Some(false)))), row(1, Some(("0xf7", Some(false)))), row(10, Some(("0xf7", None))), row(8453, Some(("0xf7", Some(true)))), row(7, None)]);
        assert_eq!(v.len(), 2, "{v:?}");
        assert!(v[0].contains("chain-1") && !v[0].contains("chain-10") && !v[0].contains("8453"), "victim: a seller who pays to publish what nobody can buy: {v:?}");
        assert!(v[1].contains("chain-10"), "{v:?}");
        assert!(said(&[row(1, None), row(10, Some(("0xf7", Some(true))))]).is_empty(), "registered, or the seller's own key: nothing said");
    }

    #[test]
    fn the_confirmation_counts_chains_and_sums_each_chains_pieces() {
        let cost = |need: &str| Ok(eravon_cli::send::Cost { gas_limit: 0, max_fee: [0; 32], priority_fee: [0; 32], fee_source: "", balance: "100".into(), need: need.into(), l1_fee: [0; 32] });
        let rows = vec![super::GasRow { chain: 1, id: "a".into(), got: cost("30"), vault: None }, super::GasRow { chain: 1, id: "b".into(), got: cost("40"), vault: None }, super::GasRow { chain: 10, id: "c".into(), got: cost("5"), vault: None }];
        let per = super::gas_by_chain(&rows);
        assert_eq!(per.len(), 2, "victim: a seller told two chains when two products go to one");
        assert_eq!((per[0].chain, per[0].pieces, per[0].need.as_str()), (1, 2, "70"));
        assert!(per[0].covered());
        let rows = vec![super::GasRow { chain: 1, id: "a".into(), got: cost("60"), vault: None }, super::GasRow { chain: 1, id: "b".into(), got: cost("60"), vault: None }];
        assert!(!super::gas_by_chain(&rows)[0].covered(), "each piece is covered alone but not together");
    }
}
