use eravon_literals::json::Out;

use crate::answer::ok;
use crate::deskops::bundle::{self as db, No};
use crate::fault::{Fault, R};
use crate::home::{self, Ctx};
use crate::shared::{self, Flags};

fn down(n: No) -> Fault {
    let (token, why) = n.said();
    Fault::Down { layer: "S1", token, why }
}

fn strs(v: &[String]) -> Out {
    Out::A(v.iter().map(|x| Out::S(x.clone())).collect())
}

fn nums(v: &[u64]) -> Out {
    Out::A(v.iter().map(|x| Out::N(*x)).collect())
}

pub fn preview_rows(p: &db::Plan) -> Vec<(&'static str, Out)> {
    let b = &p.bundle;
    let cands: Vec<Out> = b
        .candidates
        .iter()
        .enumerate()
        .map(|(i, c)| Out::O(vec![("added", Out::B(p.adding.contains(&i))), ("address", Out::S(c.address.clone())), ("kind", Out::S(c.kind.clone())), ("label", Out::S(c.label.clone()))]))
        .collect();
    let products: Vec<Out> = db::order(b)
        .into_iter()
        .map(|i| {
            let d = &b.drafts[i];
            let s = |k: &str| Out::S(d.get(k).and_then(eravon_galeed::Value::as_str).unwrap_or_default().to_string());
            Out::O(vec![("draft", Out::N(i as u64)), ("name", s("name")), ("price", s("price")), ("stage", s("stage")), ("stages", s("stages")), ("t1", s("t1")), ("t2", s("t2"))])
        })
        .collect();
    let files: Vec<Out> = b.files.iter().map(|f| Out::O(vec![("bytes", Out::N(f.bytes)), ("path", Out::S(f.path.clone())), ("sha256", Out::S(f.sha256.clone()))])).collect();
    vec![
        ("candidates", Out::A(cands)),
        ("chains", nums(&p.chains)),
        ("files", Out::A(files)),
        ("fingerprint", Out::S(b.fingerprint.clone())),
        ("from", Out::O(vec![("name", Out::S(b.from.name.clone())), ("url", Out::S(b.from.url.clone()))])),
        ("imported", strs(&p.imported)),
        ("products", Out::A(products)),
        ("skipped", nums(&p.skipped)),
        ("token", Out::S(b.token.clone())),
        ("tokenMissing", nums(&p.token_missing)),
    ]
}

pub(super) fn product_import(c: &Ctx, f: &Flags) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let path = f.need("--file").map_err(|m| Fault::Arg(format!("{m:?}")))?;
    let dry = match f.one("--dry-run") {
        None | Some("false") => false,
        Some("true") => true,
        Some(v) => return Err(Fault::Arg(format!("--dry-run 只收 true 或 false,给的是 {v:?}"))),
    };
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > eravon_goods::bundle::BUNDLE_MAX) {
        return Err(Fault::Down { layer: "S1", token: eravon_goods::bundle::E_BUNDLE_TOO_LARGE.into(), why: format!("{path} is over {} bytes", eravon_goods::bundle::BUNDLE_MAX) });
    }
    let bytes = home::read_bounded(&path)?;
    let b = db::read(&bytes).map_err(down)?;
    let p = db::plan(&c.data, &who, b).map_err(down)?;
    let reimport = match f.one("--reimport") {
        None | Some("false") => false,
        Some("true") => true,
        Some(v) => return Err(Fault::Arg(format!("--reimport 只收 true 或 false,给的是 {v:?}"))),
    };
    let mut rows = preview_rows(&p);
    if !dry {
        db::again_gate(&p, reimport).map_err(down)?;
    }
    if dry {
        rows.push(("dryRun", Out::B(true)));
        rows.sort_by(|a, b| a.0.cmp(b.0));
        return Ok(ok(rows));
    }
    let session = c.session(f.one("--passcode"))?;
    let signer = eravon_goods::sign::Signer::of(Some(&session), &who);
    let registries = f.many("--registry");
    let make = |chain: u64| super::goods::goods_ctx_on(c, f, &who, &signer, &registries, chain);
    let route = shared::route_on(f, c, Some(&who), p.chains[0]);
    let got = db::import(&p, &make, &route, &registries, &|| true).map_err(down)?;
    let undone: Vec<(String, String, String)> = got.pieces.iter().flat_map(|(_, done)| done.iter()).filter_map(|d| d.got.as_ref().err().map(|e| (format!("{}@{}", d.id.clone().unwrap_or_default(), d.chain), e.said().0, e.said().1))).collect();
    let products: Vec<Out> = got
        .pieces
        .iter()
        .map(|(i, done)| {
            let each: Vec<Out> = done
                .iter()
                .map(|d| match &d.got {
                    Ok(sv) => Out::O(vec![("chainId", Out::N(d.chain)), ("draft", Out::B(sv.draft)), ("fees", Out::A(sv.resolved.fees.iter().map(super::goods::fee_out).collect())), ("id", Out::S(sv.id.clone())), ("missing", sv.verdict.rows())]),
                    Err(e) => {
                        let (n, w) = e.said();
                        Out::O(vec![("chainId", Out::N(d.chain)), ("id", Out::S(d.id.clone().unwrap_or_default())), ("why", Out::O(vec![("detail", Out::S(w)), ("token", Out::S(n))]))])
                    }
                })
                .collect();
            Out::O(vec![("draft", Out::N(*i as u64)), ("pieces", Out::A(each))])
        })
        .collect();
    rows.retain(|(k, _)| *k != "products");
    rows.push(("candidatesAdded", strs(&got.added)));
    rows.push(("products", Out::A(products)));
    rows.push(("seriesId", got.series.map_or(Out::Null, Out::S)));
    if !undone.is_empty() {
        return Ok(crate::answer::undone("S1", &undone, rows));
    }
    rows.sort_by(|a, b| a.0.cmp(b.0));
    Ok(ok(rows))
}

