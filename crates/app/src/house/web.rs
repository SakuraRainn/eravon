use crate::house::act::Said;
use crate::house::i18n::{t, Key};
use crate::house::seller::Tone;
use crate::house::shell::Toast;
use crate::shell::Shell;
use eravon_literals::json::Out;
use eravon_cli::deskops::web::{self as w, Due, Held, LoginLink, ProveLink};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Want {
    Prove(ProveLink),
    Login(LoginLink),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    pub url: String,
    pub opened: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub want: Want,
    pub ids: Vec<Held>,
    pub at: usize,
    pub done: Option<Done>,
}

impl Want {
    pub fn ask(&self) -> &w::Ask {
        match self {
            Want::Prove(l) => &l.ask,
            Want::Login(l) => &l.ask,
        }
    }

    fn refusals(&self) -> (&'static str, &'static str) {
        match self {
            Want::Prove(_) => (w::E_PROVE_LINK_FORM, w::E_PROVE_EXPIRED),
            Want::Login(_) => (w::E_LOGIN_LINK_FORM, w::E_LOGIN_EXPIRED),
        }
    }
}

fn say(sh: &mut Shell, name: &str, fact: &str) {
    let (head, next) = match name {
        w::E_PROVE_LINK_FORM => (Key::PvBad, Key::PvAgain),
        w::E_PROVE_EXPIRED => (Key::PvLate, Key::PvAgain),
        w::E_PROVE_NOT_HELD => (Key::PvNoKey, Key::PvNoKeyNext),
        w::E_LINK_IS_PROVE => (Key::PvNotPay, Key::WebOpenIt),
        w::E_LOGIN_LINK_FORM => (Key::LgBad, Key::LgAgain),
        w::E_LOGIN_EXPIRED => (Key::LgLate, Key::LgAgain),
        w::E_LOGIN_NO_IDENTITY => (Key::LgNoId, Key::LgNoIdNext),
        _ => (Key::LgNotPay, Key::WebOpenIt),
    };
    let detail = if fact.is_empty() { name.to_string() } else { format!("{name} · {fact}") };
    sh.desk.sh.toast(Toast { tone: Tone::Bad, head: t(head), next: t(next), detail: Some(detail) });
}

fn now(sh: &Shell) -> u64 {
    crate::house::post::clock(sh.desk.clock)
}

fn in_time(sh: &mut Shell, want: &Want) -> bool {
    let (form, late) = want.refusals();
    match want.ask().due(now(sh)) {
        Due::Open => return true,
        Due::Late => say(sh, late, ""),
        Due::Far => say(sh, form, ""),
    }
    false
}

pub fn take(sh: &mut Shell, u: &str) {
    let want = match (w::prove_of(u), w::login_of(u)) {
        (Some(Ok(l)), _) => Want::Prove(l),
        (_, Some(Ok(l))) => Want::Login(l),
        (Some(Err(why)), _) => return say(sh, w::E_PROVE_LINK_FORM, why),
        (_, Some(Err(why))) => return say(sh, w::E_LOGIN_LINK_FORM, why),
        (None, None) => return,
    };
    if !in_time(sh, &want) {
        return;
    }
    let ids = w::held(&sh.desk.session);
    let has = |a: &str| ids.iter().position(|h| h.address.eq_ignore_ascii_case(a));
    let card = match &want {
        Want::Prove(l) => match has(&l.address) {
            Some(i) => Card { ids: vec![ids[i].clone()], at: 0, done: None, want },
            None => {
                let a = l.address.clone();
                return say(sh, w::E_PROVE_NOT_HELD, &a);
            }
        },
        Want::Login(_) if ids.is_empty() => return say(sh, w::E_LOGIN_NO_IDENTITY, ""),
        Want::Login(l) => {
            let at = l.address.as_deref().and_then(has).or_else(|| has(&sh.desk.addr)).unwrap_or(0);
            Card { at, done: None, ids, want }
        }
    };
    sh.desk.web = Some(card);
}

pub fn waits_for_a_person(sh: &Shell) -> bool {
    sh.desk.web.as_ref().is_some_and(|c| c.done.as_ref().is_none_or(|d| !d.opened))
}

pub fn kind(text: &str) -> &'static str {
    let t = text.trim();
    match (w::prove_of(t).is_some(), w::login_of(t).is_some()) {
        (true, _) => "prove",
        (_, true) => "login",
        _ => "",
    }
}

pub fn not_a_payment(sh: &mut Shell, text: &str) -> bool {
    let name = match kind(text) {
        "prove" => w::E_LINK_IS_PROVE,
        "login" => w::E_LINK_IS_LOGIN,
        _ => return false,
    };
    say(sh, name, "");
    true
}

pub fn pick(sh: &mut Shell, n: &str) -> Said {
    let card = sh.desk.web.as_mut().filter(|c| c.done.is_none()).ok_or_else(|| "没有打开的确认卡".to_string())?;
    let i = n.parse::<usize>().ok().filter(|i| *i < card.ids.len()).ok_or_else(|| format!("没有第 {n} 个身份"))?;
    card.at = i;
    Ok(card.ids[i].address.clone())
}

