use super::ops::{self, CaseRef, Sending};
use super::rows::{self, Shown};
use crate::house::action::Action as Step;
use eravon_casepost::letter::Line;
use eravon_literals::json::Out;
use eravon_store::vault::Seat;

#[derive(Default)]
pub struct Page {
    pub instance: String,
    pub line: String,
    pub lines: Option<Result<Out, String>>,
    pub list: Option<Result<Out, String>>,
    pub inbox: Option<Result<(u64, Out), String>>,
    pub status: Option<Result<Out, String>>,
    pub said: Option<Result<Out, String>>,
    pub picking: bool,
    pub picked: Vec<String>,
    pub inbox_open: bool,
    pub seen_gen: u64,
    pub inbox_gen: Option<u64>,
    pub inbox_before: Option<u64>,
    pub tab_before: Option<String>,
    pub queued: std::collections::VecDeque<crate::house::act::Act>,
    pub quote: Option<Result<Out, String>>,
    pub evidence_sent: Option<String>,
    pub outgoing: Vec<Outgoing>,
    pub unsent: Option<Outgoing>,
    pub unsent_said: String,
    pub resending: Option<(String, String)>,
    pub fetching: Option<String>,
    pub setting_up: bool,
    pub lock: Option<(u64, u64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outgoing {
    pub instance: String,
    pub line: String,
    pub text: String,
    pub file: String,
    pub at: u64,
    pub seq: u64,
}

pub const QUIET: &str = "quiet";

const READS: [Step; 7] = [Step::MsgLines, Step::MsgList, Step::MsgInbox, Step::MsgStatus, Step::MsgLine, Step::MsgPick, Step::HomeInbox];

pub fn rereads(step: Step) -> bool {
    step.posts() && !READS.contains(&step)
}

pub fn refused(sh: &mut crate::shell::Shell, e: &str) {
    let (name, detail) = e.split_once(": ").unwrap_or((e, ""));
    let head = crate::house::refusal::line(crate::lang::lang(), name, detail);
    sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Bad, head, next: crate::house::refusal::next(crate::lang::lang(), name).unwrap_or_default(), detail: Some(e.to_string()) });
    sh.desk.post.said = Some(Err(e.to_string()));
}

#[derive(Clone)]
pub struct Done {
    pub quiet: bool,
    pub step: Step,
    pub instance: Option<String>,
    pub line: Option<String>,
    pub answer: Result<Out, String>,
    pub lines: Option<Result<Out, String>>,
    pub list: Option<Result<Out, String>>,
    pub inbox: Option<Result<(u64, Out), String>>,
    pub status: Option<Result<Out, String>>,
    pub seq: u64,
}

impl Done {
    pub fn of(step: Step, answer: Result<Out, String>) -> Done {
        Done { quiet: false, step, instance: None, line: None, answer, lines: None, list: None, inbox: None, status: None, seq: 0 }
    }
}

pub struct Ask {
    pub s: eravon_vault::session::Session,
    pub data: String,
    pub me: String,
    pub seat: Seat,
    pub now: u64,
    pub one_act: bool,
    pub live: bool,
    pub pulled_once: std::sync::OnceLock<Option<u64>>,
}

impl Ask {
    pub fn sending(&self) -> Sending<'_> {
        Sending { s: &self.s, data: &self.data, me: &self.me, now: self.now }
    }

    pub fn pulled(&self) -> Option<u64> {
        if self.one_act {
            *self.pulled_once.get_or_init(|| {
                let _ = ops::pull_all(&self.s, &self.data, self.now);
                Some(self.now)
            })
        } else {
            super::listen::pulled_at()
        }
    }

    pub fn labels(&self) -> Vec<eravon_addrbook::Entry> {
        eravon_orders::label::all(&self.data, &self.me).unwrap_or_default()
    }
}

fn lock_at() -> &'static std::sync::Mutex<Option<u64>> {
    static AT: std::sync::OnceLock<std::sync::Mutex<Option<u64>>> = std::sync::OnceLock::new();
    AT.get_or_init(Default::default)
}

pub fn locked(now: u64) {
    *lock_at().lock().unwrap_or_else(|e| e.into_inner()) = Some(now);
}

pub fn unlocked() -> Option<u64> {
    lock_at().lock().unwrap_or_else(|e| e.into_inner()).take()
}

fn checked() -> &'static std::sync::Mutex<std::collections::HashMap<String, (String, u64)>> {
    static AT: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, (String, u64)>>> = std::sync::OnceLock::new();
    AT.get_or_init(Default::default)
}

