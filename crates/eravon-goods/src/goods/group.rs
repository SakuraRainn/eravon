use super::*;

pub fn group_of(r: &eravon_store::record::Record) -> String {
    super::view::group_word(r)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceState {
    FeesNew,
    Unsent,
    Unrevoked,
    ToSign,
    Company,
    Held,
    Waiting,
    Listed,
    Unlisted,
    Draft,
}

impl PieceState {
    pub const ALL: [PieceState; 10] = [PieceState::FeesNew, PieceState::Unsent, PieceState::Unrevoked, PieceState::ToSign, PieceState::Company, PieceState::Held, PieceState::Waiting, PieceState::Listed, PieceState::Unlisted, PieceState::Draft];

    pub const fn rank(self) -> u8 {
        match self {
            PieceState::FeesNew => 0,
            PieceState::Unsent | PieceState::Unrevoked => 1,
            PieceState::ToSign => 2,
            PieceState::Company => 3,
            PieceState::Held => 4,
            PieceState::Waiting => 5,
            PieceState::Listed => 6,
            PieceState::Unlisted => 7,
            PieceState::Draft => 8,
        }
    }

    pub const fn word(self) -> &'static str {
        match self {
            PieceState::FeesNew => "feesNew",
            PieceState::Unsent => "unsent",
            PieceState::Unrevoked => "unrevoked",
            PieceState::ToSign => "toSign",
            PieceState::Company => "company",
            PieceState::Held => "held",
            PieceState::Waiting => "waiting",
            PieceState::Listed => "listed",
            PieceState::Unlisted => "unlisted",
            PieceState::Draft => "draft",
        }
    }
}

const TO_SIGN: [&str; 5] = [PRESIGN, "expiry", "candidate", "payout", "fund"];

pub fn piece_state(r: &Row, published_beside: bool, live_beside: bool) -> PieceState {
    if r.draft {
        return if published_beside { PieceState::Held } else { PieceState::Draft };
    }
    if r.revoked {
        return PieceState::Unlisted;
    }
    if r.revoking || r.fault.as_ref().is_some_and(|f| f.kind == Sent::Revoke) {
        return PieceState::Unrevoked;
    }
    if !r.listed {
        return PieceState::Unlisted;
    }
    if r.fees_new || r.pending.iter().any(|p| p == FEES_DUE) {
        return PieceState::FeesNew;
    }
    if r.company {
        return PieceState::Company;
    }
    if r.pending.iter().any(|p| p == POST) || r.fault.as_ref().is_some_and(|f| f.kind == Sent::Post) || (r.editing && live_beside) {
        return PieceState::Unsent;
    }
    if r.pending.iter().any(|p| TO_SIGN.contains(&p.as_str())) {
        return PieceState::ToSign;
    }
    PieceState::Listed
}

#[derive(Clone, Debug)]
pub struct Piece {
    pub row: Row,
    pub state: PieceState,
}

#[derive(Clone, Debug)]
pub struct Group {
    pub id: String,
    pub pieces: Vec<Piece>,
    pub waiting: Vec<u64>,
    pub lead: usize,
    pub every: bool,
    pub state: PieceState,
    pub count: usize,
    pub total: usize,
    pub created: u64,
}

impl Group {
    pub fn lead_row(&self) -> &Row {
        &self.pieces[self.lead].row
    }

    pub fn on(&self, chain: u64) -> Option<&Piece> {
        self.pieces.iter().find(|p| p.row.chain == chain)
    }

    pub fn chains(&self) -> Vec<u64> {
        self.pieces.iter().map(|p| p.row.chain).collect()
    }
}

fn place(order: &[u64], chain: u64) -> (usize, u64) {
    (order.iter().position(|c| *c == chain).unwrap_or(order.len()), chain)
}

pub fn lead_of(rows: &[Row], order: &[u64]) -> Option<usize> {
    let mut at: Vec<usize> = (0..rows.len()).collect();
    at.sort_by_key(|i| place(order, rows[*i].chain));
    at.iter().copied().find(|i| !rows[*i].draft).or_else(|| at.first().copied())
}

pub(super) fn group_key(r: &Row) -> &str {
    &r.group
}


pub(super) fn waiting_of(every: bool, order: &[u64], set: &[Row]) -> Vec<u64> {
    if every { order.iter().copied().filter(|c| !set.iter().any(|r| r.chain == *c)).collect() } else { Vec::new() }
}


pub fn groups(rows: Vec<Row>, order: &[u64]) -> Vec<Group> {
    let mut sets: Vec<(String, Vec<Row>)> = Vec::new();
    for r in rows {
        let g = group_key(&r).to_string();
        match sets.iter_mut().find(|(k, set)| *k == g && !set.iter().any(|x| x.chain == r.chain)) {
            Some((_, set)) => set.push(r),
            None => {
                let key = if sets.iter().any(|(k, _)| *k == g) { r.id.clone() } else { g };
                sets.push((key, vec![r]));
            }
        }
    }
    let mut out: Vec<Group> = sets
        .into_iter()
        .map(|(id, mut set)| {
            set.sort_by_key(|r| place(order, r.chain));
            let every = set.iter().any(|r| r.every);
            let waiting = waiting_of(every, order, &set);
            let published = set.iter().filter(|r| !r.draft).count();
            let live_still = set.iter().filter(|r| !r.draft && !r.editing).count();
            let pieces: Vec<Piece> = set
                .iter()
                .map(|r| {
                    let published_beside = published > usize::from(!r.draft);
                    let live_beside = live_still > 0;
                    Piece { row: r.clone(), state: piece_state(r, published_beside, live_beside) }
                })
                .collect();
            let lead = lead_of(&set, order).unwrap_or(0);
            let mut states: Vec<PieceState> = pieces.iter().map(|p| p.state).collect();
            states.extend(waiting.iter().map(|_| PieceState::Waiting));
            let state = states.iter().copied().min_by_key(|s| s.rank()).unwrap_or(PieceState::Draft);
            let count = states.iter().filter(|s| **s == state).count();
            let created = set.iter().map(|r| r.created).min().unwrap_or(0);
            Group { id, total: states.len(), pieces, waiting, lead, every, state, count, created }
        })
        .collect();
    out.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| a.id.cmp(&b.id)));
    out
}

