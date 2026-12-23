use eravon_casepost::host::{Keys, Said, Shelf, Store};
pub use eravon_casepost::post::SELF_ID;
use eravon_store::record::Kind;
use eravon_store::seam::Box_;

pub const FACTS: &str = "facts-";

pub const WORDS_GOING: &str = "words-on-their-way";

pub fn is_this_devices_own(post: &str) -> bool {
    post == SELF_ID || post == WORDS_GOING || post.starts_with(FACTS)
}

fn sf(e: eravon_store::fault::Fault) -> Said {
    (e.name().to_string(), e.detail())
}

fn place(shelf: Shelf) -> (Box_, Kind) {
    match shelf {
        Shelf::Post => (Box_::Cases, Kind::CasePost),
        Shelf::Outbox => (Box_::Orders, Kind::EvidenceOutbox),
    }
}

pub struct Kept<'a> {
    pub data: &'a str,
    pub writer: &'a str,
    pub now: u64,
}

impl Store for Kept<'_> {
    fn fields(&self, owner: &str, shelf: Shelf, name: &str) -> Result<Option<Vec<(String, String)>>, Said> {
        let st = eravon_vault::store::open_read(self.data).map_err(sf)?;
        match st.get(owner, place(shelf).0, name) {
            Ok(r) if r.kind == place(shelf).1 => Ok(Some(r.fields)),
            Ok(_) | Err(eravon_store::fault::Fault::Missing(_)) => Ok(None),
            Err(e) => Err(sf(e)),
        }
    }

    fn part(&self, owner: &str, shelf: Shelf, name: &str, part: &str) -> Result<Option<Vec<u8>>, Said> {
        let st = eravon_vault::store::open_read(self.data).map_err(sf)?;
        match st.part(owner, place(shelf).0, name, part) {
            Ok(b) => Ok(Some(b)),
            Err(eravon_store::fault::Fault::Missing(_)) => Ok(None),
            Err(e) => Err(sf(e)),
        }
    }

    fn put(&self, owner: &str, shelf: Shelf, name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), Said> {
        let st = eravon_vault::store::open_write(self.data, self.writer, self.now).map_err(sf)?;
        st.put(owner, place(shelf).1, name, fields, parts, self.now).map(|_| ()).map_err(sf)
    }

    fn names(&self, owner: &str, shelf: Shelf) -> Result<Vec<String>, Said> {
        let st = eravon_vault::store::open_read(self.data).map_err(sf)?;
        match st.list(owner, place(shelf).0) {
            Ok(rows) => Ok(rows.into_iter().filter(|r| r.kind == place(shelf).1).map(|r| r.id).collect()),
            Err(eravon_store::fault::Fault::Missing(_)) => Ok(Vec::new()),
            Err(e) => Err(sf(e)),
        }
    }

    fn delete(&self, owner: &str, shelf: Shelf, name: &str) -> Result<(), Said> {
        let st = eravon_vault::store::open_write(self.data, self.writer, self.now).map_err(sf)?;
        st.delete(owner, place(shelf).1, name).map_err(sf)
    }
}

pub struct Keyed<'a>(pub Option<&'a eravon_vault::session::Session>);

fn vf(e: eravon_vault::vfault::Fault) -> Said {
    (e.name().to_string(), e.detail())
}

impl Keys for Keyed<'_> {
    fn address(&self, owner: &str) -> Result<String, Said> {
        Ok(owner.to_ascii_lowercase())
    }

    fn derive(&self, owner: &str, info: &str) -> Result<[u8; 32], Said> {
        self.0.ok_or_else(|| ("E_VAULT_LOCKED".to_string(), "the vault is locked".to_string()))?.derive_for(owner, info).map_err(vf)
    }

    fn sign(&self, owner: &str, text: &str) -> Result<[u8; 65], Said> {
        self.0.ok_or_else(|| ("E_VAULT_LOCKED".to_string(), "the vault is locked".to_string()))?.sign_text_for(owner, text).map_err(vf)
    }
}
