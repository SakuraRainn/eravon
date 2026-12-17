use crate::letter::{Case, Letter, Line, Type};
use crate::refuse::{self, Refusal, R};

pub const SEATED: u8 = 0;
pub const DISPUTED: u8 = 1;
pub const RULED: u8 = 2;
pub const RESIGNED: u8 = 3;
pub const LAPSED: u8 = 4;
pub const CLOSED: u8 = 5;

pub fn state_word(s: u8) -> Option<&'static str> {
    Some(match s {
        SEATED => "seated",
        DISPUTED => "disputed",
        RULED => "ruled",
        RESIGNED => "resigned",
        LAPSED => "lapsed",
        CLOSED => "closed",
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatRead {
    pub judge: String,
    pub state: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub case: Case,
    pub roles: String,
    pub parties: Vec<String>,
    pub seats: Vec<SeatRead>,
    pub current: Vec<(String, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Party(usize),
    Judge,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub address: String,
    pub stands_for: String,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Members {
    pub case: Case,
    pub parties: Vec<Member>,
    pub judges: Vec<Member>,
}

pub fn role_count(roles: &str) -> usize {
    if roles.trim().is_empty() { 0 } else { roles.split(',').count() }
}

impl Reading {
    fn now_of(&self, a: &str) -> String {
        let a = a.to_ascii_lowercase();
        self.current.iter().find(|(k, _)| k.eq_ignore_ascii_case(&a)).map(|(_, v)| v.to_ascii_lowercase()).unwrap_or(a)
    }

    pub fn members(&self) -> R<Members> {
        let n = role_count(&self.roles);
        if self.parties.len() < n {
            return Err(Refusal::new(refuse::PARTIES_SHORT, format!("the venue names {n} roles and {} parties", self.parties.len())));
        }
        if let Some(bad) = self.seats.iter().find(|s| state_word(s.state).is_none()) {
            return Err(Refusal::new(refuse::SHAPE, format!("seat state {} is not one of the venue's six", bad.state)));
        }
        let parties = self.parties[..n].iter().enumerate().map(|(i, p)| Member { address: self.now_of(p), stands_for: p.to_ascii_lowercase(), role: Role::Party(i) }).collect();
        let mut judges: Vec<Member> = Vec::new();
        let last = self.seats.len().checked_sub(1);
        for (i, s) in self.seats.iter().enumerate() {
            let live = matches!(s.state, SEATED | DISPUTED | RULED) || Some(i) == last;
            let address = self.now_of(&s.judge);
            if live && !s.judge.is_empty() && !judges.iter().any(|j| j.address == address) {
                judges.push(Member { address, stands_for: s.judge.to_ascii_lowercase(), role: Role::Judge });
            }
        }
        Ok(Members { case: self.case.clone(), parties, judges })
    }
}

impl Members {
    pub fn lines(&self) -> Vec<Line> {
        let mut v = vec![Line::Group];
        v.extend(self.parties.iter().map(|p| Line::Party(p.stands_for.clone())));
        v
    }

    pub fn on(&self, line: &Line) -> Vec<&Member> {
        match line {
            Line::Group => self.parties.iter().chain(self.judges.iter()).collect(),
            Line::Party(a) => match self.parties.iter().find(|p| p.stands_for == *a) {
                Some(p) => std::iter::once(p).chain(self.judges.iter()).collect(),
                None => Vec::new(),
            },
        }
    }

    pub fn holds(&self, line: &Line, address: &str) -> bool {
        self.on(line).iter().any(|m| m.address.eq_ignore_ascii_case(address))
    }

    pub fn roles_of(&self, address: &str) -> Vec<Role> {
        self.parties.iter().chain(self.judges.iter()).filter(|m| m.address.eq_ignore_ascii_case(address)).map(|m| m.role).collect()
    }

    pub fn sendable(&self, line: &Line, me: &str) -> R<Vec<&Member>> {
        let on = self.on(line);
        if !on.iter().any(|m| m.address.eq_ignore_ascii_case(me)) {
            return Err(Refusal::new(refuse::NOT_MEMBER, format!("{me} is not on line {}", line.word())));
        }
        if matches!(line, Line::Party(_)) && self.judges.is_empty() {
            return Err(Refusal::new(refuse::LINE_ALONE, "no judge has a seat yet; the judge line has only one member"));
        }
        Ok(on)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drop {
    NotOnLine,
    NotForMe,
    WrongLine,
    WrongSender,
}

impl Drop {
    pub fn name(self) -> &'static str {
        match self {
            Drop::NotOnLine => "not-on-line",
            Drop::NotForMe => "not-for-me",
            Drop::WrongLine => "wrong-line",
            Drop::WrongSender => "wrong-sender",
        }
    }
}

pub fn judge(l: &Letter, sender: &str, me: &str, m: &Members) -> Result<(), Drop> {
    {
        if !m.holds(&l.line, sender) {
            return Err(Drop::NotOnLine);
        }
        if !m.holds(&l.line, me) {
            return Err(Drop::NotForMe);
        }
    }
    let roles = m.roles_of(sender);
    match l.kind {
        Type::Closed | Type::Opened if l.line != Line::Group => Err(Drop::WrongLine),
        Type::Added if l.line != Line::Group => Err(Drop::WrongLine),
        Type::Added if !roles.contains(&Role::Judge) => Err(Drop::WrongSender),
        Type::Receipt if l.manifest.is_some() && !matches!(l.line, Line::Party(_)) => Err(Drop::WrongLine),
        Type::Receipt if l.manifest.is_some() && (!roles.contains(&Role::Judge) || l.replies.is_none()) => Err(Drop::WrongSender),
        Type::Evidence => match &l.line {
            Line::Group => Err(Drop::WrongLine),
            Line::Party(a) => {
                let owner = m.parties.iter().find(|p| p.stands_for == *a);
                if owner.is_some_and(|p| p.address.eq_ignore_ascii_case(sender)) { Ok(()) } else { Err(Drop::WrongSender) }
            }
        },
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::letter::Draft;

    const B: &str = "0x00000000000000000000000000000000000000b1";
    const S: &str = "0x00000000000000000000000000000000000000c1";
    const J: &str = "0x00000000000000000000000000000000000000d1";
    const J2: &str = "0x00000000000000000000000000000000000000d2";
    const B2: &str = "0x00000000000000000000000000000000000000b2";

    fn reading(seats: Vec<SeatRead>) -> Reading {
        Reading {
            case: Case::new(1, "0x00000000000000000000000000000000000000aa", "0x1").unwrap(),
            roles: " buyer , seller ".into(),
            parties: vec![B.into(), S.into(), "0x00000000000000000000000000000000000000e1".into()],
            seats,
            current: vec![(B.into(), B2.into())],
        }
    }

    #[test]
    fn the_members_are_the_current_keys_of_the_parties_and_the_live_and_last_judges() {
        let m = reading(vec![SeatRead { judge: J.into(), state: RESIGNED }, SeatRead { judge: J2.into(), state: SEATED }]).members().unwrap();
        assert_eq!(m.parties.iter().map(|p| p.address.as_str()).collect::<Vec<_>>(), [B2, S], "victim: a buyer who rotated, shut out by the opening key");
        assert_eq!(m.judges.iter().map(|j| j.address.as_str()).collect::<Vec<_>>(), [J2], "a resigned judge who is not the last seat is out");
        let ended = reading(vec![SeatRead { judge: J.into(), state: SEATED }, SeatRead { judge: J2.into(), state: LAPSED }]).members().unwrap();
        assert_eq!(ended.judges.len(), 2, "the last seat stays in whatever its state");
        let short = Reading { parties: vec![B.into()], ..reading(vec![]) };
        assert_eq!(short.members().unwrap_err().name, refuse::PARTIES_SHORT);
        assert_eq!(role_count(""), 0);
        assert_eq!(role_count("a"), 1);
    }

    #[test]
    fn a_letter_is_kept_only_on_its_line_from_a_member_and_by_its_table() {
        let m = reading(vec![SeatRead { judge: J.into(), state: SEATED }]).members().unwrap();
        let sk = [1u8; 32];
        let mk = |line: Line, kind: Type| {
            let mut d = Draft::new(&m.case, &line, kind);
            if kind == Type::Evidence {
                d.manifest = Some(format!("0x{}", "11".repeat(32)));
                d.blobs = vec![crate::letter::Blob { name: "m".into(), x: [1; 32], ox: [1; 32], bytes: 20, key_hash: [1; 32], nonce: [1; 12], urls: vec!["https://f.example/x".into()] }];
            }
            crate::letter::read(&d.sign(&sk, 1).unwrap()).unwrap()
        };
        let seller_line = Line::Party(S.into());
        assert_eq!(judge(&mk(seller_line.clone(), Type::Note), J, S, &m), Ok(()));
        assert_eq!(judge(&mk(seller_line.clone(), Type::Note), B2, S, &m), Err(Drop::NotOnLine), "victim: a seller who reads the buyer's words as said to the judge alone");
        assert_eq!(judge(&mk(seller_line.clone(), Type::Note), J, B2, &m), Err(Drop::NotForMe));
        assert_eq!(judge(&mk(Line::Group, Type::Note), B, S, &m), Err(Drop::NotOnLine), "an old key is no member");
        assert_eq!(judge(&mk(seller_line.clone(), Type::Closed), S, J, &m), Err(Drop::WrongLine));
        assert_eq!(judge(&mk(seller_line.clone(), Type::Evidence), J, S, &m), Err(Drop::WrongSender));
        assert_eq!(judge(&mk(seller_line, Type::Evidence), S, J, &m), Ok(()));
        let receipt = |line: Line| {
            let mut d = Draft::new(&m.case, &line, Type::Receipt);
            d.manifest = Some(format!("0x{}", "11".repeat(32)));
            d.replies = Some([7; 32]);
            crate::letter::read(&d.sign(&sk, 1).unwrap()).unwrap()
        };
        assert_eq!(judge(&receipt(Line::Party(S.into())), J, S, &m), Ok(()));
        assert_eq!(judge(&receipt(Line::Group), B2, S, &m), Err(Drop::WrongLine), "victim: a seller whose evidence is marked received by the buyer's forged receipt");
        assert_eq!(judge(&receipt(Line::Group), J, S, &m), Err(Drop::WrongLine));
        assert_eq!(judge(&receipt(Line::Party(B.into())), B2, J, &m), Err(Drop::WrongSender), "a party never answers evidence with a receipt");
        let none = reading(vec![]).members().unwrap();
        assert_eq!(none.sendable(&Line::Party(S.into()), S).unwrap_err().name, refuse::LINE_ALONE);
        assert!(none.sendable(&Line::Group, S).is_ok(), "the group stands with no judge");
    }
}