pub(super) fn bundle_publish(c: &Ctx, f: &Flags, fingerprint: &str) -> R<Out> {
    let who = c.who(f.one("--address"))?;
    let session = c.session(f.one("--passcode"))?;
    let signer = eravon_goods::sign::Signer::of(Some(&session), &who);
    let registries = f.many("--registry");
    let make = |chain: u64| super::goods::goods_ctx_on(c, f, &who, &signer, &registries, chain);
    let signed = db::sign(&c.data, &who, fingerprint, &make).map_err(down)?;
    let sending = crate::send::asked(f);
    let mut out: Vec<Out> = Vec::new();
    let mut stopped: Option<Fault> = None;
    for s in signed {
        let mut m = vec![("chainId", Out::N(s.chain)), ("draft", Out::N(s.draft as u64)), ("id", Out::S(s.id.clone())), ("stage", Out::N(s.stage))];
        match s.got {
            Err((token, why)) => {
                m.push(("sent", Out::B(false)));
                m.push(("why", Out::O(vec![("detail", Out::S(why.clone())), ("token", Out::S(token.clone()))])));
                stopped.get_or_insert(Fault::Down { layer: "S1", token, why });
            }
            Ok(mut sv) => {
                let mut posted = false;
                if sv.pending.iter().any(|p| p == eravon_goods::goods::POST) {
                    let w = shared::wire_on(f, c, Some(&who), s.chain)?;
                    let g = make(s.chain);
                    let mut k = super::goods::KeySend { c, f, w: &w, who: &who, rows: Vec::new(), held: None, last: None };
                    match eravon_goods::goods::post(&g, &sv.id, &mut k) {
                        Ok(p) => {
                            sv.link = Some(p.link);
                            posted = true;
                            m.push(("postedTx", Out::S(p.tx)));
                        }
                        Err(eravon_goods::goods::Fault::Unsent { name, .. }) if name == eravon_goods::goods::HELD => {}
                        Err(e) => {
                            let (token, why) = e.said();
                            m.push(("why", Out::O(vec![("detail", Out::S(why.clone())), ("token", Out::S(token.clone()))])));
                            stopped.get_or_insert(Fault::Down { layer: "S1", token, why });
                        }
                    }
                    m.push(("txs", Out::A(k.rows)));
                    m.extend(super::goods::vault_said(c, &w, &who));
                }
                m.push(("link", sv.link.clone().map_or(Out::Null, Out::S)));
                m.push(("sent", Out::B(posted || !sending && sv.link.is_some())));
            }
        }
        m.sort_by(|a, b| a.0.cmp(b.0));
        out.push(Out::O(m));
    }
    let rows = vec![("fingerprint", Out::S(fingerprint.to_string())), ("pieces", Out::A(out.clone()))];
    match stopped {
        Some(e) => Err(Fault::Group { stop: Box::new(e), chains: crate::fault::Rows(out) }),
        None => Ok(ok(rows)),
    }
}
