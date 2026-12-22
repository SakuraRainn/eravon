use eravon_cli::deskops::bundle as db;
use eravon_goods::goods::{self as g1, Saved};

use super::goods::{ctx, Goods};
use super::{Field, Said, Tone};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cand {
    pub kind: String,
    pub address: String,
    pub label: String,
    pub added: bool,
}

#[derive(Clone, Debug)]
pub struct Product {
    pub draft: usize,
    pub name: String,
    pub stage: u64,
    pub stages: u64,
    pub price: String,
    pub t1: String,
    pub t2: String,
    pub description: String,
    pub ladder: Vec<(String, String)>,
    pub images: Vec<(String, u64)>,
    pub pieces: Vec<(u64, Result<Saved, Said>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gap {
    Payout,
    Fund,
    Deposit { chain: u64, short: String },
    Node(u64),
    Token { product: String, chain: u64 },
    Fee { chain: u64, candidate: String },
    Cand { candidate: String, name: String, detail: String },
}

#[derive(Clone, Debug)]
pub struct View {
    pub fingerprint: String,
    pub site: String,
    pub url: String,
    pub chains: Vec<u64>,
    pub skipped: Vec<u64>,
    pub token: String,
    pub cands: Vec<Cand>,
    pub products: Vec<Product>,
    pub gaps: Vec<Gap>,
    pub deposits: Vec<(u64, String, Option<String>)>,
    pub publishing: bool,
    pub fees_moved: bool,
    pub src: Option<Src>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Src {
    pub path: String,
    pub bundle: eravon_goods::bundle::Bundle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leave {
    Close,
    Keep,
    Done,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Again {
    pub path: String,
    pub fingerprint: String,
    pub site: String,
}

impl View {
    pub fn short(&self) -> String {
        self.fingerprint.get(..8).map(|s| format!("{} {}", &s[..4], &s[4..])).unwrap_or_default()
    }

    pub fn total(&self) -> usize {
        self.products.iter().map(|p| p.pieces.len()).sum()
    }

    pub fn listed(&self) -> usize {
        self.products.iter().flat_map(|p| p.pieces.iter()).filter(|(_, r)| r.as_ref().is_ok_and(|s| !s.draft && !s.pending.iter().any(|x| x == g1::POST))).count()
    }

    pub fn ready(&self) -> bool {
        self.gaps.is_empty() && self.total() > 0
    }

    pub fn leave(&self) -> Leave {
        match (self.total(), self.listed()) {
            (0, _) => Leave::Close,
            (n, k) if k == n => Leave::Done,
            _ => Leave::Keep,
        }
    }
}

fn span_of(d: &str, h: &str, m: &str) -> String {
    let n = |s: &str| s.trim().parse::<u64>().unwrap_or(0);
    crate::house::shown::figure::span_text(n(d) * 86_400 + n(h) * 3_600 + n(m) * 60)
}

pub fn products_from(b: &eravon_goods::bundle::Bundle) -> Vec<Product> {
    use eravon_galeed::Value;
    db::order(b)
        .into_iter()
        .map(|i| {
            let d = &b.drafts[i];
            let s = |k: &str| d.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
            let n = |k: &str| s(k).parse::<u64>().unwrap_or(0);
            let refs = eravon_goods::refs::read(&s("description"));
            let images = refs.refs.images.iter().map(|r| (r.name.clone(), b.file(&r.sha256).map_or(0, |f| f.bytes))).collect();
            let ladder = d.get("ladder").and_then(Value::as_arr).map(|a| a.iter().map(|t| (t.get("name").and_then(Value::as_str).unwrap_or_default().to_string(), t.get("pct").and_then(Value::as_str).unwrap_or_default().to_string())).collect()).unwrap_or_default();
            Product { draft: i, name: s("name"), stage: n("stage"), stages: n("stages"), price: s("price"), t1: span_of(&s("t1"), &s("t1h"), &s("t1m")), t2: span_of(&s("t2"), &s("t2h"), &s("t2m")), description: refs.body, ladder, images, pieces: Vec::new() }
        })
        .collect()
}

fn attach(products: &mut [Product], draft: usize, pieces: Vec<(u64, Result<Saved, Said>)>) {
    if let Some(p) = products.iter_mut().find(|p| p.draft == draft) {
        p.pieces = pieces;
    }
}

fn said(e: &db::No) -> Said {
    let (n, d) = e.said();
    Said::bad(&n, d)
}

fn piece_said(e: g1::Fault) -> Said {
    let (n, d) = e.said();
    Said::bad(&n, d)
}

fn as_signed(r: &g1::Row) -> Saved {
    Saved { id: r.id.clone(), chain: r.chain, draft: false, version: r.version, terms_hash: None, verdict: Default::default(), resolved: Default::default(), link: None, link_state: None, company_refused: None, pending: r.pending.clone() }
}

fn product_of(data: &str, addr: &str, draft: usize, pieces: Vec<(u64, Result<Saved, Said>)>, images: Vec<(String, u64)>) -> Option<Product> {
    let id = pieces.iter().find_map(|(_, r)| r.as_ref().ok().map(|s| s.id.clone()))?;
    let d = g1::load_edit(data, addr, &id).ok()?;
    let n = |s: &str| s.parse::<u64>().unwrap_or(0);
    let refs = eravon_goods::refs::read(&d.description);
    let images = refs.refs.images.iter().map(|i| (i.name.clone(), images.iter().find(|(h, _)| *h == i.sha256).map_or(0, |(_, b)| *b))).collect();
    Some(Product { draft, name: d.name.clone(), stage: n(&d.stage), stages: n(&d.stages), price: d.price.clone(), t1: span_of(&d.t1, &d.t1h, &d.t1m), t2: span_of(&d.t2, &d.t2h, &d.t2m), description: refs.body, ladder: d.ladder.iter().map(|t| (t.name.clone(), t.pct.clone())).collect(), images, pieces })
}

fn gaps_of(data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, v: &mut View) {
    let mut gaps: Vec<Gap> = Vec::new();
    let all: Vec<(u64, &Saved)> = v.products.iter().flat_map(|p| p.pieces.iter().filter_map(|(c, r)| r.as_ref().ok().map(|s| (*c, s)))).collect();
    let missing = |cell: &str| all.iter().any(|(_, s)| s.verdict.missing.iter().any(|m| m.cell == cell));
    if missing("payout") {
        gaps.push(Gap::Payout);
    }
    if missing("fund") {
        gaps.push(Gap::Fund);
    }
    for (_, s) in &all {
        for x in &s.resolved.excluded {
            if !gaps.iter().any(|g| matches!(g, Gap::Cand { candidate, .. } if *candidate == x.address)) {
                gaps.push(Gap::Cand { candidate: x.address.clone(), name: x.name.clone(), detail: x.detail.clone() });
            }
        }
    }
    for c in &v.chains {
        if crate::house::orders::wire_on(data, addr, *c).is_err() {
            gaps.push(Gap::Node(*c));
        }
        for (_, s) in all.iter().filter(|(x, _)| x == c) {
            for fee in s.resolved.fees.iter().filter(|fee| fee.priced.is_err()) {
                gaps.push(Gap::Fee { chain: *c, candidate: fee.candidate.clone() });
            }
        }
        let on: Vec<&Saved> = all.iter().filter(|(x, _)| x == c).map(|(_, s)| *s).collect();
        if on.is_empty() {
            continue;
        }
        let k = ctx(data, addr, f, now, signer, *c);
        match eravon_goods::fund::cover_all(&k, &on) {
            Some(eravon_goods::fund::Cover::Short { deposit, token, decimals, .. }) => {
                let shown = crate::house::coin::pair(*c, crate::lang::lang(), &deposit.to_dec(), decimals, &token).0;
                v.deposits.push((*c, shown.clone(), None));
                gaps.push(Gap::Deposit { chain: *c, short: shown });
            }
            Some(eravon_goods::fund::Cover::Unread(w)) => v.deposits.push((*c, String::new(), Some(w.0))),
            None => {
                if let Some((need, token, decimals)) = eravon_goods::fund::need_all(&on) {
                    v.deposits.push((*c, crate::house::coin::pair(*c, crate::lang::lang(), &need.to_dec(), decimals, &token).0, None));
                }
            }
        }
    }
    v.gaps = gaps;
}

fn plan_view(data: &str, addr: &str, p: &db::Plan, path: &str) -> View {
    let b = &p.bundle;
    let table = eravon_cands::table::list(data, addr).unwrap_or_default();
    let from_here = |a: &str| table.iter().any(|r| r.address.eq_ignore_ascii_case(a) && r.from.as_ref().is_some_and(|x| x.bundle == b.fingerprint));
    View {
        fingerprint: b.fingerprint.clone(),
        site: b.from.name.clone(),
        url: b.from.url.clone(),
        chains: p.chains.clone(),
        skipped: p.skipped.clone(),
        token: b.token.clone(),
        cands: b.candidates.iter().enumerate().map(|(i, c)| Cand { kind: c.kind.clone(), address: c.address.clone(), label: c.label.clone(), added: p.adding.contains(&i) || from_here(&c.address) }).collect(),
        products: products_from(b),
        gaps: Vec::new(),
        deposits: Vec::new(),
        publishing: false,
        fees_moved: false,
        src: Some(Src { path: path.to_string(), bundle: b.clone() }),
    }
}

fn token_gaps(v: &mut View, p: &db::Plan) {
    for c in &p.token_missing {
        for n in v.products.iter().map(|x| x.name.clone()).collect::<Vec<_>>() {
            v.gaps.push(Gap::Token { product: n, chain: *c });
        }
    }
}

impl Goods {
    pub fn bundle_import(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, path: &str, again: bool) {
        self.bundle_again = None;
        let len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        if len > eravon_goods::bundle::BUNDLE_MAX {
            self.bundle_refused = Some((eravon_goods::bundle::E_BUNDLE_TOO_LARGE.to_string(), Vec::new()));
            return;
        }
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                self.said = Some(Said::bad("E_APP_IO", format!("{path}: {e}")));
                return;
            }
        };
        let plan = match db::read(&bytes).and_then(|b| db::plan(data, addr, b)) {
            Ok(p) => p,
            Err(e) => {
                self.bundle_refused = Some((e.said().0, e.args()));
                return;
            }
        };
        if !plan.imported.is_empty() && !again {
            self.bundle_again = Some(Again { path: path.to_string(), fingerprint: plan.bundle.fingerprint.clone(), site: plan.bundle.from.name.clone() });
            return;
        }
        if let Err(e) = self.bundle_build(data, addr, f, now, signer, plan, path) {
            self.bundle_refused = Some(e);
            return;
        }
        self.bundle_refused = None;
        self.reload(data, addr);
    }

    fn bundle_build(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, plan: db::Plan, path: &str) -> Result<(), (String, Vec<String>)> {
        let mut v = plan_view(data, addr, &plan, path);
        let mut out = Ok(());
        if plan.chains.iter().any(|c| !plan.token_missing.contains(c)) {
            let registries = f.registries.clone();
            let make = |chain: u64| ctx(data, addr, f, now, signer, chain);
            let route = eravon_watch::wire_parts(data, addr, plan.chains[0]);
            match db::import(&plan, &make, &route, &registries, &|| signer.live()) {
                Ok(got) => {
                    for (i, done) in got.pieces {
                        attach(&mut v.products, i, done.into_iter().map(|d| (d.chain, d.got.map_err(piece_said))).collect());
                    }
                }
                Err(e) => out = Err((e.said().0, e.args())),
            }
        }
        gaps_of(data, addr, f, now, signer, &mut v);
        token_gaps(&mut v, &plan);
        self.bundle = Some(v);
        out
    }

    pub fn bundle_refresh(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer) {
        let Some(v) = self.bundle.as_ref() else { return };
        let (fp, src) = (v.fingerprint.clone(), v.src.clone());
        if db::groups(data, addr, &fp).is_empty() {
            let Some(src) = src else { return };
            match db::plan(data, addr, src.bundle.clone()) {
                Ok(plan) => {
                    self.bundle_refused = self.bundle_build(data, addr, f, now, signer, plan, &src.path).err();
                }
                Err(e) => self.bundle_refused = Some((e.said().0, e.args())),
            }
            return;
        }
        self.bundle_view(data, addr, f, now, signer, &fp, src);
    }

    pub fn bundle_open(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, fingerprint: &str) {
        let kept = self.bundle.as_ref().filter(|v| v.fingerprint == fingerprint).and_then(|v| v.src.clone());
        let src = kept.or_else(|| self.bundle_again.take().filter(|a| a.fingerprint == fingerprint).and_then(|a| std::fs::read(&a.path).ok().and_then(|b| db::read(&b).ok()).map(|bundle| Src { path: a.path, bundle })));
        self.bundle_view(data, addr, f, now, signer, fingerprint, src);
    }

    fn bundle_view(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer, fingerprint: &str, src: Option<Src>) {
        self.bundle_again = None;
        let groups = db::groups(data, addr, fingerprint);
        if groups.is_empty() {
            self.said = Some(Said::bad("E_GOODS_NOTHING", fingerprint.to_string()));
            return;
        }
        let make = |chain: u64| ctx(data, addr, f, now, signer, chain);
        let cands = eravon_cands::table::list(data, addr).unwrap_or_default();
        let site = cands.iter().find_map(|c| c.from.as_ref().filter(|x| x.bundle == fingerprint).map(|x| x.site.clone())).unwrap_or_default();
        let mut products = Vec::new();
        let mut chains: Vec<u64> = Vec::new();
        let mut used: Vec<String> = Vec::new();
        let mut drafts: Vec<(usize, Vec<(u64, Result<Saved, Said>)>)> = Vec::new();
        for (i, lead) in groups {
            let Ok(d) = g1::load_edit(data, addr, &lead) else { continue };
            let Ok(pieces) = g1::pieces_of(data, addr, &lead) else { continue };
            let Some((from, on)) = eravon_cli::deskops::bundle::live_of(&pieces, &lead) else { continue };
            for c in &on {
                if !chains.contains(c) {
                    chains.push(*c);
                }
            }
            used.extend(d.cands.iter().cloned());
            let own = g1::own_cands(data, addr, &pieces, &lead, &d.cands);
            let signed = pieces.iter().filter(|r| !r.revoked).all(|r| !r.draft);
            let done: Vec<(u64, Result<Saved, Said>)> = if signed {
                pieces.iter().filter(|r| !r.revoked).map(|r| (r.chain, Ok(as_signed(r)))).collect()
            } else {
                match g1::save_group(&make, Some(&lead), &d, from, &on, false, &[], &own, g1::Act::Save) {
                    Ok((done, _)) => done.into_iter().map(|x| (x.chain, x.got.map_err(piece_said))).collect(),
                    Err(e) => on.iter().map(|c| (*c, Err(piece_said(e.clone())))).collect(),
                }
            };
            match src.as_ref() {
                Some(_) => drafts.push((i, done)),
                None => {
                    if let Some(p) = product_of(data, addr, i, done, Vec::new()) {
                        products.push(p);
                    }
                }
            }
        }
        if let Some(sb) = src.as_ref() {
            products = products_from(&sb.bundle);
            for (i, done) in drafts {
                attach(&mut products, i, done);
            }
        }
        products.sort_by_key(|p| (p.stage, p.draft));
        let cand_rows = cands
            .iter()
            .filter(|c| used.iter().any(|u| u.eq_ignore_ascii_case(&c.address)))
            .map(|c| Cand { kind: c.kind.clone(), address: c.address.clone(), label: c.label.clone(), added: c.from.as_ref().is_some_and(|x| x.bundle == fingerprint) })
            .collect();
        let plan = src.as_ref().and_then(|sb| db::plan(data, addr, sb.bundle.clone()).ok());
        let (site, url, token) = match src.as_ref() {
            Some(sb) => (sb.bundle.from.name.clone(), sb.bundle.from.url.clone(), sb.bundle.token.clone()),
            None => (site, String::new(), String::new()),
        };
        let skipped = plan.as_ref().map(|p| p.skipped.clone()).unwrap_or_default();
        let mut v = View { fingerprint: fingerprint.to_string(), site, url, chains, skipped, token, cands: cand_rows, products, gaps: Vec::new(), deposits: Vec::new(), publishing: false, fees_moved: false, src };
        gaps_of(data, addr, f, now, signer, &mut v);
        if let Some(p) = plan.as_ref() {
            token_gaps(&mut v, p);
        }
        self.bundle = Some(v);
    }

    pub fn bundle_publish(&mut self, data: &str, addr: &str, f: &Field, now: u64, signer: &eravon_goods::sign::Signer) {
        let Some(fp) = self.bundle.as_ref().map(|v| v.fingerprint.clone()) else { return };
        let make = |chain: u64| ctx(data, addr, f, now, signer, chain);
        let signed = match db::sign(data, addr, &fp, &make) {
            Ok(s) => s,
            Err(e) => {
                self.said = Some(said(&e));
                return;
            }
        };
        let moved = signed.iter().any(|s| matches!(&s.got, Err((n, _)) if n == g1::E_GOODS_FEES_UNSEEN));
        let ready: Vec<(u64, String)> = signed.iter().filter_map(|s| s.got.as_ref().ok().filter(|sv| sv.pending.iter().any(|p| p == g1::POST)).map(|sv| (s.chain, sv.id.clone()))).collect();
        let failed = signed.iter().find_map(|s| s.got.as_ref().err().cloned());
        let src = self.bundle.as_ref().and_then(|v| v.src.clone());
        self.bundle_view(data, addr, f, now, signer, &fp, src);
        if let Some(v) = self.bundle.as_mut() {
            v.fees_moved = moved;
        }
        if moved {
            self.said = Some(Said { tone: Tone::Bad, name: g1::E_GOODS_FEES_MOVED.into(), detail: String::new() });
        } else if let Some((n, d)) = failed {
            self.said = Some(Said::bad(&n, d));
        }
        if !ready.is_empty() {
            let rows = self.gas_rows(data, addr, f, now, signer, &ready);
            if !rows.is_empty() {
                self.pass = Some(super::Pass::Gas { rows, short: Vec::new() });
            }
        }
    }

    pub fn bundle_leave(&mut self) {
        self.bundle = None;
        self.bundle_again = None;
    }
}

pub fn gap_go(g: &Gap) -> Option<(&'static str, Option<&'static str>)> {
    match gap_key(g) {
        "wallet" => Some((crate::house::seam::PAGE_WALLET, None)),
        "network" => Some((crate::house::seam::PAGE_SETTINGS, Some("network"))),
        "tokens" => Some((crate::house::seam::PAGE_SETTINGS, Some("tokens"))),
        "cands" => Some((crate::house::seam::PAGE_CANDS, None)),
        _ => None,
    }
}

pub fn gap_key(g: &Gap) -> &'static str {
    match g {
        Gap::Payout | Gap::Fund | Gap::Deposit { .. } => "wallet",
        Gap::Node(_) => "network",
        Gap::Token { .. } => "tokens",
        Gap::Fee { .. } => "retry",
        Gap::Cand { .. } => "cands",
    }
}

pub fn gap_word(g: &Gap) -> &'static str {
    match g {
        Gap::Payout => "payout",
        Gap::Fund => "fund",
        Gap::Deposit { .. } => "deposit",
        Gap::Node(_) => "node",
        Gap::Token { .. } => "token",
        Gap::Fee { .. } => "fee",
        Gap::Cand { .. } => "cand",
    }
}

pub fn out(g: &Goods) -> Option<eravon_literals::json::Out> {
    use eravon_literals::json::Out;
    let mut m: Vec<(&'static str, Out)> = Vec::new();
    if let Some(v) = &g.bundle {
        let products: Vec<Out> = v
            .products
            .iter()
            .map(|p| {
                let pieces: Vec<Out> = p
                    .pieces
                    .iter()
                    .map(|(c, r)| match r {
                        Ok(sv) => Out::O(vec![("chainId", Out::N(*c)), ("draft", Out::B(sv.draft)), ("id", Out::S(sv.id.clone())), ("pending", Out::A(sv.pending.iter().map(|x| Out::S(x.clone())).collect()))]),
                        Err(e) => Out::O(vec![("chainId", Out::N(*c)), ("why", e.out())]),
                    })
                    .collect();
                Out::O(vec![("name", Out::S(p.name.clone())), ("pieces", Out::A(pieces)), ("price", Out::S(p.price.clone()))])
            })
            .collect();
        let cands: Vec<Out> = v.cands.iter().map(|c| Out::O(vec![("added", Out::B(c.added)), ("address", Out::S(c.address.clone())), ("kind", Out::S(c.kind.clone()))])).collect();
        m.push((
            "bundle",
            Out::O(vec![
                ("cands", Out::A(cands)),
                ("feesMoved", Out::B(v.fees_moved)),
                ("fingerprint", Out::S(v.fingerprint.clone())),
                ("gaps", Out::A(v.gaps.iter().map(|g| Out::S(gap_word(g).into())).collect())),
                ("leave", Out::S(match v.leave() {
                    Leave::Close => "close",
                    Leave::Keep => "keep",
                    Leave::Done => "done",
                }.into())),
                ("listed", Out::N(v.listed() as u64)),
                ("products", Out::A(products)),
                ("publishing", Out::B(v.publishing)),
                ("ready", Out::B(v.ready())),
                ("site", Out::S(v.site.clone())),
                ("total", Out::N(v.total() as u64)),
            ]),
        ));
    }
    if let Some(a) = &g.bundle_again {
        m.push(("bundleAgain", Out::O(vec![("fingerprint", Out::S(a.fingerprint.clone())), ("path", Out::S(a.path.clone()))])));
    }
    if let Some((n, args)) = &g.bundle_refused {
        m.push(("bundleRefused", Out::O(vec![("args", Out::A(args.iter().map(|x| Out::S(x.clone())).collect())), ("name", Out::S(n.clone()))])));
    }
    (!m.is_empty()).then_some(Out::O(m))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle() -> eravon_goods::bundle::Bundle {
        let d = |name: &str, desc: &str| eravon_galeed::canon::read_open(format!(r#"{{"deliveryNote":"","description":"{desc}","ladder":[{{"name":"驳回","pct":"0"}}],"name":"{name}","price":"12.5","t1":"7","t1h":"0","t1m":"0","t2":"3","t2h":"12","t2m":"0"}}"#).as_bytes()).expect("a draft");
        let h = "ab".repeat(32);
        eravon_goods::bundle::Bundle {
            fingerprint: "cd".repeat(32),
            from: eravon_goods::bundle::From { name: "圣山市场".into(), url: "https://shop.example".into() },
            chains: vec![1],
            token: "MOCK".into(),
            candidates: vec![eravon_goods::bundle::Cand { kind: "judge".into(), address: format!("0x{}", "d1".repeat(20)), label: "甲".into() }],
            drafts: vec![d("海报", &format!("好\\n\\n```eravon.goods-refs/1\\nimage {h} poster.png\\n```")), d("课程", "好")],
            files: vec![eravon_goods::bundle::File { path: "images/poster.png".into(), sha256: h, bytes: 21 }],
        }
    }

    #[test]
    fn the_preview_lists_every_product_of_the_bundle_with_its_units_and_image_bytes_before_anything_is_saved() {
        let p = products_from(&bundle());
        assert_eq!(p.len(), 2, "victim: a seller shown no products because a token is not added yet");
        assert!(p.iter().all(|x| x.pieces.is_empty()), "nothing is saved yet");
        assert_eq!(p[0].images, vec![("poster.png".to_string(), 21)], "the image keeps its bytes from the bundle, before and after signing");
        assert_eq!(p[0].t1, crate::house::shown::figure::span_text(7 * 86_400), "periods carry their unit");
        assert_eq!(p[0].t2, crate::house::shown::figure::span_text(3 * 86_400 + 12 * 3_600));
    }

    #[test]
    fn the_leave_key_says_what_leaving_does() {
        let saved = |draft: bool, pending: Vec<String>| Ok(Saved { id: "p1".into(), chain: 1, draft, version: 1, terms_hash: None, verdict: Default::default(), resolved: Default::default(), link: None, link_state: None, company_refused: None, pending });
        let mut v = View { fingerprint: "f".into(), site: String::new(), url: String::new(), chains: vec![1], skipped: Vec::new(), token: String::new(), cands: Vec::new(), products: products_from(&bundle()), gaps: Vec::new(), deposits: Vec::new(), publishing: false, fees_moved: false, src: None };
        assert_eq!(v.leave(), Leave::Close, "victim: a seller told the products are kept as drafts when none was saved");
        v.products[0].pieces = vec![(1, saved(true, Vec::new()))];
        assert_eq!(v.leave(), Leave::Keep);
        v.products[0].pieces = vec![(1, saved(false, Vec::new()))];
        assert_eq!(v.leave(), Leave::Done, "all listed: the key goes back to the products");
        v.products[0].pieces = vec![(1, saved(false, vec![g1::POST.to_string()]))];
        assert_eq!(v.leave(), Leave::Keep, "signed but not on the board is not done");
    }

    #[test]
    fn each_gap_key_lands_on_the_page_it_names() {
        use crate::house::seam::{PAGE_CANDS, PAGE_SETTINGS, PAGE_WALLET};
        assert_eq!(gap_go(&Gap::Token { product: "x".into(), chain: 1 }), Some((PAGE_SETTINGS, Some("tokens"))), "victim: a seller sent to the settings home and left to find the token section");
        assert_eq!(gap_go(&Gap::Node(1)), Some((PAGE_SETTINGS, Some("network"))));
        assert_eq!(gap_go(&Gap::Cand { candidate: "c".into(), name: "n".into(), detail: String::new() }), Some((PAGE_CANDS, None)));
        assert_eq!(gap_go(&Gap::Payout), Some((PAGE_WALLET, None)));
        assert_eq!(gap_go(&Gap::Fee { chain: 1, candidate: "c".into() }), None, "a fee not read is read again on the page");
        for s in ["tokens", "network"] {
            assert!(crate::house::settings::Section::of(s).is_some(), "{s} is a settings section");
        }
    }
}
