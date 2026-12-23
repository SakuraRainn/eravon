use super::keep::{Book, Stored};
use super::ops;
use eravon_casepost::hexs;
use eravon_casepost::letter::{self, Line, Type};
use eravon_casepost::member::Members;
use eravon_literals::json::Out;

fn s(x: &str) -> Out {
    Out::S(x.to_string())
}

fn o(mut m: Vec<(&'static str, Out)>) -> Out {
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

pub struct Shown<'a> {
    pub me: &'a str,
    pub book: &'a Book,
    pub members: Option<&'a Members>,
    pub labels: &'a [eravon_addrbook::Entry],
    pub live: bool,
    pub pulled_at: Option<u64>,
    pub outbox: &'a [eravon_dispute::outbox::Staged],
    pub judges: &'a [String],
}

impl Shown<'_> {
    fn label(&self, a: &str) -> String {
        eravon_addrbook::named(self.labels, a).map(|e| e.label.clone()).unwrap_or_default()
    }

    fn seat(&self, a: &str) -> String {
        self.members.map(|m| ops::role_word(m, a)).filter(|w| !w.is_empty()).unwrap_or_else(|| {
            if a.eq_ignore_ascii_case(self.me) {
                self.book.seat.clone()
            } else if self.judges.iter().any(|j| j.eq_ignore_ascii_case(a)) {
                "judge".to_string()
            } else {
                String::new()
            }
        })
    }

    pub fn line_word(&self, l: &Line) -> String {
        match l {
            Line::Group => "all".into(),
            Line::Party(_) => "judge".into(),
        }
    }

    fn who(&self, a: &str) -> Out {
        let former = !a.eq_ignore_ascii_case(self.me) && self.members.is_some_and(|m| m.roles_of(a).is_empty());
        o(vec![("address", s(a)), ("label", s(&self.label(a))), ("me", Out::B(a.eq_ignore_ascii_case(self.me))), ("seat", s(&self.seat(a))), ("former", Out::B(former))])
    }

    pub fn message(&self, e: &Stored) -> Option<Out> {
        let l = letter::read(&e.letter)?;
        let id = e.letter.id_hex();
        let unread = !e.mine && e.seq > self.book.read_of(&e.line);
        let mut m = vec![("seq", Out::N(e.seq)), ("id", s(&id)), ("at", Out::N(e.letter.created_at)), ("gotAt", Out::N(e.got_at)), ("from", self.who(&e.from)), ("unread", Out::B(unread)), ("line", s(&self.line_word(&e.line)))];
        let kind = match l.kind {
            Type::Note => "text",
            Type::File => "file",
            Type::Evidence => "evidence",
            Type::Receipt => return None,
            Type::Added | Type::Closed | Type::Opened => "system",
        };
        m.push(("kind", s(kind)));
        m.push(("text", s(&e.letter.content)));
        if let Some(b) = l.blobs.first().filter(|_| l.kind == Type::File) {
            let (state, path) = self.book.file_state(&id);
            let path = path.filter(|p| std::path::Path::new(p).is_file());
            let state = if e.mine { "sent".to_string() } else if state == "fetched" && path.is_none() { "new".to_string() } else { state };
            m.push(("file", o(vec![("name", s(&b.name)), ("bytes", Out::N(b.bytes.saturating_sub(16))), ("sha256", s(&hexs::prefixed(&b.ox))), ("state", s(&state)), ("path", path.map_or(Out::Null, Out::S))])));
        }
        if l.kind == Type::Evidence {
            let rec = self.outbox.iter().find(|x| x.letter.eq_ignore_ascii_case(&id));
            let state = match (e.mine, rec) {
                (true, Some(r)) => r.state.clone(),
                (true, None) => eravon_dispute::outbox::DELIVERED.to_string(),
                (false, _) => "received".to_string(),
            };
            let why = rec.map(|r| r.why.clone()).unwrap_or_default();
            let judge = rec.map(|r| r.judge.clone()).unwrap_or_default();
            if let (true, Some(r), Some(at)) = (e.mine, rec, m.iter().position(|(k, _)| *k == "id")) {
                m[at] = ("id", s(&r.id));
            }
            m.push(("evidence", self.evidence_out(l.manifest.clone().unwrap_or_default(), files_of(l.blobs.iter().map(|b| b.name.as_str())), rec.map_or(0, |r| r.messages), &state, &why, rec)));
            if e.mine {
                m.push(("delivery", self.evidence_delivery(&judge, &state, &why, rec)));
            }
        }
        if matches!(l.kind, Type::Added | Type::Closed | Type::Opened) {
            let event = match (l.kind, e.mine) {
                (Type::Added, _) => "judgeAdded",
                (Type::Closed, true) => "selfClosed",
                (Type::Closed, false) => "memberClosed",
                (Type::Opened, true) => "selfReopened",
                _ => "memberReopened",
            };
            m.push(("system", o(vec![("event", s(event)), ("class", l.class.clone().map_or(Out::Null, Out::S)), ("manifest", l.manifest.clone().map_or(Out::Null, Out::S))])));
        }
        if e.mine && matches!(l.kind, Type::Note | Type::File) {
            let ds = self.book.deliveries(&id);
            let to = ds.iter().map(|d| self.to_out(&d.address, &d.seat, &d.state, d.why.as_deref().unwrap_or_default(), super::words::delivery(&d.state, d.why.as_deref().unwrap_or_default(), &d.seat))).collect();
            m.push(("delivery", o(vec![("sending", Out::B(ds.iter().any(|d| d.state == "sending"))), ("to", Out::A(to))])));
        }
        Some(o(m))
    }

    pub fn list(&self, line: &Line, after: u64, count: usize, only_unread: bool, one: Option<&str>) -> Out {
        let picked: Vec<Out> = self
            .book
            .entries
            .iter()
            .filter(|e| e.line == *line && e.seq > after && one.is_none_or(|i| e.letter.id_hex() == i))
            .filter(|e| !only_unread || (!e.mine && e.seq > self.book.read_of(&e.line)))
            .filter_map(|e| self.message(e))
            .collect();
        let more = picked.len() > count;
        let mut picked: Vec<Out> = picked.into_iter().take(count).collect();
        if matches!(line, Line::Party(_)) && one.is_none() && !only_unread {
            picked.extend(self.pending());
        }
        let cursor = picked.iter().filter_map(|m| if let Out::O(x) = m { x.iter().find(|(k, _)| *k == "seq").and_then(|(_, v)| if let Out::N(n) = v { Some(*n) } else { None }) } else { None }).max().unwrap_or(after);
        let mut m = vec![("ok", Out::B(true)), ("instance", s(&self.book.case.as_ref().map(|c| c.venue.clone()).unwrap_or_default())), ("line", s(&self.line_word(line))), ("live", Out::B(self.live)), ("pulledAt", self.pulled_at.map_or(Out::Null, Out::N)), ("cursor", Out::N(cursor)), ("more", Out::B(more)), ("messages", Out::A(picked))];
        m.extend(self.unread_members());
        o(m)
    }

    fn unread_members(&self) -> Option<(&'static str, Out)> {
        self.members.is_none().then_some(("membersRead", Out::B(false)))
    }

    fn to_out(&self, address: &str, seat: &str, state: &str, why: &str, said: Option<super::words::Said>) -> Out {
        let (words, hard, resend, settings) = said.map_or((String::new(), false, false, false), |x| (x.words, x.hard, x.resend, x.settings));
        o(vec![("address", s(address)), ("label", s(&self.label(address))), ("seat", s(seat)), ("state", s(state)), ("why", if why.is_empty() { Out::Null } else { s(why) }), ("resend", Out::B(resend)), ("said", s(&words)), ("line", s(&if matches!(state, "sending" | "delivered" | "received" | "none" | "off" | "closed" | "failed") { super::words::delivery_line(state, why) } else { words.clone() })), ("hard", Out::B(hard)), ("settings", Out::B(settings))])
    }

    fn evidence_out(&self, manifest: String, files: u64, messages: u64, state: &str, why: &str, rec: Option<&eravon_dispute::outbox::Staged>) -> Out {
        let from = rec.map_or(eravon_dispute::outbox::FROM_EVIDENCE, |r| r.from.as_str());
        o(vec![
            ("manifest", s(&manifest)),
            ("files", Out::N(files)),
            ("messages", Out::N(messages)),
            ("state", s(state)),
            ("why", s(why)),
            ("whyName", s(&rec.map(|r| r.why_name.clone()).unwrap_or_default())),
            ("from", s(from)),
            ("chained", Out::B(super::words::chained(state))),
        ])
    }

    fn evidence_delivery(&self, judge: &str, state: &str, why: &str, rec: Option<&eravon_dispute::outbox::Staged>) -> Out {
        if !super::words::chained(state) {
            return o(vec![("sending", Out::B(false)), ("to", Out::A(Vec::new()))]);
        }
        let (st, said) = super::words::evidence(state, why);
        let said = said.or_else(|| super::words::redirected(state, &rec.map(|r| r.was_judge.clone()).unwrap_or_default()));
        let mut row = self.to_out(judge, "judge", st, why, said);
        if let (Out::O(m), Some(r)) = (&mut row, rec) {
            m.push(("whyName", s(&r.why_name)));
            m.sort_by(|a, b| a.0.cmp(b.0));
        }
        o(vec![("sending", Out::B(false)), ("to", Out::A(vec![row]))])
    }

    fn pending(&self) -> Vec<Out> {
        let venue = self.book.case.as_ref().map(|c| c.venue.clone()).unwrap_or_default();
        self.outbox
            .iter()
            .filter(|r| r.instance.eq_ignore_ascii_case(&venue) && (r.letter.is_empty() || !self.book.entries.iter().any(|e| e.letter.id_hex().eq_ignore_ascii_case(&r.letter))))
            .map(|r| {
                let files = files_of(r.plain.iter().map(|(n, _, _)| n.as_str())).max(files_of(r.sealed.iter().map(|(n, _)| n.as_str())));
                o(vec![
                    ("id", s(&r.id)),
                    ("kind", s("evidence")),
                    ("from", self.who(self.me)),
                    ("text", s("")),
                    ("unread", Out::B(false)),
                    ("at", if r.at > 0 { Out::N(r.at) } else { Out::Null }),
                    ("evidence", self.evidence_out(r.manifest.clone(), files, r.messages, &r.state, &r.why, Some(r))),
                    ("delivery", self.evidence_delivery(&r.judge, &r.state, &r.why, Some(r))),
                ])
            })
            .collect()
    }

    pub fn unread_on(&self, line: &Line) -> u64 {
        let r = self.book.read_of(line);
        self.book.entries.iter().filter(|e| e.line == *line && !e.mine && e.seq > r && letter::read(&e.letter).is_some_and(|l| l.kind != Type::Receipt)).count() as u64
    }

    pub fn lines(&self, mine: &[Line], states: &[(String, String)], set_up: bool, on: bool, company: bool) -> Out {
        let lines: Vec<Out> = mine.iter().map(|l| o(vec![("line", s(&self.line_word(l))), ("unread", Out::N(self.unread_on(l))), ("readThrough", Out::N(self.book.read_of(l)))])).collect();
        let unread: u64 = mine.iter().map(|l| self.unread_on(l)).sum();
        let mut members: Vec<Out> = Vec::new();
        let mut addrs: Vec<String> = vec![self.me.to_ascii_lowercase()];
        if let Some(m) = self.members {
            for x in m.parties.iter().chain(m.judges.iter()) {
                if !addrs.contains(&x.address) {
                    addrs.push(x.address.clone());
                }
            }
        }
        for a in &addrs {
            if !a.eq_ignore_ascii_case(self.me) && !self.book.seat.is_empty() && self.seat(a) == self.book.seat {
                continue;
            }
            let state = if a.eq_ignore_ascii_case(self.me) {
                if company { "company" } else if !set_up { "none" } else if !on || self.book.closed { "closed" } else { "ok" }.to_string()
            } else if self.book.member_closed(a) {
                "closed".to_string()
            } else {
                states.iter().find(|(x, _)| x == a).map(|(_, st)| st.clone()).unwrap_or_default()
            };
            let on_lines: Vec<Out> = mine.iter().filter(|l| self.members.is_some_and(|m| m.holds(l, a))).map(|l| s(&self.line_word(l))).collect();
            members.push(o(vec![("seat", s(&self.seat(a))), ("me", Out::B(a.eq_ignore_ascii_case(self.me))), ("address", s(a)), ("label", s(&self.label(a))), ("inBook", Out::B(eravon_addrbook::named(self.labels, a).is_some())), ("state", s(&state)), ("lines", Out::A(on_lines))]));
        }
        let mut m = vec![
            ("ok", Out::B(true)),
            ("instance", s(&self.book.case.as_ref().map(|c| c.venue.clone()).unwrap_or_default())),
            ("live", Out::B(self.live)),
            ("pulledAt", self.pulled_at.map_or(Out::Null, Out::N)),
            ("setUp", Out::B(set_up)),
            ("on", Out::B(on)),
            ("company", Out::B(company)),
            ("receiving", Out::B(!self.book.closed)),
            ("muted", Out::B(self.book.mute)),
            ("unread", Out::N(unread)),
            ("lines", Out::A(lines)),
            ("members", Out::A(members)),
        ];
        m.extend(self.unread_members());
        o(m)
    }
}

