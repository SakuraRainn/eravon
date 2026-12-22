use eravon_literals::json::Out;

use super::face::{amount, obj, opt, s, section};
use crate::house::buyer_home::BHome;
use crate::house::buyer_orders::BRow;
use crate::house::i18n::{filln, get, library, Key, Lang};

pub enum NoteGo {
    Order(String),
    Goods,
    Relist(String, Option<String>),
    Identity(String),
    Flow(String),
}

pub fn note_go(n: &eravon_home::notes::Note) -> Option<(&'static str, NoteGo)> {
    use eravon_home::notes::Kind;
    match n.kind {
        Kind::Link if n.instance.is_empty() => Some(("home.goGoods", NoteGo::Goods)),
        Kind::Relist => {
            let (reason, cand) = crate::house::seller::relist::subject_parts(&n.subject);
            Some(("home.goGoods", NoteGo::Relist(reason, cand)))
        }
        Kind::Identity => n.key.strip_prefix(crate::house::buyer_home::OTHER_KEY).map(|id| ("home.goIdentity", NoteGo::Identity(id.to_string()))),
        Kind::Claim => Some(("home.goWallet", NoteGo::Flow(n.flow.clone()))),
        _ if !n.instance.is_empty() => Some(("home.goOrder", NoteGo::Order(n.instance.clone()))),
        _ => None,
    }
}

pub fn note_line(lang: Lang, n: &eravon_home::notes::Note) -> String {
    let say = library(lang, &n.say);
    if n.instance.is_empty() || n.subject.is_empty() {
        return say;
    }
    say
}

pub fn note_sub(n: &eravon_home::notes::Note) -> String {
    if n.instance.is_empty() || n.say.contains(&n.subject) { String::new() } else { n.subject.clone() }
}

pub fn open_notes<'a>(notes: &'a [eravon_home::notes::Note], marks: &[(String, bool, bool)]) -> Vec<&'a eravon_home::notes::Note> {
    eravon_home::notes::open(notes, marks)
}

pub fn short_line(sh: &crate::shell::Shell, h: &BHome) -> Option<String> {
    chains_short(sh, &h.short)
}

pub fn chains_short(sh: &crate::shell::Shell, short: &[u64]) -> Option<String> {
    (!short.is_empty()).then(|| filln(Key::HomeChainsShort, &[&short.iter().map(|c| sh.house_chain_named(*c)).collect::<Vec<_>>().join(&crate::house::i18n::t(Key::ListJoin))]))
}

pub fn active_sub(h: &BHome, syncing: bool, short: Option<&String>, lang: Lang) -> String {
    let unread = matches!(&h.active, Some(Err(e)) if super::order::unread(&e.name));
    if unread {
        return super::order::unread_word(syncing);
    }
    if let Some(s) = short {
        return s.clone();
    }
    format!("{} {}", eravon_home::notes::orders_to_handle(h.notes.as_ref().and_then(|r| r.as_deref().ok()).unwrap_or_default(), &h.marks), get(lang, Key::HomeTodo).0)
}

pub fn done_sub(short: Option<&String>, lang: Lang) -> String {
    short.cloned().unwrap_or_else(|| get(lang, Key::OrdersWordLapsed).0)
}

pub fn row_name(r: &BRow) -> String {
    if r.product.is_empty() { r.row.number.clone() } else { r.product.clone() }
}

pub fn act_item(a: &eravon_home::activity::Act) -> String {
    const LONG: usize = 10;
    let name = a.product.trim();
    if name.is_empty() {
        return a.order.clone();
    }
    let head: String = name.chars().take(LONG).collect();
    if name.chars().count() > LONG { format!("\u{201c}{head}\u{2026}\u{201d}") } else { format!("\u{201c}{head}\u{201d}") }
}

pub fn act_phone_line(lang: Lang, a: &eravon_home::activity::Act) -> String {
    let event = match &a.unread {
        Some(_) => get(lang, Key::HomeActUnread).0,
        None => library(lang, &a.say),
    };
    format!("{} {event}", act_item(a))
}

