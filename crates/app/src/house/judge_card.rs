use eravon_literals::json::Out;

use crate::house::seller::Said;

pub type Pick = eravon_dispute::seal::Pick;

#[derive(Clone, Debug)]
pub struct Card {
    pub address: String,
    pub name: Option<String>,
    pub home: Option<String>,
    pub note_md: Option<String>,
    pub frozen: String,
    pub frozen_version: Option<u64>,
    pub frozen_text: Option<String>,
    pub frozen_discarded: bool,
    pub key: crate::chainx::audit::Key,
    pub ask: Asking,
    pub unread: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Asking {
    pub data: String,
    pub me: String,
    pub now: u64,
    pub root: String,
    pub basis: eravon_galeed::Value,
    pub chain: Option<u64>,
}

impl Asking {
    pub fn ask(&self) -> crate::house::audits::Ask {
        crate::house::audits::Ask { data: self.data.clone(), me: self.me.clone(), registries: crate::house::orders::injected(), now: self.now, root: self.root.clone(), basis: self.basis.clone(), chain: self.chain }
    }
}

impl Card {
    pub fn note(&self) -> Option<&str> {
        self.note_md.as_deref().filter(|s| !s.trim().is_empty())
    }

}

pub fn read(data: &str, me: &str, chain: u64, judge: &str, amanah: &str, now: u64) -> Result<Card, Said> {
    if judge.trim_start_matches("0x").chars().all(|c| c == '0') {
        return Err(Said::bad(eravon_cli::deskops::seal::R_NO_JUDGE, crate::house::i18n::t(crate::house::i18n::Key::ErrEJUDGENONE)));
    }
    on_table(data, me, judge)?;
    let w = eravon_cands::wire::Wire::of_chain(data, me, chain, &crate::house::orders::injected(), now).map_err(|a| Said::bad(a.name(), a.detail()))?;
    let r = eravon_cli::deskops::seal::read(&w, judge, amanah, false).map_err(|n| Said::bad(&n.name, n.detail()))?;
    let chains = eravon_cands::table::home_chains(data, me).unwrap_or_default();
    Ok(Card {
        address: r.address,
        name: r.name,
        home: r.home,
        note_md: r.note_md,
        frozen: r.frozen,
        frozen_version: r.frozen_version,
        frozen_text: r.frozen_text,
        frozen_discarded: r.frozen_discarded,
        key: crate::house::audits::key_of(&r.root, &r.basis, &chains),
        ask: Asking { data: data.to_string(), me: me.to_string(), now, root: r.root.clone(), basis: r.basis.clone(), chain: Some(chain) },
        unread: r.unread,
    })
}

impl Card {
    pub fn audit(&self) -> crate::house::audits::Now {
        crate::house::audits::state(&self.key)
    }

    pub fn pick(&self) -> Option<Pick> {
        match self.audit() {
            crate::chainx::audit::State::Done(r) => Some(crate::house::audits::pick(&r)),
            _ => None,
        }
    }

    pub fn audit_start(&self) -> bool {
        crate::house::audits::start(self.key, self.ask.ask())
    }
}

fn on_table(_data: &str, _me: &str, _judge: &str) -> Result<(), Said> {
    Ok(())
}


#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sealable {
    pub origins: eravon_dispute::seal::Origins,
    pub manifest: Vec<u8>,
}

impl Sealable {
    pub fn of(ev: &eravon_dispute::evidence::Evidence) -> Sealable {
        Sealable { origins: ev.origins.clone(), manifest: ev.bytes.clone() }
    }
}

pub fn export(card: &Card, s: &Sealable, dir: &str) -> Result<eravon_dispute::seal::Sealed, Said> {
    let pick = match card.pick() {
        Some(p) => p,
        None => match crate::house::audits::settled(card.key, card.ask.ask()) {
            crate::chainx::audit::State::Done(r) => crate::house::audits::pick(&r),
            crate::chainx::audit::State::Failed(f) => return Err(Said::bad(crate::house::audits::ABORTED, f)),
            _ => return Err(Said::bad(crate::house::audits::ABORTED, crate::house::i18n::t(crate::house::i18n::Key::AuditUnkept))),
        },
    };
    eravon_dispute::seal::export(&s.origins, &s.manifest, std::slice::from_ref(&pick), dir).map_err(|(n, d)| Said::bad(&n, d))
}

pub fn pick_out(p: &Pick) -> Out {
    eravon_cli::deskops::seal::pick_out(p)
}

pub fn card_out(c: &Result<Card, Said>) -> Out {
    match c {
        Err(s) => Out::O(vec![("refused", s.out())]),
        Ok(c) => {
            let opt = |x: &Option<String>| Out::S(x.clone().unwrap_or_default());
            let mut r = vec![
                ("address", Out::S(c.address.clone())),
                ("frozen", Out::S(c.frozen.clone())),
                ("home", opt(&c.home)),
                ("name", opt(&c.name)),
                ("noteMd", Out::S(c.note().unwrap_or_default().to_string())),
                ("audit", crate::house::audits::out(&c.audit(), &c.key)),
            ];
            if let Some(p) = c.pick() {
                r.push(("pick", pick_out(&p)));
            }
            if let Some(v) = c.frozen_version {
                r.push(("frozenVersion", Out::N(v)));
            }
            if let Some(u) = &c.unread {
                r.push(("unread", Out::S(u.clone())));
            }
            r.sort_by(|a, b| a.0.cmp(b.0));
            Out::O(r)
        }
    }
}

pub fn sealed_out(s: &Result<eravon_dispute::seal::Sealed, Said>) -> Out {
    match s {
        Ok(x) => Out::O(vec![("dir", Out::S(x.dir.clone())), ("files", Out::A(x.files.iter().map(|f| Out::S(f.clone())).collect()))]),
        Err(e) => Out::O(vec![("refused", e.out())]),
    }
}

pub fn may_seal(c: &Card) -> bool {
    c.pick().and_then(|p| eravon_dispute::seal::usable(&p)).is_some_and(|u| u.is_ok())
}

pub fn pick_said(c: &Card) -> Option<String> {
    use crate::house::i18n::{Key, filln, t};
    use eravon_dispute::seal::Refused;
    let p = c.pick()?;
    Some(match (eravon_dispute::seal::usable(&p), p) {
        (Some(Err(Refused::Modulus)), _) => t(Key::JudgeRecipientModulus),
        (Some(Err(Refused::SmallOrder)), _) => t(Key::JudgeRecipientSmallOrder),
        (Some(Err(Refused::RecipientForm | Refused::AgeRecipient | Refused::AgeEncrypt)), _) => t(Key::JudgeRecipientForm),
        (_, Pick::One(_)) => t(Key::JudgeRecipientOne),
        (_, Pick::Candidates { reason, list, .. }) => filln(Key::JudgeRecipientCandidates, &[reason.name(), &list.len().to_string()]),
        (_, Pick::None) => t(Key::JudgeRecipientNone),
        (_, Pick::Unread) => filln(Key::JudgeRecipientUnread, &[c.unread.as_deref().unwrap_or("")]),
    })
}
