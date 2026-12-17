use super::keep::Book;
use eravon_casepost::hexs;
use eravon_casepost::host::{Host, Keys, Said, Set, Shelf, Store};
use eravon_casepost::letter::{Case, Line};
use eravon_casepost::member::{Members, Reading};
use eravon_casepost::post;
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

pub fn reading(data: &str, me: &str, c: &Case) -> Result<Reading, Said> {
    let w = crate::house::orders::wire_on(data, me, c.chain).map_err(|s| (s.name.clone(), s.detail.clone()))?;
    let r = eravon_dispute::view::post_read(&crate::house::orders::sw(&w), &c.venue, &c.case_id).map_err(|(n, d)| if n.starts_with(eravon_dispute::view::CHAIN_UNREAD_HEAD) { (E_CHAIN_UNREAD.to_string(), d) } else { (n, d) })?;
    let r = r.ok_or_else(|| (E_NO_CASE.to_string(), format!("no case at {}", c.venue)))?;
    Ok(eravon_dispute::outbox::reading_of(r, c.clone()))
}

pub fn line_of(word: &str, m: &Members, me: &str) -> Done<Line> {
    post::line_of(word, m, me).map_err(said)
}

pub fn members_of(data: &str, me: &str, c: &Case) -> Result<Members, Said> {
    reading(data, me, c)?.members().map_err(eravon_casepost::host::said)
}

pub fn members(data: &str, me: &str, c: &CaseRef) -> Done<Members> {
    members_of(data, me, &c.case).map_err(said)
}

pub fn company(data: &str, me: &str) -> bool {
    crate::house::orders::company_mode(data, me).is_some()
}

pub fn laid<'a>(s: Option<&'a eravon_vault::session::Session>, data: &'a str, now: u64) -> Home<'a> {
    let _ = stations();
    Home { s, data, now }
}

pub struct Home<'a> {
    pub s: Option<&'a eravon_vault::session::Session>,
    pub data: &'a str,
    pub now: u64,
}

impl Home<'_> {
    fn kept(&self) -> eravon_dispute::host::Kept<'_> {
        eravon_dispute::host::Kept { data: self.data, writer: crate::house::seam::WRITER, now: self.now }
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

    fn members(&self, owner: &str, case: &Case) -> Result<Members, Said> {
        members_of(self.data, owner, case)
    }

    fn current(&self, owner: &str, chain: u64) -> Result<String, Said> {
        let w = crate::house::orders::wire_on(self.data, owner, chain).map_err(|s| (s.name.clone(), s.detail.clone()))?;
        eravon_standard::chain::current(&w.t, &w.table, owner).map(|r| r.value).map_err(|e| (E_CHAIN_UNREAD.to_string(), e.detail()))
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
}

pub struct Sending<'a> {
    pub s: &'a eravon_vault::session::Session,
    pub data: &'a str,
    pub me: &'a str,
    pub now: u64,
}

impl Sending<'_> {
    pub fn home(&self) -> Home<'_> {
        laid(Some(self.s), self.data, self.now)
    }
}

pub fn send(x: &Sending, c: &CaseRef, line_word: &str, text: &str, file: Option<(String, Vec<u8>)>) -> Done<Out> {
    let h = x.home();
    post::need_on(&h).map_err(said)?;
    if company(x.data, x.me) {
        return Err(no(E_COMPANY, "a company seat has no messaging key; evidence goes out as an encrypted package"));
    }
    if crate::house::shell::current_key(x.data, house_seat(c.seat)).is_ok_and(|k| !k.eq_ignore_ascii_case(x.me)) {
        return Err(no(E_NOT_CURRENT, format!("{} is no longer this seat's key here", x.me)));
    }
    post::send(&h, x.me, &c.kept(), line_word, text, file).map_err(said)
}

pub fn publish_every(s: &eravon_vault::session::Session, data: &str, set: &PostSet, now: u64, force: bool) -> Vec<(String, bool)> {
    let h = laid(Some(s), data, now);
    post::publish_every(&h, &Set { on: set.on, inbox: set.inbox.clone(), files: set.files.clone() }, force)
}

pub fn pull_all(s: &eravon_vault::session::Session, data: &str, now: u64) -> Done<post::Pulled> {
    let h = laid(Some(s), data, now);
    let ob = Evidence { data, now };
    eravon_casepost::listen::round(&h, Some(&ob)).map_err(said)
}

