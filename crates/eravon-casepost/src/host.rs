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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact<T> {
    pub value: T,
    pub block: u64,
    pub read: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Known<T> {
    Is(T),
    NotYet,
    No(Said),
}

pub const UNREAD: &str = "E_MSG_CHAIN_UNREAD";

pub fn settled(s: &Said) -> bool {
    s.0 != UNREAD
}

impl<T> Known<T> {
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Known<U> {
        match self {
            Known::Is(v) => Known::Is(f(v)),
            Known::NotYet => Known::NotYet,
            Known::No(s) => Known::No(s),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Want {
    Case(Case),
    Current(u64),
}

pub trait Host: Store + Keys {
    fn set(&self) -> Option<Set>;
    fn facts(&self, owner: &str, case: &Case, since: u64) -> Known<Fact<Members>>;
    fn current(&self, owner: &str, chain: u64, since: u64) -> Known<Fact<String>>;
    fn ask(&self, owner: &str, want: &Want);
    fn locals(&self) -> Vec<(String, String)>;
    fn title(&self, case: &Case) -> String;
    fn now(&self) -> u64;
    fn stamp(&self) -> u64;
}

pub type Job = Box<dyn FnOnce() -> crate::post::Landing + Send>;

pub trait Fan {
    fn all(&self, jobs: Vec<Job>, each: &mut dyn FnMut(crate::post::Landing));
}

pub struct InTurn;

impl Fan for InTurn {
    fn all(&self, jobs: Vec<Job>, each: &mut dyn FnMut(crate::post::Landing)) {
        for j in jobs {
            each(j());
        }
    }
}
