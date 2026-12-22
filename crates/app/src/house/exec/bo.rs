use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::buyer_orders::Tab;
use crate::house::desk::Site;
use crate::house::shell::{Seat, Toast};
use crate::shell::Shell;

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    let s = a.step;
    if !matches!(
        s,
        Step::BoListTab
            | Step::BoOpen
            | Step::BoTab
            | Step::BoReload
            | Step::BoConfirmOpen
            | Step::BoConfirm
            | Step::BoConfirmHand
            | Step::BoRefundOpen
            | Step::BoDispute
            | Step::BoCommit
            | Step::BoOffer
            | Step::BoOffersScan
            | Step::BoSettle
            | Step::BoAdvance
            | Step::BoExpire
            | Step::BoCancel
            | Step::BoOpenCase
            | Step::BoPay
            | Step::BoOwed
            | Step::BoSweep
            | Step::BoEvidenceOpen
            | Step::BoEvidenceJudge
            | Step::BoEvidenceJudgeClose
            | Step::BoHistory
            | Step::BoBackPage
            | Step::BoEvidenceSeal
            | Step::BoSearch
            | Step::BoSheet
            | Step::BoSheetClose
            | Step::CaseJudge
            | Step::CaseDocs
    ) {
        return None;
    }
    if sh.desk.seat() != Seat::Buyer {
        return Some(Err("买家订单页只在买家席".to_string()));
    }
    if sh.desk.sh.buyer_orders.is_none() && s != Step::BoOpen {
        return Some(Err("先打开买家席订单页".to_string()));
    }
    Some(match s {
        Step::BoListTab | Step::BoTab | Step::BoSearch => local(sh, a),
        Step::BoSheet => sheet(sh, a),
        Step::BoSheetClose => sheet_close(sh, a),
        Step::BoOpen => a.arg("instance").and_then(|i| {
            let inst = i.clone();
            let go = sh.spawn_bo_at(Site::Page, crate::house::flow::Ask::Asked, move |_, data, me, mut b| {
                b.open_row(data, me, &inst, Tab::Overview);
                b
            });
            sh.started(go)?;
            sh.desk.tr.push(Step::BoOpen, crate::house::mark::FEATURE_P5, i.clone());
            Ok(i)
        }),
        Step::BoEvidenceJudge => (|| {
            let (now, sheet) = (sh.desk.now(), a.opt("sheet") != Some("false"));
            let go = sh.spawn_bo_at(Site::Page, crate::house::flow::Ask::Asked, move |_, data, me, mut b| {
                b.judge_read(data, me, now, sheet);
                b
            });
            sh.started(go)?;
            sh.desk.tr.push(s, eravon_dispute::mark::FEATURE, "判官".into());
            Ok("判官".into())
        })(),
        Step::CaseJudge => crate::house::orders::Inner::of("judge", a.opt("tab").unwrap_or_default()).and_then(|inner| {
            let fresh = !matches!(sh.desk.sh.buyer_orders.as_ref().and_then(|b| b.open.as_ref()).and_then(|o| o.inner), Some(crate::house::orders::Inner::Judge(_)) | Some(crate::house::orders::Inner::Lapse));
            let (now, tab) = (sh.desk.now(), inner.tab());
            let go = sh.spawn_bo_at(Site::Page, crate::house::flow::Ask::Asked, move |_, data, me, mut b| {
                b.case_judge(data, me, now, tab, fresh);
                b
            });
            sh.started(go)?;
            sh.desk.tr.push(s, eravon_orders::mark::FEATURE, format!("本案判官 {tab}"));
            Ok(format!("本案判官 {tab}"))
        }),
        Step::CaseDocs => crate::house::orders::Inner::of("docs", a.opt("tab").unwrap_or_default()).and_then(|inner| {
            let b = sh.desk.sh.buyer_orders.as_mut().ok_or_else(|| "先打开买家席订单页".to_string())?;
            if b.open.is_none() {
                return Err("先打开一单".to_string());
            }
            b.case_docs(inner.tab());
            let say = format!("随案文书 {}", inner.tab());
            sh.desk.tr.push(s, eravon_orders::mark::FEATURE, say.clone());
            sh.desk.flush();
            Ok(say)
        }),
        Step::BoBackPage => (|| {
            let b = sh.desk.sh.buyer_orders.as_ref().ok_or_else(|| "先打开买家席订单页".to_string())?;
            let o = b.open.as_ref().ok_or_else(|| "先打开一单".to_string())?;
            let r = b.row_of(&o.instance).ok_or_else(|| "这一单读不出".to_string())?;
            let url = eravon_cli::deskops::buyerpage::back_page(&sh.desk.data, r).ok_or_else(|| "this order keeps no return address".to_string())?;
            let host = crate::house::platform::back_ok(&url).map_err(|n| format!("{n}: the kept return address no longer passes"))?;
            sh.desk.sh.back_out = Some(url);
            sh.desk.tr.push(s, eravon_pay::mark::FEATURE, host.clone());
            Ok(host)
        })(),
        Step::BoHistory => (|| {
            let b = sh.desk.sh.buyer_orders.as_ref().ok_or_else(|| "先打开买家席订单页".to_string())?;
            let o = b.open.as_ref().ok_or_else(|| "先打开一单".to_string())?;
            let seller = b.row_of(&o.instance).map(|r| r.seller.clone()).filter(|x| !x.is_empty()).ok_or_else(|| "这一单读不出卖家".to_string())?;
            let me = crate::house::shell::current_key(&sh.desk.data, Seat::Buyer).unwrap_or_default();
            let said = crate::house::history::ask(sh, crate::house::history::Page::Bo, &me, &seller)?;
            if let Some(o) = sh.desk.sh.buyer_orders.as_mut().and_then(|b| b.open.as_mut()) {
                o.inner = Some(crate::house::orders::Inner::History);
            }
            Ok(said)
        })(),
        Step::BoEvidenceJudgeClose => {
            if let Some(b) = sh.desk.sh.buyer_orders.as_mut() {
                b.judge_close();
            }
            sh.desk.tr.push(s, eravon_dispute::mark::FEATURE, String::new());
            Ok("关闭".into())
        }
        Step::BoEvidenceSeal => a.arg("dir").and_then(|v| {
            let dir = v.clone();
            let go = sh.spawn_bo_at(Site::Page, crate::house::flow::Ask::Asked, move |_, _data, _me, mut b| {
                b.seal_export(&dir);
                b
            });
            sh.started(go)?;
            sh.desk.tr.push(s, eravon_dispute::mark::FEATURE, v.clone());
            Ok(v)
        }),
        Step::BoReload => {
            sh.load_bo();
            sh.desk.tr.push(Step::BoReload, crate::house::mark::FEATURE_P5, String::new());
            Ok("bo-reload".into())
        }
        _ => act(sh, a),
    })
}

