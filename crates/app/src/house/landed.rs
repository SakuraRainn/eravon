use eravon_store::settings::FlowClaim;
use crate::house::desk::{Flying, Remind, Site};
use crate::house::flow::{origin_keeps, sync_done};
use crate::house::merge::{land as merge_in, Pass};
use crate::house::seller::{Page, Said, Tone};
use crate::house::shell::{Seat, Toast};
use crate::shell::Shell;
use crate::task::Kind;

#[derive(Clone)]
pub enum Landed {
    Sync(Option<Box<crate::house::sync::Tick>>, Option<eravon_chain::fault::Fault>),
    Orders(Box<Pass<crate::house::orders::Orders>>),
    Goods(Box<Pass<crate::house::seller::Goods>>),
    Cands(Box<Pass<crate::house::seller::Cands>>),
    Home(Box<Pass<crate::house::home::Home>>),
    Remind(Vec<(Remind, Option<String>)>),
    PayLink(Box<Pass<crate::house::paylink::PayLink>>),
    Bo(Box<Pass<crate::house::buyer_orders::BOrders>>),
    BHome(Box<Pass<crate::house::buyer_home::BHome>>),
    Wallet(Box<Pass<crate::house::wallet::Wallet>>),
    Settings(Box<Pass<crate::house::settings::Settings>>),
    Export(Box<Pass<crate::house::export::Export>>),
    Book(Box<crate::house::addrbook::Book>),
    Flows(Box<crate::house::flows::Flows>),
    FirstSeat(eravon_store::vault::Seat, Result<eravon_vault::onboard::Born, Said>),
    FirstPayout(Result<Result<usize, Said>, Said>),
    Direct(crate::house::action::Action, Said),
    History(crate::house::history::Page, Option<String>, Result<(String, eravon_link::identity::Records), Said>),
    ChainChecked(Box<crate::action::chain::Checked>),
    SyncOn(u64, String, Option<Box<crate::house::sync::Tick>>, Option<eravon_chain::fault::Fault>, bool),
    Post(Box<crate::house::post::page::Done>),
    For(crate::house::slip::Slip, Box<Landed>),
}

impl std::fmt::Debug for Landed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let k = match self {
            Landed::Sync(..) => "sync",
            Landed::Orders(_) => "orders",
            Landed::Goods(_) => "goods",
            Landed::Cands(_) => "cands",
            Landed::Home(_) => "home",
            Landed::Remind(_) => "remind",
            Landed::Post(_) => "post",
            Landed::PayLink(_) => "paylink",
            Landed::Bo(_) => "bo",
            Landed::BHome(_) => "bhome",
            Landed::Wallet(_) => "wallet",
            Landed::Settings(_) => "settings",
            Landed::Export(_) => "export",
            Landed::Book(_) => "addrbook",
            Landed::Flows(_) => "flows",
            Landed::History(..) => "history",
            Landed::FirstSeat(..) => "first-seat",
            Landed::FirstPayout(_) => "first-payout",
            Landed::Direct(..) => "direct",
            Landed::ChainChecked(_) => "chain-checked",
            Landed::SyncOn(..) => "sync-on",
            Landed::For(_, own) => return own.fmt(f),
        };
        write!(f, "Landed::{k}")
    }
}

fn toast_of(s: &Said) -> Toast {
    if s.tone == Tone::Bad {
        crate::house::sync::said_toast(s)
    } else {
        Toast { tone: s.tone, head: s.detail.clone(), next: String::new(), detail: None }
    }
}