const UNREAD: [&str; 2] = ["", "unreachable"];

pub fn states_kept(was: Option<&Out>, mut now: Out) -> Out {
    let before: Vec<(String, String)> = was.map(|w| list(w, "members").iter().map(|m| (text(m, "address"), text(m, "state"))).filter(|(_, st)| !UNREAD.contains(&st.as_str())).collect()).unwrap_or_default();
    let Out::O(top) = &mut now else { return now };
    let Some((_, Out::A(members))) = top.iter_mut().find(|(k, _)| *k == "members") else { return now };
    for m in members {
        let who = text(m, "address");
        let Out::O(cells) = m else { continue };
        let Some((_, Out::S(state))) = cells.iter_mut().find(|(k, _)| *k == "state") else { continue };
        if UNREAD.contains(&state.as_str()) {
            match before.iter().find(|(a, _)| a.eq_ignore_ascii_case(&who)) {
                Some((_, st)) => *state = st.clone(),
                None if state.is_empty() => *state = "ok".into(),
                None => {}
            }
        }
    }
    now
}

pub const TRANSCRIPT: &str = "transcript.html";

fn files_of<'a>(names: impl Iterator<Item = &'a str>) -> u64 {
    names.filter(|n| !n.contains(TRANSCRIPT) && !n.starts_with(eravon_dispute::seal::MANIFEST_NAME)).count() as u64
}