pub fn act_line(lang: Lang, a: &eravon_home::activity::Act) -> String {
    match &a.unread {
        Some((n, d)) => format!("{} {}{}", a.order, get(lang, Key::HomeActUnread).0, crate::house::refusal::line(lang, n, d)),
        None => format!("{} {}", a.order, library(lang, &a.say)),
    }
}

fn act_row(lang: Lang, a: &eravon_home::activity::Act) -> Out {
    obj(vec![
        ("at", s(if a.unread.is_some() { String::new() } else { super::figure::short_at(a.at) })),
        ("bad", Out::B(a.unread.is_some())),
        ("line", s(act_phone_line(lang, a))),
        ("minute", s(if a.at > 0 { eravon_orders::when::minute(a.at) } else { String::new() })),
        ("order", s(a.order.clone())),
        ("tx", s(a.tx.clone())),
    ])
}

fn acts_out(lang: Lang, all: &[eravon_home::activity::Act], f: &crate::house::home::Find) -> Out {
    let (rows, said) = match crate::house::home::found(lang, all, f) {
        Ok(v) => (v.into_iter().map(|a| act_row(lang, a)).collect(), Out::Null),
        Err(e) => (Vec::new(), super::face::said(lang, &e)),
    };
    obj(vec![
        ("from", s(f.from.clone())),
        ("hint", s(get(lang, Key::HomeActsHint).0)),
        ("q", s(f.q.clone())),
        ("range", s(super::figure::range_said(lang, &f.from, &f.to))),
        ("rows", Out::A(rows)),
        ("said", said),
        ("to", s(f.to.clone())),
    ])
}

pub fn fresh(sh: &crate::shell::Shell) -> Option<&BHome> {
    sh.desk.sh.buyer_home.as_ref().filter(|h| h.fresh_for(&sh.desk.addr))
}

pub fn page_state(sh: &crate::shell::Shell) -> Option<(&'static str, String, String)> {
    let lang = crate::lang::lang();
    if sh.desk.addr.is_empty() || sh.anchor.is_none() {
        return Some(("noKey", get(lang, Key::ChipNoKey).0, get(lang, Key::PageFirstRun).0));
    }
    if sh.home.is_none() {
        return Some(("noHome", get(lang, Key::FaultWhatNoHome).0, get(lang, Key::SetChangeHome).0));
    }
    None
}

fn order_row(r: &BRow, lang: Lang) -> Out {
    let (say, shade) = super::order::row_pill(r, lang, super::order::Past::Unsaid);
    let turn = r.row.status.as_ref().ok().map(|st| super::order::turn_word(st.word, lang)).unwrap_or_default();
    obj(vec![
        ("amount", amount(&crate::house::coin::pair(r.row.chain_id, lang, &r.row.amount, r.row.decimals, &r.row.token))),
        ("deadline", s(if r.row.deadline == 0 { String::new() } else { super::figure::day_or(r.row.deadline) })),
        ("instance", s(r.row.instance.clone())),
        ("name", s(row_name(r))),
        ("readOnly", Out::B(r.access == eravon_after::act::Access::ByCall)),
        ("say", s(say)),
        ("seller", s(eravon_orders::table::short(&r.seller))),
        ("shade", s(shade.word())),
        ("turn", s(turn)),
    ])
}

fn note_row(lang: Lang, n: &eravon_home::notes::Note) -> Out {
    let go = match note_go(n).map(|(_, g)| g) {
        Some(NoteGo::Order(i)) => obj(vec![("instance", s(i)), ("to", s("order"))]),
        Some(NoteGo::Identity(id)) => obj(vec![("identity", s(id)), ("to", s("identity"))]),
        Some(NoteGo::Flow(id)) => obj(vec![("flow", s(id)), ("to", s("wallet"))]),
        Some(NoteGo::Relist(reason, cand)) => obj(vec![("candidate", opt(cand)), ("reason", s(reason)), ("to", s("relist"))]),
        Some(NoteGo::Goods) | None => Out::Null,
    };
    obj(vec![
        ("go", go),
        ("flow", s(n.flow.clone())),
        ("keeps", Out::B(n.kind.keeps())),
        ("key", s(n.key.clone())),
        ("kind", s(n.kind.word())),
        ("line", s(note_line(lang, n))),
        ("sub", s(note_sub(n))),
    ])
}

