use crate::event::{self, Event};
use crate::hexs;
use crate::json::{self, Value};
use crate::nip44;
use crate::refuse::{self, Refusal, R};

fn one_time() -> R<[u8; 32]> {
    loop {
        let mut k = [0u8; 32];
        refuse::random(&mut k)?;
        if eravon::cryptox::in_range(&k) {
            return Ok(k);
        }
    }
}

pub fn inner(letter: &Event, keys: &[[u8; 32]]) -> String {
    json::wire(&Value::Obj(vec![("letter".into(), letter.value()), ("keys".into(), Value::Arr(keys.iter().map(|k| Value::Str(hexs::lower(k))).collect()))]))
}

pub fn wrap(letter: &Event, keys: &[[u8; 32]], to: &[u8; 32], now: u64) -> R<Event> {
    let plain = inner(letter, keys);
    if plain.len() > crate::TEXT_MAX {
        return Err(Refusal::new(refuse::TOO_LONG, format!("{} bytes; one message holds {}", plain.len(), crate::TEXT_MAX)));
    }
    let sk = one_time()?;
    let ck = nip44::conversation_key(&sk, to)?;
    let content = nip44::encrypt(&ck, plain.as_bytes())?;
    let mut back = [0u8; 4];
    refuse::random(&mut back)?;
    let at = now.saturating_sub(u64::from(u32::from_be_bytes(back)) % (crate::BACKDATE_MAX + 1));
    let e = event::sign(&sk, at, crate::KIND_WRAP, vec![vec!["p".into(), hexs::lower(to)]], content)?;
    if e.wire().len() + 16 > crate::MESSAGE_MAX {
        return Err(Refusal::new(refuse::TOO_LONG, "the sealed message passes the relay bound"));
    }
    Ok(e)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Opened {
    pub letter: Event,
    pub keys: Vec<[u8; 32]>,
}

pub fn open(e: &Event, sk: &[u8; 32]) -> Option<Opened> {
    if e.kind != crate::KIND_WRAP || !e.verify() {
        return None;
    }
    let ck = nip44::conversation_key(sk, &e.pubkey).ok()?;
    let plain = nip44::decrypt(&ck, &e.content)?;
    let v = json::parse(&plain)?;
    if v.obj()?.len() != 2 {
        return None;
    }
    let letter = Event::of(v.member("letter")?)?;
    let keys = v.member("keys")?.arr()?.iter().map(|k| hexs::fixed::<32>(k.str()?)).collect::<Option<Vec<_>>>()?;
    Some(Opened { letter, keys })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wrap_opens_for_its_recipient_only_and_each_wrap_has_its_own_key() {
        let author = [3u8; 32];
        let letter = event::sign(&author, 1000, crate::KIND_LETTER, vec![], "x".into()).unwrap();
        let (a, b) = ([4u8; 32], [5u8; 32]);
        let (pa, pb) = (event::xonly(&a).unwrap(), event::xonly(&b).unwrap());
        let wa = wrap(&letter, &[[1; 32]], &pa, 10_000_000).unwrap();
        let wb = wrap(&letter, &[[1; 32]], &pb, 10_000_000).unwrap();
        assert_ne!(wa.pubkey, wb.pubkey, "victim: recipients linked by one shared signing key");
        assert!(wa.created_at <= 10_000_000 && wa.created_at >= 10_000_000 - crate::BACKDATE_MAX);
        let got = open(&wa, &a).unwrap();
        assert_eq!(got.letter, letter);
        assert_eq!(got.keys, vec![[1; 32]]);
        assert!(open(&wa, &b).is_none());
    }
}
