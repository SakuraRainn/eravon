use super::{need_seller, said_of};
use crate::house::act::{Act, Said};
use crate::house::action::Action as Step;
use crate::house::desk::Site;
use crate::house::seller::{Goods, Leave};
use crate::house::shell::Toast;
use crate::shell::Shell;

pub(super) fn run(sh: &mut Shell, a: &Act) -> Option<Said> {
    Some(match a.step {
        Step::PeNew | Step::PeOpen | Step::PeSet | Step::PeChains | Step::PeChainToken | Step::PeEvery | Step::PeSeries | Step::PeTierAdd | Step::PeTierDel | Step::PeTierSet | Step::PeCand | Step::PeCands | Step::PeTab | Step::PeSave | Step::PePublish | Step::PePublishNow | Step::PePublishGo | Step::PePublishSend | Step::PePublishRead | Step::PePublishCancel | Step::PeImport | Step::PeImage | Step::PeImageDel | Step::PeLeave | Step::PeAsk => edit(sh, a),
        Step::GoodsSearch
        | Step::PdOpen
        | Step::PdBack
        | Step::PdCopy
        | Step::PdPreview
        | Step::PdQr
        | Step::PdQrSave
        | Step::PdQrCopy
        | Step::PdQrClose
        | Step::PdList
        | Step::PdEdit
        | Step::PdLeft
        | Step::PdDelete
        | Step::PdExportProposal
        | Step::PdCompanyCheck => shown(sh, a),
        Step::PdPost | Step::PdRevoke => chain(sh, a),
        Step::PdFeesConfirm => fees_confirm(sh),
        Step::PeBundleImport | Step::PeBundleOpen | Step::PeBundlePublish | Step::PeBundleLeave => bundle(sh, a),
        Step::RelistOpen | Step::RelistAsk | Step::RelistSend | Step::RelistClose => relist(sh, a),
        _ => return None,
    })
}

fn bundle(sh: &mut Shell, a: &Act) -> Said {
    let now = sh.desk.now();
    goods(sh)?;
    if sh.desk.sh.seller.goods.as_ref().is_some_and(|g| g.edit.is_some()) {
        return Err(word(crate::house::i18n::Key::ErrBusy));
    }
    let said = match a.step {
        Step::PeBundleLeave => {
            goods(sh)?.bundle_leave();
            return Ok("bundle-leave".into());
        }
        Step::PeBundleImport => {
            let path = a.arg("file")?;
            let again = a.opt("again") == Some("true");
            if !sh.spawn_goods_at(Site::Sheet("goods-bundle"), move |gd, data, addr, field, signer| gd.bundle_import(data, addr, field, now, signer, &path, again)) {
                return Err(word(crate::house::i18n::Key::ErrBusy));
            }
            "bundle-import"
        }
        Step::PeBundleOpen => {
            let fp = a.arg("fingerprint")?;
            if !sh.spawn_goods_at(Site::Sheet("goods-bundle"), move |gd, data, addr, field, signer| gd.bundle_open(data, addr, field, now, signer, &fp)) {
                return Err(word(crate::house::i18n::Key::ErrBusy));
            }
            "bundle-open"
        }
        _ => {
            if sh.desk.sh.seller.goods.as_ref().and_then(|g| g.bundle.as_ref()).is_none() {
                return Err("先打开商品包预览".into());
            }
            if let Some(v) = sh.desk.sh.seller.goods.as_mut().and_then(|g| g.bundle.as_mut()) {
                v.publishing = true;
            }
            if !sh.spawn_goods_at(Site::Sheet("goods-bundle"), move |gd, data, addr, field, signer| {
                gd.bundle_publish(data, addr, field, now, signer);
                if let Some(v) = gd.bundle.as_mut() {
                    v.publishing = false;
                }
            }) {
                return Err(word(crate::house::i18n::Key::ErrBusy));
            }
            "bundle-publish"
        }
    };
    sh.desk.tr.push(a.step, eravon_goods::mark::FEATURE, said.to_string());
    Ok(said.into())
}

