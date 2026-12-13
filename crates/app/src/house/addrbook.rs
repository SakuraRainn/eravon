use eravon_addrbook::{Entry, Hit, Related};
use eravon_literals::json::Out;
use eravon_scan::scan::Side;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    pub me: String,
    pub entries: Option<Result<Vec<Entry>, (String, String)>>,
    pub related: Vec<Related>,
    pub seats: Vec<Here>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Here {
    pub address: String,
    pub label: String,
    pub role: eravon_vault::roles::Role,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Add,
    Edit(String),
    Readdress(String),
    Delete(String),
    Party(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    pub mode: Mode,
    pub label: String,
    pub to: String,
}

impl Form {
    pub fn of(mode: Mode, label: &str) -> Form {
        Form { mode, label: label.to_string(), to: String::new() }
    }

    pub fn site(&self) -> &'static str {
        match self.mode {
            Mode::Add => "book-add",
            Mode::Edit(_) => "book-rename",
            Mode::Readdress(_) => "book-readdress",
            Mode::Delete(_) => "book-remove",
            Mode::Party(_) => "order-label",
        }
    }
}

pub fn owners(session: &eravon_vault::session::Session, data: &str, me: &str, side: Side) -> Vec<String> {
    match side {
        Side::Seller => eravon_vault::store::archive_of(data, me).unwrap_or_else(|_| vec![me.to_ascii_lowercase()]),
        Side::Buyer => eravon_vault::keyset::buyer(session, me).map(|b| b.owners).unwrap_or_else(|_| vec![me.to_ascii_lowercase()]),
    }
}

pub fn related_of(data: &str, owners: &[String], side: Side) -> Vec<Related> {
    eravon_orders::table::parties(data, owners, side)
        .unwrap_or_default()
        .into_iter()
        .map(|p| Related { number: eravon_literals::constants::order_number(p.chain, &p.instance), address: p.party, chain: p.chain, instance: p.instance })
        .collect()
}

impl Book {
    pub fn kept(data: &str, me: &str, owners: &[String], side: Side) -> Book {
        Book {
            me: me.to_ascii_lowercase(),
            entries: Some(eravon_orders::label::all(data, me)),
            related: related_of(data, owners, side),
            seats: seats_here().into_iter().map(|(address, label, role)| Here { address, label, role }).collect(),
        }
    }

    pub fn vouches(&self, to: &str) -> bool {
        let seats: Vec<String> = self.seats.iter().map(|h| h.address.clone()).collect();
        eravon_addrbook::vouched(to, self.list(), &seats)
    }

    pub fn others(&self) -> Vec<&Here> {
        self.seats.iter().filter(|h| !h.address.eq_ignore_ascii_case(&self.me)).collect()
    }

    pub fn list(&self) -> &[Entry] {
        match &self.entries {
            Some(Ok(e)) => e,
            _ => &[],
        }
    }

    pub fn hits(&self, q: &str) -> Vec<Hit> {
        eravon_addrbook::search(self.list(), &self.related, q)
    }

    pub fn rows(&self, q: &str, bad: Option<&(String, String, String)>) -> Out {
        let mut m = vec![("me", Out::S(self.me.clone())), ("q", Out::S(q.to_string()))];
        match &self.entries {
            None => m.push(("entries", Out::Null)),
            Some(Err((n, d))) => m.push(("entries", Out::O(vec![("detail", Out::S(d.clone())), ("name", Out::S(n.clone()))]))),
            Some(Ok(_)) => m.push(("entries", Out::A(self.hits(q).iter().map(hit_out).collect()))),
        }
        m.push(("bad", bad.map_or(Out::Null, |(field, name, said)| Out::O(vec![("field", Out::S(field.clone())), ("name", Out::S(name.clone())), ("said", Out::S(said.clone()))]))));
        m.sort_by(|a, b| a.0.cmp(b.0));
        Out::O(m)
    }
}

pub fn related_out(r: &Related) -> Out {
    let mut m = vec![("chainId", Out::N(r.chain)), ("instance", Out::S(r.instance.clone())), ("number", Out::S(r.number.clone()))];
    if let Some(u) = eravon_literals::constants::explorer_of(r.chain, &r.instance) {
        m.push(("explorer", Out::S(u)));
    }
    m.sort_by(|a, b| a.0.cmp(b.0));
    Out::O(m)
}

pub fn hit_out(h: &Hit) -> Out {
    Out::O(vec![("address", Out::S(h.entry.address.clone())), ("label", Out::S(h.entry.label.clone())), ("orders", Out::A(h.orders.iter().map(related_out).collect()))])
}

pub fn seats_here() -> Vec<(String, String, eravon_vault::roles::Role)> {
    let reg = eravon_vault::register::read().ok().flatten().unwrap_or_default();
    let mut out: Vec<(String, String, eravon_vault::roles::Role)> = Vec::new();
    for row in &reg.rows {
        for role in row.seats() {
            if let Some(k) = row.current(role) {
                let hex = k.hex().to_ascii_lowercase();
                if !out.iter().any(|(a, ..)| *a == hex) {
                    out.push((hex, row.label.clone(), role));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_lists_names_and_a_number_finds_the_party_of_its_order() {
        let b = Book {
            me: "0xme".into(),
            entries: Some(Ok(vec![Entry { address: "0x2222222222222222222222222222222222222222".into(), label: "Wu".into() }])),
            related: vec![Related { address: "0x2222222222222222222222222222222222222222".into(), chain: 8453, instance: "0x1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9f3c".into(), number: eravon_literals::constants::order_number(8453, "0x1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9f3c") }],
            seats: Vec::new(),
        };
        assert_eq!(b.hits("Base · 0x1a2b").len(), 1);
        let Out::O(m) = b.rows("1a2b3c4d", None) else { panic!("an object") };
        let entries = m.iter().find(|(k, _)| *k == "entries").map(|(_, v)| v.clone());
        let Some(Out::A(rows)) = entries else { panic!("entries") };
        assert_eq!(rows.len(), 1, "victim: a seller offline looking up who paid an order by its number");
    }
}
