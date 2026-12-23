macro_rules! kinds {
    ([$($base:ident),* $(,)?] [$($act:ident = $page:ident: $($step:ident)|+ => $name:literal),* $(,)?]) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
        pub enum Kind {
            $($base,)*
            $($act,)*
        }

        impl Kind {
            pub const ALL: [Kind; <[&str]>::len(&[$(stringify!($base),)* $(stringify!($act),)*])] = [$(Kind::$base,)* $(Kind::$act,)*];

            pub fn act_page(self) -> Option<Kind> {
                match self {
                    $(Kind::$act => Some(Kind::$page),)*
                    _ => None,
                }
            }

            pub fn of_act(page: Kind, step: crate::house::action::Action) -> Kind {
                use crate::house::action::Action as Step;
                match (page, step) {
                    $($((Kind::$page, Step::$step))|+ => Kind::$act,)*
                    _ => page,
                }
            }

            fn act_name(self) -> Option<&'static str> {
                match self {
                    $(Kind::$act => Some($name),)*
                    _ => None,
                }
            }
        }
    };
}

kinds!(
    [
        SelfCheck,
        Archive,
        Keystore,
        Vault,
        Backup,
        Path,
        CliPath,
        Sync,
        Orders,
        Goods,
        Cands,
        Home,
        Remind,
        PayLink,
        Bo,
        History,
        BHome,
        Wallet,
        Settings,
        Export,
        First,
        Door,
        Seat,
        Keep,
        OrdersRead,
        CandsRead,
        BoRead,
        WalletRead,
        SettingsRead,
        ExportRead,
        GoodsRead,
        CandsLocal,
        Addrbook,
        ChainCheck,
        ChainGas,
        Flows,
        UpdateCheck,
        UpdateFetch,
        Post,
        Migrate,
    ]
    [
        GoodsSave = Goods: PeSave | PeAsk => "goods-save",
        GoodsPublish = Goods: PePublish | PePublishNow | PePublishGo | PePublishSend => "goods-publish",
        GoodsFees = Goods: PdFeesConfirm => "goods-fees",
        GoodsPost = Goods: PdPost => "goods-post",
        GoodsRevoke = Goods: PdRevoke => "goods-revoke",
        GoodsCompany = Goods: PdCompanyCheck => "goods-company",
        GoodsAsk = Goods: TimeAsk => "goods-ask",
        OrdersPaste = Orders: OrderPaste => "orders-paste",
        OrdersOpen = Orders: OrderOpen | HomeOrder => "orders-open",
        OrdersRow = Orders: OrderRow => "orders-row",
        OrdersLabel = Orders: OrderLabel => "orders-label",
        OrdersPoll = Orders: OrderPoll => "orders-poll",
        OrdersScan = Orders: OrderScan => "orders-scan",
        OrdersBump = Orders: PendingBump => "orders-bump",
        OrdersVoid = Orders: PendingVoid => "orders-void",
        OrdersDeliverOpen = Orders: DeliverOpen => "orders-deliver-open",
        OrdersRefundOpen = Orders: RefundOpen => "orders-refund-open",
        OrdersEvidenceOpen = Orders: EvidenceOpen => "orders-evidence-open",
        OrdersJudge = Orders: EvidenceJudge => "orders-judge",
        OrdersCaseJudge = Orders: CaseJudge => "orders-case-judge",
        OrdersCaseDocs = Orders: CaseDocs => "orders-case-docs",
        OrdersSeal = Orders: EvidenceSeal => "orders-seal",
        OrdersDeliverSave = Orders: DeliverSave => "orders-deliver-save",
        OrdersDeliverPick = Orders: DeliverPick => "orders-deliver-pick",
        OrdersKit = Orders: EvidenceKit => "orders-kit",
        OrdersEvidencePick = Orders: EvidencePick => "orders-evidence-pick",
        OrdersDeliverSend = Orders: DeliverSend => "orders-deliver-send",
        OrdersRefundSend = Orders: RefundSend => "orders-refund-send",
        OrdersEvidenceSend = Orders: EvidenceSend => "orders-evidence-send",
        OrdersSettle = Orders: SettleMake => "orders-settle",
        OrdersSigConfirm = Orders: SigConfirm => "orders-sig-confirm",
        OrdersSigSettle = Orders: SigSettle => "orders-sig-settle",
        OrdersCompanyOpen = Orders: OrderCompanyOpen => "orders-company-open",
        OrdersDeploy = Orders: OrderDeploy => "orders-deploy",
        OrdersAdvance = Orders: OrderAdvance => "orders-advance",
        OrdersAsk = Orders: TimeAsk => "orders-ask",
        OrdersComplaintOpen = Orders: ComplaintOpen => "orders-complaint-open",
        OrdersComplaint = Orders: ComplaintWrite => "orders-complaint",
        BoOpen = Bo: BoOpen | HomeOrder => "bo-open",
        BoLink = Bo: Url => "bo-link",
        BoJudge = Bo: BoEvidenceJudge => "bo-judge",
        BoCaseJudge = Bo: CaseJudge => "bo-case-judge",
        BoSeal = Bo: BoEvidenceSeal => "bo-seal",
        BoConfirmOpen = Bo: BoConfirmOpen => "bo-confirm-open",
        BoConfirm = Bo: BoConfirm => "bo-confirm",
        BoConfirmHand = Bo: BoConfirmHand => "bo-confirm-hand",
        BoRefundOpen = Bo: BoRefundOpen => "bo-refund-open",
        BoDispute = Bo: BoDispute => "bo-dispute",
        BoCommit = Bo: BoCommit => "bo-commit",
        BoOffer = Bo: BoOffer => "bo-offer",
        BoOffersScan = Bo: BoOffersScan => "bo-offers-scan",
        BoSettle = Bo: BoSettle => "bo-settle",
        BoAdvance = Bo: BoAdvance => "bo-advance",
        BoExpire = Bo: BoExpire => "bo-expire",
        BoCancel = Bo: BoCancel => "bo-cancel",
        BoOpenCase = Bo: BoOpenCase => "bo-open-case",
        BoPay = Bo: BoPay => "bo-pay",
        BoOwed = Bo: BoOwed => "bo-owed",
        BoSweep = Bo: BoSweep => "bo-sweep",
        BoEvidenceOpen = Bo: BoEvidenceOpen => "bo-evidence-open",
        BoAsk = Bo: TimeAsk => "bo-ask",
        BoComplaintOpen = Bo: ComplaintOpen => "bo-complaint-open",
        BoComplaint = Bo: ComplaintWrite => "bo-complaint",
        WalletAll = Wallet: WlAll => "wallet-all",
        WalletVault = Wallet: WlVaultSetup => "wallet-vault",
        WalletFormer = Wallet: WlFormerMove => "wallet-former",
        WalletSend = Wallet: WlSend => "wallet-send",
        WalletDeposit = Wallet: FlowDeposit | FlowNext => "wallet-deposit",
        WalletDirect = Wallet: QueueDirectCheck | QueueDirectGiveUp | QueueDirectResend => "wallet-direct",
        WalletQuote = Wallet: WlQuote | WlSwapForm => "wallet-quote",
        WalletSwap = Wallet: WlSwap => "wallet-swap",
        WalletWrap = Wallet: WlWrap | WlUnwrap => "wallet-wrap",
        WalletRevoke = Wallet: WlRevoke => "wallet-revoke",
        WalletSwapCancel = Wallet: WlSwapCancel => "wallet-swap-cancel",
        SettingsGas = Settings: SetGas => "settings-gas",
        SettingsCompanyCheck = Settings: SetCompanyCheck => "settings-company-check",
        SettingsCompany = Settings: SetCompany => "settings-company",
        SettingsTokenAdd = Settings: SetTokenAdd => "settings-token-add",
        SettingsRotate = Settings: SetRotate => "settings-rotate",
        SettingsRotateGo = Settings: SetRotateGo => "settings-rotate-go",
        CandsOpen = Cands: CandOpen => "cands-open",
        CandsAdd = Cands: CandAdd => "cands-add",
        CandsRename = Cands: CandRename => "cands-rename",
        CandsRemove = Cands: CandRemove => "cands-remove",
        ExportRun = Export: ExRun => "export-run",
        PostSend = Post: MsgSend | MsgSendFile => "post-send",
        PayLinkOpen = PayLink: PlOpen => "paylink-open",
        PayLinkPay = PayLink: PlPay => "paylink-pay",
        PayLinkCompany = PayLink: PlCompanyOpen => "paylink-company",
        PayLinkImport = PayLink: PlImport => "paylink-import",
        PayLinkAsk = PayLink: TimeAsk => "paylink-ask",
        FirstSeat = First: Role => "first-seat",
        FirstPayout = First: Payout => "first-payout",
    ]
);