fn relist(sh: &mut Shell, a: &Act) -> Said {
    need_seller(sh)?;
    let now = sh.desk.now();
    let (data, addr) = (sh.desk.data.clone(), sh.goods_key());
    let said = match a.step {
        Step::RelistOpen => {
            if let Some(p) = sh.desk.sh.seller.pay.as_mut() {
                p.relist_moved = None;
            }
            if sh.desk.sh.seller.goods.is_none() {
                sh.desk.sh.seller.goods = Some(Goods::local(&data, &addr));
            }
            let filter = crate::house::seller::relist::filter_of(a.opt("reason"), a.opt("cand"));
            let ask = a.opt("ask") == Some("true");
            goods(sh)?.updates_open(&data, &addr, filter);
            if ask {
                if let Some(u) = goods(sh)?.updates.as_mut() {
                    u.waiting = true;
                }
                sh.desk.relist_owed = true;
            }
            if sh.desk.sh.seller.page() != Some(crate::house::seller::Page::Goods) {
                if !sh.go_page_now(Some(crate::house::seller::Page::Goods)) {
                    sh.desk.relist_owed = false;
                    return Err(word(crate::house::i18n::Key::ErrBusy));
                }
            } else if !ask {
                let views = sh.chain_views().into_iter().filter_map(|(c, _, v)| v.map(|v| (c, v))).collect::<Vec<_>>();
                sh.spawn_goods_at(Site::Page, move |gd, data, addr, field, signer| {
                    gd.sweep(data, addr, field, now, signer, &views);
                    gd.updates_reread(data, addr);
                });
            }
            "relist-open"
        }
        Step::RelistClose => {
            sh.desk.relist_owed = false;
            goods(sh)?.updates_close();
            "relist-close"
        }
        Step::RelistAsk => {
            if goods(sh)?.updates.is_none() {
                return Err(word(crate::house::i18n::Key::RelistNothing));
            }
            let key = crate::house::orders::Key::of(&sh.desk.session, &addr);
            if !sh.spawn_goods_at(Site::Sheet("relist"), move |gd, data, addr, _field, _signer| gd.updates_ask(data, addr, &key)) {
                return Err(word(crate::house::i18n::Key::ErrBusy));
            }
            "relist-ask"
        }
        _ => {
            if goods(sh)?.updates.as_ref().is_none_or(|u| u.sendable().is_empty()) {
                return Err(word(crate::house::i18n::Key::RelistNothing));
            }
            let key = crate::house::orders::Key::of(&sh.desk.session, &addr);
            if !sh.spawn_goods_at(Site::Sheet("relist"), move |gd, data, addr, field, signer| gd.updates_send(data, addr, field, now, signer, &key)) {
                return Err(word(crate::house::i18n::Key::ErrBusy));
            }
            "relist-send"
        }
    };
    sh.desk.tr.push(a.step, eravon_goods::mark::FEATURE, said.to_string());
    Ok(said.into())
}

fn word(k: crate::house::i18n::Key) -> String {
    crate::house::i18n::t(k)
}

fn goods(sh: &mut Shell) -> Result<&mut Goods, String> {
    need_seller(sh)?;
    sh.desk.sh.seller.goods.as_mut().ok_or_else(|| "先打开商品那一页".to_string())
}

fn start_saving(sh: &mut Shell) -> Result<(), String> {
    match goods(sh)?.edit.as_mut() {
        Some(e) if e.saving => Err(word(crate::house::i18n::Key::ErrBusy)),
        Some(e) => {
            e.saving = true;
            Ok(())
        }
        None => Ok(()),
    }
}

fn saving_not_started(sh: &mut Shell) {
    if let Some(e) = sh.desk.sh.seller.goods.as_mut().and_then(|g| g.edit.as_mut()) {
        e.saving = false;
    }
}

fn save(sh: &mut Shell) -> Said {
    let (ok, draft) = (word(crate::house::i18n::Key::SettingSaved), word(crate::house::i18n::Key::GoodsDraftStored));
    let site = Site::Sheet(if sh.desk.goods_after_leave.is_some() { "goods-leave" } else { "goods-save" });
    let now = sh.desk.now();
    if let Err(e) = start_saving(sh) {
        sh.desk.goods_after_leave = None;
        return Err(e);
    }
    if !sh.spawn_goods_at(site, move |gd, data, addr, field, signer| gd.save(data, addr, field, now, signer, &ok, &draft)) {
        sh.desk.goods_after_leave = None;
        saving_not_started(sh);
    }
    sh.desk.tr.push(Step::PeSave, eravon_goods::mark::FEATURE, "保存".into());
    Ok("保存".into())
}

