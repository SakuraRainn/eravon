use super::ops;
use crate::house::act::Act;
use crate::shell::Shell;
use eravon_casepost::letter::{self, Type};
use eravon_casepost::transcript::{Paper, Params, Person};
use eravon_literals::json::Out;

fn words(line: &eravon_casepost::letter::Line, title: &str) -> Vec<(String, String)> {
    use crate::house::i18n::{t, Key};
    let line_name = if *line == eravon_casepost::letter::Line::Group { t(Key::MsgLineAll) } else { t(Key::PlCands) };
    vec![
        ("title".into(), format!("{} · {title}", t(Key::MsgPaperTitle))),
        ("line".into(), crate::fill!(Key::MsgPaperLine; line_name)),
        ("made".into(), t(Key::MsgPaperMade)),
        ("bytes".into(), t(Key::MsgPaperBytes)),
        ("sha256".into(), "SHA-256".into()),
        ("foot".into(), t(Key::MsgPaperFoot)),
    ]
}

pub const SEND_FLAGS: [&str; 4] = ["gas-limit", "max-fee", "priority-fee", "wait"];

pub struct Asked {
    pub instance: String,
    pub ids: Vec<String>,
    pub send: bool,
    pub out: Option<String>,
    pub opts: Vec<(String, String)>,
}

pub fn asked(a: &Act) -> Result<Asked, String> {
    let instance = a.arg("instance")?;
    let mut ids: Vec<String> = Vec::new();
    for id in a.opt("messages").unwrap_or_default().split(',').map(|x| x.trim().to_ascii_lowercase()).filter(|x| !x.is_empty()) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if ids.is_empty() {
        return Err("E_ARGS: --messages".into());
    }
    let opts = SEND_FLAGS.iter().filter_map(|k| a.opt(k).filter(|v| !v.trim().is_empty()).map(|v| (k.to_string(), v.to_string()))).collect();
    Ok(Asked { instance, ids, send: a.opt("send") == Some("true"), out: a.opt("out").filter(|v| !v.trim().is_empty()).map(str::to_string), opts })
}

pub struct Built {
    pub files: Vec<(String, Vec<u8>)>,
}

pub fn paper(x: &super::page::Ask, ids: &[String], c: &super::ops::CaseRef) -> Result<Built, String> {
    let (data, me) = (x.data.as_str(), x.me.as_str());
    let book = ops::book_of(data, me, c)?;
    let picked: Vec<&super::keep::Stored> = ids.iter().map(|i| book.entries.iter().find(|e| e.letter.id_hex() == *i).ok_or_else(|| ops::no(ops::E_NO_MESSAGE, i))).collect::<Result<_, _>>()?;
    if picked.iter().any(|e| e.line != picked[0].line) {
        return Err(ops::no(ops::E_PICK_LINE, "the messages are on different lines"));
    }
    let mk = ops::me_of(&x.s, me)?;
    let m = ops::members(data, me, c)?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut letters = Vec::new();
    let mut keys_of = Vec::new();
    for e in &picked {
        let l = letter::read(&e.letter).ok_or_else(|| ops::no(ops::E_NO_MESSAGE, e.letter.id_hex()))?;
        if !matches!(l.kind, Type::Note | Type::File) {
            return Err(ops::no(ops::E_NOT_FILE, format!("{} is not a message or a file", e.letter.id_hex())));
        }
        if let (Some(b), Some(k)) = (l.blobs.first(), e.keys.first()) {
            let plain = eravon_casepost::book::get_file(b, k, &[], &mk.comm, x.now).map_err(|r| {
                let e = ops::refused(r);
                let (n, d) = e.split_once(": ").unwrap_or((e.as_str(), ""));
                format!("{n}: {} · {d}", b.name)
            })?;
            files.push((b.name.clone(), plain));
        }
        letters.push(e.letter.clone());
        keys_of.push(e.letter.pubkey);
    }
    let made = picked.iter().map(|e| e.letter.created_at).max().unwrap_or(0);
    let bindings = eravon_casepost::post::bindings_of(&keys_of, made);
    let people = people_of(&m, crate::house::i18n::current());
    let zone_minutes = i32::try_from(eravon_orders::when::offset_at(made) / 60).unwrap_or(0);
    let sheet = Paper { params: Params { zone_minutes, made, line: picked[0].line.word(), by: me.to_string(), people, words: words(&picked[0].line, &c.title) }, letters, bindings };
    let html = eravon_casepost::transcript::render(&sheet).map_err(ops::refused)?;
    let mut out = vec![(super::rows::TRANSCRIPT.to_string(), html.into_bytes())];
    for (i, (n, b)) in files.into_iter().enumerate() {
        let mut name = packed_name(i, &n);
        if out.iter().any(|(x, _)| *x == name) {
            name = packed_name(i, "");
        }
        out.push((name, b));
    }
    Ok(Built { files: out })
}

