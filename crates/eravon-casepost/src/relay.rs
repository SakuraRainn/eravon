use crate::event::{self, Event};
use crate::json::{self, Value};
use crate::refuse::{self, Refusal, R};
use crate::ws::{self, Client, Stop};
use std::time::{Duration, Instant};

pub const OPEN_WITHIN: Duration = Duration::from_secs(10);
pub const ANSWER_WITHIN: Duration = Duration::from_secs(10);

pub struct Relay {
    pub url: String,
    client: Client<eravon_net::Line>,
    challenge: Option<String>,
    authed: Vec<[u8; 32]>,
    pub refused_keys: Vec<[u8; 32]>,
    sub: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Event(String, Event),
    Ok(String, bool, String),
    Eose(String),
    Closed(String, String),
    Notice(String),
    Auth(String),
}

pub fn said(text: &str) -> Option<Said> {
    let v = json::parse(text.as_bytes())?;
    let a = v.arr()?;
    let s = |i: usize| a.get(i).and_then(Value::str).map(str::to_string);
    Some(match a.first()?.str()? {
        "EVENT" => Said::Event(s(1)?, Event::of(a.get(2)?)?),
        "OK" => Said::Ok(s(1)?, a.get(2)?.bool()?, s(3).unwrap_or_default()),
        "EOSE" => Said::Eose(s(1)?),
        "CLOSED" => Said::Closed(s(1)?, s(2).unwrap_or_default()),
        "NOTICE" => Said::Notice(s(1).unwrap_or_default()),
        "AUTH" => Said::Auth(s(1)?),
        _ => return None,
    })
}

fn down(url: &str, why: impl std::fmt::Display) -> Refusal {
    Refusal::new(refuse::RELAY_DOWN, format!("{url}: {why}"))
}

fn closed_or(url: &str, s: Stop) -> Refusal {
    match s {
        Stop::Closed => down(url, "the program is closing"),
        Stop::Broke(w) => down(url, w),
    }
}