pub fn pieces_of(data: &str, me: &str, id: &str) -> Result<Vec<Row>, Fault> {
    let all = list(data, me, "")?;
    let gid = all.iter().find(|r| r.id == id).map(|r| r.group.clone()).ok_or_else(|| Fault::Missing(id.to_string()))?;
    let mut set: Vec<Row> = all.into_iter().filter(|r| r.group == gid).collect();
    set.sort_by_key(|r| (r.id != id, r.created));
    let mut out: Vec<Row> = Vec::new();
    for r in set {
        if !out.iter().any(|x| x.chain == r.chain) {
            out.push(r);
        }
    }
    Ok(out)
}


pub fn fold(data: &str, from: u64, to: u64, cell: &str) -> String {
    let t = cell.trim();
    if t.is_empty() || from == to {
        return cell.to_string();
    }
    let rows = eravon_vault::tokens::list(data);
    let source = crate::draft::token_address(from, t).unwrap_or_else(|| t.to_ascii_lowercase());
    let Some(label) = eravon_vault::tokens::find(&rows, from, &source).map(|r| r.label.clone()) else { return String::new() };
    let on: Vec<&eravon_store::settings::TokenRow> = rows.iter().filter(|r| r.chain == to && r.label == label).collect();
    match on.as_slice() {
        [one] => one.address.to_ascii_lowercase(),
        [] => label,
        _ => String::new(),
    }
}

pub const E_GOODS_TOKEN_NOT_ON_CHAIN: &str = "E_GOODS_TOKEN_NOT_ON_CHAIN";
pub const E_GOODS_TOKEN_FOLLOWS: &str = "E_GOODS_TOKEN_FOLLOWS";

fn listed_on(rows: &[eravon_store::settings::TokenRow], chain: u64, cell: &str) -> bool {
    !cell.trim().is_empty() && eravon_vault::tokens::find(rows, chain, cell).is_some()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Coin {
    Follows(String),
    Own(Option<String>, String),
}

pub fn coin(data: &str, from: u64, to: u64, lead: &str, own: Option<&str>) -> Coin {
    let got = fold(data, from, to, lead);
    let rows = eravon_vault::tokens::list(data);
    if from == to || listed_on(&rows, to, &got) {
        return Coin::Follows(got);
    }
    Coin::Own(own.map(str::trim).filter(|o| listed_on(&rows, to, o)).map(str::to_ascii_lowercase), got)
}

pub fn piece_token(data: &str, from: u64, to: u64, lead: &str, own: Option<&str>) -> String {
    match coin(data, from, to, lead, own) {
        Coin::Follows(a) | Coin::Own(Some(a), _) => a,
        Coin::Own(None, missing) => missing,
    }
}

pub fn pick_token(data: &str, chain: u64, cell: &str) -> Result<String, Fault> {
    let t = cell.trim();
    let rows = eravon_vault::tokens::on_chain(&eravon_vault::tokens::list(data), chain);
    let by_label: Vec<&eravon_store::settings::TokenRow> = rows.iter().filter(|r| r.label == t).collect();
    let hit = rows.iter().find(|r| r.address.eq_ignore_ascii_case(t)).or(match by_label.as_slice() {
        [one] => Some(*one),
        _ => None,
    });
    match hit {
        Some(r) => Ok(r.address.to_ascii_lowercase()),
        None => Err(Fault::Store { name: E_GOODS_TOKEN_NOT_ON_CHAIN, detail: format!("链 {chain} 登载的币里没有「{t}」") }),
    }
}

pub fn own_cands(data: &str, me: &str, pieces: &[Row], lead: &str, lead_cands: &[String]) -> Vec<(u64, Vec<String>)> {
    let mut lead_sorted = lead_cands.to_vec();
    lead_sorted.sort();
    pieces
        .iter()
        .filter(|r| r.id != lead)
        .filter_map(|r| {
            let mut c = super::view::load_edit(data, me, &r.id).ok()?.cands;
            c.sort();
            (c != lead_sorted).then_some((r.chain, c))
        })
        .collect()
}


pub fn token_set(data: &str, me: &str, id: &str) -> Option<String> {
    super::view::record(data, me, id).ok()?.field(field::TOKEN_SET).map(str::to_string)
}

fn sets_of(data: &str, from: u64, lead: &str, chains: &[u64], set: &[(u64, String)]) -> Result<(String, Vec<(u64, String)>), Fault> {
    let mut lead = lead.to_string();
    let mut out: Vec<(u64, String)> = Vec::new();
    for (ch, cell) in set {
        if !chains.contains(ch) {
            return Err(Fault::Store { name: E_GOODS_TOKEN_NOT_ON_CHAIN, detail: format!("链 {ch} 不在这件商品的发布链里") });
        }
        let a = pick_token(data, *ch, cell)?;
        if *ch == from {
            lead = a.clone();
        }
        out.retain(|(c, _)| c != ch);
        out.push((*ch, a));
    }
    let rows = eravon_vault::tokens::list(data);
    for (ch, a) in out.iter().filter(|(c, _)| *c != from) {
        let got = fold(data, from, *ch, &lead);
        if listed_on(&rows, *ch, &got) && !got.eq_ignore_ascii_case(a) {
            let label = eravon_vault::tokens::find(&rows, *ch, &got).map(|r| r.label.clone()).unwrap_or(got);
            return Err(Fault::Store { name: E_GOODS_TOKEN_FOLLOWS, detail: format!("链 {ch} 上这一件的币随首件,是「{label}」:要换币,换首件的币") });
        }
    }
    Ok((lead, out))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub group: Option<String>,
    pub keep: Vec<(u64, String)>,
    pub add: Vec<u64>,
    pub drop_drafts: Vec<(u64, String)>,
    pub drop_live: Vec<(u64, String)>,
}

pub fn plan(data: &str, me: &str, lead: Option<&str>, chains: &[u64]) -> Result<Plan, Fault> {
    let have = match lead {
        Some(id) => match pieces_of(data, me, id) {
            Ok(x) => x,
            Err(Fault::Missing(_)) => Vec::new(),
            Err(e) => return Err(e),
        },
        None => Vec::new(),
    };
    let mut p = Plan { group: have.first().map(|r| r.group.clone()), ..Plan::default() };
    let mut seen: Vec<u64> = Vec::new();
    for c in chains {
        if seen.contains(c) {
            continue;
        }
        seen.push(*c);
        match have.iter().find(|r| r.chain == *c) {
            Some(r) => p.keep.push((*c, r.id.clone())),
            None => p.add.push(*c),
        }
    }
    for r in have.iter().filter(|r| !seen.contains(&r.chain)) {
        if r.draft {
            dropped(&mut p.drop_drafts, r.chain, &r.id);
        } else if !r.revoked {
            p.drop_live.push((r.chain, r.id.clone()));
        }
    }
    Ok(p)
}

fn dropped(list: &mut Vec<(u64, String)>, chain: u64, id: &str) {
    list.push((chain, id.to_string()));
}


fn each_chain_of<T>(all: Vec<T>) -> Vec<T> {
    all
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Save,
    Publish,
    PublishNow,
    PublishDue,
}

pub fn signed_already(r: &Row) -> Option<Saved> {
    (!r.draft && !r.editing && !r.revoked).then(|| Saved { id: r.id.clone(), chain: r.chain, draft: false, version: r.version, terms_hash: None, verdict: Verdict::default(), resolved: Resolved::default(), link: None, link_state: None, company_refused: None, pending: r.pending.clone() })
}

#[derive(Clone, Debug)]
pub struct Done {
    pub chain: u64,
    pub id: Option<String>,
    pub got: Result<Saved, Fault>,
}

#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
pub fn save_group<'a>(make: &dyn Fn(u64) -> Ctx<'a>, lead: Option<&str>, d: &Draft, from: u64, chains: &[u64], every: bool, set: &[(u64, String)], cands_on: &[(u64, Vec<String>)], act: Act) -> Result<(Vec<Done>, Plan), Fault> {
    save_group_marked(make, lead, d, from, chains, every, set, cands_on, act, None)
}