pub fn people_of(m: &eravon_casepost::member::Members, lang: crate::house::i18n::Lang) -> Vec<Person> {
    m.parties.iter().chain(m.judges.iter()).map(|p| Person { address: p.address.clone(), role: super::words::seat_word_in(lang, &ops::role_word(m, &p.address)), label: String::new() }).collect()
}

pub fn packed_name(i: usize, name: &str) -> String {
    if eravon_dispute::evidence::packable(name) {
        return name.to_string();
    }
    let ext = name.rsplit_once('.').map(|(_, e)| e).filter(|e| !e.is_empty() && e.len() <= 8 && e.bytes().all(|c| c.is_ascii_alphanumeric()));
    match ext {
        Some(e) => format!("file-{}.{e}", i + 1),
        None => format!("file-{}", i + 1),
    }
}

fn said_of(s: crate::house::seller::Said) -> String {
    format!("{}: {}", s.name, s.detail)
}

fn why_of((n, d): (String, String)) -> String {
    format!("{n}: {d}")
}

pub fn named(f: &eravon_cli::fault::Fault) -> (String, String) {
    match f {
        eravon_cli::fault::Fault::Down { token, why, .. } => (token.clone(), why.clone()),
        other => (other.name().to_string(), other.detail()),
    }
}

pub fn fault_of(f: eravon_cli::fault::Fault) -> String {
    let (n, d) = named(&f);
    format!("{n}: {d}")
}

fn file_rows(files: &[(String, Vec<u8>)], at: Option<&str>) -> Out {
    Out::A(
        files
            .iter()
            .map(|(n, b)| {
                let mut m = vec![("bytes", Out::N(b.len() as u64))];
                if let Some(d) = at {
                    m.push(("file", Out::S(std::path::Path::new(d).join(n).display().to_string())));
                }
                m.push(("name", Out::S(n.clone())));
                m.push(("sha256", Out::S(eravon_casepost::hexs::prefixed(&eravon_casepost::file::sha256(b)))));
                Out::O(m)
            })
            .collect(),
    )
}

fn fee_of(w: &eravon_cli::shared::Wire, me: &str, call: &eravon_standard::call::Call, chain: u64) -> Out {
    match eravon_cli::send::plan(w, me, &[eravon_cli::send::Leg::Call(call)], &eravon_cli::send::Opts::default()) {
        Ok(p) => {
            let c = p.cost;
            let lang = crate::lang::lang();
            let short = (!c.covered()).then(|| crate::house::refusal::fee_line(lang, &eravon_cli::send::fee_short(chain, &c.balance, &c.need).detail()).unwrap_or_default());
            Out::O(vec![("fee", Out::S(crate::house::gasusd::fee(chain, lang, &c.need).shown)), ("short", short.map_or(Out::Null, Out::S))])
        }
        Err(f) => Out::O(vec![("unread", Out::S(fault_of(f)))]),
    }
}

fn landed_here(dir: &str, files: &[(String, Vec<u8>)]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| ops::no("E_APP_IO", e))?;
    for (n, b) in files {
        let at = std::path::Path::new(dir).join(n);
        if std::fs::read(&at).ok().as_deref() == Some(b.as_slice()) {
            continue;
        }
        let tmp = std::path::Path::new(dir).join(format!(".{n}.part"));
        std::fs::write(&tmp, b).map_err(|e| ops::no("E_APP_IO", e))?;
        std::fs::rename(&tmp, &at).map_err(|e| ops::no("E_APP_IO", e))?;
    }
    Ok(())
}

fn copied_out(out: &str, name: &str, files: &[(String, Vec<u8>)]) -> Result<String, String> {
    let dir = ops::land_dir(out, name)?;
    for (n, b) in files {
        ops::land(&dir, n, &eravon_casepost::file::sha256(b), b)?;
    }
    Ok(dir)
}

