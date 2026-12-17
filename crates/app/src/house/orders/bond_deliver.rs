use super::*;

pub(super) fn post_of<'a>(key: &Key, addr: &'a str, w: &'a eravon_cli::shared::Wire) -> Option<ShellPost<'a>> {
    key.get().map(|k| ShellPost { key: k, addr, w, sent: None, opts: Default::default(), moved: None })
}

pub(super) fn locked() -> Said {
    Said::bad("E_VAULT_LOCKED", crate::house::i18n::t(crate::house::i18n::Key::OrdersLockedFirst))
}

pub(super) fn why_said(r: &Result<String, eravon_watch::Why>, what: &str) -> Said {
    match r {
        Ok(tx) => Said::ok(format!("{} · {tx}", sent_say(what))),
        Err((n, d)) => Said::bad(n, d.clone()),
    }
}

pub(super) const SENT: [(&str, crate::house::i18n::Key); 10] = {
    use crate::house::i18n::Key as K;
    [
        (eravon_watch::send::PENDING_DEPLOY, K::OrdersSentDeployed),
        (eravon_watch::send::PENDING_INIT, K::OrdersSentDeploy),
        (eravon_watch::send::PENDING_EXPIRE, K::OrdersSentExpire),
        ("refund", K::OrdersSentRefund),
        ("commit", K::OrdersSentCommit),
        ("settle", K::OrdersSentSettle),
        ("confirmBySig", K::OrdersSentConfirmBySig),
        ("claimDelivery", K::OrdersSentClaimDelivery),
        ("redraw", K::OrdersSentRedraw),
        ("sweep", K::OrdersSentSweep),
    ]
};

pub(super) fn sent_say(what: &str) -> String {
    let key = SENT.iter().find(|(w, _)| *w == what).map_or(crate::house::i18n::Key::OrdersSentAny, |(_, k)| *k);
    crate::house::i18n::get(crate::lang::lang(), key).0
}

fn key_for(_company: bool) -> bool {
    true
}


impl Orders {
    pub fn deliver_open(&mut self, data: &str, addr: &str) {
        let Some(o) = self.order.clone() else {
            self.said = Some(self.no_order());
            return;
        };
        let mut m = DeliverModal::default();
        let company = matches!(order_company(data, addr, &o), Ok(Some(_)));
        match self.wire_sel(data, addr).map_err(|s| (s.name, s.detail)).and_then(|w| deliver::stand(&sw(&w), &o.instance, &o.case_id)).and_then(|st| deliver::gate(&st)) {
            Ok(()) if key_for(company) => m.key_on = true,
            Ok(()) => {
                let said = crate::house::i18n::t(crate::house::i18n::Key::DeliverCompanyOrder);
                m.key_note = format!("E_DELIVER_COMPANY:{said}");
                m.key_off = Some(Said::bad("E_DELIVER_COMPANY", said));
            }
            Err((n, d)) => {
                m.key_note = format!("{n}:{d}");
                m.key_off = Some(Said::bad(&n, d));
            }
        }
        self.open.deliver = Some(m);
    }

    pub fn deliver_pick_begin(&mut self, path: &str) {
        let Some(m) = self.open.deliver.as_mut() else { return };
        m.path = path.to_string();
        m.items = None;
        m.sheet = None;
        m.reading = !path.is_empty();
    }

    pub fn deliver_pick_read(&mut self, addr: &str) {
        let Some(m) = self.open.deliver.as_mut() else { return };
        if !m.reading {
            return;
        }
        m.items = Some(deliver::items(&m.path).map_err(said));
        m.reading = false;
        self.deliver_resheet(addr);
    }

    pub fn deliver_note(&mut self, addr: &str, note: &str) {
        let Some(m) = self.open.deliver.as_mut() else { return };
        m.note = note.to_string();
        self.deliver_resheet(addr);
    }

    pub(super) fn deliver_resheet(&mut self, addr: &str) {
        let chain_here = self.chain();
        let Some(o) = self.order.clone() else { return };
        let Some(m) = self.open.deliver.as_mut() else { return };
        let items = match m.items.clone() {
            Some(i) => i,
            None if m.reading || m.note.trim().is_empty() => {
                m.sheet = None;
                return;
            }
            None => Ok(Vec::new()),
        };
        let (chain_id, logic) = (chain_here, eravon_literals::constants::STANDARD_TABLE.logic);
        let note = (!m.note.trim().is_empty()).then(|| m.note.clone());
        m.sheet = Some(
            items
                .and_then(|v| deliver::sheet_of(v, self.open.co.as_deref().unwrap_or(addr), &o, chain_id, logic, note).map_err(said))
                .map(|s| (eravon_standard::order::hex_of(&s.manifest), s.files)),
        );
    }