#[allow(clippy::too_many_arguments)]
pub fn save_group_marked<'a>(make: &dyn Fn(u64) -> Ctx<'a>, lead: Option<&str>, d: &Draft, from: u64, chains: &[u64], every: bool, set: &[(u64, String)], cands_on: &[(u64, Vec<String>)], act: Act, bundle: Option<&str>) -> Result<(Vec<Done>, Plan), Fault> {
    let first = make(from);
    let (lead_token, sets) = sets_of(first.data, from, &d.token, chains, set)?;
    let p = plan(first.data, first.me, lead, chains)?;
    let held: Vec<Row> = match (act, lead) {
        (Act::PublishDue, Some(l)) => pieces_of(first.data, first.me, l).unwrap_or_default(),
        _ => Vec::new(),
    };
    let mut group = p.group.clone();
    let mut done: Vec<Done> = Vec::new();
    let mut order: Vec<(u64, Option<String>)> = Vec::new();
    for c in chains {
        if order.iter().any(|(x, _)| x == c) {
            continue;
        }
        order.push((*c, p.keep.iter().find(|(x, _)| x == c).map(|(_, id)| id.clone())));
    }
    if p.group.is_none() {
        if let (Some(id), Some(first)) = (lead, order.first_mut()) {
            first.1 = Some(id.to_string());
        }
    }
    for (chain, id) in each_chain_of(order) {
        let mut c = make(chain);
        let given = sets.iter().find(|(x, _)| *x == chain).map(|(_, a)| a.clone());
        let own = given.clone().or_else(|| id.as_deref().and_then(|i| token_set(c.data, c.me, i)));
        let token = if chain == from { Some(crate::draft::fold_token(from, &lead_token)).filter(|t| !t.trim().is_empty()) } else { given };
        c.mark = Some(Mark { group: group.clone().unwrap_or_default(), every, token, bundle: bundle.map(str::to_string) });
        let mut dd = d.clone();
        dd.token = piece_token(c.data, from, chain, &lead_token, own.as_deref());
        if chain != from {
            if let Some((_, cs)) = cands_on.iter().find(|(x, _)| *x == chain) {
                dd.cands = cs.clone();
            }
        }
        let kept = id.as_deref().and_then(|i| held.iter().find(|r| r.id == i)).and_then(signed_already);
        let got = match (act, kept) {
            (Act::PublishDue, Some(sv)) => Ok(sv),
            (Act::Save, _) => save(&c, id.as_deref(), &dd),
            (Act::Publish | Act::PublishDue, _) => publish_recorded(&c, id.as_deref(), &dd),
            (Act::PublishNow, _) => publish(&c, id.as_deref(), &dd),
        };
        if group.is_none() {
            if let Ok(sv) = &got {
                group = Some(sv.id.clone());
            }
        }
        done.push(Done { chain, id: id.clone().or_else(|| got.as_ref().ok().map(|s| s.id.clone())), got });
    }
    for (chain, id) in &p.drop_drafts {
        let c = make(*chain);
        let got = delete(&c, id).map(|()| Saved { id: id.clone(), chain: *chain, draft: true, version: 0, terms_hash: None, verdict: Verdict::default(), resolved: Resolved::default(), link: None, link_state: None, company_refused: None, pending: Vec::new() });
        if let Err(e) = got {
            done.push(Done { chain: *chain, id: Some(id.clone()), got: Err(e) });
        }
    }
    Ok((done, p))
}

