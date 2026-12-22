use super::keep::Book;
use eravon_casepost::hexs;
use super::listen;
use eravon_casepost::host::{Fact, Fan, Host, Job, Keys, Known, Said, Set, Shelf, Store, Want};
use eravon_casepost::letter::{Case, Line};
use eravon_casepost::member::Members;
use eravon_casepost::post::{self, Landing};
use eravon_store::settings::PostSet;
use eravon_store::vault::Seat;

pub type Done<T> = Result<T, String>;

pub use eravon_casepost::post::{role_word, Out, E_CHAIN_UNREAD, E_CLOSED, E_EMPTY, E_NOT_CURRENT, E_NOT_FILE, E_NOT_MINE, E_NOT_SET_UP, E_NO_FILES, E_NO_MESSAGE, E_OFF, E_STATION_HAVE, E_STATION_LAST, E_STATION_NOT_IN, E_STORE, E_UNSENT};

pub fn no(name: &str, detail: impl std::fmt::Display) -> String {
    format!("{name}: {detail}")
}

pub fn refused(r: eravon_casepost::Refusal) -> String {
    no(r.name, r.detail)
}

pub fn said((n, d): Said) -> String {
    no(&n, d)
}

pub const E_NO_CASE: &str = "E_MSG_NO_CASE";
pub const E_COMPANY: &str = "E_MSG_COMPANY";
pub const E_PICK_LINE: &str = "E_MSG_PICK_LINE";

pub const NAMES: [&str; 18] = [E_NOT_SET_UP, E_OFF, E_NOT_CURRENT, E_NO_CASE, E_COMPANY, E_CLOSED, E_EMPTY, E_UNSENT, E_NO_FILES, E_NO_MESSAGE, E_NOT_FILE, E_NOT_MINE, E_STATION_HAVE, E_STATION_NOT_IN, E_STATION_LAST, E_PICK_LINE, E_CHAIN_UNREAD, E_STORE];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseRef {
    pub case: Case,
    pub title: String,
    pub seat: Seat,
}

impl CaseRef {
    pub fn kept(&self) -> post::CaseRef {
        post::CaseRef { case: self.case.clone(), title: self.title.clone(), seat: seat_word(self.seat).to_string() }
    }
}

pub fn house_seat(s: Seat) -> crate::house::shell::Seat {
    match s {
        Seat::Seller => crate::house::shell::Seat::Seller,
        Seat::Buyer => crate::house::shell::Seat::Buyer,
    }
}

pub fn seat_word(s: Seat) -> &'static str {
    match s {
        Seat::Seller => "seller",
        Seat::Buyer => "buyer",
    }
}

pub fn set_of(data: &str) -> Option<PostSet> {
    eravon_vault::store::read_global(data).ok().and_then(|g| g.post)
}

pub fn stations() -> eravon_casepost::table::Stations {
    eravon_dispute::outbox::table()
}

pub fn directory() -> Vec<String> {
    stations().directory
}

pub fn defaults() -> PostSet {
    let s = stations();
    PostSet { on: true, inbox: s.inbox, files: s.files }
}

pub fn identity_keys(s: &eravon_vault::session::Session) -> eravon_dispute::host::Keyed<'_> {
    eravon_dispute::host::Keyed(Some(s))
}

pub fn me_of(s: &eravon_vault::session::Session, me: &str) -> Done<eravon_casepost::book::Me> {
    eravon_casepost::book::Me::of(&identity_keys(s), me).map_err(said)
}

pub fn store_w(data: &str, now: u64) -> Done<eravon_vault::store::Store> {
    eravon_vault::store::open_write(data, crate::house::seam::WRITER, now).map_err(|e| no(e.name(), e.detail()))
}

pub fn store_r(data: &str) -> Done<eravon_vault::store::Store> {
    eravon_vault::store::open_read(data).map_err(|e| no(e.name(), e.detail()))
}

pub fn line_of(word: &str, m: &Members, me: &str) -> Done<Line> {
    post::line_of(word, m, me).map_err(said)
}

pub fn members_of(data: &str, me: &str, c: &Case, inline: bool) -> Result<Members, Said> {
    match super::facts::fact_of(data, me, c, 0, inline) {
        eravon_casepost::host::Known::Is(f) => Ok(f.value),
        eravon_casepost::host::Known::No(s) => Err(s),
        eravon_casepost::host::Known::NotYet => {
            super::facts::ask(data, me, &eravon_casepost::host::Want::Case(c.clone()));
            Err((E_CHAIN_UNREAD.to_string(), format!("the members of order {} are not read yet on this machine", c.venue)))
        }
    }
}

