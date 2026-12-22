use super::*;
use eravon_cli::fault::{Fault as Cf, R};

pub struct ByLink {
    pub link: String,
    pub candidate: Option<String>,
    pub payout: Option<String>,
    pub count: u64,
    pub send: bool,
    pub registries: Vec<String>,
    pub now: u64,
    pub held_back: Option<Said>,
}

type Afforded = Result<(eravon_pay::pay::Afford, u64, String), Said>;

pub(crate) struct Till<'a> {
    pub open: &'a dyn Fn(&mut PayLink),
    pub afford: &'a dyn Fn(&PayLink, u64) -> Afforded,
    pub pay: &'a dyn Fn(&mut PayLink),
}

fn down(e: &Said) -> Cf {
    Cf::Down { layer: "P3", token: e.name.clone(), why: e.detail.clone() }
}

fn refused(e: &Said) -> Cf {
    crate::cli_local::step_refused(&format!("{}: {}", e.name, e.detail))
}

impl PayLink {
    pub fn by_link(&mut self, q: &ByLink, s: &eravon_vault::session::Session, buyer: &str, stop: &dyn Fn() -> bool) {
        let data = s.data();
        let till = Till {
            open: &|pl| {
                pl.open_link(&q.link, buyer, data, &q.registries, q.now);
                pl.company_on = crate::house::orders::company_mode(data, buyer).is_some();
            },
            afford: &|pl, n| pl.afford_now(s, buyer, &q.registries, q.now, n, stop, &|_| {}),
            pay: &|pl| pl.pay_batch(s, buyer, &q.registries, q.now, stop, &|_| {}, &|_| {}, &|| false),
        };
        #[cfg(test)]
        let till = tests::standing().unwrap_or(till);
        let r = self.asked_by_link(q, &till);
        self.answer = Some(r);
        self.back = None;
    }

    pub(crate) fn asked_by_link(&mut self, q: &ByLink, till: &Till<'_>) -> R<Out> {
        crate::house::asked(open_plan(&q.link)).map_err(|e| down(&e))?;
        (till.open)(self);
        if let Some(Err(e)) = self.verified() {
            return Err(down(e));
        }
        if let Some(n) = q.candidate.clone().or_else(|| self.pick.is_none().then(|| "0".into())) {
            let n = n.parse::<usize>().map_err(|_| crate::cli_local::step_refused("n 要是整数"))?;
            let _ = self.choose(n);
        }
        if let Some(p) = &q.payout {
            self.set_payout(p);
        }
        let one = self.one_only(q.now);
        if let Some(why) = one.filter(|_| q.count > 1) {
            return Err(Cf::Down { layer: "P3", token: eravon_cli::deskport::E_PAY_COUNT_STAGED.into(), why: format!("this product takes one order at a time ({why})") });
        }
        self.set_count(q.count, q.now).map_err(|e| crate::cli_local::step_refused(&format!("{e}: {}", q.count)))?;
        if !q.send {
            let (af, _, token) = (till.afford)(self, q.count).map_err(|e| down(&e))?;
            return Ok(quoted(&af, token, q.count, if one.is_some() { 1 } else { eravon_literals::literals::COUNT_MAX }));
        }
        crate::house::asked(self.pay_plan()).and_then(|()| q.held_back.clone().map_or(Ok(()), Err)).map_err(|e| refused(&e))?;
        (till.pay)(self);
        let rows: Vec<PaidView> = match (&self.batch, &self.paid) {
            (Some(b), _) if b.n > 1 => b.rows.clone(),
            (_, Some(Ok(v))) if v.funded => vec![v.clone()],
            _ => Vec::new(),
        };
        let receipts = self.batch.as_ref().filter(|b| b.n > 1).and_then(Batch::receipts);
        Ok(paid_answer(q.count, rows.iter().map(order_out).collect(), receipts, stopped_of(false, rows.len(), self.batch.as_ref(), self.paid.as_ref())))
    }
}

fn quoted(af: &eravon_pay::pay::Afford, token: String, n: u64, most: u64) -> Out {
    let m = |v: k2::u256::U256| Out::S(v.to_dec());
    Out::O(vec![
        ("affordable", Out::N(af.covers())),
        ("balance", m(af.have)),
        ("count", Out::N(n)),
        ("countMax", Out::N(most)),
        ("enough", Out::B(af.covers() >= n)),
        ("feePerOrder", m(af.fee_each)),
        ("feeTotal", m(eravon_pay::pay::times(&af.fee_each, n))),
        ("native", m(af.native)),
        ("ok", Out::B(true)),
        ("perOrder", m(af.each)),
        ("token", Out::S(token)),
        ("total", m(eravon_pay::pay::times(&af.each, n))),
    ])
}

