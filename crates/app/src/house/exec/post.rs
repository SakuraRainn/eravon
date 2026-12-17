use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::landed::Landed;
use crate::house::post::ops::{self, CaseRef};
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
    let held;
    let a = if matches!(a.step, Step::MsgSend | Step::MsgSendFile) && !sh.desk.one_act && a.opt(OUTGOING).is_none() {
        held = outgoing(sh, a);
        &held
    } else {
        a
    };
    if sh.house_in_flight(Kind::Post) {
        if !sh.desk.post.queued.contains(a) {
            sh.desk.post.queued.push_back(a.clone());
        }
        return Some(Ok(a.step.name().to_string()));
    }
    Some(go(sh, a))
}

pub(crate) fn next_queued(sh: &mut Shell) {
    while !sh.house_in_flight(Kind::Post) {
        let Some(a) = sh.desk.post.queued.pop_front() else { return };
        let quiet = a.opt(page::QUIET) == Some("true");
        if let Err(e) = go(sh, &a)
            && !quiet
        {
            page::refused(sh, &e);
        }
    }
}

pub const OUTGOING: &str = "outgoing";

fn outgoing(sh: &mut Shell, a: &Act) -> Act {
    let p = &mut sh.desk.post;
    let seq = p.outgoing.iter().map(|o| o.seq).max().unwrap_or(0) + 1;
    let file = a.opt("file").map(|f| std::path::Path::new(f).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).unwrap_or_default();
    let instance = a.opt("instance").unwrap_or(&p.instance).to_ascii_lowercase();
    p.unsent = None;
    p.outgoing.push(page::Outgoing { instance, line: a.opt("line").unwrap_or("all").to_string(), text: a.opt("text").unwrap_or_default().to_string(), file, at: crate::house::post::clock(sh.desk.clock), seq });
    let mut b = a.clone();
    b.args.push((OUTGOING.to_string(), seq.to_string()));
    b
}

fn kept_first(sh: &mut Shell, a: &Act) {
    let Ok(c) = case(sh, a) else { return };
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
    let i = a.opt("instance").filter(|x| !x.trim().is_empty()).map(str::to_string).or_else(|| Some(sh.desk.post.instance.clone()).filter(|x| !x.is_empty())).ok_or_else(|| "E_ARGS: instance".to_string())?;
    crate::house::post::case_ref(&sh.desk.data, &sh.desk.addr, seat_of(sh), &i)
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
            let c = case(sh, a)?;
            let inst = c.case.venue.clone();
            spawn(sh, step, quiet, move |x| {
                let r = page::lines(&x, &c, true);
                Done { instance: Some(inst), lines: Some(r.clone()), ..Done::of(step, r) }
            })
        }
        Step::MsgList | Step::MsgLine | Step::MsgPick => {
            let c = case(sh, a)?;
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
            let inst = c.case.venue.clone();
            let evs = page::events_of(sh, &inst);
            spawn(sh, step, quiet, move |x| {
                let r = page::list_with(&x, &c, &line, after, count, unread, one.as_deref(), &evs);
                let lines = page::lines(&x, &c, false);
                Done { instance: Some(inst), line: Some(line), list: Some(r.clone()), lines: Some(lines), ..Done::of(step, r) }
            })
        }
        Step::MsgRead => {
            let c = case(sh, a)?;
            let line = a.opt("line").unwrap_or("all").to_string();
            let through = num(a, "through")?;
            spawn(sh, step, quiet, move |x| {
                let r = (|| {
                    let m = if line == "all" { ops::members(&x.data, &x.me, &c).ok() } else { Some(ops::members(&x.data, &x.me, &c)?) };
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
            let from = a.opt("file").map(str::to_string);
            let file = match (step, a.opt("file")) {
                (Step::MsgSendFile, Some(p)) => {
                    let bytes = std::fs::read(p).map_err(|e| format!("E_UNREADABLE: {p}: {e}"))?;
                    let name = std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    Some((name, bytes))
                }
                (Step::MsgSendFile, None) => return Err("E_ARGS: --file".into()),
                _ => None,
            };
            let seq = num(a, OUTGOING)?.unwrap_or(0);
            spawn(sh, step, quiet, move |x| {
                let _ = x.pulled();
                let _moving = eravon_casepost::moving::under(format!("outgoing-{seq}"));
                let r = ops::send(&x.sending(), &c, &line, &text, file).map(|o| {
                    if let Some(p) = &from {
                        let _ = ops::kept_sent(&x.sending(), &c, &o.id, p);
                    }
                    page::out_of(&o)
                });
                let list = (!x.one_act).then(|| page::list(&x, &c, &line, 0, 200, false, None));
                Done { list, seq, ..Done::of(step, r) }
            })
        }
        Step::MsgResend => {
            let c = case(sh, a)?;
            let id = a.arg("message")?;
            let only = a.opt("to").filter(|t| !t.is_empty()).map(str::to_string);
            sh.desk.post.resending = Some((id.clone(), only.clone().unwrap_or_default()));
            spawn(sh, step, quiet, move |x| {
                let _ = x.pulled();
                let evidence = id.starts_with("outbox-") || ops::book_of(&x.data, &x.me, &c).ok().and_then(|b| b.entries.iter().find(|e| e.letter.id_hex() == id).and_then(|e| eravon_casepost::letter::read(&e.letter)).map(|l| l.kind == eravon_casepost::letter::Type::Evidence)).unwrap_or(false);
                if evidence {
                    return Done::of(step, ops::pull_all(&x.s, &x.data, x.now).map(|_| Out::O(vec![("ok", Out::B(true))])));
                }
                Done::of(step, ops::resend(&x.sending(), &c, &id, only.as_deref()).map(|o| page::out_of(&o)))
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
            spawn(sh, step, quiet, move |x| Done::of(step, ops::receiving(&x.sending(), &c, v).map(|b| Out::O(vec![("instance", Out::S(c.case.venue.clone())), ("ok", Out::B(true)), ("receiving", Out::B(!b.closed))]))))
        }
        Step::MsgEvidence => {
            let q = crate::house::post::evidence::asked(sh, a)?;
            let land = q.send || a.opt("quote") != Some("true");
            if sh.desk.one_act && !q.send {
                let x = ask(sh)?;
                return crate::house::post::evidence::build(&x, &q, land).map(|(p, out)| {
                    sh.desk.post.said = Some(Ok(out));
                    p
                });
            }
            spawn(sh, step, quiet, move |x| Done::of(step, crate::house::post::evidence::build(&x, &q, land).map(|(_, o)| o)))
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
        book.push(Line::Group, ev, Vec::new(), "0x00000000000000000000000000000000000000c2", false, now);
        book.save(&crate::house::post::ops::Home { s: None, data: &data, now }).expect("the kept letter");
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