pub(crate) fn land(sh: &mut Shell, kind: Kind, got: Landed, stale: bool, fl: Flying, failed: Option<eravon_chain::fault::Fault>) {
    sh.desk.rows_gen += 1;
    let Flying { site, act, shown, .. } = fl;
    let wrote = act || matches!(&got, Landed::Orders(o) if o.got.scan.is_some()) || matches!(&got, Landed::FirstSeat(..) | Landed::FirstPayout(_) | Landed::Direct(..));
    if wrote && !stale {
        crate::house::remeasure(sh);
    }
    let after_post = act && !stale && kind != Kind::Post;
    match got {
        Landed::For(_, own) => land(sh, kind, *own, stale, fl, failed),
        Landed::ChainChecked(c) => crate::action::chain::checked(sh, *c),
        Landed::Post(d) => {
            let step = d.step;
            let ok = d.answer.is_ok();
            crate::house::post::page::land(sh, *d);
            if ok && crate::house::post::listen::relistens_after(&step) {
                sh.post_relisten();
            }
            sh.site_done(site, ok);
            crate::house::exec::post::next_queued(sh);
        }
        Landed::SyncOn(..) if stale => {}
        Landed::SyncOn(chain, name, tick, fault, late) => land_sync_on(sh, chain, &name, tick, fault, late),
        Landed::FirstSeat(seat, got) => crate::house::exec::first::land_seat(sh, seat, got),
        Landed::FirstPayout(got) => crate::house::exec::first::land_payout(sh, got),
        Landed::History(page, on, got) => crate::house::history::land(sh, page, on, got),
        Landed::Direct(step, said) => {
            sh.desk.tr.push(step, crate::house::mark::FEATURE, format!("{} · {}", said.name, said.detail));
            let tone = said.tone;
            sh.desk.sh.toast(Toast { tone, head: said.detail.clone(), next: String::new(), detail: (tone == Tone::Bad).then(|| said.name.clone()) });
            let me = sh.desk.addr.clone();
            let mut v = sh.desk.sh.queue.take().unwrap_or_default();
            v.direct = Some(crate::house::queue::direct_of(&sh.desk.session, &me));
            v.open_direct = v.open_direct.filter(|tx| matches!(&v.direct, Some(Ok(d)) if d.iter().any(|x| x.txs.contains(tx))));
            v.said = Some(said);
            sh.desk.sh.queue = Some(v);
            sh.site_done(site, tone != Tone::Bad);
            sh.desk.flush();
        }
        Landed::Sync(tick, fault) => land_sync(sh, stale, tick, fault.or(failed)),
        Landed::Remind(sent) => land_remind(sh, sent, failed),
        Landed::Home(h) => {
            if stale {
                sh.reenter_read(Kind::Home);
                return;
            }
            if let Some(e) = failed {
                sh.desk.sh.toast_read("home", crate::house::sync::fault_toast(&e));
            }
            match &h.got.toast {
                Some(t) => sh.desk.sh.toast_read("home", Toast { tone: Tone::Bad, head: t.head.clone(), next: t.next.clone(), detail: t.detail.clone() }),
                None => sh.desk.sh.read_ok("home"),
            }
            let me = h.got.me.clone();
            sh.desk.queue_remind(&me, &h.got.system);
            merge_in(&mut sh.desk.sh.seller.home, *h);
            sh.desk.flush();
        }
        Landed::BHome(h) => {
            if stale {
                sh.reenter_read(Kind::BHome);
                return;
            }
            let mut got = Some(*h);
            let mut whole = None;
            if let Some(e) = failed {
                sh.desk.sh.toast_read("bhome", crate::house::sync::fault_toast(&e));
                let me = sh.desk.addr.to_ascii_lowercase();
                let kept = sh.desk.sh.buyer_home.as_ref().is_some_and(|x| x.me.eq_ignore_ascii_case(&me) && x.notes.as_ref().is_some_and(|n| n.is_ok()));
                if kept {
                    sh.desk.flush();
                    return;
                }
                let why = Said::bad(e.name(), e.detail());
                whole = Some(crate::house::buyer_home::BHome { me, notes: Some(Err(why.clone())), activity: Some(Err(why.clone())), active: Some(Err(why.clone())), done: Some(Err(why.clone())), balance: Some(Err(why)), ..Default::default() });
                got = None;
            }
            if let Some(h) = whole {
                sh.desk.sh.read_ok("bhome");
                sh.desk.sh.home_asked = h.stopped;
                sh.desk.sh.buyer_home = Some(h);
            }
            if let Some(p) = got {
                match &p.got.toast {
                    Some(t) => sh.desk.sh.toast_read("bhome", crate::house::sync::said_toast(t)),
                    None => sh.desk.sh.read_ok("bhome"),
                }
                let anchor = p.got.anchor.clone();
                sh.desk.queue_remind(&anchor, &p.got.system);
                sh.desk.sh.home_asked = p.got.stopped;
                merge_in(&mut sh.desk.sh.buyer_home, p);
                sh.lookout_landed();
            }
            sh.desk.flush();
        }
        Landed::Cands(c) => {
            if stale {
                sh.land_stale(kind, act, c.got.said.clone());
                return;
            }
            let mut c = *c;
            if crate::house::seller::Cands::behind(sh.desk.sh.seller.cands.as_ref(), c.from.as_ref(), &c.got) {
                sh.site_done(site, true);
                sh.desk.flush();
                return;
            }
            let read = c.read;
            let ok = c.got.said.as_ref().is_none_or(|s| s.tone == Tone::Ok);
            match origin_keeps(&mut c.got.said) {
                Some(s) => sh.desk.slot_toast("cands", read, toast_of(&s)),
                None => sh.desk.slot_ok("cands", read),
            }
            merge_in(&mut sh.desk.sh.seller.cands, c);
            sh.site_done(site, ok);
            if let Some(e) = failed {
                sh.desk.slot_toast("cands", read, crate::house::sync::fault_toast(&e));
            }
            sh.desk.flush();
        }
        Landed::Orders(o) => {
            if stale {
                sh.land_stale(kind, act, o.got.said.clone());
                return;
            }
            let mut c = *o;
            let acted = Some(&c.got).filter(|_| act && shown).and_then(|c| c.order.as_ref()).map(|o| o.instance.clone()).filter(|i| !i.is_empty());
            if let Some(i) = acted {
                sh.refresh_for(crate::house::refresh::Cause::Landed, Some(i));
            }
            let read = c.read;
            let ok = c.got.said.as_ref().is_none_or(|s| s.tone == Tone::Ok);
            match origin_keeps(&mut c.got.said) {
                Some(s) => sh.desk.slot_toast("orders", read, toast_of(&s)),
                None => sh.desk.slot_ok("orders", read),
            }
            merge_in(&mut sh.desk.sh.seller.orders, c);
            sh.site_done(site, ok);
            if let Some(e) = failed {
                sh.desk.slot_toast("orders", read, crate::house::sync::fault_toast(&e));
            }
            sh.desk.flush();
        }
        Landed::Goods(g) => {
            if let Some(e) = sh.desk.sh.seller.goods.as_mut().and_then(|gd| gd.edit.as_mut()).filter(|e| g.from.as_ref().and_then(|f| f.edit.as_ref()).is_some_and(|f| f.session == e.session)) {
                e.saving = false;
            }
            if stale {
                sh.desk.goods_after_leave = None;
                if let Some(e) = sh.desk.sh.seller.goods.as_mut().and_then(|gd| gd.edit.as_mut()) {
                    e.leave_after = None;
                }
                sh.land_stale(kind, act, g.got.said.clone());
                return;
            }
            let mut g = *g;
            let read = g.read;
            let ok = failed.is_none();
            let kept = ok && g.got.said.as_ref().is_none_or(|s| s.tone != Tone::Bad);
            match origin_keeps(&mut g.got.said) {
                Some(s) => sh.desk.slot_toast("goods", read, toast_of(&s)),
                None => sh.desk.slot_ok("goods", read),
            }
            merge_in(&mut sh.desk.sh.seller.goods, g);
            if let Some(e) = failed {
                sh.desk.slot_toast("goods", read, crate::house::sync::fault_toast(&e));
            }
            if let Some(gd) = sh.desk.sh.seller.goods.as_mut() {
                gd.mark_dirty();
            }
            let after = sh.desk.sh.seller.goods.as_mut().and_then(|gd| gd.edit.as_mut()).and_then(|e| e.leave_after.take());
            if let Some(to) = after {
                sh.desk.goods_after_leave = None;
                let saved = kept && sh.desk.sh.seller.goods.as_ref().and_then(|gd| gd.edit.as_ref()).is_some_and(|e| !e.dirty);
                if saved {
                    if let Some(gd) = sh.desk.sh.seller.goods.as_mut() {
                        gd.edit = None;
                    }
                    crate::house::exec::follow(sh, to);
                } else if let Some(e) = sh.desk.sh.seller.goods.as_mut().and_then(|gd| gd.edit.as_mut()) {
                    e.ask = Some(to);
                }
            } else if site == Site::Sheet("goods-leave") {
                if let Some(to) = sh.desk.goods_after_leave.take() {
                    let saved = kept && sh.desk.sh.seller.goods.as_ref().and_then(|gd| gd.edit.as_ref()).is_some_and(|e| !e.dirty);
                    if saved {
                        if let Some(gd) = sh.desk.sh.seller.goods.as_mut() {
                            gd.edit = None;
                        }
                        crate::house::exec::follow(sh, to);
                    } else if let Some(e) = sh.desk.sh.seller.goods.as_mut().and_then(|gd| gd.edit.as_mut()) {
                        e.ask = None;
                    }
                }
            }
            sh.desk.flush();
        }
        Landed::PayLink(pl) => land_paylink(sh, kind, *pl, stale, site, act, failed),
        Landed::Bo(b) => {
            if stale {
                if kind != Kind::BoRead && kind.page_of() == Kind::Bo && sh.desk.bo_opening.is_some() {
                    sh.desk.bo_open_owed = true;
                }
                sh.land_stale(kind, act, b.got.said.clone());
                return;
            }
            let mut b = *b;
            let read = b.read;
            let acted = Some(&b.got).filter(|_| act).and_then(|b| b.open.as_ref()).map(|o| o.instance.clone());
            let drew = b.got.drew.take();
            if let Some(i) = b.got.pop_receipt.take() {
                sh.desk.bo_receipt_owed = Some(i);
            }
            if let Some(i) = acted.or(drew) {
                sh.refresh_for(crate::house::refresh::Cause::Landed, Some(i));
            }
            if b.got.rows.as_ref().is_some_and(|r| r.is_ok()) {
                sh.desk.slot_ok("bo", read);
            }
            let ok = b.got.said.as_ref().is_none_or(|s| s.tone != Tone::Bad);
            if site != Site::Page {
                if let Some(s) = origin_keeps(&mut b.got.said) {
                    sh.desk.slot_toast("bo", read, toast_of(&s));
                }
            }
            let wished = sh.desk.bo_opening.as_deref().filter(|_| kind != Kind::BoRead).and_then(|i| b.got.open.clone().filter(|o| o.instance.eq_ignore_ascii_case(i)));
            merge_in(&mut sh.desk.sh.buyer_orders, b);
            if let (Some(o), Some(live)) = (wished, sh.desk.sh.buyer_orders.as_mut()) {
                if !live.open.as_ref().is_some_and(|x| x.instance.eq_ignore_ascii_case(&o.instance)) {
                    live.open = Some(o);
                }
            }
            if let Some(i) = sh.desk.bo_opening.clone().filter(|_| kind != Kind::BoRead) {
                let opened = sh.desk.sh.buyer_orders.as_ref().and_then(|b| b.open.as_ref()).is_some_and(|o| o.instance.eq_ignore_ascii_case(&i));
                if opened || sh.desk.bo_open_kind == Some(kind) {
                    sh.desk.bo_opening = None;
                    sh.desk.bo_open_owed = false;
                    sh.desk.bo_open_kind = None;
                }
            }
            if let (Some(done), Some(b)) = (sh.desk.bo_tab_wish, sh.desk.sh.buyer_orders.as_mut().filter(|b| b.rows.is_some())) {
                b.done_tab = done;
                sh.desk.bo_tab_wish = None;
            }
            sh.site_done(site, ok);
            crate::house::paylink::receipt_land(&mut sh.desk);
            if let Some(e) = failed {
                sh.desk.slot_toast("bo", read, crate::house::sync::fault_toast(&e));
                let mut b = sh.desk.sh.buyer_orders.clone().unwrap_or_default();
                b.tell(Said::bad(e.name(), e.detail()));
                if b.rows.is_none() {
                    b.rows = Some(Err(Said::bad(e.name(), e.detail())));
                }
                b.me = sh.desk.addr.to_ascii_lowercase();
                sh.desk.sh.buyer_orders = Some(b);
            }
        }
        Landed::Wallet(w) => {
            if stale {
                sh.land_stale(kind, act, w.got.said.clone());
                return;
            }
            let mut p = *w;
            let read = p.read;
            let w = &mut p.got;
            if (act && w.said.as_ref().is_some_and(|s| s.tone == Tone::Ok)) || (site == Site::Sheet(crate::house::wallet::VAULT_SHEET) && w.vault_set.is_some()) {
                sh.refresh_for(crate::house::refresh::Cause::Landed, None);
            }
            let ok = w.said.as_ref().is_none_or(|s| s.tone == Tone::Ok);
            let deposited = kind == Kind::WalletDeposit && act && site != Site::Page && w.said.as_ref().is_some_and(|s| s.tone == Tone::Ok);
            match origin_keeps(&mut w.said) {
                Some(s) => sh.desk.slot_toast("wallet", read, Toast { tone: s.tone, head: s.detail.clone(), next: crate::house::sync::next_of(&s), detail: Some(s.name.clone()) }),
                None => sh.desk.slot_ok("wallet", read),
            }
            merge_in(&mut sh.desk.sh.wallet, p);
            sh.site_done(site, ok);
            if deposited {
                sh.desk.bridge_form = None;
            }
            if site == Site::Sheet(crate::house::swap::SWAP_ALL) {
                crate::house::swap::all_landed(sh);
            }
            if site == Site::Sheet(crate::house::swap::SWAP_QUOTE) || site == Site::Sheet(crate::house::swap::SWAP_SHEET) {
                crate::house::swap::requote(sh);
            }
            if site == Site::Sheet(crate::house::cross::X_SHEET) || site == Site::Sheet(crate::house::wallet::BRIDGE_SHEET) {
                sh.desk.bridge_sends = false;
                crate::house::cross::redry(sh);
            }
            sh.reread_after(kind);
            if let Some(e) = failed {
                sh.desk.slot_toast("wallet", read, crate::house::sync::fault_toast(&e));
                let mut w = sh.desk.sh.wallet.clone().unwrap_or_default();
                w.me = sh.desk.addr.to_ascii_lowercase();
                let why = Said::bad(e.name(), e.detail());
                w.balances = Some(Err(why.clone()));
                w.txs = Some(Err(why));
                sh.desk.sh.wallet = Some(w);
            }
            sh.desk.flush();
        }
        Landed::Flows(f) => {
            if stale {
                sh.land_stale(kind, act, None);
                return;
            }
            let gone: Vec<u64> = sh.desk.sh.flows.as_ref().map(|old| old.live().iter().filter(|r| !f.live().iter().any(|n| n.flow.id == r.flow.id)).flat_map(|r| [r.flow.from, r.flow.to]).collect()).unwrap_or_default();
            let proofs = |x: &crate::house::flows::Flows| -> Vec<String> { x.live().iter().filter(|r| r.flow.claim_due()).map(|r| r.flow.id.clone()).collect() };
            let fresh = sh.desk.sh.flows.as_ref().map_or(!proofs(&f).is_empty(), |old| proofs(&f).iter().any(|id| !proofs(old).contains(id)));
            if let Some((_, _, Ok(id))) = &f.found {
                sh.desk.lit_flow = Some(id.clone());
                sh.desk.sh.toast(Toast { tone: Tone::Ok, head: crate::house::i18n::t(crate::house::i18n::Key::FindOk), next: String::new(), detail: None });
            }
            sh.desk.sh.flows = Some(*f);
            if !gone.is_empty() {
                sh.reread_gas(&gone);
            }
            if !gone.is_empty() || fresh {
                sh.spawn_bhome();
                sh.spawn_home();
            }
            sh.desk.flush();
        }
        Landed::Book(b) => {
            if stale {
                sh.land_stale(kind, act, None);
                return;
            }
            sh.desk.sh.addrbook = Some(*b);
            sh.site_done(site, true);
            sh.desk.flush();
        }
        Landed::Export(e) => {
            if stale {
                sh.land_stale(kind, act, e.got.said.clone());
                return;
            }
            let mut p = *e;
            let read = p.read;
            let e = &mut p.got;
            let t = |k: crate::house::i18n::Key| crate::house::i18n::t(k);
            let ok = !matches!(e.done, Some(Err(_)));
            let done = e.done.as_ref().filter(|_| !read);
            match (done, origin_keeps(&mut e.said)) {
                (_, Some(s)) => sh.desk.slot_toast("export", read, Toast { tone: s.tone, head: s.detail.clone(), next: crate::house::sync::next_of(&s), detail: Some(s.name.clone()) }),
                (Some(Ok(o)), None) => sh.desk.slot_toast("export", read, Toast { tone: Tone::Ok, head: t(if o.tab == crate::house::export::Tab::Dossier { crate::house::i18n::Key::ExDossierSaid } else { crate::house::i18n::Key::ExDoneStatement }), next: String::new(), detail: Some(o.files.join("\n")) }),
                (Some(Err(x)), None) => sh.desk.slot_toast("export", read, Toast { tone: Tone::Bad, head: x.detail.clone(), next: t(crate::house::i18n::Key::SaidNext), detail: Some(x.name.clone()) }),
                (None, None) => sh.desk.slot_ok("export", read),
            }
            merge_in(&mut sh.desk.sh.export, p);
            sh.site_done(site, ok);
            if let Some(x) = failed {
                sh.desk.slot_toast("export", read, crate::house::sync::fault_toast(&x));
            }
            sh.desk.flush();
        }
        Landed::Settings(s) => {
            if stale {
                sh.land_stale(kind, act, s.got.said.clone());
                return;
            }
            let p = *s;
            let read = p.read;
            let s = &p.got;
            let ok = s.said.as_ref().is_none_or(|x| x.tone == Tone::Ok);
            let took = act && crate::house::settings::took(s.said.as_ref());
            match &s.said {
                Some(x) => sh.desk.slot_toast("settings", read, toast_of(x)),
                None => sh.desk.slot_ok("settings", read),
            }
            let unlisted = sh.desk.sh.seller.settings.as_ref().is_none_or(|x| x.rotate.is_none());
            let resume = unlisted && matches!(&s.rotate, Some(Ok(v)) if v.opens_on_resume());
            if let (true, Some(crate::house::cards::SetCard::Rotate { keep, .. })) = (resume, sh.desk.set_card.as_mut()) {
                *keep = true;
            }
            merge_in(&mut sh.desk.sh.seller.settings, p);
            if ok && !matches!(sh.desk.set_card, Some(crate::house::cards::SetCard::Rotate { .. })) {
                sh.desk.set_card = None;
            }
            if let Some(e) = failed {
                sh.desk.sh.toast(crate::house::sync::fault_toast(&e));
            }
            if took {
                sh.moved();
            }
            let (was, was_seat) = (sh.desk.addr.clone(), sh.desk.addr_seat);
            let rotated = sh.desk.sh.seller.settings.as_ref().and_then(|x| Some((x.rotate.clone()?, x.section)));
            let card = sh.desk.set_card.clone();
            let moved = rotated.is_some() && crate::action::follow_register(sh) == crate::action::Followed::Moved;
            if moved {
                sh.seat_follow();
            }
            sh.refresh_addr();
            let mine = |r: &Result<crate::house::settings::RotView, crate::house::seller::Said>| r.as_ref().map_or(true, |v| v.new.is_empty() || eravon_vault::accounts::same_row(&sh.desk.data, &v.new, &sh.desk.addr));
            let rotated = rotated.filter(|(r, _)| mine(r));
            if moved && rotated.is_some() {
                sh.desk.set_card = card;
            }
            if let (Some((r, section)), Some(x)) = (rotated, sh.desk.sh.seller.settings.as_mut())
                && x.rotate.is_none()
            {
                x.rotate = Some(r);
                x.section = section;
            }
            if act && ok && sh.desk.addr.eq_ignore_ascii_case(&was) && sh.desk.addr_seat == was_seat {
                sh.refresh_for(crate::house::refresh::Cause::Switch, None);
            }
            sh.desk.flush();
        }
    }
    if after_post {
        crate::house::post::page::after_write(sh);
    }
}