pub fn outbox_marks(s: &eravon_vault::session::Session, data: &str) -> Vec<(String, String, String)> {
    let h = laid(Some(s), data, 0);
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
    post::book_of(&Home { s: None, data, now: 0 }, me, &c.kept()).map_err(said)
}

pub fn mark_read(data: &str, me: &str, c: &CaseRef, line: &Line, through: Option<u64>, now: u64) -> Done<Book> {
    post::mark_read(&Home { s: None, data, now }, me, &c.kept(), line, through).map_err(said)
}

pub fn mute(data: &str, me: &str, c: &CaseRef, on: bool, now: u64) -> Done<Book> {
    post::mute(&Home { s: None, data, now }, me, &c.kept(), on).map_err(said)
}

pub fn receiving(x: &Sending, c: &CaseRef, on: bool) -> Done<Book> {
    post::receiving(&x.home(), x.me, &c.kept(), on).map_err(said)
}

pub fn fetch(x: &Sending, c: &CaseRef, id: &str, dir: &str) -> Done<(String, Vec<u8>, String)> {
    let h = x.home();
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
    let mut b = post::book_of(&h, x.me, &c.kept()).map_err(said)?;
    b.set_file(id, "sent", Some(path.to_string()));
    b.save(&h).map_err(said)
}

pub fn resend(x: &Sending, c: &CaseRef, id: &str, only: Option<&str>) -> Done<Out> {
    post::resend(&x.home(), x.me, &c.kept(), id, only).map_err(said)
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
    let p = r.pick.unwrap_or(eravon_dispute::seal::Pick::Unread);
    eravon_dispute::seal::recipient(std::slice::from_ref(&p))?;
    Ok(p)
}

pub struct Evidence<'a> {
    pub data: &'a str,
    pub now: u64,
}

impl Evidence<'_> {
    fn on<T>(&self, owner: &str, s: &eravon_dispute::outbox::Staged, f: impl FnOnce(&eravon_dispute::outbox::Chain<'_>) -> Result<T, Said>) -> Result<T, Said> {
        let w = crate::house::orders::wire_on(self.data, owner, s.chain).map_err(|x| (x.name.clone(), x.detail.clone()))?;
        let sw = crate::house::orders::sw(&w);
        let mine = eravon_vault::store::archive_of(self.data, owner).unwrap_or_else(|_| vec![owner.to_string()]);
        let (data, now, chain) = (self.data, self.now, s.chain);
        let pick = |judge: &str| judge_pick(data, owner, chain, judge, now);
        f(&eravon_dispute::outbox::Chain { w: &sw, mine: &mine, pick: &pick })
    }
}

impl eravon_casepost::outbox::Outbox for Evidence<'_> {
    fn phase(&self, owner: &str, s: &eravon_dispute::outbox::Staged) -> Result<u64, Said> {
        self.on(owner, s, |c| c.phase(owner, s))
    }

    fn committed(&self, owner: &str, s: &eravon_dispute::outbox::Staged, mine: &[String]) -> Result<bool, Said> {
        self.on(owner, s, |c| c.committed(owner, s, mine))
    }

    fn reading(&self, owner: &str, s: &eravon_dispute::outbox::Staged) -> Result<Option<(Members, String)>, Said> {
        self.on(owner, s, |c| c.reading(owner, s))
    }

    fn originals(&self, s: &eravon_dispute::outbox::Staged) -> Option<Vec<eravon_dispute::outbox::File>> {
        eravon_dispute::seal::originals(&eravon_dispute::outbox::origins_of(&s.origins), &s.manifest_bytes).ok()
    }

    fn seal(&self, owner: &str, s: &eravon_dispute::outbox::Staged, files: &[eravon_dispute::outbox::File], judge: &str) -> Option<Vec<(String, Vec<u8>)>> {
        let p = judge_pick(self.data, owner, s.chain, judge, self.now).ok()?;
        eravon_dispute::seal::seal_bytes(&s.manifest_bytes, files, &[p]).ok()
    }

    fn mine(&self, owner: &str) -> Vec<String> {
        eravon_vault::store::archive_of(self.data, owner).unwrap_or_else(|_| vec![owner.to_string()])
    }
}
