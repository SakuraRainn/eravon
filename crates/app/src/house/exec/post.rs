use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::landed::Landed;
use crate::house::post::ops::{self, CaseRef};
use crate::house::post::held;
use crate::house::post::page::{self, Ask, Done};
use crate::house::shell::Seat;
use crate::shell::Shell;
use crate::task::Kind;
use eravon_literals::json::Out;

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    if !a.step.posts() {
        return None;
    }
    if a.step == Step::MsgList && a.opt(page::QUIET) != Some("true") && !sh.desk.one_act {
        kept_first(sh, a);
    }
    if matches!(a.step, Step::MsgSend | Step::MsgSendFile) && !sh.desk.one_act {
        return Some(sent_in_turn(sh, a));
    }
    if sh.tasks.in_flight(Kind::Post) {
        let slip = sh.desk.slip_on(Kind::Post);
        sh.desk.post.queue(a.clone(), slip);
        return Some(Ok(a.step.name().to_string()));
    }
    Some(go(sh, a))
}

pub const ENTER_ONLY: &str = "queue";

pub(crate) fn next_queued(sh: &mut Shell) {
    turns(sh, Kind::PostSend, |p| &mut p.sends, send);
    turns(sh, Kind::Post, |p| &mut p.queued, go);
}

fn turns(sh: &mut Shell, kind: Kind, of: fn(&mut page::Page) -> &mut std::collections::VecDeque<page::Waiting>, take: fn(&mut Shell, &Act) -> Said) {
    while !sh.tasks.in_flight(kind) {
        let Some(page::Waiting { act: a, slip }) = of(&mut sh.desk.post).pop_front() else { return };
        let quiet = a.opt(page::QUIET) == Some("true");
        let was = std::mem::replace(&mut sh.desk.slip, slip);
        let gone = take(sh, &a);
        let left = std::mem::replace(&mut sh.desk.slip, was);
        if let Err(e) = gone {
            if let Some(s) = left {
                let r = crate::cli_local::post_out(Some(&Err(e.clone())), s.asked());
                s.hand(r);
            }
            if !quiet {
                page::refused(sh, &e);
            }
        }
    }
}

fn file_at(step: Step, a: &Act) -> Result<Option<String>, String> {
    match (step, a.opt("file")) {
        (Step::MsgSendFile, Some(p)) => {
            let len = std::fs::metadata(p).map_err(|e| format!("E_UNREADABLE: {p}: {e}"))?.len();
            if len > eravon_casepost::FILE_MAX {
                return Err(format!("{}: {len} bytes; one file holds at most {}", eravon_casepost::refuse::TOO_LARGE, eravon_casepost::FILE_MAX));
            }
            Ok(Some(p.to_string()))
        }
        (Step::MsgSendFile, None) => Err("E_ARGS: --file".into()),
        _ => Ok(None),
    }
}

fn file_read(at: Option<&str>) -> Result<Option<(String, Vec<u8>)>, String> {
    let Some(p) = at else { return Ok(None) };
    let bytes = std::fs::read(p).map_err(|e| format!("E_UNREADABLE: {p}: {e}"))?;
    let name = std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    Ok(Some((name, bytes)))
}

fn outgoing(a: &Act) -> page::Outgoing {
    page::Outgoing { instance: a.opt("instance").unwrap_or_default().to_ascii_lowercase(), line: a.opt("line").unwrap_or("all").to_string(), text: a.opt("text").unwrap_or_default().to_string() }
}

fn sent_in_turn(sh: &mut Shell, a: &Act) -> Said {
    let again = outgoing(a);
    if let Some(u) = sh.desk.post.unsent.take_if(|u| *u == again) {
        page::took(sh, &u);
    }
    if let Err(e) = page::press(sh, &again, a.opt("file")) {
        page::kept_words(sh, again, Some(&e));
        page::refused(sh, &e);
        return Err(e);
    }
    if sh.tasks.in_flight(Kind::PostSend) {
        let slip = sh.desk.slip_on(Kind::Post);
        sh.desk.post.sends.push_back(page::Waiting { act: a.clone(), slip });
        return Ok(a.step.name().to_string());
    }
    let r = send(sh, a);
    if let Err(e) = &r {
        page::refused(sh, e);
    }
    r
}

