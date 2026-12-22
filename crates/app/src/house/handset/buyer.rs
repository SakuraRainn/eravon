use crate::action::Action as Fam;
use crate::house::action::Action as Step;
use crate::roles::Role;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Buyer,
    Seller,
    Desk,
    Held,
}

impl Side {
    pub fn word(self) -> &'static str {
        match self {
            Side::Buyer => "buyer",
            Side::Seller => "seller",
            Side::Desk => "desk",
            Side::Held => "held",
        }
    }
}

pub const BUYER_ONLY: &str = "E_APP_BUYER_ONLY";

pub fn refused(name: &str) -> String {
    format!("{BUYER_ONLY} · {name}")
}

pub fn step(a: Step) -> Side {
    match a {
        Step::Pin | Step::Unlock | Step::Lock | Step::Forget | Step::Aside | Step::Words | Step::Recover | Step::UseKey | Step::KeyFile |
        Step::Route | Step::Pick | Step::FilePass | Step::Role | Step::Network | Step::First | Step::Way | Step::Reveal | Step::Answer | Step::Skip
        | Step::WizardExit | Step::Selfcheck | Step::Verify | Step::Cells | Step::PickFile | Step::FirstFilePass | Step::SetPin | Step::FirstLabel
        | Step::CandAudit | Step::BoEvidenceJudge | Step::BoEvidenceJudgeClose | Step::BoHistory | Step::BoEvidenceSeal | Step::ComplaintOpen |
        Step::ComplaintWrite | Step::CaseJudge | Step::CaseDocs | Step::InnerBack | Step::LapseOpen | Step::PdDoc | Step::PdImageCheck |
        Step::SetSwitch | Step::SetRemove | Step::SetPrimary | Step::SetNew | Step::SetNewReveal | Step::SetNewAsk | Step::SetNewVerify | Step::SetNewClose |
        Step::SetImport | Step::SetGas | Step::SetPasscode | Step::SetPhrase | Step::SetPhraseClose | Step::SetExport | Step::SetRestore |
        Step::SetEndpoints | Step::SetLang | Step::SetZone | Step::SetEvery | Step::QueueDirectCheck | Step::QueueDirectGiveUp | Step::QueueDirectResend |
        Step::QueueDirectOpen | Step::SetWay | Step::SetLook | Step::SetResetup | Step::SetSection | Step::SetTokenAdd | Step::SetToken |
        Step::SetTokenClose | Step::SetTokenRemove | Step::SetTokenDecimals | Step::SetKey | Step::SetSwitchOpen | Step::SetRename |
        Step::SetKeyClose | Step::SetPastCases | Step::SetNotifyAll | Step::SetNotifyOthers | Step::SetRotate | Step::SetRotateGo | Step::SetAutolock | Step::SetBackup | Step::SetBackupRestore
        | Step::SetRestMode | Step::SetRestAdd | Step::SetChainAdd | Step::SetChainCheck | Step::SetChainRemove | Step::SetChainHome | Step::SetRestRemove | Step::Input
        | Step::Tick | Step::HomeOrder | Step::Page | Step::PageMarked | Step::Seat | Step::IdOpen | Step::IdClose | Step::IdMove | Step::IdHover |
        Step::IdEnter | Step::IdItem | Step::Mode | Step::Close | Step::Url | Step::Refresh | Step::NoteHandle | Step::NoteCopy | Step::HomeRefresh | Step::HomeActs
        | Step::TimeAsk | Step::BoListTab | Step::BoOpen | Step::BoTab | Step::BoReload | Step::BoConfirmOpen | Step::BoConfirm |
        Step::BoConfirmHand | Step::BoRefundOpen | Step::BoDispute | Step::BoCommit | Step::BoOffer | Step::BoOffersScan | Step::BoSettle |
        Step::BoAdvance | Step::BoExpire | Step::BoCancel | Step::BoOpenCase | Step::BoPay | Step::BoOwed | Step::BoSweep | Step::BoEvidenceOpen | Step::BoSearch
        | Step::BoSheet | Step::BoSheetClose | Step::WlReload | Step::WlSend | Step::WlFormerMove | Step::WlAll | Step::WlSheet | Step::WlTx | Step::WlTxs |
        Step::WlCopy | Step::FlowList | Step::FlowDeposit | Step::FlowNext | Step::WlSwapForm | Step::WlQuote | Step::WlSwap | Step::WlWrap | Step::WlUnwrap | Step::WlRevoke | Step::WlSwapCancel | Step::ExTab | Step::ExPicker | Step::ExSearch | Step::ExPick | Step::ExDir | Step::ExRun | Step::ExReload | Step::BoExport |
        Step::PlTab | Step::PlOpen | Step::PlPick | Step::PlFile | Step::PlImport | Step::PlHistory | Step::PlPayout | Step::PlAttach | Step::PlPay
        | Step::PlBack | Step::PlCount | Step::PlStop | Step::BoBackPage | Step::PlFresh | Step::PlForm | Step::PlCompanyOpen | Step::RecoverCancel | Step::UrlOpen | Step::OrderBack
        | Step::BookList | Step::BookAdd | Step::BookRename | Step::BookReaddress | Step::BookRemove | Step::OrderLabel
        | Step::MsgLines | Step::MsgList | Step::MsgInbox | Step::MsgStatus | Step::MsgLine | Step::MsgPick | Step::HomeInbox | Step::MsgRead | Step::MsgSend | Step::MsgSendFile | Step::MsgResend | Step::MsgFetch | Step::MsgMute | Step::MsgReceiving | Step::MsgEvidence | Step::SetMessages | Step::SetInboxAdd | Step::SetInboxRemove | Step::SetFilesAdd | Step::SetFilesRemove | Step::WebAnswer | Step::WebPick
        => Side::Buyer,
        Step::Payout | Step::Fund | Step::OpenWindow | Step::OpenAuto | Step::OpenBuyer | Step::OpeningSave | Step::CandsTab | Step::CandAdd |
        Step::CandOpen | Step::CandTab | Step::CandRename | Step::CandRemove | Step::CandBack | Step::PeNew | Step::PeOpen | Step::PeSet |
        Step::PeChains | Step::PeChainToken | Step::PeEvery | Step::PeSeries | Step::PeTierAdd | Step::PeTierDel | Step::PeTierSet | Step::PeCand |
        Step::PeCands | Step::PeTab | Step::PeSave | Step::PePublish | Step::PePublishNow | Step::PePublishGo | Step::PePublishSend |
        Step::PePublishRead | Step::PePublishCancel | Step::PeImport | Step::PeBundleImport | Step::PeBundleOpen | Step::PeBundlePublish | Step::PeBundleLeave | Step::RelistOpen | Step::RelistAsk | Step::RelistSend | Step::RelistClose | Step::RelistAuto | Step::PeLeave | Step::PeAsk | Step::GoodsSearch | Step::PdOpen |
        Step::PdBack | Step::PdCopy | Step::PdPreview | Step::PdQr | Step::PdQrSave | Step::PdQrCopy | Step::PdQrClose | Step::PdList |
        Step::PdPost | Step::PdFeesConfirm | Step::EvidenceJudge | Step::EvidenceJudgeClose | Step::EvidenceSeal | Step::PdRevoke | Step::PdEdit | Step::PdLeft |
        Step::PdDelete | Step::PdExportProposal | Step::PdCompanyCheck | Step::PeImage | Step::PeImageDel | Step::SetPayout |
        Step::HomeCand | Step::OrderInfo | Step::OrderPaste | Step::OrderOpen | Step::OrderPoll | Step::OrderCompanyOpen | Step::OrderDeploy |
        Step::OrderAdvance | Step::OrderScan | Step::PendingBump | Step::PendingVoid | Step::DeliverOpen | Step::DeliverPick | Step::DeliverNote |
        Step::DeliverMethod | Step::DeliverSend | Step::DeliverClose | Step::TodoCopy | Step::OrderTab | Step::OrderListTab |
        Step::OrderSearch | Step::OrderSearchOff | Step::OrderRow | Step::OrderTerms | Step::OrderHistory | Step::OrderPasteOpen
        | Step::OrderPasteClose | Step::DeliverSave | Step::EvidenceOwn | Step::RefundOpen | Step::RefundSend | Step::RefundClose |
        Step::EvidenceOpen | Step::EvidenceKit | Step::EvidencePick | Step::EvidenceNote | Step::EvidenceSend | Step::EvidenceClose |
        Step::SettleOpen | Step::SettleMake | Step::SettlePreview | Step::SettleClose | Step::SigSettle | Step::SigConfirm | Step::WlVaultSetup |
        Step::WlVaultClose | Step::WlFund | Step::WlFundOwn | Step::OrderExport
        => Side::Seller,
        Step::Skin | Step::Stand | Step::Identity | Step::Passcode | Step::Import | Step::Done | Step::Land | Step::DoorWait | Step::ReadCliPath |
        Step::SetCliPath | Step::SetCliDesktop | Step::UpdateCheck | Step::UpdateFetch | Step::UpdateCancel | Step::UpdateInstall | Step::SetUpdateCheck | Step::SetUpdateFetch | Step::SetUpdateSmall | Step::SetCliAlone | Step::SetCliAnchor | Step::SetCliPassAdd | Step::SetCliPassDrop |
        Step::SetCliPassRead | Step::Word | Step::DoorApprove | Step::DoorDecline | Step::Win | Step::WinPage | Step::WinRail | Step::WinLock |
        Step::WinUnlock | Step::WinKey | Step::WinEndpoints | Step::WinSync | Step::WinGas | Step::WinWalletForm | Step::WinWalletSend |
        Step::WinAwait | Step::WinRelease | Step::WinPick | Step::WinJoin | Step::WinFrame | Step::WinSettle | Step::WinVault | Step::I18nMiss |
        Step::Start | Step::DoorSend | Step::TermsExport
        => Side::Desk,
        Step::TakeOver | Step::SetZikaron | Step::SetZkLink | Step::SetCompany | Step::SetTimeCheck | Step::SetCompanyCheck | Step::PlBump
        => Side::Held,
    }
}