pub fn shown(sh: &crate::shell::Shell) -> Vec<(&'static str, Out)> {
    let lang = crate::lang::lang();
    if let Some((state, head, go)) = page_state(sh) {
        return vec![("state", s(state)), ("stateSay", obj(vec![("go", s(go)), ("head", s(head))]))];
    }
    let Some(h) = fresh(sh) else { return vec![("state", s("loading"))] };
    if h.stopped {
        return vec![("state", s("locked")), ("stateSay", obj(vec![("go", s(String::new())), ("head", s(get(lang, Key::PinLockedTitle).0))]))];
    }
    let syncing = sh.house_in_flight(crate::task::Kind::Sync);
    let short = short_line(sh, h);
    let (balance, sub) = super::order::home_balance(h, syncing, lang);
    let name = sh.identities.as_ref().and_then(|r| r.now()).map(|(row, _)| crate::house::notice::applied::id_name(row));
    let notes: Vec<Out> = match &h.notes {
        Some(Ok(v)) => open_notes(v, &h.marks).into_iter().map(|n| note_row(lang, n)).collect(),
        _ => Vec::new(),
    };
    let all: &[eravon_home::activity::Act] = match &h.activity {
        Some(Ok(v)) => v,
        _ => &[],
    };
    let acts: Vec<Out> = crate::house::home::top(all).iter().map(|a| act_row(lang, a)).collect();
    vec![
        ("active", obj(vec![("figure", s(super::order::home_count(&h.active, lang))), ("short", Out::B(short.is_some())), ("sub", s(active_sub(h, syncing, short.as_ref(), lang)))])),
        ("activity", obj(vec![("more", Out::B(crate::house::home::more(all))), ("rows", Out::A(acts)), ("section", section(lang, &h.activity, syncing))])),
        ("acts", sh.desk.acts.as_ref().map_or(Out::Null, |f| acts_out(lang, all, f))),
        ("badge", Out::N(h.badge)),
        ("balance", Out::A(balance.into_iter().map(|(f, u)| Out::A(vec![s(f), s(u)])).collect())),
        ("balanceSub", s(sub)),
        ("balanceTitle", s(match &name {
            Some(n) => format!("{} · {n}", get(lang, Key::PlStepBalance).0),
            None => get(lang, Key::PlStepBalance).0,
        })),
        ("done", obj(vec![("figure", s(super::order::home_count(&h.done, lang))), ("short", Out::B(short.is_some())), ("sub", s(done_sub(short.as_ref(), lang)))])),
        ("name", opt(name)),
        ("notes", obj(vec![("rows", Out::A(notes)), ("section", section(lang, &h.notes, syncing))])),
        ("orders", Out::A(h.orders.iter().map(|r| order_row(r, lang)).collect())),
        ("state", s("ready")),
    ]
}

#[cfg(test)]
mod act_item_tests {
    use eravon_home::activity::Act;

    fn act(product: &str, order: &str) -> Act {
        Act { at: 1, block: 1, tx_index: None, pos: 0, order: order.into(), product: product.into(), say: "部署".into(), tx: "0x01".into(), unread: None }
    }

    #[test]
    fn a_phone_activity_line_leads_with_the_product_cut_at_ten_characters() {
        assert_eq!(super::act_item(&act("一二三四五六七八九十", "SEP-1")), "\u{201c}一二三四五六七八九十\u{201d}", "ten characters stand whole");
        assert_eq!(super::act_item(&act("一二三四五六七八九十十一", "SEP-1")), "\u{201c}一二三四五六七八九十\u{2026}\u{201d}", "victim: a phone buyer whose long product name pushes the event off the line");
        assert_eq!(super::act_item(&act("Wireless headphones", "SEP-1")), "\u{201c}Wireless h\u{2026}\u{201d}");
        assert_eq!(super::act_item(&act("  ", "SEP-202612-001")), "SEP-202612-001", "no product name: the order number stands in");
        let line = super::act_phone_line(crate::house::i18n::Lang::Zh, &act("耳机", "SEP-202612-001"));
        assert!(line.starts_with("\u{201c}耳机\u{201d} ") && !line.contains("SEP-202612-001"), "victim: a phone buyer reading a string of order numbers instead of what was bought: {line}");
    }
}