pub fn status(a: &Ask, check: bool) -> Result<Out, String> {
    let set = ops::set_of(&a.data);
    let key = ops::me_of(&a.s, &a.me).ok().map(|m| eravon_casepost::hexs::lower(&m.key));
    let current = crate::house::shell::current_key(&a.data, crate::house::post::ops::house_seat(a.seat)).is_ok_and(|k| k.eq_ignore_ascii_case(&a.me));
    let comm = ops::me_of(&a.s, &a.me).ok();
    let st = |url: &str, relay: bool| -> Out {
        if check {
            let state = if relay {
                match eravon_casepost::relay::Relay::open(url) {
                    Ok(r) => {
                        r.close();
                        "ok".to_string()
                    }
                    Err(_) => "unreachable".into(),
                }
            } else {
                comm.as_ref().map_or("unreachable", |m| eravon_casepost::blossom::probe(url, &m.comm, a.now).word()).to_string()
            };
            checked().lock().unwrap_or_else(|e| e.into_inner()).insert(url.to_string(), (state, a.now));
        }
        let (state, at) = checked().lock().unwrap_or_else(|e| e.into_inner()).get(url).cloned().unwrap_or_else(|| ("unknown".to_string(), 0));
        Out::O(vec![("checkedAt", if at > 0 { Out::N(at) } else { Out::Null }), ("state", Out::S(state)), ("url", Out::S(url.to_string()))])
    };
    let p = set.clone().unwrap_or_else(ops::defaults);
    let mine = super::keep::me_of(&a.data, &a.me);
    let set_up_at = if mine.since > 0 { mine.since } else { mine.published.iter().map(|(_, t)| *t).min().unwrap_or(0) };
    Ok(Out::O(vec![
        ("address", Out::S(a.me.clone())),
        ("currentKey", Out::B(current)),
        ("files", Out::A(p.files.iter().map(|u| st(u, false)).collect())),
        ("inbox", Out::A(p.inbox.iter().map(|u| st(u, true)).collect())),
        ("key", key.map_or(Out::Null, Out::S)),
        ("live", Out::B(a.live)),
        ("ok", Out::B(true)),
        ("on", Out::B(set.as_ref().is_some_and(|x| x.on))),
        ("pulledAt", super::listen::pulled_at().map_or(Out::Null, Out::N)),
        ("setUpAt", if set_up_at > 0 { Out::N(set_up_at) } else { Out::Null }),
        ("setUp", Out::B(set.is_some())),
    ]))
}

pub fn member_states(a: &Ask, m: &eravon_casepost::member::Members) -> Vec<(String, String)> {
    let mut dir = eravon_casepost::book::Session::new(&ops::directory(), a.now);
    let mut out = Vec::new();
    for x in m.parties.iter().chain(m.judges.iter()) {
        if x.address.eq_ignore_ascii_case(&a.me) || out.iter().any(|(y, _): &(String, String)| *y == x.address) {
            continue;
        }
        let st = match dir.find(&x.address) {
            eravon_casepost::book::Find::Open { .. } => "ok",
            eravon_casepost::book::Find::Off { .. } => "closed",
            eravon_casepost::book::Find::NotSetUp => "none",
            eravon_casepost::book::Find::Unreachable => "unreachable",
            eravon_casepost::book::Find::Conflict => "conflict",
        };
        out.push((x.address.clone(), st.to_string()));
    }
    dir.close();
    out
}

pub fn lines(a: &Ask, c: &CaseRef, states: bool) -> Result<Out, String> {
    let pulled = a.pulled();
    let set = ops::set_of(&a.data);
    let book = ops::book_of(&a.data, &a.me, c)?;
    let m = ops::members(&a.data, &a.me, c).ok();
    let mine: Vec<Line> = match &m {
        Some(m) => m.lines().into_iter().filter(|l| m.holds(l, &a.me)).collect(),
        None => vec![Line::Group],
    };
    let states = m.as_ref().filter(|_| states).map(|m| member_states(a, m)).unwrap_or_default();
    let labels = a.labels();
    let sh = Shown { me: &a.me, book: &book, members: m.as_ref(), labels: &labels, live: !a.one_act && a.live, pulled_at: pulled, outbox: &[], judges: &[] };
    Ok(sh.lines(&mine, &states, set.is_some(), set.as_ref().is_some_and(|x| x.on), ops::company(&a.data, &a.me)))
}