pub fn members(data: &str, me: &str, c: &CaseRef) -> Done<Members> {
    members_of(data, me, &c.case, false).map_err(said)
}

pub fn company(data: &str, me: &str) -> bool {
    crate::house::orders::company_mode(data, me).is_some()
}

pub fn laid<'a>(s: Option<&'a eravon_vault::session::Session>, data: &'a str, now: u64, inline: bool) -> Home<'a> {
    let _ = stations();
    Home { s, data, now, inline, begun: None }
}

pub struct Home<'a> {
    pub s: Option<&'a eravon_vault::session::Session>,
    pub data: &'a str,
    pub now: u64,
    pub inline: bool,
    pub begun: Option<u64>,
}

impl Home<'_> {
    fn kept(&self) -> eravon_dispute::host::Kept<'_> {
        eravon_dispute::host::Kept { data: self.data, writer: crate::house::seam::WRITER, now: self.now }
    }

    pub fn of(data: &str) -> Home<'_> {
        Home { s: None, data, now: 0, inline: false, begun: None }
    }
}

impl Store for Home<'_> {
    fn fields(&self, owner: &str, shelf: Shelf, name: &str) -> Result<Option<Vec<(String, String)>>, Said> {
        self.kept().fields(owner, shelf, name)
    }

    fn part(&self, owner: &str, shelf: Shelf, name: &str, part: &str) -> Result<Option<Vec<u8>>, Said> {
        self.kept().part(owner, shelf, name, part)
    }

    fn put(&self, owner: &str, shelf: Shelf, name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), Said> {
        self.kept().put(owner, shelf, name, fields, parts)
    }

    fn names(&self, owner: &str, shelf: Shelf) -> Result<Vec<String>, Said> {
        self.kept().names(owner, shelf)
    }

    fn delete(&self, owner: &str, shelf: Shelf, name: &str) -> Result<(), Said> {
        self.kept().delete(owner, shelf, name)
    }
}

impl Keys for Home<'_> {
    fn address(&self, owner: &str) -> Result<String, Said> {
        eravon_dispute::host::Keyed(self.s).address(owner)
    }

    fn derive(&self, owner: &str, info: &str) -> Result<[u8; 32], Said> {
        eravon_dispute::host::Keyed(self.s).derive(owner, info)
    }

    fn sign(&self, owner: &str, text: &str) -> Result<[u8; 65], Said> {
        eravon_dispute::host::Keyed(self.s).sign(owner, text)
    }
}

impl Host for Home<'_> {
    fn set(&self) -> Option<Set> {
        set_of(self.data).map(|p| Set { on: p.on, inbox: p.inbox, files: p.files })
    }

    fn facts(&self, owner: &str, case: &Case, since: u64) -> Known<Fact<Members>> {
        match self.begun {
            Some(t) => super::facts::fact_of(self.data, owner, case, since.max(t), true),
            None => super::facts::fact_of(self.data, owner, case, since, self.inline),
        }
    }

    fn current(&self, owner: &str, chain: u64, since: u64) -> Known<Fact<String>> {
        super::facts::key_of(self.data, owner, chain, since, self.inline)
    }

    fn ask(&self, owner: &str, want: &Want) {
        if !self.inline {
            super::facts::ask(self.data, owner, want);
        }
    }

    fn locals(&self) -> Vec<(String, String)> {
        self.s.and_then(|s| s.vault().ok()).map(|v| v.identities.iter().map(|i| (i.address.to_ascii_lowercase(), seat_word(i.seat).to_string())).collect()).unwrap_or_default()
    }

    fn title(&self, case: &Case) -> String {
        crate::house::post::title_of(case)
    }

    fn now(&self) -> u64 {
        self.now
    }

    fn stamp(&self) -> u64 {
        self.begun.unwrap_or_else(super::facts::stamp)
    }
}

pub struct Threads;

