use eravon_galeed::Value;
use eravon_literals::literals as lit;

pub const DOC_RECEIPTS: &str = "eravon.receipts/1";
pub const E_RECEIPTS_FORM: &str = "E_RECEIPTS_FORM";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused(pub String);

fn no(why: impl Into<String>) -> Refused {
    Refused(why.into())
}

pub fn is_batch(text: &str) -> bool {
    text.trim().starts_with(lit::PREFIX_RECEIPTS)
}

pub fn encode(receipts: &[Vec<u8>]) -> Option<String> {
    let objs: Vec<Vec<(String, Value)>> = receipts.iter().map(|b| eravon_galeed::canon::read_open(b).and_then(|v| v.as_obj().map(<[_]>::to_vec))).collect::<Option<_>>()?;
    let first = objs.first()?;
    let base: Vec<(String, Value)> = first.iter().filter(|(k, v)| objs.iter().all(|o| o.iter().any(|(k2, v2)| k2 == k && v2 == v))).cloned().collect();
    let each: Vec<Value> = objs
        .iter()
        .map(|o| {
            let mut m: Vec<(String, Value)> = o.iter().filter(|(k, _)| !base.iter().any(|(b, _)| b == k)).cloned().collect();
            m.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
            Value::Obj(m)
        })
        .collect();
    let doc = Value::Obj(vec![("base".into(), Value::Obj(base)), ("each".into(), Value::Arr(each)), ("v".into(), Value::Str(DOC_RECEIPTS.into()))]);
    let bytes = eravon_galeed::canon::canonical(&doc).ok()?;
    Some(format!("{}{}", lit::PREFIX_RECEIPTS, eravon_terms::form::b64url_encode(&bytes)))
}

pub fn decode(text: &str) -> Result<Vec<Vec<u8>>, Refused> {
    let body = text.trim().strip_prefix(lit::PREFIX_RECEIPTS).ok_or_else(|| no("not a batch of receipts"))?;
    let bytes = eravon_terms::form::b64url_decode(body).ok_or_else(|| no("the batch is not base64url"))?;
    let v = eravon_galeed::canon::read_open(&bytes).ok_or_else(|| no("the batch is not JSON"))?;
    if v.get("v").and_then(Value::as_str) != Some(DOC_RECEIPTS) || v.as_obj().map(<[_]>::len) != Some(3) {
        return Err(no("the batch is not eravon.receipts/1"));
    }
    let base = v.get("base").and_then(Value::as_obj).ok_or_else(|| no("the batch has no base"))?;
    let each = v.get("each").and_then(Value::as_arr).ok_or_else(|| no("the batch has no orders"))?;
    if each.is_empty() || each.len() as u64 > lit::COUNT_MAX {
        return Err(no(format!("a batch holds 1 to {} orders", lit::COUNT_MAX)));
    }
    each.iter()
        .map(|e| {
            let own = e.as_obj().ok_or_else(|| no("an order of the batch is not an object"))?;
            if own.iter().any(|(k, _)| base.iter().any(|(b, _)| b == k)) {
                return Err(no("an order repeats a member of the base"));
            }
            let mut m: Vec<(String, Value)> = base.iter().chain(own.iter()).cloned().collect();
            m.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
            eravon_galeed::canon::canonical(&Value::Obj(m)).map_err(|t| no(format!("an order cannot be written back: {}", t.name())))
        })
        .collect()
}

pub fn singles(text: &str) -> Result<Vec<String>, Refused> {
    Ok(decode(text)?.iter().map(|b| eravon_link::transport::encode_receipt(b)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn receipt(open_by: u64, sig: &str) -> Vec<u8> {
        let t = format!(r#"{{"buyerKey":"0x00000000000000000000000000000000000000b1","buyerPayout":"0x00000000000000000000000000000000000000b2","candidate":0,"openBy":{open_by},"prev":"0x0000000000000000000000000000000000000000","sig":"{sig}","termsHash":"0x{}","v":"eravon.receipt/1"}}"#, "11".repeat(32));
        eravon_galeed::canon::canonical(&eravon_galeed::canon::read_open(t.as_bytes()).expect("json")).expect("canonical")
    }

    #[test]
    fn a_batch_writes_what_the_orders_share_once_and_each_order_reads_back_byte_for_byte() {
        let all: Vec<Vec<u8>> = (0..10).map(|i| receipt(1_800_000_000 + i, &format!("0x{}", format!("{i:02x}").repeat(65)))).collect();
        let text = encode(&all).expect("a batch");
        assert!(is_batch(&text));
        assert_eq!(decode(&text).expect("reads back"), all, "victim: a seller whose pasted batch opens orders that differ from the receipts signed");
        let one_by_one: usize = all.iter().map(|b| eravon_link::transport::encode_receipt(b).len()).sum();
        assert!(text.len() * 2 < one_by_one, "the batch is shorter than the receipts one after another: {} against {one_by_one}", text.len());
        assert!(decode("eravon-receipts:@@").is_err());
        assert!(!is_batch(&eravon_link::transport::encode_receipt(&all[0])));
    }
}