pub fn order_row(sh: &crate::shell::Shell, instance: &str) -> Option<eravon_orders::table::Row> {
    match sh.desk.seat() {
        crate::house::shell::Seat::Buyer => sh.desk.sh.buyer_orders.as_ref().and_then(|b| b.find(instance)).map(|r| r.row.clone()),
        crate::house::shell::Seat::Seller => sh.desk.sh.seller.orders.as_ref().and_then(|o| o.table.as_ref()).and_then(|t| t.as_ref().ok()).and_then(|rows| rows.iter().find(|r| r.instance.eq_ignore_ascii_case(instance))).cloned(),
    }
}

pub fn events_of(sh: &crate::shell::Shell, instance: &str) -> Vec<eravon_dispute::view::Ev> {
    order_row(sh, instance).and_then(|r| r.chain).map(|c| c.events).unwrap_or_default()
}

pub fn seat_marks(evs: &[(&str, &[String])]) -> Vec<(&'static str, String)> {
    let mut seated = 0usize;
    evs.iter()
        .map(|(name, args)| match *name {
            "Seated" => {
                seated += 1;
                (if seated == 1 { "judgeOn" } else { "judgeSwap" }, args.first().cloned().unwrap_or_default())
            }
            _ => ("evidenceIn", args.get(1).cloned().unwrap_or_default()),
        })
        .collect()
}

fn chain_rows(a: &Ask, c: &CaseRef, m: Option<&eravon_casepost::member::Members>, evs: &[eravon_dispute::view::Ev]) -> Vec<(u64, Out)> {
    let picked: Vec<&eravon_dispute::view::Ev> = evs.iter().filter(|e| matches!(e.name.as_str(), "Seated" | "Committed")).collect();
    if picked.is_empty() {
        return Vec::new();
    }
    let Ok(w) = crate::house::orders::wire_on(&a.data, &a.me, c.case.chain) else { return Vec::new() };
    let mut out = Vec::new();
    let marks = seat_marks(&picked.iter().map(|e| (e.name.as_str(), e.args.as_slice())).collect::<Vec<_>>());
    for (e, (event, who)) in picked.into_iter().zip(marks) {
        let Ok(at) = eravon_scan::scan::block_stamp(&w.t, &w.table, e.block) else { continue };
        let seat = m.map(|m| ops::role_word(m, &who)).unwrap_or_default();
        let mine = who.eq_ignore_ascii_case(&a.me);
        out.push((
            at,
            Out::O(vec![
                ("at", Out::N(at)),
                ("from", Out::O(vec![("address", Out::S(who.clone())), ("me", Out::B(mine)), ("seat", Out::S(seat))])),
                ("id", Out::S(format!("chain-{}-{}", e.tx, e.log_index))),
                ("kind", Out::S("system".into())),
                ("system", Out::O(vec![("event", Out::S(event.into()))])),
                ("text", Out::S(String::new())),
                ("unread", Out::B(false)),
            ]),
        ));
    }
    out
}

fn merged(list: Out, extra: Vec<(u64, Out)>) -> Out {
    if extra.is_empty() {
        return list;
    }
    let Out::O(mut top) = list else { return list };
    for (k, v) in top.iter_mut() {
        if *k == "messages" {
            if let Out::A(ms) = v {
                for (at, row) in extra.iter().cloned() {
                    let pos = ms.iter().position(|m| rows::num(m, "at") > at).unwrap_or(ms.len());
                    ms.insert(pos, row);
                }
            }
        }
    }
    Out::O(top)
}

pub fn list(a: &Ask, c: &CaseRef, line_word: &str, after: u64, count: usize, unread: bool, one: Option<&str>) -> Result<Out, String> {
    list_with(a, c, line_word, after, count, unread, one, &[])
}

