use super::*;
use crate::next::Row;

pub const NEXT_OWED: &str = "nextOwed";
pub const NEXT_TX: &str = "nextTx";
pub const RELIST: &str = "relist";
pub const E_GOODS_NEXT_UNSEEN: &str = "E_GOODS_NEXT_UNSEEN";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub version: u64,
    pub tid: String,
    pub terms: Vec<u8>,
    pub terms_hash: String,
    pub posted: Option<(String, String)>,
    pub outside: Option<u64>,
    pub revoked: bool,
    pub next_tx: Option<String>,
}

pub struct Shelf {
    s: eravon_vault::store::Store,
    me: String,
    owners: Vec<(String, Vec<eravon_store::record::Record>)>,
}

impl Shelf {
    pub fn of(data: &str, me: &str) -> Result<Shelf, Fault> {
        let s = eravon_vault::store::open_read(data)?;
        let mut owners = Vec::new();
        for owner in eravon_vault::store::archive_of(data, me)? {
            match s.list(&owner, Box_::Products) {
                Ok(rows) => owners.push((owner, rows)),
                Err(eravon_store::fault::Fault::Missing(_)) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(Shelf { s, me: me.to_string(), owners })
    }

    fn at(&self, id: &str) -> Option<(&str, &[eravon_store::record::Record], &eravon_store::record::Record)> {
        self.owners.iter().find_map(|(o, rows)| rows.iter().find(|r| r.id == id).map(|r| (o.as_str(), rows.as_slice(), r)))
    }

    pub fn record(&self, id: &str) -> Option<&eravon_store::record::Record> {
        self.at(id).map(|(_, _, r)| r)
    }

    pub fn standing(&self, id: &str) -> Option<Standing> {
        let (owner, rows, rec) = self.at(id)?;
        Some(Standing { current: version_in(rec), all: versions_in(&self.s, owner, rows, id), me: self.me.clone() })
    }

    fn live_links(rows: &[eravon_store::record::Record], id: &str, now: u64) -> Vec<(u64, u64)> {
        let prefix = format!("listing-{id}-v");
        let number = |r: &eravon_store::record::Record, k: &str| r.field(k).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        rows.iter()
            .filter(|r| r.kind == Kind::Payload && r.id.starts_with(&prefix) && r.field(field::LINK).is_some() && r.field(field::POSTED_TX).is_some())
            .map(|r| (number(r, field::VERSION), number(r, field::EXPIRY)))
            .filter(|(_, e)| *e >= now)
            .collect()
    }

    pub fn first_expiry(&self, id: &str, now: u64) -> u64 {
        let Some((_, rows, _)) = self.at(id) else { return 0 };
        Shelf::live_links(rows, id, now).into_iter().max_by_key(|(v, _)| *v).map_or(0, |(_, e)| e)
    }

    pub fn by_terms(&self, data: &str, hashes: &[&str]) -> Option<Draft> {
        super::view::by_terms_in(&self.s, &self.owners, data, &self.me, hashes)
    }

    pub fn has_live_link(&self, owner: &str, id: &str, now: u64) -> bool {
        self.owners.iter().find(|(o, _)| o == owner).is_some_and(|(_, rows)| !Shelf::live_links(rows, id, now).is_empty())
    }
}

pub struct Standing {
    current: u64,
    all: Vec<Version>,
    me: String,
}

impl Standing {
    fn now(&self) -> Option<&Version> {
        self.all.iter().find(|v| v.version == self.current)
    }

    pub fn signed_by_me(&self) -> bool {
        self.now().and_then(|v| eravon_terms::doc::terms(&v.terms).ok()).is_none_or(|t| t.seller_key.eq_ignore_ascii_case(&self.me))
    }

    pub fn content_kept(&self) -> bool {
        let Some(new) = self.now() else { return true };
        let Some(old) = self.all.iter().filter(|v| v.version < self.current && v.posted.is_some() && !v.revoked).max_by_key(|v| v.version) else { return true };
        same(old, new, &[])
    }

    pub fn superseded(self) -> Vec<Version> {
        let current = self.current;
        self.all.into_iter().filter(|v| v.version < current && v.posted.is_some() && !v.revoked && v.next_tx.is_some()).collect()
    }

    pub fn has_superseded(&self) -> bool {
        self.all.iter().any(|v| v.version < self.current && v.posted.is_some() && !v.revoked && v.next_tx.is_some())
    }
}

fn version_in(rec: &eravon_store::record::Record) -> u64 {
    rec.field(field::VERSION).and_then(|x| x.parse().ok()).unwrap_or(0)
}

pub fn payable(data: &str, me: &str, id: &str, now: u64) -> Result<Vec<Version>, Fault> {
    Ok(versions(data, me, id)?.into_iter().filter(|v| !v.revoked && v.outside.is_some_and(|until| until >= now)).collect())
}

pub fn versions(data: &str, me: &str, id: &str) -> Result<Vec<Version>, Fault> {
    let s = eravon_vault::store::open_read(data)?;
    let owner = super::view::owner_in(&s, data, me, id)?;
    let rows = match s.list(&owner, Box_::Products) {
        Ok(r) => r,
        Err(eravon_store::fault::Fault::Missing(_)) => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    Ok(versions_in(&s, &owner, &rows, id))
}

fn versions_in(s: &eravon_vault::store::Store, owner: &str, rows: &[eravon_store::record::Record], id: &str) -> Vec<Version> {
    let prefix = format!("terms-{id}-v");
    let mut out = Vec::new();
    for r in rows.iter().filter(|r| r.kind == Kind::TermsDocument && r.id.starts_with(&prefix)) {
        let Some(version) = r.id[prefix.len()..].parse::<u64>().ok() else { continue };
        let Ok(terms) = s.part(owner, Box_::Products, &r.id, PART_TERMS) else { continue };
        let listing = rows.iter().find(|l| l.kind == Kind::Payload && l.id == listing_id(id, version));
        let posted = listing.and_then(|l| Some((l.field(field::POSTED_TX)?.to_string(), l.field(field::POSTED_HASH)?.to_string())));
        let outside = listing.filter(|l| l.field(field::POSTED_TX).is_some()).map(|l| l.field(field::EXPIRY).and_then(|x| x.parse().ok()).or_else(|| eravon_terms::doc::terms(&terms).ok().map(|t| t.expiry)).unwrap_or(0));
        out.push(Version {
            version,
            outside,
            tid: r.id.clone(),
            terms,
            terms_hash: r.field(field::TERMS_HASH).unwrap_or_default().to_ascii_lowercase(),
            posted,
            revoked: r.field(field::REVOKED).is_some(),
            next_tx: r.field(NEXT_TX).filter(|x| !x.is_empty()).map(str::to_string),
        });
    }
    out.sort_by_key(|v| v.version);
    out
}

fn same(old: &Version, new: &Version, _keys: &[String]) -> bool {
    match (eravon_terms::doc::terms(&old.terms), eravon_terms::doc::terms(&new.terms)) {
        (Ok(a), Ok(b)) => crate::next::same_content(&a, &b),
        _ => false,
    }
}

pub fn row_of(all: &[Version], current: u64, keys: &[String]) -> Option<Row> {
    let new = all.iter().find(|v| v.version == current)?;
    let (tx, hash) = new.posted.clone()?;
    let old = all.iter().filter(|v| v.version < current && v.posted.is_some() && !v.revoked && v.next_tx.is_none()).max_by_key(|v| v.version)?;
    let nonce = eravon_terms::doc::terms(&new.terms).ok()?.nonce;
    same(old, new, keys).then(|| Row { from: old.terms_hash.clone(), to: new.terms_hash.clone(), nonce, tx, hash })
}

pub fn after_post(c: &Ctx<'_>, id: &str) -> Result<Option<Row>, Fault> {
    let keys = eravon_vault::store::keys_of(c.data, c.me)?;
    let s = eravon_vault::store::open_read(c.data)?;
    let owner = super::view::owner_in(&s, c.data, c.me, id)?;
    let rec = s.get(&owner, Box_::Products, id)?;
    drop(s);
    let current: u64 = rec.field(field::VERSION).and_then(|x| x.parse().ok()).unwrap_or(0);
    let Some(row) = row_of(&versions(c.data, c.me, id)?, current, &keys) else { return Ok(None) };
    let mut owed = crate::next::rows_of_text(rec.field(NEXT_OWED).unwrap_or_default());
    if !owed.iter().any(|r| r.from == row.from && r.to == row.to) {
        owed.push(row.clone());
    }
    let w = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let rec = w.get(&owner, Box_::Products, id)?;
    let mut fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| k != NEXT_OWED).cloned().collect();
    fields.push((NEXT_OWED.to_string(), crate::next::rows_text(&owed)));
    w.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
    Ok(Some(row))
}

pub fn owed(data: &str, me: &str, chain: u64) -> Result<Vec<(String, Vec<Row>)>, Fault> {
    let s = eravon_vault::store::open_read(data)?;
    let mut out = Vec::new();
    for r in list(data, me, "")?.into_iter().filter(|r| r.chain == chain) {
        let owner = super::view::owner_in(&s, data, me, &r.id)?;
        let Ok(rec) = s.get(&owner, Box_::Products, &r.id) else { continue };
        let rows = crate::next::rows_of_text(rec.field(NEXT_OWED).unwrap_or_default());
        if !rows.is_empty() {
            out.push((r.id.clone(), rows));
        }
    }
    Ok(out)
}

pub fn next_call(chain: u64, seller: &str, rows: &[Row], sign: impl FnOnce(&[u8; 32]) -> Result<String, (String, String)>) -> Result<(eravon_standard::call::Call, Vec<u8>), Fault> {
    let board = eravon_literals::constants::BOARD;
    let doc = crate::next::doc(chain, board, rows, sign).map_err(|(name, detail)| Fault::Chain { name, detail })?;
    let call = eravon_standard::call::post(board, &crate::next::key(seller), &doc).map_err(|f| Fault::Chain { name: f.name(), detail: f.detail() })?;
    Ok((call, doc))
}

pub const NEXT_SENT: &str = "nextSent";

pub fn batch_of(owed: &[(String, Vec<Row>)]) -> Vec<(String, Vec<Row>)> {
    let mut out: Vec<(String, Vec<Row>)> = Vec::new();
    let mut n = 0;
    for (id, rows) in owed {
        if n > 0 && n + rows.len() > crate::next::ROWS_MAX {
            break;
        }
        n += rows.len();
        out.push((id.clone(), rows.clone()));
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Landed {
    Seen,
    Waiting,
    Void,
}

fn landed_of<T: eravon_chain::transport::Transport>(t: &T, table: &eravon_chain::endpoints::Table, seller: &str, tx: &str, hash: &[u8; 32]) -> Result<Landed, Fault> {
    let chain = |e: eravon_chain::fault::Fault| Fault::Chain { name: e.name().to_string(), detail: e.detail() };
    let seen = eravon_scan::board::by_tx(t, table, tx, hash).map_err(|e| Fault::Chain { name: e.name(), detail: e.detail() })?;
    if let Some(p) = seen.iter().find(|p| p.key == crate::next::key(seller)) {
        eravon_scan::floor::landed_here(table.on, p.block, table);
        return Ok(Landed::Seen);
    }
    let receipt = eravon_chain::read::read_agreed(t, table, eravon_chain::seam::M_GET_RECEIPT, vec![eravon_literals::json::Out::S(tx.to_string())]).map_err(chain)?;
    if !matches!(receipt.value, eravon_chain::json_in::In::Null) {
        if let Some(block) = receipt.value.get("blockNumber").and_then(|x| x.as_str()).and_then(|x| eravon_chain::seam::read_quantity(x).ok()) {
            eravon_scan::floor::landed_here(table.on, block, table);
        }
        return Ok(Landed::Void);
    }
    let (known, _) = eravon_chain::read::transaction(t, table, tx).map_err(chain)?;
    Ok(if matches!(known, eravon_chain::json_in::In::Null) { Landed::Void } else { Landed::Waiting })
}

fn sent_of(c: &Ctx<'_>, owed: &[(String, Vec<Row>)]) -> Result<Option<(String, String, Vec<Row>)>, Fault> {
    let s = eravon_vault::store::open_read(c.data)?;
    for (id, _) in owed {
        let owner = super::view::owner_in(&s, c.data, c.me, id)?;
        let Ok(rec) = s.get(&owner, Box_::Products, id) else { continue };
        if let Some(t) = rec.field(NEXT_SENT) {
            let mut p = t.splitn(3, '|');
            if let (Some(tx), Some(hash), Some(rows)) = (p.next(), p.next(), p.next()) {
                return Ok(Some((tx.to_string(), hash.to_string(), crate::next::rows_of_text(&rows.replace(',', ";")))));
            }
        }
    }
    Ok(None)
}

fn keep_sent(c: &Ctx<'_>, owed: &[(String, Vec<Row>)], sent: Option<(&str, &str, &[Row])>) -> Result<(), Fault> {
    let w = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    for (id, _) in owed {
        let owner = super::view::owner_in(&w, c.data, c.me, id)?;
        let rec = w.get(&owner, Box_::Products, id)?;
        let mut fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| k != NEXT_SENT).cloned().collect();
        if let Some((tx, hash, rows)) = sent {
            fields.push((NEXT_SENT.to_string(), format!("{tx}|{hash}|{}", crate::next::rows_text(rows).replace(';', ","))));
        }
        w.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
    }
    Ok(())
}

fn carried_by(owed: &[(String, Vec<Row>)], rows: &[Row]) -> Vec<(String, Vec<Row>)> {
    owed.iter().filter(|(_, r)| r.iter().all(|x| rows.contains(x))).cloned().collect()
}

pub fn post_next(c: &Ctx<'_>, sender: &mut dyn Sender) -> Result<Option<String>, Fault> {
    crate::mark::mark(crate::mark::FEATURE);
    let owed = owed(c.data, c.me, c.chain)?;
    if owed.is_empty() {
        return Ok(None);
    }
    let (rt, table) = c.route.clone().map_err(|(name, detail)| Fault::Chain { name, detail })?;
    if let Some((tx, hash, rows)) = sent_of(c, &owed)? {
        let digest: [u8; 32] = eravon_galeed::hexform::decode_digits(hash.trim_start_matches("0x").as_bytes()).and_then(|b| b.try_into().ok()).unwrap_or([0; 32]);
        match landed_of(&rt, &table, c.me, &tx, &digest)? {
            Landed::Seen => {
                let done = carried_by(&owed, &rows);
                next_landed(c, &done, &tx)?;
                keep_sent(c, &owed, None)?;
                return Ok(Some(tx));
            }
            Landed::Waiting => return Err(Fault::Chain { name: E_GOODS_NEXT_UNSEEN.into(), detail: format!("transaction {tx} is not in a block yet; it is read again before anything is sent") }),
            Landed::Void => keep_sent(c, &owed, None)?,
        }
    }
    let batch = batch_of(&owed);
    let rows: Vec<Row> = batch.iter().flat_map(|(_, r)| r.iter().cloned()).collect();
    let (call, doc) = next_call(c.chain, c.me, &rows, |d| crate::sign::sign_next(c.signer, d))?;
    let digest = eravon_galeed::hash::sha256(&doc);
    let tx = match sender.send(&call) {
        Ok(tx) => tx,
        Err((name, detail)) => {
            if let Some(tx) = sender.sent() {
                keep_sent(c, &batch, Some((&tx, &eravon_galeed::hash::hex_encode(&digest), &rows)))?;
            }
            return Err(Fault::Unsent { name, detail });
        }
    };
    keep_sent(c, &batch, Some((&tx, &eravon_galeed::hash::hex_encode(&digest), &rows)))?;
    if landed_of(&rt, &table, c.me, &tx, &digest)? != Landed::Seen {
        return Err(Fault::Chain { name: E_GOODS_NEXT_UNSEEN.into(), detail: format!("transaction {tx} carries no successor record yet; it is read again before anything is sent") });
    }
    next_landed(c, &batch, &tx)?;
    keep_sent(c, &batch, None)?;
    Ok(Some(tx))
}


fn next_landed(c: &Ctx<'_>, owed: &[(String, Vec<Row>)], tx: &str) -> Result<(), Fault> {
    let w = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    for (id, rows) in owed {
        let owner = super::view::owner_in(&w, c.data, c.me, id)?;
        let rec = w.get(&owner, Box_::Products, id)?;
        let fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| k != NEXT_OWED).cloned().collect();
        w.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
        for r in rows {
            let prefix = format!("terms-{id}-v");
            for t in w.list(&owner, Box_::Products)?.into_iter().filter(|t| t.kind == Kind::TermsDocument && t.id.starts_with(&prefix) && t.field(field::TERMS_HASH).is_some_and(|h| h.eq_ignore_ascii_case(&r.from))) {
                let mut f: Vec<(String, String)> = t.fields.iter().filter(|(k, _)| k != NEXT_TX).cloned().collect();
                f.push((NEXT_TX.to_string(), tx.to_string()));
                w.put(&owner, Kind::TermsDocument, &t.id, &f, &[], c.now)?;
            }
        }
    }
    Ok(())
}

fn standing(data: &str, me: &str, id: &str) -> Result<Standing, Fault> {
    Ok(Standing { current: version_in(&record(data, me, id)?), all: versions(data, me, id)?, me: me.to_string() })
}

pub fn superseded(data: &str, me: &str, id: &str) -> Result<Vec<Version>, Fault> {
    Ok(standing(data, me, id)?.superseded())
}

pub const RELIST_DONE: &str = "relistDone";
pub const RELIST_FAULT: &str = "relistFault";
pub const CARRIED: [&str; 5] = [RELIST, RELIST_DONE, NEXT_OWED, RELIST_FAULT, NEXT_SENT];

pub const RELIST_ONLY: [&str; 3] = [RELIST, RELIST_DONE, RELIST_FAULT];

pub fn keep_fault(c: &Ctx<'_>, id: &str, fault: Option<&(String, String)>) -> Result<(), Fault> {
    let w = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let owner = super::view::owner_in(&w, c.data, c.me, id)?;
    let rec = w.get(&owner, Box_::Products, id)?;
    let text = fault.map(|(n, d)| format!("{n}|{d}"));
    if rec.field(RELIST_FAULT).map(str::to_string) == text {
        return Ok(());
    }
    let mut fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| k != RELIST_FAULT).cloned().collect();
    if let Some(t) = text {
        fields.push((RELIST_FAULT.to_string(), t));
    }
    w.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
    Ok(())
}

pub fn fault_of(r: &eravon_store::record::Record) -> Option<(String, String)> {
    let (n, d) = r.field(RELIST_FAULT)?.split_once('|')?;
    Some((n.to_string(), d.to_string()))
}

pub fn listing_call(data: &str, me: &str, id: &str, version: u64) -> Option<eravon_standard::call::Call> {
    let s = eravon_vault::store::open_read(data).ok()?;
    let owner = super::view::owner_in(&s, data, me, id).ok()?;
    let listing = s.part(&owner, Box_::Products, &listing_id(id, version), PART_LISTING).ok()?;
    let t = s.get(&owner, Box_::Products, &format!("terms-{id}-v{version}")).ok()?;
    let h = eravon_standard::order::b32_of("termsHash", t.field(field::TERMS_HASH)?).ok()?;
    crate::link::post_call(&h, &listing).ok()
}

pub fn estimate_calls(data: &str, me: &str, id: &str) -> (Option<eravon_standard::call::Call>, Option<eravon_standard::call::Call>) {
    let Ok(all) = versions(data, me, id) else { return (None, None) };
    let current = record(data, me, id).ok().and_then(|r| r.field(field::VERSION).and_then(|x| x.parse::<u64>().ok())).unwrap_or(0);
    let post = listing_call(data, me, id, current).or_else(|| all.iter().rev().filter(|v| v.posted.is_some()).find_map(|v| listing_call(data, me, id, v.version)));
    let revoke = all.iter().rev().find(|v| v.posted.is_some() && !v.revoked).and_then(|v| {
        let t = eravon_terms::doc::terms(&v.terms).ok()?;
        eravon_standard::call::revoke(&t.logic, &t.seller_key, &t.terms_hash).ok()
    });
    (post, revoke)
}

pub fn mark_done(c: &Ctx<'_>, id: &str) -> Result<(), Fault> {
    let w = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let owner = super::view::owner_in(&w, c.data, c.me, id)?;
    let rec = w.get(&owner, Box_::Products, id)?;
    if rec.field(RELIST_DONE).is_some() || rec.field(RELIST).is_none() {
        return Ok(());
    }
    let mut fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| k != RELIST_DONE).cloned().collect();
    fields.push((RELIST_DONE.to_string(), c.now.to_string()));
    w.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
    Ok(())
}

