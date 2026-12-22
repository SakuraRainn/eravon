use eravon_dispute::view::CaseView;
use eravon_standard::precheck::{self, Clock};
use eravon_watch::order::State;

use crate::{Why, why};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    Reading,
    AwaitPay,
    Opening,
    PaidAwaitOpen,
    AwaitDeploy,
    AwaitAccept,
    AwaitDelivery,
    AwaitConfirm,
    ConfirmHanded,
    Disputed,
    AwaitRedraw,
    DeliveryOverdue,
    AcceptOverdue,
    ConfirmPassed,
    JudgeOverdue,
    Completed,
    Ruled,
    Settled,
    Refunded,
    Lapsed,
    Expired,
    Cancelled,
    Revoked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Deliver,
    PasteConfirm,
    Refund,
    Advance,
    Settle,
}

impl Act {
    pub fn word(self) -> &'static str {
        match self {
            Act::Deliver => "deliver",
            Act::PasteConfirm => "pasteConfirm",
            Act::Refund => "refund",
            Act::Advance => "advance",
            Act::Settle => "settle",
        }
    }
}

impl Word {
    pub const ALL: [Word; 23] = [
        Word::Reading,
        Word::AwaitPay,
        Word::Opening,
        Word::PaidAwaitOpen,
        Word::AwaitDeploy,
        Word::AwaitAccept,
        Word::AwaitDelivery,
        Word::AwaitConfirm,
        Word::ConfirmHanded,
        Word::Disputed,
        Word::AwaitRedraw,
        Word::DeliveryOverdue,
        Word::AcceptOverdue,
        Word::ConfirmPassed,
        Word::JudgeOverdue,
        Word::Completed,
        Word::Ruled,
        Word::Settled,
        Word::Refunded,
        Word::Lapsed,
        Word::Expired,
        Word::Cancelled,
        Word::Revoked,
    ];

    pub fn say(self) -> &'static str {
        match self {
            Word::Reading => "读取中",
            Word::AwaitPay => "待付款",
            Word::Opening => "开案中",
            Word::PaidAwaitOpen => "已付款,待开案",
            Word::AwaitDeploy => "待部署",
            Word::AwaitAccept => "待接单",
            Word::AwaitDelivery => "待交付",
            Word::AwaitConfirm => "待确认",
            Word::ConfirmHanded => "已确认,待对方提交",
            Word::Disputed => "争议中",
            Word::AwaitRedraw => "待抽签",
            Word::DeliveryOverdue => "交付已逾期",
            Word::AcceptOverdue => "接单已逾期",
            Word::ConfirmPassed => "确认期已过",
            Word::JudgeOverdue => "判官逾期",
            Word::Completed => "已完成",
            Word::Ruled => "已裁决",
            Word::Settled => "已和解",
            Word::Refunded => "已退款",
            Word::Lapsed => "已结清",
            Word::Expired => "已过期",
            Word::Cancelled => "已撤单",
            Word::Revoked => "已下架",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Word::Reading => "reading",
            Word::AwaitPay => "awaitPay",
            Word::Opening => "opening",
            Word::PaidAwaitOpen => "paidAwaitOpen",
            Word::AwaitDeploy => "awaitDeploy",
            Word::AwaitAccept => "awaitAccept",
            Word::AwaitDelivery => "awaitDelivery",
            Word::AwaitConfirm => "awaitConfirm",
            Word::ConfirmHanded => "confirmHanded",
            Word::Disputed => "disputed",
            Word::AwaitRedraw => "awaitRedraw",
            Word::DeliveryOverdue => "deliveryOverdue",
            Word::AcceptOverdue => "acceptOverdue",
            Word::ConfirmPassed => "confirmPassed",
            Word::JudgeOverdue => "judgeOverdue",
            Word::Completed => "completed",
            Word::Ruled => "ruled",
            Word::Settled => "settled",
            Word::Refunded => "refunded",
            Word::Lapsed => "lapsed",
            Word::Expired => "expired",
            Word::Cancelled => "cancelled",
            Word::Revoked => "revoked",
        }
    }

    pub fn unopened(self) -> bool {
        matches!(self, Word::Reading | Word::AwaitPay | Word::Opening | Word::PaidAwaitOpen | Word::AwaitDeploy)
    }

    pub fn busy(self) -> bool {
        matches!(self, Word::Reading | Word::Opening)
    }

    pub fn done(self) -> bool {
        matches!(self, Word::Completed | Word::Ruled | Word::Settled | Word::Refunded | Word::Lapsed | Word::Expired | Word::Cancelled)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub word: Word,
    pub reason: String,
    pub ran_out: Option<Clock>,
}

