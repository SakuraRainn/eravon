use crate::task::Kind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Back {
    Said,
    Vault,
    Gate,
    Path,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnOk {
    Toast,
    Quiet,
    Back(Back),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnErr {
    Said,
    Back(Back),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    Last,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Then {
    Nothing,
}

#[derive(Clone, Copy, Debug)]
pub struct Landing {
    pub kind: Kind,
    pub ok: OnOk,
    pub err: OnErr,
    pub kept: Kept,
    pub then: Then,
}

const fn row(kind: Kind, ok: OnOk, err: OnErr) -> Landing {
    Landing { kind, ok, err, kept: Kept::Last, then: Then::Nothing }
}

const TOAST: OnOk = OnOk::Toast;
const QUIET: OnOk = OnOk::Quiet;
const SAID: OnErr = OnErr::Said;

pub const TABLE: [Landing; 133] = [
    row(Kind::SelfCheck, TOAST, SAID),
    row(Kind::Archive, TOAST, SAID),
    row(Kind::Keystore, TOAST, SAID),
    row(Kind::Vault, OnOk::Back(Back::Vault), OnErr::Back(Back::Vault)),
    row(Kind::Backup, TOAST, SAID),
    row(Kind::Path, OnOk::Back(Back::Path), SAID),
    row(Kind::CliPath, TOAST, SAID),
    row(Kind::Sync, QUIET, SAID),
    row(Kind::Orders, QUIET, SAID),
    row(Kind::Goods, QUIET, SAID),
    row(Kind::Cands, QUIET, SAID),
    row(Kind::Home, QUIET, SAID),
    row(Kind::Remind, QUIET, SAID),
    row(Kind::PayLink, QUIET, SAID),
    row(Kind::Bo, QUIET, SAID),
    row(Kind::History, QUIET, SAID),
    row(Kind::BHome, QUIET, SAID),
    row(Kind::Wallet, QUIET, SAID),
    row(Kind::Settings, QUIET, SAID),
    row(Kind::Export, QUIET, SAID),
    row(Kind::First, QUIET, SAID),
    row(Kind::Door, QUIET, SAID),
    row(Kind::Seat, OnOk::Back(Back::Said), OnErr::Back(Back::Said)),
    row(Kind::Keep, QUIET, SAID),
    row(Kind::OrdersRead, QUIET, SAID),
    row(Kind::CandsRead, QUIET, SAID),
    row(Kind::BoRead, QUIET, SAID),
    row(Kind::WalletRead, QUIET, SAID),
    row(Kind::SettingsRead, QUIET, SAID),
    row(Kind::ExportRead, QUIET, SAID),
    row(Kind::GoodsRead, QUIET, SAID),
    row(Kind::CandsLocal, QUIET, SAID),
    row(Kind::Addrbook, QUIET, SAID),
    row(Kind::ChainCheck, TOAST, SAID),
    row(Kind::ChainGas, QUIET, SAID),
    row(Kind::Flows, QUIET, SAID),
    row(Kind::UpdateCheck, QUIET, SAID),
    row(Kind::UpdateFetch, QUIET, SAID),
    row(Kind::Post, QUIET, SAID),
    row(Kind::Migrate, TOAST, SAID),
    row(Kind::GoodsSave, QUIET, SAID),
    row(Kind::GoodsPublish, QUIET, SAID),
    row(Kind::GoodsFees, QUIET, SAID),
    row(Kind::GoodsPost, QUIET, SAID),
    row(Kind::GoodsRevoke, QUIET, SAID),
    row(Kind::GoodsCompany, QUIET, SAID),
    row(Kind::GoodsAsk, QUIET, SAID),
    row(Kind::OrdersPaste, QUIET, SAID),
    row(Kind::OrdersOpen, QUIET, SAID),
    row(Kind::OrdersRow, QUIET, SAID),
    row(Kind::OrdersLabel, QUIET, SAID),
    row(Kind::OrdersPoll, QUIET, SAID),
    row(Kind::OrdersScan, QUIET, SAID),
    row(Kind::OrdersBump, QUIET, SAID),
    row(Kind::OrdersVoid, QUIET, SAID),
    row(Kind::OrdersDeliverOpen, QUIET, SAID),
    row(Kind::OrdersRefundOpen, QUIET, SAID),
    row(Kind::OrdersEvidenceOpen, QUIET, SAID),
    row(Kind::OrdersJudge, QUIET, SAID),
    row(Kind::OrdersCaseJudge, QUIET, SAID),
    row(Kind::OrdersCaseDocs, QUIET, SAID),
    row(Kind::OrdersSeal, QUIET, SAID),
    row(Kind::OrdersDeliverSave, QUIET, SAID),
    row(Kind::OrdersDeliverPick, QUIET, SAID),
    row(Kind::OrdersKit, QUIET, SAID),
    row(Kind::OrdersEvidencePick, QUIET, SAID),
    row(Kind::OrdersDeliverSend, QUIET, SAID),
    row(Kind::OrdersRefundSend, QUIET, SAID),
    row(Kind::OrdersEvidenceSend, QUIET, SAID),
    row(Kind::OrdersSettle, QUIET, SAID),
    row(Kind::OrdersSigConfirm, QUIET, SAID),
    row(Kind::OrdersSigSettle, QUIET, SAID),
    row(Kind::OrdersCompanyOpen, QUIET, SAID),
    row(Kind::OrdersDeploy, QUIET, SAID),
    row(Kind::OrdersAdvance, QUIET, SAID),
    row(Kind::OrdersAsk, QUIET, SAID),
    row(Kind::OrdersComplaintOpen, QUIET, SAID),
    row(Kind::OrdersComplaint, QUIET, SAID),
    row(Kind::BoOpen, QUIET, SAID),
    row(Kind::BoLink, QUIET, SAID),
    row(Kind::BoJudge, QUIET, SAID),
    row(Kind::BoCaseJudge, QUIET, SAID),
    row(Kind::BoSeal, QUIET, SAID),
    row(Kind::BoConfirmOpen, QUIET, SAID),
    row(Kind::BoConfirm, QUIET, SAID),
    row(Kind::BoConfirmHand, QUIET, SAID),
    row(Kind::BoRefundOpen, QUIET, SAID),
    row(Kind::BoDispute, QUIET, SAID),
    row(Kind::BoCommit, QUIET, SAID),
    row(Kind::BoOffer, QUIET, SAID),
    row(Kind::BoOffersScan, QUIET, SAID),
    row(Kind::BoSettle, QUIET, SAID),
    row(Kind::BoAdvance, QUIET, SAID),
    row(Kind::BoExpire, QUIET, SAID),
    row(Kind::BoCancel, QUIET, SAID),
    row(Kind::BoOpenCase, QUIET, SAID),
    row(Kind::BoPay, QUIET, SAID),
    row(Kind::BoOwed, QUIET, SAID),
    row(Kind::BoSweep, QUIET, SAID),
    row(Kind::BoEvidenceOpen, QUIET, SAID),
    row(Kind::BoAsk, QUIET, SAID),
    row(Kind::BoComplaintOpen, QUIET, SAID),
    row(Kind::BoComplaint, QUIET, SAID),
    row(Kind::WalletAll, QUIET, SAID),
    row(Kind::WalletVault, QUIET, SAID),
    row(Kind::WalletFormer, QUIET, SAID),
    row(Kind::WalletSend, QUIET, SAID),
    row(Kind::WalletDeposit, QUIET, SAID),
    row(Kind::WalletDirect, QUIET, SAID),
    row(Kind::WalletQuote, QUIET, SAID),
    row(Kind::WalletSwap, QUIET, SAID),
    row(Kind::WalletWrap, QUIET, SAID),
    row(Kind::WalletRevoke, QUIET, SAID),
    row(Kind::WalletSwapCancel, QUIET, SAID),
    row(Kind::SettingsGas, QUIET, SAID),
    row(Kind::SettingsCompanyCheck, QUIET, SAID),
    row(Kind::SettingsCompany, QUIET, SAID),
    row(Kind::SettingsTokenAdd, QUIET, SAID),
    row(Kind::SettingsRotate, QUIET, SAID),
    row(Kind::SettingsRotateGo, QUIET, SAID),
    row(Kind::CandsOpen, QUIET, SAID),
    row(Kind::CandsAdd, QUIET, SAID),
    row(Kind::CandsRename, QUIET, SAID),
    row(Kind::CandsRemove, QUIET, SAID),
    row(Kind::ExportRun, QUIET, SAID),
    row(Kind::PostSend, QUIET, SAID),
    row(Kind::PayLinkOpen, QUIET, SAID),
    row(Kind::PayLinkPay, QUIET, SAID),
    row(Kind::PayLinkCompany, QUIET, SAID),
    row(Kind::PayLinkImport, QUIET, SAID),
    row(Kind::PayLinkAsk, QUIET, SAID),
    row(Kind::FirstSeat, QUIET, SAID),
    row(Kind::FirstPayout, QUIET, SAID),
];

pub fn of(k: Kind) -> &'static Landing {
    TABLE.iter().find(|r| r.kind == k).unwrap_or(&TABLE[0])
}

pub fn goes_back(k: Kind, back: Back) -> bool {
    of(k).ok == OnOk::Back(back)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_one_row() {
        assert_eq!(TABLE.len(), Kind::ALL.len());
        for (r, k) in TABLE.iter().zip(Kind::ALL) {
            assert_eq!(r.kind, k, "row out of order or missing");
        }
    }

    #[test]
    fn what_goes_back_goes_back_both_ways() {
        for r in TABLE {
            if let OnOk::Back(b) = r.ok {
                if b != Back::Path {
                    assert_eq!(r.err, OnErr::Back(b), "{:?}", r.kind);
                }
            }
            if let OnErr::Back(b) = r.err {
                assert_eq!(r.ok, OnOk::Back(b), "{:?}", r.kind);
            }
        }
    }
}
