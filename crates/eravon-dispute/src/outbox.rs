use eravon_casepost::host::Said;
use eravon_casepost::member::{Members, Reading, SeatRead};

pub use eravon_casepost::outbox::{
    received as received_in, record_id, File, Staged, Stations, DELIVERED, HELD, ON, RECEIVED, STAGED, WAITING, WHY_CONFLICT, WHY_FILES_DOWN, WHY_FILES_MEDIA, WHY_JUDGE_CLOSED, WHY_JUDGE_NOT_SET_UP, WHY_NOT_MEMBER, WHY_NO_JUDGE, WHY_NO_RECEIVE_KEY, WHY_RELAY_DOWN, WHY_RESELECT, WHY_TOO_LARGE,
};

use crate::host::{Keyed, Kept};

use crate::seal::{Origins, Pick};
use crate::{Why, Wire, why};

fn kept_why((n, d): Said) -> Why {
    why(&n, d)
}

pub fn kept_origins(o: &Origins) -> eravon_casepost::outbox::Origins {
    eravon_casepost::outbox::Origins { kit: o.kit_root.clone(), drop: o.drop.clone() }
}

pub fn origins_of(o: &eravon_casepost::outbox::Origins) -> Origins {
    Origins { kit_root: o.kit.clone(), drop: o.drop.clone() }
}

#[allow(clippy::too_many_arguments)]
pub fn stage(data: &str, writer: &str, now: u64, me: &str, instance: &str, chain: u64, case_id: &str, manifest_bytes: &[u8], origins: &Origins, files: &[File], seats: Option<&[Pick]>, hold: bool) -> Result<Staged, Why> {
    let sealed = seats.and_then(|p| crate::seal::seal_bytes(manifest_bytes, files, p).ok());
    eravon_casepost::outbox::stage(&Kept { data, writer, now }, me, instance, chain, case_id, manifest_bytes, &kept_origins(origins), files, sealed, hold, now).map_err(kept_why)
}

pub fn counted(data: &str, writer: &str, now: u64, me: &str, id: &str, messages: u64) -> Result<(), Why> {
    eravon_casepost::outbox::count(&Kept { data, writer, now }, me, id, messages).map_err(kept_why)
}

#[allow(clippy::too_many_arguments)]
pub fn submit(data: &str, writer: &str, now: u64, me: &str, instance: &str, chain: u64, case_id: &str, ev: &crate::evidence::Evidence, origins: &Origins, seats: Option<&[Pick]>) -> Result<Staged, Why> {
    let files = crate::seal::originals(origins, &ev.bytes)?;
    stage(data, writer, now, me, instance, chain, case_id, &ev.bytes, origins, &files, seats, false)
}

#[allow(clippy::too_many_arguments)]
pub fn hold_delivery(data: &str, writer: &str, now: u64, me: &str, instance: &str, chain: u64, case_id: &str, manifest_bytes: &[u8], origins: &Origins) -> Result<Staged, Why> {
    let files = crate::seal::originals(origins, manifest_bytes)?;
    stage(data, writer, now, me, instance, chain, case_id, manifest_bytes, origins, &files, None, true)
}

pub fn rows(s: &Result<Staged, Why>) -> eravon_literals::json::Out {
    use eravon_literals::json::Out;
    match s {
        Ok(s) => state_out(s),
        Err((n, d)) => Out::O(vec![("refused", Out::O(vec![("detail", Out::S(d.clone())), ("name", Out::S(n.clone()))]))]),
    }
}

pub fn state_out(s: &Staged) -> eravon_literals::json::Out {
    use eravon_literals::json::Out;
    let parts = part_hashes(s).into_iter().map(|(n, c, o)| Out::O(vec![("cipherSha256", Out::S(c)), ("name", Out::S(n)), ("sha256", Out::S(o))])).collect();
    Out::O(vec![
        ("id", Out::S(s.id.clone())),
        ("judge", Out::S(s.judge.clone())),
        ("letter", Out::S(s.letter.clone())),
        ("manifest", Out::S(s.manifest.clone())),
        ("parts", Out::A(parts)),
        ("sealed", Out::B(s.is_sealed())),
        ("state", Out::S(s.state.clone())),
        ("why", Out::S(s.why.clone())),
    ])
}

pub fn part_hashes(s: &Staged) -> Vec<(String, String, String)> {
    let hex = |b: &[u8]| format!("0x{}", eravon_casepost::hexs::lower(&eravon_casepost::file::sha256(b)));
    let listed = eravon_evidence::sheet::check(&s.manifest_bytes).ok();
    let plain_of = |name: &str| -> String {
        let bare = name.strip_suffix(crate::seal::SEALED_SUFFIX).unwrap_or(name);
        if bare == crate::seal::MANIFEST_NAME {
            return hex(&s.manifest_bytes);
        }
        let h = listed.as_ref().and_then(|m| m.files.iter().find(|f| f.name() == bare).map(|f| f.sha256().to_ascii_lowercase())).unwrap_or_default();
        if h.is_empty() || h.starts_with("0x") { h } else { format!("0x{h}") }
    };
    s.sealed.iter().map(|(n, b)| (n.clone(), hex(b), plain_of(n))).collect()
}

pub fn save(data: &str, writer: &str, now: u64, me: &str, s: &Staged) -> Result<(), Why> {
    eravon_casepost::outbox::save(&Kept { data, writer, now }, me, s).map_err(kept_why)
}