#[cfg(test)]
mod group_tests {
    use super::*;

    #[test]
    fn a_piece_already_signed_is_kept_as_it_is_when_publishing_what_is_due() {
        let row = |draft: bool, editing: bool| Row { id: "p1".into(), chain: 10, draft, editing, version: 3, ..Default::default() };
        assert_eq!(signed_already(&row(false, false)).map(|s| (s.version, s.draft)), Some((3, false)), "victim: a seller whose posted pieces were signed again when the rest of a bundle went on");
        assert!(signed_already(&row(true, false)).is_none());
        assert!(signed_already(&row(false, true)).is_none(), "a live piece with edits waiting is published again");
    }

    const NOW: u64 = 1_790_000_000;

    struct At {
        data: String,
        me: String,
        _open: eravon_vault::session::Session,
    }

    fn home(chains: &[u64]) -> At {
        let data = eravon_vault::testing::fresh();
        let mut v = eravon_vault::vault::create("48261537", eravon_store::vault::Seat::Seller, "主钥", Some("test test test test test test test test test test test junk"), NOW).expect("建得出库");
        v.write(&data).expect("落得下盘");
        let mut session = eravon_vault::session::Session::locked(&data);
        session.unlock("48261537").expect("开得了");
        let me = eravon_vault::accounts::who(&data, eravon_store::vault::Seat::Seller).expect("首枚钥").to_ascii_lowercase();
        let s = eravon_vault::store::open_write(&data, "goods-test", NOW).expect("可写");
        s.init(&eravon_store::settings::Global::default()).expect("铺得下");
        s.init_identity(&me, NOW).expect("登记身份");
        drop(s);
        let set: Vec<_> = chains.iter().filter_map(|c| eravon_literals::constants::network_of(*c)).map(|n| eravon_vault::chains::factory(&n)).collect();
        eravon_vault::store::change_home(&data, &me, |h| {
            for (i, c) in set.iter().enumerate() {
                if i == 0 {
                    eravon_vault::chains::only(h, c.clone());
                } else {
                    eravon_vault::chains::put(h, c.clone(), eravon_vault::chains::Measured::default());
                }
            }
        })
        .expect("家的链集合");
        At { data, me, _open: session }
    }

    fn row(id: &str, chain: u64, group: &str) -> Row {
        Row { id: id.into(), name: String::new(), description: String::new(), price: String::new(), token: String::new(), draft: false, cands: Vec::new(), version: 1, updated: 1, listed: true, pending: Vec::new(), series: None, chain, group: group.into(), every: false, created: 1, revoked: false, revoking: false, editing: false, fees_new: false, company: false, fault: None, posted_before: false }
    }

    #[test]
    fn each_piece_has_its_state_and_a_group_takes_the_most_pressing_and_counts_it() {
        let live = row("a", 1, "g");
        let cases: Vec<(Row, PieceState)> = vec![
            (Row { pending: vec![FEES_DUE.into()], ..row("a", 1, "g") }, PieceState::FeesNew),
            (Row { pending: vec![POST.into()], ..row("a", 1, "g") }, PieceState::Unsent),
            (Row { fault: Some(SendFault { kind: Sent::Revoke, name: "E_X".into(), detail: String::new() }), ..row("a", 1, "g") }, PieceState::Unrevoked),
            (Row { pending: vec!["expiry".into()], ..row("a", 1, "g") }, PieceState::ToSign),
            (Row { company: true, ..row("a", 1, "g") }, PieceState::Company),
            (live.clone(), PieceState::Listed),
            (Row { listed: false, ..row("a", 1, "g") }, PieceState::Unlisted),
            (Row { revoked: true, listed: false, ..row("a", 1, "g") }, PieceState::Unlisted),
        ];
        for (r, want) in &cases {
            assert_eq!(piece_state(r, false, true), *want, "{r:?}");
        }
        let draft = Row { draft: true, listed: false, ..row("b", 10, "g") };
        assert_eq!(piece_state(&draft, true, true), PieceState::Held, "a draft beside a published piece is held");
        assert_eq!(piece_state(&draft, false, false), PieceState::Draft);
        let gs = groups(vec![live.clone(), Row { pending: vec![POST.into()], ..row("b", 10, "g") }], &[1, 10]);
        assert_eq!(gs.len(), 1, "two pieces of one group are one row");
        assert_eq!((gs[0].state, gs[0].count, gs[0].total), (PieceState::Unsent, 1, 2), "the most pressing state, on one of two chains");
        let gs = groups(vec![Row { every: true, ..live.clone() }], &[1, 10]);
        assert_eq!((gs[0].waiting.clone(), gs[0].state, gs[0].count, gs[0].total), (vec![10], PieceState::Waiting, 1, 2), "a chain added under every-chain waits and signs nothing");
        let gs = groups(vec![row("a", 1, "a"), row("z", 1, "a")], &[1]);
        assert_eq!(gs.len(), 2, "a group never holds two pieces on one chain: the second stands apart");
        let order = |rows: Vec<Row>| groups(rows, &[10, 1]).into_iter().map(|g| g.lead_row().id.clone()).collect::<Vec<_>>();
        assert_eq!(order(vec![Row { draft: true, ..row("b", 10, "g") }, row("a", 1, "g")]), vec!["a".to_string()], "the lead is the first published piece in the home's chain order");
    }