fn pass(sh: &mut Shell, step: Step) -> Said {
    use crate::house::seller::goods::Pass;
    let held = goods(sh)?.pass.clone();
    let now = sh.desk.now();
    let key = crate::house::orders::Key::of(&sh.desk.session, &sh.goods_key());
    let said = match (step, held) {
        (Step::PePublishCancel, Some(_)) => {
            let unposted = word(crate::house::i18n::Key::GoodsPostPending);
            goods(sh)?.post_cancel(&unposted);
            word(crate::house::i18n::Key::CfBack)
        }
        (Step::PePublishGo | Step::PePublishSend, Some(Pass::Gas { .. })) => {
            let ok = word(crate::house::i18n::Key::GoodsPublished);
            sh.spawn_goods_at(Site::Sheet("goods-save"), move |gd, data, addr, field, signer| gd.publish_send(data, addr, field, now, signer, &key, &ok));
            word(crate::house::i18n::Key::GoodsPublish)
        }
        (Step::PePublishRead, Some(Pass::Gas { short, .. })) => {
            sh.spawn_goods_at(Site::Sheet("goods-save"), move |gd, data, addr, field, signer| {
                let rows = gd.gas_rows(data, addr, field, now, signer, &gd.sending());
                gd.pass = Some(Pass::Gas { rows, short });
            });
            word(crate::house::i18n::Key::SetReadGas)
        }
        _ => "这一张没开,不动".to_string(),
    };
    sh.desk.tr.push(step, eravon_goods::mark::FEATURE, said.clone());
    Ok(said)
}

pub(crate) fn screen_of(sh: &Shell) -> Option<Vec<(u64, Vec<crate::house::seller::fees::Shown>)>> {
    let briefs = sh.desk.sh.seller.cands.as_ref().filter(|c| !c.unread).and_then(|c| c.rows.as_ref().ok()).cloned()?;
    Some(sh.desk.sh.seller.goods.as_ref().and_then(|g| g.edit.as_ref()).map(|e| crate::house::seller::fees::screen(e, &sh.desk.data, &briefs, crate::lang::lang())).unwrap_or_default())
}

fn publish(sh: &mut Shell, step: Step, board: bool) -> Said {
    let ok = word(if board { crate::house::i18n::Key::GoodsPublished } else { crate::house::i18n::Key::GoodsPublishedBare });
    let draft = word(crate::house::i18n::Key::GoodsSavedDraft);
    let now = sh.desk.now();
    let key = crate::house::orders::Key::of(&sh.desk.session, &sh.goods_key());
    let sheets = step == Step::PePublish;
    let screen = screen_of(sh);
    if screen.is_none() && !sh.house_in_flight(crate::task::Kind::Cands) {
        let tab = sh.desk.sh.seller.cands.as_ref().map_or(eravon_cands::table::Side::Judge, |c| c.tab);
        sh.load_cands(tab);
    }
    let screen = Some(screen.unwrap_or_default());
    start_saving(sh)?;
    if !sh.spawn_goods_at(Site::Sheet("goods-save"), move |gd, data, addr, field, signer| {
        if sheets {
            gd.publish(data, addr, field, now, signer, &key, board, &ok, &draft, &screen)
        } else {
            gd.publish_now(data, addr, field, now, signer, &key, board, &ok, &draft, &screen)
        }
    }) {
        saving_not_started(sh);
    }
    let said = if board { "发布" } else { "只发布,不上公告板" };
    sh.desk.tr.push(step, eravon_goods::mark::FEATURE, said.into());
    Ok(said.into())
}

fn fees_confirm(sh: &mut Shell) -> Said {
    let id = goods(sh)?.shown.as_ref().map(|s| s.id.clone()).ok_or_else(|| "先打开一件商品".to_string())?;
    let now = sh.desk.now();
    let ok = word(crate::house::i18n::Key::GoodsFeesConfirmed);
    sh.spawn_goods_at(Site::Page, move |gd, data, addr, field, signer| gd.confirm_fees(data, addr, field, now, signer, &ok));
    sh.desk.tr.push(Step::PdFeesConfirm, eravon_goods::mark::FEATURE, id.clone());
    Ok(format!("确认新费用 {id}"))
}