impl Fan for Threads {
    fn all(&self, jobs: Vec<Job>, each: &mut dyn FnMut(Landing)) {
        let (tx, rx) = std::sync::mpsc::channel::<Landing>();
        let mut n = 0;
        for j in jobs {
            let tx = tx.clone();
            let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(j)));
            let mine = slot.clone();
            if crate::house::refresh::start_carrying("post-send", move || {
                if let Some(j) = mine.lock().ok().and_then(|mut g| g.take()) {
                    let _ = tx.send(j());
                }
            })
            .is_ok()
            {
                n += 1;
            } else if let Some(j) = slot.lock().ok().and_then(|mut g| g.take()) {
                each(j());
            }
        }
        drop(tx);
        for _ in 0..n {
            match rx.recv() {
                Ok(l) => each(l),
                Err(_) => break,
            }
        }
    }
}

pub struct Sending<'a> {
    pub s: &'a eravon_vault::session::Session,
    pub data: &'a str,
    pub me: &'a str,
    pub now: u64,
    pub inline: bool,
}

impl Sending<'_> {
    pub fn home(&self) -> Home<'_> {
        laid(Some(self.s), self.data, self.now, self.inline)
    }

    pub fn sealing(&self) -> Home<'_> {
        Home { begun: Some(super::facts::stamp()), ..self.home() }
    }
}

fn may_send(x: &Sending, c: &CaseRef) -> Done<()> {
    let h = x.home();
    post::need_on(&h).map_err(said)?;
    if company(x.data, x.me) {
        return Err(no(E_COMPANY, "a company seat has no messaging key; evidence goes out as an encrypted package"));
    }
    if crate::house::shell::current_key(x.data, house_seat(c.seat)).is_ok_and(|k| !k.eq_ignore_ascii_case(x.me)) {
        return Err(no(E_NOT_CURRENT, format!("{} is no longer this seat's key here", x.me)));
    }
    card_out(&h, x.me);
    Ok(())
}

pub fn card_out(h: &Home<'_>, me: &str) {
    let Ok(set) = post::need_on(h) else { return };
    let _ = post::publish(h, me, &set, false);
}

fn handed_over(x: &Sending, c: &CaseRef, e: &Said) -> bool {
    e.0 == post::E_ARGS && matches!(super::facts::key_of(x.data, x.me, c.case.chain, super::facts::stamp(), true), Known::Is(k) if !k.value.eq_ignore_ascii_case(x.me))
}

pub fn enter(x: &Sending, c: &CaseRef, line_word: &str, text: &str, file: Option<(String, Vec<u8>)>) -> Done<Out> {
    may_send(x, c)?;
    let out = post::enter(&x.sealing(), x.me, &c.kept(), post::Entry::note(line_word, text, file)).map_err(|e| if handed_over(x, c, &e) { no(E_NOT_CURRENT, format!("{} is no longer this seat's key on chain {}; the message was not sent", x.me, c.case.chain)) } else { said(e) })?;
    listen::bump();
    Ok(out)
}

pub fn deliver(x: &Sending, c: &CaseRef, id: &str) -> Done<post::Sent> {
    post::deliver(&x.home(), x.me, &c.kept(), id, &Threads).map_err(said)
}

fn named_by(d: &post::Delivery, t: &str) -> bool {
    d.address.eq_ignore_ascii_case(t) || d.stands_for.eq_ignore_ascii_case(t)
}

pub fn unsent(o: &Out, only: Option<&str>) -> Option<String> {
    unsent_among(o, &|d| only.is_none_or(|t| named_by(d, t)))
}

fn unsent_among(o: &Out, aimed: &dyn Fn(&post::Delivery) -> bool) -> Option<String> {
    let rows: Vec<&post::Delivery> = o.to.iter().filter(|d| aimed(d)).collect();
    if !rows.is_empty() && rows.iter().all(|d| d.state == post::NOT_CURRENT) {
        return Some(no(E_NOT_CURRENT, format!("this seat's key was handed over on chain; message {} was kept here and not sent", o.id)));
    }
    let failed = rows.iter().any(|d| d.state == post::FAILED);
    (failed && !rows.iter().any(|d| d.done())).then(|| no(E_UNSENT, format!("no relay took message {}; send it again with message-resend", o.id)))
}

pub fn send(x: &Sending, c: &CaseRef, line_word: &str, text: &str, file: Option<(String, Vec<u8>)>) -> Done<Out> {
    let entered = enter(x, c, line_word, text, file)?;
    let o = deliver(x, c, &entered.id)?.out();
    match unsent(&o, None) {
        Some(e) => Err(e),
        None => Ok(o),
    }
}

