use crate::event::Event;
use crate::hexs;
use crate::json::{self, Value};
use crate::key;
use crate::letter::{self, Type};
use crate::refuse::{self, Refusal, R};

pub const BLOCK_OPEN: &str = "<script type=\"application/json\" id=\"casepost-evidence\">";
pub const BLOCK_CLOSE: &str = "</script>";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub address: String,
    pub role: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Params {
    pub zone_minutes: i32,
    pub made: u64,
    pub line: String,
    pub by: String,
    pub people: Vec<Person>,
    pub words: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paper {
    pub params: Params,
    pub letters: Vec<Event>,
    pub bindings: Vec<Event>,
}

fn params_value(p: &Params) -> Value {
    Value::Obj(vec![
        ("zone".into(), Value::Num(p.zone_minutes.to_string())),
        ("made".into(), Value::n(p.made)),
        ("line".into(), Value::s(&p.line)),
        ("by".into(), Value::s(&p.by)),
        ("people".into(), Value::Arr(p.people.iter().map(|x| Value::Obj(vec![("address".into(), Value::s(&x.address)), ("role".into(), Value::s(&x.role)), ("label".into(), Value::s(&x.label))])).collect())),
        ("words".into(), Value::Obj(p.words.iter().map(|(k, v)| (k.clone(), Value::s(v))).collect())),
    ])
}

fn params_of(v: &Value) -> Option<Params> {
    if v.obj()?.len() != 6 {
        return None;
    }
    let zone: i32 = match v.member("zone")? {
        Value::Num(n) => n.parse().ok().filter(|z: &i32| z.abs() <= 14 * 60)?,
        _ => return None,
    };
    let people = v.member("people")?.arr()?.iter().map(|x| Some(Person { address: x.member("address")?.str()?.into(), role: x.member("role")?.str()?.into(), label: x.member("label")?.str()?.into() })).collect::<Option<Vec<_>>>()?;
    let words = v.member("words")?.obj()?.iter().map(|(k, x)| Some((k.clone(), x.str()?.to_string()))).collect::<Option<Vec<_>>>()?;
    Some(Params { zone_minutes: zone, made: v.member("made")?.u64()?, line: v.member("line")?.str()?.into(), by: v.member("by")?.str()?.into(), people, words })
}

fn block_text(p: &Paper) -> String {
    let v = Value::Obj(vec![
        ("v".into(), Value::s(crate::PROTOCOL)),
        ("params".into(), params_value(&p.params)),
        ("letters".into(), Value::Arr(p.letters.iter().map(Event::value).collect())),
        ("bindings".into(), Value::Arr(p.bindings.iter().map(Event::value).collect())),
    ]);
    let mut out = String::new();
    for c in json::wire(&v).chars() {
        match c {
            '<' => out.push_str("\\u003c"),
            '>' => out.push_str("\\u003e"),
            '&' => out.push_str("\\u0026"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

pub fn civil(t: i64) -> (i64, u32, u32, u32, u32) {
    let days = t.div_euclid(86_400);
    let secs = t.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, (secs / 3600) as u32, ((secs % 3600) / 60) as u32)
}

fn when(t: u64, zone: i32) -> String {
    let (y, m, d, h, mi) = civil(t as i64 + i64::from(zone) * 60);
    let sign = if zone < 0 { '-' } else { '+' };
    format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02} UTC{sign}{:02}:{:02}", zone.abs() / 60, zone.abs() % 60)
}

const STYLE: &str = "body{margin:0;font:15px/1.5 -apple-system,'Segoe UI','PingFang SC','Noto Sans CJK SC',sans-serif;color:#1d1d1f;background:#f5f5f7}main{max-width:720px;margin:0 auto;padding:32px 20px}h1{font-size:20px;margin:0 0 4px}.meta{color:#6e6e73;font-size:13px;margin-bottom:24px}.row{margin:12px 0}.who{font-size:12px;color:#6e6e73;margin-bottom:2px}.say{display:inline-block;background:#fff;border-radius:14px;padding:8px 12px;white-space:pre-wrap;word-break:break-word;max-width:88%}.file{font-family:ui-monospace,Menlo,monospace;font-size:12px;color:#6e6e73;word-break:break-all}.foot{margin-top:28px;font-size:12px;color:#6e6e73}@media (prefers-color-scheme:dark){body{color:#f5f5f7;background:#1c1c1e}.say{background:#2c2c2e}}@media print{body{background:#fff}.say{border:1px solid #d2d2d7}}";

pub fn render(p: &Paper) -> R<String> {
    let word = |k: &str| p.params.words.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).unwrap_or_default();
    let mut rows = String::new();
    let mut letters = p.letters.clone();
    letters.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.id.cmp(&b.id)));
    for e in &letters {
        let l = letter::read(e).ok_or_else(|| Refusal::new(refuse::TRANSCRIPT, format!("{} is not a letter", e.id_hex())))?;
        if !matches!(l.kind, Type::Note | Type::File) {
            return Err(Refusal::new(refuse::TRANSCRIPT, format!("{} is a {} and not a message or a file", e.id_hex(), l.kind.word())));
        }
        let binding = p.bindings.iter().filter_map(key::read).find(|b| b.key == e.pubkey);
        let who = binding.as_ref().and_then(|b| p.params.people.iter().find(|x| x.address == b.address));
        let name = who.map(|w| if w.label.is_empty() { w.role.clone() } else { format!("{} · {}", w.role, w.label) }).unwrap_or_else(|| binding.map(|b| b.address).unwrap_or_default());
        rows.push_str(&format!("<div class=\"row\" data-id=\"{}\"><div class=\"who\">{} · {}</div>", e.id_hex(), esc(&name), esc(&when(e.created_at, p.params.zone_minutes))));
        if !e.content.is_empty() {
            rows.push_str(&format!("<div class=\"say\">{}</div>", esc(&e.content)));
        }
        for b in &l.blobs {
            rows.push_str(&format!("<div class=\"file\">{} · {} {} · {} {}</div>", esc(&b.name), b.bytes.saturating_sub(16), esc(&word("bytes")), esc(&word("sha256")), hexs::lower(&b.ox)));
        }
        rows.push_str("</div>");
    }
    let people: Vec<String> = p.params.people.iter().map(|x| format!("{} {}", esc(&x.role), esc(&x.address))).collect();
    Ok(format!(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{title}</title><style>{STYLE}</style></head><body><main><h1>{title}</h1><div class=\"meta\">{line} · {people}<br>{made} {at}</div>{rows}<div class=\"foot\">{foot}</div></main>{BLOCK_OPEN}{block}{BLOCK_CLOSE}</body></html>",
        title = esc(&word("title")),
        line = esc(&word("line")),
        people = people.join(" · "),
        made = esc(&word("made")),
        at = esc(&when(p.params.made, p.params.zone_minutes)),
        foot = esc(&word("foot")),
        block = block_text(p),
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Members {
    Checked,
    Unchecked,
}

pub fn read(html: &str) -> R<Paper> {
    let bad = |w: &str| Refusal::new(refuse::TRANSCRIPT, w.to_string());
    let at = html.find(BLOCK_OPEN).ok_or_else(|| bad("no embedded block"))? + BLOCK_OPEN.len();
    if html[at..].contains(BLOCK_OPEN) || html[..at - BLOCK_OPEN.len()].contains("<script") {
        return Err(bad("more than one script"));
    }
    let end = html[at..].find(BLOCK_CLOSE).ok_or_else(|| bad("the block is not closed"))? + at;
    let v = json::parse(html[at..end].as_bytes()).ok_or_else(|| bad("the block is not JSON"))?;
    if v.obj().map(<[_]>::len) != Some(4) || v.member("v").and_then(Value::str) != Some(crate::PROTOCOL) {
        return Err(bad("the block is not a case post transcript"));
    }
    let events = |k: &str| v.member(k).and_then(Value::arr).map(|a| a.iter().map(Event::of).collect::<Option<Vec<_>>>()).ok_or_else(|| bad(k))?.ok_or_else(|| bad(k));
    Ok(Paper { params: v.member("params").and_then(params_of).ok_or_else(|| bad("params"))?, letters: events("letters")?, bindings: events("bindings")? })
}

pub fn verify(html: &str, members: Option<&[String]>) -> R<(Paper, Members)> {
    let p = read(html)?;
    for e in &p.letters {
        if !e.verify() {
            return Err(Refusal::new(refuse::TRANSCRIPT_SIGNED, format!("{} does not verify", e.id_hex())));
        }
    }
    let bindings: Vec<key::Binding> = p.bindings.iter().filter_map(key::read).collect();
    if bindings.len() != p.bindings.len() {
        return Err(Refusal::new(refuse::TRANSCRIPT_SIGNED, "a binding does not stand"));
    }
    for e in &p.letters {
        let Some(b) = bindings.iter().find(|b| b.key == e.pubkey) else { return Err(Refusal::new(refuse::TRANSCRIPT_SIGNED, format!("no binding for the key of {}", e.id_hex()))) };
        if let Some(m) = members
            && !m.iter().any(|x| x.eq_ignore_ascii_case(&b.address))
        {
            return Err(Refusal::new(refuse::TRANSCRIPT_MEMBER, format!("{} is not a member of the case", b.address)));
        }
    }
    if render(&p)? != html {
        return Err(Refusal::new(refuse::TRANSCRIPT_CHANGED, "the file is not the one its embedded originals make"));
    }
    Ok((p, if members.is_some() { Members::Checked } else { Members::Unchecked }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::letter::{Case, Draft, Line};

    fn paper(text: &str) -> Paper {
        let id = crate::testkeys::Raw([0x31u8; 32]);
        let me = crate::book::Me::of(&id, "").unwrap();
        let case = Case::new(1, "0x00000000000000000000000000000000000000aa", "0x1").unwrap();
        let mut d = Draft::new(&case, &Line::Group, Type::Note);
        d.content = text.into();
        let l = d.sign(&me.comm, 1_765_000_000).unwrap();
        Paper {
            params: Params {
                zone_minutes: 480,
                made: 1_765_000_100,
                line: "group".into(),
                by: me.address.clone(),
                people: vec![Person { address: me.address.clone(), role: "买家".into(), label: String::new() }],
                words: vec![("title".into(), "证据".into()), ("bytes".into(), "字节".into()), ("sha256".into(), "SHA-256".into())],
            },
            letters: vec![l],
            bindings: vec![crate::book::binding(&id, "", &me, true, 1_765_000_000).unwrap()],
        }
    }

    #[test]
    fn a_transcript_verifies_and_one_changed_character_is_refused() {
        let html = render(&paper("请看合同第 3 条")).unwrap();
        let (_, m) = verify(&html, None).unwrap();
        assert_eq!(m, Members::Unchecked, "no members given: the member test is not reported as passed");
        let changed = html.replacen("第 3 条", "第 4 条", 1);
        assert_eq!(verify(&changed, None).unwrap_err().name, refuse::TRANSCRIPT_CHANGED, "victim: a judge shown edited words");
        assert_eq!(verify(&html, Some(&["0x00000000000000000000000000000000000000ff".to_string()])).unwrap_err().name, refuse::TRANSCRIPT_MEMBER);
    }

    #[test]
    fn a_script_in_a_message_cannot_leave_the_data_block() {
        let html = render(&paper("</script><script>alert(1)</script> & <b>")).unwrap();
        assert_eq!(html.matches("<script").count(), 1, "victim: whoever opens the transcript");
        assert_eq!(html.matches("</script>").count(), 1);
        let block = &html[html.find(BLOCK_OPEN).unwrap() + BLOCK_OPEN.len()..html.rfind(BLOCK_CLOSE).unwrap()];
        assert!(!block.contains('<') && !block.contains('>') && !block.contains('&'));
        assert!(!html.contains("http") && !html.contains("src=") && !html.contains("@import"), "nothing is fetched from outside");
        assert!(verify(&html, None).is_ok());
    }

    #[test]
    fn the_civil_clock_matches_known_dates() {
        assert_eq!(civil(0), (1970, 1, 1, 0, 0));
        assert_eq!(civil(951_782_400), (2000, 2, 29, 0, 0));
        assert_eq!(civil(1_765_000_000), (2025, 12, 6, 5, 46));
    }
}