fn chain(sh: &mut Shell, a: &Act) -> Said {
    let id = goods(sh)?.shown.as_ref().map(|s| s.id.clone()).ok_or_else(|| "先打开一件商品".to_string())?;
    let post = a.step == Step::PdPost;
    let asked = if post { chain_arg(a)? } else { None };
    let lands = goods(sh)?.shown.as_ref().map(|s| crate::house::seller::goods::lands_on(s, post, a.opt("ask") == Some("true"), asked)).unwrap_or_default();
    let blocked: Vec<(u64, String)> = lands.iter().filter_map(|c| sh.write_why(crate::house::shell::Write::Chain(*c)).map(|w| (*c, w))).collect();
    if let Some((c, w)) = blocked.first().filter(|_| post || blocked.len() == lands.len()) {
        return Err(if lands.len() > 1 { format!("{} · {w}", crate::house::coin::chain_name(*c, sh.settings.chain(*c).and_then(|x| x.name.as_deref()))) } else { w.clone() });
    }
    let now = sh.desk.now();
    let key = crate::house::orders::Key::of(&sh.desk.session, &sh.goods_key());
    if a.step == Step::PdPost && a.opt("ask") == Some("true") {
        let chain = asked;
        sh.spawn_goods_at(Site::Page, move |gd, data, addr, field, signer| gd.post_ask(data, addr, field, now, signer, chain));
        sh.desk.tr.push(Step::PdPost, eravon_goods::mark::FEATURE, id.clone());
        return Ok(format!("上板单 {id}"));
    }
    if a.step == Step::PdPost {
        let ok = word(crate::house::i18n::Key::GoodsPostedSaid);
        let chain = asked;
        sh.spawn_goods_at(Site::Page, move |gd, data, addr, field, signer| gd.post(data, addr, field, now, signer, &key, chain, &ok));
        sh.desk.tr.push(Step::PdPost, eravon_goods::mark::FEATURE, id.clone());
        return Ok(format!("上板 {id}"));
    }
    let done = word(crate::house::i18n::Key::GoodsRevokedNow);
    let at = word(crate::house::i18n::Key::OrdersProposalAt);
    let home = sh.desk.sh.seller.field.home.clone();
    let dir = a.opt("dir").map(str::to_string);
    sh.spawn_goods_at(Site::Sheet("goods-confirm"), move |gd, data, addr, _field, signer| {
        let live = || signer.live();
        let d = match dir {
            Some(d) => Ok(d),
            None => crate::house::seam::downloads(&home, data),
        };
        gd.revoke(data, addr, now, &key, &live, &done, d, &at, &blocked)
    });
    sh.desk.tr.push(Step::PdRevoke, eravon_goods::mark::FEATURE, id.clone());
    Ok(format!("链上下架 {id}"))
}

fn chain_arg(a: &Act) -> Result<Option<u64>, String> {
    match a.opt("chain") {
        None => Ok(None),
        Some(x) => x.trim().parse::<u64>().map(Some).map_err(|_| format!("chain 要链号,给的是 {x:?}")),
    }
}