impl Status {
    pub fn of(word: Word) -> Status {
        Status { word, reason: String::new(), ran_out: None }
    }

    pub fn said(word: Word, reason: impl Into<String>) -> Status {
        Status { word, reason: reason.into(), ran_out: None }
    }

    pub fn acts(&self) -> &'static [Act] {
        seller_acts(self.word, self.ran_out)
    }


    pub fn buyer_acts(&self, company: bool) -> &'static [&'static str] {
        buyer_acts(self.word, self.ran_out, company)
    }

    pub fn second(&self) -> Option<Act> {
        match self.word {
            Word::DeliveryOverdue => self.acts().contains(&Act::Advance).then_some(Act::Advance),
            _ => None,
        }
    }

    pub fn buyer_lead(&self, company: bool) -> Option<&'static str> {
        let pick = match self.word {
            Word::ConfirmPassed => "confirm",
            _ if self.ran_out.is_some() => "advance",
            _ => return None,
        };
        self.buyer_acts(company).contains(&pick).then_some(pick)
    }

    pub fn lead(&self) -> Option<Act> {
        match self.word {
            Word::DeliveryOverdue => Some(Act::Refund),
            _ => self.acts().iter().copied().find(|a| matches!(a, Act::Deliver | Act::Advance)),
        }
    }
}

fn seller_acts(word: Word, ran_out: Option<Clock>) -> &'static [Act] {
    match (word, ran_out) {
        (Word::AwaitDelivery, _) => &[Act::Deliver],
        (Word::AwaitConfirm, _) => &[Act::PasteConfirm],
        (Word::ConfirmHanded, Some(Clock::Confirm)) => &[Act::PasteConfirm, Act::Advance, Act::Refund, Act::Settle],
        (Word::ConfirmHanded, _) => &[Act::PasteConfirm],
        (Word::DeliveryOverdue, _) => &[Act::Refund, Act::Advance, Act::Settle],
        (Word::AcceptOverdue | Word::JudgeOverdue, _) | (Word::AwaitRedraw, Some(Clock::Draw)) => &[Act::Advance, Act::Refund, Act::Settle],
        (Word::ConfirmPassed, _) => &[Act::Advance, Act::PasteConfirm, Act::Refund, Act::Settle],
        _ => &[],
    }
}

