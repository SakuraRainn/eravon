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
    pub queued: std::collections::VecDeque<Waiting>,
    pub sends: std::collections::VecDeque<Waiting>,
    pub quote: Option<Result<Out, String>>,
    pub evidence_sent: Option<String>,
    pub unsent: Option<Outgoing>,
    pub unsent_said: String,
    pub pressed: Vec<Pressed>,
    pub looked: Vec<String>,
    pub resending: Option<(String, String)>,
    pub fetching: Option<String>,
    pub setting_up: bool,
    pub lock: Option<(u64, u64)>,
    pub motion: super::motion::Motion,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pressed {
    pub out: Outgoing,
    pub file: Option<(String, u64)>,
    pub from: (String, String),
    pub at: u64,
    pub key: String,
    pub id: Option<String>,
}

pub struct Waiting {
    pub act: crate::house::act::Act,
    pub slip: Option<crate::house::slip::Slip>,
}

impl Page {
    pub fn queue(&mut self, act: crate::house::act::Act, slip: Option<crate::house::slip::Slip>) {
        if slip.is_some() || !self.queued.iter().any(|w| w.act == act) {
            self.queued.push_back(Waiting { act, slip });
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outgoing {
    pub instance: String,
    pub line: String,
    pub text: String,
}

pub const QUIET: &str = "quiet";

const READS: [Step; 7] = [Step::MsgLines, Step::MsgList, Step::MsgInbox, Step::MsgStatus, Step::MsgLine, Step::MsgPick, Step::HomeInbox];

pub fn rereads(step: Step) -> bool {
    step.posts() && !READS.contains(&step)
}

pub fn kept_words(sh: &mut crate::shell::Shell, o: Outgoing, refused: Option<&str>) {
    let p = &mut sh.desk.post;
    match refused {
        None => {
            p.unsent = None;
            p.unsent_said.clear();
        }
        Some(e) => {
            let (name, detail) = e.split_once(": ").unwrap_or((e, ""));
            p.unsent = Some(match p.unsent.take() {
                Some(was) if was.instance == o.instance && was.line == o.line => Outgoing { text: format!("{}\n{}", was.text, o.text), ..o },
                _ => o,
            });
            p.unsent_said = crate::house::refusal::line(crate::lang::lang(), name, detail);
        }
    }
}

pub fn press(sh: &mut crate::shell::Shell, out: &Outgoing, file: Option<&str>) -> Result<(), String> {
    let at = super::clock(sh.desk.clock);
    super::held::hold(&sh.desk.data, &sh.desk.addr, at, out)?;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let key = format!("pressed-{}", NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let file = file.map(|p| (std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), std::fs::metadata(p).map_or(0, |m| m.len())));
    let from = (sh.desk.addr.clone(), super::ops::seat_word(sh.desk.seat().store()).to_string());
    sh.desk.post.motion.enters(&key);
    sh.desk.post.pressed.push(Pressed { out: out.clone(), file, from, at, key, id: None });
    Ok(())
}

pub fn not_sent(sh: &mut crate::shell::Shell, out: Outgoing, e: &str) {
    answered(sh, &out, None);
    kept_words(sh, out, Some(e));
}

fn answered(sh: &mut crate::shell::Shell, out: &Outgoing, id: Option<String>) {
    let p = &mut sh.desk.post;
    let Some(i) = p.pressed.iter().position(|x| x.id.is_none() && x.out == *out) else { return };
    match id {
        Some(id) => p.pressed[i].id = Some(id),
        None => {
            p.pressed.remove(i);
        }
    }
}

pub fn back(sh: &mut crate::shell::Shell, instance: &str) {
    let at = instance.to_ascii_lowercase();
    if sh.desk.post.looked.contains(&at) {
        return;
    }
    sh.desk.post.looked.push(at);
    let left = super::held::left(&sh.desk.data, &sh.desk.addr, instance);
    let p = &mut sh.desk.post;
    let mine: Vec<Outgoing> = left.into_iter().filter(|o| !p.pressed.iter().any(|x| x.out == *o)).collect();
    if let (None, Some(first)) = (&p.unsent, mine.first()) {
        let text = mine.iter().map(|o| o.text.clone()).collect::<Vec<_>>().join("\n");
        p.unsent = Some(Outgoing { text, ..first.clone() });
        p.unsent_said.clear();
    }
}

pub fn took(sh: &mut crate::shell::Shell, u: &Outgoing) {
    let still: Vec<Outgoing> = sh.desk.post.pressed.iter().filter(|x| x.id.is_none()).map(|x| x.out.clone()).collect();
    if let Err(e) = super::held::taken(&sh.desk.data, &sh.desk.addr, super::clock(sh.desk.clock), &u.instance, &still) {
        refused(sh, &e);
    }
}

pub fn listed(p: &Page) -> Option<Result<Out, String>> {
    let list = p.list.clone()?;
    let Ok(Out::O(mut members)) = list else { return Some(list) };
    let here: Vec<&Pressed> = p.pressed.iter().filter(|x| x.out.instance.eq_ignore_ascii_case(&p.instance) && (p.line.is_empty() || x.out.line == p.line)).collect();
    if let Some((_, Out::A(rows))) = members.iter_mut().find(|(k, _)| *k == "messages") {
        for x in here.into_iter().filter(|_| !p.picking) {
            if x.id.as_ref().is_some_and(|id| rows.iter().any(|m| rows::text(m, "id") == *id)) {
                continue;
            }
            rows.push(pressed_row(x));
        }
    }
    Some(Ok(Out::O(members)))
}

fn pressed_row(x: &Pressed) -> Out {
    let s = |v: &str| Out::S(v.to_string());
    let to = Out::A(vec![Out::O(vec![("state", s("sending"))])]);
    let mut m = vec![("seq", Out::N(0)), ("id", s(&x.key)), ("at", Out::N(x.at)), ("gotAt", Out::N(x.at)), ("from", Out::O(vec![("address", s(&x.from.0)), ("label", s("")), ("me", Out::B(true)), ("seat", s(&x.from.1))])), ("unread", Out::B(false)), ("line", s(&x.out.line)), ("kind", s(if x.file.is_some() { "file" } else { "text" })), ("text", s(&x.out.text)), ("delivery", Out::O(vec![("sending", Out::B(true)), ("to", to)]))];
    if let Some((name, bytes)) = &x.file {
        m.push(("file", Out::O(vec![("bytes", Out::N(*bytes)), ("name", s(name))])));
    }
    Out::O(m)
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
    pub outgoing: Option<Outgoing>,
    pub seq: u64,
}

impl Done {
    pub fn of(step: Step, answer: Result<Out, String>) -> Done {
        Done { quiet: false, step, instance: None, line: None, answer, lines: None, list: None, inbox: None, status: None, outgoing: None, seq: 0 }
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
        Sending { s: &self.s, data: &self.data, me: &self.me, now: self.now, inline: self.one_act }
    }

    pub fn members(&self, c: &CaseRef) -> Option<eravon_casepost::member::Members> {
        ops::members_of(&self.data, &self.me, &c.case, self.one_act).ok()
    }

    pub fn facts(&self, c: &CaseRef) -> Option<super::facts::CaseFacts> {
        super::facts::load_case(&self.data, &self.me, Some(c.case.chain), &c.case.venue)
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
        let live = relay.then(|| super::listen::live_of(url)).flatten();
        let (state, at) = match live {
            Some((s, t)) if !check => (s.to_string(), t),
            _ => (state, at),
        };
        Out::O(vec![("checkedAt", if at > 0 { Out::N(at) } else { Out::Null }), ("live", live.map_or(Out::Null, |(s, _)| Out::S(s.to_string()))), ("state", Out::S(state)), ("url", Out::S(url.to_string()))])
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
    let mut dir = eravon_casepost::book::Session::directory(&ops::directory(), a.now);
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
    let m = a.members(c);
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

fn chain_rows(a: &Ask, m: Option<&eravon_casepost::member::Members>, f: &super::facts::CaseFacts) -> Vec<(u64, Out)> {
    let evs = f.dispute_events();
    let handed = eravon_dispute::view::handed_over(&evs);
    let picked: Vec<(&eravon_dispute::view::Ev, u64)> = evs.iter().zip(f.events.iter().map(|e| e.at)).filter(|(e, at)| *at > 0 && (e.name == "Seated" || (e.name == "Committed" && !handed(e)))).collect();
    let marks = seat_marks(&picked.iter().map(|(e, _)| (e.name.as_str(), e.args.as_slice())).collect::<Vec<_>>());
    let judges = f.judges_ever();
    let mut out = Vec::new();
    for ((e, at), (event, who)) in picked.into_iter().zip(marks) {
        let seat = m.map(|m| ops::role_word(m, &who)).filter(|w| !w.is_empty()).unwrap_or_else(|| if judges.iter().any(|j| j.eq_ignore_ascii_case(&who)) { "judge".to_string() } else { String::new() });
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

#[allow(clippy::too_many_arguments)]
pub fn list(a: &Ask, c: &CaseRef, line_word: &str, after: u64, count: usize, unread: bool, one: Option<&str>) -> Result<Out, String> {
    let pulled = a.pulled();
    let book = ops::book_of(&a.data, &a.me, c)?;
    let m = a.members(c);
    let f = a.facts(c);
    let line = match &m {
        Some(m) => ops::line_of(line_word, m, &a.me)?,
        None if line_word == "all" || line_word == "group" => Line::Group,
        None => book.entries.iter().map(|e| e.line.clone()).find(|l| *l != Line::Group).ok_or_else(|| ops::no(ops::E_CHAIN_UNREAD, format!("the members of order {} are not read yet on this machine", c.case.venue)))?,
    };
    if let Some(i) = one
        && !book.entries.iter().any(|e| e.letter.id_hex() == i)
    {
        return Err(ops::no(ops::E_NO_MESSAGE, i));
    }
    let labels = a.labels();
    let outbox = eravon_dispute::outbox::list(&a.data, &a.me).unwrap_or_default();
    let judges: Vec<String> = f.as_ref().map(|f| f.judges_ever()).unwrap_or_default();
    let sh = Shown { me: &a.me, book: &book, members: m.as_ref(), labels: &labels, live: !a.one_act && a.live, pulled_at: pulled, outbox: &outbox, judges: &judges };
    let extra = match &f {
        Some(f) if line == Line::Group && one.is_none() && !unread && after == 0 => chain_rows(a, m.as_ref(), f),
        _ => Vec::new(),
    };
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

pub fn sender_seat(data: &str, me: &str, _seat: Seat, b: &super::keep::Book, addr: &str) -> String {
    if addr.eq_ignore_ascii_case(me) {
        return b.seat.clone();
    }
    let Some(c) = b.case.as_ref() else { return String::new() };
    let Some(f) = super::facts::load_case(data, me, Some(c.chain), &c.venue) else { return String::new() };
    if let Ok(m) = f.members() {
        let w = ops::role_word(&m, addr);
        if !w.is_empty() {
            return w;
        }
    }
    if f.judges_ever().iter().any(|j| j.eq_ignore_ascii_case(addr)) { "judge".to_string() } else { String::new() }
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

pub fn resent_said(o: &Out, only: Option<&str>) -> Option<String> {
    let rows = rows::list(o, "to");
    let picked: Vec<&Out> = rows.iter().filter(|r| only.is_none_or(|t| rows::text(r, "address").eq_ignore_ascii_case(t))).collect();
    if picked.iter().any(|r| matches!(rows::text(r, "state").as_str(), "delivered" | "received")) {
        return None;
    }
    let r = picked.first()?;
    super::words::delivery(&rows::text(r, "state"), &rows::text(r, "why"), &rows::text(r, "seat")).map(|s| s.words).or_else(|| Some(crate::house::i18n::t(crate::house::i18n::Key::MsgSending)))
}

fn to_of(o: &ops::Out) -> Out {
    Out::A(o.to.iter().map(|d| Out::O(vec![("address", Out::S(d.address.clone())), ("resend", Out::B(super::words::delivery(&d.state, d.why.as_deref().unwrap_or_default(), &d.seat).is_some_and(|x| x.resend))), ("seat", Out::S(d.seat.clone())), ("state", Out::S(d.state.clone())), ("why", d.why.clone().map_or(Out::Null, Out::S))])).collect())
}

pub fn rows_of(o: &ops::Out) -> Out {
    Out::O(vec![("id", Out::S(o.id.clone())), ("seq", Out::N(o.seq)), ("to", to_of(o))])
}

pub fn out_of(o: &ops::Out) -> Out {
    Out::O(vec![("id", Out::S(o.id.clone())), ("ok", Out::B(true)), ("seq", Out::N(o.seq)), ("to", to_of(o))])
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
    if let Some(now) = d.lines {
        let was = p.lines.take().and_then(Result::ok);
        p.lines = Some(now.map(|n| rows::states_kept(was.as_ref().filter(|w| rows::text(w, "instance").eq_ignore_ascii_case(&rows::text(&n, "instance"))), n)));
    }
    if d.list.is_some() && !stale {
        if let Some(Ok(now)) = &d.list {
            let was = p.list.as_ref().and_then(|r| r.as_ref().ok());
            p.motion.after(was, now);
            p.motion.already(&p.pressed.iter().filter_map(|x| x.id.clone()).collect::<Vec<_>>());
        }
        p.list = d.list;
        if let Some(Ok(now)) = &p.list {
            let ids: Vec<String> = rows::list(now, "messages").iter().map(|m| rows::text(m, "id")).collect();
            p.pressed.retain(|x| x.id.as_ref().is_none_or(|id| !ids.contains(id)));
        }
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
            sh.desk.post.queue(a, None);
        }
    }
    if d.step == Step::MsgList && !sh.desk.one_act {
        states_after(sh);
    }
    if d.step == Step::MsgResend {
        let asked = sh.desk.post.resending.take();
        if let Ok(o) = &d.answer {
            match resent_said(o, asked.as_ref().map(|(_, to)| to.as_str()).filter(|t| !t.is_empty())) {
                None => sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Ok, head: crate::house::i18n::t(crate::house::i18n::Key::MsgResent), next: String::new(), detail: None }),
                Some(why) => sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Bad, head: why, next: String::new(), detail: None }),
            }
        }
    }
    if d.step == Step::MsgReceiving
        && let Ok(o) = &d.answer
        && !rows::flag(o, "told")
    {
        use crate::house::i18n::{t, Key};
        let done = t(if rows::flag(o, "receiving") { Key::MsgSelfReopened } else { Key::MsgSelfClosed });
        sh.desk.sh.toast(crate::house::shell::Toast { tone: crate::house::seller::Tone::Bad, head: format!("{done} · {}", t(Key::ErrEMSGUNSENT)), next: t(Key::ErrEMSGUNSENTNext), detail: None });
    }
    if d.step == Step::MsgFetch {
        sh.desk.post.fetching = None;
    }
    if d.step == Step::SetMessages {
        sh.desk.post.setting_up = false;
    }
    if let Some(o) = d.outgoing {
        answered(sh, &o, d.answer.as_ref().ok().map(|a| rows::text(a, "id")));
        kept_words(sh, o, d.answer.as_ref().err().map(String::as_str));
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
    p.queue(a, None);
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
        p.queue(a, None);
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
        p.queue(a, None);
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