fn edit(sh: &mut Shell, a: &Act) -> Said {
    let (data, addr, field, now) = (sh.desk.data.clone(), sh.goods_key(), sh.desk.sh.seller.field.clone(), sh.desk.now());
    let signer = eravon_goods::sign::Signer::of(Some(&sh.desk.session), &sh.goods_key());
    if matches!(a.step, Step::PePublishGo | Step::PePublishSend | Step::PePublishRead | Step::PePublishCancel) {
        return pass(sh, a.step);
    }
    if matches!(a.step, Step::PeSave | Step::PePublish | Step::PePublishNow) {
        if goods(sh)?.edit.is_none() {
            return Err("编辑页没开".to_string());
        }
        if a.step == Step::PeSave {
            return save(sh);
        }
        let board = match a.opt("board") {
            None | Some("true") => true,
            Some("false") => false,
            Some(other) => return Err(format!("board 只收 true 与 false,给的是 {other}")),
        };
        return publish(sh, a.step, board);
    }
    let home = crate::house::sync::chains_of(&data, &addr, crate::house::sync::TRADE);
    let gd = goods(sh)?;
    let need_edit = |gd: &Goods| -> Result<(), String> { if gd.edit.is_some() { Ok(()) } else { Err("编辑页没开".to_string()) } };
    let say = match a.step {
        Step::PeNew => {
            gd.new_one(crate::house::seller::goods::publish_chain(&data, &addr));
            if let Some(e) = gd.edit.as_mut() {
                e.home = crate::house::seller::goods::home_opening(&data, &addr);
            }
            word(crate::house::i18n::Key::GoodsNew)
        }
        Step::PeChains => {
            need_edit(gd)?;
            let v = a.arg("v")?;
            let chains: Vec<u64> = v.split(',').map(str::trim).filter(|x| !x.is_empty()).map(|x| x.parse::<u64>().map_err(|_| format!("链号要是整数:{x}"))).collect::<Result<_, _>>()?;
            if chains.is_empty() {
                return Err("发布链至少一条".to_string());
            }
            if let Some(x) = chains.iter().find(|c| !home.contains(c)) {
                return Err(format!("{}:{x}", crate::fault::Known::ChainNotAdded.as_str()));
            }
            let e = gd.edit.as_mut().expect("asked above");
            if e.every {
                return Err("在所有链同时上架开着:发布链即这个家的全部链".to_string());
            }
            e.set_chains(&data, chains);
            format!("发布链 {}", e.chains.iter().map(u64::to_string).collect::<Vec<_>>().join(","))
        }
        Step::PeChainToken => {
            need_edit(gd)?;
            let (ch, v) = (a.arg("chain")?, a.arg("v")?);
            let ch: u64 = ch.trim().parse().map_err(|_| format!("链号要是整数:{ch}"))?;
            let e = gd.edit.as_mut().expect("asked above");
            if !e.chains.contains(&ch) || ch == e.chain {
                return Err(format!("{}:链 {ch} 不是这件商品首件以外的发布链", eravon_goods::goods::E_GOODS_TOKEN_NOT_ON_CHAIN));
            }
            let at = eravon_goods::goods::pick_token(&data, ch, &v).map_err(|x| format!("{}:{}", x.name(), x.detail()))?;
            e.set_piece_token(ch, &at);
            format!("链 {ch} 这一件的币 {at}")
        }
        Step::PeEvery => {
            need_edit(gd)?;
            let on = match a.arg("on")?.as_str() {
                "true" => true,
                "false" => false,
                x => return Err(format!("on 只收 true 或 false,给的是 {x:?}")),
            };
            gd.edit.as_mut().expect("asked above").set_every(&data, on, &home);
            format!("在所有链同时上架 · {on}")
        }
        Step::PeOpen => {
            let id = a.arg("id")?;
            gd.open_one(&data, &addr, &id);
            format!("打开 {id}")
        }
        Step::PeSet => {
            need_edit(gd)?;
            let (k, v) = (a.arg("k")?, a.arg("v")?);
            let e = gd.edit.as_mut().expect("asked above");
            if k == eravon_goods::draft::MAX_ORDERS {
                let cap = eravon_watch::limit::set(&data, crate::house::seam::WRITER, &addr, now, e.id.as_deref(), &v).map_err(|(n, d)| format!("{n}:{d}"))?;
                e.draft.max_orders = Some(cap);
                if let Some(st) = e.stored.as_mut() {
                    st.max_orders = Some(cap);
                }
                e.orders_left = eravon_watch::limit::editing(&data, &addr, e.id.as_deref(), &e.draft);
                e.left_cell = None;
                return Ok(format!("{k} · {}", e.orders_left.map_or(cap, |l| l.n())));
            }
            if !e.draft.set(&k, &v) {
                return Err(format!("编辑页没有这一格:{k}"));
            }
            if k == eravon_goods::draft::OPEN_WINDOW {
                e.open_cells = None;
            }
            if k == eravon_goods::draft::LIMIT_ORDERS {
                if e.draft.limit_orders {
                    if let Some(cap) = eravon_watch::limit::turned_on(&data, crate::house::seam::WRITER, &addr, now, e.id.as_deref()).map_err(|(n, d)| format!("{n}:{d}"))? {
                        e.draft.max_orders = Some(cap);
                        if let Some(st) = e.stored.as_mut() {
                            st.max_orders = Some(cap);
                        }
                    }
                }
                e.orders_left = eravon_watch::limit::editing(&data, &addr, e.id.as_deref(), &e.draft);
                e.left_cell = None;
            }
            if let (eravon_goods::draft::AUTO_OPEN, Some(id)) = (k.as_str(), e.id.clone().filter(|i| eravon_goods::goods::on_disk(&data, &addr, i))) {
                let on = e.draft.auto_open;
                eravon_goods::opening::set_auto_open(&data, crate::house::seam::WRITER, &addr, now, &id, on).map_err(|x| format!("{}:{}", x.name(), x.detail()))?;
                if let Some(st) = e.stored.as_mut() {
                    st.auto_open = on;
                }
            }
            if let (eravon_goods::draft::AUTO_RELIST, Some(id)) = (k.as_str(), e.id.clone().filter(|i| eravon_goods::goods::on_disk(&data, &addr, i))) {
                let on = e.draft.auto_relist;
                eravon_goods::opening::set_auto_relist(&data, crate::house::seam::WRITER, &addr, now, &id, on).map_err(|x| format!("{}:{}", x.name(), x.detail()))?;
                if let Some(st) = e.stored.as_mut() {
                    st.auto_relist = on;
                }
            }
            format!("{k} 改成 {} 字", v.chars().count())
        }
        Step::PeSeries => {
            need_edit(gd)?;
            let v = a.arg("v")?;
            let known = gd.series_known();
            let d = &mut gd.edit.as_mut().expect("asked above").draft;
            match eravon_goods::series::pick(d, &v, &known) {
                Ok(eravon_goods::series::Picked::None) => "不分期".to_string(),
                Ok(eravon_goods::series::Picked::New(id)) => format!("开启分期 {id}"),
                Ok(eravon_goods::series::Picked::Known(k)) => format!("分期 {} · 第 {} 期", k.id, d.stage),
                Err(eravon_goods::series::NotPicked::Full(k)) => {
                    gd.said = Some(crate::house::seller::Said::bad(eravon_goods::series::E_SERIES_JUDGE, crate::fill!(crate::house::i18n::Key::GoodsSeriesFull; k.stages.to_string())));
                    return Ok(format!("分期 {} · {}", k.id, said_of(&gd.said)));
                }
                Err(eravon_goods::series::NotPicked::Unknown(id)) => return Err(format!("本席没有这个分期:{id}")),
                Err(eravon_goods::series::NotPicked::Random(e)) => return Err(e),
            }
        }
        Step::PeImport => {
            need_edit(gd)?;
            let (k, path) = (a.arg("k")?, a.arg("path")?);
            if !matches!(k.as_str(), "description" | "deliveryNote") {
                return Err(format!("这一格不收导入:{k}"));
            }
            let e = gd.edit.as_mut().expect("asked above");
            let got = crate::house::text::import_text(std::path::Path::new(&path), e.draft.get(&k).unwrap_or_default()).map_err(|why| format!("{path} · {why}"))?;
            let carries = eravon_goods::refs::read(&got).body != got;
            if k == "description" && !carries {
                e.draft.set_body(&got);
            } else {
                e.draft.set(&k, &got);
            }
            word(crate::house::i18n::Key::TextImported)
        }
        Step::PeImage => {
            need_edit(gd)?;
            let path = a.arg("path")?;
            let bytes = std::fs::read(&path).map_err(|e| format!("读不了 {path}:{e}"))?;
            let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if !gd.edit.as_mut().expect("asked above").draft.add_image(&name, &bytes) {
                return Err(format!("图名为空:{path}"));
            }
            word(crate::house::i18n::Key::GoodsImageAdded)
        }
        Step::PeImageDel => {
            need_edit(gd)?;
            let i: usize = a.arg("i")?.parse().map_err(|_| "图序要是整数".to_string())?;
            if !gd.edit.as_mut().expect("asked above").draft.remove_image(i) {
                return Err(format!("没有第 {i} 张图片"));
            }
            format!("移除第 {i} 张图片")
        }
        Step::PeTierAdd => {
            need_edit(gd)?;
            gd.edit.as_mut().expect("asked above").draft.add_tier();
            "加一档".to_string()
        }
        Step::PeTierDel => {
            need_edit(gd)?;
            let i: usize = a.arg("i")?.parse().map_err(|_| "档序要是整数".to_string())?;
            let done = gd.edit.as_mut().expect("asked above").draft.del_tier(i);
            format!("删第 {i} 档 · {}", if done { "删了" } else { "首末两档不可删" })
        }
        Step::PeTierSet => {
            need_edit(gd)?;
            let i: usize = a.arg("i")?.parse().map_err(|_| "档序要是整数".to_string())?;
            let done = gd.edit.as_mut().expect("asked above").draft.set_tier(i, a.opt("name"), a.opt("pct"));
            format!("改第 {i} 档 · {}", if done { "改了" } else { "首末两档比例锁死" })
        }
        Step::PeCand => {
            need_edit(gd)?;
            let c = a.arg("a")?;
            let e = gd.edit.as_mut().expect("asked above");
            let on = match a.opt("chain") {
                None => None,
                Some(x) => {
                    let ch: u64 = x.trim().parse().map_err(|_| format!("链号要是整数:{x}"))?;
                    if !e.chains.contains(&ch) {
                        return Err(format!("{}:链 {ch} 不在这件商品的发布链里", eravon_goods::goods::E_GOODS_TOKEN_NOT_ON_CHAIN));
                    }
                    Some(ch)
                }
            };
            e.toggle_on(on, &c);
            match on {
                Some(ch) => format!("勾选 {c} · 链 {ch}"),
                None => format!("勾选 {c}"),
            }
        }
        Step::PeCands => {
            need_edit(gd)?;
            let v = a.arg("v")?;
            let e = gd.edit.as_mut().expect("asked above");
            e.draft.cands = v.split(',').map(str::trim).filter(|x| !x.is_empty()).map(|x| x.to_ascii_lowercase()).collect();
            let all = e.draft.cands.clone();
            for (_, c) in &mut e.chain_cands {
                c.clone_from(&all);
            }
            format!("勾选表 {v}")
        }
        Step::PeTab => {
            need_edit(gd)?;
            let i: usize = a.arg("i")?.parse().map_err(|_| "页签要是 0 到 4".to_string())?;
            if i > 4 {
                return Err(format!("页签要是 0 到 4:{i}"));
            }
            gd.edit.as_mut().expect("asked above").tab = i;
            format!("页签 {i}")
        }
        Step::PeLeave => {
            need_edit(gd)?;
            let went = sh.desk.sh.go(Leave::List);
            if went {
                if let Some(g) = sh.desk.sh.seller.goods.as_mut() {
                    g.said = None;
                }
            }
            sh.desk.tr.push(Step::PeLeave, eravon_goods::mark::FEATURE, "取消".into());
            return Ok(word(if went { crate::house::i18n::Key::ModeBack } else { crate::house::i18n::Key::GoodsAskSave }));
        }
        _ => {
            let pick = a.arg("a")?;
            if pick == "save" {
                let to = gd.edit.as_ref().and_then(|e| e.ask.clone());
                if let Some(e) = gd.edit.as_mut() {
                    e.ask = None;
                }
                sh.desk.tr.push(Step::PeAsk, eravon_goods::mark::FEATURE, pick.clone());
                sh.desk.goods_after_leave = to;
                return save(sh);
            }
            let (ok, draft) = (word(crate::house::i18n::Key::SettingSaved), word(crate::house::i18n::Key::GoodsSavedDraft));
            let went = gd.answer(&data, &addr, &field, now, &signer, &pick, &ok, &draft);
            sh.desk.tr.push(Step::PeAsk, eravon_goods::mark::FEATURE, pick.clone());
            return Ok(match went {
                Some(to) => {
                    let say = format!("答 {pick} · {}", to.name());
                    follow(sh, to);
                    say
                }
                None => format!("答 {pick} · 留下"),
            });
        }
    };
    if let Some(gd) = sh.desk.sh.seller.goods.as_mut() {
        gd.mark_dirty();
    }
    sh.desk.tr.push(a.step, eravon_goods::mark::FEATURE, say.clone());
    Ok(say)
}