    pub fn company_open(&mut self, data: &str, addr: &str, now: u64, key: &Key) {
        if !self.planned(data, addr, key, Plan::Open) {
            return;
        }
        let Some(o) = self.order.clone() else { return };
        let co = match order_company(data, addr, &o) {
            Ok(Some(co)) => co,
            Ok(None) => {
                self.said = Some(Said::bad("E_ORDERS_COMPANY_OFF", crate::house::i18n::t(crate::house::i18n::Key::OrdersCompanyOff)));
                return;
            }
            Err(s) => {
                self.said = Some(s);
                return;
            }
        };
        let made = self.wire_sel(data, addr).map_err(|s| (s.name, s.detail)).and_then(|w| eravon_watch::company::open(&sw(&w), data, addr, &o, &co, now));
        match made {
            Ok((plan, buyer)) => {
                self.company_export(data, addr, now, &o.id, Ok(plan), crate::house::ask::Post::Open { buyer });
            }
            Err(w) => {
                self.company_export(data, addr, now, &o.id, Err(w), crate::house::ask::Post::None);
            }
        }
    }

    pub fn deliver_send(&mut self, data: &str, addr: &str, now: u64, key: &Key) {
        if !self.planned(data, addr, key, Plan::Deliver) {
            return;
        }
        let Some(o) = self.order.clone() else { return };
        let Some(m) = self.open.deliver.clone() else { return };
        if !m.key_on {
            let said = m.refusal();
            if said.name == deliver::E_DELIVER_LATE {
                self.open.deliver = None;
            }
            self.said = Some(said);
            return;
        }
        let co = match order_company(data, addr, &o) {
            Ok(c) => c,
            Err(s) => {
                self.said = Some(s);
                return;
            }
        };
        if let Some(co) = co {
            let note = (!m.note.trim().is_empty()).then(|| m.note.clone());
            let mut claimed: Option<Vec<u8>> = None;
            let plan = self.wire_sel(data, addr).map_err(|s| (s.name, s.detail)).and_then(|w| {
                eravon_standard::company::open(&w.t, &w.table, &co).map_err(|f| (f.name(), f.detail()))?.map_err(|sh| ("E_ORDERS_COMPANY_SHUT".to_string(), sh.why))?;
                let s = deliver::sheet(&m.path, &co, &o, w.chain_id, &w.logic, note)?;
                claimed = Some(s.bytes.clone());
                eravon_deliver::company::deliver(&sw(&w), &o, &s)
            });
            self.open.seal_next = claimed.map(|manifest| crate::house::judge_card::Sealable { origins: eravon_dispute::seal::Origins { kit_root: None, drop: Some(m.path.clone()) }, manifest });
            let late = plan.as_ref().is_err_and(|e| e.0 == deliver::E_DELIVER_LATE);
            if self.company_export(data, addr, now, &o.id, plan, crate::house::ask::Post::None) || late {
                self.open.deliver = None;
            }
            return;
        }
        let Some(k) = key.get() else {
            self.said = Some(Said::bad("E_VAULT_LOCKED", crate::house::i18n::t(crate::house::i18n::Key::OrdersLockedFirst)));
            return;
        };
        let w = match self.wire_sel(data, addr) {
            Ok(w) => w,
            Err(s) => {
                self.said = Some(s);
                return;
            }
        };
        let note = (!m.note.trim().is_empty()).then(|| m.note.clone());
        let r = deliver::sheet(&m.path, addr, &o, w.chain_id, &w.logic, note).and_then(|s| {
            let mut p = ShellPost { key: k, addr, w: &w, sent: None, opts: Default::default(), moved: None };
            deliver::claim(data, seam::WRITER, now, addr, &sw(&w), &o, &s, &m.method, &m.note, &m.path, &mut p).map(|tx| (tx, s.bytes.clone()))
        });
        self.said = Some(match r {
            Ok((tx, manifest)) => {
                let origins = eravon_dispute::seal::Origins { kit_root: None, drop: Some(m.path.clone()) };
                let held = eravon_dispute::outbox::hold_delivery(data, seam::WRITER, now, addr, &o.instance, w.chain_id, &o.case_id, &manifest, &origins);
                self.open.sealable = Some(crate::house::judge_card::Sealable { origins, manifest });
                self.open.sealed = None;
                self.open.deliver = None;
                match held {
                    Ok(_) => Said::ok(format!("{} · {tx}", sent_say("claimDelivery"))),
                    Err((n, _)) => Said::bad(&n, crate::house::i18n::t(crate::house::i18n::Key::MsgOutboxFailed)),
                }
            }
            Err(e) => {
                if e.0 == deliver::E_DELIVER_LATE {
                    self.open.deliver = None;
                }
                said(e)
            }
        });
        self.read_detail(data, addr);
    }

    pub fn deliver_close(&mut self) {
        self.open.deliver = None;
    }
}

#[cfg(test)]
mod sent_tests {
    #[test]
    fn every_sent_kind_has_its_own_words_and_none_shows_the_raw_kind() {
        for lang in [crate::lang::Lang::Zh, crate::lang::Lang::En] {
            let words: Vec<String> = super::SENT.iter().map(|(_, k)| crate::house::i18n::get(lang, *k).0).collect();
            for ((what, _), said) in super::SENT.iter().zip(&words) {
                assert!(!said.is_empty() && !said.contains(what), "victim: a seller reading {what} on the screen: {said}");
            }
            let mut uniq = words.clone();
            uniq.sort();
            uniq.dedup();
            assert_eq!(uniq.len(), words.len(), "each sent kind says what it sent");
        }
    }
}