pub fn last_of(book: &Book) -> Option<&Stored> {
    book.entries.iter().rev().find(|e| letter::read(&e.letter).is_some_and(|l| l.kind != Type::Receipt))
}

pub fn conversation(me: &str, book: &Book, labels: &[eravon_addrbook::Entry], active: bool, seat_of: &dyn Fn(&str) -> String) -> Vec<(u64, Out)> {
    let sh = Shown { me, book, members: None, labels, live: false, pulled_at: None, outbox: &[], judges: &[] };
    let mut lines: Vec<Line> = book.entries.iter().map(|e| e.line.clone()).collect();
    lines.sort();
    lines.dedup();
    lines
        .iter()
        .filter_map(|l| {
            let newest = book.entries.iter().rev().find(|e| e.line == *l && letter::read(&e.letter).is_some_and(|x| x.kind != Type::Receipt))?;
            let last = book.entries.iter().rev().find(|e| e.line == *l && letter::read(&e.letter).is_some_and(|x| matches!(x.kind, Type::Note | Type::File | Type::Evidence))).unwrap_or(newest);
            let lk = letter::read(&last.letter).map(|x| x.kind);
            let kind = match lk {
                Some(Type::File) => "file",
                Some(Type::Evidence) => "evidence",
                Some(Type::Note) => "text",
                _ => "system",
            };
            let name = letter::read(&last.letter).and_then(|x| x.blobs.first().map(|b| b.name.clone())).unwrap_or_default();
            let row = o(vec![
                ("instance", s(&book.case.as_ref().map(|c| c.venue.clone()).unwrap_or_default())),
                ("title", s(&book.title)),
                ("seat", s(&book.seat)),
                ("line", s(&sh.line_word(l))),
                ("unread", Out::N(sh.unread_on(l))),
                ("muted", Out::B(book.mute)),
                ("active", Out::B(active)),
                ("last", o(vec![("seq", Out::N(last.seq)), ("from", o(vec![("address", s(&last.from)), ("label", s(&sh.label(&last.from))), ("me", Out::B(last.mine)), ("seat", s(&seat_of(&last.from)))])), ("kind", s(kind)), ("text", s(&last.letter.content)), ("name", s(&name)), ("at", Out::N(last.letter.created_at)), ("gotAt", Out::N(last.got_at))])),
            ]);
            Some((newest.got_at, row))
        })
        .collect()
}

