use super::*;
use crate::house::action::Action as Step;
use crate::house::i18n::Key as K;
use crate::house::seller::bundle::{Gap, View};

fn chain_said(chain: u64) -> String {
    crate::house::coin::chain_name(chain, None)
}

pub(super) fn refused_line(lang: crate::lang::Lang, name: &str, args: &[String]) -> (String, String) {
    let t = |k| crate::house::i18n::get(lang, k).0;
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let fill = |k| crate::house::i18n::filln_in(lang, k, &a);
    let cell = |c: &str| match c {
        "name" => t(K::GoodsName),
        "description" => t(K::PlSegGoods),
        "price" => t(K::GoodsPrice),
        "t1" => t(K::GoodsT1),
        "t2" => t(K::GoodsT2),
        "ladder" => t(K::GoodsLadder),
        "deliveryNote" => t(K::GoodsDeliveryNote),
        other => other.to_string(),
    };
    let field = |k| {
        let mut b = a.clone();
        let shown = b.get(1).map(|x| cell(x)).unwrap_or_default();
        if b.len() > 1 {
            b[1] = &shown;
        }
        crate::house::i18n::filln_in(lang, k, &b)
    };
    let head = match name {
        eravon_goods::bundle::E_BUNDLE_FILE if !a.is_empty() => fill(K::BundleFileN),
        eravon_goods::bundle::E_BUNDLE_IMAGE if !a.is_empty() => fill(K::BundleImageN),
        eravon_goods::bundle::E_BUNDLE_REFS if !a.is_empty() => fill(K::BundleRefsN),
        eravon_goods::bundle::E_BUNDLE_DRAFT if a.len() == 2 => field(K::BundleDraftN),
        eravon_goods::bundle::E_BUNDLE_CR if a.len() == 2 => field(K::BundleCrN),
        eravon_goods::bundle::E_BUNDLE_NO_CHAIN if !a.is_empty() => fill(K::BundleNoChainN),
        eravon_goods::bundle::E_BUNDLE_CANDS_FULL if a.len() == 3 => fill(K::BundleFullN),
        n => crate::house::refusal::line(lang, n, ""),
    };
    (head, crate::house::refusal::next(lang, name).unwrap_or_default())
}