fn land_sync(sh: &mut Shell, stale: bool, got: Option<Box<crate::house::sync::Tick>>, failed: Option<eravon_chain::fault::Fault>) {
    let _ = (got, failed);
    let trip = sh.desk.trip.take();
    sh.desk.refresh_cause = None;
    if stale {
        sh.refresh_for(crate::house::refresh::Cause::Key, None);
        return;
    }
    if trip.is_some_and(|mut t| t.take_due()) {
        sh.reshow();
    }
    if std::mem::take(&mut sh.desk.catch_up_due) {
        sh.orders_catch_up();
    }
    sh.desk.trip_tail = true;
    if let Some((cause, only)) = sh.desk.refresh_again.take() {
        sh.refresh_for(cause, only);
    }
}

fn land_sync_on(sh: &mut Shell, chain: u64, name: &str, got: Option<Box<crate::house::sync::Tick>>, failed: Option<eravon_chain::fault::Fault>, late: bool) {
    if late {
        crate::house::sync::late(&mut sh.desk.sh, chain, name);
        return;
    }
    let fresh_book = got.as_ref().is_some_and(|t| t.pass.as_ref().is_some_and(|p| p.book.is_some()));
    let cause = sh.desk.refresh_cause.clone();
    sh.desk.reshow_open = !matches!(cause, Some((crate::house::refresh::Cause::Landed, _))) || std::mem::take(&mut sh.desk.watch_read);
    if let (None, Some(e), Some((cause, only))) = (&got, &failed, cause) {
        crate::house::refresh::failed(&mut sh.desk.sh, chain, cause, only, e);
    }
    let data = sh.desk.data.clone();
    let ok = crate::house::sync::land(&mut sh.desk.sh, &data, chain, name, got.map(|t| *t), failed.as_ref());
    if ok || sh.desk.sync_done_at.is_none() {
        sh.desk.sync_done_at = sync_done(ok, sh.desk.pace_now());
    }
    if fresh_book {
        match sh.desk.trip.as_mut() {
            Some(t) => t.landed(true),
            None => sh.reshow(),
        }
    }
}