pub fn closing(r: &Refusal) -> bool {
    r.name == refuse::RELAY_DOWN && r.detail.ends_with("the program is closing")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Put {
    Taken,
    Refused(String),
}

impl Relay {
    pub fn open(url: &str) -> R<Relay> {
        if crate::halt::on() {
            return Err(down(url, "the program is locking"));
        }
        let t = crate::file::ws_target(url)?;
        let limits = eravon_net::Limits { deadline: OPEN_WITHIN, max_answer: ws::MESSAGE_LIMIT };
        let line = eravon_net::line(&t, &limits).map_err(|f| match f {
            eravon_net::Fail::Closed => down(url, "the program is closing"),
            f => down(url, format!("{f:?}")),
        })?;
        let client = ws::handshake(line, &t.authority(), &t.path, OPEN_WITHIN).map_err(|w| down(url, w))?;
        Ok(Relay { url: url.to_string(), client, challenge: None, authed: Vec::new(), refused_keys: Vec::new(), sub: 0 })
    }

    fn send(&mut self, v: &Value) -> R<()> {
        let text = json::wire(v);
        if text.len() > crate::MESSAGE_MAX {
            return Err(Refusal::new(refuse::TOO_LONG, format!("{} bytes pass the relay bound of {}", text.len(), crate::MESSAGE_MAX)));
        }
        self.client.send_text(&text).map_err(|w| down(&self.url, w))
    }

    fn hear(&mut self, wait: Duration) -> R<Option<Said>> {
        match self.client.recv(wait) {
            Ok(Some(t)) => {
                let s = said(&t);
                if let Some(Said::Auth(c)) = &s {
                    self.challenge = Some(c.clone());
                    self.authed.clear();
                }
                Ok(s)
            }
            Ok(None) => Ok(None),
            Err(s) => Err(closed_or(&self.url, s)),
        }
    }

    pub fn auth(&mut self, sk: &[u8; 32], now: u64) -> R<bool> {
        let me = event::xonly(sk)?;
        if self.authed.contains(&me) {
            return Ok(true);
        }
        let until = Instant::now() + ANSWER_WITHIN;
        while self.challenge.is_none() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(false);
            }
            self.hear(left.min(Duration::from_millis(500)))?;
        }
        let c = self.challenge.clone().unwrap_or_default();
        let e = event::sign(sk, now, crate::KIND_AUTH, vec![vec!["relay".into(), self.url.clone()], vec!["challenge".into(), c]], String::new())?;
        let id = e.id_hex();
        self.send(&Value::Arr(vec![Value::s("AUTH"), e.value()]))?;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(false);
            }
            if let Some(Said::Ok(i, ok, _)) = self.hear(left)?
                && i == id
            {
                if ok {
                    self.authed.push(me);
                } else if !self.refused_keys.contains(&me) {
                    self.refused_keys.push(me);
                }
                return Ok(ok);
            }
        }
    }

    pub fn publish(&mut self, e: &Event, auth: Option<&[u8; 32]>, now: u64) -> R<Put> {
        let mut tried_auth = false;
        loop {
            self.send(&Value::Arr(vec![Value::s("EVENT"), e.value()]))?;
            let until = Instant::now() + ANSWER_WITHIN;
            let answer = loop {
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(down(&self.url, "no OK for the event in time"));
                }
                if let Some(Said::Ok(i, ok, msg)) = self.hear(left)?
                    && i == e.id_hex()
                {
                    break (ok, msg);
                }
            };
            match answer {
                (true, _) => return Ok(Put::Taken),
                (false, m) if m.starts_with("duplicate:") => return Ok(Put::Taken),
                (false, m) if m.starts_with("auth-required:") && !tried_auth => {
                    tried_auth = true;
                    let Some(k) = auth else { return Ok(Put::Refused(m)) };
                    if !self.auth(k, now)? {
                        return Ok(Put::Refused(m));
                    }
                }
                (false, m) => return Ok(Put::Refused(m)),
            }
        }
    }

    pub fn query(&mut self, filter: Value, keys: &[[u8; 32]], now: u64, wait: Duration) -> R<(Vec<Event>, bool)> {
        let mut tried_auth = false;
        loop {
            self.sub += 1;
            let id = format!("q{}", self.sub);
            self.send(&Value::Arr(vec![Value::s("REQ"), Value::s(&id), filter.clone()]))?;
            let until = Instant::now() + wait;
            let mut got: Vec<Event> = Vec::new();
            let closed = loop {
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    let _ = self.send(&Value::Arr(vec![Value::s("CLOSE"), Value::s(&id)]));
                    return Ok((got, false));
                }
                match self.hear(left)? {
                    Some(Said::Event(s, e)) if s == id => {
                        if got.len() < 5000 {
                            got.push(e);
                        }
                    }
                    Some(Said::Eose(s)) if s == id => {
                        let _ = self.send(&Value::Arr(vec![Value::s("CLOSE"), Value::s(&id)]));
                        return Ok((got, true));
                    }
                    Some(Said::Closed(s, why)) if s == id => break why,
                    _ => {}
                }
            };
            if closed.starts_with("auth-required:") && !tried_auth && !keys.is_empty() {
                tried_auth = true;
                let mut any = false;
                for k in keys {
                    any |= self.auth(k, now)?;
                }
                if any {
                    continue;
                }
            }
            if closed.starts_with("restricted:") || closed.starts_with("auth-required:") {
                return Err(Refusal::new(refuse::AUTH_REFUSED, format!("{}: {closed}", self.url)));
            }
            return Err(Refusal::new(refuse::RELAY_REFUSED, format!("{}: {closed}", self.url)));
        }
    }

    pub fn close(self) {
        self.client.close();
    }
}

pub fn filter(kinds: &[u32], authors: &[String], tags: &[(&str, Vec<String>)], since: Option<u64>) -> Value {
    let mut m = vec![("kinds".to_string(), Value::Arr(kinds.iter().map(|k| Value::n(u64::from(*k))).collect()))];
    if !authors.is_empty() {
        m.push(("authors".into(), Value::Arr(authors.iter().map(|a| Value::s(a)).collect())));
    }
    for (t, vals) in tags {
        m.push((format!("#{t}"), Value::Arr(vals.iter().map(|x| Value::s(x)).collect())));
    }
    if let Some(s) = since {
        m.push(("since".into(), Value::n(s)));
    }
    Value::Obj(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_messages_read_by_their_leading_members_and_extra_members_are_kept_out() {
        assert_eq!(said(r#"["OK","ab",false,"rate-limited: slow down","1500"]"#), Some(Said::Ok("ab".into(), false, "rate-limited: slow down".into())));
        assert_eq!(said(r#"["EOSE","q1"]"#), Some(Said::Eose("q1".into())));
        assert_eq!(said(r#"["CLOSED","q1","auth-required: sign in"]"#), Some(Said::Closed("q1".into(), "auth-required: sign in".into())));
        assert_eq!(said(r#"["AUTH","c1"]"#), Some(Said::Auth("c1".into())));
        assert_eq!(said(r#"["WHAT"]"#), None);
        assert_eq!(said("not json"), None);
    }

    #[test]
    fn a_filter_lists_each_part_once() {
        let f = filter(&[1059], &[], &[("p", vec!["aa".into()])], Some(5));
        assert_eq!(json::wire(&f), r##"{"kinds":[1059],"#p":["aa"],"since":5}"##);
    }
}