#[allow(clippy::too_many_arguments)]
pub fn list_with(a: &Ask, c: &CaseRef, line_word: &str, after: u64, count: usize, unread: bool, one: Option<&str>, evs: &[eravon_dispute::view::Ev]) -> Result<Out, String> {
    let pulled = a.pulled();
    let book = ops::book_of(&a.data, &a.me, c)?;
    let m = ops::members(&a.data, &a.me, c).ok();
    let line = match &m {
        Some(m) => ops::line_of(line_word, m, &a.me)?,
        None if line_word == "all" || line_word == "group" => Line::Group,
        None => book.entries.iter().map(|e| e.line.clone()).find(|l| *l != Line::Group).unwrap_or(Line::Group),
    };
    if let Some(i) = one
        && !book.entries.iter().any(|e| e.letter.id_hex() == i)
    {
        return Err(ops::no(ops::E_NO_MESSAGE, i));
    }
    let labels = a.labels();
    let outbox = eravon_dispute::outbox::list(&a.data, &a.me).unwrap_or_default();
    let judges: Vec<String> = evs.iter().filter(|e| e.name == "Seated").filter_map(|e| e.args.first().cloned()).collect();
    let sh = Shown { me: &a.me, book: &book, members: m.as_ref(), labels: &labels, live: !a.one_act && a.live, pulled_at: pulled, outbox: &outbox, judges: &judges };
    let extra = if line == Line::Group && one.is_none() && !unread && after == 0 { chain_rows(a, c, m.as_ref(), evs) } else { Vec::new() };
    Ok(merged(sh.list(&line, after, count, unread, one), extra))
}

pub fn open_order(sh: &crate::shell::Shell) -> String {
    sh.desk.sh.buyer_orders.as_ref().and_then(|b| b.open.as_ref()).map(|o| o.instance.to_ascii_lowercase()).unwrap_or_default()
}

pub fn kept(data: &str, me: &str, c: &CaseRef, line_word: &str, labels: &[eravon_addrbook::Entry]) -> Result<(Out, Out), String> {
    let book = ops::book_of(data, me, c)?;
    let set = ops::set_of(data);
    let line = match line_word {
        "all" | "group" => Line::Group,
        w => Line::of(w).unwrap_or(Line::Group),
    };
    let sh = Shown { me, book: &book, members: None, labels, live: false, pulled_at: super::listen::pulled_at(), outbox: &[], judges: &[] };
    let lines = sh.lines(&[Line::Group], &[], set.is_some(), set.as_ref().is_some_and(|x| x.on), ops::company(data, me));
    Ok((lines, sh.list(&line, 0, 200, false, None)))
}

pub fn inbox(a: &Ask) -> Result<(u64, Out), String> {
    let pulled = a.pulled();
    let books = super::keep::books(&a.data, &a.me)?;
    let labels = a.labels();
    let active: Vec<(super::keep::Book, bool)> = books.into_iter().map(|b| (b, true)).collect();
    let seat_of = |b: &super::keep::Book, addr: &str| sender_seat(&a.data, &a.me, a.seat, b, addr);
    Ok(rows::inbox(&a.me, &active, &labels, ops::set_of(&a.data).is_some(), !a.one_act && a.live, pulled, &seat_of))
}

pub fn sender_seat(data: &str, me: &str, seat: Seat, b: &super::keep::Book, addr: &str) -> String {
    let other = |s: Seat| match s {
        Seat::Buyer => "seller",
        Seat::Seller => "buyer",
    };
    if addr.eq_ignore_ascii_case(me) {
        return b.seat.clone();
    }
    let venue = b.case.as_ref().map(|c| c.venue.clone()).unwrap_or_default();
    match super::local_case(data, me, seat, &venue) {
        Some(l) if l.party.is_empty() => String::new(),
        Some(l) if l.party.eq_ignore_ascii_case(addr) => other(seat).to_string(),
        Some(_) => "judge".to_string(),
        None => String::new(),
    }
}

pub fn goods_of(sh: &crate::shell::Shell, instance: &str) -> Option<String> {
    let p = match sh.desk.seat() {
        crate::house::shell::Seat::Buyer => sh.desk.sh.buyer_orders.as_ref().and_then(|b| b.find(instance)).map(|r| r.product.clone()),
        crate::house::shell::Seat::Seller => sh.desk.sh.seller.orders.as_ref().and_then(|o| o.table.as_ref()).and_then(|t| t.as_ref().ok()).and_then(|rows| rows.iter().find(|r| r.instance.eq_ignore_ascii_case(instance))).map(|r| r.product.clone()),
    };
    p.filter(|x| !x.trim().is_empty())
}

pub fn ended_here(sh: &crate::shell::Shell, instance: &str) -> bool {
    match sh.desk.seat() {
        crate::house::shell::Seat::Buyer => sh.desk.sh.buyer_orders.as_ref().and_then(|b| b.find(instance)).is_some_and(|r| eravon_orders::table::done(&r.row)),
        crate::house::shell::Seat::Seller => sh.desk.sh.seller.orders.as_ref().and_then(|o| o.table.as_ref()).and_then(|t| t.as_ref().ok()).and_then(|rows| rows.iter().find(|r| r.instance.eq_ignore_ascii_case(instance))).is_some_and(eravon_orders::table::done),
    }
}