fn land_remind(sh: &mut Shell, sent: Vec<(Remind, Option<String>)>, failed: Option<eravon_chain::fault::Fault>) {
    sh.desk.remind_landed(&sent);
    let mut bad: Vec<String> = Vec::new();
    let mut unsent: Vec<(String, String)> = Vec::new();
    let mut owners: Vec<(String, Vec<String>)> = Vec::new();
    for (r, e) in sent {
        match e {
            Some(e) => {
                bad.push(e);
                unsent.push((r.owner, r.key));
            }
            None => match owners.iter_mut().find(|(o, _)| *o == r.owner) {
                Some((_, keys)) => keys.push(r.key),
                None => owners.push((r.owner, vec![r.key])),
            },
        }
    }
    let now = sh.desk.now();
    for (owner, keys) in owners {
        if let Err(e) = crate::house::home::delivered(&sh.desk.data, &owner, now, &keys) {
            bad.push(e.detail);
            unsent.extend(keys.into_iter().map(|k| (owner.clone(), k)));
        }
    }
    if let Some(e) = failed {
        bad.push(e.detail());
        unsent.push((String::new(), e.name().to_string()));
    }
    if sh.desk.remind_tell(unsent) {
        sh.desk.sh.toast(Toast { tone: Tone::Bad, head: crate::house::i18n::t(crate::house::i18n::Key::NotifyNotSent), next: String::new(), detail: Some(bad.join(";")) });
    }
}

