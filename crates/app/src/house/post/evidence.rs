use super::ops;
use crate::house::act::Act;
use crate::house::action::Action as Step;
use crate::shell::Shell;
use eravon_casepost::letter::{self, Type};
use eravon_casepost::transcript::{Paper, Params, Person};
use eravon_literals::json::Out;

#[allow(clippy::too_many_arguments)]
pub fn stage_after(data: &str, me: &str, now: u64, instance: &str, chain: u64, case_id: &str, manifest: &[u8; 32], manifest_bytes: &[u8], origins: Option<&eravon_dispute::seal::Origins>, picks: Option<Vec<eravon_dispute::seal::Pick>>, messages: u64) -> Option<crate::house::seller::Said> {
    let failed = |n: &str| Some(crate::house::seller::Said::bad(n, crate::house::i18n::t(crate::house::i18n::Key::MsgOutboxFailed)));
    let Some(o) = origins else { return failed(eravon_dispute::seal::E_SEAL_CHANGED) };
    let ev = eravon_dispute::evidence::Evidence { bytes: manifest_bytes.to_vec(), manifest: *manifest, files: Vec::new(), source: String::new() };
    match eravon_dispute::outbox::submit(data, crate::house::seam::WRITER, now, me, instance, chain, case_id, &ev, o, picks.as_deref()) {
        Ok(s) => {
            if messages > 0 {
                let _ = eravon_dispute::outbox::counted(data, crate::house::seam::WRITER, now, me, &s.id, messages);
            }
            None
        }
        Err((n, _)) => failed(&n),
    }
}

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

pub struct Asked {
    pub instance: String,
    pub ids: Vec<String>,
    pub send: bool,
    pub base: Result<String, String>,
    pub cost: Option<(u64, String, String)>,
}

pub fn asked(sh: &Shell, a: &Act) -> Result<Asked, String> {
    let instance = a.arg("instance")?;
    let ids: Vec<String> = a.opt("messages").unwrap_or_default().split(',').map(|x| x.trim().to_ascii_lowercase()).filter(|x| !x.is_empty()).collect();
    if ids.is_empty() {
        return Err("E_ARGS: --messages".into());
    }
    let base = crate::house::seam::downloads(&sh.desk.sh.seller.field.home, &sh.desk.data).map_err(|s| format!("{}: {}", s.name, s.detail));
    let cost = match sh.desk.seat() {
        crate::house::shell::Seat::Buyer => sh.desk.sh.buyer_orders.as_ref().and_then(|b| b.find(&instance)).map(|r| (r.row.chain_id, r.row.instance.clone(), r.row.case_id.clone())),
        crate::house::shell::Seat::Seller => crate::house::post::local_case(&sh.desk.data, &sh.desk.addr, eravon_store::vault::Seat::Seller, &instance).map(|l| (l.chain, l.instance, l.case_id)),
    };
    Ok(Asked { instance, ids, send: a.opt("send") == Some("true"), base, cost })
}

pub fn fee(data: &str, me: &str, cost: &Option<(u64, String, String)>) -> Out {
    let Some((chain, instance, case_id)) = cost else { return Out::Null };
    let got = (|| -> Result<eravon_cli::send::Cost, String> {
        let w = crate::house::orders::wire_on(data, me, *chain).map_err(|s| format!("{}: {}", s.name, s.detail))?;
        let case = eravon_standard::order::b32_of("案号", case_id).map_err(|e| format!("{}: {}", e.name(), e.detail()))?;
        let call = eravon_standard::call::Action::Commit { case_id: case, manifest: [0; 32] }.call(instance).map_err(|e| format!("{}: {}", e.name(), e.detail()))?;
        eravon_cli::send::plan(&w, me, &[eravon_cli::send::Leg::Call(&call)], &eravon_cli::send::Opts::default()).map(|p| p.cost).map_err(|f| format!("{}: {}", f.name(), f.detail()))
    })();
    match got {
        Ok(c) => {
            let lang = crate::lang::lang();
            let short = (!c.covered()).then(|| crate::house::refusal::fee_line(lang, &eravon_cli::send::fee_short(*chain, &c.balance, &c.need).detail()).unwrap_or_default());
            Out::O(vec![("fee", Out::S(crate::house::gasusd::fee(*chain, lang, &c.need).shown)), ("short", short.map_or(Out::Null, Out::S))])
        }
        Err(e) => Out::O(vec![("unread", Out::S(e))]),
    }
}

