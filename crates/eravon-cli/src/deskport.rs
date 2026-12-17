use std::sync::OnceLock;

use eravon_literals::json::Out;

use crate::fault::{Fault, R};
use crate::home::Ctx;
use crate::shared::Flags;

pub const LOCAL: [&str; 55] = ["settings-endpoints", "chain-list", "chain-check", "chain-add", "chain-remove", "chain-home", "settings-rest-add", "settings-rest-remove", "settings-log-index-add", "settings-log-index-remove", "settings-rest-mode", "settings-log-asks", "face-consent", "home-measure", "home-change", "home-move", "self-check", "note-list", "book-list", "book-add", "book-rename", "book-readdress", "book-remove", "wallet-flows", "wallet-bridge", "wallet-bridge-next", "wallet-quote", "wallet-swap", "wallet-wrap", "wallet-unwrap", "wallet-allowance-revoke", "wallet-swap-cancel", "update-check", "update-fetch", "update-cancel", "update-install", "settings-update-check", "settings-update-fetch", "message-lines", "message-list", "message-inbox", "message-status", "message-read", "message-send", "message-send-file", "message-resend", "message-fetch", "message-mute", "message-receiving", "message-evidence", "settings-messages", "settings-inbox-add", "settings-inbox-remove", "settings-files-add", "settings-files-remove"];

pub const SELLER_LOCAL: [&str; 5] = ["wallet-balance", "wallet-tx", "order-label", "wallet-send", "receipt-paste"];

pub const BUYER_LOCAL: [&str; 5] = ["wallet-balance", "wallet-tx", "wallet-send", "withdraw-to", "order-label"];

pub const E_NO_DESK: &str = "E_NO_DESK";

#[derive(Clone, Debug)]
pub struct Asked {
    pub seat: eravon_store::vault::Seat,
    pub verb: String,
    pub data: String,
    pub who: String,
    pub now: u64,
    pub passcode: Option<String>,
    pub sealed: Result<bool, Fault>,
    pub args: Vec<(String, String)>,
    pub at_desk: bool,
}

pub trait Port: Send + Sync {
    fn act(&self, a: &Asked) -> R<Out>;
}

static PORT: OnceLock<&'static dyn Port> = OnceLock::new();

pub fn install(p: &'static dyn Port) {
    let _ = PORT.set(p);
}

pub fn local(verb: &str) -> bool {
    LOCAL.contains(&verb)
}

pub fn local_seated(verb: &str) -> bool {
    crate::verbwire::split(verb).is_some_and(|(seat, v)| local(v) || (seat == crate::seam::SEAT_SELLER && SELLER_LOCAL.contains(&v)) || (seat == crate::seam::SEAT_BUYER && BUYER_LOCAL.contains(&v)))
}

pub const FLAGS: [&str; 62] = ["--address", "--after", "--amount", "--amount-text", "--asks", "--base", "--chain", "--chain-kind", "--check", "--coins", "--count", "--deadline-mins", "--endpoint", "--file", "--flow", "--from-block", "--from-chain", "--from-token", "--gas-limit", "--gasless", "--id", "--identity", "--instance", "--label", "--line", "--listing", "--log-index", "--max-fee", "--message", "--messages", "--new-home", "--nodes", "--on", "--out", "--preset", "--priority-fee", "--proxy", "--q", "--receipt", "--registry", "--rest-key-file", "--role", "--roots", "--scan", "--send", "--slippage-bps", "--table", "--terms", "--text", "--through", "--to", "--to-again", "--to-chain", "--to-token", "--token", "--tx", "--units-text", "--unread", "--url", "--via", "--wait", "--was"];

pub fn args_of(f: &Flags) -> Vec<(String, String)> {
    FLAGS.iter().flat_map(|k| f.many(k).into_iter().map(move |v| (k.trim_start_matches("--").to_string(), v))).collect()
}

pub fn run(verb: &str, c: &Ctx, f: &Flags) -> R<Out> {
    let who = match c.who(f.one("--address")) {
        Err(_) if verb == "self-check" => String::new(),
        got => got?,
    };
    let Some(p) = PORT.get() else {
        return Err(Fault::Down { layer: "desk", token: E_NO_DESK.to_string(), why: "这个程序没有接上桌面的本机动作".to_string() });
    };
    let sealed = match c.unlock_err.borrow().clone() {
        Some(e) => Err(e),
        None => Ok(crate::home::opened_alone()),
    };
    p.act(&Asked { seat: c.seat, verb: verb.to_string(), data: c.data.clone(), who, now: c.now, passcode: f.one("--passcode").map(str::to_string), sealed, args: args_of(f), at_desk: false })
}

#[cfg(test)]
mod tests {
    #[test]
    fn with_no_port_a_local_verb_is_refused_by_name() {
        assert!(super::PORT.get().is_none(), "this crate's own tests install none");
        for v in super::LOCAL {
            assert!(super::local(v) && !super::local("settings-network"), "{v}");
        }
    }

    #[test]
    fn every_flag_a_local_verb_takes_reaches_the_house() {
        let by_ctx = ["--data", "--passcode", "--rest-keys", "--logic", "--now", "--writer", "--desktop"];
        for (seat, mine) in [(crate::seam::SEAT_SELLER, &super::SELLER_LOCAL[..]), (crate::seam::SEAT_BUYER, &super::BUYER_LOCAL[..])] {
            for v in super::LOCAL.iter().chain(mine.iter()) {
                let Some(row) = crate::schema::args_at(seat, v) else { continue };
                for (flag, _) in row {
                    assert!(super::FLAGS.contains(&flag) || by_ctx.contains(&flag), "{seat}-{v} {flag}: victim, a person whose flag is dropped on the way to the desktop and the default goes through");
                }
            }
        }
    }
}
