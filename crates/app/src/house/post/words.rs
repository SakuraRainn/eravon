use crate::house::i18n::{t, Key};

fn seat_key(seat: &str) -> Option<Key> {
    match seat {
        "buyer" => Some(Key::IdSeatGrantee),
        "seller" => Some(Key::IdSeatAuthor),
        "judge" => Some(Key::PlCands),
        _ => None,
    }
}

pub fn seat_word_in(lang: crate::house::i18n::Lang, seat: &str) -> String {
    seat_key(seat).map(|k| crate::house::i18n::get(lang, k).0).unwrap_or_default()
}

pub fn seat_word(seat: &str) -> String {
    seat_key(seat).map(t).unwrap_or_default()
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
        "none" => said(format!("{role}{}", t(Key::MsgDNoneResend)), false, true, false),
        "off" | "closed" => said(format!("{role}{}", t(Key::MsgStateClosed)), false, false, false),
        "stopped" => said(t(Key::MsgJudgeSwap), false, false, false),
        "notCurrent" => said(t(Key::MsgDNotCurrent), true, false, false),
        "conflict" => said(t(Key::MsgWhyConflict), true, false, false),
        _ => match why {
            "filesMedia" => failed(t(Key::ErrEMSGFILESMEDIA), true),
            "tooLarge" => failed(t(Key::ErrEMSGTOOLARGE), true),
            "filesTooLarge" => failed(t(Key::MsgDBig), true),
            "filesRefused" => failed(t(Key::MsgDFilesRefused), true),
            "filesDown" => failed(t(Key::ErrEMSGFILESDOWN), true),
            "notMember" => said(crate::fill!(Key::MsgFailed; t(Key::MsgWhyNotMember)), true, false, false),
            "relayRefused" | "authRefused" => failed(crate::fill!(Key::MsgDRelayRefused; role), false),
            _ => failed(crate::fill!(Key::MsgDRelay; role), false),
        },
    }
}

pub fn delivery_line(state: &str, why: &str) -> String {
    let failed = |cause: String| crate::fill!(Key::MsgFailed; cause);
    match state {
        "delivered" => t(Key::MsgDelivered),
        "received" => t(Key::MsgEvReceived),
        "sending" | "" => t(Key::MsgSending),
        "none" => t(Key::MsgDNoneResend),
        "off" | "closed" => t(Key::MsgStateClosed),
        _ => match why {
            "relayRefused" | "authRefused" => failed(t(Key::ErrEMSGRELAYREFUSED)),
            "relayDown" | "" => failed(t(Key::ErrEMSGRELAYDOWN)),
            w => delivery(state, w, "").map_or_else(|| failed(t(Key::ErrEMSGRELAYDOWN)), |x| x.words),
        },
    }
}

pub fn judge_why(why: &str) -> Option<String> {
    Some(t(match why {
        "judgeNoDocument" => Key::MsgWhyNoDocument,
        "judgeLedgerUnread" => Key::MsgWhyLedgerUnread,
        "judgeLedgerHoles" => Key::MsgWhyLedgerHoles,
        "judgeKeyUnusable" => Key::MsgWhyKeyUnusable,
        "noReceiveKey" => Key::MsgWhyNoReceiveKey,
        _ => return None,
    }))
}

pub fn evidence(state: &str, why: &str) -> (&'static str, Option<Said>) {
    let judge = seat_word("judge");
    match state {
        "delivered" => ("delivered", None),
        "received" => ("received", None),
        "held" => ("held", said(t(Key::MsgEvHeld), false, false, false)),
        "ended" => ("ended", said(t(Key::MsgEvEnded), true, false, false)),
        "on" => {
            let s = match why {
                "judgeNotSetUp" => said(crate::fill!(Key::MsgDNone; judge), false, false, false),
                "noJudge" => said(t(Key::PhoneErrEJUDGENONE), false, false, false),
                "judgeClosed" => said(format!("{judge}{}", t(Key::MsgStateClosed)), false, false, false),
                "reselect" => said(t(Key::MsgWhyReselect), true, false, false),
                "notMember" => said(t(Key::MsgWhyNotMember), true, false, false),
                "conflict" => said(t(Key::MsgWhyConflict), true, false, false),
                w => match judge_why(w) {
                    Some(cause) => said(crate::fill!(Key::MsgEvOn; cause), true, false, false),
                    None => delivery("failed", w, "judge"),
                },
            };
            ("stopped", s)
        }
        _ => ("waiting", None),
    }
}