pub fn buyer_sender<'a>(k: &'a eravon_wallet::tx::Keep<'a>, w: &'a eravon_cli::shared::Wire, me: &'a str, key: &'a dyn Fn() -> eravon_cli::fault::R<[u8; 32]>, opts: &'a eravon_cli::send::Opts, tag: &'a eravon_wallet::tx::Tag, still: &'a dyn Fn() -> bool) -> impl FnMut(&eravon_standard::call::Call) -> Result<String, (String, String)> + 'a {
    move |call| {
        if !still() {
            return Err(("E_P6_STALE".into(), crate::house::i18n::t(crate::house::i18n::Key::ErrESTORESTALE)));
        }
        eravon_wallet::tx::post(k, w, me, key, opts, call, "0", tag).map_err(|f| (f.token, f.detail))
    }
}

pub fn ctx_of(s: &eravon_vault::session::Session, data: &str, now: u64, seat: eravon_store::vault::Seat, me: &str, chain: u64) -> Result<eravon_cli::home::Ctx, String> {
    let session = s.fork().map_err(|e| format!("{}: {}", e.name(), e.detail()))?;
    let mut ctx = eravon_cli::home::session_ctx(data.to_string(), now, crate::house::seam::WRITER.to_string(), seat, session);
    ctx.settle_chain(Some(chain), false, Some(me));
    Ok(ctx)
}

pub fn flags_of(instance: &str, case_id: &str, chain: u64, me: &str, send: bool, opts: &[(String, String)]) -> Result<eravon_cli::shared::Flags, String> {
    let chain = chain.to_string();
    let mut pairs: Vec<(&str, &str)> = vec![("instance", instance), ("case", case_id), ("chain", &chain), ("address", me)];
    if send {
        pairs.push(("send", "true"));
    }
    pairs.extend(opts.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    Ok(eravon_cli::shared::Flags::named(&pairs))
}

#[derive(Clone, Copy)]
struct At<'a> {
    w: &'a eravon_cli::shared::Wire,
    party: &'a str,
    instance: &'a str,
    case_hex: &'a str,
    case_id: [u8; 32],
}

struct Package {
    folder: String,
    ev: eravon_dispute::evidence::Evidence,
    held: eravon_dispute::seal::Held,
    files: Vec<(String, Vec<u8>)>,
}

struct Kept {
    mark: String,
    folder: String,
    html: String,
    by: String,
}

enum Group {
    Lodged(Package, String),
    Made(Package),
    New,
}

fn package_at(folder: &str, at: &At<'_>) -> Result<Package, (String, String)> {
    let (items, origins) = eravon_dispute::evidence::items("", None, None, Some(folder))?;
    let ev = eravon_dispute::evidence::sheet_for(items, origins, at.party, at.instance, at.case_hex, at.w.chain_id, &at.w.logic, None)?;
    let held = eravon_dispute::seal::held(&ev.origins, &ev.bytes)?;
    let mut files: Vec<(String, Vec<u8>)> = held.files().iter().map(|(n, _, b)| (n.clone(), b.clone())).collect();
    files.sort_by_key(|(n, _)| n != super::rows::TRANSCRIPT);
    Ok(Package { folder: folder.to_string(), ev, held, files })
}

fn group_of(x: &super::page::Ask, ids: &[String], chain: u64, at: &At<'_>) -> Result<Group, String> {
    let mine = eravon_vault::store::keys_of(&x.data, &x.me).unwrap_or_else(|_| vec![x.me.to_ascii_lowercase()]);
    let same = |p: &Paper| mine.iter().any(|k| k.eq_ignore_ascii_case(&p.params.by)) && p.letters.iter().all(|l| ids.contains(&l.id_hex())) && ids.iter().all(|i| p.letters.iter().any(|l| l.id_hex() == *i));
    let mut kept: Vec<Kept> = Vec::new();
    for (mark, folder) in crate::house::seam::evidence_dirs(&x.data, chain, at.instance).map_err(|e| ops::no("E_APP_IO", e))? {
        let Ok(html) = std::fs::read_to_string(std::path::Path::new(&folder).join(super::rows::TRANSCRIPT)) else { continue };
        if let Some(p) = eravon_casepost::transcript::read(&html).ok().filter(same) {
            kept.push(Kept { mark, folder, html, by: p.params.by.to_ascii_lowercase() });
        }
    }
    if kept.is_empty() {
        return Ok(Group::New);
    }
    let made_as = |manifest: &str| kept.iter().find(|k| k.mark == crate::house::seam::evidence_mark(manifest));
    let open = |k: &Kept| {
        let by_then = if x.seat == eravon_store::vault::Seat::Seller { At { party: &k.by, ..*at } } else { *at };
        package_at(&k.folder, &by_then)
    };
    let dw = eravon_dispute::Wire { t: &at.w.t, table: &at.w.table, chain_id: at.w.chain_id, logic: &at.w.logic, registries: &at.w.registries };
    let on_chain = eravon_dispute::view::commits_by(&dw, at.instance, &mine).map_err(why_of)?.into_iter().find(|(m, _)| made_as(m).is_some());
    let done = match on_chain {
        Some(d) => Some(d),
        None => {
            let mut key = x.s.own_key(&x.me, &x.me).map_err(|e| format!("{}: {}", e.name(), e.detail()))?;
            let got = eravon_cli::shared::commit_in_flight(at.w, &x.me, &key, at.instance, &at.case_id, &|m| made_as(m).is_some());
            key.iter_mut().for_each(|b| *b = 0);
            got.map_err(fault_of)?
        }
    };
    if let Some((k, manifest, tx)) = done.and_then(|(m, tx)| Some((made_as(&m)?, m, tx))) {
        let changed = |why: String| ops::no(eravon_dispute::seal::E_SEAL_CHANGED, format!("{}: {why} · {tx}", k.folder));
        let p = open(k).map_err(|e| changed(why_of(e)))?;
        if !eravon_standard::order::hex_of(&p.ev.manifest).eq_ignore_ascii_case(&manifest) {
            return Err(changed(manifest));
        }
        return Ok(Group::Lodged(p, tx));
    }
    let whole = |k: &Kept| {
        eravon_casepost::transcript::verify(&k.html, None).ok().filter(|_| k.by.eq_ignore_ascii_case(&x.me))?;
        open(k).ok().filter(|p| k.mark == crate::house::seam::evidence_mark(&eravon_standard::order::hex_of(&p.ev.manifest)))
    };
    Ok(kept.iter().find_map(whole).map_or(Group::New, Group::Made))
}