fn local(sh: &mut Shell, a: &Act) -> Said {
    let b = sh.desk.sh.buyer_orders.as_mut().ok_or_else(|| "先打开买家席订单页".to_string())?;
    let say = match a.step {
        Step::BoListTab => {
            let v = a.arg("v")?;
            b.done_tab = v == "done";
            v
        }
        Step::BoTab => {
            let v = a.arg("v")?;
            let t = Tab::of(&v).ok_or_else(|| format!("认不出这一页签:{v}"))?;
            if let Some(o) = b.open.as_mut() {
                o.tab = t;
            }
            v
        }
        _ => {
            b.q = a.opt("q").unwrap_or_default().to_string();
            b.from = a.opt("from").unwrap_or_default().to_string();
            b.to = a.opt("to").unwrap_or_default().to_string();
            format!("{} · {} · {}", b.q, b.from, b.to)
        }
    };
    sh.desk.tr.push(a.step, crate::house::mark::FEATURE_P5, say.clone());
    Ok(say)
}

fn sheet(sh: &mut Shell, a: &Act) -> Said {
    let v = a.arg("v")?;
    let at = crate::house::buyer_orders::SHEETS.iter().copied().find(|x| *x == v).ok_or_else(|| format!("认不出这一张单:{v}"))?;
    sh.desk.bo_sheet = Some(at);
    if at != "receipt" {
        sh.desk.bo_input.clear();
    }
    let keyed = sh.desk.sh.buyer_orders.as_mut().and_then(|b| {
        let key = b.open.as_ref().and_then(|o| b.find(&o.instance)).is_some_and(|r| r.access == eravon_after::act::Access::Key);
        b.open.as_mut().map(|o| {
            o.gas = None;
            if at == "sweep" {
                o.sweepable = None;
            }
            key
        })
    });
    if at == "cancel" && keyed == Some(true) {
        sh.spawn_bo_at(Site::Page, crate::house::flow::Ask::Asked, move |_, data, me, mut b| {
            b.cancel_gas(data, me);
            b
        });
    }
    if at == "sweep" && keyed.is_some() {
        sh.spawn_bo_at(Site::Page, crate::house::flow::Ask::Asked, move |_, data, me, mut b| {
            b.sweep_read(data, me);
            b
        });
    }
    Ok(v)
}