pub fn build(x: &super::page::Ask, q: &Asked, land: bool) -> Result<(String, Out), String> {
    let (data, me, now) = (x.data.clone(), x.me.clone(), x.now);
    let instance = q.instance.clone();
    let c = super::case_ref(&data, &me, x.seat, &instance)?;
    let ids = &q.ids;
    let book = ops::book_of(&data, &me, &c)?;
    let picked: Vec<&super::keep::Stored> = ids.iter().map(|i| book.entries.iter().find(|e| e.letter.id_hex() == *i).ok_or_else(|| ops::no(ops::E_NO_MESSAGE, i))).collect::<Result<_, _>>()?;
    if picked.iter().any(|e| e.line != picked[0].line) {
        return Err(ops::no(ops::E_PICK_LINE, "the messages are on different lines"));
    }
    let mut names = Vec::new();
    for e in &picked {
        let l = letter::read(&e.letter).ok_or_else(|| ops::no(ops::E_NO_MESSAGE, e.letter.id_hex()))?;
        if !matches!(l.kind, Type::Note | Type::File) {
            return Err(ops::no(ops::E_NOT_FILE, format!("{} is not a message or a file", e.letter.id_hex())));
        }
        if let Some(b) = l.blobs.first() {
            names.push(b.name.clone());
        }
    }
    if !land {
        let fee = fee(&data, &me, &q.cost);
        return Ok((String::new(), Out::O(vec![("fee", fee), ("files", Out::N(names.len() as u64)), ("instance", Out::S(instance)), ("messages", Out::N(picked.len() as u64)), ("names", Out::A(names.into_iter().map(Out::S).collect())), ("ok", Out::B(true)), ("quote", Out::B(true))])));
    }
    let mk = ops::me_of(&x.s, &me)?;
    let m = ops::members(&data, &me, &c)?;
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut letters = Vec::new();
    let mut keys_of = Vec::new();
    for e in &picked {
        let l = letter::read(&e.letter).ok_or_else(|| ops::no(ops::E_NO_MESSAGE, e.letter.id_hex()))?;
        if let (Some(b), Some(k)) = (l.blobs.first(), e.keys.first()) {
            let plain = eravon_casepost::book::get_file(b, k, &[], &mk.comm, now).map_err(|r| {
                let e = ops::refused(r);
                let (n, d) = e.split_once(": ").unwrap_or((e.as_str(), ""));
                format!("{n}: {} · {d}", b.name)
            })?;
            files.push((b.name.clone(), plain));
        }
        letters.push(e.letter.clone());
        keys_of.push(e.letter.pubkey);
    }
    let _ = ops::stations();
    let bindings = eravon_casepost::post::bindings_of(&keys_of, now);
    let people = m.parties.iter().chain(m.judges.iter()).map(|x| Person { address: x.address.clone(), role: ops::role_word(&m, &x.address), label: String::new() }).collect();
    let zone_minutes = i32::try_from(eravon_orders::when::offset_at(now) / 60).unwrap_or(0);
    let paper = Paper { params: Params { zone_minutes, made: now, line: picked[0].line.word(), by: me.clone(), people, words: words(&picked[0].line, &c.title) }, letters, bindings };
    let html = eravon_casepost::transcript::render(&paper).map_err(ops::refused)?;
    let base = q.base.clone()?;
    let made = ops::land_dir(&base, &format!("{}-{}", crate::house::post::title_of(&c.case), now))?;
    let folder = std::path::Path::new(&made);
    let paper_name = super::rows::TRANSCRIPT;
    let put = |name: &str, b: &[u8]| ops::land(&made, name, &eravon_casepost::file::sha256(b), b);
    let mut rows = vec![Out::O(vec![("bytes", Out::N(html.len() as u64)), ("file", Out::S(put(paper_name, html.as_bytes())?)), ("name", Out::S(paper_name.into())), ("sha256", Out::S(eravon_casepost::hexs::prefixed(&eravon_casepost::file::sha256(html.as_bytes()))))])];
    let mut used = vec![paper_name.to_string()];
    for (i, (n, b)) in files.iter().enumerate() {
        let mut name = packed_name(i, n);
        if used.contains(&name) {
            name = packed_name(i, "");
        }
        used.push(name.clone());
        let at = put(&name, b)?;
        rows.push(Out::O(vec![("bytes", Out::N(b.len() as u64)), ("file", Out::S(at)), ("name", Out::S(n.clone())), ("sha256", Out::S(eravon_casepost::hexs::prefixed(&eravon_casepost::file::sha256(b))))]));
    }
    let path = folder.display().to_string();
    Ok((path.clone(), Out::O(vec![("files", Out::A(rows)), ("folder", Out::S(path)), ("instance", Out::S(instance)), ("messages", Out::N(picked.len() as u64)), ("ok", Out::B(true)), ("send", Out::B(q.send))])))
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

pub fn landed(sh: &mut Shell, out: &Out) {
    use super::rows::{flag, num, text};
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
    let (instance, path, messages) = (text(out, "instance"), text(out, "folder"), num(out, "messages").to_string());
    let r = match sh.desk.seat() {
        crate::house::shell::Seat::Buyer => {
            crate::house::exec::run(sh, &Act::with(Step::BoCommit, &[("path", &path), ("messages", &messages), ("from", "chat")]))
        }
        crate::house::shell::Seat::Seller => {
            let _ = crate::house::exec::run(sh, &Act::of(Step::EvidenceOpen));
            let _ = crate::house::exec::run(sh, &Act::with(Step::EvidencePick, &[("path", &path)]));
            crate::house::exec::run(sh, &Act::with(Step::EvidenceSend, &[("messages", &messages)]))
        }
    };
    if let Some(o) = sh.desk.sh.seller.orders.as_mut()
        && r.is_ok()
        && o.said.as_ref().is_some_and(|x| x.tone != crate::house::seller::Tone::Bad)
    {
        o.said = None;
        o.open.evidence = None;
    }
    match r {
        Ok(_) => {
            sh.desk.post.evidence_sent = Some(instance.clone());
            let _ = crate::house::exec::run(sh, &Act::with(Step::MsgLine, &[("instance", &instance), ("line", "judge")]));
        }
        Err(e) => super::page::refused(sh, &e),
    }
}
