use crate::letter::Case;
use crate::member::Members;

pub type Said = (String, String);

pub fn said(r: crate::Refusal) -> Said {
    (r.name.to_string(), r.detail)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    Post,
    Outbox,
}

pub trait Store {
    fn fields(&self, owner: &str, shelf: Shelf, name: &str) -> Result<Option<Vec<(String, String)>>, Said>;
    fn part(&self, owner: &str, shelf: Shelf, name: &str, part: &str) -> Result<Option<Vec<u8>>, Said>;
    fn put(&self, owner: &str, shelf: Shelf, name: &str, fields: &[(String, String)], parts: &[(String, Vec<u8>)]) -> Result<(), Said>;
    fn names(&self, owner: &str, shelf: Shelf) -> Result<Vec<String>, Said>;
    fn delete(&self, owner: &str, shelf: Shelf, name: &str) -> Result<(), Said>;
}

pub trait Keys {
    fn address(&self, owner: &str) -> Result<String, Said>;
    fn derive(&self, owner: &str, info: &str) -> Result<[u8; 32], Said>;
    fn sign(&self, owner: &str, text: &str) -> Result<[u8; 65], Said>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Set {
    pub on: bool,
    pub inbox: Vec<String>,
    pub files: Vec<String>,
}

pub trait Host: Store + Keys {
    fn set(&self) -> Option<Set>;
    fn members(&self, owner: &str, case: &Case) -> Result<Members, Said>;
    fn current(&self, owner: &str, chain: u64) -> Result<String, Said>;
    fn locals(&self) -> Vec<(String, String)>;
    fn title(&self, case: &Case) -> String;
    fn now(&self) -> u64;
}
