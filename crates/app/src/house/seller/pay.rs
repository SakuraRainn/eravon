use super::*;

#[derive(Clone, Debug)]
pub struct Pay {
    pub key: String,
    pub ways: Result<Ways, Said>,
    pub fund: String,
    pub open_window: String,
    pub auto_open: String,
    pub auto_relist: String,
    pub buyer_may_open: String,
    pub said: Option<Said>,
    pub payout: String,
    pub payout_own: bool,
    pub own_shown: bool,
    pub fresh: bool,
    pub relist_moved: Option<eravon_cli::deskops::relist::Moves>,
}

impl Pay {
    pub fn open(data: &str, addr: &str, _now: u64) -> Pay {
        let ways = ways::read(data, addr).map_err(|e| Said::bad(e.name(), e.detail()));
        let (fund, open_window, auto_open, buyer_may_open, auto_relist) = match &ways {
            Ok(w) => (w.kept.clone(), w.open_window.to_string(), w.auto_open.to_string(), w.buyer_may_open.to_string(), w.auto_relist.to_string()),
            Err(_) => Default::default(),
        };
        let mut p = Pay { key: addr.to_ascii_lowercase(), ways, fund, open_window, auto_open, auto_relist, buyer_may_open, said: None, payout: String::new(), payout_own: false, own_shown: false, fresh: true, relist_moved: None };
        p.reread_payout(data, addr);
        p
    }

    pub fn held_for(&self, addr: &str) -> bool {
        self.key.eq_ignore_ascii_case(addr)
    }

    pub fn reread_payout(&mut self, data: &str, addr: &str) {
        self.payout = eravon_vault::payout::effective(data, addr).unwrap_or_default();
        self.payout_own = eravon_vault::payout::own(data, addr).unwrap_or_default();
        self.own_shown = crate::house::orders::company_mode(data, addr).is_none();
    }

    pub fn save_opening(&mut self, data: &str, addr: &str, now: u64, ok_word: &str, fund_given: bool) {
        let kept = self.ways.as_ref().map(|w| w.kept.clone()).unwrap_or_default();
        let switch = |v: &str, k: &str| -> Result<Option<bool>, Said> {
            match v.trim() {
                "" => Ok(None),
                "true" => Ok(Some(true)),
                "false" => Ok(Some(false)),
                other => Err(Said::bad("E_APP_SWITCH", crate::fill!(crate::house::i18n::Key::AppSwitchBad; k.to_string(), other.to_string()))),
            }
        };
        let edit = (|| -> Result<eravon_payways::ways::Edit, Said> {
            let open_window = match self.open_window.trim() {
                "" => None,
                n => Some(n.parse::<u64>().map_err(|_| Said::bad("E_PAYWAYS_OPEN_WINDOW", crate::fill!(crate::house::i18n::Key::OpenWindowBad; n.to_string())))?),
            };
            Ok(eravon_payways::ways::Edit {
                auto_open: switch(&self.auto_open, "open-auto")?,
                open_window,
                buyer_may_open: switch(&self.buyer_may_open, "open-buyer")?,
                fund: (!self.fund.trim().is_empty() && (fund_given || !self.fund.trim().eq_ignore_ascii_case(&kept))).then(|| self.fund.trim().to_string()),
                own: None,
                auto_relist: switch(&self.auto_relist, "relist-auto")?,
            })
        })();
        let edit = match edit {
            Ok(e) => e,
            Err(s) => {
                self.said = Some(s);
                return;
            }
        };
        match eravon_cli::deskops::payways::save(data, seam::WRITER, now, addr, &edit) {
            Ok(saved) => {
                self.ways = Ok(saved.ways);
                self.said = Some(Said::ok(ok_word));
            }
            Err(n) => self.said = Some(Said::bad(&n.name, n.detail())),
        }
    }

    pub fn save_own(&mut self, data: &str, addr: &str, now: u64, on: bool) {
        let edit = eravon_payways::ways::Edit { own: Some(on), ..Default::default() };
        match eravon_cli::deskops::payways::save(data, seam::WRITER, now, addr, &edit) {
            Ok(saved) => {
                self.ways = Ok(saved.ways);
                self.said = Some(Said::ok("ok"));
            }
            Err(n) => self.said = Some(Said::bad(&n.name, n.detail())),
        }
    }

    pub fn rows(&self) -> Out {
        let mut m = vec![
            ("autoOpen", Out::S(self.auto_open.clone())),
            ("autoRelist", Out::S(self.auto_relist.clone())),
            ("relistMoved", self.relist_moved.as_ref().map_or(Out::Null, |m| m.out())),
            ("buyerMayOpen", Out::S(self.buyer_may_open.clone())),
            ("fund", Out::S(self.fund.clone())),
            ("openWindow", Out::S(self.open_window.clone())),
            ("payout", Out::S(self.payout.clone())),
            ("payoutOwn", Out::B(self.payout_own)),
            ("payoutOwnShown", Out::B(self.own_shown)),
        ];
        match &self.ways {
            Ok(w) => m.push(("saved", Out::O(ways::rows(w)))),
            Err(s) => m.push(("saved", s.out())),
        }
        if let Some(s) = &self.said {
            m.push(("said", s.out()));
        }
        Out::O(m)
    }
}
