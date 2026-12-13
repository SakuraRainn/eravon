use crate::house::i18n::{t, Key};
use crate::house::seller::Tone;
use crate::house::shell::{Shell, Toast};

pub type Opener<'a> = &'a dyn Fn(&str) -> Result<(), String>;

pub const EXPLORER: &str = "order-explorer";
pub const FLOW_EXPLORER: &str = "flow-explorer";
pub const DIRECT_EXPLORER: &str = "direct-explorer";
pub const UPDATE_PAGE: &str = "update-page";

pub fn opened_head(k: &str, full: &str) -> String {
    match k {
        "goods-page" => t(Key::UrlPageOpened),
        EXPLORER | FLOW_EXPLORER | DIRECT_EXPLORER | UPDATE_PAGE => crate::fill!(Key::UrlExplorerOpened; full.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or(full).to_string()),
        _ => t(Key::UrlHomeOpened),
    }
}

impl Shell {
    pub fn open_asked(&mut self, k: &str, open: Opener) {
        let Some((u, verdict)) = self.url_asked.take() else { return };
        if verdict != "ok" {
            return;
        }
        let went = crate::house::platform::foreign_ok(&u).map_err(str::to_string).and_then(|full| open(&full).map(|()| full));
        let said = match went {
            Ok(full) => Toast { tone: Tone::Ok, head: opened_head(k, &full), next: full, detail: None },
            Err(e) => Toast { tone: Tone::Bad, head: t(Key::UrlNotOpened), next: String::new(), detail: Some(e) },
        };
        self.toast(said);
    }

    pub fn open_wallet(&mut self, uri: &str, ask: &dyn Fn(&str) -> Result<bool, String>, open: Opener) {
        let local = self.buyer_orders.as_ref().and_then(|b| b.open.as_ref().and_then(|o| b.find(&o.instance))).is_some_and(|r| r.access == eravon_after::act::Access::Key);
        let none = |e: String| Toast { tone: Tone::Bad, head: t(Key::BoNoWallet), next: t(if local { Key::BoNoWalletLocal } else { Key::BoNoWalletNext }), detail: Some(format!("E_APP_BROWSER · {e}")) };
        let said = match ask(uri) {
            Ok(false) => none(uri.to_string()),
            _ => match open(uri) {
                Ok(()) => Toast { tone: Tone::Ok, head: t(Key::BoHandoffSay), next: String::new(), detail: None },
                Err(e) => none(e),
            },
        };
        self.toast(said);
    }

    pub fn open_back(&mut self, open: Opener) -> bool {
        let Some(u) = self.back_out.take() else { return false };
        let went = open(&u);
        self.back_went(went);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn an_asked_link_opens_once_through_the_given_opener_and_is_gone_after() {
        let seen = RefCell::new(Vec::<String>::new());
        let open = |u: &str| {
            seen.borrow_mut().push(u.to_string());
            Ok(())
        };
        let mut sh = Shell::default();
        sh.url_asked = Some(("https://judge.example".to_string(), "ok".to_string()));
        sh.open_asked("judge-home", &open);
        sh.open_asked("judge-home", &open);
        assert_eq!(*seen.borrow(), vec!["https://judge.example".to_string()], "taken once, cleared");
        assert!(sh.url_asked.is_none());
        assert_eq!(sh.toasts.first().map(|x| x.head.clone()), Some(t(Key::UrlHomeOpened)));
    }

    #[test]
    fn an_address_without_its_scheme_is_handed_over_as_https_and_said_as_such() {
        let seen = RefCell::new(Vec::<String>::new());
        let open = |u: &str| {
            seen.borrow_mut().push(u.to_string());
            Ok(())
        };
        let mut sh = Shell::default();
        sh.url_asked = Some(("chenheng.law/about".to_string(), "ok".to_string()));
        sh.open_asked("judge-home", &open);
        assert_eq!(*seen.borrow(), vec!["https://chenheng.law/about".to_string()], "victim: a buyer pressing a judge's homepage written without https");
        assert_eq!(sh.toasts.first().map(|x| x.next.clone()), Some("https://chenheng.law/about".to_string()), "the notice names where it went");
    }

    #[test]
    fn a_refused_or_unopenable_link_is_said_and_never_handed_over() {
        let seen = RefCell::new(0);
        let open = |_: &str| {
            *seen.borrow_mut() += 1;
            Err("no app".to_string())
        };
        let mut sh = Shell::default();
        sh.url_asked = Some(("file:///etc/passwd".to_string(), crate::house::platform::E_URL_SCHEME.to_string()));
        sh.open_asked("goods-page", &open);
        assert_eq!(*seen.borrow(), 0, "a refused verdict opens nothing");
        sh.url_asked = Some(("javascript:x".to_string(), "ok".to_string()));
        sh.open_asked("goods-page", &open);
        assert_eq!(*seen.borrow(), 0, "the scheme gate stands at the opening too");
        sh.toast_done();
        sh.url_asked = Some(("https://shop.example/x".to_string(), "ok".to_string()));
        sh.open_asked("goods-page", &open);
        assert_eq!(*seen.borrow(), 1);
        let said = sh.toasts.first().expect("said");
        assert_eq!((said.tone, said.head.clone(), said.detail.clone()), (Tone::Bad, t(Key::UrlNotOpened), Some("no app".to_string())));
    }

    #[test]
    fn the_wallet_hand_off_says_whether_a_wallet_took_it() {
        let mut sh = Shell::default();
        sh.open_wallet("ethereum:0xabc", &|_| Ok(true), &|_| Ok(()));
        assert_eq!(sh.toasts.first().map(|x| x.head.clone()), Some(t(Key::BoHandoffSay)));
        sh.open_wallet("ethereum:0xabc", &|_| Ok(true), &|_| Err("nothing handles ethereum:".to_string()));
        let said = sh.toasts.first().expect("said");
        assert_eq!((said.head.clone(), said.next.clone()), (t(Key::BoNoWallet), t(Key::BoNoWalletNext)));
        assert!(said.detail.as_deref().is_some_and(|d| d.starts_with("E_APP_BROWSER")));
    }

    #[test]
    fn a_link_no_program_here_takes_is_never_handed_to_the_system() {
        let seen = RefCell::new(0);
        let open = |_: &str| {
            *seen.borrow_mut() += 1;
            Ok(())
        };
        let mut sh = Shell::default();
        sh.open_wallet("ethereum:0xabc", &|_| Ok(false), &open);
        assert_eq!(*seen.borrow(), 0, "victim: a Windows buyer sent to the app store for a wallet");
        let said = sh.toasts.first().expect("said");
        assert_eq!((said.tone, said.head.clone()), (Tone::Bad, t(Key::BoNoWallet)));
        sh.toast_done();
        sh.open_wallet("ethereum:0xabc", &|_| Err("unread".to_string()), &open);
        assert_eq!(*seen.borrow(), 1, "a system that cannot say still gets the link");
    }

    #[test]
    fn the_return_address_is_taken_and_opened_once() {
        let seen = RefCell::new(0);
        let open = |_: &str| {
            *seen.borrow_mut() += 1;
            Ok(())
        };
        let mut sh = Shell::default();
        assert!(!sh.open_back(&open));
        sh.back_out = Some("https://shop.example/paid".to_string());
        assert!(sh.open_back(&open));
        assert!(!sh.open_back(&open));
        assert_eq!(*seen.borrow(), 1);
        assert!(sh.back_out.is_none());
    }
}
