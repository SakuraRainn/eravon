use eravon_casepost::host::Said;
use eravon_casepost::member::{Members, Reading, SeatRead};

pub use eravon_casepost::outbox::{
    received as received_in, record_id, File, Sealed, Staged, Stations, DELIVERED, ENDED, FROM_DELIVERY, FROM_EVIDENCE, HELD, JUDGE_WHYS, ON, RECEIVED, STAGED, WAITING, WHY_CASE_ENDED, WHY_CONFLICT, WHY_FILES_DOWN, WHY_FILES_MEDIA, WHY_JUDGE_CLOSED, WHY_JUDGE_KEY_UNUSABLE,
    WHY_JUDGE_LEDGER_HOLES, WHY_JUDGE_LEDGER_UNREAD, WHY_JUDGE_NOT_SET_UP, WHY_JUDGE_NO_DOCUMENT, WHY_NOT_MEMBER, WHY_NO_JUDGE, WHY_NO_RECEIVE_KEY, WHY_RELAY_DOWN, WHY_RESELECT, WHY_TOO_LARGE,
};
use eravon_casepost::host::Known;

use crate::host::{Keyed, Kept};

use crate::seal::{Held, Origins, Pick};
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
pub fn stage(data: &str, writer: &str, now: u64, me: &str, instance: &str, chain: u64, case_id: &str, manifest_bytes: &[u8], origins: &Origins, files: &[File], seats: Option<&[Pick]>, from: &str) -> Result<Staged, Why> {
    let sealed = seats.filter(|p| p.len() == 1 && crate::seal::sealing_why(&Ok(p[0].clone())).is_none()).and_then(|p| crate::seal::seal_bytes(manifest_bytes, files, p).ok());
    eravon_casepost::outbox::stage(&Kept { data, writer, now }, me, instance, chain, case_id, manifest_bytes, &kept_origins(origins), files, sealed, from, now).map_err(kept_why)
}

pub fn counted(data: &str, writer: &str, now: u64, me: &str, id: &str, messages: u64) -> Result<(), Why> {
    eravon_casepost::outbox::count(&Kept { data, writer, now }, me, id, messages).map_err(kept_why)
}

#[allow(clippy::too_many_arguments)]
pub fn submit(data: &str, writer: &str, now: u64, me: &str, instance: &str, chain: u64, case_id: &str, held: &Held, seats: Option<&[Pick]>) -> Result<Staged, Why> {
    stage(data, writer, now, me, instance, chain, case_id, held.manifest(), held.origins(), held.files(), seats, FROM_EVIDENCE)
}

#[allow(clippy::too_many_arguments)]
pub fn hold_delivery(data: &str, writer: &str, now: u64, me: &str, instance: &str, chain: u64, case_id: &str, held: &Held) -> Result<Staged, Why> {
    stage(data, writer, now, me, instance, chain, case_id, held.manifest(), held.origins(), held.files(), None, FROM_DELIVERY)
}

pub fn after_send(tx: &str, s: Result<Staged, Why>) -> Result<Staged, Why> {
    s.or_else(|e| Err(eravon_watch::send::after_send(tx.to_string(), Err(e)).err().unwrap_or_default()))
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
        ("whyName", Out::S(s.why_name.clone())),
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

fn known<T>(r: Result<T, Why>) -> Known<T> {
    match r {
        Ok(v) => Known::Is(v),
        Err(e) => Known::No(e),
    }
}

impl eravon_casepost::outbox::Outbox for Chain<'_> {
    fn phase(&self, _owner: &str, s: &Staged) -> Known<u64> {
        known(self.w.phase(s))
    }

    fn committed(&self, _owner: &str, s: &Staged, mine: &[String]) -> Known<bool> {
        known(self.w.committed(s, mine))
    }

    fn reading(&self, _owner: &str, s: &Staged) -> Known<(Members, String)> {
        let r = match self.w.read(s) {
            Ok(Some(r)) => r,
            Ok(None) => return Known::No(why("E_MSG_NO_CASE", s.instance.clone())),
            Err(e) => return Known::No(e),
        };
        let Some(case) = eravon_casepost::letter::Case::new(s.chain, &s.instance, &s.case_id) else { return Known::No(why("E_MSG_NO_CASE", s.instance.clone())) };
        let judge = r.seats.last().map(|(j, _)| j.to_ascii_lowercase()).unwrap_or_default();
        known(reading_of(r, case).members().map(|m| (m, judge)).map_err(|r| why(r.name, r.detail)))
    }

    fn originals(&self, s: &Staged) -> Option<Vec<File>> {
        crate::seal::originals(&origins_of(&s.origins), &s.manifest_bytes).ok()
    }

    fn seal(&self, _owner: &str, s: &Staged, files: &[File], judge: &str) -> Sealed {
        crate::seal::seal_for(&s.manifest_bytes, files, (self.pick)(judge))
    }

    fn mine(&self, _owner: &str) -> Vec<String> {
        self.mine.to_vec()
    }
}

pub fn sealed_for_judge(s: &mut Staged, judge: &str, pick: &dyn Fn(&str) -> Result<Pick, Why>) -> Result<bool, (&'static str, String)> {
    let manifest = s.manifest_bytes.clone();
    eravon_casepost::outbox::sealed_for_judge(s, judge, &|x| crate::seal::originals(&origins_of(&x.origins), &x.manifest_bytes).ok(), &|files, j| crate::seal::seal_for(&manifest, files, pick(j)))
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

#[cfg(test)]
mod after_send_tests {
    #[test]
    fn a_copy_not_kept_after_the_send_names_the_transaction_and_says_not_to_send_again() {
        let e = super::after_send("0xabc", Err(("E_STORE_IO".into(), "disk full".into()))).expect_err("not kept");
        assert_eq!(e.0, "E_LOCAL_AFTER_SEND");
        assert!(e.1.contains("0xabc") && e.1.contains("E_STORE_IO") && e.1.contains("disk full") && e.1.contains("请勿重复发送"), "victim: one whose evidence is on chain and who sends it again: {}", e.1);
    }
}