fn order_out(v: &PaidView) -> Out {
    Out::O(vec![("instance", Out::S(v.instance.clone())), ("openTx", Out::S(v.open_tx.clone())), ("payTx", Out::S(v.pay_tx.clone())), ("receipt", Out::S(v.receipt.clone())), ("state", Out::S(v.stop.to_string()))])
}

pub(crate) fn paid_answer(n: u64, orders: Vec<Out>, receipts: Option<String>, stopped: Option<(String, String)>) -> Out {
    let members = vec![
        ("count", Out::N(n)),
        ("paid", Out::N(orders.len() as u64)),
        ("orders", Out::A(orders)),
        ("receipts", receipts.map_or(Out::Null, Out::S)),
        ("stopped", stopped.clone().map_or(Out::Null, |(n, d)| Out::O(vec![("detail", Out::S(d)), ("token", Out::S(n))]))),
    ];
    match stopped {
        None => eravon_cli::answer::ok(members),
        Some((token, why)) => eravon_cli::answer::refuse_with(&Cf::Down { layer: "P3", token, why }, members),
    }
}

pub(crate) fn stopped_of(still: bool, placed: usize, batch: Option<&Batch>, paid: Option<&Result<PaidView, Said>>) -> Option<(String, String)> {
    match (batch, paid) {
        _ if still => Some((eravon_cli::deskport::E_PAY_COUNT_WAIT.to_string(), format!("still paying after {placed} orders"))),
        (Some(b), _) if b.n > 1 => b.short.as_ref().map(|s| (eravon_cli::deskport::E_PAY_COUNT_SHORT.to_string(), format!("{} need {} short by {}; covers {}", if s.fee { "fees" } else { "token" }, s.need, s.gap, s.covers))).or_else(|| b.stopped.as_ref().map(|s| (s.name.clone(), s.detail.clone()))),
        (_, Some(Err(e))) => Some((e.name.clone(), e.detail.clone())),
        (_, Some(Ok(v))) if !matches!(v.stop, "opened" | "awaitSeller") => Some(v.stale.as_ref().map_or_else(|| (v.stop.to_string(), String::new()), |s| (s.name.clone(), s.detail.clone()))),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn link() -> String {
        format!("{}eyJjaGFpbklkIjoxLCJoYXNoIjoiMHgwNTA1MDUwNTA1MDUwNTA1MDUwNTA1MDUwNTA1MDUwNTA1MDUwNTA1MDUwNTA1MDUwNTA1MDUwNTA1MDUwNTA1IiwidHgiOiIweDcxNzE3MTcxNzE3MTcxNzE3MTcxNzE3MTcxNzE3MTcxNzE3MTcxNzE3MTcxNzE3MTcxNzE3MTcxNzE3MTcxNzEiLCJ2IjoiZXJhdm9uLmxpbmsvMSJ9", eravon_literals::literals::PREFIX_LINK_SCHEME)
    }

    static STANDS: std::sync::Mutex<bool> = std::sync::Mutex::new(false);

    pub(crate) fn stand(on: bool) {
        *STANDS.lock().unwrap_or_else(|e| e.into_inner()) = on;
    }

    pub(super) fn standing() -> Option<Till<'static>> {
        STANDS.lock().unwrap_or_else(|e| e.into_inner()).then(|| Till { open: &open, afford: &afford, pay: &pay })
    }

    fn open(pl: &mut PayLink) {
        let mut o = super::super::reread_tests::opened();
        let mut c = super::super::cand_why::hidden("", "");
        c.choosable = true;
        o.cands = vec![c];
        pl.link = link();
        pl.opened_for = pl.link.clone();
        pl.opened = Some(Ok(o));
        pl.payout = "0x00000000000000000000000000000000000000aa".into();
        pl.pick_alone();
    }

    fn afford(_: &PayLink, n: u64) -> Afforded {
        let x = k2::u256::U256::from_u64;
        Ok((eravon_pay::pay::Afford { each: x(5), have: x(50), decimals: Some(6), fee_each: x(1), native: x(9), by_token: n.max(3), by_fee: n.max(3) }, 1, "0xc0".into()))
    }

    fn pay(pl: &mut PayLink) {
        let mut k = 0;
        let mut one = |pl: &mut PayLink, _: u64| {
            k += 1;
            let instance = format!("0x{k:040x}");
            pl.paid = Some(Ok(PaidView { buyer_key: String::new(), bumped: false, instance, case_id: String::new(), id: String::new(), stop: "opened", pay_tx: format!("0xa{k}"), open_tx: format!("0xb{k}"), short_address: String::new(), gap: String::new(), decimals: None, stale: None, chain: 1, receipt: String::new(), funded: true }));
        };
        pl.pay_page(0, &mut |pl, n| afford(pl, n), &mut one, &|_| {}, &|| false);
    }
}