pub fn publish_every(s: &eravon_vault::session::Session, data: &str, set: &PostSet, now: u64, force: bool) -> Vec<(String, bool)> {
    let h = laid(Some(s), data, now, false);
    post::publish_every(&h, &Set { on: set.on, inbox: set.inbox.clone(), files: set.files.clone() }, force)
}

pub fn pull_all(s: &eravon_vault::session::Session, data: &str, now: u64) -> Done<post::Pulled> {
    let h = laid(Some(s), data, now, true);
    let ob = Evidence { data, now, inline: true };
    eravon_casepost::listen::round(&h, Some(&ob)).map_err(said)
}

pub fn outbox_marks(s: &eravon_vault::session::Session, data: &str) -> Vec<(String, String, String)> {
    let h = laid(Some(s), data, 0, false);
    let mut out: Vec<(String, String, String)> = Vec::new();
    for (owner, _) in h.locals() {
        for st in eravon_dispute::outbox::list(data, &owner).unwrap_or_default() {
            out.push((st.id, st.state, st.why));
        }
    }
    out.sort();
    out
}

pub fn book_of(data: &str, me: &str, c: &CaseRef) -> Done<Book> {
    post::book_of(&Home::of(data), me, &c.kept()).map_err(said)
}

pub fn mark_read(data: &str, me: &str, c: &CaseRef, line: &Line, through: Option<u64>, now: u64) -> Done<Book> {
    post::mark_read(&Home { now, ..Home::of(data) }, me, &c.kept(), line, through).map_err(said)
}

pub fn mute(data: &str, me: &str, c: &CaseRef, on: bool, now: u64) -> Done<Book> {
    post::mute(&Home { now, ..Home::of(data) }, me, &c.kept(), on).map_err(said)
}

pub struct Switched {
    pub book: Book,
    pub notice: Out,
    pub told: bool,
}

pub fn receiving(x: &Sending, c: &CaseRef, on: bool) -> Done<Switched> {
    let h = Home { inline: true, ..x.sealing() };
    card_out(&h, x.me);
    let s = post::receiving(&h, x.me, &c.kept(), on).map_err(said)?;
    let notice = s.told.out();
    let told = unsent(&notice, None).is_none();
    Ok(Switched { book: s.book, notice, told })
}

pub fn fetch(x: &Sending, c: &CaseRef, id: &str, dir: &str) -> Done<(String, Vec<u8>, String)> {
    let h = x.home();
    card_out(&h, x.me);
    let kept = c.kept();
    let (e, f) = post::fetch_file(&h, x.me, &kept, id).map_err(said)?;
    let shown = land(dir, &f.blob.name, &f.blob.x, &f.plain)?;
    let receipt = post::fetched(&h, x.me, &kept, &e, &f, &shown).map_err(said)?;
    Ok((shown, f.plain, receipt))
}