type Pl = crate::house::paylink::PayLink;

fn pl_said(pl: &Pl) -> Option<Said> {
    fn ok_of<T>(r: &Result<T, Said>) -> Said {
        match r {
            Ok(_) => Said::ok("ok"),
            Err(e) => e.clone(),
        }
    }
    [pl.paid.as_ref().map(ok_of), pl.company.as_ref().map(ok_of), pl.co_open.as_ref().map(ok_of), pl.import.said.clone()]
        .into_iter()
        .flatten()
        .find(|s| s.tone != Tone::Ok || s.name == "ok")
}

fn pl_wrote(p: &Pl) -> bool {
    matches!(p.paid, Some(Ok(_))) || matches!(p.co_open, Some(Ok(_)))
}

fn pl_moved(before: Option<&Pl>, got: &Pl) -> bool {
    let was = |p: &Pl| (p.paid.clone(), p.co_open.clone());
    before.is_none_or(|x| !crate::house::merge::same(&was(x), &was(got)))
}

fn pl_errs(x: Option<&Pl>) -> [Option<Said>; 3] {
    match x {
        Some(p) => [p.paid.as_ref().and_then(|r| r.as_ref().err().cloned()), p.company.as_ref().and_then(|r| r.as_ref().err().cloned()), p.co_open.as_ref().and_then(|r| r.as_ref().err().cloned())],
        None => [None, None, None],
    }
}

fn pl_toast_new(sh: &mut Shell, before: Option<&Pl>, got: &Pl) -> bool {
    let (old, new) = (pl_errs(before), pl_errs(Some(got)));
    for (o, n) in old.iter().zip(new.iter()) {
        if let Some(s) = n.as_ref().filter(|s| o.as_ref() != Some(*s)) {
            sh.desk.sh.toast(Toast { tone: s.tone, head: s.detail.clone(), next: crate::house::sync::next_of(s), detail: Some(s.name.clone()) });
        }
    }
    new.iter().all(Option::is_none)
}

fn pl_imported(before: Option<&Pl>, got: &Pl) -> bool {
    got.import.done.is_some() && before.is_some_and(|x| !crate::house::merge::same(&x.import.done, &got.import.done))
}

fn land_paylink(sh: &mut Shell, kind: Kind, pass: Pass<Pl>, stale: bool, site: Site, act: bool, failed: Option<eravon_chain::fault::Fault>) {
    if crate::house::paylink::away(pass.from.as_ref(), sh.desk.sh.paylink.as_ref()) {
        land_paylink_away(sh, kind, pass, stale, site, act, failed);
        return;
    }
    let pl = &pass.got;
    if stale {
        let said = pl_said(pl);
        if said.as_ref().is_some_and(|s| s.tone == Tone::Ok) && sh.unlocked() {
            merge_in(&mut sh.desk.sh.paylink, pass);
            crate::house::paylink::back_land(&mut sh.desk.sh);
        } else {
            crate::house::paylink::back_hold(&mut sh.desk.sh, &pass.got);
        }
        sh.land_stale(kind, act, said);
        return;
    }
    if act && pl_wrote(pl) && pl_moved(sh.desk.sh.paylink.as_ref(), pl) {
        sh.refresh_for(crate::house::refresh::Cause::Landed, None);
    }
    let live = sh.desk.sh.paylink.clone();
    let ok = pl_toast_new(sh, live.as_ref(), pl);
    let fresh = pl_imported(live.as_ref(), pl);
    if fresh {
        sh.desk.sh.toast(Toast { tone: Tone::Ok, head: crate::house::i18n::t(crate::house::i18n::Key::PlImportedSaid), next: String::new(), detail: None });
    }
    let settle = matches!(&pl.opened, Some(Err(e)) if e.name == crate::house::paylink::NOT_LISTING) && sh.desk.seat() == Seat::Buyer;
    let link = pl.link.clone();
    let landed_new = live.as_ref().is_none_or(|x| x.paid_gen != pl.paid_gen);
    let onward = crate::house::paylink::after_pay(pl).filter(|_| act && landed_new && sh.desk.seat() == Seat::Buyer);
    let pops = matches!(&pl.paid, Some(Ok(v)) if crate::house::paylink::receipt_pops(v, pl.back.is_some() || pl.back_sent.is_some()));
    merge_in(&mut sh.desk.sh.paylink, pass);
    crate::house::paylink::back_land(&mut sh.desk.sh);
    if let Some((instance, said)) = onward {
        sh.desk.sh.toast(Toast { tone: Tone::Ok, head: crate::house::i18n::t(said), next: String::new(), detail: None });
        match crate::house::exec::core::buyer_order(sh, &instance) {
            Ok(()) if pops => sh.desk.bo_receipt_owed = Some(instance),
            Ok(()) => {}
            Err(e) => sh.desk.sh.toast(Toast { tone: Tone::Bad, head: e, next: String::new(), detail: None }),
        }
    }
    if settle {
        if let Some(p) = sh.desk.sh.paylink.as_mut() {
            p.opened = None;
        }
        sh.go_page_now(Some(Page::Orders));
        sh.settle_from_link(link);
    }
    sh.site_done(site, ok);
    if fresh && sh.desk.seat() == Seat::Buyer && !sh.covered() {
        sh.go_page_now(Some(Page::Orders));
    }
    if let Some(e) = failed {
        sh.desk.sh.toast(crate::house::sync::fault_toast(&e));
    }
}