impl Win {
    pub(super) fn goods_bundle(&mut self, ui: &mut egui::Ui, v: &View) {
        let lang = crate::lang::lang();
        let t = |k: K| crate::house::i18n::get(lang, k).0;
        self.hero_keys(ui, &t(K::BundlePreview), &v.site, &[]);
        let mut go: Option<crate::house::seller::bundle::Gap> = None;
        let mut copied = None;
        card::section(ui, &t(K::GoodsBasics), "", |ui| {
            card::form(ui, |ui, f| {
                if !v.site.is_empty() {
                    let from = if v.url.is_empty() { v.site.clone() } else { format!("{} · {}", v.site, v.url) };
                    f.with(ui, &t(K::BundleFrom), &t(K::BundleFromSub), |ui| ui.label(from));
                }
                copied = f.info(ui, &t(K::BundleFingerprint), card::Show::CopyAs(&v.short(), &v.fingerprint));
                let chains: Vec<String> = v.chains.iter().map(|c| chain_said(*c)).collect();
                f.info(ui, &t(K::GoodsPublishChains), card::Show::Text(&chains.join(&t(K::ListJoin))));
                for c in &v.skipped {
                    f.info(ui, &chain_said(*c), card::Show::Mark(mark::Mark::Warn, &t(K::BundleSkipped)));
                }
            });
        });
        tell_copied(ui.ctx(), copied);
        card::section(ui, &crate::house::i18n::filln(K::BundleProductsN, &[&v.products.len().to_string()]), "", |ui| {
            for p in &v.products {
                let head = if p.stages > 1 { format!("{} · {}", p.name, crate::house::i18n::filln(K::GoodsSeriesStage, &[&p.stage.to_string(), &p.stages.to_string()])) } else { p.name.clone() };
                card::group_title(ui, &head);
                card::form(ui, |ui, f| {
                    f.info(ui, &t(K::GoodsPrice), card::Show::Text(&format!("{} {}", p.price, v.token)));
                    f.info(ui, &t(K::GoodsT1), card::Show::Text(&p.t1));
                    f.info(ui, &t(K::GoodsT2), card::Show::Text(&p.t2));
                    let ladder: Vec<String> = p.ladder.iter().map(|(n, pct)| format!("{n} {pct}%")).collect();
                    f.info(ui, &t(K::GoodsLadder), card::Show::Text(&ladder.join(&t(K::ListJoin))));
                    for (name, bytes) in &p.images {
                        f.info(ui, &t(K::GoodsImages), card::Show::Text(&format!("{name} · {} · {}", crate::house::shown::figure::size_say(*bytes), t(K::PlSegHeld))));
                    }
                    if !p.description.trim().is_empty() {
                        f.info(ui, &t(K::PlSegGoods), card::Show::Text(&p.description));
                    }
                    for chain in v.chains.iter().filter(|c| !p.pieces.iter().any(|(x, _)| x == *c)) {
                        f.info(ui, &chain_said(*chain), card::Show::Mark(mark::Mark::Warn, &t(K::BundleNotSaved)));
                    }
                    for (chain, got) in &p.pieces {
                        let state = match got {
                            Ok(sv) if !sv.draft && !sv.pending.iter().any(|x| x == eravon_goods::goods::POST) => (mark::Mark::Ok, t(K::GoodsLinkLive)),
                            Ok(sv) if !sv.draft => (mark::Mark::Busy, t(K::BundleSignedPosting)),
                            Ok(_) if v.publishing => (mark::Mark::Busy, t(K::BundleSigning)),
                            Ok(_) => (mark::Mark::Todo, t(K::GoodsDraft)),
                            Err(e) if e.name == eravon_cli::deskops::bundle::E_BUNDLE_PREV_STAGE => (mark::Mark::Warn, t(K::BundlePrevFailed)),
                            Err(e) => (mark::Mark::Bad, crate::house::i18n::filln(K::BundleFailedN, &[&crate::house::refusal::line(lang, &e.name, &e.detail)])),
                        };
                        f.info(ui, &chain_said(*chain), card::Show::Mark(state.0, &state.1));
                        if let Ok(sv) = got {
                            for fee in &sv.resolved.fees {
                                let who = v.cands.iter().find(|c| fee.candidate.to_ascii_lowercase().ends_with(&c.address)).map_or_else(|| eravon_orders::table::short(&fee.candidate), |c| c.label.clone());
                                if let Ok(q) = &fee.priced {
                                    let m = |x: &eravon_terms::u256::U256| crate::house::coin::pair(*chain, lang, &x.to_dec(), fee.decimals, &fee.token).0;
                                    f.info(ui, &format!("{} · {who}", chain_said(*chain)), card::Show::Text(&format!("{} {} · {} {} · {} {}", t(K::CandsQPremium), m(&q.premium), t(K::OrdersKvLf), m(&q.lf), t(K::OrdersKvBond), m(&q.deposit))));
                                }
                            }
                        }
                    }
                });
            }
        });
        card::section(ui, &t(K::CandsJudges), "", |ui| {
            card::form(ui, |ui, f| {
                for c in &v.cands {
                    let kind = if c.kind == eravon_goods::bundle::KIND_GUILD { t(K::CandsGuild) } else { t(K::PlCands) };
                    let title = if c.label.is_empty() { kind.clone() } else { format!("{} · {kind}", c.label) };
                    if c.added {
                        f.info(ui, &title, card::Show::Pill(&t(K::BundleAdded), eravon_ui::palette::Tone::Blue));
                    }
                    f.info(ui, &title, card::Show::Mono(&c.address));
                }
            });
        });
        if !v.deposits.is_empty() {
            card::section(ui, &t(K::BundleDeposit), "", |ui| {
                card::form(ui, |ui, f| {
                    for (chain, need, unread) in &v.deposits {
                        match unread {
                            Some(n) => f.info(ui, &chain_said(*chain), card::Show::Mark(mark::Mark::Warn, &crate::house::refusal::line(lang, n, ""))),
                            None => f.info(ui, &chain_said(*chain), card::Show::Text(need)),
                        };
                    }
                });
            });
        }
        if !v.gaps.is_empty() {
            card::section(ui, "", "", |ui| {
                card::form(ui, |ui, f| {
                    for g in &v.gaps {
                        let (say, key) = gap_said(lang, g, v);
                        if f.act(ui, &say, "", key::Key::new(&key, Role::Secondary)).clicked() {
                            go = Some(g.clone());
                        }
                    }
                });
            });
        }
        let total = v.total();
        let listed = v.listed();
        let publish_word = if v.fees_moved {
            t(K::GoodsPublishNewFees)
        } else if listed > 0 && listed < total {
            t(K::BundleRest)
        } else {
            crate::house::i18n::filln(K::GoodsPublishToN, &[&v.chains.len().to_string()])
        };
        let busy = v.publishing || self.shell.house_in_flight(crate::task::Kind::Goods);
        let (mut keep, mut publish) = (false, false);
        eravon_ui::formparts::page_bar(ui, |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if listed < total {
                    publish = key::show(ui, key::Key::new(&publish_word, Role::Primary).enabled(v.ready() && !busy).phase(if busy { key::Phase::Busy { frac: None } } else { key::Phase::Idle })).clicked();
                }
                let leave = match v.leave() {
                    crate::house::seller::bundle::Leave::Close => t(K::BundleClose),
                    crate::house::seller::bundle::Leave::Keep => t(K::BundleKeep),
                    crate::house::seller::bundle::Leave::Done => t(K::BundleBackGoods),
                };
                keep = key::key(ui, &leave, if listed == total && total > 0 { Role::Primary } else { Role::Secondary }, !busy).clicked();
                if busy && total > 0 {
                    ui.label(crate::house::i18n::filln(K::BundlePublishingN, &[&listed.to_string(), &total.to_string()]));
                } else if listed > 0 && listed < total {
                    ui.label(crate::house::i18n::filln(K::BundlePublishedN, &[&listed.to_string(), &total.to_string()]));
                }
            });
        });
        if publish {
            self.step(Step::PeBundlePublish, &[]);
        }
        if keep {
            self.step(Step::PeBundleLeave, &[]);
        }
        if let Some(g) = go {
            match crate::house::seller::bundle::gap_go(&g) {
                Some((page, Some(section))) => self.step(Step::Page, &[("to", page), ("section", section)]),
                Some((page, None)) => self.step(Step::Page, &[("to", page)]),
                None => {
                    let fp = v.fingerprint.clone();
                    self.step(Step::PeBundleOpen, &[("fingerprint", &fp)]);
                }
            }
        }
    }

    pub(super) fn bundle_again_sheet(&mut self, ctx: &egui::Context, a: &crate::house::seller::bundle::Again) {
        let lang = crate::lang::lang();
        let t = |k: K| crate::house::i18n::get(lang, k).0;
        let sub = format!("{} · {}", a.site, a.fingerprint.get(..8).map(|s| format!("{} {}", &s[..4], &s[4..])).unwrap_or_default());
        let mut pick: Option<u8> = None;
        let out = eravon_ui::sheet::show(ctx, eravon_ui::sheet::Spec::new("bundle-again", eravon_ui::metrics::MODAL_W), &mut pick, |ui, pick| {
            eravon_ui::sheet::title(ui, &t(K::BundleAgainTitle), &sub);
            ui.horizontal(|ui| {
                if key::key(ui, &t(K::BundleImportAgain), Role::Secondary, true).clicked() {
                    *pick = Some(2);
                }
            });
        }, |ui, pick| {
            if key::key(ui, &t(K::BundleOpenImported), Role::Primary, true).clicked() {
                *pick = Some(1);
            }
            foot_cancel(ui, true)
        });
        if out.foot || out.esc {
            pick = pick.or(Some(0));
        }
        match pick {
            Some(1) => {
                let fp = a.fingerprint.clone();
                self.step(Step::PeBundleOpen, &[("fingerprint", &fp)]);
            }
            Some(2) => {
                let p = a.path.clone();
                self.step(Step::PeBundleImport, &[("file", &p), ("again", "true")]);
            }
            Some(_) => self.step(Step::PeBundleLeave, &[]),
            None => {}
        }
    }
}