fn buyer_acts(word: Word, _ran_out: Option<Clock>, company: bool) -> &'static [&'static str] {
    match word {
        Word::AwaitAccept | Word::AwaitRedraw | Word::AwaitDelivery | Word::AcceptOverdue | Word::DeliveryOverdue => &["advance"],
        Word::AwaitConfirm if company => &["confirm", "dispute", "advance"],
        Word::AwaitConfirm => &["confirm", "confirmHand", "dispute", "advance"],
        Word::ConfirmPassed if company => &["confirm", "advance"],
        Word::ConfirmPassed => &["confirm", "confirmHand", "advance"],
        Word::ConfirmHanded => &["confirm", "advance"],
        Word::Disputed => &["commit", "settle", "advance"],
        Word::JudgeOverdue => &["settle", "advance"],
        w if w.done() => &["sweep"],
        _ => &[],
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    DeliveryLate,
    NotAccepted,
    SellerRefund,
    Declined,
    Resigned,
    NoneDrawn,
    ResignedInDispute,
    DisputedAfterResign,
    JudgeLate,
}

impl Ended {
    pub fn word(self) -> &'static str {
        match self {
            Ended::DeliveryLate => "deliveryLate",
            Ended::NotAccepted => "notAccepted",
            Ended::SellerRefund => "sellerRefund",
            Ended::Declined => "declined",
            Ended::Resigned => "resigned",
            Ended::NoneDrawn => "noneDrawn",
            Ended::ResignedInDispute => "resignedInDispute",
            Ended::DisputedAfterResign => "disputedAfterResign",
            Ended::JudgeLate => "judgeLate",
        }
    }
}

pub fn ended(v: &CaseView) -> Option<Ended> {
    match v.phase {
        4 => match last_arg(v, "Refunded", 0) {
            Some(0) => Some(Ended::DeliveryLate),
            Some(1) => Some(Ended::NotAccepted),
            Some(3) => Some(Ended::SellerRefund),
            _ => None,
        },
        8 => match last_arg(v, "Resigned", 1) {
            Some(0) => Some(Ended::Declined),
            Some(3) => Some(Ended::NoneDrawn),
            _ => Some(Ended::Resigned),
        },
        9 => match last_arg(v, "Resigned", 1) {
            Some(2) => Some(Ended::ResignedInDispute),
            Some(1) => Some(Ended::DisputedAfterResign),
            _ => Some(Ended::JudgeLate),
        },
        _ => None,
    }
}

fn last_arg(v: &CaseView, name: &str, i: usize) -> Option<u64> {
    v.events.iter().rev().find(|e| e.name == name).and_then(|e| e.args.get(i)).and_then(|x| x.parse().ok())
}

fn refunded(cause: Option<u64>) -> Result<Status, Why> {
    let (word, reason) = match cause {
        Some(0) => (Word::Refunded, "交付逾期"),
        Some(1) => (Word::Refunded, "判官未接单"),
        Some(2) => (Word::Expired, ""),
        Some(3) => (Word::Refunded, "卖家退款"),
        Some(4) => (Word::Cancelled, ""),
        other => return Err(why("E_ORDERS_STATE", format!("Refunded 的缘由认不出:{other:?}"))),
    };
    Ok(Status::said(word, reason))
}


fn plain(word: Word) -> Status {
    Status::of(word)
}

pub fn judge(local: Option<State>, chain: Option<&CaseView>) -> Result<Status, Why> {
    judge_handed(local, chain, false)
}

pub fn judge_handed(local: Option<State>, chain: Option<&CaseView>, handed: bool) -> Result<Status, Why> {
    judge_noted(local, chain, handed, "")
}

pub fn live_of(v: &CaseView) -> precheck::Live {
    precheck::Live {
        phase: v.phase,
        pending_redraw: v.pending_redraw,
        redraw_deadline: v.redraw_deadline,
        seat: v.seat_state.map(|state| precheck::Seat { state, accepted: v.accepted != 0, window_end: v.window_end }),
    }
}

fn clock_ran_out(v: &CaseView, now: u64) -> Option<Clock> {
    precheck::ran_out(&live_of(v), now)
}


fn overdue(word: Word, ran_out: Option<Clock>) -> Status {
    let word = match (word, ran_out) {
        (Word::AwaitAccept, Some(Clock::Offer)) => Word::AcceptOverdue,
        (Word::AwaitDelivery, Some(Clock::Delivery)) => Word::DeliveryOverdue,
        (Word::AwaitConfirm, Some(Clock::Confirm)) => Word::ConfirmPassed,
        (Word::Disputed, Some(Clock::Ruling)) => Word::JudgeOverdue,
        (w, _) => w,
    };
    Status { word, reason: String::new(), ran_out }
}