pub fn out_of(o: &ops::Out) -> Out {
    let to = o.to.iter().map(|d| Out::O(vec![("address", Out::S(d.address.clone())), ("resend", Out::B(super::words::delivery(&d.state, d.why.as_deref().unwrap_or_default(), &d.seat).is_some_and(|x| x.resend))), ("seat", Out::S(d.seat.clone())), ("state", Out::S(d.state.clone())), ("why", d.why.clone().map_or(Out::Null, Out::S))])).collect();
    Out::O(vec![("id", Out::S(o.id.clone())), ("ok", Out::B(true)), ("seq", Out::N(o.seq)), ("to", Out::A(to))])
}

pub fn land(sh: &mut crate::shell::Shell, d: Done) {
    let p = &mut sh.desk.post;
    let stale = d.step == Step::MsgList && d.instance.as_ref().is_none_or(|i| i.eq_ignore_ascii_case(&p.instance)) && d.line.as_ref().is_some_and(|l| !p.line.is_empty() && *l != p.line);
    if let Some(i) = d.instance {
        p.instance = i;
    }
    if let Some(l) = d.line.filter(|_| !stale) {
        p.line = l;
    }
    if d.lines.is_some() {
        p.lines = d.lines;
    }
    if d.list.is_some() && !stale {
        p.list = d.list;
    }
    if let Some(Ok((_, o))) = &d.inbox {
        let me = sh.desk.addr.clone();
        for c in rows::list(o, "conversations") {
            if rows::num(c, "unread") == 0 || rows::flag(c, "muted") {
                continue;
            }
            let last = rows::get(c, "last").cloned().unwrap_or(Out::Null);
            let key = format!("msg:{}:{}:{}", rows::text(c, "instance"), rows::text(c, "line"), rows::num(&last, "seq"));
            let words = if rows::text(&last, "kind") == "file" { rows::text(&last, "name") } else { rows::text(&last, "text") };
            let from = rows::get(&last, "from").cloned().unwrap_or(Out::Null);
            let who = { let l = rows::text(&from, "label"); if l.is_empty() { eravon_orders::table::short(&rows::text(&from, "address")) } else { l } };
            let seat = super::words::seat_word(&rows::text(&from, "seat"));
            let words = if seat.is_empty() { format!("{who}:{words}") } else { format!("{who} · {seat}:{words}") };
            let line_name = if rows::text(c, "line") == "all" { crate::house::i18n::t(crate::house::i18n::Key::MsgLineAll) } else { crate::house::i18n::t(crate::house::i18n::Key::PlCands) };
            let title = format!("{} · {line_name}", goods_of(sh, &rows::text(c, "instance")).unwrap_or_else(|| rows::text(c, "title")));
            let out = |r: &crate::house::desk::Remind| r.owner == me && r.key == key;
            if !sh.desk.remind.iter().chain(&sh.desk.reminding).any(out) && !sh.desk.reminded.iter().any(|(o, k)| *o == me && *k == key) {
                sh.desk.remind.push(crate::house::desk::Remind { owner: me.clone(), key, say: words, title: Some(title) });
            }
        }
    }
    let p = &mut sh.desk.post;
    if d.inbox.is_some() {
        p.inbox = d.inbox;
    }
    if d.status.is_some() {
        p.status = d.status;
    }
    if d.quiet {
        if d.step == Step::MsgList {
            states_after(sh);
        }
        sh.desk.flush();
        return;
    }
    if rereads(d.step) && !sh.desk.one_act {
        reread(sh);
        if matches!(d.step, Step::SetInboxAdd | Step::SetInboxRemove | Step::SetFilesAdd | Step::SetFilesRemove | Step::SetMessages) {
            let a = crate::house::act::Act { step: Step::MsgStatus, args: vec![("check".into(), "true".into()), (QUIET.to_string(), "true".to_string())] };
            if !sh.desk.post.queued.contains(&a) {
                sh.desk.post.queued.push_back(a);
            }
        }
    }
    if d.step == Step::MsgList && !sh.desk.one_act {
        states_after(sh);
    }
    if matches!(d.step, Step::MsgSend | Step::MsgSendFile) {
        let gone = sh.desk.post.outgoing.iter().position(|o| o.seq == d.seq).map(|i| sh.desk.post.outgoing.remove(i));
        if let Err(e) = &d.answer {
            sh.desk.post.unsent = gone;
            let (name, detail) = e.split_once(": ").unwrap_or((e.as_str(), ""));
            sh.desk.post.unsent_said = crate::house::refusal::line(crate::lang::lang(), name, detail);
        } else {
            sh.desk.post.unsent_said.clear();
        }
    }
    if d.step == Step::MsgResend {
        sh.desk.post.resending = None;
        if d.answer.is_ok() {
            sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Ok, head: crate::house::i18n::t(crate::house::i18n::Key::MsgResent), next: String::new(), detail: None });
        }
    }
    if d.step == Step::MsgFetch {
        sh.desk.post.fetching = None;
    }
    if d.step == Step::SetMessages {
        sh.desk.post.setting_up = false;
    }
    match d.answer {
        Err(e) => {
            if d.step == Step::MsgEvidence {
                sh.desk.post.quote = Some(Err(e.clone()));
            }
            refused(sh, &e)
        }
        Ok(o) => {
            if d.step == Step::MsgEvidence {
                super::evidence::landed(sh, &o);
            }
            sh.desk.post.said = Some(Ok(o))
        }
    }
    sh.desk.flush();
}