pub fn land_dir(dir: &str, name: &str) -> Done<String> {
    let base = std::path::Path::new(dir);
    for n in 1..=50 {
        let candidate = if n == 1 { base.join(name) } else { base.join(format!("{name} ({n})")) };
        match std::fs::create_dir(&candidate) {
            Ok(()) => return Ok(candidate.display().to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(no("E_APP_IO", e)),
        }
    }
    Err(no("E_APP_IO", format!("{name}: fifty folders of that name already")))
}

pub fn land(dir: &str, name: &str, x: &[u8; 32], plain: &[u8]) -> Done<String> {
    let base = std::path::Path::new(dir);
    let tmp = base.join(format!(".{}.part", hexs::lower(&x[..8])));
    std::fs::write(&tmp, plain).map_err(|e| no("E_APP_IO", e))?;
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    for n in 1..=50 {
        let candidate = if n == 1 { base.join(name) } else { base.join(format!("{stem} ({n}){ext}")) };
        match eravon_os::land_new(&tmp, &candidate) {
            Ok(l) => {
                if l == eravon_os::Landed::Linked {
                    let _ = std::fs::remove_file(&tmp);
                }
                return Ok(candidate.display().to_string());
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(no("E_APP_IO", e));
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err(no("E_APP_IO", format!("fifty files named like {name} are already in {dir}")))
}

pub fn kept_sent(x: &Sending, c: &CaseRef, id: &str, path: &str) -> Done<()> {
    let h = x.home();
    let _g = post::guard();
    let mut b = post::book_of(&h, x.me, &c.kept()).map_err(said)?;
    b.set_file(id, "sent", Some(path.to_string()));
    b.save(&h).map_err(said)
}

pub fn resend(x: &Sending, c: &CaseRef, id: &str, only: Option<&str>) -> Done<post::Sent> {
    may_send(x, c)?;
    if let Known::No(e) = super::facts::fact_of(x.data, x.me, &c.case, super::facts::stamp(), true) {
        return Err(said(e));
    }
    let picked = |d: &post::Delivery| only.is_none_or(|t| named_by(d, t));
    let open: Vec<String> = book_of(x.data, x.me, c).map(|b| b.deliveries(id).iter().filter(|d| !d.done() && picked(d)).map(|d| d.address.to_ascii_lowercase()).collect()).unwrap_or_default();
    let s = post::resend(&x.home(), x.me, &c.kept(), id, only, &Threads).map_err(said)?;
    if let post::Sent::Done(o) = &s
        && let Some(e) = unsent_among(o, &|d| if open.is_empty() { picked(d) } else { open.contains(&d.address.to_ascii_lowercase()) })
    {
        return Err(e);
    }
    Ok(s)
}

pub fn write_set(data: &str, now: u64, f: impl FnOnce(&mut PostSet) -> Done<()>) -> Done<PostSet> {
    let mut g = eravon_vault::store::global_to_change(data).map_err(|e| no(e.name(), e.detail()))?;
    let mut p = g.post.clone().unwrap_or_else(defaults);
    f(&mut p)?;
    g.post = Some(p.clone());
    eravon_vault::store::write_global(data, &g).map_err(|e| no(e.name(), e.detail()))?;
    let _ = now;
    Ok(p)
}

pub fn station(list: &mut Vec<String>, url: &str, add: bool, relay: bool) -> Done<()> {
    post::station(list, url, add, relay).map_err(said)
}

pub fn judge_pick(data: &str, owner: &str, chain: u64, judge: &str, now: u64) -> Result<eravon_dispute::seal::Pick, (String, String)> {
    let w = eravon_cands::wire::Wire::of_chain(data, owner, chain, &crate::house::orders::injected(), now).map_err(|a| (a.name().to_string(), a.detail()))?;
    let r = eravon_cli::deskops::seal::read(&w, judge, "", true).map_err(|n| (n.name.to_string(), n.detail()))?;
    Ok(r.pick.unwrap_or(eravon_dispute::seal::Pick::Unread))
}

pub fn judge_entry(data: &str, owner: &str, chain: u64, judge: &str, now: u64) -> Result<String, (String, String)> {
    let w = eravon_cands::wire::Wire::of_chain(data, owner, chain, &crate::house::orders::injected(), now).map_err(|a| (a.name().to_string(), a.detail()))?;
    let logs = eravon_cands::registry::logs_of(&w, &[judge.to_ascii_lowercase()]).map_err(|a| (a.name().to_string(), a.detail()))?;
    eravon_cands::judge::doc_of(&logs, judge).map(|(root, _)| root).map_err(|a| (a.name().to_string(), a.detail()))
}

pub struct Evidence<'a> {
    pub data: &'a str,
    pub now: u64,
    pub inline: bool,
}

impl Evidence<'_> {
    fn case_facts(&self, owner: &str, s: &eravon_dispute::outbox::Staged) -> Known<super::facts::CaseFacts> {
        let start = super::facts::run_start();
        if let Some(f) = super::facts::load_case(self.data, owner, Some(s.chain), &s.instance).filter(|f| !self.inline || f.ev_read >= start) {
            return Known::Is(f);
        }
        if self.inline {
            return match super::facts::read_case(self.data, owner, s.chain, &s.instance, Some(&s.case_id), true) {
                Ok(f) => Known::Is(f),
                Err(e) => Known::No(e),
            };
        }
        if let Some(c) = Case::new(s.chain, &s.instance, &s.case_id) {
            super::facts::ask(self.data, owner, &Want::Case(c));
        }
        Known::NotYet
    }
}

impl eravon_casepost::outbox::Outbox for Evidence<'_> {
    fn phase(&self, owner: &str, s: &eravon_dispute::outbox::Staged) -> Known<u64> {
        self.case_facts(owner, s).map(|f| f.phase)
    }

    fn committed(&self, owner: &str, s: &eravon_dispute::outbox::Staged, mine: &[String]) -> Known<bool> {
        let f = match self.case_facts(owner, s) {
            Known::Is(f) => f,
            Known::NotYet => return Known::NotYet,
            Known::No(e) => return Known::No(e),
        };
        let on = f.events.iter().any(|e| e.name == "Committed" && e.args.iter().any(|a| a.eq_ignore_ascii_case(&s.manifest)) && e.args.iter().any(|a| mine.iter().any(|m| m.eq_ignore_ascii_case(a))));
        if !on && !self.inline
            && super::facts::ask_again(f.ev_read, super::facts::stamp())
            && let Some(c) = Case::new(s.chain, &s.instance, &s.case_id)
        {
            super::facts::ask(self.data, owner, &Want::Case(c));
        }
        Known::Is(on)
    }

    fn reading(&self, owner: &str, s: &eravon_dispute::outbox::Staged) -> Known<(Members, String)> {
        match self.case_facts(owner, s) {
            Known::Is(f) => {
                let judge = f.seats.last().map(|(j, _)| j.to_ascii_lowercase()).unwrap_or_default();
                match f.members() {
                    Ok(m) => Known::Is((m, judge)),
                    Err(e) => Known::No(e),
                }
            }
            Known::NotYet => Known::NotYet,
            Known::No(e) => Known::No(e),
        }
    }

    fn originals(&self, s: &eravon_dispute::outbox::Staged) -> Option<Vec<eravon_dispute::outbox::File>> {
        eravon_dispute::seal::originals(&eravon_dispute::outbox::origins_of(&s.origins), &s.manifest_bytes).ok()
    }

    fn seal(&self, owner: &str, s: &eravon_dispute::outbox::Staged, files: &[eravon_dispute::outbox::File], judge: &str) -> eravon_dispute::outbox::Sealed {
        let got = if self.inline {
            judge_pick(self.data, owner, s.chain, judge, self.now)
        } else {
            match super::facts::pick_of(self.data, owner, s.chain, judge) {
                Some(p) => p,
                None => return eravon_dispute::outbox::Sealed::NotYet,
            }
        };
        eravon_dispute::seal::seal_for(&s.manifest_bytes, files, got)
    }

    fn mine(&self, owner: &str) -> Vec<String> {
        super::facts::keys(self.data, owner)
    }
}

#[cfg(test)]
mod unsent_tests {
    use super::{post, unsent, Out, E_NOT_CURRENT, E_UNSENT};

    fn row(address: &str, state: &str) -> post::Delivery {
        post::Delivery { address: address.into(), seat: "seller".into(), state: state.into(), why: None, stands_for: String::new() }
    }

    fn named(said: Option<String>) -> Option<String> {
        said.map(|s| s.split_once(':').map_or(s.clone(), |(n, _)| n.to_string()))
    }

    #[test]
    fn a_send_and_a_resend_that_reached_no_one_answer_the_same_refusal() {
        let none = Out { id: "m".into(), seq: 1, to: vec![row("0xa", post::FAILED), row("0xb", post::FAILED)] };
        assert_eq!(named(unsent(&none, None)), Some(E_UNSENT.to_string()), "victim: one told a message went out that no relay took");
        let one = Out { id: "m".into(), seq: 1, to: vec![row("0xa", post::DELIVERED), row("0xb", post::FAILED)] };
        assert_eq!(unsent(&one, None), None, "one row reached");
        assert_eq!(named(unsent(&one, Some("0xB"))), Some(E_UNSENT.to_string()), "victim: one who resent to the one member it never reached and was told it went");
        assert_eq!(unsent(&one, Some("0xa")), None);
        let waiting = Out { id: "m".into(), seq: 1, to: vec![row("0xa", post::SENDING)] };
        assert_eq!(unsent(&waiting, None), None, "a row still sending is not refused");
        let gone = Out { id: "m".into(), seq: 1, to: vec![row("0xa", post::NOT_CURRENT), row("0xb", post::NOT_CURRENT)] };
        assert_eq!(named(unsent(&gone, None)), Some(E_NOT_CURRENT.to_string()), "a key handed over sends nothing");
        assert_eq!(unsent(&Out { id: "m".into(), seq: 1, to: Vec::new() }, None), None, "no one to tell");
    }
}