pub fn done_at(r: &eravon_store::record::Record) -> Option<u64> {
    r.field(RELIST_DONE).and_then(|x| x.parse().ok())
}

pub fn reasons_of(r: &eravon_store::record::Record) -> Vec<String> {
    r.field(RELIST).unwrap_or_default().split(',').filter(|x| !x.is_empty()).map(str::to_string).collect()
}

pub fn keep_reasons(c: &Ctx<'_>, id: &str, reasons: &[String]) -> Result<(), Fault> {
    let w = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let owner = super::view::owner_in(&w, c.data, c.me, id)?;
    let rec = w.get(&owner, Box_::Products, id)?;
    let done = done_at(&rec).is_some();
    let mut had = if done { Vec::new() } else { reasons_of(&rec) };
    for r in reasons {
        if !had.contains(r) {
            had.push(r.clone());
        }
    }
    if !done && had == reasons_of(&rec) {
        return Ok(());
    }
    let mut fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| k != RELIST && k != RELIST_DONE).cloned().collect();
    fields.push((RELIST.to_string(), had.join(",")));
    w.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
    Ok(())
}

pub fn clear_reasons(c: &Ctx<'_>, id: &str) -> Result<(), Fault> {
    let w = eravon_vault::store::open_write(c.data, c.writer, c.now)?;
    let owner = super::view::owner_in(&w, c.data, c.me, id)?;
    let rec = w.get(&owner, Box_::Products, id)?;
    if rec.field(RELIST).is_none() && rec.field(RELIST_DONE).is_none() {
        return Ok(());
    }
    let fields: Vec<(String, String)> = rec.fields.iter().filter(|(k, _)| k != RELIST && k != RELIST_DONE).cloned().collect();
    w.put(&owner, Kind::Product, id, &fields, &[], c.now)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(version: u64, posted: bool, revoked: bool) -> Version {
        let terms = crate::next::tests::sample().replace("\"nonce\":7", &format!("\"nonce\":{}", 6 + version)).into_bytes();
        Version { version, tid: format!("terms-p-v{version}"), terms, terms_hash: format!("0x{:064x}", version), posted: posted.then(|| (format!("0x{:064x}", 100 + version), format!("0x{:064x}", 200 + version))), outside: posted.then_some(u64::MAX), revoked, next_tx: None }
    }

    #[test]
    fn a_successor_row_names_the_last_posted_version_and_only_a_posted_new_one() {
        let all = vec![v(1, true, false), v(2, false, false), v(3, true, false)];
        let r = row_of(&all, 3, &[]).expect("version 3 follows version 1");
        assert_eq!((r.from.as_str(), r.to.as_str(), r.nonce, r.tx.as_str()), (all[0].terms_hash.as_str(), all[2].terms_hash.as_str(), 9, all[2].posted.as_ref().map(|p| p.0.as_str()).unwrap_or_default()));
        assert_eq!(row_of(&[v(1, true, false), v(2, false, false)], 2, &[]), None, "nothing is owed before the new version is on the board");
        assert_eq!(row_of(&[v(1, true, true), v(2, true, false)], 2, &[]), None, "a version taken down is no longer the one links lead from");
        let mut sent = v(1, true, false);
        sent.next_tx = Some("0xabc".into());
        assert_eq!(row_of(&[sent, v(2, true, false)], 2, &[]), None, "a row already on the board is not owed again");
        let mut edited = v(2, true, false);
        edited.terms = String::from_utf8(edited.terms).unwrap().replace("One illustration", "Two illustration").into_bytes();
        assert_eq!(row_of(&[v(1, true, false), edited], 2, &[]), None, "victim: a buyer of the old product led to a product the seller changed");
    }

    #[test]
    fn rows_owed_past_one_record_go_in_records_of_at_most_its_bound_and_a_landed_one_settles_only_its_rows() {
        let r = |i: u64| Row { from: format!("0x{:064x}", i), to: format!("0x{:064x}", i + 1000), nonce: i + 2, tx: format!("0x{:064x}", 7), hash: format!("0x{:064x}", 8) };
        let owed: Vec<(String, Vec<Row>)> = (0..300u64).map(|i| (format!("p{i}"), vec![r(i)])).collect();
        let first = batch_of(&owed);
        assert_eq!(first.len(), crate::next::ROWS_MAX, "victim: a seller with more than 256 products on one chain whose successor record is never sent");
        assert!(next_call(10, "0x00000000000000000000000000000000000000a1", &first.iter().flat_map(|(_, x)| x.clone()).collect::<Vec<_>>(), |_| Ok(format!("0x{}", "1b".repeat(65)))).is_ok());
        let rows: Vec<Row> = first.iter().flat_map(|(_, x)| x.clone()).collect();
        assert_eq!(carried_by(&owed, &rows).len(), crate::next::ROWS_MAX, "a record that landed settles the products it carried and no others");
        assert_eq!(batch_of(&owed[..3]).len(), 3);
    }
}