impl Kind {
    pub fn waited_at_quit(self) -> bool {
        match self {
            Kind::Keystore | Kind::Vault | Kind::Backup | Kind::Goods | Kind::Cands | Kind::Settings | Kind::Export | Kind::First | Kind::Door | Kind::Seat | Kind::Keep => true,
            Kind::SelfCheck | Kind::Archive | Kind::Sync | Kind::Orders | Kind::Home | Kind::Remind | Kind::PayLink | Kind::Bo | Kind::History | Kind::BHome | Kind::Wallet
            | Kind::OrdersRead | Kind::CandsRead | Kind::BoRead | Kind::WalletRead | Kind::SettingsRead | Kind::ExportRead | Kind::GoodsRead | Kind::CandsLocal | Kind::Addrbook
            | Kind::Path
            | Kind::CliPath
            | Kind::ChainCheck
            | Kind::ChainGas
            | Kind::Flows
            | Kind::UpdateCheck
            | Kind::UpdateFetch | Kind::Post => false,
            Kind::Migrate => true,
            k => k.page_of().waited_at_quit(),
        }
    }

    pub fn writes_local(self) -> bool {
        match self {
            Kind::Keystore | Kind::Goods | Kind::Cands | Kind::Orders | Kind::PayLink | Kind::Bo | Kind::Wallet | Kind::Settings | Kind::Door | Kind::Seat | Kind::Keep | Kind::ChainCheck => true,
            Kind::OrdersRead | Kind::CandsRead | Kind::BoRead | Kind::WalletRead | Kind::SettingsRead => true,
            Kind::SelfCheck | Kind::Archive | Kind::Vault | Kind::Backup | Kind::Sync | Kind::Home | Kind::Remind | Kind::History | Kind::BHome | Kind::Export | Kind::First | Kind::Path | Kind::CliPath => false,
            Kind::ExportRead | Kind::GoodsRead | Kind::CandsLocal | Kind::Addrbook | Kind::ChainGas | Kind::Flows | Kind::UpdateCheck | Kind::UpdateFetch | Kind::Post | Kind::Migrate => false,
            k => k.page_of().writes_local(),
        }
    }