fn sheet_close(sh: &mut Shell, a: &Act) -> Said {
    let w = a.arg("w")?;
    if !crate::house::buyer_orders::CLOSES.contains(&w.as_str()) {
        return Err(format!("认不出要关的这一张:{w}"));
    }
    if let Some(x) = sh.desk.sh.buyer_orders.as_mut().and_then(|x| x.open.as_mut()) {
        match w.as_str() {
            "card" => x.card = None,
            "refund" => x.refund = None,
            "kits" => x.kits = None,
            "offer" => x.offer = None,
            "handed" => x.handed = None,
            "timeout" => {}
            _ => x.owed = None,
        }
    }
    sh.desk.bo_sheet = None;
    sh.desk.bo_input.clear();
    sh.desk.bo_kit = None;
    sh.desk.bo_note.clear();
    Ok(w)
}

fn named(a: &Act) -> Result<(&'static str, String), String> {
    Ok(match a.step {
        Step::BoConfirmOpen => ("confirm", String::new()),
        Step::BoConfirm => ("confirmSend", String::new()),
        Step::BoConfirmHand => ("confirmHandSend", String::new()),
        Step::BoRefundOpen => ("dispute", String::new()),
        Step::BoDispute => (if a.opt("way") == Some("pull") || a.opt("form") == Some("personal") { "disputePull" } else { "disputeSend" }, String::new()),
        Step::BoEvidenceOpen => ("commit", String::new()),
        Step::BoCommit => ("commitSend", a.opt("path").unwrap_or_default().to_string()),
        Step::BoOffer => ("settle", a.arg("v")?),
        Step::BoOffersScan => ("offersScan", String::new()),
        Step::BoSettle => (if a.opt("mode") == Some("call") { "settleCall" } else { "settleSign" }, String::new()),
        Step::BoAdvance => ("advanceSend", String::new()),
        Step::BoExpire => ("expireSend", String::new()),
        Step::BoCancel => ("cancelSend", String::new()),
        Step::BoOpenCase => ("openSend", String::new()),
        Step::BoPay => ("pay", String::new()),
        Step::BoOwed => ("sweep", a.opt("token").unwrap_or_default().to_string()),
        _ => ("sweepSend", a.opt("token").unwrap_or_default().to_string()),
    })
}