fn land_paylink_away(sh: &mut Shell, kind: Kind, pass: Pass<Pl>, stale: bool, site: Site, act: bool, failed: Option<eravon_chain::fault::Fault>) {
    let Pass { from, mut got, .. } = pass;
    if let Some(r) = got.answer.take() {
        sh.desk.link_paid = Some(r);
    }
    if stale {
        let said = pl_said(&got);
        if said.as_ref().is_some_and(|s| s.tone == Tone::Ok) && sh.unlocked() {
            if let Some(u) = got.back_due() {
                sh.desk.sh.back_out = Some(u);
            }
        }
        sh.land_stale(kind, act, said);
        return;
    }
    if act && pl_wrote(&got) && pl_moved(from.as_ref(), &got) {
        sh.refresh_for(crate::house::refresh::Cause::Landed, None);
    }
    let ok = pl_toast_new(sh, from.as_ref(), &got);
    if pl_imported(from.as_ref(), &got) {
        sh.desk.sh.toast(Toast { tone: Tone::Ok, head: crate::house::i18n::t(crate::house::i18n::Key::PlImportedSaid), next: String::new(), detail: None });
    }
    let landed_new = from.as_ref().is_none_or(|x| x.paid_gen != got.paid_gen);
    if let Some((_, said)) = crate::house::paylink::after_pay(&got).filter(|_| act && landed_new && sh.desk.seat() == Seat::Buyer) {
        sh.desk.sh.toast(Toast { tone: Tone::Ok, head: crate::house::i18n::t(said), next: String::new(), detail: None });
    }
    if let Some(u) = got.back_due() {
        sh.desk.sh.back_out = Some(u);
    }
    sh.site_done(site, ok);
    if let Some(e) = failed {
        sh.desk.sh.toast(crate::house::sync::fault_toast(&e));
    }
}

#[cfg(test)]
mod late_tests {
    use super::*;

    fn tick(book: crate::house::book::Book) -> Box<crate::house::sync::Tick> {
        let pass = crate::house::refresh::Pass { cause: crate::house::refresh::Cause::Start, keep: true, left: None, book: Some(book), tick: None, failed: None, stored: false, filled: 0, from: None, only: None, ms: 0 };
        Box::new(crate::house::sync::Tick { block: 9, chain_time: 100, agreement: "agreed", endpoints: 1, at: 1, pass: Some(Box::new(pass)) })
    }

    #[test]
    fn a_part_judged_late_replaces_no_book_and_one_on_time_replaces_only_its_chain() {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        sh.desk.data = std::env::temp_dir().join(format!("ev-late-{}", std::process::id())).display().to_string();
        let kept = crate::house::book::Book { cursor: Some(500), ..crate::house::book::Book::fresh("0x00000000000000000000000000000000000000a1", 1, "0xb2") };
        let other = crate::house::book::Book { cursor: Some(70), ..crate::house::book::Book::fresh("0x00000000000000000000000000000000000000a1", 10, "0xb2") };
        sh.desk.sh.on_mut(1).book = Some(kept.clone());
        let behind = crate::house::book::Book { cursor: Some(300), ..kept.clone() };
        land_sync_on(&mut sh, 1, "Ethereum", Some(tick(behind)), None, true);
        assert_eq!(sh.desk.sh.on(1).and_then(|o| o.book.as_ref()).and_then(|b| b.cursor), Some(500), "victim: a seller whose book would go back to an older cursor and scan again");
        assert!(sh.desk.sh.on(1).is_some_and(|o| o.late), "the late chain is marked late");
        land_sync_on(&mut sh, 10, "OP Mainnet", Some(tick(other)), None, false);
        assert_eq!(sh.desk.sh.on(10).and_then(|o| o.book.as_ref()).and_then(|b| b.cursor), Some(70), "the chain read on time lands its book");
        assert_eq!(sh.desk.sh.on(1).and_then(|o| o.book.as_ref()).and_then(|b| b.cursor), Some(500), "and leaves the other chain's book as it was");
    }
}

#[cfg(test)]
mod paylink_left_tests {
    use super::*;
    use crate::house::paylink::{PaidView, PayLink};

    fn paid() -> PaidView {
        PaidView {
            buyer_key: "0xb0".into(),
            bumped: false,
            instance: "0x00000000000000000000000000000000000000a1".into(),
            case_id: "0xc0".into(),
            id: "c0".into(),
            stop: "opened",
            pay_tx: "0xp1".into(),
            open_tx: "0xo1".into(),
            short_address: String::new(),
            gap: String::new(),
            decimals: None,
            stale: None,
            chain: 31337,
            receipt: "eravon-receipt:AAAA".into(),
            funded: true,
        }
    }

    fn shell_on_new_page() -> Shell {
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        assert!(sh.desk.sh.go(crate::house::seller::Leave::Seat(Seat::Buyer)) && sh.desk.sh.go(crate::house::seller::Leave::Page(Some(Page::PayLink))));
        sh.desk.sh.paylink = Some(PayLink { page: 2, link: "eravon://new".into(), ..PayLink::default() });
        sh
    }

    #[test]
    fn a_page_entered_from_elsewhere_is_new_and_one_drawn_again_is_kept() {
        let live = PayLink { owner: "0xAa".into(), ..PayLink::default() };
        assert!(crate::house::paylink::stays(Some(Page::PayLink), Some(&live), "0xaa"), "a redraw of the same page keeps what is on it");
        assert!(!crate::house::paylink::stays(Some(Page::Orders), Some(&live), "0xaa"), "victim: a buyer coming back to the pay page and finding the last order, even one paid");
        assert!(!crate::house::paylink::stays(Some(Page::PayLink), Some(&live), "0xbb"), "another key: a new page");
        assert!(!crate::house::paylink::stays(None, None, "0xaa"));
    }

    #[test]
    fn a_trip_that_lands_after_its_page_was_left_says_its_outcome_and_stays_off_the_new_page() {
        let mut sh = shell_on_new_page();
        let from = PayLink { page: 1, link: "eravon://old".into(), opened_for: "eravon://old".into(), ..PayLink::default() };
        let got = PayLink { paid: Some(Ok(paid())), paid_gen: 7, ..from.clone() };
        land_paylink(&mut sh, Kind::PayLink, Pass::new(Some(from), got, false), false, Site::Sheet("pl-pay"), true, None);
        let pl = sh.desk.sh.paylink.as_ref().expect("the new page");
        assert_eq!((pl.page, pl.link.as_str(), pl.paid.is_none()), (2, "eravon://new", true), "victim: a buyer on a fresh pay page that the earlier payment's result is written into");
        assert_eq!(sh.desk.sh.seller.page(), Some(Page::PayLink), "victim: a buyer pasting the next link who is pulled off to the earlier order");
        let said = crate::house::i18n::t(crate::house::i18n::Key::PlPaidToast);
        assert!(sh.desk.sh.toasts.iter().any(|t| t.head == said), "the earlier trip still says it was paid: {:?}", sh.desk.sh.toasts.iter().map(|t| &t.head).collect::<Vec<_>>());
    }