    pub fn reads_logs_by_index(self) -> bool {
        !matches!(self, Kind::UpdateCheck | Kind::UpdateFetch)
    }

    pub fn follows_source(self) -> bool {
        match self {
            Kind::SelfCheck | Kind::Keystore | Kind::Vault | Kind::Backup | Kind::Path | Kind::CliPath | Kind::First | Kind::Door | Kind::Seat | Kind::Keep | Kind::ChainCheck | Kind::ChainGas | Kind::Flows | Kind::UpdateCheck | Kind::UpdateFetch | Kind::Post | Kind::Migrate => false,
            Kind::Archive | Kind::Sync | Kind::Orders | Kind::Goods | Kind::Cands | Kind::Home | Kind::Remind | Kind::PayLink | Kind::Bo | Kind::History | Kind::BHome | Kind::Wallet | Kind::Settings | Kind::Export => true,
            Kind::OrdersRead | Kind::CandsRead | Kind::BoRead | Kind::WalletRead | Kind::SettingsRead | Kind::ExportRead | Kind::GoodsRead | Kind::CandsLocal | Kind::Addrbook => true,
            k => k.page_of().follows_source(),
        }
    }

    pub fn cut_when_dropped(self) -> bool {
        matches!(self, Kind::Sync | Kind::Home | Kind::BHome | Kind::Remind | Kind::History | Kind::WalletRead | Kind::ExportRead | Kind::CandsRead)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::SelfCheck => "selfcheck",
            Kind::Archive => "archive",
            Kind::Keystore => "keystore",
            Kind::Vault => "vault",
            Kind::Backup => "backup",
            Kind::Path => "path",
            Kind::CliPath => "clipath",
            Kind::Sync => "sync",
            Kind::Orders => "orders",
            Kind::Goods => "goods",
            Kind::Cands => "cands",
            Kind::Home => "home",
            Kind::Remind => "remind",
            Kind::PayLink => "paylink",
            Kind::Bo => "bo",
            Kind::History => "history",
            Kind::BHome => "bhome",
            Kind::Wallet => "wallet",
            Kind::Settings => "settings",
            Kind::Export => "export",
            Kind::First => "first",
            Kind::Door => "door",
            Kind::Seat => "seat",
            Kind::Keep => "keep",
            Kind::OrdersRead => "orders-read",
            Kind::CandsRead => "cands-read",
            Kind::BoRead => "bo-read",
            Kind::WalletRead => "wallet-read",
            Kind::SettingsRead => "settings-read",
            Kind::ExportRead => "export-read",
            Kind::GoodsRead => "goods-read",
            Kind::CandsLocal => "cands-local",
            Kind::Addrbook => "addrbook",
            Kind::ChainCheck => "chain-check",
            Kind::ChainGas => "chain-gas",
            Kind::Flows => "flows",
            Kind::UpdateCheck => "update-check",
            Kind::UpdateFetch => "update-fetch",
            Kind::Post => "post",
            Kind::Migrate => "migrate",
            k => k.act_name().unwrap_or("act"),
        }
    }
}