fn act(sh: &mut Shell, a: &Act) -> Said {
    let (name, text) = named(a)?;
    let send = matches!(name, "confirmSend" | "confirmHandSend" | "disputeSend" | "disputePull" | "commitSend" | "settleSign" | "settleCall" | "sweepSend" | "advanceSend" | "expireSend" | "cancelSend" | "openSend" | "pay");
    let home = sh.desk.sh.seller.field.home.clone();
    let data = sh.desk.data.clone();
    let dir = a.opt("dir").map(str::to_string);
    if let Some(b) = sh.desk.sh.buyer_orders.as_mut() {
        match &dir {
            Some(d) => b.export_dir = d.clone(),
            None => crate::house::orders::set_export_dir(&mut b.export_dir, &mut b.export_why, &home, &data),
        }
    }
    if send {
        let on = sh.desk.sh.buyer_orders.as_ref().map_or(crate::house::shell::Write::Local, |b| b.write());
        let why = sh.write_why(on).map(|w| crate::house::seller::Said::bad("E_APP_WRITE", w));
        let asked = sh.desk.sh.buyer_orders.as_ref().map_or(Ok(()), |b| crate::house::asked(b.plan(&data, name, &text))).and_then(|()| why.map_or(Ok(()), Err));
        if let Err(e) = asked {
            let line = format!("{}: {}", e.name, e.detail);
            sh.desk.sh.toast(Toast { tone: crate::house::seller::Tone::Bad, head: e.detail.clone(), next: String::new(), detail: Some(e.name.clone()) });
            if let Some(b) = sh.desk.sh.buyer_orders.as_mut() {
                b.tell(e);
            }
            return Err(line);
        }
        sh.desk.retry_on(crate::task::Kind::Bo, a.clone());
    }
    let tok = (!text.is_empty()).then(|| text.clone());
    let kit = a.opt("kit").map(str::to_string);
    let note = a.opt("note").unwrap_or_default().to_string();
    let path = a.opt("path").map(str::to_string);
    let messages = a.opt("messages").and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let site = if send { Site::Sheet("bo-act") } else { Site::Page };
    let now = sh.desk.now();
    let registries = sh.desk.sh.seller.field.registries.clone();
    let dhome = home.clone();
    let ask = if send { crate::house::flow::Ask::Act } else { crate::house::flow::Ask::Asked };
    let go = sh.spawn_bo_at(site, ask, move |s, data, me, mut b| {
        match &dir {
            Some(d) => b.export_dir = d.clone(),
            None => crate::house::orders::set_export_dir(&mut b.export_dir, &mut b.export_why, &dhome, data),
        }
        if send {
            if let Err(e) = crate::house::asked(b.plan(data, name, &text)) {
                b.said = Some(e);
                return b;
            }
        }
        let co = b.open_company();
        match name {
            "confirmSend" if co => b.co_act(data, me, now, |w, r| eravon_after::company::confirm(w, &r.case())),
            "disputeSend" | "disputePull" if co => {
                let form = if name == "disputeSend" { eravon_after::company::Form::Wallet } else { eravon_after::company::Form::Personal };
                let first = if kit.is_some() || path.is_some() { Some(b.co_evidence(data, me, &home, path.as_deref(), kit.as_deref(), "")) } else { None };
                match first {
                    Some(Err(e)) => b.said = Some(e),
                    first => {
                        let ev = first.and_then(|x| x.ok());
                        if let Some(o) = b.open.as_mut() {
                            o.seal_next = ev.as_ref().map(crate::house::judge_card::Sealable::of);
                        }
                        b.co_dispute(data, me, now, form, ev.as_ref());
                    }
                }
            }
            "commitSend" if co => match b.co_evidence(data, me, &home, path.as_deref(), kit.as_deref(), &note) {
                Ok(ev) => {
                    if let Some(o) = b.open.as_mut() {
                        o.seal_next = Some(crate::house::judge_card::Sealable::of(&ev));
                    }
                    b.co_act(data, me, now, |w, r| eravon_after::company::commit(w, &r.case(), &ev));
                }
                Err(e) => b.said = Some(e),
            },
            "settleSign" | "settleCall" if co => {
                if let Some(Ok(of)) = b.open.as_ref().and_then(|o| o.offer.clone()) {
                    b.co_act(data, me, now, |w, r| eravon_after::company::settle(w, &r.case(), &of));
                }
            }
            "sweepSend" if co => b.co_act(data, me, now, |w, r| eravon_after::company::sweep(w, &r.case(), tok.as_deref())),
            "confirm" => b.confirm_open(data, me),
            "confirmSend" => b.act(s, data, me, &crate::house::i18n::t(crate::house::i18n::Key::BoConfirmSaid), |w, r, b| eravon_after::act::confirm(w, b, &r.case())),
            "confirmHandSend" => b.confirm_hand(s, data, me, now),
            "dispute" => b.refund_open(data, me, &home),
            "disputeSend" => b.act(s, data, me, &crate::house::i18n::t(crate::house::i18n::Key::BoDisputeSaid), |w, r, b| eravon_after::act::dispute(w, b, &r.case())),
            "disputePull" => b.act(s, data, me, &crate::house::i18n::t(crate::house::i18n::Key::BoDisputeSaid), |w, r, b| eravon_after::act::dispute_pull(w, b, &r.case())),
            "commit" => b.evidence_open(data, me, &home),
            "commitSend" => b.commit(s, data, me, &home, path.as_deref(), kit.as_deref(), &note, now, messages),
            "settle" => b.offer_paste(data, me, &text),
            "offersScan" => b.offers_scan(data, me),
            "settleSign" | "settleCall" => {
                if let Some(Ok(of)) = b.open.as_ref().and_then(|o| o.offer.clone()) {
                    let by_call = name == "settleCall";
                    b.act(s, data, me, &crate::house::i18n::t(crate::house::i18n::Key::BoSettleSaid), |w, r, b| eravon_after::act::settle(w, b, &r.case(), &of, by_call));
                }
            }
            "advanceSend" => b.act(s, data, me, &crate::house::i18n::t(crate::house::i18n::Key::BoAdvanceSaid), |w, r, b| eravon_after::act::advance(w, b, &r.case())),
            "expireSend" if co => b.co_expire(data, me, now),
            "expireSend" => b.expire(s, data, me, now),
            "cancelSend" => b.cancel(s, data, me, now),
            "openSend" if co => b.co_open(data, me, now),
            "openSend" => b.open_case(s, data, me),
            "pay" => b.pay_here(s, data, me, &registries, now),
            "sweep" => b.owed_open(data, me, tok.as_deref()),
            _ => b.sweep(s, data, me, tok.as_deref()),
        }
        b
    });
    sh.started(go)?;
    sh.desk.tr.push(a.step, eravon_after::mark::FEATURE, name.into());
    Ok(name.to_string())
}