pub fn run(x: super::page::Ask, q: &Asked) -> Result<Out, String> {
    let c = super::case_ref(&x.data, &x.me, x.seat, &q.instance)?;
    let instance = c.case.venue.to_ascii_lowercase();
    let case_hex = c.case.case_id.to_ascii_lowercase();
    let w = crate::house::orders::wire_on(&x.data, &x.me, c.case.chain).map_err(said_of)?;
    let party = match x.seat {
        eravon_store::vault::Seat::Buyer => {
            let dw = eravon_dispute::Wire { t: &w.t, table: &w.table, chain_id: w.chain_id, logic: &w.logic, registries: &w.registries };
            eravon_dispute::settle::opened(&dw, &instance).map_err(why_of)?.2.to_ascii_lowercase()
        }
        eravon_store::vault::Seat::Seller => x.me.to_ascii_lowercase(),
    };
    let case_id = eravon_standard::order::b32_of("案号", &case_hex).map_err(|e| format!("{}: {}", e.name(), e.detail()))?;
    let at = At { w: &w, party: &party, instance: &instance, case_hex: &case_hex, case_id };
    let group = group_of(&x, &q.ids, c.case.chain, &at)?;
    let messages = q.ids.len() as u64;
    if !q.send {
        let (files, manifest, tx) = match group {
            Group::Lodged(p, tx) => (p.files, p.ev.manifest, Some(tx)),
            Group::Made(p) => (p.files, p.ev.manifest, None),
            Group::New => {
                let built = paper(&x, &q.ids, &c)?;
                let ev = listed_at(&built.files, &at)?;
                (built.files, ev.manifest, None)
            }
        };
        let call = eravon_standard::call::Action::Commit { case_id, manifest }.call(&instance).map_err(|e| format!("{}: {}", e.name(), e.detail()))?;
        let mut m = vec![
            ("fee", fee_of(&w, &x.me, &call, c.case.chain)),
            ("files", file_rows(&files, None)),
            ("instance", Out::S(instance.clone())),
            ("manifest", Out::S(eravon_standard::order::hex_of(&manifest))),
            ("messages", Out::N(messages)),
            ("ok", Out::B(true)),
            ("quote", Out::B(true)),
        ];
        if let Some(tx) = tx {
            m.push(("already", Out::B(true)));
            m.push(("txHash", Out::S(tx)));
        }
        m.extend(eravon_cli::shared::tx_rows(&call, "0"));
        m.sort_by(|a, b| a.0.cmp(b.0));
        return Ok(Out::O(m));
    }
    let (p, tx) = match group {
        Group::Lodged(p, tx) => (p, Some(tx)),
        Group::Made(p) => (p, None),
        Group::New => {
            let built = paper(&x, &q.ids, &c)?;
            let manifest = eravon_standard::order::hex_of(&listed_at(&built.files, &at)?.manifest);
            let folder = crate::house::seam::evidence_dir(&x.data, c.case.chain, &instance, &manifest);
            landed_here(&folder, &built.files)?;
            let p = package_at(&folder, &at).map_err(why_of)?;
            if eravon_standard::order::hex_of(&p.ev.manifest) != manifest {
                return Err(ops::no("E_APP_IO", format!("{folder}: the copy kept here does not hash to {manifest}")));
            }
            (p, None)
        }
    };
    let manifest = eravon_standard::order::hex_of(&p.ev.manifest);
    let copy = match &q.out {
        Some(o) => Some(copied_out(o, &format!("{}-{}", crate::house::post::title_of(&c.case), crate::house::seam::evidence_mark(&manifest)), &p.files)?),
        None => None,
    };
    let ctx = ctx_of(&x.s, &x.data, x.now, x.seat, &x.me, c.case.chain)?;
    let flags = flags_of(&instance, &case_hex, c.case.chain, &x.me, true, &q.opts)?;
    let lodge = eravon_cli::shared::Lodge { who: &x.me, instance: &instance, case_id, ev: &p.ev, messages };
    let got = match tx {
        Some(tx) => eravon_cli::shared::evidence_already(&ctx, &flags, &w, &lodge, tx, &Ok(p.held)),
        None => {
            ops::card_out(&ops::laid(Some(&x.s), &x.data, x.now, true), &x.me);
            lodged(&x, &ctx, &flags, &w, &lodge)?
        }
    };
    let Out::O(mut m) = got else { return Err(ops::no("E_APP_IO", "the commit answered no object")) };
    m.retain(|(k, _)| !matches!(*k, "files" | "ok"));
    m.push(("files", file_rows(&p.files, Some(&p.folder))));
    m.push(("folder", Out::S(p.folder)));
    m.push(("messages", Out::N(messages)));
    m.push(("out", copy.map_or(Out::Null, Out::S)));
    m.push(("send", Out::B(true)));
    m.retain(|(k, _)| !matches!(*k, "detail" | "downToken" | "layer" | "token"));
    Ok(eravon_cli::shared::staged_answer("desk", m))
}

