use eravon_export::docs::Side;
use eravon_export::pick::Pick;
use eravon_literals::json::Out;
use eravon_recheck::report::Item;
use eravon_statement::Statement;

use crate::house::seller::Said;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Dossier,
    Statement,
}

impl Tab {
    pub const fn name(self) -> &'static str {
        match self {
            Tab::Dossier => "dossier",
            Tab::Statement => "statement",
        }
    }
    pub fn of(s: &str) -> Option<Tab> {
        match s {
            "dossier" => Some(Tab::Dossier),
            "statement" => Some(Tab::Statement),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub tab: Tab,
    pub files: Vec<String>,
    pub report: Option<Result<Vec<Item>, Said>>,
    pub selfcheck: Option<String>,
    pub shape: Option<eravon_cli::deskops::export::Shape>,
    pub statement: Option<Statement>,
    pub compliance: Option<Result<String, Said>>,
    pub pdf: Option<Result<String, Said>>,
    pub zip: Option<Result<String, Said>>,
    pub csv: Option<Result<String, Said>>,
}

#[derive(Clone, Debug, Default)]
pub struct Export {
    pub tab: Tab,
    pub me: String,
    pub buyer: bool,
    pub owners: Vec<String>,
    pub keys: Vec<String>,
    pub picks: Option<Result<Vec<Pick>, Said>>,
    pub picker: bool,
    pub q: String,
    pub from: String,
    pub to: String,
    pub shown: Option<Result<Vec<usize>, Said>>,
    pub sel: Option<String>,
    pub sel_chain: Option<u64>,
    pub dir: String,
    pub said: Option<Said>,
    pub done: Option<Result<Outcome, Said>>,
    pub short: Vec<u64>,
}

pub fn gather(chains: &[u64], mut read: impl FnMut(u64) -> Result<Vec<Pick>, Said>) -> (Result<Vec<Pick>, Said>, Vec<u64>) {
    let mut picks = Vec::new();
    let mut first: Option<Said> = None;
    let mut parts = Vec::new();
    for &chain in chains {
        match read(chain) {
            Ok(p) => {
                picks.extend(p);
                parts.push((chain, true));
            }
            Err(e) => {
                first.get_or_insert(e);
                parts.push((chain, false));
            }
        }
    }
    let short = crate::house::home::short_of(&parts, chains);
    match first {
        Some(e) if picks.is_empty() => (Err(e), short),
        _ => (Ok(picks), short),
    }
}

#[derive(Clone, Debug)]
pub struct Job {
    pub chain: u64,
    pub tab: Tab,
    pub data: String,
    pub me: String,
    pub buyer: bool,
    pub owners: Vec<String>,
    pub record: String,
    pub dir: String,
    pub registries: Vec<String>,
    pub now: u64,
    pub lang: crate::house::i18n::Lang,
}

fn said((n, d): eravon_export::Why) -> Said {
    Said::bad(&n, d)
}

impl Export {
    pub fn open(s: &eravon_vault::session::Session, data: &str, me: &str, buyer: bool) -> Export {
        crate::house::mark::mark(eravon_export::mark::FEATURE);
        let mut e = Export { me: me.to_ascii_lowercase(), buyer, ..Export::default() };
        e.reload(s, data, me);
        e
    }

    pub fn reload(&mut self, s: &eravon_vault::session::Session, data: &str, me: &str) {
        self.me = me.to_ascii_lowercase();
        self.dir = last_dir(data);
        self.picks = Some((|| {
            eravon_vault::session::need_open(s).map_err(|e| crate::house::said_of(&e))?;
            let (owners, keys) = if self.buyer {
                let (o, k) = crate::house::buyer_orders::key_set(s, me)?;
                (o, k)
            } else {
                let k = eravon_orders::table::keys_of(data, me, eravon_scan::scan::Side::Seller).map_err(said)?;
                (eravon_vault::store::archive_of(data, me).map_err(|e| said((e.name().to_string(), e.detail())))?, k)
            };
            self.owners = owners.clone();
            self.keys = keys.clone();
            let side = self.side();
            let chains = crate::house::sync::chains_of(data, me, crate::house::sync::TRADE);
            let (got, short) = gather(&chains, |chain| crate::house::orders::wire_on(data, me, chain).and_then(|w| eravon_export::pick::picks(data, &owners, &keys, side, &crate::house::orders::sw(&w)).map_err(said)));
            self.short = short;
            let mut picks = got?;
            if self.buyer {
                let files = eravon_cli::deskops::buyerpage::Files::of(data, &owners);
                for p in picks.iter_mut() {
                    let (product, seller) = crate::house::buyer_orders::product_and_seller(&files, &p.row.instance);
                    if p.row.product.is_empty() {
                        p.row.product = product;
                    }
                    p.row.label = seller;
                }
            }
            Ok(picks)
        })());
        self.search();
        if let Some(sel) = self.sel.clone() {
            if self.pick_on(self.sel_chain, &sel).is_none() {
                self.sel = None;
                self.sel_chain = None;
            }
        }
    }

    fn side(&self) -> Side {
        if self.buyer { Side::Buyer } else { Side::Seller }
    }

    pub fn pick(&self, instance: &str) -> Option<&Pick> {
        self.pick_on(None, instance)
    }

    pub fn pick_on(&self, chain: Option<u64>, instance: &str) -> Option<&Pick> {
        self.picks.as_ref()?.as_ref().ok()?.iter().find(|p| chain.is_none_or(|c| c == p.row.chain_id) && p.row.instance.eq_ignore_ascii_case(instance))
    }

    pub fn search(&mut self) {
        self.shown = match &self.picks {
            Some(Ok(p)) => Some(eravon_export::pick::search(p, &self.q, &self.from, &self.to).map_err(said)),
            _ => None,
        };
    }

    pub fn choose(&mut self, instance: &str, chain: Option<u64>) -> Result<(), Said> {
        let p = self.pick_on(chain, instance).ok_or_else(|| Said::bad("E_S7_NONE", crate::fill!(crate::house::i18n::Key::ExNotInTable; instance.to_string())))?;
        if !p.ready() {
            return Err(Said::bad("E_S7_MISSING", crate::fill!(crate::house::i18n::Key::ExLacks; missing_words(&p.missing))));
        }
        let (instance, on) = (p.row.instance.to_ascii_lowercase(), p.row.chain_id);
        self.sel = Some(instance);
        self.sel_chain = Some(on);
        self.picker = false;
        self.done = None;
        Ok(())
    }

    pub fn set_dir(&mut self, data: &str, now: u64, dir: &str) -> Result<(), Said> {
        crate::house::settings::write_global(data, now, |g| g.export_dir = dir.to_string())?;
        self.dir = dir.to_string();
        Ok(())
    }

    pub fn plan(&self, data: &str, registries: &[String], now: u64) -> Result<Job, Said> {
        self.plan_at(None, data, registries, now)
    }

    pub fn plan_at(&self, once: Option<&str>, data: &str, registries: &[String], now: u64) -> Result<Job, Said> {
        let dir = once.map(str::trim).filter(|d| !d.is_empty()).unwrap_or(&self.dir);
        let sel = self.sel.as_deref().ok_or_else(|| Said::bad("E_S7_NO_ORDER", crate::house::i18n::t(crate::house::i18n::Key::ExPickFirst)))?;
        let p = self.pick_on(self.sel_chain, sel).ok_or_else(|| Said::bad("E_S7_NONE", crate::fill!(crate::house::i18n::Key::ExNotInTable; sel.to_string())))?;
        if !p.ready() {
            return Err(Said::bad("E_S7_MISSING", crate::fill!(crate::house::i18n::Key::ExLacks; missing_words(&p.missing))));
        }
        if dir.is_empty() {
            return Err(Said::bad("E_S7_NO_DIR", crate::house::i18n::t(crate::house::i18n::Key::ExDirFirst)));
        }
        Ok(Job {
            chain: p.row.chain_id,
            tab: self.tab,
            data: data.to_string(),
            me: self.me.clone(),
            buyer: self.buyer,
            owners: self.owners.clone(),
            record: p.row.record.clone(),
            dir: dir.to_string(),
            registries: registries.to_vec(),
            now,
            lang: crate::house::i18n::current(),
        })
    }

    pub fn rows(&self) -> Out {
        let s = |x: &str| Out::S(x.to_string());
        let mut m: Vec<(&'static str, Out)> = vec![
            ("dir", s(&self.dir)),
            ("from", s(&self.from)),
            ("picker", Out::B(self.picker)),
            ("q", s(&self.q)),
            ("seat", s(if self.buyer { "buyer" } else { "seller" })),
            ("short", Out::A(self.short.iter().map(|c| Out::N(*c)).collect())),
            ("tab", s(self.tab.name())),
            ("to", s(&self.to)),
        ];
        if let Some(x) = &self.sel {
            m.push(("sel", s(x)));
        }
        if let Some(x) = &self.said {
            m.push(("said", x.out()));
        }
        match &self.picks {
            Some(Ok(ps)) => {
                let shown: Vec<usize> = match &self.shown {
                    Some(Ok(v)) => v.clone(),
                    _ => (0..ps.len()).collect(),
                };
                m.push((
                    "picks",
                    Out::A(
                        shown
                            .iter()
                            .filter_map(|i| ps.get(*i))
                            .map(|p| {
                                Out::O(vec![
                                    ("buyer", s(&p.row.buyer)),
                                    ("caseId", s(&p.row.case_id)),
                                    ("chainId", Out::N(p.row.chain_id)),
                                    ("instance", s(&p.row.instance)),
                                    ("missing", Out::A(p.missing.iter().map(|x| s(x)).collect())),
                                    ("number", s(&p.row.number)),
                                    ("placed", Out::N(p.row.placed)),
                                    ("product", s(&p.row.product)),
                                    ("ready", Out::B(p.ready())),
                                    ("record", s(&p.row.record)),
                                ])
                            })
                            .collect(),
                    ),
                ));
            }
            Some(Err(e)) => m.push(("picks", e.out())),
            None => {}
        }
        if let Some(Err(e)) = &self.shown {
            m.push(("search", e.out()));
        }
        match &self.done {
            Some(Ok(o)) => m.push(("done", outcome_rows(o))),
            Some(Err(e)) => m.push(("done", e.out())),
            None => {}
        }
        Out::O(m)
    }
}

fn last_dir(data: &str) -> String {
    eravon_vault::store::read_global(data).map(|g| g.export_dir).unwrap_or_default()
}


pub fn run(j: &Job, still: &dyn Fn() -> bool) -> Result<Outcome, Said> {
    use eravon_cli::deskops::export as x;
    let w = crate::house::orders::wire_on(&j.data, &j.me, j.chain)?;
    let kind = match j.tab {
        Tab::Dossier => x::Kind::Dossier,
        Tab::Statement => x::Kind::Statement,
    };
    let job = x::Job { kind, data: j.data.clone(), writer: crate::house::seam::WRITER.to_string(), me: j.me.clone(), buyer: j.buyer, owners: j.owners.clone(), record: j.record.clone(), dir: j.dir.clone(), registries: j.registries.clone(), now: j.now };
    let said_no = |n: eravon_cli::deskops::No| match n.name.as_str() {
        x::R_MISSING => Said::bad(x::R_MISSING, crate::fill!(crate::house::i18n::Key::ExLacks; missing_words(&n.facts))),
        x::R_STALE => crate::house::stale(),
        _ => Said::bad(&n.name, n.detail()),
    };
    let o = eravon_cli::deskops::export::run(&job, &w, still).map_err(said_no)?;
    let report = o.report.map(|r| r.map_err(|n| Said::bad(&n.name, n.detail())));
    let facts = crate::house::transcript::Facts { lang: j.lang, buyer: j.buyer, now: j.now, chain: j.chain, report: report.clone() };
    let made = match j.tab {
        Tab::Dossier => o.files.first().map(|d| crate::house::transcript::dossier(d, &facts)).unwrap_or_default(),
        Tab::Statement => crate::house::transcript::statement(&o.files, &facts),
    };
    Ok(Outcome {
        tab: j.tab,
        files: o.files,
        report,
        selfcheck: o.selfcheck,
        shape: o.shape,
        statement: o.statement,
        compliance: o.compliance.map(|r| r.map_err(|n| Said::bad(&n.name, n.detail()))),
        pdf: made.pdf,
        zip: made.zip,
        csv: made.csv,
    })
}

pub fn pieces(o: &Outcome) -> [(crate::house::transcript::Ext, Option<&Result<String, Said>>); 3] {
    use crate::house::transcript::Ext;
    [(Ext::Pdf, o.pdf.as_ref()), (Ext::Zip, o.zip.as_ref()), (Ext::Csv, o.csv.as_ref())]
}

pub fn outcome_rows(o: &Outcome) -> Out {
    use eravon_cli::deskops::{export as x, No};
    let no = |s: &Said| No::new(&s.name, vec![s.detail.clone()]);
    let raw = x::Outcome {
        kind: match o.tab {
            Tab::Dossier => x::Kind::Dossier,
            Tab::Statement => x::Kind::Statement,
        },
        files: o.files.clone(),
        report: o.report.as_ref().map(|r| r.clone().map_err(|e| no(&e))),
        selfcheck: o.selfcheck.clone(),
        shape: o.shape.clone(),
        statement: o.statement.clone(),
        compliance: o.compliance.as_ref().map(|r| r.clone().map_err(|e| no(&e))),
    };
    let mut m = match raw.out_by(&|n: &No| Said::bad(&n.name, n.detail()).out()) {
        Out::O(m) => m,
        other => return other,
    };
    for (ext, got) in pieces(o) {
        match got {
            Some(Ok(p)) => m.push((ext.word(), Out::S(p.clone()))),
            Some(Err(e)) => m.push((ext.word(), Out::O(vec![("detail", Out::S(e.detail.clone())), ("name", Out::S(e.name.clone()))]))),
            None => {}
        }
    }
    Out::O(m)
}

pub const NEEDS: [&str; 2] = ["E_S7_NO_ORDER", "E_S7_NO_DIR"];

fn missing_words(m: &[impl AsRef<str>]) -> String {
    let now = crate::house::i18n::current();
    m.iter().map(|x| crate::house::i18n::library(now, x.as_ref())).collect::<Vec<_>>().join(&crate::house::i18n::t(crate::house::i18n::Key::ListJoin))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_round_trip() {
        for t in [Tab::Dossier, Tab::Statement] {
            assert_eq!(Tab::of(t.name()), Some(t));
        }
    }

    #[test]
    fn the_three_transcript_keys_follow_the_original_and_vanish_when_absent() {
        let mut o = Outcome { tab: Tab::Statement, files: vec!["/o/statement-a-1.json".into()], report: None, selfcheck: None, shape: None, statement: None, compliance: None, pdf: Some(Ok("/o/statement-a-1.pdf".into())), zip: None, csv: Some(Err(Said::bad(crate::house::transcript::E_TRANSCRIPT, "/o 写不进"))) };
        let text = String::from_utf8(eravon_literals::json::write(&outcome_rows(&o))).expect("utf8");
        assert!(text.contains(r#""files":["/o/statement-a-1.json"]"#), "victim: an anchor reading files[0] that finds a transcript there: {text}");
        assert!(text.contains(r#""pdf":"/o/statement-a-1.pdf""#) && !text.contains(r#""zip""#), "{text}");
        assert!(text.contains(r#""csv":{"detail":"/o 写不进","name":"E_S7_TRANSCRIPT"}"#), "a transcript not written answers its named fault, no tone: {text}");
        o.pdf = None;
        o.csv = None;
        let bare = String::from_utf8(eravon_literals::json::write(&outcome_rows(&o))).expect("utf8");
        assert!(!bare.contains("pdf") && !bare.contains("csv"), "{bare}");
    }

    #[test]
    fn plan_needs_an_order_and_a_dir() {
        let e = Export::default();
        assert_eq!(e.plan("/x", &[], 1).err().map(|s| s.name), Some("E_S7_NO_ORDER".to_string()));
    }
}

crate::house::merge::lands!(Export {
    whole: [me, buyer],
    data: [owners, keys, picks, short, shown, done, dir],
    page: [tab, picker, q, from, to, sel, sel_chain],
    keyed(|_: &Export| ()): [],
    nested: [],
    said: [said],
});

#[cfg(test)]
mod once_tests {
    pub(super) fn pick() -> eravon_export::pick::Pick {
        let row = eravon_orders::table::Row {
            chain_id: 1,
            instance: format!("0x{:040x}", 9),
            case_id: String::new(),
            record: "r".into(),
            number: "9".into(),
            buyer: String::new(),
            party: String::new(),
            label: String::new(),
            product: String::new(),
            amount: "1".into(),
            token: String::new(),
            status: Err((String::new(), String::new())),
            deadline: 0,
            placed: 1,
            block: None,
            chain: None,
            local: None,
            handed: false,
            note: String::new(),
            seen: Default::default(),
            terms_hash: String::new(),
            decimals: None,
            past: false,
            logic: String::new(),
            series: None,
        };
        eravon_export::pick::Pick { row, missing: Vec::new() }
    }

    #[test]
    fn a_place_given_for_one_export_is_used_once_and_kept_nowhere() {
        let p = pick();
        let e = super::Export { picks: Some(Ok(vec![p.clone()])), sel: Some(p.row.instance.clone()), sel_chain: Some(1), ..super::Export::default() };
        let job = e.plan_at(Some("/scratch/outbox/1-0"), "/data", &[], 1).expect("plans with the place given");
        assert_eq!(job.dir, "/scratch/outbox/1-0");
        assert_eq!(e.dir, "", "victim: a phone backup restored on the desktop carrying the phone's scratch folder as the export place");
        assert_eq!(e.plan_at(None, "/data", &[], 1).map(|_| ()).expect_err("no place").name, "E_S7_NO_DIR");
    }
}

#[cfg(test)]
mod short_tests {
    #[test]
    fn a_chain_that_could_not_be_read_is_named_beside_the_orders_the_others_gave() {
        let down = || crate::house::seller::Said::bad("E_NODE", "down".to_string());
        let (got, short) = super::gather(&[1, 10], |c| if c == 10 { Err(down()) } else { Ok(vec![super::once_tests::pick()]) });
        assert_eq!(got.map(|p| p.len()).ok(), Some(1), "the orders of the chain read are offered");
        assert_eq!(short, vec![10], "victim: one exporting while one chain's node is down, handed a dossier short of that chain's orders without a word");
        let (got, short) = super::gather(&[1, 10], |_| Ok(Vec::new()));
        assert!(got.is_ok() && short.is_empty(), "every chain read: no line");
        let (got, short) = super::gather(&[1, 10], |_| Err(down()));
        assert!(got.is_err() && short.is_empty(), "nothing read: the page names the failure itself");
    }
}