#[cfg(test)]
mod hit_tests {
    use crate::house::act::Act;
    use crate::house::action::Action as Step;

    use crate::house::buyer_orders::HITS;

    #[test]
    fn each_key_of_an_order_is_one_step_and_the_step_names_the_key_back() {
        let mut steps = std::collections::BTreeSet::new();
        for hit in HITS {
            let mut desk = crate::house::desk::Desk::default();
            desk.bo_sheet = Some(hit).filter(|h| crate::house::buyer_orders::SHEETS.contains(h)).and_then(|h| crate::house::buyer_orders::SHEETS.iter().copied().find(|x| *x == h));
            desk.bo_input = "12".into();
            let a = crate::house::buyer_orders::hit_act(&mut desk, hit).expect("a step");
            assert_eq!(super::named(&a).map(|(n, _)| n), Ok(hit), "{hit} → {:?}", a.step);
            steps.insert(a.step.name());
        }
        assert_eq!(steps.len(), 17, "19 keys, 17 steps: {steps:?}");
    }

    #[test]
    fn an_action_sheet_opens_first_then_its_key_sends_and_export_is_its_own_step() {
        let mut desk = crate::house::desk::Desk::default();
        assert_eq!(crate::house::buyer_orders::hit_act(&mut desk, "settle").map(|a| a.step), Some(Step::BoSheet));
        desk.bo_sheet = Some("settle");
        desk.bo_input = " 50 ".into();
        let a = crate::house::buyer_orders::hit_act(&mut desk, "settle").expect("sent");
        assert_eq!((a.step, a.arg("v")), (Step::BoOffer, Ok("50".to_string())));
        assert_eq!(crate::house::buyer_orders::hit_act(&mut desk, "export").map(|a| a.step), Some(Step::BoExport));
        desk.bo_kit = Some("/k".into());
        desk.bo_note = " seen ".into();
        desk.bo_input = "/p".into();
        let a: Act = crate::house::buyer_orders::hit_act(&mut desk, "commitSend").expect("sent");
        assert_eq!((a.arg("path"), a.arg("note"), a.arg("kit")), (Ok("/p".into()), Ok("seen".into()), Ok("/k".into())));
        assert_eq!((desk.bo_kit.as_deref(), desk.bo_note.as_str()), (None, ""), "the kit and the note are taken once");
    }
}