pub fn fam(a: &Fam) -> Side {
    match a {
        Fam::SelfCheck
        | Fam::Measure
        | Fam::ReadIdentities
        | Fam::NewIdentity
        | Fam::ConfirmIdentity { .. }
        | Fam::DropFresh
        | Fam::ImportIdentity { .. }
        | Fam::SwitchIdentity { .. }
        | Fam::DeleteIdentity { .. }
        | Fam::NameIdentity { .. }
        | Fam::SetPin { .. }
        | Fam::Unlock { .. }
        | Fam::Reseal { .. }
        | Fam::ResetEmptyKeybox
        | Fam::SetMachineAside
        | Fam::Lock
        | Fam::ChangePin { .. }
        | Fam::RecoverWords { .. }
        | Fam::RecoverKeystore { .. }
        | Fam::RevealWords { .. }
        | Fam::HideWords
        | Fam::BackupKey { .. }
        | Fam::SetAutoLock { .. }
        | Fam::SetPrimary { .. }
        | Fam::ExportBackup { .. }
        | Fam::PeekBackup { .. }
        | Fam::RestoreBackup { .. }
        | Fam::SetEndpoints { .. }
        | Fam::SetLogAsks { .. }
        | Fam::SetLang { .. }
        | Fam::SetZone { .. }
        | Fam::SetAppearance { .. }
        | Fam::AddChain { .. }
        | Fam::ChooseChain { .. }
        | Fam::CheckChain { .. }
        | Fam::RemoveChain { .. }
        | Fam::ListChains
        | Fam::ReadChainGas
        | Fam::SetRefreshEvery { .. }
        | Fam::SetProxy { .. }
        | Fam::SetRestMode { .. }
        | Fam::AddRest { .. }
        | Fam::RemoveRest { .. }
        | Fam::AddLogIndex { .. }
        | Fam::RemoveLogIndex { .. } => Side::Buyer,
        Fam::SwitchRole { to: Role::Grantee } => Side::Buyer,
        Fam::SwitchRole { to: Role::Author } => Side::Seller,
        Fam::House(act) => step(act.step),
        Fam::Show(_)
        | Fam::Quit
        | Fam::ReadCliPath
        | Fam::SetCliPath { .. }
        | Fam::SetCliAnchor { .. }
        | Fam::SetCliDesktop { .. }
        | Fam::SetCliAlone { .. }
        | Fam::CliAloneOff
        | Fam::FaceConsent { .. }
        | Fam::CliPassAdd { .. }
        | Fam::CliPassDrop { .. }
        | Fam::CheckUpdate
        | Fam::FetchUpdate
        | Fam::CancelUpdate
        | Fam::OpenUpdate
        | Fam::SetUpdateFetch { .. } => Side::Desk,
        Fam::SetUpdateCheck { .. } | Fam::SetUpdateSmall { .. } | Fam::CheckPhoneUpdate { .. } | Fam::PhoneUpdate { .. } => Side::Buyer,
        Fam::OpenHome { .. } | Fam::ChangeHome { .. } | Fam::MigrateHome { .. } | Fam::TakeWriter => Side::Held,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eravon_literals::json::In;

    #[test]
    fn every_step_has_one_side_and_the_buyer_side_is_the_closed_list() {
        let n = |s: Side| Step::ALL.iter().filter(|a| step(**a) == s).count();
        assert_eq!(Step::ALL.len(), 382);
        assert_eq!((n(Side::Buyer), n(Side::Seller), n(Side::Desk), n(Side::Held)), (209, 118, 48, 7), "victim: a phone that lets a seller or desktop step through, or refuses a buyer one");
        for (s, want) in [(Step::PePublish, Side::Seller), (Step::PePublishNow, Side::Seller), (Step::BoSheet, Side::Buyer), (Step::BoSheetClose, Side::Buyer), (Step::QueueDirectOpen, Side::Buyer), (Step::PlBack, Side::Buyer), (Step::UrlOpen, Side::Buyer), (Step::OrderBack, Side::Buyer), (Step::BookAdd, Side::Buyer), (Step::OrderLabel, Side::Buyer), (Step::WlTxs, Side::Buyer), (Step::PlBump, Side::Held), (Step::TakeOver, Side::Held), (Step::Word, Side::Desk)] {
            assert_eq!(step(s), want, "{}", s.name());
        }
    }

    #[test]
    fn every_family_name_is_built_for_the_buyer_or_refused_by_its_name() {
        for name in Fam::NAMES {
            let got = super::super::fam::of(&In::Obj(vec![(super::super::fam::NAME.to_string(), In::Str(name.to_string()))]));
            let by_name = matches!(&got, Err(e) if *e == refused(name));
            let off = ["Show", "Quit", "ReadCliPath", "SetCliPath", "SetCliAnchor", "SetCliDesktop", "SetCliAlone", "CliAloneOff", "FaceConsent", "CliPassAdd", "CliPassDrop", "OpenHome", "ChangeHome", "MigrateHome", "TakeWriter", "CheckUpdate", "FetchUpdate", "CancelUpdate", "OpenUpdate", "SetUpdateFetch"].contains(name);
            assert_eq!(by_name, off, "{name}: {got:?}");
            if let Ok(f) = &got {
                assert_eq!(fam(f), Side::Buyer, "{name}");
            }
        }
        assert_eq!(fam(&Fam::SwitchRole { to: Role::Author }), Side::Seller);
        assert_eq!(fam(&Fam::House(crate::house::act::Act::of(Step::PeNew))), Side::Seller);
        assert_eq!(fam(&Fam::House(crate::house::act::Act::of(Step::BoOpen))), Side::Buyer);
    }

    fn host_sources() -> String {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../android/app/src/main/kotlin/com/kaptonia/eravon/app");
        let mut all: Vec<_> = std::fs::read_dir(&dir).expect("the phone host sources").filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "kt")).collect();
        all.sort();
        all.iter().map(|p| std::fs::read_to_string(p).expect("readable")).collect()
    }

    fn quoted_after(text: &str, lead: &str) -> Vec<String> {
        text.match_indices(lead).filter_map(|(at, _)| text[at + lead.len()..].split('"').next().map(str::to_string)).collect()
    }

    #[test]
    fn every_name_the_phone_host_sends_is_a_buyer_action_the_library_knows() {
        let kt = host_sources();
        let mut names = quoted_after(&kt, "\"do\", \"");
        for (at, _) in kt.match_indices("\"do\", if (") {
            let rest = &kt[at..];
            let line = rest.split('\n').next().unwrap_or_default();
            names.extend(line.split('"').skip(3).step_by(2).take(2).map(str::to_string));
        }
        assert!(names.len() > 30, "the host's family calls are found: {names:?}");
        for name in &names {
            let got = super::super::fam::of(&In::Obj(vec![(super::super::fam::NAME.to_string(), In::Str(name.clone()))]));
            let unknown = matches!(&got, Err(e) if e.starts_with("not an action"));
            assert!(!unknown && !matches!(&got, Err(e) if *e == refused(name)), "victim: a phone user pressing a control whose action the library does not take, so nothing happens: {name}: {got:?}");
        }
        let ports: Vec<String> = kt
            .match_indices("fun ")
            .filter_map(|(at, _)| {
                let rest = &kt[at + 4..];
                let name = rest.split('(').next()?;
                (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric()) && rest[name.len()..].starts_with("(step: String")).then(|| name.to_string())
            })
            .collect();
        assert!(["step", "act", "setting"].iter().all(|p| ports.iter().any(|n| n == p)), "the host's step ports are read from its source: {ports:?}");
        let mut steps: Vec<String> = ports.iter().flat_map(|p| quoted_after(&kt, &format!("{p}(\""))).collect();
        steps.extend(quoted_after(&kt, "check = \""));
        steps.extend(quoted_after(&kt, "attach = \""));
        assert!(steps.len() > 40, "the host's steps are found: {steps:?}");
        for name in &steps {
            let a = Step::of(name).unwrap_or_else(|| panic!("victim: a phone control sending a step the library does not know: {name}"));
            assert_eq!(step(a), Side::Buyer, "a phone control sending a step the phone refuses: {name}");
        }
        let hits = quoted_after(&kt, "hit(host, \"");
        assert!(hits.len() > 8, "the order keys the host names are found: {hits:?}");
        for tag in &hits {
            let known = tag == "export" || crate::house::buyer_orders::HITS.contains(&tag.as_str()) || crate::house::buyer_orders::SHEETS.contains(&tag.as_str());
            assert!(known, "victim: a phone buyer pressing an order key the library does not take: {tag}");
        }
    }

    fn literals_in_call(text: &str, open: usize) -> Vec<String> {
        let (mut depth, mut out, mut cur, mut quoted, mut escaped) = (0usize, Vec::new(), String::new(), false, false);
        for c in text[open..].chars() {
            if quoted {
                if escaped {
                    cur.push(c);
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == '"' {
                    out.push(std::mem::take(&mut cur));
                    quoted = false;
                } else {
                    cur.push(c);
                }
                continue;
            }
            match c {
                '"' => quoted = true,
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
        }
        out
    }

    #[test]
    fn every_word_the_phone_host_takes_whole_has_no_slot_to_fill() {
        let kt = host_sources();
        let mut whole = Vec::new();
        for (at, _) in kt.match_indices("w(") {
            if kt[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                continue;
            }
            let call = literals_in_call(&kt, at + 1);
            if kt[at + 2..].starts_with('"') {
                let name = call.first().cloned().unwrap_or_default();
                assert!(super::super::words::key_of(&name).is_some(), "victim: a phone user seeing ⟦{name}⟧ where a word belongs");
            }
            whole.extend(call.into_iter().filter(|n| super::super::words::key_of(n).is_some()));
        }
        assert!(whole.len() > 250, "the words the host takes whole are found: {}", whole.len());
        for name in &whole {
            for lang in crate::house::i18n::Lang::ALL {
                let (text, _) = super::super::words::word(lang, name);
                assert!(!(0..10).any(|i| text.contains(&format!("{{{i}}}"))), "victim: a phone user reading an unfilled {{n}} in {name} ({text}); a template word goes through Words.fill");
            }
        }
    }
}