pub fn list(data: &str, me: &str) -> Result<Vec<Staged>, Why> {
    eravon_casepost::outbox::list(&Kept { data, writer: "", now: 0 }, me).map_err(kept_why)
}

pub fn of_letter(data: &str, me: &str, letter: &str) -> Option<Staged> {
    eravon_casepost::outbox::of_letter(&Kept { data, writer: "", now: 0 }, me, letter)
}

static OVERRIDE: std::sync::Once = std::sync::Once::new();

pub fn table() -> eravon_casepost::table::Stations {
    OVERRIDE.call_once(|| {
        if let Some(t) = eravon_literals::constants::post_stations().and_then(|v| eravon_casepost::table::read_override(&v)) {
            eravon_casepost::table::set_stations(Some(t));
        }
    });
    eravon_casepost::table::stations()
}

pub fn stations(inbox: Vec<String>, files: Vec<String>) -> Stations {
    let _ = table();
    eravon_casepost::outbox::stations(inbox, files)
}

pub fn reading_of(r: crate::view::PostRead, case: eravon_casepost::letter::Case) -> Reading {
    Reading { case, roles: r.roles, parties: r.parties, seats: r.seats.into_iter().map(|(judge, state)| SeatRead { judge, state }).collect(), current: r.current }
}

pub trait Reads {
    fn phase(&self, s: &Staged) -> Result<u64, Why>;
    fn committed(&self, s: &Staged, mine: &[String]) -> Result<bool, Why>;
    fn read(&self, s: &Staged) -> Result<Option<crate::view::PostRead>, Why>;
}

impl Reads for Wire<'_> {
    fn phase(&self, s: &Staged) -> Result<u64, Why> {
        Ok(crate::view::case(self, &s.instance, &s.case_id, 0)?.phase)
    }

    fn committed(&self, s: &Staged, mine: &[String]) -> Result<bool, Why> {
        let evs = crate::view::events(self, &s.instance, 0)?;
        Ok(evs.iter().any(|e| e.name == "Committed" && e.args.iter().any(|a| a.eq_ignore_ascii_case(&s.manifest)) && e.args.iter().any(|a| mine.iter().any(|m| m.eq_ignore_ascii_case(a)))))
    }

    fn read(&self, s: &Staged) -> Result<Option<crate::view::PostRead>, Why> {
        crate::view::post_read(self, &s.instance, &s.case_id)
    }
}

pub struct Chain<'a> {
    pub w: &'a dyn Reads,
    pub mine: &'a [String],
    pub pick: &'a dyn Fn(&str) -> Result<Pick, Why>,
}

impl eravon_casepost::outbox::Outbox for Chain<'_> {
    fn phase(&self, _owner: &str, s: &Staged) -> Result<u64, Said> {
        self.w.phase(s)
    }

    fn committed(&self, _owner: &str, s: &Staged, mine: &[String]) -> Result<bool, Said> {
        self.w.committed(s, mine)
    }

    fn reading(&self, _owner: &str, s: &Staged) -> Result<Option<(Members, String)>, Said> {
        let Some(r) = self.w.read(s)? else { return Ok(None) };
        let case = eravon_casepost::letter::Case::new(s.chain, &s.instance, &s.case_id).ok_or_else(|| why("E_MSG_NO_CASE", s.instance.clone()))?;
        let judge = r.seats.last().map(|(j, _)| j.to_ascii_lowercase()).unwrap_or_default();
        let m = reading_of(r, case).members().map_err(|r| why(r.name, r.detail))?;
        Ok(Some((m, judge)))
    }

    fn originals(&self, s: &Staged) -> Option<Vec<File>> {
        crate::seal::originals(&origins_of(&s.origins), &s.manifest_bytes).ok()
    }

    fn seal(&self, _owner: &str, s: &Staged, files: &[File], judge: &str) -> Option<Vec<(String, Vec<u8>)>> {
        let p = (self.pick)(judge).ok()?;
        crate::seal::seal_bytes(&s.manifest_bytes, files, &[p]).ok()
    }

    fn mine(&self, _owner: &str) -> Vec<String> {
        self.mine.to_vec()
    }
}

pub fn sealed_for_judge(s: &mut Staged, judge: &str, pick: &dyn Fn(&str) -> Result<Pick, Why>) -> Result<(), &'static str> {
    let manifest = s.manifest_bytes.clone();
    eravon_casepost::outbox::sealed_for_judge(s, judge, &|x| crate::seal::originals(&origins_of(&x.origins), &x.manifest_bytes).ok(), &|files, j| pick(j).ok().and_then(|p| crate::seal::seal_bytes(&manifest, files, &[p]).ok()))
}

#[allow(clippy::too_many_arguments)]
pub fn tick_one(data: &str, writer: &str, now: u64, me: &str, keys: &dyn eravon_casepost::host::Keys, w: &dyn Reads, at: &Stations, s: &mut Staged, mine: &[String], pick: &dyn Fn(&str) -> Result<Pick, Why>) -> Result<(), Why> {
    let ob = Chain { w, mine, pick };
    eravon_casepost::outbox::tick(&Kept { data, writer, now }, keys, &ob, at, me, s, now).map_err(kept_why)
}

pub fn keys_of(session: &eravon_vault::session::Session) -> Keyed<'_> {
    Keyed(Some(session))
}

pub fn received(data: &str, writer: &str, now: u64, me: &str, manifest: &str, letter: &str) -> Result<bool, Why> {
    received_in(&Kept { data, writer, now }, me, manifest, letter).map_err(kept_why)
}