#[cfg(test)]
mod sheet_tests {
    use crate::house::act::Act;
    use crate::house::action::Action as Step;

    fn shell() -> crate::shell::Shell {
        crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() })
    }

    #[test]
    fn a_sheet_opens_by_its_name_and_closing_one_clears_what_the_window_cleared() {
        let mut sh = shell();
        sh.desk.bo_input = "typed".into();
        assert_eq!(super::sheet(&mut sh, &Act::with(Step::BoSheet, &[("v", "receipt")])), Ok("receipt".into()));
        assert_eq!((sh.desk.bo_sheet, sh.desk.bo_input.as_str()), (Some("receipt"), "typed"), "the receipt's code does not clear what was typed");
        assert_eq!(super::sheet(&mut sh, &Act::with(Step::BoSheet, &[("v", "settle")])), Ok("settle".into()));
        assert_eq!((sh.desk.bo_sheet, sh.desk.bo_input.as_str()), (Some("settle"), ""));
        assert!(super::sheet(&mut sh, &Act::with(Step::BoSheet, &[("v", "nope")])).is_err(), "a sheet with no name is refused by name");
        let mut b = crate::house::buyer_orders::BOrders::default();
        b.open = Some(crate::house::buyer_orders::Open { card: Some(Err(crate::house::seller::Said::bad("E_X", "x"))), owed: Some(Err(crate::house::seller::Said::bad("E_Y", "y"))), ..Default::default() });
        sh.desk.sh.buyer_orders = Some(b);
        (sh.desk.bo_kit, sh.desk.bo_note, sh.desk.bo_first) = (Some("/k".into()), "n".into(), "/f".into());
        assert_eq!(super::sheet_close(&mut sh, &Act::with(Step::BoSheetClose, &[("w", "card")])), Ok("card".into()));
        let o = sh.desk.sh.buyer_orders.as_ref().and_then(|b| b.open.as_ref()).expect("open");
        assert!(o.card.is_none() && o.owed.is_some(), "only the named sheet is let go");
        assert_eq!((sh.desk.bo_sheet, sh.desk.bo_kit.as_deref(), sh.desk.bo_note.as_str(), sh.desk.bo_first.as_str()), (None, None, "", "/f"), "the first evidence path stays as the window kept it");
        assert!(super::sheet_close(&mut sh, &Act::with(Step::BoSheetClose, &[("w", "nope")])).is_err());
        assert_eq!(super::sheet_close(&mut sh, &Act::with(Step::BoSheetClose, &[("w", "timeout")])), Ok("timeout".into()));
    }
}

#[cfg(test)]
mod refused_tests {
    use crate::house::act::Act;
    use crate::house::action::Action as Step;
    use crate::house::shell::Seat;

    fn shell(seat: Seat) -> crate::shell::Shell {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.desk.data = std::env::temp_dir().join(format!("eravon-refused-{}", std::process::id())).display().to_string();
        sh.desk.sh.set_seat(seat);
        sh
    }