pub fn redirected(state: &str, was: &str) -> Option<Said> {
    (matches!(state, "delivered" | "received") && !was.is_empty()).then(|| Said { words: t(Key::MsgEvRedirected), hard: false, resend: false, settings: false })
}

pub fn chained(state: &str) -> bool {
    !matches!(state, "staged" | "waiting" | "")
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
        assert_eq!((none.words.as_str(), none.resend), ("判官未开通 · 对方开通后可重投", true), "victim: a sender with no way to reach a member who set up after the letter went out");
        let down = delivery("failed", "relayDown", "seller").expect("words");
        assert!(down.words.contains("卖家的收件站无法连接") && down.resend && down.hard);
        let media = delivery("failed", "filesMedia", "judge").expect("words");
        assert!(media.settings && media.resend, "a file server that takes only media sends the person to settings");
        assert!(delivery("stopped", "judgeChanged", "judge").is_some_and(|x| x.words.contains("判官已更换") && !x.resend));
        assert!(delivery("notCurrent", "", "seller").is_some_and(|x| x.words == "已不是当前钥,未发出" && !x.resend), "victim: one whose letter signed by a key handed over elsewhere is shown as on its way");
    }

    #[test]
    fn a_file_over_the_limit_here_says_the_limit_and_one_a_file_server_refused_says_to_change_server() {
        let mib = format!("{} MiB", eravon_casepost::FILE_MAX / (1024 * 1024));
        for lang in [crate::house::i18n::Lang::Zh, crate::house::i18n::Lang::En] {
            for k in [Key::ErrEMSGTOOLARGE, Key::MsgWhyTooLarge] {
                let w = crate::house::i18n::get(lang, k).0;
                assert!(w.contains(&mib), "victim: one who picks a big file and is not told how small it must be: {w}");
            }
            let next = crate::house::i18n::get(lang, Key::ErrEMSGTOOLARGENext).0;
            assert!(next != crate::house::i18n::get(lang, Key::ErrEMSGFILESTOOLARGENext).0, "victim: one sent to change file servers for a limit this program sets");
        }
        crate::house::i18n::set(crate::house::i18n::Lang::Zh);
        let here = delivery("failed", "tooLarge", "judge").expect("words").words;
        let there = delivery("failed", "filesTooLarge", "judge").expect("words").words;
        assert!(here.contains("16 MiB") && here != there, "{here} / {there}");
    }

    #[test]
    fn evidence_shows_on_chain_only_once_committed_and_every_stop_says_why() {
        crate::house::i18n::set(crate::house::i18n::Lang::Zh);
        assert!(!chained("staged") && !chained("waiting"));
        assert!(chained("on") && chained("delivered") && chained("received") && chained("held") && chained("ended"));
        let (st, s) = evidence("on", "noReceiveKey");
        assert_eq!(st, "stopped");
        assert_eq!(s.expect("words").words, "未送达 · 判官没有收件钥", "victim: one shown 已上链 while the judge cannot receive");
        let causes: Vec<String> = ["judgeNoDocument", "judgeLedgerUnread", "judgeLedgerHoles", "judgeKeyUnusable", "noReceiveKey"].iter().map(|w| evidence("on", w).1.expect("words").words).collect();
        let mut distinct = causes.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), 5, "victim: a party sent to wait on a judge's key when the judge's record is simply missing: {causes:?}");
        assert_eq!(evidence("held", "").1.expect("words").words, "待送 · 发起争议后自动送达判官");
        assert_eq!(evidence("ended", "caseEnded").1.expect("words").words, "未送达 · 订单已结束", "victim: a seller who never learns the delivery files did not reach the judge");
        let (_, s) = evidence("on", "judgeNotSetUp");
        assert!(s.expect("words").words.contains("开通后自动补送"));
        let (_, s) = evidence("on", "relayDown");
        assert!(s.is_some_and(|x| x.resend && x.hard));
        assert_eq!(evidence("received", "").0, "received");
    }
}