pub fn answer(sh: &mut Shell, v: &str) -> Said {
    match sh.desk.opens.clone() {
        Some(open) => answer_by(sh, v, &*open),
        None => answer_by(sh, v, &opened),
    }
}

#[cfg(not(test))]
fn opened(url: &str) -> Result<(), String> {
    crate::house::platform::open_url(url)
}

#[cfg(test)]
pub(crate) static OPENED: std::sync::Mutex<(bool, Vec<String>)> = std::sync::Mutex::new((true, Vec::new()));

#[cfg(test)]
fn opened(url: &str) -> Result<(), String> {
    let mut o = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    o.1.push(url.to_string());
    if o.0 { Ok(()) } else { Err("no browser here".into()) }
}

fn answer_by(sh: &mut Shell, v: &str, open: &dyn Fn(&str) -> Result<(), String>) -> Said {
    let card = sh.desk.web.clone().ok_or_else(|| "没有打开的确认卡".to_string())?;
    match (v, &card.done) {
        ("cancel", _) => sh.desk.web = None,
        ("copy", Some(_)) => {}
        ("again", Some(d)) => {
            let opened = open(&d.url).is_ok();
            sh.desk.web = Some(Card { done: Some(Done { opened, ..d.clone() }), ..card });
        }
        ("go", None) => return go(sh, card, open),
        (v, _) => return Err(format!("这张卡此刻没有这一键:{v}")),
    }
    Ok(v.to_string())
}

fn go(sh: &mut Shell, card: Card, open: &dyn Fn(&str) -> Result<(), String>) -> Said {
    if !in_time(sh, &card.want) {
        sh.desk.web = None;
        return Ok(card.want.refusals().1.to_string());
    }
    let who = &card.ids[card.at];
    let text = match &card.want {
        Want::Prove(l) => w::prove_text(l),
        Want::Login(l) => w::login_text(l, &who.address),
    };
    let sig = match w::signed(&sh.desk.session, &who.address, &text) {
        Ok(s) => s,
        Err(e) => {
            sh.desk.web = None;
            crate::house::post::page::refused(sh, &format!("{}: {}", e.name(), e.detail()));
            return Ok(e.name().to_string());
        }
    };
    let url = match &card.want {
        Want::Prove(l) => w::prove_back(l, &sig),
        Want::Login(l) => w::login_back(l, &who.address, who.seat, &sig),
    };
    let opened = open(&url).is_ok();
    sh.desk.web = Some(Card { done: Some(Done { url, opened }), ..card });
    Ok("go".to_string())
}

pub fn named(h: &Held) -> String {
    let old = if h.old { t(Key::LgOld) } else { String::new() };
    [h.label.clone(), crate::house::post::words::seat_word(h.seat.word()), old].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")
}

pub fn out(sh: &Shell) -> Out {
    let Some(card) = &sh.desk.web else { return Out::Null };
    let (kind, account) = match &card.want {
        Want::Prove(l) => ("prove", l.account.clone()),
        Want::Login(_) => ("login", String::new()),
    };
    Out::O(vec![
        ("account", Out::S(account)),
        ("at", Out::N(card.at as u64)),
        ("done", card.done.as_ref().map_or(Out::Null, |d| Out::O(vec![("opened", Out::B(d.opened)), ("url", Out::S(d.url.clone()))]))),
        ("kind", Out::S(kind.to_string())),
        ("site", Out::S(card.want.ask().site.clone())),
        ("who", Out::A(card.ids.iter().map(|h| Out::O(vec![("address", Out::S(h.address.clone())), ("name", Out::S(named(h)))])).collect())),
    ])
}

pub struct Asked {
    pub login: bool,
    pub site: String,
    pub account: String,
    pub who: String,
    pub address: String,
}

pub fn asked(sh: &Shell, verb: &str, args: &[(String, String)]) -> Option<Asked> {
    let (seat, v) = eravon_cli::verbwire::split(verb).filter(|(_, v)| w::by_hand(v))?;
    let arg = |k: &str| args.iter().find(|(n, _)| n == k).map(|(_, x)| x.trim().to_string());
    let link = arg("link").unwrap_or_default();
    let (login, site, account, address) = match (w::prove_of(&link), w::login_of(&link)) {
        (Some(Ok(l)), _) if v == w::VERBS[0] => (false, l.ask.site, l.account, l.address),
        (_, Some(Ok(l))) if v == w::VERBS[1] => {
            let here = if seat == eravon_cli::seam::SEAT_BUYER { crate::house::shell::Seat::Buyer } else { crate::house::shell::Seat::Seller };
            (true, l.ask.site, String::new(), arg("address").unwrap_or_else(|| crate::house::shell::current_key(&sh.desk.data, here).unwrap_or_default()))
        }
        _ => return None,
    };
    let who = w::held(&sh.desk.session).iter().find(|h| h.address.eq_ignore_ascii_case(&address)).map(named).unwrap_or_default();
    Some(Asked { login, site, account, who, address })
}