    #[test]
    fn leaving_the_pay_page_and_coming_back_opens_an_empty_page_and_a_redraw_keeps_it() {
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        assert!(sh.go_page_now(Some(Page::PayLink)));
        if let Some(p) = sh.desk.sh.paylink.as_mut() {
            p.link = "eravon://paid-before".into();
        }
        assert!(sh.go_page_now(Some(Page::PayLink)), "drawn again on the same page");
        assert_eq!(sh.desk.sh.paylink.as_ref().map(|p| p.link.as_str()), Some("eravon://paid-before"), "a redraw (unlock, new key of the same owner) keeps the page");
        assert!(sh.go_page_now(Some(Page::Settings)));
        assert!(sh.go_page_now(Some(Page::PayLink)));
        assert_eq!(sh.desk.sh.paylink.as_ref().map(|p| p.link.as_str()), Some(""), "victim: a buyer coming back to the pay page and finding the order paid before");
    }

    #[test]
    fn a_trip_that_lands_on_its_own_page_still_merges() {
        let mut sh = shell_on_new_page();
        let from = sh.desk.sh.paylink.clone().expect("the page");
        let got = PayLink { checked: Some(Ok("ok".into())), ..from.clone() };
        land_paylink(&mut sh, Kind::PayLink, Pass::new(Some(from), got, false), false, Site::Page, false, None);
        assert!(sh.desk.sh.paylink.as_ref().is_some_and(|p| p.checked.is_some()), "a trip of this very page lands on it");
    }
}

#[cfg(test)]
mod receipt_pop_tests {
    use super::*;
    use crate::house::buyer_orders::{BOrders, Open};
    use crate::house::paylink::{PaidView, PayLink};

    const I: &str = "0x00000000000000000000000000000000000000a1";

    fn paid(stop: &'static str, receipt: &str) -> PaidView {
        PaidView { buyer_key: "0xb0".into(), bumped: false, instance: I.into(), case_id: String::new(), id: "c0".into(), stop, pay_tx: "0xp1".into(), open_tx: String::new(), short_address: String::new(), gap: String::new(), decimals: None, stale: None, chain: 31337, receipt: receipt.into(), funded: true }
    }

    fn buyer_on_pay_page() -> Shell {
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        assert!(sh.desk.sh.go(crate::house::seller::Leave::Seat(Seat::Buyer)) && sh.desk.sh.go(crate::house::seller::Leave::Page(Some(Page::PayLink))));
        sh.desk.sh.paylink = Some(PayLink { page: 1, link: "eravon://pay".into(), ..PayLink::default() });
        sh
    }

    fn pay(sh: &mut Shell, v: PaidView) {
        let from = sh.desk.sh.paylink.clone().expect("the page");
        let got = PayLink { paid: Some(Ok(v)), paid_gen: from.paid_gen + 1, ..from.clone() };
        land_paylink(sh, Kind::PayLink, Pass::new(Some(from), got, false), false, Site::Sheet("pl-pay"), true, None);
    }

    fn orders_land(sh: &mut Shell, kind: Kind, open: &str, pop: Option<&str>) {
        orders_land_at(sh, kind, open, pop, Site::Page);
    }

    fn orders_land_at(sh: &mut Shell, kind: Kind, open: &str, pop: Option<&str>, site: Site) {
        let from = sh.desk.sh.buyer_orders.clone();
        let got = BOrders { open: Some(Open { instance: open.into(), ..Open::default() }), pop_receipt: pop.map(str::to_string), ..from.clone().unwrap_or_default() };
        land(sh, kind, Landed::Bo(Box::new(Pass::new(from, got, kind == Kind::BoRead))), false, Flying { site, act: kind != Kind::BoRead, shown: false, word: crate::house::i18n::Key::PlPaidToast }, None);
    }

    #[test]
    fn a_link_paid_short_of_its_case_opens_its_order_on_the_receipt_once() {
        let mut sh = buyer_on_pay_page();
        pay(&mut sh, paid("awaitSeller", "eravon-receipt:AA"));
        assert_eq!(sh.desk.bo_opening.as_deref(), Some(I), "the order page is on its way");
        assert_eq!(sh.desk.bo_sheet, None, "nothing pops before the order is on the page");
        orders_land(&mut sh, Kind::Bo, I, None);
        assert_eq!(sh.desk.bo_sheet, Some("receipt"), "victim: a buyer who paid and never learnt the seller needs this receipt to open the case");
        let door = sh.desk.sh.buyer_orders.as_ref().map(|b| String::from_utf8_lossy(&eravon_literals::json::write(&b.rows_on(sh.desk.bo_sheet))).into_owned()).unwrap_or_default();
        assert!(door.contains("\"sheet\":\"receipt\""), "the drive door answers the sheet the window and the phone show: {door}");
        sh.desk.bo_sheet = None;
        orders_land(&mut sh, Kind::BoRead, I, None);
        orders_land(&mut sh, Kind::Bo, I, None);
        assert_eq!(sh.desk.bo_sheet, None, "victim: a buyer who closed the receipt and has it pop again on every read");
    }

    #[test]
    fn a_link_paid_with_its_case_opened_or_without_a_receipt_pops_nothing() {
        for v in [paid("opened", "eravon-receipt:AA"), paid("awaitSeller", "")] {
            let mut sh = buyer_on_pay_page();
            pay(&mut sh, v);
            orders_land(&mut sh, Kind::Bo, I, None);
            assert_eq!((sh.desk.bo_sheet, sh.desk.bo_receipt_owed.as_deref()), (None, None));
        }
    }

    #[test]
    fn an_order_paid_on_its_own_page_pops_its_receipt_and_not_on_another_order() {
        for site in [Site::Page, Site::Sheet("bo-act")] {
            let mut sh = buyer_on_pay_page();
            sh.desk.bo_sheet = Some("pay");
            orders_land_at(&mut sh, Kind::Bo, I, Some(I), site);
            assert_eq!((sh.desk.bo_sheet, sh.desk.bo_receipt_owed.as_deref()), (Some("receipt"), None), "victim: a buyer who paid on the order page, from its action sheet or not, and never learnt the seller needs the receipt");
        }
        let mut sh = buyer_on_pay_page();
        orders_land(&mut sh, Kind::Bo, "0x00000000000000000000000000000000000000b2", Some(I));
        assert_eq!((sh.desk.bo_sheet, sh.desk.bo_receipt_owed.as_deref()), (None, None), "another order is open: its receipt is not this one");
    }
}

#[cfg(test)]
mod flow_gone_tests {
    use super::*;
    use eravon_literals::constants as k7;

