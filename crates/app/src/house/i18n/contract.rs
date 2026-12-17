use crate::lang::Lang;

pub const WORDS: [(&str, &str, &str); 98] = [
    ("AfterExpiry", "提案已过期", "The proposal has expired"),
    ("AlreadyAffirmed", "已同意过这项提案", "This proposal was already approved by you"),
    ("AlreadyFounded", "公司已经设立", "The company is already founded"),
    ("AlreadyInitialized", "订单已经开案", "The order is already open"),
    ("ApproveFailed", "代币授权失败", "The token approval failed"),
    ("BadBuyerSig", "买家签名无效", "The buyer's signature is not valid"),
    ("BadCall", "提案里有一笔调用无效", "A call in the proposal is not valid"),
    ("BadHolders", "持有人名单无效", "The holder list is not valid"),
    ("BadIssue", "增发名单无效", "The issue list is not valid"),
    ("BadMask", "监察设置无效", "The watch setting is not valid"),
    ("BadOffset", "时间偏移无效", "The time offset is not valid"),
    ("BadPasskey", "通行签名无效", "The passkey signature is not valid"),
    ("BadPrev", "上一阶段的订单与本单不符", "The previous stage does not match this order"),
    ("BadProposal", "提案内容无效", "The proposal is not valid"),
    ("BadQuote", "报价无效", "The quote is not valid"),
    ("BadRetention", "留存设置无效", "The retention setting is not valid"),
    ("BadRule", "抽签规则无效", "The drawing rule is not valid"),
    ("BadSeats", "席位数无效", "The seat count is not valid"),
    ("BadSellerSig", "卖家签名无效", "The seller's signature is not valid"),
    ("BadTerms", "条款不合标准", "The terms do not meet the standard"),
    ("BadWindow", "表决期限无效", "The voting window is not valid"),
    ("BeforeDeadline", "表决期限尚未结束", "The voting window has not ended"),
    ("Bound", "已绑定公司", "Already bound to a company"),
    ("BpsOver", "比例超过 100%", "The share is over 100%"),
    ("CallFailed", "提案中的调用失败", "A call in the proposal failed"),
    ("DepositShort", "卖家押金未足额到账", "The seller's deposit did not arrive in full"),
    ("DrawPending", "本块不能抽签", "A draw cannot be made in this block"),
    ("EmptyMembers", "判官名单为空", "The panel is empty"),
    ("EmptyTable", "抽签表为空", "The drawing table is empty"),
    ("EntryMismatch", "裁决记录与摘要不符", "The ruling entry does not match its hash"),
    ("ExpiresNotInFuture", "名单到期时刻已过", "The panel's expiry is not in the future"),
    ("ExtraNotEmpty", "附加数据应为空", "The extra data must be empty"),
    ("FeeOverflow", "费用计算超出上限", "The fee computation overflowed"),
    ("ForeignTable", "抽签表不属于该行会", "The drawing table belongs to another guild"),
    ("FundUnbound", "押金地址未绑定该卖家", "The deposit address is not bound to this seller"),
    ("LengthMismatch", "名单长度不一致", "The lists differ in length"),
    ("ManagerGone", "管理人已更换", "The manager has changed"),
    ("ManagerStructural", "管理人不能提交结构性提案", "A manager cannot post a structural proposal"),
    ("NoMajority", "未获过半同意", "No majority approved"),
    ("NoMember", "抽签表中没有可选判官", "The drawing table names no member"),
    ("NoMembers", "没有可抽的判官", "No judge can be drawn"),
    ("NoPanel", "行会没有可用的判官名单", "The guild has no panel in force"),
    ("NoPanelFace", "订单合约不受理名单", "The order contract does not take a panel"),
    ("NoPayout", "尚未登记收款地址", "No payout address is registered"),
    ("NoProposal", "提案不存在", "The proposal does not exist"),
    ("NoSuchIndex", "名单序号不存在", "The panel index does not exist"),
    ("NotAscending", "名单未按顺序排列", "The panel is not in order"),
    ("NotBuyer", "只有买家可以执行", "Only the buyer can do this"),
    ("NotCompany", "只有公司可以执行", "Only the company can do this"),
    ("NotCurrent", "这把钥已不是现任钥", "This key is no longer the current key"),
    ("NotDirect", "须由判官直接发送", "The judge must send this directly"),
    ("NotForeign", "该代币不能取回", "This token cannot be taken back"),
    ("NotFounded", "公司尚未设立", "The company is not founded"),
    ("NotHolder", "只有持有人可以执行", "Only a holder can do this"),
    ("NotInstance", "不是订单合约", "Not an order contract"),
    ("NotOpen", "席位不在可受理的状态", "The seat cannot take this now"),
    ("NotParty", "只有当事人可以执行", "Only a party can do this"),
    ("NotPayer", "只有出资人可以执行", "Only the payer can do this"),
    ("NotPaying", "公司未开启付款", "The company is not paying"),
    ("NotPending", "提案不在待决状态", "The proposal is not pending"),
    ("NotPendingRedraw", "当前没有待抽的签", "No draw is due"),
    ("NotPoster", "只有管理人可以提交", "Only a manager can post"),
    ("NotPulling", "公司未开启扣款", "The company is not pulling funds"),
    ("NotRegistry", "须在逻辑合约上执行", "This must be done on the logic contract"),
    ("NotSelf", "只能由公司自身调用", "Only the company itself can call this"),
    ("NotSeller", "只有卖家可以执行", "Only the seller can do this"),
    ("OrganFailed", "公司的钱包或账本不可用", "The company's wallet or ledger is not available"),
    ("OverCap", "金额超过报价上限", "The amount is over the quote's cap"),
    ("PanelBookMissing", "该链上没有判官名单簿", "The panel book is missing on this chain"),
    ("PanelExpired", "判官名单已过期", "The panel has expired"),
    ("PanelMismatch", "判官名单与登记的不符", "The panel does not match the record"),
    ("PanelWord", "判官名单的约定与订单不符", "The panel's covenant does not match the order"),
    ("PayoutSet", "收款地址已登记", "The payout address is already registered"),
    ("PullFailed", "扣款失败", "The pull failed"),
    ("QuoteMismatch", "报价与订单不符", "The quote does not match the order"),
    ("RateStale", "价源数据过旧", "The price feed is stale"),
    ("Reentered", "合约正在执行另一步", "The contract is busy with another step"),
    ("RouterGas", "抽签所需的 Gas 不足", "Not enough gas for the draw"),
    ("RouterNoCode", "抽签路由没有合约代码", "The drawing router has no code"),
    ("RungOutOfRange", "裁决档位超出范围", "The ruling rung is out of range"),
    ("SeatsChanged", "席位数已变化", "The seat count has changed"),
    ("SettleExpired", "和解要约已过期", "The settlement offer has expired"),
    ("StageHeld", "上一阶段仍在进行", "The previous stage is still running"),
    ("StageOpen", "上一阶段尚未完成", "The previous stage has not completed"),
    ("SuccessorSet_", "继任已设定", "A successor is already set"),
    ("TableTooLarge", "抽签表过大", "The drawing table is too large"),
    ("TransferFailed", "转账失败", "The transfer failed"),
    ("Underfunded", "余额不足", "Not enough funds"),
    ("UnknownSeat", "席位不存在", "The seat does not exist"),
    ("VerifierMissing", "该链上没有验证合约", "The verifier is missing on this chain"),
    ("WindowClosed", "期限已过", "The deadline has passed"),
    ("WordsDiffer", "判官名单的约定不一致", "The panel's covenants differ"),
    ("WrongAddress", "合约地址与订单不符", "The contract address does not match the order"),
    ("WrongPhase", "订单不在可执行这一步的阶段", "The order is not at a stage that allows this"),
    ("ZeroAddress", "地址不能为空", "The address cannot be empty"),
    ("ZeroManifest", "交付清单哈希不能为零", "The delivery manifest hash cannot be zero"),
    ("ZeroPayout", "收款地址不能为空", "The payout address cannot be empty"),
    ("ZeroWord", "判官约定不能为空", "The covenant cannot be empty"),
];

pub fn said(lang: Lang, name: &str) -> Option<&'static str> {
    WORDS.iter().find(|(n, _, _)| *n == name).map(|(_, zh, en)| match lang {
        Lang::Zh => *zh,
        Lang::En => *en,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_the_contracts_declare_has_words_in_both_languages() {
        let names = eravon_literals::contract::names();
        for n in &names {
            let (zh, en) = (said(Lang::Zh, n), said(Lang::En, n));
            assert!(zh.is_some_and(|w| !w.trim().is_empty()) && en.is_some_and(|w| !w.trim().is_empty()), "victim: a user refused by the contract with {n} and told only its name");
            assert!(!en.unwrap_or_default().chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)), "{n}: the English words carry no Chinese");
        }
        for (n, _, _) in WORDS {
            assert!(names.contains(&n), "{n}: words for an error no contract declares");
        }
        let mut sorted: Vec<&str> = WORDS.iter().map(|(n, _, _)| *n).collect();
        sorted.dedup();
        assert_eq!(sorted.len(), WORDS.len(), "one entry a name");
    }
}