impl Kind {
    pub fn keeps_reads(self) -> bool {
        match self {
            Kind::Orders | Kind::Goods | Kind::Cands | Kind::Home | Kind::PayLink | Kind::Bo | Kind::History | Kind::BHome | Kind::Wallet | Kind::Settings | Kind::Export | Kind::First | Kind::Door => true,
            Kind::OrdersRead | Kind::CandsRead | Kind::BoRead | Kind::WalletRead | Kind::SettingsRead | Kind::ExportRead | Kind::GoodsRead | Kind::CandsLocal | Kind::Addrbook => true,
            Kind::Sync | Kind::SelfCheck | Kind::Archive | Kind::Keystore | Kind::Vault | Kind::Backup | Kind::Path | Kind::CliPath | Kind::Remind | Kind::Seat | Kind::Keep | Kind::ChainCheck | Kind::ChainGas | Kind::Flows | Kind::UpdateCheck | Kind::UpdateFetch | Kind::Post | Kind::Migrate => false,
            k => k.page_of().keeps_reads(),
        }
    }

    pub fn reads_nodes(self) -> bool {
        false
    }

    pub fn keeper() -> Option<std::sync::Arc<dyn eravon_chain::settled::Keep>> {
        crate::chainx::settled_keeper()
    }

    pub fn carries(self) -> bool {
        false
    }

    pub fn read_of(self) -> Option<Kind> {
        match self {
            Kind::Orders => Some(Kind::OrdersRead),
            Kind::Cands => Some(Kind::CandsRead),
            Kind::Bo => Some(Kind::BoRead),
            Kind::Wallet => Some(Kind::WalletRead),
            Kind::Settings => Some(Kind::SettingsRead),
            Kind::Export => Some(Kind::ExportRead),
            Kind::Goods => Some(Kind::GoodsRead),
            _ => None,
        }
    }

    pub fn shown(self) -> Kind {
        self.act_page().unwrap_or(self)
    }

    pub fn page_of(self) -> Kind {
        match self {
            Kind::OrdersRead => Kind::Orders,
            Kind::CandsRead => Kind::Cands,
            Kind::BoRead => Kind::Bo,
            Kind::WalletRead => Kind::Wallet,
            Kind::SettingsRead => Kind::Settings,
            Kind::ExportRead => Kind::Export,
            Kind::GoodsRead => Kind::Goods,
            Kind::CandsLocal => Kind::Cands,
            k => k.act_page().unwrap_or(k),
        }
    }
}