pub(crate) fn follow(sh: &mut Shell, to: Leave) {
    match to {
        Leave::List => {}
        Leave::Page(p) => {
            sh.go_page_now(p);
        }
        Leave::Seat(s) => {
            if s != sh.desk.seat() {
                crate::house::act::family_said_started(sh, crate::action::Action::SwitchRole { to: eravon_vault::vault::role_of(s.store()) });
            }
        }
        Leave::Close => sh.desk.close_asked = true,
    }
}

fn shown(sh: &mut Shell, a: &Act) -> Said {
    let (data, addr, now) = (sh.desk.data.clone(), sh.goods_key(), sh.desk.now());
    let home = sh.desk.sh.seller.field.home.clone();
    if a.step == Step::PdCompanyCheck {
        if goods(sh)?.shown.is_none() {
            return Err("先打开一件商品".to_string());
        }
        let done = word(crate::house::i18n::Key::GoodsCompanyPassedSaid);
        sh.spawn_goods(move |gd, data, addr, _field, _signer| gd.company_check(data, addr, now, &done));
        let id = sh.desk.sh.seller.goods.as_ref().and_then(|g| g.shown.as_ref()).map(|s| s.id.clone()).unwrap_or_default();
        sh.desk.tr.push(Step::PdCompanyCheck, eravon_goods::mark::FEATURE, id);
        return Ok("核对登记".into());
    }
    let gd = goods(sh)?;
    if a.step != Step::GoodsSearch && a.step != Step::PdOpen && gd.shown.is_none() {
        return Err("先打开一件商品".to_string());
    }
    gd.said = None;
    let say = match a.step {
        Step::GoodsSearch => {
            let q = a.opt("q").unwrap_or_default().to_string();
            gd.search(&data, &addr, &q);
            sh.desk.goods_search = Some(q.clone());
            let gd = goods(sh)?;
            format!("搜索「{q}」· {} 件", gd.rows.as_ref().map_or(0, Vec::len))
        }
        Step::PdOpen => {
            let id = a.arg("id")?;
            gd.show(&data, &addr, &id, now);
            format!("商品页 {id}")
        }
        Step::PdBack => {
            gd.back();
            word(crate::house::i18n::Key::ModeBack)
        }
        Step::PdCopy => match gd.copy(chain_arg(a)?, &word(crate::house::i18n::Key::SaidCopied)) {
            Some(l) => format!("复制 {} 字节", l.len()),
            None => format!("没有可复制的链接 · {}", said_of(&gd.said)),
        },
        Step::PdPreview => match gd.preview(chain_arg(a)?) {
            Some(l) => format!("预览 · 交系统浏览器打开 {} 字节", l.len()),
            None => format!("没有可预览的链接 · {}", said_of(&gd.said)),
        },
        Step::PdQr => {
            gd.qr(chain_arg(a)?);
            match gd.shown.as_ref().and_then(|s| s.qr.as_ref()) {
                Some(q) if q.fits => format!("二维码 · 边长 {}", q.modules.as_ref().map_or(0, |(n, _)| *n)),
                Some(q) => format!("{} · {} / {} B", word(crate::house::i18n::Key::GoodsQrOver), q.link.len(), eravon_literals::constants::QR_BYTE_BUDGET),
                None => format!("没有二维码 · {}", said_of(&gd.said)),
            }
        }
        Step::PdQrSave => {
            if gd.shown.as_ref().and_then(|s| s.qr.as_ref()).is_none() {
                return Err("二维码卡没开".to_string());
            }
            match a.opt("path") {
                Some(p) => gd.qr_save(p, &word(crate::house::i18n::Key::QrSavedSaid)),
                None => gd.said = Some(crate::house::seller::Said::bad("E_APP_SCRIPT", crate::house::seam::QR_SAVE_NO_PATH)),
            }
            format!("另存 · {}", said_of(&gd.said))
        }
        Step::PdQrCopy => {
            if gd.shown.as_ref().and_then(|s| s.qr.as_ref()).is_none() {
                return Err("二维码卡没开".to_string());
            }
            gd.qr_copy();
            match gd.shown.as_ref().and_then(|s| s.qr.as_ref()).and_then(|q| q.image.as_ref()) {
                Some(Ok((side, _))) => format!("复制图片 · 边长 {side} 像素"),
                _ => format!("没有可复制的图片 · {}", said_of(&gd.said)),
            }
        }
        Step::PdQrClose => {
            gd.qr_close();
            "关二维码".to_string()
        }
        Step::PdList => {
            let on = a.opt("on") == Some("true");
            let w = word(if on { crate::house::i18n::Key::GoodsListedNow } else { crate::house::i18n::Key::GoodsUnlistedNow });
            gd.set_listed(&data, &addr, now, on, &w);
            format!("{} · {}", if on { "上架" } else { "下架" }, said_of(&gd.said))
        }
        Step::PdEdit => {
            let id = gd.shown.as_ref().map(|s| s.id.clone()).unwrap_or_default();
            gd.open_one(&data, &addr, &id);
            format!("编辑 {id}")
        }
        Step::PdLeft => {
            let v = a.arg("v")?;
            gd.set_left(&data, &addr, now, &v);
            format!("剩余下单次数 · {}", said_of(&gd.said))
        }
        Step::PdExportProposal => {
            let dir = match a.opt("dir") {
                Some(d) => Ok(d.to_string()),
                None => crate::house::seam::downloads(&home, &data),
            };
            match dir {
                Ok(d) => gd.export_proposal(&data, &addr, &d, &word(crate::house::i18n::Key::OrdersProposalAt)),
                Err(s) => gd.said = Some(s),
            }
            format!("导出提案 · {}", said_of(&gd.said))
        }
        _ => {
            gd.delete(&data, &addr, now, &word(crate::house::i18n::Key::DraftDeletedSaid));
            format!("删除 · {}", said_of(&gd.said))
        }
    };
    let id = {
        let gd = goods(sh)?;
        gd.mark_dirty();
        if let Some(x) = gd.said.clone().filter(|_| !matches!(a.step, Step::GoodsSearch | Step::PdOpen | Step::PdBack | Step::PdQr | Step::PdQrClose | Step::PdEdit)) {
            let next = match (a.step, x.tone) {
                (Step::PdQrSave, crate::house::seller::Tone::Bad) => crate::house::refusal::next(crate::lang::lang(), &x.name).unwrap_or_default(),
                _ => String::new(),
            };
            sh.desk.sh.toast(Toast { tone: x.tone, head: x.detail.clone(), next, detail: (x.tone == crate::house::seller::Tone::Bad).then(|| x.name.clone()) });
        }
        sh.desk.sh.seller.goods.as_ref().and_then(|g| g.shown.as_ref()).map(|s| s.id.clone()).unwrap_or_else(|| a.opt("q").or(a.opt("id")).unwrap_or_default().to_string())
    };
    sh.desk.tr.push(a.step, eravon_goods::mark::FEATURE, id);
    Ok(say)
}
