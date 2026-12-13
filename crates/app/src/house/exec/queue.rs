use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::shell::Shell;

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    match a.step {
        Step::QueueDirectCheck | Step::QueueDirectGiveUp | Step::QueueDirectResend => Some(a.arg("tx").and_then(|tx| direct(sh, a.step, &tx))),
        Step::QueueDirectOpen => Some(open(sh, a)),
        _ => None,
    }
}

fn open(sh: &mut Shell, a: &Act) -> Said {
    let q = sh.desk.sh.queue.as_mut().ok_or_else(|| "先打开待上链页".to_string())?;
    let to = if a.opt("open") == Some("false") { None } else { Some(a.arg("tx")?) };
    let said = to.clone().unwrap_or_else(|| "false".to_string());
    q.open_direct = to;
    q.said = None;
    Ok(said)
}

fn direct(sh: &mut Shell, step: Step, tx: &str) -> Said {
    let me = sh.desk.addr.clone();
    let key = sh.desk.session.key_for(&me).map_err(|e| format!("{} · {}", e.name(), e.detail()))?;
    let d = eravon_cli::deskops::direct::find(&me, &key, tx).map_err(|n| format!("{} · {}", n.name, n.detail()))?;
    let data = sh.desk.data.clone();
    let started = sh.house_spawn(crate::task::Kind::Wallet, crate::house::desk::Site::Page, true, move |_| {
        let said = match step {
            Step::QueueDirectGiveUp => crate::house::queue::direct_give_up(&data, &me, &key, &d),
            Step::QueueDirectResend => crate::house::queue::direct_resend(&data, &me, &key, &d),
            _ => crate::house::queue::direct_check(&data, &me, &key, &d),
        };
        crate::house::landed::Landed::Direct(step, said)
    });
    if !started {
        sh.desk.busy_said();
        return Ok("忙".into());
    }
    Ok(step.name().to_string())
}

#[cfg(test)]
mod open_tests {
    use crate::house::act::Act;
    use crate::house::action::Action as Step;

    #[test]
    fn a_direct_send_opens_and_closes_on_the_queue_page_only() {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        assert!(super::open(&mut sh, &Act::with(Step::QueueDirectOpen, &[("tx", "0xab")])).is_err(), "the page is not open");
        sh.desk.sh.queue = Some(crate::house::queue::View { said: Some(crate::house::seller::Said::ok("x")), ..Default::default() });
        assert!(super::open(&mut sh, &Act::with(Step::QueueDirectOpen, &[])).is_err(), "opening names the send");
        assert_eq!(super::open(&mut sh, &Act::with(Step::QueueDirectOpen, &[("tx", "0xab")])), Ok("0xab".into()));
        let q = sh.desk.sh.queue.clone().expect("page");
        assert_eq!((q.open_direct.as_deref(), q.said), (Some("0xab"), None));
        assert_eq!(super::open(&mut sh, &Act::with(Step::QueueDirectOpen, &[("open", "false")])), Ok("false".into()));
        assert_eq!(sh.desk.sh.queue.as_ref().and_then(|q| q.open_direct.clone()), None);
    }
}