fn send(sh: &mut Shell, a: &Act) -> Said {
    let r = (|| {
        let c = case(sh, a)?;
        let from = file_at(a.step, a)?;
        let x = ask(sh)?;
        let (step, out) = (a.step, outgoing(a));
        let was = sh.desk.acting.replace(step);
        let going = held::Going::on(&x.me, &out);
        let ok = sh.quietly(|sh| {
            sh.house_spawn(Kind::Post, crate::house::desk::Site::Page, crate::house::flow::Ask::Asked, move |_| {
                let r = entered(&x, &c, &out.line, &out.text, from.as_deref());
                if r.is_ok() {
                    let _ = held::let_go(&x.data, &x.me, x.now, &out);
                }
                drop(going);
                crate::house::post::listen::poke();
                Landed::Post(Box::new(Done { outgoing: Some(out), ..Done::of(step, r.map(|o| page::out_of(&o))) }))
            })
        });
        sh.desk.acting = was;
        ok.then(|| step.name().to_string()).ok_or_else(|| format!("{}: {}", crate::house::STALE, crate::house::i18n::t(crate::house::i18n::Key::ErrESTORESTALE)))
    })();
    if let Err(e) = &r {
        page::not_sent(sh, outgoing(a), e);
    }
    r
}

fn entered(x: &Ask, c: &CaseRef, line: &str, text: &str, from: Option<&str>) -> Result<ops::Out, String> {
    let file = file_read(from)?;
    let o = ops::enter(&x.sending(), c, line, text, file)?;
    if let Some(p) = from {
        let _ = ops::kept_sent(&x.sending(), c, &o.id, p);
    }
    Ok(o)
}

fn kept_first(sh: &mut Shell, a: &Act) {
    let Ok(c) = case(sh, a) else { return };
    page::back(sh, &c.case.venue);
    if sh.desk.post.instance.eq_ignore_ascii_case(&c.case.venue) && sh.desk.post.list.is_some() {
        return;
    }
    let line = a.opt("line").filter(|l| !l.is_empty()).unwrap_or("all").to_string();
    let labels = eravon_orders::label::all(&sh.desk.data, &sh.desk.addr).unwrap_or_default();
    if let Ok((lines, list)) = page::kept(&sh.desk.data, &sh.desk.addr, &c, &line, &labels) {
        let p = &mut sh.desk.post;
        p.instance = c.case.venue.clone();
        p.line = line;
        p.lines = Some(Ok(lines));
        p.list = Some(Ok(list));
    }
}

fn seat_of(sh: &Shell) -> eravon_store::vault::Seat {
    match sh.desk.seat() {
        Seat::Seller => eravon_store::vault::Seat::Seller,
        Seat::Buyer => eravon_store::vault::Seat::Buyer,
    }
}

fn ask(sh: &Shell) -> Result<Ask, String> {
    if sh.desk.addr.is_empty() {
        return Err("E_V_STATE: this seat has no key yet".into());
    }
    let s = sh.desk.session.fork().map_err(|e| format!("{}: {}", e.name(), e.detail()))?;
    Ok(Ask { s, data: sh.desk.data.clone(), me: sh.desk.addr.clone(), seat: seat_of(sh), now: crate::house::post::clock(sh.desk.clock), one_act: sh.desk.one_act, live: sh.desk.post_listener.is_some(), pulled_once: std::sync::OnceLock::new() })
}