impl Kind {
    pub fn doing(self, writes: bool, company: bool) -> crate::house::i18n::Key {
        use crate::house::i18n::Key as K;
        match self {
            Kind::SelfCheck => K::DoingSelfCheck,
            Kind::Archive => K::DoingArchive,
            Kind::Keystore => K::DoingKeystore,
            Kind::Vault => K::DoingVault,
            Kind::Backup => K::DoingBackup,
            Kind::Path => K::DoingPath,
            Kind::CliPath => K::DoingCliPath,
            Kind::Sync => K::DoingSync,
            Kind::Orders | Kind::Bo if writes => K::DoingSaveOrders,
            Kind::Orders | Kind::Bo | Kind::OrdersRead | Kind::BoRead => K::DoingReadOrders,
            Kind::Goods if writes => K::DoingSaveGoods,
            Kind::Goods | Kind::GoodsRead => K::DoingReadGoods,
            Kind::Cands if writes => K::DoingSaveCands,
            Kind::Cands | Kind::CandsRead | Kind::CandsLocal => K::DoingReadCands,
            Kind::Addrbook => K::DoingReadAddrbook,
            Kind::Home | Kind::BHome => K::DoingReadHome,
            Kind::Remind => K::DoingReadRemind,
            Kind::PayLink => K::DoingReadLink,
            Kind::History => K::DoingReadHistory,
            Kind::Wallet if writes => K::DoingSaveWallet,
            Kind::Wallet | Kind::WalletRead => K::DoingReadWallet,
            Kind::Settings if writes => K::DoingSaveSettings,
            Kind::Settings | Kind::SettingsRead => K::DoingReadSettings,
            Kind::Export => K::DoingExport,
            Kind::ExportRead => K::DoingReadExport,
            Kind::First => K::DoingFirst,
            Kind::Door => K::DoingDoor,
            Kind::Seat => K::DoingSeat,
            Kind::Keep => K::DoingKeep,
            Kind::ChainCheck => K::DoingChainCheck,
            Kind::ChainGas => K::DoingChainGas,
            Kind::Flows => K::DoingFlows,
            Kind::UpdateCheck => K::DoingUpdateCheck,
            Kind::UpdateFetch => K::DoingUpdateFetch,
            Kind::Post | Kind::PostSend => K::DoingReadHome,
            Kind::Migrate => K::DoingMigrate,
            Kind::GoodsSave => K::DoingSaveDraft,
            Kind::GoodsPublish | Kind::GoodsPost => K::DoingPublish,
            Kind::GoodsFees => K::DoingResign,
            Kind::GoodsRevoke => K::DoingRevoke,
            Kind::GoodsCompany => K::DoingCheckRegistry,
            Kind::GoodsAsk | Kind::OrdersAsk | Kind::BoAsk | Kind::PayLinkAsk => K::DoingCarryOn,
            Kind::OrdersPaste => K::DoingPasteReceipt,
            Kind::OrdersOpen | Kind::OrdersRow | Kind::OrdersPoll | Kind::BoOpen | Kind::BoConfirmOpen => K::DoingReadOrders,
            Kind::OrdersLabel => K::DoingSaveLabel,
            Kind::OrdersScan => K::DoingScanOrders,
            Kind::OrdersBump => K::DoingBump,
            Kind::OrdersVoid => K::DoingVoid,
            Kind::OrdersDeliverOpen => K::DoingReadDelivery,
            Kind::OrdersRefundOpen | Kind::BoRefundOpen => K::DoingReadRefund,
            Kind::OrdersEvidenceOpen | Kind::BoEvidenceOpen => K::DoingReadEvidence,
            Kind::OrdersJudge | Kind::OrdersCaseJudge | Kind::BoJudge | Kind::BoCaseJudge => K::DoingReadJudge,
            Kind::OrdersCaseDocs => K::DoingReadCaseDocs,
            Kind::OrdersSeal | Kind::BoSeal => K::DoingSealEvidence,
            Kind::OrdersDeliverSave => K::DoingSaveDelivery,
            Kind::OrdersDeliverPick | Kind::OrdersEvidencePick | Kind::OrdersKit => K::DoingReadFiles,
            Kind::OrdersDeliverSend | Kind::OrdersRefundSend | Kind::OrdersEvidenceSend | Kind::OrdersSettle if company => K::DoingExportProposal,
            Kind::OrdersDeliverSend => K::DoingDeliver,
            Kind::OrdersRefundSend => K::DoingConfirmRefund,
            Kind::OrdersEvidenceSend | Kind::BoCommit => K::DoingSubmitEvidence,
            Kind::OrdersSettle => K::DoingMakeOffer,
            Kind::OrdersSigConfirm => K::DoingSigConfirm,
            Kind::OrdersSigSettle => K::DoingSigSettle,
            Kind::OrdersCompanyOpen | Kind::PayLinkCompany => K::DoingExportOpening,
            Kind::OrdersDeploy | Kind::BoOpenCase => K::DoingOpenCase,
            Kind::OrdersAdvance | Kind::BoAdvance => K::DoingAdvance,
            Kind::OrdersComplaintOpen | Kind::BoComplaintOpen => K::DoingReadComplaint,
            Kind::OrdersComplaint | Kind::BoComplaint => K::DoingComplaint,
            Kind::BoLink | Kind::PayLinkOpen => K::DoingReadLink,
            Kind::BoConfirm | Kind::BoConfirmHand => K::DoingConfirm,
            Kind::BoDispute => K::DoingDispute,
            Kind::BoOffer | Kind::BoOffersScan => K::DoingReadOffers,
            Kind::BoSettle => K::DoingSettle,
            Kind::BoExpire => K::DoingRefund,
            Kind::BoCancel => K::DoingCancel,
            Kind::BoPay | Kind::PayLinkPay => K::DoingPay,
            Kind::BoOwed => K::DoingReadOwed,
            Kind::BoSweep => K::DoingWithdraw,
            Kind::WalletAll => K::DoingReadWallet,
            Kind::WalletFormer => K::DoingFormerMove,
            Kind::WalletSend => K::DoingSend,
            Kind::WalletDeposit => K::DoingDeposit,
            Kind::WalletVault => K::DoingAdjust,
            Kind::WalletDirect => K::DoingDirect,
            Kind::WalletQuote => K::DoingQuote,
            Kind::WalletSwap => K::DoingSwap,
            Kind::WalletWrap => K::DoingWrap,
            Kind::WalletRevoke => K::DoingUnapprove,
            Kind::WalletSwapCancel => K::DoingUnapprove,
            Kind::SettingsGas => K::DoingReadGas,
            Kind::SettingsCompanyCheck => K::DoingCompanyCheck,
            Kind::SettingsCompany => K::DoingCompany,
            Kind::SettingsTokenAdd => K::DoingTokenAdd,
            Kind::SettingsRotate => K::DoingReadRotate,
            Kind::SettingsRotateGo => K::DoingRotate,
            Kind::CandsOpen => K::DoingReadCand,
            Kind::CandsAdd => K::DoingCandAdd,
            Kind::CandsRename => K::DoingRename,
            Kind::CandsRemove => K::DoingRemove,
            Kind::ExportRun => K::DoingExport,
            Kind::PayLinkImport => K::DoingImport,
            Kind::FirstSeat => K::DoingSeatSet,
            Kind::FirstPayout => K::DoingPayout,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Kind;
    use crate::house::action::Action as Step;

    #[test]
    fn each_action_that_runs_behind_has_its_own_kind_on_its_own_page_and_its_own_name() {
        let acts: Vec<Kind> = Kind::ALL.iter().copied().filter(|k| k.act_page().is_some()).collect();
        assert!(acts.len() > 80, "{}", acts.len());
        for k in &acts {
            let page = k.page_of();
            assert!(page.act_page().is_none() && page.read_of().is_some() || matches!(page, Kind::PayLink | Kind::First | Kind::Post), "{k:?} sits on a page: {page:?}");
            assert_eq!(k.read_of(), None, "{k:?}");
            assert_eq!((k.writes_local(), k.waited_at_quit(), k.follows_source(), k.keeps_reads()), (page.writes_local(), page.waited_at_quit(), page.follows_source(), page.keeps_reads()), "{k:?} keeps its page's ways");
        }
        let mut names: Vec<&str> = Kind::ALL.iter().map(|k| k.as_str()).collect();
        names.sort_unstable();
        let n = names.len();
        names.dedup();
        assert_eq!(names.len(), n, "every kind is named once");
        let asked: Vec<Kind> = [Kind::Goods, Kind::Orders, Kind::Bo, Kind::PayLink].iter().map(|p| Kind::of_act(*p, Step::TimeAsk)).collect();
        assert_eq!(asked, vec![Kind::GoodsAsk, Kind::OrdersAsk, Kind::BoAsk, Kind::PayLinkAsk], "one step on four pages is four kinds");
        assert_eq!(Kind::of_act(Kind::Wallet, Step::WlSend), Kind::WalletSend);
        assert_ne!(Kind::of_act(Kind::Wallet, Step::WlSend), Kind::of_act(Kind::Wallet, Step::WlFormerMove));
        assert_eq!(Kind::of_act(Kind::Goods, Step::WlSend), Kind::Goods, "a step that is not this page's runs as the page");
        assert!(Kind::ALL.iter().all(|k| k.shown().act_page().is_none() && (k.act_page().is_some() || k.shown() == *k)), "the door lists an action's run under its page's name, every other kind under its own");
    }
}