pub fn inbox(me: &str, books: &[(Book, bool)], labels: &[eravon_addrbook::Entry], set_up: bool, live: bool, pulled_at: Option<u64>, seat_of: &dyn Fn(&Book, &str) -> String) -> (u64, Out) {
    let mut rows: Vec<(u64, Out, u64, bool)> = Vec::new();
    for (b, active) in books {
        for (at, r) in conversation(me, b, labels, *active, &|a| seat_of(b, a)) {
            let unread = if let Out::O(x) = &r { x.iter().find(|(k, _)| *k == "unread").and_then(|(_, v)| if let Out::N(n) = v { Some(*n) } else { None }).unwrap_or(0) } else { 0 };
            rows.push((at, r, unread, b.mute));
        }
    }
    rows.sort_by(|a, b| b.0.cmp(&a.0));
    let count = rows.iter().filter(|(_, _, u, m)| *u > 0 && !*m).count() as u64;
    (count, o(vec![("ok", Out::B(true)), ("count", Out::N(count)), ("setUp", Out::B(set_up)), ("live", Out::B(live)), ("pulledAt", pulled_at.map_or(Out::Null, Out::N)), ("conversations", Out::A(rows.into_iter().map(|(_, r, _, _)| r).collect()))]))
}

pub fn get<'a>(o: &'a Out, k: &str) -> Option<&'a Out> {
    match o {
        Out::O(m) => m.iter().find(|(n, _)| *n == k).map(|(_, v)| v),
        _ => None,
    }
}