fn case(sh: &Shell, a: &Act) -> Result<CaseRef, String> {
    let i = a.opt("instance").filter(|x| !x.trim().is_empty()).map(str::to_string).or_else(|| Some(sh.desk.post.instance.clone()).filter(|x| !x.is_empty())).ok_or_else(|| "E_ARGS: instance".to_string())?.to_ascii_lowercase();
    match crate::house::post::case_known(&sh.desk.data, &sh.desk.addr, seat_of(sh), &i)? {
        crate::house::post::Found::Here(c) => Ok(c),
        crate::house::post::Found::NotYet if sh.desk.one_act => crate::house::post::case_on_chain(&sh.desk.data, &sh.desk.addr, seat_of(sh), &i),
        crate::house::post::Found::NotYet => {
            let row = page::order_row(sh, &i).filter(|r| !r.case_id.is_empty()).ok_or_else(|| ops::no(ops::E_CHAIN_UNREAD, format!("order {i} is not read yet on this machine")))?;
            let case = eravon_casepost::letter::Case::new(row.chain_id, &row.instance, &row.case_id).ok_or_else(|| ops::no(ops::E_NO_CASE, format!("order {i} has no case yet")))?;
            crate::house::post::facts::ask(&sh.desk.data, &sh.desk.addr, &eravon_casepost::host::Want::Case(case.clone()));
            Ok(CaseRef { title: crate::house::post::title_of(&case), case, seat: seat_of(sh) })
        }
    }
}

enum Which {
    Here(CaseRef),
    OnChain(String),
}

impl Which {
    fn venue(&self) -> String {
        match self {
            Which::Here(c) => c.case.venue.clone(),
            Which::OnChain(i) => i.clone(),
        }
    }

    fn read(self, x: &Ask) -> Result<CaseRef, String> {
        match self {
            Which::Here(c) => Ok(c),
            Which::OnChain(i) => crate::house::post::case_on_chain(&x.data, &x.me, x.seat, &i),
        }
    }
}

fn which(sh: &Shell, a: &Act) -> Result<Which, String> {
    case(sh, a).map(Which::Here).or_else(|e| match a.opt("instance").filter(|i| e.starts_with(ops::E_CHAIN_UNREAD) && !i.trim().is_empty()) {
        Some(i) => Ok(Which::OnChain(i.to_ascii_lowercase())),
        None => Err(e),
    })
}

fn spawn(sh: &mut Shell, step: Step, quiet: bool, f: impl FnOnce(Ask) -> Done + Send + 'static) -> Said {
    let a = ask(sh)?;
    let ok = sh.house_spawn(Kind::Post, crate::house::desk::Site::Page, crate::house::flow::Ask::Read, move |_| {
        let mut x = a;
        let mut d = f(Ask { s: std::mem::replace(&mut x.s, eravon_vault::session::Session::locked(&x.data)), pulled_once: std::sync::OnceLock::new(), ..x });
        d.quiet = quiet;
        Landed::Post(Box::new(d))
    });
    if !ok {
        return Err(format!("{}: {}", crate::house::STALE, crate::house::i18n::t(crate::house::i18n::Key::ErrESTORESTALE)));
    }
    Ok(step.name().to_string())
}

fn on(a: &Act) -> Result<bool, String> {
    match a.opt("on").or_else(|| a.opt("v")).unwrap_or_default() {
        "true" | "on" => Ok(true),
        "false" | "off" => Ok(false),
        x => Err(format!("E_ARGS: --on takes true or false: {x:?}")),
    }
}

fn num(a: &Act, k: &str) -> Result<Option<u64>, String> {
    a.opt(k).filter(|v| !v.is_empty()).map(|v| v.parse::<u64>().map_err(|_| format!("E_ARGS: --{k} takes a whole number: {v}"))).transpose()
}

