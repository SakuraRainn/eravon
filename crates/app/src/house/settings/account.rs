use super::*;

pub fn gas_of(data: &str, me: &str) -> Result<(String, String, usize), Said> {
    gas_on(data, me, crate::house::coin::here(data, me))
}

pub fn gas_on(data: &str, me: &str, chain: u64) -> Result<(String, String, usize), Said> {
    super::network::wire_on(data, me, chain).and_then(|(t, table)| {
        eravon_chain::read::balance(&t, &table, me, eravon_chain::seam::TAG_LATEST).map(|(wei, r)| (wei, r.agreement.word().to_string(), r.endpoints)).map_err(|e| bad(e.name(), e.detail()))
    })
}

impl Settings {
    pub fn read_gas(&mut self, data: &str) {
        self.gas_chains = self.chains.iter().map(|c| (*c, gas_on(data, &self.me, *c))).collect();
        let home = eravon_vault::store::home_settings(data, &self.me).ok().flatten().map(|h| eravon_vault::chains::home_chain(&h));
        self.gas = self.gas_chains.iter().find(|(c, _)| Some(*c) == home).map(|(_, g)| g.clone()).or_else(|| Some(gas_of(data, &self.me)));
    }

    pub fn drop_reads(&mut self) {
        self.gas = None;
        self.gas_chains.clear();
        self.gas_book = None;
        self.gas_books.clear();
        self.token_read.clear();
    }

    pub fn from_book(&mut self, book: Option<&crate::house::book::Book>) {
        let Some(b) = book.filter(|b| !self.me.is_empty() && b.key.eq_ignore_ascii_case(&self.me)) else {
            self.gas_book = None;
            return;
        };
        self.gas_book = gas_in(b, &self.me);
        self.take_read(b.tokens.clone());
    }

    pub fn from_books(&mut self, books: &[(u64, Option<crate::house::book::Book>)]) {
        let me = self.me.clone();
        self.gas_books = books.iter().filter_map(|(c, b)| b.as_ref().filter(|b| !me.is_empty() && b.key.eq_ignore_ascii_case(&me)).and_then(|b| gas_in(b, &me)).map(|g| (*c, g))).collect();
    }
}

fn gas_in(b: &crate::house::book::Book, me: &str) -> Option<(String, String, u64)> {
    b.balances.as_ref().filter(|x| x.holder.eq_ignore_ascii_case(me)).and_then(|x| x.native.clone().map(|w| (w, x.meta.agreement.clone(), x.meta.at)))
}

pub(crate) fn payout_own_land(data: &str, me: &str, on: bool, now: u64, word: &str) -> Said {
    match h2::payout::set_own(data, me, on) {
        Err(e) => h2bad(e),
        Ok(got) => match eravon_goods::goods::note_payout(data, seam::WRITER, me, now) {
            Ok(_) => ok(format!("{word} · {got}")),
            Err(e) => bad(e.name(), e.detail()),
        },
    }
}

pub(crate) fn payout_land(data: &str, me: &str, a: &str, again: &str, now: u64, word: &str) -> Said {
    match h2::payout::set(data, me, a, again) {
        Err(e) => h2bad(e),
        Ok(got) => match eravon_goods::goods::note_payout(data, seam::WRITER, me, now) {
            Ok(_) => ok(format!("{word} · {got}")),
            Err(e) => bad(e.name(), e.detail()),
        },
    }
}