    #[test]
    fn a_deposit_that_arrives_and_leaves_the_flows_rereads_gas_on_both_chains() {
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let who = crate::key::Address::parse("0x00000000000000000000000000000000000000a1").expect("an address");
        sh.anchor = Some(who);
        sh.settings.chains = vec![eravon_vault::store::factory_record(&k7::NETWORK_MAINNET), eravon_vault::store::factory_record(&k7::NETWORK_OP)];
        for c in [1, 10] {
            sh.chain_gas.landed(who, c, crate::chainpages::Gas::Held(1));
        }
        let flow = eravon_store::settings::Flow { id: "d1".into(), kind: k7::FLOW_ETH_DEPOSIT.into(), from: 1, to: 10, ..Default::default() };
        let row = eravon_wallet::flows::Row { flow, state: eravon_wallet::flows::State::Arriving, ..eravon_wallet::flows::Row::default() };
        sh.desk.sh.flows = Some(crate::house::flows::Flows { rows: Some(Ok(vec![row])), ..Default::default() });
        let arrived = crate::house::flows::Flows { rows: Some(Ok(Vec::new())), ..Default::default() };
        land(&mut sh, Kind::Flows, Landed::Flows(Box::new(arrived)), false, Flying { site: Site::Page, act: false, shown: false, word: crate::house::i18n::Key::PlPaidToast }, None);
        assert!(sh.chain_gas.of(1, &who).is_none() && sh.chain_gas.of(10, &who).is_none(), "both chains of the arrived deposit drop their old balance");
        assert!(sh.tasks.in_flight(Kind::ChainGas), "victim: a phone that shows both Gas balances as unread after the deposit lands on OP and never reads them again");
    }
}

#[cfg(test)]
mod stale_open_tests {
    use super::*;
    use crate::house::buyer_orders::{BOrders, Open};
    use crate::house::seller::Leave;

    const I: &str = "0x00000000000000000000000000000000000000ab";

    fn buyer_at(page: Option<Page>) -> Shell {
        let mut sh = Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        assert!(sh.desk.sh.go(Leave::Seat(Seat::Buyer)) && sh.desk.sh.go(Leave::Page(page)));
        sh
    }

    fn fl() -> Flying {
        Flying { site: Site::Page, act: false, shown: false, word: crate::house::i18n::Key::PlPaidToast }
    }

    fn on_its_way(sh: &mut Shell) {
        sh.desk.bo_opening = Some(I.into());
        sh.desk.bo_opening_tab = crate::house::buyer_orders::Tab::Messages;
        sh.desk.bo_open_owed = false;
        sh.desk.bo_open_kind = Some(Kind::Bo);
    }

    fn lands(sh: &mut Shell, kind: Kind, open: Option<&str>, stale: bool) {
        let from = sh.desk.sh.buyer_orders.clone();
        let got = BOrders { open: open.map(|i| Open { instance: i.into(), ..Open::default() }), ..from.clone().unwrap_or_default() };
        land(sh, kind, Landed::Bo(Box::new(Pass::new(from, got, kind == Kind::BoRead))), stale, fl(), None);
    }

    fn door(sh: &Shell) -> String {
        String::from_utf8_lossy(&eravon_literals::json::write(&eravon_literals::json::Out::O(crate::house::shown::bo::shown(sh)))).into_owned()
    }

    #[test]
    fn an_order_whose_read_went_stale_is_still_wanted_and_waits_only_on_a_read_in_the_air() {
        for (page, seat_away) in [(Some(Page::Settings), false), (Some(Page::Orders), true), (Some(Page::Orders), false)] {
            let mut sh = buyer_at(page);
            on_its_way(&mut sh);
            if seat_away {
                assert!(sh.desk.sh.go(Leave::Seat(Seat::Seller)));
            }
            lands(&mut sh, Kind::Bo, Some(I), true);
            assert_eq!(sh.desk.bo_opening.as_deref(), Some(I), "victim: a buyer who clicked an order from a message and lands on the list: the wish outlives the void");
            assert!(sh.desk.bo_open_owed, "the void leaves the open owed, not done");
            lands(&mut sh, Kind::BoRead, None, false);
            assert_eq!(sh.desk.bo_opening.as_deref(), Some(I), "a list read that lands is not the open: the wish is still there");
            assert!(!sh.page_in_flight(Kind::Bo));
            assert!(sh.bo_waiting(), "owed and about to be read: still waiting");
            if seat_away {
                assert!(sh.desk.sh.go(Leave::Seat(Seat::Buyer)));
            }
            assert!(sh.desk.sh.go(Leave::Page(Some(Page::Orders))));
            sh.bo_intent_turn();
            assert!(sh.page_in_flight(Kind::Bo) || sh.desk.bo_opening.is_none(), "victim: a buyer staring at a skeleton with no read behind it: one step on, a read flies or the wish ends by name");
            assert!(!door(&sh).contains("\"state\":\"loading\"") || sh.page_in_flight(Kind::Bo), "the door answers loading only with a read in the air: {}", door(&sh));
        }
    }

    #[test]
    fn the_wished_open_lands_even_when_the_page_moved_while_it_flew() {
        let mut sh = buyer_at(Some(Page::Orders));
        on_its_way(&mut sh);
        let from = Some(BOrders::default());
        sh.desk.sh.buyer_orders = Some(BOrders { q: "moved meanwhile".into(), done_tab: true, ..BOrders::default() });
        let got = BOrders { open: Some(Open { instance: I.into(), ..Open::default() }), ..BOrders::default() };
        land(&mut sh, Kind::Bo, Landed::Bo(Box::new(Pass::new(from, got, false))), false, fl(), None);
        assert_eq!(sh.desk.sh.buyer_orders.as_ref().and_then(|b| b.open.as_ref()).map(|o| o.instance.as_str()), Some(I), "victim: a buyer who switched seats and back while the order was read, and lands on the list");
        assert_eq!(sh.desk.bo_opening, None);
    }

    #[test]
    fn the_open_that_lands_ends_the_wish_and_a_named_failure_ends_it_too() {
        let mut sh = buyer_at(Some(Page::Orders));
        on_its_way(&mut sh);
        lands(&mut sh, Kind::Bo, Some(I), false);
        assert_eq!(sh.desk.bo_opening, None);
        assert!(!sh.bo_waiting());
        let mut sh = buyer_at(Some(Page::Orders));
        on_its_way(&mut sh);
        lands(&mut sh, Kind::Bo, None, false);
        assert_eq!(sh.desk.bo_opening, None, "the open read that answered without the order ends the wish; its said names why");
        assert!(!door(&sh).contains("\"state\":\"loading\""), "and the door does not wait: {}", door(&sh));
    }
}