fn states_after(sh: &mut crate::shell::Shell) {
    let p = &mut sh.desk.post;
    if p.instance.is_empty() {
        return;
    }
    let a = crate::house::act::Act { step: Step::MsgLines, args: vec![("instance".into(), p.instance.clone()), (QUIET.to_string(), "true".to_string())] };
    if !p.queued.contains(&a) {
        p.queued.push_back(a);
    }
}

fn reread(sh: &mut crate::shell::Shell) {
    let p = &mut sh.desk.post;
    let quiet = (QUIET.to_string(), "true".to_string());
    let mut asks = Vec::new();
    if !p.instance.is_empty() {
        let line = if p.line.is_empty() { "all".to_string() } else { p.line.clone() };
        asks.push(crate::house::act::Act { step: Step::MsgList, args: vec![("instance".into(), p.instance.clone()), ("line".into(), line), quiet.clone()] });
    }
    asks.push(crate::house::act::Act { step: Step::MsgInbox, args: vec![quiet.clone()] });
    asks.push(crate::house::act::Act { step: Step::MsgStatus, args: vec![quiet] });
    for a in asks {
        if !p.queued.contains(&a) {
            p.queued.push_back(a);
        }
    }
}

pub fn after_write(sh: &mut crate::shell::Shell) {
    let p = &mut sh.desk.post;
    if p.instance.is_empty() {
        return;
    }
    let line = if p.line.is_empty() { "all".to_string() } else { p.line.clone() };
    let quiet = (QUIET.to_string(), "true".to_string());
    let asks = [
        crate::house::act::Act { step: Step::MsgList, args: vec![("instance".into(), p.instance.clone()), ("line".into(), line), quiet.clone()] },
        crate::house::act::Act { step: Step::MsgLines, args: vec![("instance".into(), p.instance.clone()), quiet] },
    ];
    for a in asks {
        if !p.queued.contains(&a) {
            p.queued.push_back(a);
        }
    }
    crate::house::exec::post::next_queued(sh);
}

pub fn new_count(p: &Page) -> u64 {
    p.inbox.as_ref().and_then(|r| r.as_ref().ok()).map_or(0, |(n, _)| *n)
}

pub fn rail_more(p: &Page) -> usize {
    usize::from(new_count(p) > 0)
}

pub fn count_here(data: &str, me: &str) -> u64 {
    let Ok(books) = super::keep::books(data, me) else { return 0 };
    let active: Vec<(super::keep::Book, bool)> = books.into_iter().map(|b| (b, true)).collect();
    rows::inbox(me, &active, &[], true, false, None, &|_, _| String::new()).0
}

pub fn muted_here(p: &Page, instance: &str) -> bool {
    p.inbox
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .map(|(_, o)| {
            let mine: Vec<&Out> = rows::list(o, "conversations").iter().filter(|c| rows::text(c, "instance").eq_ignore_ascii_case(instance)).collect();
            !mine.is_empty() && mine.iter().all(|c| rows::flag(c, "muted"))
        })
        .unwrap_or(false)
}

pub fn unread_here(p: &Page, instance: &str) -> usize {
    p.inbox
        .as_ref()
        .and_then(|r| r.as_ref().ok())
        .map(|(_, o)| rows::list(o, "conversations").iter().filter(|c| rows::text(c, "instance").eq_ignore_ascii_case(instance)).map(|c| rows::num(c, "unread") as usize).sum())
        .unwrap_or(0)
}