pub fn guild(v: &CaseView) -> bool {
    v.events.iter().any(|e| e.name == "PanelFrozen")
}

fn holds_hand(handed: bool) -> bool {
    handed
}


pub fn refund_open(handed: bool) -> Result<(), (String, String)> {
    if holds_hand(handed) {
        return Err((E_HANDED.to_string(), "这一单的确认已交出(交出即同意,eravon.terms/1 §5.5):不能再申请退款,只能等对方提交或自己发出确认".to_string()));
    }
    Ok(())
}

pub const E_HANDED: &str = "E_P6_HANDED";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    Redraw,
    AwaitAccept,
    Accepted,
    NotAccepted,
}

impl Seat {
    pub const ALL: [Seat; 4] = [Seat::Redraw, Seat::AwaitAccept, Seat::Accepted, Seat::NotAccepted];

    pub fn say(self) -> &'static str {
        match self {
            Seat::Redraw => Word::AwaitRedraw.say(),
            Seat::AwaitAccept => Word::AwaitAccept.say(),
            Seat::Accepted => "已接单",
            Seat::NotAccepted => "未接单",
        }
    }
}

pub fn seat(v: &CaseView) -> Seat {
    if v.pending_redraw {
        Seat::Redraw
    } else if v.accepted != 0 {
        Seat::Accepted
    } else if v.phase == 1 {
        Seat::AwaitAccept
    } else {
        Seat::NotAccepted
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub seller: bool,
    pub unread: bool,
    pub opening: Option<String>,
}

pub const OPEN_OFF_SAYS: &str = "「见款自动开案」已关闭,需手动开案";
pub const DEPOSIT_SHORT_SAYS: &str = "卖家押金不足,补足后再开案";
pub const SENT_SAYS: &str = "已发送 · 等待上链";

pub fn seen_of(o: &eravon_watch::order::Order) -> Seen {
    use eravon_watch::send::{PENDING_DEPLOY, PENDING_INIT};
    Seen {
        seller: true,
        unread: o.state == State::Awaiting && o.balance.is_empty(),
        opening: o.pending().filter(|(what, _)| o.state.open() && (what == PENDING_DEPLOY || what == PENDING_INIT)).map(|(_, tx)| tx),
    }
}

pub fn judge_noted(local: Option<State>, chain: Option<&CaseView>, handed: bool, note: &str) -> Result<Status, Why> {
    judge_seen(local, chain, handed, note, Seen::default(), &Ok(0))
}

pub fn opened(chain: Option<&CaseView>) -> bool {
    chain.is_some_and(|v| v.phase != 0)
}

pub fn judge_seen(local: Option<State>, chain: Option<&CaseView>, handed: bool, note: &str, seen: Seen, now: &Result<u64, Why>) -> Result<Status, Why> {
    if let Some(v) = chain.filter(|v| opened(Some(v))) {
        let live = |word: Word| -> Result<Status, Why> {
            let now = now.as_ref().map_err(Clone::clone)?;
            Ok(overdue(word, clock_ran_out(v, *now)))
        };
        return match v.phase {
            1 => live(match seat(v) {
                Seat::Redraw => Word::AwaitRedraw,
                Seat::AwaitAccept | Seat::NotAccepted => Word::AwaitAccept,
                Seat::Accepted => Word::AwaitDelivery,
            }),
            2 if holds_hand(handed) => live(Word::ConfirmHanded),
            2 => live(Word::AwaitConfirm),
            3 => live(Word::Disputed),
            4 => refunded(last_arg(v, "Refunded", 0)),
            5 => Ok(plain(Word::Completed)),
            6 => Ok(plain(Word::Settled)),
            7 => Ok(plain(Word::Ruled)),
            8 => Ok(Status::said(Word::Refunded, if last_arg(v, "Resigned", 1) == Some(3) { "未抽到判官" } else { "判官辞任" })),
            9 => Ok(plain(Word::Lapsed)),
            n => Err(why("E_ORDERS_STATE", format!("阶段号 {n} 认不出"))),
        };
    }
    match local {
        Some(State::Awaiting) if seen.unread => Ok(plain(Word::Reading)),
        Some(s) if s.open() && seen.opening.is_some() => Ok(Status::said(Word::Opening, format!("{SENT_SAYS} \u{b7} {}", seen.opening.unwrap_or_default()))),
        Some(State::Awaiting) | Some(State::Short) => Ok(plain(Word::AwaitPay)),
        Some(State::Ready) if !seen.seller => Ok(plain(Word::AwaitDeploy)),
        Some(State::Ready) if note == eravon_watch::send::OPEN_OFF_NOTE => Ok(Status::said(Word::PaidAwaitOpen, OPEN_OFF_SAYS)),
        Some(State::Ready) if note == eravon_watch::limit::LIMIT_FULL_SAYS => Ok(Status::said(Word::PaidAwaitOpen, note)),
        Some(State::Ready) => Ok(plain(Word::PaidAwaitOpen)),
        Some(State::PendingConsent) | Some(State::PriceStale) | Some(State::Blocked) | Some(State::AwaitPrev) => Ok(Status::said(Word::AwaitDeploy, note)),
        Some(State::DepositShort) => Ok(Status::said(Word::PaidAwaitOpen, DEPOSIT_SHORT_SAYS)),
        Some(State::Expired) => Ok(plain(Word::Expired)),
        Some(State::Revoked) => Ok(plain(Word::Revoked)),
        Some(State::Cancelled) => Ok(plain(Word::Cancelled)),
        Some(State::Deployed) => Err(why("E_ORDERS_STATE", "本机记录已部署,但链上未找到合约")),
        None => Err(why("E_ORDERS_STATE", "本机与链上都找不到该订单")),
    }
}

#[cfg(test)]
mod open_off_tests {
    use super::*;

    #[test]
    fn a_paid_order_waiting_for_the_seller_says_so() {
        let seller = Seen { seller: true, ..Seen::default() };
        let judge_noted = |l, h, n: &str| judge_seen(l, None, h, n, seller.clone(), &Ok(0));
        assert_eq!(super::judge_noted(Some(State::Ready), None, false, "").map(|s| s.word), Ok(Word::AwaitDeploy), "the buyer's unopened order keeps its word");
        let off = judge_noted(Some(State::Ready), false, eravon_watch::send::OPEN_OFF_NOTE).expect("读得出");
        assert_eq!((off.word, off.reason.as_str()), (Word::PaidAwaitOpen, OPEN_OFF_SAYS));
        let full = judge_noted(Some(State::Ready), false, eravon_watch::limit::LIMIT_FULL_SAYS).expect("读得出");
        assert_eq!((full.word, full.reason.as_str()), (Word::PaidAwaitOpen, eravon_watch::limit::LIMIT_FULL_SAYS));
        let short = judge_noted(Some(State::DepositShort), false, "").expect("读得出");
        assert_eq!((short.word, short.reason.as_str()), (Word::PaidAwaitOpen, DEPOSIT_SHORT_SAYS));
        let plain = judge_noted(Some(State::Ready), false, eravon_watch::send::NO_KEY_NOTE).expect("读得出");
        assert_eq!((plain.word, plain.reason.as_str()), (Word::PaidAwaitOpen, ""));
    }

    #[test]
    fn a_pasted_order_says_reading_until_its_balance_is_read_and_opening_while_a_send_is_on_disk() {
        let unread = Seen { seller: true, unread: true, opening: None };
        assert_eq!(judge_seen(Some(State::Awaiting), None, false, "", unread, &Ok(0)).map(|s| s.word), Ok(Word::Reading), "victim: a seller told to chase a buyer whose payment was never read");
        assert_eq!(judge_seen(Some(State::Awaiting), None, false, "", Seen::default(), &Ok(0)).map(|s| s.word), Ok(Word::AwaitPay));
        let tx = format!("0x{}", "31".repeat(32));
        let opening = Seen { seller: true, unread: false, opening: Some(tx.clone()) };
        let open = judge_seen(Some(State::Ready), None, false, "", opening.clone(), &Ok(0)).expect("读得出");
        assert_eq!(open.word, Word::Opening, "victim: a seller who opens the same paid order twice");
        assert_eq!(open.reason, format!("{SENT_SAYS} \u{b7} {tx}"), "victim: a seller on a slow chain who cannot tell which transaction the opening waits on");
        assert_eq!(judge_seen(Some(State::Awaiting), None, false, "", Seen { unread: false, ..opening.clone() }, &Ok(0)).map(|s| s.word), Ok(Word::Opening), "the first send on disk: opening, not reading");
        assert_eq!(judge_seen(Some(State::Expired), None, false, "", opening, &Ok(0)).map(|s| s.word), Ok(Word::Expired), "an expiry refund is not an opening");
    }
}

#[cfg(test)]
mod ended_tests {
    use super::*;
    use eravon_dispute::view::Ev;
    use eravon_terms::u256::U256;

    fn view(phase: u64, events: Vec<(&str, Vec<&str>)>) -> CaseView {
        let n = |x: u64| U256::from_dec(&x.to_string()).unwrap();
        CaseView {
            phase,
            seats: 1,
            premium: n(0),
            deposit: n(0),
            lf_held: n(0),
            pending_redraw: false,
            redraw_deadline: 0,
            judge: "0x11".into(),
            accepted: 7,
            window_end: 1_800_000_000,
            seat_state: Some(2),
            amount: n(1),
            token: "0x22".into(),
            buyer_payout: "0x33".into(),
            seller_fund: "0x44".into(),
            seller_payout: "0x55".into(),
            lf: n(0),
            events: events.into_iter().enumerate().map(|(i, (name, args))| Ev { name: name.into(), block: 10 + i as u64, log_index: 0, tx: String::new(), args: args.into_iter().map(str::to_string).collect() }).collect(),
            past: false,
            logic: "0x66".into(),
        }
    }

    #[test]
    fn why_a_case_ended_is_read_from_its_events() {
        assert_eq!(ended(&view(4, vec![("Refunded", vec!["0"])])), Some(Ended::DeliveryLate));
        assert_eq!(ended(&view(4, vec![("Refunded", vec!["1"])])), Some(Ended::NotAccepted));
        assert_eq!(ended(&view(4, vec![("Refunded", vec!["3"])])), Some(Ended::SellerRefund));
        assert_eq!(ended(&view(8, vec![("Resigned", vec!["0x00", "0"])])), Some(Ended::Declined));
        assert_eq!(ended(&view(8, vec![("Resigned", vec!["0x00", "1"])])), Some(Ended::Resigned));
        assert_eq!(ended(&view(8, vec![("Resigned", vec!["0x00", "3"])])), Some(Ended::NoneDrawn));
        assert_eq!(ended(&view(9, vec![("Disputed", vec![]), ("Resigned", vec!["0x00", "2"]), ("Lapsed", vec!["5000"])])), Some(Ended::ResignedInDispute));
        assert_eq!(ended(&view(9, vec![("Resigned", vec!["0x00", "1"]), ("Disputed", vec![]), ("Lapsed", vec!["0"])])), Some(Ended::DisputedAfterResign));
        assert_eq!(ended(&view(9, vec![("Disputed", vec![]), ("Lapsed", vec!["0"])])), Some(Ended::JudgeLate));
        assert_eq!(ended(&view(5, vec![])), None);
        assert_eq!(ended(&view(2, vec![])), None);
    }

    #[test]
    fn a_seat_is_worded_from_its_view_whatever_the_phase() {
        let at = |phase: u64, pending: bool, accepted: u64, events: Vec<(&str, Vec<&str>)>| {
            let mut v = view(phase, events);
            v.pending_redraw = pending;
            v.accepted = accepted;
            seat(&v)
        };
        assert_eq!(at(1, true, 0, vec![]), Seat::Redraw, "victim: a buyer told the judge has not taken the case while a new judge is being drawn");
        assert_eq!(at(2, true, 7, vec![]), Seat::Redraw, "victim: a buyer told the judge accepted while the seat that accepted has resigned and a new one is being drawn");
        assert_eq!(at(1, false, 0, vec![]), Seat::AwaitAccept, "victim: a seller delivering before the judge has taken the case");
        assert_eq!(at(1, false, 7, vec![]), Seat::Accepted, "victim: a seller held back by a judge card saying the case is still on offer");
        assert_eq!(at(4, false, 0, vec![("Refunded", vec!["1"])]), Seat::NotAccepted, "victim: a buyer refunded on the offer clock told the judge accepted");
        assert_eq!(at(8, false, 0, vec![("Resigned", vec!["0x00", "0"])]), Seat::NotAccepted, "victim: a buyer refunded when the guild declined told the judge accepted");
        assert_eq!(at(8, false, 7, vec![("Resigned", vec!["0x00", "1"])]), Seat::Accepted, "victim: a seller told a judge who took the case and then resigned never took it");
        let phase_one = |pending: bool, accepted: u64| {
            let mut v = view(1, vec![]);
            v.pending_redraw = pending;
            v.accepted = accepted;
            judge(None, Some(&v)).expect("phase 1 reads").word
        };
        assert_eq!([phase_one(true, 0), phase_one(false, 0), phase_one(false, 7)], [Word::AwaitRedraw, Word::AwaitAccept, Word::AwaitDelivery], "the order word asks the same seat");
    }

    #[test]
    fn past_each_clock_the_order_takes_its_overdue_word_and_the_contracts_exits() {
        let at = |phase: u64, pending: bool, accepted: u64, seat_state: u64, handed: bool, now: u64| {
            let mut v = view(phase, vec![]);
            v.pending_redraw = pending;
            v.accepted = accepted;
            v.seat_state = Some(seat_state);
            v.redraw_deadline = 1_800_000_000;
            judge_seen(None, Some(&v), handed, "", Seen::default(), &Ok(now)).expect("reads")
        };
        let end = 1_800_000_000;
        let cases = [
            (1, false, 0, 0, false, Word::AwaitAccept, Word::AcceptOverdue, "victim: a buyer told the judge may still take the case"),
            (1, false, 7, 0, false, Word::AwaitDelivery, Word::DeliveryOverdue, "victim: a seller sent to deliver into a WindowClosed revert"),
            (2, false, 7, 0, false, Word::AwaitConfirm, Word::ConfirmPassed, "victim: an agent offered a dispute the contract refuses"),
            (3, false, 7, 1, false, Word::Disputed, Word::JudgeOverdue, "victim: both parties waiting on a ruling that can no longer land"),
            (2, false, 7, 0, true, Word::ConfirmHanded, Word::ConfirmHanded, "the handed confirm comes first; the clock adds the exit"),
            (1, true, 0, 5, false, Word::AwaitRedraw, Word::AwaitRedraw, "the draw clock takes no word of its own"),
        ];
        for (phase, pending, accepted, state, handed, inside, past, why) in cases {
            assert_eq!(at(phase, pending, accepted, state, handed, end).word, inside, "the last second belongs to the action: {why}");
            let late = at(phase, pending, accepted, state, handed, end + 1);
            assert_eq!(late.word, past, "{why}");
            assert!(late.ran_out.is_some(), "{why}");
        }
        let late_seller = |phase, pending, accepted, state, handed| at(phase, pending, accepted, state, handed, end + 1).acts();
        assert!(!late_seller(1, false, 7, 0, false).contains(&Act::Deliver), "victim: a seller sent to deliver past T1");
        assert_eq!(at(1, false, 7, 0, false, end + 1).lead(), Some(Act::Refund), "past T1 the seller's lead is the refund");
        assert_eq!(at(2, false, 7, 0, false, end + 1).lead(), Some(Act::Advance));
        assert_eq!(at(1, false, 7, 0, false, end + 1).second(), Some(Act::Advance), "past T1 the head carries settle at deadline beside the refund");
        assert_eq!(at(2, false, 7, 0, false, end + 1).second(), None);
        assert_eq!(at(2, false, 7, 0, false, end + 1).buyer_lead(false), Some("confirm"), "victim: a buyer past T2 pointed to settle before confirming receipt");
        assert_eq!(at(1, false, 7, 0, false, end + 1).buyer_lead(false), Some("advance"));
        assert_eq!(at(1, false, 7, 0, false, end).buyer_lead(false), None, "inside a window the page picks its own keys");
        assert!(late_seller(2, false, 7, 0, true).contains(&Act::Advance), "a handed confirm past T2 adds the clock's exit");
        assert!(late_seller(1, true, 0, 5, false).contains(&Act::Advance), "past the draw deadline only advance moves the case");
        assert!(at(1, true, 0, 5, false, end).acts().is_empty(), "inside the draw deadline the desk draws, nothing to press");
        let late_buyer = |phase, accepted, state| at(phase, false, accepted, state, false, end + 1).buyer_acts(false);
        assert!(!late_buyer(2, 7, 0).contains(&"dispute"), "victim: an agent offered a dispute past T2");
        assert!(at(2, false, 7, 0, false, end).buyer_acts(false).contains(&"dispute"));
        assert_eq!(late_buyer(1, 7, 0), &["advance"]);
        assert_eq!(late_buyer(1, 0, 0), &["advance"]);
        assert_eq!(at(1, false, 7, 0, false, end).buyer_acts(false), &["advance"], "inside T1 the advance stays listed, the window stamps it with its due time");
        assert!(late_buyer(3, 7, 1).contains(&"advance"));
        let unread: Result<u64, Why> = Err(("E_CHAIN_UNREAD".into(), "head".into()));
        let v = view(1, vec![]);
        assert_eq!(judge_seen(None, Some(&v), false, "", Seen::default(), &unread).map(|s| s.word), Err(unread.clone().unwrap_err()), "victim: a seller told to deliver while the head is unread; the word is not guessed");
        assert_eq!(judge_seen(None, Some(&view(5, vec![])), false, "", Seen::default(), &unread).map(|s| s.word), Ok(Word::Completed), "a terminal asks no clock");
    }

    #[test]
    fn a_new_overdue_word_is_no_ended_cause_and_holds_the_money_open() {
        for w in [Word::DeliveryOverdue, Word::AcceptOverdue, Word::ConfirmPassed, Word::JudgeOverdue] {
            assert!(!w.done() && !w.unopened(), "{w:?}");
            assert!(![Ended::DeliveryLate.word(), Ended::JudgeLate.word()].contains(&w.word()), "victim: an agent reading state and ended alike: {w:?}");
        }
    }

    #[test]
    fn a_lapse_after_a_declined_or_undrawn_seat_is_the_judge_late() {
        assert_eq!(ended(&view(9, vec![("Resigned", vec!["0x00", "0"]), ("Accepted", vec![]), ("Disputed", vec![]), ("Lapsed", vec!["5000"])])), Some(Ended::JudgeLate));
        assert_eq!(ended(&view(9, vec![("Resigned", vec!["0x00", "3"]), ("Disputed", vec![]), ("Lapsed", vec!["0"])])), Some(Ended::JudgeLate));
    }
}