fn listed_at(files: &[(String, Vec<u8>)], at: &At<'_>) -> Result<eravon_dispute::evidence::Evidence, String> {
    let (items, _) = eravon_dispute::evidence::listed(files).map_err(why_of)?;
    eravon_dispute::evidence::sheet_for(items, Default::default(), at.party, at.instance, at.case_hex, at.w.chain_id, &at.w.logic, None).map_err(why_of)
}

fn lodged(x: &super::page::Ask, ctx: &eravon_cli::home::Ctx, flags: &eravon_cli::shared::Flags, w: &eravon_cli::shared::Wire, lodge: &eravon_cli::shared::Lodge<'_>) -> Result<Out, String> {
    match x.seat {
        eravon_store::vault::Seat::Buyer => {
            let opts = eravon_cli::send::Opts::of(flags).map_err(fault_of)?;
            let k = eravon_wallet::tx::Keep { data: &x.data, writer: crate::house::seam::WRITER, owner: &x.me };
            let key = || x.s.own_key(&x.me, &x.me).map_err(|e| eravon_cli::fault::Fault::Arg(format!("{}:{}", e.name(), e.detail())));
            let tag = eravon_wallet::tx::Tag::of(eravon_wallet::tx::Kind::Commit, lodge.instance);
            let still = || true;
            let mut send = buyer_sender(&k, w, &x.me, &key, &opts, &tag, &still);
            eravon_cli::shared::evidence_commit(ctx, flags, w, lodge, eravon_cli::shared::Via::Given(&mut send))
        }
        eravon_store::vault::Seat::Seller => eravon_cli::shared::evidence_commit(ctx, flags, w, lodge, eravon_cli::shared::Via::Cli),
    }
    .map_err(fault_of)
}


pub fn landed(sh: &mut Shell, out: &Out) {
    use super::rows::{flag, text};
    if flag(out, "quote") {
        sh.desk.post.quote = Some(Ok(out.clone()));
        return;
    }
    sh.desk.post.quote = None;
    sh.desk.post.picking = false;
    sh.desk.post.picked.clear();
    if !flag(out, "send") {
        return;
    }
    let instance = text(out, "instance");
    sh.desk.post.evidence_sent = Some(instance.clone());
    if !sh.desk.one_act {
        let _ = crate::house::exec::run(sh, &Act::with(crate::house::action::Action::MsgLine, &[("instance", &instance), ("line", "judge")]));
    }
}