pub fn text(o: &Out, k: &str) -> String {
    match get(o, k) {
        Some(Out::S(x)) => x.clone(),
        _ => String::new(),
    }
}

pub fn num(o: &Out, k: &str) -> u64 {
    match get(o, k) {
        Some(Out::N(n)) => *n,
        _ => 0,
    }
}

pub fn refused_in(o: &Out, k: &str) -> Option<String> {
    get(o, k).and_then(|x| get(x, "refused")).map(|r| text(r, "name")).filter(|n| !n.is_empty())
}

pub fn flag(o: &Out, k: &str) -> bool {
    matches!(get(o, k), Some(Out::B(true)))
}

pub fn list<'a>(o: &'a Out, k: &str) -> &'a [Out] {
    match get(o, k) {
        Some(Out::A(v)) => v,
        _ => &[],
    }
}

#[cfg(test)]
mod states_tests {
    use super::*;

    #[test]
    fn whether_a_member_takes_letters_stands_as_last_read_until_it_is_read_again() {
        let lines = |st: &str| o(vec![("ok", Out::B(true)), ("members", Out::A(vec![o(vec![("address", s("0xAa")), ("state", s(st))])]))]);
        let state = |x: &Out| text(&list(x, "members")[0], "state");
        let closed = states_kept(None, lines("closed"));
        let after_a_list = states_kept(Some(&closed), lines(""));
        assert_eq!(state(&after_a_list), "closed", "victim: a seller who sees the mark go and takes the buyer for one who receives again");
        assert_eq!(state(&states_kept(Some(&after_a_list), lines("unreachable"))), "closed", "the directory not reached: as last read");
        assert_eq!(state(&states_kept(Some(&after_a_list), lines("ok"))), "ok", "read as open again: open");
        assert_eq!(state(&states_kept(None, lines(""))), "ok", "never asked: no mark, as before");
        assert_eq!(state(&states_kept(None, lines("unreachable"))), "unreachable");
    }
}