    #[test]
    fn a_send_the_house_refuses_answers_refused_on_every_door() {
        let buyer: [(Step, &[(&str, &str)]); 13] = [
            (Step::BoConfirm, &[]),
            (Step::BoConfirmHand, &[]),
            (Step::BoDispute, &[]),
            (Step::BoDispute, &[("way", "pull")]),
            (Step::BoCommit, &[("path", "/nowhere")]),
            (Step::BoSettle, &[]),
            (Step::BoSettle, &[("mode", "call")]),
            (Step::BoSweep, &[]),
            (Step::BoAdvance, &[]),
            (Step::BoExpire, &[]),
            (Step::BoCancel, &[]),
            (Step::BoOpenCase, &[]),
            (Step::BoPay, &[]),
        ];
        for (step, args) in buyer {
            let mut sh = shell(Seat::Buyer);
            sh.desk.sh.buyer_orders = Some(crate::house::buyer_orders::BOrders::default());
            let before = sh.desk.sh.toasts.len();
            let said = super::run(&mut sh, &Act::with(step, args)).expect("a buyer send");
            assert!(said.is_err(), "victim: a caller of {} {args:?} through the drive door, the command line or MCP told it was done: {said:?}", step.name());
            assert!(sh.desk.sh.toasts.len() > before, "the window still shows its red line for {}", step.name());
        }
        let seller: [(Step, &[(&str, &str)]); 7] = [
            (Step::DeliverSend, &[]),
            (Step::RefundSend, &[]),
            (Step::EvidenceSend, &[]),
            (Step::SettleMake, &[("bps", "5000"), ("days", "3")]),
            (Step::SigConfirm, &[("v", "0x00")]),
            (Step::SigSettle, &[("v", "0x00")]),
            (Step::OrderCompanyOpen, &[]),
        ];
        for (step, args) in seller {
            let mut sh = shell(Seat::Seller);
            sh.desk.sh.seller.orders = Some(crate::house::orders::Orders::default());
            let said = crate::house::exec::run(&mut sh, &Act::with(step, args));
            assert!(said.is_err(), "victim: a caller of {} through the drive door told it was done: {said:?}", step.name());
        }
    }

    #[test]
    fn the_other_writes_the_house_refuses_before_sending_answer_refused_too() {
        let zero = "0x0000000000000000000000000000000000000001";
        let steps: [(Seat, Step, &[(&str, &str)]); 10] = [
            (Seat::Seller, Step::CandAdd, &[("a", zero), ("t", "judge")]),
            (Seat::Seller, Step::ExRun, &[]),
            (Seat::Seller, Step::OrderDeploy, &[]),
            (Seat::Seller, Step::OrderAdvance, &[]),
            (Seat::Buyer, Step::PlPay, &[]),
            (Seat::Buyer, Step::PlCompanyOpen, &[]),
            (Seat::Buyer, Step::PlImport, &[]),
            (Seat::Seller, Step::WlFormerMove, &[("a", zero), ("chain", "1")]),
            (Seat::Seller, Step::WlSend, &[("to", zero), ("amount", "1"), ("chain", "1")]),
            (Seat::Buyer, Step::WlSend, &[("to", zero), ("amount", "1"), ("chain", "1")]),
        ];
        let mut wrong = Vec::new();
        for (seat, step, args) in steps {
            let mut sh = shell(seat);
            sh.desk.addr = zero.to_string();
            sh.desk.sh.seller.orders = Some(crate::house::orders::Orders::default());
            sh.desk.sh.paylink = Some(crate::house::paylink::PayLink::default());
            sh.desk.sh.wallet = Some(crate::house::wallet::Wallet::default());
            sh.desk.sh.export = Some(crate::house::export::Export::default());
            let before = sh.desk.sh.toasts.len();
            let said = crate::house::exec::run(&mut sh, &Act::with(step, args));
            if !matches!(&said, Err(e) if e.starts_with("E_")) || sh.desk.sh.toasts.len() == before {
                wrong.push(format!("{} {args:?}: {said:?}", step.name()));
            }
        }
        assert!(wrong.is_empty(), "victim: a caller through the drive door, the command line or MCP told a refused write was done, or a window that shows no reason: {wrong:#?}");
    }
}
