use crate::house::i18n::{t, Key};

pub fn seat_word(seat: &str) -> String {
    match seat {
        "buyer" => t(Key::IdSeatGrantee),
        "seller" => t(Key::IdSeatAuthor),
        "judge" => t(Key::PlCands),
        _ => String::new(),
    }
}

pub struct Said {
    pub words: String,
    pub hard: bool,
    pub resend: bool,
    pub settings: bool,
}

fn said(words: String, hard: bool, resend: bool, settings: bool) -> Option<Said> {
    Some(Said { words, hard, resend, settings })
}

pub fn delivery(state: &str, why: &str, seat: &str) -> Option<Said> {
    let role = seat_word(seat);
    let failed = |cause: String, settings: bool| said(crate::fill!(Key::MsgFailed; cause), true, true, settings);
    match state {
        "delivered" | "received" | "sending" | "" => None,
        "none" => said(format!("{role}{}", t(Key::MsgStateNone)), false, false, false),
        "off" | "closed" => said(format!("{role}{}", t(Key::MsgStateClosed)), false, false, false),
        "stopped" if why == "judgeChanged" => said(t(Key::MsgDSwap), false, false, false),
        "stopped" => said(crate::fill!(Key::MsgDKeyChanged; role), true, false, false),
        "conflict" => said(t(Key::MsgWhyConflict), true, false, false),
        _ => match why {
            "filesMedia" => failed(t(Key::ErrEMSGFILESMEDIA), true),
            "tooLarge" => failed(t(Key::MsgDBig), true),
            "filesRefused" => failed(t(Key::MsgDFilesRefused), true),
            "filesDown" => failed(t(Key::ErrEMSGFILESDOWN), true),
            "relayRefused" | "authRefused" => failed(crate::fill!(Key::MsgDRelayRefused; role), false),
            _ => failed(crate::fill!(Key::MsgDRelay; role), false),
        },
    }
}

pub fn evidence(state: &str, why: &str) -> (&'static str, Option<Said>) {
    let judge = seat_word("judge");
    match state {
        "delivered" => ("delivered", None),
        "received" => ("received", None),
        "on" => {
            let s = match why {
                "judgeNotSetUp" => said(crate::fill!(Key::MsgDNone; judge), false, false, false),
                "noJudge" => said(t(Key::PhoneErrEJUDGENONE), false, false, false),
                "judgeClosed" => said(format!("{judge}{}", t(Key::MsgStateClosed)), false, false, false),
                "noReceiveKey" => said(t(Key::MsgDNoKey), true, false, false),
                "reselect" => said(t(Key::MsgWhyReselect), true, false, false),
                "notMember" => said(t(Key::MsgWhyNotMember), true, false, false),
                "conflict" => said(t(Key::MsgWhyConflict), true, false, false),
                w => delivery("failed", w, "judge"),
            };
            ("stopped", s)
        }
        _ => ("waiting", None),
    }
}

pub fn chained(state: &str) -> bool {
    !matches!(state, "staged" | "waiting" | "held" | "")
}

pub fn agent_rows(args: &[(String, String)], goods: Option<&str>, judge: Option<&str>) -> Vec<(String, String, bool)> {
    use crate::house::i18n::{t, Key};
    let arg = |k: &str| args.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    let mut rows = vec![(t(Key::DoorAskVerb), t(Key::MsgAgentVerb), false)];
    if let Some(i) = arg("instance") {
        rows.push(match goods {
            Some(g) => (t(Key::OrdersOrder), g.to_string(), false),
            None => (t(Key::OrdersOrder), i, true),
        });
    }
    let to = if arg("line").is_none_or(|l| l == "all") {
        t(Key::MsgLineAll)
    } else {
        match judge {
            Some(n) => format!("{} · {n}", t(Key::PlCands)),
            None => t(Key::PlCands),
        }
    };
    rows.push((t(Key::MsgAgentTo), to, false));
    let body = [arg("text"), arg("file")].into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("\n");
    if !body.is_empty() {
        rows.push((t(Key::DataContent), body, false));
    }
    rows
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_queued_message_asks_for_approval_with_its_action_order_recipients_and_words() {
        let args = |line: &str| vec![("instance".to_string(), "0x00000000000000000000000000000000000000aa".to_string()), ("line".to_string(), line.to_string()), ("text".to_string(), "请查收交付包。".to_string())];
        let rows = super::agent_rows(&args("judge"), Some("海报设计"), Some("甲"));
        let say: Vec<(String, String)> = rows.iter().map(|(k, v, _)| (k.clone(), v.clone())).collect();
        use crate::house::i18n::{t, Key};
        assert_eq!(say, vec![(t(Key::DoorAskVerb), t(Key::MsgAgentVerb)), (t(Key::OrdersOrder), "海报设计".to_string()), (t(Key::MsgAgentTo), format!("{} · 甲", t(Key::PlCands))), (t(Key::DataContent), "请查收交付包。".to_string())], "victim: a person approving a message an agent queued without seeing to whom and what");
        let all = super::agent_rows(&args("all"), None, None);
        assert_eq!(all[2].1, t(Key::MsgLineAll));
        assert!(all[1].2, "an order without a goods name shows its address in mono");
    }

    use super::*;

    #[test]
    fn each_delivery_state_has_its_words_and_only_a_failure_offers_resend() {
        crate::house::i18n::set(crate::house::i18n::Lang::Zh);
        assert!(delivery("delivered", "", "seller").is_none() && delivery("sending", "", "seller").is_none());
        let none = delivery("none", "", "judge").expect("words");
        assert_eq!((none.words.as_str(), none.resend), ("判官未开通", false), "victim: one offered a resend that cannot reach a party who has not set up");
        let down = delivery("failed", "relayDown", "seller").expect("words");
        assert!(down.words.contains("卖家的收件站无法连接") && down.resend && down.hard);
        let media = delivery("failed", "filesMedia", "judge").expect("words");
        assert!(media.settings && media.resend, "a file server that takes only media sends the person to settings");
        assert!(delivery("stopped", "judgeChanged", "judge").is_some_and(|x| x.words.contains("判官已更换") && !x.resend));
    }

    #[test]
    fn evidence_shows_on_chain_only_once_committed_and_every_stop_says_why() {
        crate::house::i18n::set(crate::house::i18n::Lang::Zh);
        assert!(!chained("staged") && !chained("waiting") && !chained("held"));
        assert!(chained("on") && chained("delivered") && chained("received"));
        let (st, s) = evidence("on", "noReceiveKey");
        assert_eq!(st, "stopped");
        assert_eq!(s.expect("words").words, "判官没有收件钥 · 无法送达", "victim: one shown 已上链 while the judge cannot receive");
        let (_, s) = evidence("on", "judgeNotSetUp");
        assert!(s.expect("words").words.contains("开通后自动补送"));
        let (_, s) = evidence("on", "relayDown");
        assert!(s.is_some_and(|x| x.resend && x.hard));
        assert_eq!(evidence("received", "").0, "received");
    }
}