fn go(sh: &mut Shell, a: &Act) -> Said {
    let step = a.step;
    let quiet = a.opt(page::QUIET) == Some("true");
    match step {
        Step::MsgStatus => {
            let check = a.opt("check") == Some("true");
            spawn(sh, step, quiet, move |x| {
                let r = page::status(&x, check);
                Done { status: Some(r.clone()), ..Done::of(step, r) }
            })
        }
        Step::MsgInbox | Step::HomeInbox => {
            if step == Step::HomeInbox {
                sh.desk.post.inbox_open = a.opt("open") != Some("false");
            }
            spawn(sh, step, quiet, move |x| {
                let r = page::inbox(&x);
                Done { inbox: Some(r.clone()), ..Done::of(step, r.map(|(_, o)| o)) }
            })
        }
        Step::MsgLines => {
            let c = which(sh, a)?;
            let inst = c.venue();
            spawn(sh, step, quiet, move |x| {
                let r = c.read(&x).and_then(|c| page::lines(&x, &c, true));
                Done { instance: Some(inst), lines: Some(r.clone()), ..Done::of(step, r) }
            })
        }
        Step::MsgList | Step::MsgLine | Step::MsgPick => {
            let c = which(sh, a)?;
            let line = a.opt("line").map(str::to_string).filter(|l| !l.is_empty()).unwrap_or_else(|| if sh.desk.post.line.is_empty() { "all".into() } else { sh.desk.post.line.clone() });
            if step == Step::MsgLine && line != sh.desk.post.line {
                sh.desk.post.picked.clear();
                sh.desk.post.line = line.clone();
            }
            if step == Step::MsgPick {
                match a.opt("message") {
                    Some(m) if !m.is_empty() => {
                        sh.desk.post.picking = true;
                        if !sh.desk.post.picked.iter().any(|x| x == m) {
                            sh.desk.post.picked.push(m.to_string());
                        } else {
                            sh.desk.post.picked.retain(|x| x != m);
                        }
                    }
                    _ => {
                        sh.desk.post.picking = a.opt("on") == Some("true");
                        sh.desk.post.picked.clear();
                    }
                }
            }
            let after = num(a, "after")?.unwrap_or(0);
            let count = num(a, "count")?.unwrap_or(200) as usize;
            let unread = a.opt("unread") == Some("true");
            let one = a.opt("message").filter(|m| !m.is_empty() && step == Step::MsgList).map(str::to_string);
            let inst = c.venue();
            spawn(sh, step, quiet, move |x| {
                let (r, lines) = match c.read(&x) {
                    Ok(c) => (page::list(&x, &c, &line, after, count, unread, one.as_deref()), page::lines(&x, &c, false)),
                    Err(e) => (Err(e.clone()), Err(e)),
                };
                Done { instance: Some(inst), line: Some(line), list: Some(r.clone()), lines: Some(lines), ..Done::of(step, r) }
            })
        }
        Step::MsgRead => {
            let c = case(sh, a)?;
            let line = a.opt("line").unwrap_or("all").to_string();
            let through = num(a, "through")?;
            spawn(sh, step, quiet, move |x| {
                let r = (|| {
                    let m = if line == "all" { x.members(&c) } else { Some(ops::members_of(&x.data, &x.me, &c.case, x.one_act).map_err(ops::said)?) };
                    let l = match &m {
                        Some(m) => ops::line_of(&line, m, &x.me)?,
                        None => eravon_casepost::letter::Line::Group,
                    };
                    let b = ops::mark_read(&x.data, &x.me, &c, &l, through, x.now)?;
                    let labels = x.labels();
                    let shown = crate::house::post::rows::Shown { me: &x.me, book: &b, members: m.as_ref(), labels: &labels, live: false, pulled_at: None, outbox: &[], judges: &[] };
                    Ok(Out::O(vec![("instance", Out::S(c.case.venue.clone())), ("line", Out::S(line.clone())), ("ok", Out::B(true)), ("through", Out::N(b.read_of(&l))), ("unread", Out::N(shown.unread_on(&l)))]))
                })();
                Done::of(step, r)
            })
        }
        Step::MsgSend | Step::MsgSendFile => {
            let c = case(sh, a)?;
            let line = a.opt("line").unwrap_or("all").to_string();
            let text = a.opt("text").unwrap_or_default().to_string();
            let from = file_at(step, a)?;
            let only_enter = a.opt(ENTER_ONLY) == Some("true");
            spawn(sh, step, quiet, move |x| {
                let r = (|| {
                    let o = entered(&x, &c, &line, &text, from.as_deref())?;
                    if only_enter {
                        return Ok(page::out_of(&o));
                    }
                    let _moving = eravon_casepost::moving::under(o.id.clone());
                    let o = ops::deliver(&x.sending(), &c, &o.id)?.out();
                    match ops::unsent(&o, None) {
                        Some(e) => Err(e),
                        None => Ok(page::out_of(&o)),
                    }
                })();
                Done::of(step, r)
            })
        }
        Step::MsgResend => {
            let c = case(sh, a)?;
            let id = a.arg("message")?;
            let only = a.opt("to").filter(|t| !t.is_empty()).map(str::to_string);
            sh.desk.post.resending = Some((id.clone(), only.clone().unwrap_or_default()));
            spawn(sh, step, quiet, move |x| {
                let evidence = id.starts_with("outbox-") || ops::book_of(&x.data, &x.me, &c).ok().and_then(|b| b.entries.iter().find(|e| e.letter.id_hex() == id).and_then(|e| eravon_casepost::letter::read(&e.letter)).map(|l| l.kind == eravon_casepost::letter::Type::Evidence)).unwrap_or(false);
                if evidence {
                    if !x.one_act {
                        crate::house::post::listen::poke();
                        return Done::of(step, Ok(Out::O(vec![("ok", Out::B(true))])));
                    }
                    return Done::of(step, ops::pull_all(&x.s, &x.data, x.now).map(|_| Out::O(vec![("ok", Out::B(true))])));
                }
                let r = ops::resend(&x.sending(), &c, &id, only.as_deref()).map(|s| match s {
                    eravon_casepost::post::Sent::Done(o) => page::out_of(&o),
                    eravon_casepost::post::Sent::Pending(o) => {
                        crate::house::post::listen::poke();
                        page::out_of(&o)
                    }
                });
                Done::of(step, r)
            })
        }
        Step::MsgFetch => {
            let c = case(sh, a)?;
            let id = a.arg("message")?;
            sh.desk.post.fetching = Some(id.clone());
            let dir = match a.opt("out").filter(|d| !d.is_empty()) {
                Some(d) => d.to_string(),
                None => crate::house::seam::downloads(&sh.desk.sh.seller.field.home, &sh.desk.data).map_err(|s| format!("{}: {}", s.name, crate::fill!(crate::house::i18n::Key::MsgNoDownloads; crate::house::platform::downloads_dir(&sh.desk.sh.seller.field.home))))?,
            };
            spawn(sh, step, quiet, move |x| {
                let _moving = eravon_casepost::moving::under(id.clone());
                let r = ops::fetch(&x.sending(), &c, &id, &dir).map(|(path, plain, receipt)| {
                    Out::O(vec![("bytes", Out::N(plain.len() as u64)), ("file", Out::S(path)), ("ok", Out::B(true)), ("receipt", Out::S(receipt)), ("sha256", Out::S(eravon_casepost::hexs::prefixed(&eravon_casepost::file::sha256(&plain))))])
                });
                Done::of(step, r)
            })
        }
        Step::MsgMute => {
            let c = case(sh, a)?;
            let v = on(a)?;
            spawn(sh, step, quiet, move |x| Done::of(step, ops::mute(&x.data, &x.me, &c, v, x.now).map(|b| Out::O(vec![("instance", Out::S(c.case.venue.clone())), ("muted", Out::B(b.mute)), ("ok", Out::B(true))]))))
        }
        Step::MsgReceiving => {
            let c = case(sh, a)?;
            let v = on(a)?;
            spawn(sh, step, quiet, move |x| Done::of(step, ops::receiving(&x.sending(), &c, v).map(|s| Out::O(vec![("instance", Out::S(c.case.venue.clone())), ("notice", page::rows_of(&s.notice)), ("ok", Out::B(true)), ("receiving", Out::B(!s.book.closed)), ("told", Out::B(s.told))]))))
        }
        Step::MsgEvidence => {
            let q = crate::house::post::evidence::asked(a)?;
            if q.send && !sh.desk.one_act {
                let c = case(sh, a)?;
                if let Some(w) = sh.write_why(crate::house::shell::Write::Chain(c.case.chain)) {
                    return Err(format!("E_APP_WRITE: {w}"));
                }
            }
            spawn(sh, step, quiet, move |x| Done::of(step, crate::house::post::evidence::run(x, &q)))
        }
        Step::SetMessages => {
            let v = on(a)?;
            sh.desk.post.setting_up = v;
            spawn(sh, step, quiet, move |x| {
                let r = ops::write_set(&x.data, x.now, |p| {
                    p.on = v;
                    Ok(())
                })
                .map(|p| {
                    let published = ops::publish_every(&x.s, &x.data, &p, x.now, true);
                    Out::O(vec![("ok", Out::B(true)), ("on", Out::B(p.on)), ("published", Out::A(published.into_iter().map(|(u, ok)| Out::O(vec![("ok", Out::B(ok)), ("url", Out::S(u))])).collect()))])
                });
                let status = page::status(&x, false);
                Done { status: Some(status), ..Done::of(step, r) }
            })
        }
        Step::SetInboxAdd | Step::SetInboxRemove | Step::SetFilesAdd | Step::SetFilesRemove => {
            let url = a.opt("url").or_else(|| a.opt("v")).unwrap_or_default().to_string();
            let (add, relay) = (matches!(step, Step::SetInboxAdd | Step::SetFilesAdd), matches!(step, Step::SetInboxAdd | Step::SetInboxRemove));
            spawn(sh, step, quiet, move |x| {
                let r = ops::write_set(&x.data, x.now, |p| ops::station(if relay { &mut p.inbox } else { &mut p.files }, &url, add, relay)).map(|p| {
                    let published = ops::publish_every(&x.s, &x.data, &p, x.now, true);
                    let list = |v: &[String]| Out::A(v.iter().map(|u| Out::S(u.clone())).collect());
                    Out::O(vec![("files", list(&p.files)), ("inbox", list(&p.inbox)), ("ok", Out::B(true)), ("published", Out::N(published.iter().filter(|(_, ok)| *ok).count() as u64))])
                });
                let status = page::status(&x, false);
                Done { status: Some(status), ..Done::of(step, r) }
            })
        }
        _ => Err(format!("E_ARGS: {}", step.name())),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_file_over_the_limit_is_refused_by_its_size_before_it_is_read() {
        let dir = std::env::temp_dir().join(format!("eravon-post-big-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let p = dir.join("big.bin");
        std::fs::File::create(&p).and_then(|f| f.set_len(eravon_casepost::FILE_MAX + 1)).expect("a sparse file over the limit");
        let a = crate::house::act::Act::with(crate::house::action::Action::MsgSendFile, &[("file", &p.display().to_string())]);
        let said = super::file_at(crate::house::action::Action::MsgSendFile, &a).expect_err("over the limit");
        assert!(said.starts_with(eravon_casepost::refuse::TOO_LARGE), "victim: one who picks a file of gigabytes and waits while it is read whole before the refusal: {said}");
        std::fs::File::create(&p).and_then(|f| f.set_len(eravon_casepost::FILE_MAX)).expect("a file at the limit");
        assert_eq!(super::file_at(crate::house::action::Action::MsgSendFile, &a).expect("at the limit"), Some(p.display().to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    use super::*;
    use eravon_casepost::letter::{Case, Draft, Line, Type};

    #[test]
    fn a_conversation_asked_while_another_post_step_hangs_names_its_order_and_draws_the_kept_letters_at_once() {
        const NAME: &str = "house::exec::post::tests::a_conversation_asked_while_another_post_step_hangs_names_its_order_and_draws_the_kept_letters_at_once";
        const ALONE: &str = "ERAVON_POST_KEPT_ALONE";
        if std::env::var(ALONE).is_err() {
            let me = std::env::current_exe().expect("this test binary");
            let out = std::process::Command::new(me).args([NAME.to_string(), format!("--{}", "exact"), "--test-threads=1".to_string()]).env(ALONE, "1").output().expect("the child runs");
            assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("1 passed"), "{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            return;
        }
        let root = std::env::temp_dir().join(format!("eravon-post-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let data = root.join("data").display().to_string();
        std::fs::create_dir_all(&data).expect("the data root");
        let me = {
            use eravon_vault::{identity, places, register, roles::Role};
            let _ = places::set(places::Places { key_account: places::ACCOUNT.to_string(), machine_dir: Some(std::path::PathBuf::from(&data)), user_home: None });
            assert!(eravon_vault::keybox::set_light_kdf(None), "the light level set once");
            eravon_vault::keybox::set_pin("27618394").expect("the key box opens");
            let s = eravon_vault::key::generate().expect("a fresh key");
            let row = register::change(|reg| identity::add_existing(reg, &s, Role::Grantee, false, "")).expect("the buyer is listed");
            let old = row.home(Role::Grantee).expect("a seated home");
            register::change_listed(|reg| Ok(identity::rehome(reg, &old, std::path::Path::new(&data)))).expect("the register follows");
            row.address(Role::Grantee).expect("a seated key").hex()
        };
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let (inst, now) = ("0x00000000000000000000000000000000000000aa", 1_765_000_000u64);
        let st = eravon_vault::store::open_write(&data, crate::house::seam::WRITER, now).expect("the store opens");
        st.init_identity(&me, now).expect("the buyer is in the store");
        let fields = vec![("instance".to_string(), inst.to_string()), ("caseId".to_string(), format!("0x{:0>64}", "7")), (eravon_watch::order::CHAIN.to_string(), "1".to_string())];
        st.put(&me, eravon_store::record::Kind::OrderFile, "o1", &fields, &[], now).expect("the order the buyer holds");
        let case = Case::new(1, inst, "0x7").expect("a case");
        let mut d = Draft::new(&case, &Line::Group, Type::Note);
        d.content = "已存的一封信".into();
        let ev = eravon_casepost::event::Event { id: [7; 32], pubkey: [2; 32], created_at: now, kind: eravon_casepost::KIND_LETTER, tags: d.tags(), content: d.content.clone(), sig: [0; 64] };
        let c = crate::house::post::case_ref(&data, &me, eravon_store::vault::Seat::Buyer, inst).expect("the order has its case on disk");
        let mut book = crate::house::post::keep::fresh(&me, &c.case, "buyer", &c.title);
        book.push(Line::Group, ev, Vec::new(), "0x00000000000000000000000000000000000000c2", false, now, 0);
        book.save(&crate::house::post::ops::Home { now, ..crate::house::post::ops::Home::of(&data) }).expect("the kept letter");
        sh.desk.data = data.clone();
        sh.desk.addr = me.clone();
        sh.desk.sh.set_seat(Seat::Buyer);
        let (hold, wait) = std::sync::mpsc::channel::<()>();
        assert!(sh.house_spawn(Kind::Post, crate::house::desk::Site::Page, crate::house::flow::Ask::Read, move |_| {
            let _ = wait.recv();
            Landed::Post(Box::new(Done::of(Step::MsgStatus, Ok(Out::Null))))
        }));
        let said = run(&mut sh, &Act::with(Step::MsgList, &[("instance", inst), ("line", "all")]));
        assert!(said.is_some_and(|s| s.is_ok()), "the list is taken, queued behind the step still reaching a station");
        let p = &sh.desk.post;
        assert!(p.instance.eq_ignore_ascii_case(inst), "victim: a phone that never asks for the list because the page does not know its order");
        let shown = String::from_utf8(eravon_literals::json::write(p.list.as_ref().and_then(|x| x.as_ref().ok()).expect("the list is drawn"))).unwrap_or_default();
        assert!(shown.contains("已存的一封信"), "victim: a buyer offline who sees only a spinner over letters already on the phone: {shown}");
        assert!(p.lines.as_ref().is_some_and(|x| x.is_ok()), "the lines are drawn too, so the page leaves the spinner");
        assert_eq!(p.queued.len(), 1, "the full read still follows once the hanging step lands");
        drop(hold);
        let _ = std::fs::remove_dir_all(&root);
    }
}