fn gap_said(lang: crate::lang::Lang, g: &Gap, v: &View) -> (String, String) {
    let t = |k: K| crate::house::i18n::get(lang, k).0;
    let f = |k: K, a: &[&str]| crate::house::i18n::filln_in(lang, k, a);
    match g {
        Gap::Payout => (t(K::BundlePayoutMissing), t(K::HomeGoWallet)),
        Gap::Fund => (crate::house::refusal::line(lang, eravon_goods::goods::E_GOODS_FUND, ""), t(K::HomeGoWallet)),
        Gap::Deposit { chain, short } => (f(K::BundleDepositShortN, &[&chain_said(*chain), short]), t(K::HomeGoWallet)),
        Gap::Node(c) => (f(K::BundleNodeN, &[&chain_said(*c)]), t(K::GoSettingsNetwork)),
        Gap::Token { product, chain } => (f(K::BundleTokenN, &[product, &v.token, &chain_said(*chain)]), t(K::GoSettingsTokens)),
        Gap::Fee { chain, candidate } => {
            let who = v.cands.iter().find(|c| candidate.to_ascii_lowercase().ends_with(&c.address)).map_or_else(|| eravon_orders::table::short(candidate), |c| c.label.clone());
            (f(K::BundleFeeUnreadN, &[&chain_said(*chain), &who]), t(K::FlowRetry))
        }
        Gap::Cand { name, detail, .. } => (crate::house::refusal::line(lang, name, detail), t(K::GoCands)),
    }
}
