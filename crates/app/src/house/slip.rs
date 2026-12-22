use crate::task::Kind;
use eravon_cli::deskport::Asked;
use eravon_cli::fault::R;
use eravon_literals::json::Out;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

#[derive(Clone)]
pub struct Slip {
    asked: Arc<Asked>,
    page: Option<Kind>,
    back: Sender<R<Out>>,
}

impl Slip {
    pub fn new(asked: Asked, page: Option<Kind>) -> (Slip, Receiver<R<Out>>) {
        let (back, got) = channel();
        (Slip { asked: Arc::new(asked), page, back }, got)
    }

    pub fn asked(&self) -> &Asked {
        &self.asked
    }

    pub fn hand(self, r: R<Out>) {
        let _ = self.back.send(r);
    }
}

impl crate::house::desk::Desk {
    pub(crate) fn slip_on(&mut self, page: Kind) -> Option<Slip> {
        self.slip.take_if(|s| s.page == Some(page))
    }

    pub(crate) fn hand(&mut self, r: impl FnOnce(&Asked) -> R<Out>) {
        if let Some(s) = self.slip.take() {
            let r = r(&s.asked);
            s.hand(r);
        }
    }
}

#[cfg(test)]
static CRASHES: std::sync::Mutex<Option<Kind>> = std::sync::Mutex::new(None);

#[cfg(test)]
pub(crate) fn pretend_crash(kind: Option<Kind>) {
    *CRASHES.lock().unwrap_or_else(|e| e.into_inner()) = kind;
}

#[cfg(test)]
pub(crate) fn crash_if(kind: Kind) {
    let now = *CRASHES.lock().unwrap_or_else(|e| e.into_inner());
    assert!(now != Some(kind), "the job crashed (pretended)");
}

#[cfg(test)]
mod tests {
    use super::Slip;
    use crate::house::act::Act;
    use crate::house::action::Action as Step;
    use crate::house::desk::Site;
    use crate::house::flow::Ask;
    use crate::house::landed::Landed;
    use crate::house::post::page::Done;
    use crate::shell::Shell;
    use crate::task::Kind;
    use eravon_literals::json::Out;
    use std::sync::mpsc::TryRecvError;

    fn shell() -> Shell {
        Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() })
    }

    fn asked(verb: &str) -> eravon_cli::deskport::Asked {
        eravon_cli::deskport::Asked { seat: eravon_store::vault::Seat::Buyer, verb: format!("buyer-{verb}"), data: String::new(), who: String::new(), now: 0, passcode: None, sealed: Ok(false), args: vec![("send".into(), "true".into())], at_desk: true }
    }

    fn landed(sh: &mut Shell, kind: Kind) {
        let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while sh.house_in_flight(kind) && std::time::Instant::now() < end {
            let _ = sh.drain_at(0.0);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    fn post(answer: Out) -> Landed {
        Landed::Post(Box::new(Done::of(Step::MsgMute, Ok(answer))))
    }

    #[test]
    fn a_command_rides_only_its_own_job_and_a_crash_leaves_it_unanswered() {
        let mut sh = shell();
        let (slip, got) = Slip::new(asked("message-mute"), Some(Kind::Post));
        sh.desk.slip = Some(slip);
        assert!(sh.house_spawn(Kind::Remind, Site::Page, Ask::Act, |_| Landed::Remind(Vec::new())));
        assert!(sh.desk.slip.is_some(), "victim: an agent answered by a job another part of the desktop started");
        assert!(sh.house_spawn(Kind::Post, Site::Page, Ask::Read, |_| post(Out::S("own".into()))));
        assert!(sh.desk.slip.is_none(), "it left with its own job");
        landed(&mut sh, Kind::Post);
        assert!(matches!(got.try_recv(), Ok(Ok(Out::S(x))) if x == "own"));

        let (slip, got) = Slip::new(asked("message-mute"), Some(Kind::Post));
        sh.desk.slip = Some(slip);
        assert!(sh.house_spawn(Kind::Post, Site::Page, Ask::Read, |_| panic!("the step crashed")));
        landed(&mut sh, Kind::Post);
        assert_eq!(got.try_recv().map(|r| r.is_ok()), Err(TryRecvError::Disconnected), "victim: an agent whose command crashed and who waits for an answer that never comes");
    }

    #[test]
    fn two_commands_alike_in_the_queue_each_keep_their_turn_and_a_crash_before_them_holds_nobody() {
        let mut sh = shell();
        let act = Act::of(Step::MsgStatus);
        sh.desk.post.queue(act.clone(), None);
        sh.desk.post.queue(act.clone(), None);
        assert_eq!(sh.desk.post.queued.len(), 1, "the window's own reread is asked once");
        let (slip, got) = Slip::new(asked("message-status"), Some(Kind::Post));
        assert!(sh.house_spawn(Kind::Post, Site::Page, Ask::Read, |_| panic!("the step before crashed")));
        sh.desk.post.queue(act, Some(slip));
        assert_eq!(sh.desk.post.queued.len(), 2, "victim: an agent whose command is taken for the window's and never answered");
        let (answer, told) = std::sync::mpsc::channel();
        sh.desk.door_local = Some(crate::house::desk::DoorLocal { answer, asked: asked("message-status"), waits: crate::house::desk::Waits::Own { kind: Some(Kind::Post), got, again: None } });
        let end = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while sh.desk.door_local.is_some() && std::time::Instant::now() < end {
            let _ = sh.drain_at(0.0);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(told.try_recv().is_ok(), "victim: an agent left waiting behind a step that crashed");
        assert!(sh.desk.post.queued.is_empty());
    }

    #[test]
    fn a_job_of_the_same_kind_already_running_is_named_to_the_command_that_could_not_start() {
        let mut sh = shell();
        let (go, wait) = std::sync::mpsc::channel::<()>();
        assert!(sh.house_spawn(Kind::Flows, Site::Page, Ask::Read, move |_| {
            let _ = wait.recv();
            Landed::Remind(Vec::new())
        }));
        let (slip, got) = Slip::new(asked("wallet-flows"), Some(Kind::Flows));
        sh.desk.slip = Some(slip);
        assert!(!sh.house_spawn(Kind::Flows, Site::Page, Ask::Asked, |_| Landed::Remind(Vec::new())));
        let r = got.try_recv().expect("told at once");
        assert!(matches!(&r, Err(eravon_cli::fault::Fault::Down { token, .. }) if token == "E_IN_FLIGHT"), "{r:?}");
        let _ = go.send(());
    }

    #[test]
    fn a_command_waiting_at_the_door_keeps_the_window_turning() {
        let mut sh = shell();
        assert!(!sh.house_busy());
        let (_slip, got) = Slip::new(asked("wallet-balance"), Some(Kind::Wallet));
        let (answer, _told) = std::sync::mpsc::channel();
        sh.desk.door_local = Some(crate::house::desk::DoorLocal { answer, asked: asked("wallet-balance"), waits: crate::house::desk::Waits::Own { kind: Some(Kind::Wallet), got, again: None } });
        assert!(sh.house_busy(), "victim: an agent whose answer waits for a frame an idle window never draws");
    }
}