    #[test]
    fn a_record_from_before_is_its_own_group_and_reading_it_writes_nothing() {
        let at = home(&[1]);
        let s = eravon_vault::store::open_write(&at.data, "goods-test", NOW).expect("可写");
        let mut d = Draft::default();
        d.name = "旧商品".into();
        s.put(&at.me, Kind::Product, "p-old", &[(field::DRAFT.to_string(), "false".into()), (field::VERSION.to_string(), "1".into())], &[(PART_DRAFT.to_string(), d.seal())], NOW).expect("落档");
        s.put(&at.me, Kind::Payload, &listing_id("p-old", 1), &[], &[(PART_LISTING.to_string(), br#"{"chainId":1,"v":"eravon.listing/1"}"#.to_vec())], NOW).expect("清单");
        drop(s);
        let file = |id: &str| record(&at.data, &at.me, id).map(|r| (r.updated, r.fields, r.parts)).expect("那一件");
        let before = file("p-old");
        let rows = list(&at.data, &at.me, "").expect("列得出");
        let gs = groups(rows.clone(), &[1]);
        assert_eq!((rows[0].group.as_str(), rows[0].chain), ("p-old", 1), "no group cell: its own group, on its listing's chain");
        assert_eq!(gs.len(), 1);
        let _ = pieces_of(&at.data, &at.me, "p-old").expect("找得到");
        assert_eq!(file("p-old"), before, "reading an old record writes not a byte");
    }

    #[test]
    fn a_product_that_was_on_the_board_is_known_as_such_when_its_next_version_waits() {
        let at = home(&[1]);
        let s = eravon_vault::store::open_write(&at.data, "goods-test", NOW).expect("writable");
        for (id, posted) in [("p-sold", true), ("p-new", false)] {
            let mut d = Draft::default();
            d.name = id.into();
            s.put(&at.me, Kind::Product, id, &[(field::DRAFT.to_string(), "false".into()), (field::VERSION.to_string(), "2".into()), (field::PENDING.to_string(), POST.into())], &[(PART_DRAFT.to_string(), d.seal())], NOW).expect("kept");
            let fields = if posted { vec![(field::POSTED_TX.to_string(), "0xab".to_string())] } else { Vec::new() };
            s.put(&at.me, Kind::Payload, &listing_id(id, 1), &fields, &[(PART_LISTING.to_string(), br#"{"chainId":1,"v":"eravon.listing/1"}"#.to_vec())], NOW).expect("the first version");
        }
        drop(s);
        let rows = list(&at.data, &at.me, "").expect("listed");
        let of = |id: &str| rows.iter().find(|r| r.id == id).map(|r| r.posted_before);
        assert_eq!((of("p-sold"), of("p-new")), (Some(true), Some(false)), "victim: a seller whose product still sells by its earlier link, told it was never published");
    }

    #[test]
    fn a_group_saves_one_piece_on_each_chain_under_the_first_ones_id_and_a_chain_taken_off_drops_its_draft() {
        let at = home(&[1, 10]);
        let k = crate::sign::Signer::locked();
        let make = |chain: u64| Ctx { data: &at.data, writer: "goods-test", now: NOW, me: &at.me, registries: &[], signer: &k, route: Err(("E_TEST".into(), "no route".into())), chain, mark: None };
        let mut d = Draft::default();
        d.name = "两条链的货".into();
        d.price = "9".into();
        let (done, _) = save_group(&make, None, &d, 1, &[1, 10], true, &[], &[], Act::Save).expect("存得下");
        assert_eq!(done.len(), 2);
        let ids: Vec<String> = done.iter().map(|x| x.got.as_ref().expect("每件存成").id.clone()).collect();
        let rows = list(&at.data, &at.me, "").expect("列得出");
        let piece = |id: &str| rows.iter().find(|r| r.id == id).cloned().expect("那一件");
        assert_eq!((piece(&ids[0]).chain, piece(&ids[1]).chain), (1, 10), "each chain its own piece");
        assert_eq!((piece(&ids[0]).group.clone(), piece(&ids[1]).group.clone()), (ids[0].clone(), ids[0].clone()), "the group is the first piece's id");
        assert!(piece(&ids[0]).every && piece(&ids[1]).every, "the switch is written on every piece");
        assert_eq!(groups(rows, &[1, 10]).len(), 1, "one row in the table");
        d.price = "11".into();
        let (again, _) = save_group(&make, Some(&ids[0]), &d, 1, &[1, 10], false, &[], &[], Act::Save).expect("同改");
        assert_eq!(again.iter().map(|x| x.got.as_ref().expect("存成").id.clone()).collect::<Vec<_>>(), ids, "a change saves the same pieces");
        for id in &ids {
            assert_eq!(load(&at.data, &at.me, id).expect("读得回").price, "11", "every piece takes the change");
        }
        let (_, plan) = save_group(&make, Some(&ids[0]), &d, 1, &[1], false, &[], &[], Act::Save).expect("去掉一条链");
        assert_eq!(plan.drop_drafts, vec![(10, ids[1].clone())]);
        assert!(record(&at.data, &at.me, &ids[1]).is_err(), "a draft on a chain taken off is deleted");
        assert_eq!(pieces_of(&at.data, &at.me, &ids[0]).expect("还在").len(), 1);
    }

    #[test]
    fn each_chain_keeps_its_own_candidates_and_a_chain_without_its_own_follows_the_first() {
        let at = home(&[1, 10]);
        let k = crate::sign::Signer::locked();
        let make = |chain: u64| Ctx { data: &at.data, writer: "goods-test", now: NOW, me: &at.me, registries: &[], signer: &k, route: Err(("E_TEST".into(), "no route".into())), chain, mark: None };
        let (a, b) = ("0x00000000000000000000000000000000000000a1".to_string(), "0x00000000000000000000000000000000000000b2".to_string());
        let mut d = Draft::default();
        d.name = "两条链各选判官".into();
        d.cands = vec![a.clone()];
        let (done, _) = save_group(&make, None, &d, 1, &[1, 10], false, &[], &[(10, vec![b.clone()])], Act::Save).expect("存得下");
        let ids: Vec<String> = done.iter().map(|x| x.got.as_ref().expect("每件存成").id.clone()).collect();
        assert_eq!(load_edit(&at.data, &at.me, &ids[0]).expect("首件").cands, vec![a.clone()], "the first chain keeps the draft's picks");
        assert_eq!(load_edit(&at.data, &at.me, &ids[1]).expect("第二件").cands, vec![b], "victim: a seller who picked another judge on the second chain finds the first chain's judge there");
        let _ = save_group(&make, Some(&ids[0]), &d, 1, &[1, 10], false, &[], &[], Act::Save).expect("再存");
        assert_eq!(load_edit(&at.data, &at.me, &ids[1]).expect("第二件").cands, vec![a], "no picks of its own: the chain follows the first");
    }

    #[test]
    fn an_edit_that_carries_each_pieces_own_candidates_keeps_them_and_one_that_follows_the_first_still_follows() {
        let at = home(&[1, 10, 11155111]);
        let k = crate::sign::Signer::locked();
        let make = |chain: u64| Ctx { data: &at.data, writer: "goods-test", now: NOW, me: &at.me, registries: &[], signer: &k, route: Err(("E_TEST".into(), "no route".into())), chain, mark: None };
        let (a, b, c) = ("0x00000000000000000000000000000000000000a1".to_string(), "0x00000000000000000000000000000000000000b2".to_string(), "0x00000000000000000000000000000000000000c3".to_string());
        let mut d = Draft::default();
        d.name = "三条链".into();
        d.cands = vec![a.clone()];
        let (done, _) = save_group(&make, None, &d, 1, &[1, 10, 11155111], false, &[], &[(10, vec![b.clone()])], Act::Save).expect("存得下");
        let ids: Vec<String> = done.iter().map(|x| x.got.as_ref().expect("每件存成").id.clone()).collect();
        let pieces = pieces_of(&at.data, &at.me, &ids[0]).expect("三件");
        let lead = load_edit(&at.data, &at.me, &ids[0]).expect("首件");
        let own = own_cands(&at.data, &at.me, &pieces, &ids[0], &lead.cands);
        assert_eq!(own, vec![(10, vec![b.clone()])], "only the piece with picks of its own is carried");
        d.price = "12".into();
        d.cands = vec![c.clone()];
        save_group(&make, Some(&ids[0]), &d, 1, &[1, 10, 11155111], false, &[], &own, Act::Save).expect("改价再存");
        assert_eq!(load_edit(&at.data, &at.me, &ids[1]).expect("第二件").cands, vec![b], "victim: a seller who picked per chain in the window and then changed the price from the command line finds the second chain's judge replaced");
        assert_eq!(load_edit(&at.data, &at.me, &ids[2]).expect("第三件").cands, vec![c], "a chain without picks of its own follows the first");
    }

    #[test]
    fn a_locked_signer_signs_none_of_the_pieces_left() {
        let at = home(&[1, 10]);
        let k = crate::sign::Signer::locked();
        let make = |chain: u64| Ctx { data: &at.data, writer: "goods-test", now: NOW, me: &at.me, registries: &[], signer: &k, route: Err(("E_TEST".into(), "no route".into())), chain, mark: None };
        let (done, _) = save_group(&make, None, &Draft::default(), 1, &[1, 10], false, &[], &[], Act::Publish).expect("走得完");
        assert!(done.iter().all(|x| x.got.is_err()), "publishing a group unseen and locked writes no version anywhere");
        assert!(list(&at.data, &at.me, "").expect("列得出").is_empty());
    }

    #[test]
    fn a_token_folds_by_its_symbol_onto_the_other_chain_and_a_stranger_is_not_copied() {
        let at = home(&[1, 10]);
        let rows = eravon_vault::tokens::list(&at.data);
        let on = |c: u64, l: &str| rows.iter().find(|r| r.chain == c && r.label == l).map(|r| r.address.clone()).expect("出厂表里有");
        assert_eq!(fold(&at.data, 1, 10, &on(1, "USDC")), on(10, "USDC"), "the same symbol's row on the other chain");
        assert_eq!(fold(&at.data, 1, 1, &on(1, "USDC")), on(1, "USDC"));
        assert_eq!(fold(&at.data, 1, 10, "0x00000000000000000000000000000000000000ee"), "", "an address outside the table is not copied to another chain");
        assert_eq!(fold(&at.data, 1, 10, ""), "");
        let mut g = eravon_vault::store::read_global(&at.data).expect("读");
        let mut table = eravon_vault::tokens::factory();
        let own = |chain: u64, b: &str, label: &str| eravon_store::settings::TokenRow { chain, address: format!("0x{}", b.repeat(20)), label: label.into(), decimals: Some(6), source: eravon_vault::tokens::FROM_MANUAL.into() };
        table.push(own(10, "c4", "USDC"));
        table.push(own(1, "d5", "ONLYMAIN"));
        g.tokens = Some(table);
        eravon_vault::store::write_global(&at.data, &g).expect("写");
        assert_eq!(fold(&at.data, 1, 10, &on(1, "USDC")), "", "two rows of one symbol on the other chain: neither is guessed");
        assert_eq!(fold(&at.data, 1, 10, &format!("0x{}", "d5".repeat(20))), "ONLYMAIN", "a coin the other chain lacks is kept by its symbol, so the piece says which coin is missing");
    }

    #[test]
    fn a_piece_whose_coin_the_lead_cannot_name_keeps_the_coin_its_seller_set_for_it() {
        let at = home(&[1, 10]);
        let addr = |b: &str| format!("0x{}", b.repeat(20));
        let own = |chain: u64, b: &str, label: &str| eravon_store::settings::TokenRow { chain, address: addr(b), label: label.into(), decimals: Some(18), source: eravon_vault::tokens::FROM_MANUAL.into() };
        let put = |extra: Vec<eravon_store::settings::TokenRow>| {
            let mut g = eravon_vault::store::read_global(&at.data).expect("读");
            let mut table = eravon_vault::tokens::factory();
            table.extend(extra);
            g.tokens = Some(table);
            eravon_vault::store::write_global(&at.data, &g).expect("写");
        };
        put(vec![own(1, "d5", "ONLYMAIN"), own(10, "ac", &eravon_literals::units::short(&addr("ac"))), own(10, "f3", "OTHER")]);
        let k = crate::sign::Signer::locked();
        let make = |chain: u64| Ctx { data: &at.data, writer: "goods-test", now: NOW, me: &at.me, registries: &[], signer: &k, route: Err(("E_TEST".into(), "no route".into())), chain, mark: None };
        let mut d = Draft::default();
        d.name = "自定义链上的货".into();
        d.price = "2".into();
        d.token = addr("d5");
        let (done, _) = save_group(&make, None, &d, 1, &[1, 10], false, &[], &[], Act::Save).expect("存得下");
        let ids: Vec<String> = done.iter().map(|x| x.got.as_ref().expect("每件存成").id.clone()).collect();
        let coin = |i: usize| load(&at.data, &at.me, &ids[i]).expect("读得回").token;
        assert_eq!(coin(1), "ONLYMAIN", "no coin of that symbol on the other chain and none set: the piece names the coin it lacks");
        let lead = Some(ids[0].as_str());
        save_group(&make, lead, &d, 1, &[1, 10], false, &[(10, addr("ac"))], &[], Act::Save).expect("设这一件的币");
        assert_eq!((coin(0), coin(1)), (addr("d5"), addr("ac")), "victim: a seller on a chain of their own; the piece takes the coin set for it and the lead keeps its own");
        save_group(&make, lead, &d, 1, &[1, 10], false, &[], &[], Act::Save).expect("再存一回");
        assert_eq!(coin(1), addr("ac"), "saved again without naming it: the coin set for the piece stays");
        save_group(&make, lead, &d, 1, &[1, 10], false, &[(10, "OTHER".into())], &[], Act::Save).expect("按币名设");
        assert_eq!(coin(1), addr("f3"), "a coin named by its label on that chain");
        let not_there = save_group(&make, lead, &d, 1, &[1, 10], false, &[(10, addr("99"))], &[], Act::Save).map(|_| ()).expect_err("表外的币");
        assert_eq!(not_there.name(), E_GOODS_TOKEN_NOT_ON_CHAIN, "a coin not listed on that chain is refused by name");
        assert_eq!(coin(1), addr("f3"), "a refused set writes nothing");
        let off = save_group(&make, lead, &d, 1, &[1, 10], false, &[(137, addr("ac"))], &[], Act::Save).map(|_| ()).expect_err("发布链外");
        assert_eq!(off.name(), E_GOODS_TOKEN_NOT_ON_CHAIN, "a chain the product is not published on is refused by name");
        let usdc = |c: u64| eravon_vault::tokens::list(&at.data).into_iter().find(|r| r.chain == c && r.label == "USDC").map(|r| r.address).expect("出厂表里有");
        let mut d2 = d.clone();
        d2.token = usdc(1);
        save_group(&make, lead, &d2, 1, &[1, 10], false, &[], &[], Act::Save).expect("首件换币");
        assert_eq!(coin(1), usdc(10), "the lead's new coin has one row of its symbol on the other chain: the piece follows it");
        let follows = save_group(&make, lead, &d2, 1, &[1, 10], false, &[(10, addr("ac"))], &[], Act::Save).map(|_| ()).expect_err("推得出时另设");
        assert_eq!(follows.name(), E_GOODS_TOKEN_FOLLOWS, "a set the lead's coin overrides is refused, not dropped in silence");
        save_group(&make, lead, &d, 1, &[1, 10], false, &[], &[], Act::Save).expect("首件换回");
        assert_eq!(coin(1), addr("f3"), "the lead's coin cannot be named there again: the coin the seller set comes back");
        put(vec![own(1, "d5", "ONLYMAIN"), own(10, "ac", "AC")]);
        save_group(&make, lead, &d, 1, &[1, 10], false, &[], &[], Act::Save).expect("币表删了那一枚");
        assert_eq!(coin(1), "ONLYMAIN", "the coin set for the piece is gone from its chain: the piece lacks a coin and names it; the lead's is not copied");
    }

    #[test]
    fn a_send_that_failed_stays_on_its_piece_until_the_take_down_lands_and_one_only_held_is_not_kept() {
        let at = home(&[1]);
        let s = eravon_vault::store::open_write(&at.data, "goods-test", NOW).expect("可写");
        s.put(&at.me, Kind::Product, "p1", &[(field::DRAFT.to_string(), "false".into()), (field::VERSION.to_string(), "1".into())], &[(PART_DRAFT.to_string(), Draft::default().seal())], NOW).expect("落档");
        drop(s);
        let k = crate::sign::Signer::locked();
        let c = Ctx { data: &at.data, writer: "goods-test", now: NOW + 1, me: &at.me, registries: &[], signer: &k, route: Err(("E_TEST".into(), "no route".into())), chain: 1, mark: None };
        super::super::save::fault_kept(&c, "p1", Sent::Post, &Fault::Unsent { name: HELD.into(), detail: "只交字节".into() }, Some("0xab")).expect("走得完");
        assert!(record(&at.data, &at.me, "p1").expect("那一件").field(field::FAULT).is_none(), "a send held back on purpose is not a failure");
        super::super::save::fault_kept(&c, "p1", Sent::Revoke, &Fault::Unsent { name: "E_V_PRECHECK".into(), detail: "fee:余额不够".into() }, Some("0xab")).expect("记得下");
        let r = record(&at.data, &at.me, "p1").expect("那一件");
        assert_eq!(SendFault::of(&r), Some(SendFault { kind: Sent::Revoke, name: "E_V_PRECHECK".into(), detail: "fee:余额不够".into() }), "the reason is on disk for a page opened later");
        assert_eq!(r.field(field::SENT), Some("0xab"), "a sent transaction is kept so a resend reads it back first");
        assert_eq!(list(&at.data, &at.me, "").expect("列得出")[0].fault.as_ref().map(|f| f.kind), Some(Sent::Revoke));
        revoked_recorded(&at.data, &at.me, "goods-test", NOW + 2, "p1", "0xab").expect("记撤单");
        let r = record(&at.data, &at.me, "p1").expect("那一件");
        assert!(r.field(field::FAULT).is_none() && r.field(field::SENT).is_none(), "done: the reason is cleared");
    }

    #[test]
    fn a_series_stage_written_on_two_chains_counts_once_and_the_group_editing_is_left_out() {
        let w = |id: &str, group: &str, stage: u64| crate::series::Written { id: id.into(), group: group.into(), series: crate::series::Series { id: "0xs".into(), stage, stages: 3 }, name: "系列".into() };
        let all = vec![w("a1", "a1", 1), w("a2", "a1", 1), w("c1", "c1", 2)];
        let k = crate::series::known(&all, None);
        assert_eq!(k[0].written, vec![1, 2], "stage 1 on two chains is one stage");
        let k = crate::series::known(&all, Some("a2"));
        assert_eq!(k[0].written, vec![2], "editing a piece leaves its whole group out");
    }

    #[test]
    fn a_live_listing_is_counted_only_on_its_own_chain() {
        let at = home(&[1, 10]);
        let s = eravon_vault::store::open_write(&at.data, "goods-test", NOW).expect("可写");
        for (id, chain) in [("p1", "1"), ("p10", "10")] {
            s.put(&at.me, Kind::Product, id, &[(field::DRAFT.to_string(), "false".into()), (field::VERSION.to_string(), "1".into()), (field::CHAIN.to_string(), chain.into()), (field::LISTED.to_string(), "false".into())], &[(PART_DRAFT.to_string(), Draft::default().seal())], NOW).expect("落档");
            s.put(&at.me, Kind::Payload, &listing_id(id, 1), &[(field::EXPIRY.to_string(), (NOW + 100).to_string()), (field::LINK.to_string(), "eravon://open?e=x".into()), (field::POSTED_TX.to_string(), "0x1".into())], &[], NOW).expect("清单");
        }
        drop(s);
        assert_eq!((selling_on(&at.data, &at.me, 1, NOW).expect("读"), selling_on(&at.data, &at.me, 10, NOW).expect("读")), (1, 1), "a listing taken off here still sells on its chain until it lapses");
        assert_eq!(selling_on(&at.data, &at.me, 1, NOW + 101).expect("读"), 0, "a lapsed listing no longer holds its chain");
        let home = eravon_vault::store::home_settings(&at.data, &at.me).expect("读").expect("有家");
        let left = eravon_vault::chains::Left { orders: 0, selling: selling_on(&at.data, &at.me, 10, NOW).expect("读"), owed: Some(false), rotating: false };
        assert_eq!(eravon_vault::chains::removable(&home, 10, eravon_vault::chains::Here::default(), Some(left)), Err(eravon_vault::chains::Kept::Selling(1)), "victim: a buyer paying into a chain the seller removed");
    }

    #[test]
    fn no_write_on_a_piece_takes_the_homes_first_chain() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        for f in ["src/goods/save.rs", "src/goods/group.rs", "src/goods/judge.rs"] {
            let text = std::fs::read_to_string(root.join(f)).expect("读得到源");
            let code = text.split("\n#[cfg(test)]").next().unwrap_or(&text);
            assert!(!code.contains("chain_here("), "{f}: a write on a piece reads its own chain, not the home's first");
        }
        let app = std::fs::read_to_string(root.join("../app/src/house/seller/goods.rs")).expect("读得到源");
        let code = app.split("\n#[cfg(test)]").next().unwrap_or(&app);
        assert_eq!(code.matches("coin::here(").count(), 1, "the app's goods page names the home's first chain once, where a home has no chain list");
    }
}
