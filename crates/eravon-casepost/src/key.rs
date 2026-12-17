use crate::event::{self, Event};
use crate::hexs;
use crate::json::{self, Value};
use crate::refuse::{self, Refusal, R};

pub fn checked(k: [u8; 32]) -> R<[u8; 32]> {
    if !eravon::cryptox::in_range(&k) {
        return Err(Refusal::new(refuse::KEY, "the derived key is zero or not below the order of the curve"));
    }
    Ok(k)
}

pub fn statement(address: &str, key: &[u8; 32]) -> String {
    format!("{}\naddress:{}\nkey:{}", crate::BINDING_HEAD, address, hexs::lower(key))
}

fn personal_digest(text: &str) -> [u8; 32] {
    let mut b = format!("\x19Ethereum Signed Message:\n{}", text.len()).into_bytes();
    b.extend_from_slice(text.as_bytes());
    eravon::cryptox::keccak256(&b)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub address: String,
    pub key: [u8; 32],
    pub open: bool,
    pub created_at: u64,
    pub id: [u8; 32],
}

pub fn signed(address: &str, comm: &[u8; 32], sig: &[u8; 65], open: bool, now: u64) -> R<Event> {
    if !hexs::is_address(address) || !matches!(sig[64], 27 | 28) {
        return Err(Refusal::new(refuse::KEY, "the statement's signature or address is not in its form"));
    }
    let content = Value::Obj(vec![
        ("v".into(), Value::s(crate::PROTOCOL)),
        ("address".into(), Value::s(address)),
        ("key".into(), Value::Str(hexs::lower(&event::xonly(comm)?))),
        ("sig".into(), Value::Str(hexs::prefixed(sig))),
        ("open".into(), Value::Bool(open)),
    ]);
    event::sign(comm, now, crate::KIND_BINDING, vec![vec!["d".into(), address.to_string()]], json::wire(&content))
}

pub fn read(e: &Event) -> Option<Binding> {
    if e.kind != crate::KIND_BINDING || !e.verify() {
        return None;
    }
    let d = e.tag("d");
    let [d] = d.as_slice() else { return None };
    let address = d.get(1).filter(|a| d.len() == 2 && hexs::is_address(a))?.clone();
    let c = json::parse(e.content.as_bytes())?;
    let m = c.obj()?;
    if m.len() != 5 {
        return None;
    }
    if c.member("v")?.str()? != crate::PROTOCOL || c.member("address")?.str()? != address {
        return None;
    }
    let key = c.member("key")?.str()?;
    if !hexs::is_word(key) || key != e.pubkey_hex() {
        return None;
    }
    let open = c.member("open")?.bool()?;
    let sig = hexs::read_lower(c.member("sig")?.str()?.strip_prefix("0x")?)?;
    if sig.len() != 65 || !matches!(sig[64], 27 | 28) {
        return None;
    }
    let r: [u8; 32] = sig[..32].try_into().ok()?;
    let s: [u8; 32] = sig[32..64].try_into().ok()?;
    let got = eravon::cryptox::recover_address(&personal_digest(&statement(&address, &e.pubkey)), &r, &s, sig[64] - 27)?;
    (hexs::prefixed(&got) == address).then(|| Binding { address, key: e.pubkey, open, created_at: e.created_at, id: e.id })
}

pub fn newest(found: &[Binding], address: &str) -> Result<Option<Binding>, Refusal> {
    let mine: Vec<&Binding> = found.iter().filter(|b| b.address == address).collect();
    let Some(first) = mine.first() else { return Ok(None) };
    if mine.iter().any(|b| b.key != first.key) {
        return Err(Refusal::new(refuse::CONFLICT, format!("two standing bindings with different keys for {address}")));
    }
    Ok(mine.into_iter().max_by(|a, b| a.created_at.cmp(&b.created_at).then(b.id.cmp(&a.id))).cloned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkeys::Raw;

    const ID: Raw = Raw([0x11; 32]);

    fn bind(r: &Raw, open: bool, now: u64) -> Event {
        let me = crate::book::Me::of(r, "").unwrap();
        crate::book::binding(r, "", &me, open, now).unwrap()
    }

    #[test]
    fn the_key_and_the_binding_come_out_byte_for_byte_as_before_and_the_statement_is_138_bytes() {
        let me = crate::book::Me::of(&ID, "").unwrap();
        assert_eq!(hexs::lower(&me.comm), "110f1df9bb85b74cebc6b2a3d34259192beb444f7f2c9793ef35aefa46cf44bc", "victim: a member whose messaging key changes when the identity key moves behind the host's door");
        assert_eq!(hexs::lower(&me.key), "ce9328d61bb442077bef587338ee375ec4decbf754f65a51c2c0d31ded2521da");
        assert_eq!(me.address, "0x19e7e376e7c213b7e7e7e46cc70a5dd086daff2a");
        assert_eq!(statement(&me.address, &me.key).len(), 138);
        let e = bind(&ID, true, 100);
        assert!(e.content.contains("\"sig\":\"0x0d4af7002efa8d271694d4b8c9bb845648e5fa3ca0d8d5efe7d7ee1e9814f78a6c251882131d7a299a511ccbbc50435121d613308c0627bf233074db84a661f91b\""), "an old binding still stands as written: {}", e.content);
        assert!(read(&e).is_some());
        assert!(checked([0u8; 32]).is_err(), "a zero key is refused by name");
    }

    #[test]
    fn a_binding_stands_and_each_broken_form_does_not() {
        let e = bind(&ID, true, 100);
        let b = read(&e).expect("stands");
        assert_eq!(b.address, crate::book::Me::of(&ID, "").unwrap().address);
        assert!(b.open);
        let other_raw = Raw([0x22; 32]);
        let other = bind(&other_raw, true, 100);
        let other_comm = crate::book::Me::of(&other_raw, "").unwrap().comm;
        let mut forged = other.clone();
        forged.tags = vec![vec!["d".into(), b.address.clone()]];
        let resigned = event::sign(&other_comm, 100, crate::KIND_BINDING, forged.tags.clone(), forged.content.clone()).unwrap();
        assert!(read(&resigned).is_none(), "victim: a member whose address another key claims");
        let comm = crate::book::Me::of(&ID, "").unwrap().comm;
        let upper = event::sign(&comm, 100, crate::KIND_BINDING, vec![vec!["d".into(), b.address.to_uppercase().replace("0X", "0x")]], e.content.clone()).unwrap();
        assert!(read(&upper).is_none());
        let extra = e.content.replace("\"open\":true", "\"open\":true,\"x\":1");
        let six = event::sign(&comm, 100, crate::KIND_BINDING, e.tags.clone(), extra).unwrap();
        assert!(read(&six).is_none(), "exactly five members");
    }

    #[test]
    fn the_newest_binding_wins_and_two_keys_for_one_address_are_a_conflict() {
        let a = |at, id: u8, key: u8, open| Binding { address: "0xaa".into(), key: [key; 32], open, created_at: at, id: [id; 32] };
        assert_eq!(newest(&[a(5, 1, 1, true), a(9, 2, 1, false)], "0xaa").unwrap().unwrap().open, false, "victim: one who closed and is shown open by a stale copy");
        assert_eq!(newest(&[a(9, 3, 1, true), a(9, 2, 1, false)], "0xaa").unwrap().unwrap().id, [2; 32], "same time: the smaller id");
        assert_eq!(newest(&[a(5, 1, 1, true), a(6, 2, 2, true)], "0xaa").unwrap_err().name, refuse::CONFLICT);
        assert_eq!(newest(&[], "0xaa").unwrap(), None);
    }
}
