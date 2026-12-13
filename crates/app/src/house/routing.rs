use crate::house::action::Action as Step;
use crate::house::seller::Page as HPage;
use crate::house::shell::Seat;
use crate::nav::{Detail, Place, Route};
use crate::shell::Shell;

pub fn place_of(p: Option<HPage>) -> Place {
    use crate::nav::View;
    match p {
        None => Place::Home,
        Some(HPage::Settings) => Place::SettingsHome,
        Some(HPage::Orders) => Place::View(View::Orders, 0),
        Some(HPage::Queue) => Place::View(View::Queue, 0),
        Some(HPage::Goods) => Place::View(View::Goods, 0),
        Some(HPage::Cands) => Place::View(View::Cands, 0),
        Some(HPage::Export) => Place::View(View::Export, 0),
        Some(HPage::Payways) => Place::View(View::Payways, 0),
        Some(HPage::Alerts) => Place::View(View::Alerts, 0),
        Some(HPage::PayLink) => Place::View(View::PayLink, 0),
        Some(HPage::Wallet) => Place::View(View::Wallet, 0),
        Some(HPage::Addrbook) => Place::View(View::Addrbook, 0),
    }
}

pub fn page_of(place: Place) -> Option<Option<HPage>> {
    use crate::nav::View;
    Some(match place {
        Place::Home => None,
        Place::SettingsHome | Place::Settings(_) => Some(HPage::Settings),
        Place::View(v, _) => Some(match v {
            View::Orders => HPage::Orders,
            View::Queue => HPage::Queue,
            View::Goods => HPage::Goods,
            View::Cands => HPage::Cands,
            View::Export => HPage::Export,
            View::Payways => HPage::Payways,
            View::Alerts => HPage::Alerts,
            View::PayLink => HPage::PayLink,
            View::Wallet => HPage::Wallet,
            View::Addrbook => HPage::Addrbook,
        }),
        Place::Page(_) => return None,
    })
}

pub fn detail(sh: &Shell, goods_open: Option<&str>) -> Option<Route> {
    let d = &sh.desk.sh;
    let under = under(sh, goods_open)?;
    let inner = match (d.seat(), d.seller.page()) {
        (Seat::Seller, Some(HPage::Orders)) => d.seller.orders.as_ref().and_then(|o| o.open.inner).map(|i| i.word().to_string()),
        (Seat::Seller, Some(HPage::Goods)) => d.seller.goods.as_ref().and_then(|g| g.shown.as_ref()).and_then(|s| s.inner.as_ref()).map(|i| i.word().to_string()),
        (Seat::Seller, Some(HPage::Cands)) => d.seller.cands.as_ref().and_then(|c| c.lapse.as_ref()).map(|_| "lapse".to_string()),
        (Seat::Buyer, Some(HPage::Orders)) => d.buyer_orders.as_ref().and_then(|b| b.open.as_ref()).and_then(|o| o.inner).map(|i| i.word().to_string()),
        (Seat::Buyer, Some(HPage::PayLink)) => d.paylink.as_ref().and_then(|p| p.inner.as_ref()).map(|i| i.word().to_string()),
        _ => None,
    };
    Some(match (under, inner) {
        (Route::House(u), Some(w)) => Route::House(Detail::Inner(Box::new(u), w)),
        (r, _) => r,
    })
}

fn under(sh: &Shell, goods_open: Option<&str>) -> Option<Route> {
    let d = &sh.desk.sh;
    match (d.seat(), d.seller.page()) {
        (Seat::Seller, Some(HPage::Orders)) => d.seller.orders.as_ref().and_then(|o| o.sel.clone()).map(|i| Route::House(Detail::Order(i))),
        (Seat::Buyer, Some(HPage::Orders)) => d.buyer_orders.as_ref().and_then(|b| b.open.as_ref()).map(|o| Route::House(Detail::BuyerOrder(o.instance.clone()))),
        (Seat::Seller, Some(HPage::Goods)) => d
            .seller
            .goods
            .as_ref()
            .and_then(|g| match (&g.edit, &g.shown) {
                (Some(e), _) => Some(Route::House(Detail::Goods(e.id.clone().unwrap_or_default()))),
                (None, Some(s)) => Some(Route::House(Detail::Goods(s.id.clone()))),
                _ => None,
            })
            .or_else(|| goods_open.map(|id| Route::House(Detail::Goods(id.to_string())))),
        (Seat::Seller, Some(HPage::Cands)) => d.seller.cands.as_ref().and_then(|c| c.detail.as_ref()).map(|(row, _, _)| Route::House(Detail::Cand(row.address.clone()))),
        (Seat::Buyer, Some(HPage::PayLink)) => d.paylink.as_ref().and_then(|p| p.inner.as_ref()).map(|_| Route::House(Detail::PayLink)),
        _ => None,
    }
}

pub fn under_open(sh: &Shell, below: &Route, goods_open: Option<&str>) -> bool {
    match below {
        Route::House(Detail::PayLink) => sh.desk.seat() == Seat::Buyer && sh.desk.sh.seller.page() == Some(HPage::PayLink) && sh.desk.sh.paylink.is_some(),
        _ => under(sh, goods_open).as_ref() == Some(below),
    }
}

pub fn goods_ready(sh: &Shell) -> bool {
    sh.desk.sh.seller.goods.is_some() && !sh.house_in_flight(crate::task::Kind::Goods)
}

pub fn back_step(route: &Route) -> Option<Step> {
    match route {
        Route::House(Detail::Order(_)) => Some(Step::OrderBack),
        Route::House(Detail::BuyerOrder(_)) => Some(Step::OrderBack),
        Route::House(Detail::Goods(_)) => Some(Step::PdBack),
        Route::House(Detail::Cand(_)) => Some(Step::CandBack),
        Route::House(Detail::Inner(..)) => Some(Step::InnerBack),
        _ => None,
    }
}

pub fn inner_step(sh: &Shell) -> Option<(Step, Vec<(&'static str, String)>)> {
    use crate::house::orders::Inner;
    let d = &sh.desk.sh;
    let case = |i: Inner, history: Step| match i {
        Inner::Judge(t) => (Step::CaseJudge, vec![("tab", t.to_string())]),
        Inner::Docs(t) => (Step::CaseDocs, vec![("tab", t.to_string())]),
        Inner::Lapse => (Step::LapseOpen, Vec::new()),
        Inner::History => (history, Vec::new()),
    };
    let text = |goods: bool| (Step::PdDoc, vec![("k", if goods { "goods" } else { "delivery" }.to_string())]);
    let lapse = |who: &str| (Step::LapseOpen, vec![("a", who.to_string())]);
    match (d.seat(), d.seller.page()) {
        (Seat::Seller, Some(HPage::Orders)) => d.seller.orders.as_ref().and_then(|o| o.open.inner).map(|i| case(i, Step::OrderHistory)),
        (Seat::Buyer, Some(HPage::Orders)) => d.buyer_orders.as_ref().and_then(|b| b.open.as_ref()).and_then(|o| o.inner).map(|i| case(i, Step::BoHistory)),
        (Seat::Seller, Some(HPage::Goods)) => d.seller.goods.as_ref().and_then(|g| g.shown.as_ref()).and_then(|s| s.inner.as_ref()).map(|i| match i {
            crate::house::seller::GoodsInner::Doc(g) => text(*g),
            crate::house::seller::GoodsInner::Lapse(who) => lapse(who),
        }),
        (Seat::Seller, Some(HPage::Cands)) => d.seller.cands.as_ref().and_then(|c| c.lapse.as_deref()).map(lapse),
        (Seat::Buyer, Some(HPage::PayLink)) => d.paylink.as_ref().and_then(|p| p.inner.as_ref()).map(|i| match i {
            crate::house::paylink::PlInner::Doc(g) => text(*g),
            crate::house::paylink::PlInner::Lapse(who) => lapse(who),
            crate::house::paylink::PlInner::History(who) => (Step::PlHistory, vec![("a", who.clone())]),
        }),
        _ => None,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Follow {
    Push,
    Back,
    Replace,
}

pub fn follow(to: &Route, at: &Route, behind: Option<&Route>) -> Follow {
    match depth(to).cmp(&depth(at)) {
        std::cmp::Ordering::Greater => Follow::Push,
        std::cmp::Ordering::Less if behind == Some(to) => Follow::Back,
        _ => Follow::Replace,
    }
}

pub fn depth(r: &Route) -> usize {
    match r {
        Route::House(Detail::Inner(under, w)) => {
            let over_order = matches!(**under, Detail::Order(_) | Detail::BuyerOrder(_));
            1 + if over_order { crate::house::orders::Inner::depth_of(w) } else { 1 }
        }
        Route::House(_) => 1,
        _ => 0,
    }
}

pub fn now(sh: &Shell) -> Route {
    detail(sh, None).unwrap_or_else(|| Route::Root(place_of(sh.desk.sh.seller.page())))
}

#[cfg(test)]
mod follow_tests {
    use super::*;

    fn over(d: Detail, w: &str) -> Route {
        Route::House(Detail::Inner(Box::new(d), w.into()))
    }

    #[test]
    fn the_history_goes_as_deep_as_the_desk_and_back_the_way_it_came() {
        let order = Route::House(Detail::Order("0xa".into()));
        let mine = Route::House(Detail::BuyerOrder("0xa".into()));
        let item = Route::House(Detail::Goods("g1".into()));
        let cand = Route::House(Detail::Cand("0xc".into()));
        let list = Route::Root(Place::Home);
        for (under, d) in [(&order, Detail::Order("0xa".into())), (&mine, Detail::BuyerOrder("0xa".into()))] {
            let bench = over(d.clone(), "caseJudge");
            let lapse = over(d.clone(), "lapse");
            for page in [bench.clone(), over(d.clone(), "caseDocs"), over(d.clone(), "history")] {
                assert_eq!(follow(&page, under, Some(&list)), Follow::Push, "{page:?}");
                assert_eq!(follow(under, &page, Some(under)), Follow::Back, "{page:?}");
            }
            assert_eq!(follow(&lapse, &bench, Some(under)), Follow::Push);
            assert_eq!(follow(&bench, &lapse, Some(&bench)), Follow::Back);
            assert_eq!(follow(under, &lapse, Some(&bench)), Follow::Replace, "two pages up at once, the bench not behind");
        }
        for w in ["goodsText", "deliveryText", "lapse"] {
            assert_eq!(follow(&over(Detail::Goods("g1".into()), w), &item, Some(&list)), Follow::Push, "{w}");
        }
        assert_eq!(follow(&over(Detail::Cand("0xc".into()), "lapse"), &cand, Some(&list)), Follow::Push);
        assert_eq!(follow(&over(Detail::PayLink, "history"), &list, None), Follow::Push);
        assert_eq!(follow(&Route::House(Detail::Order("0xb".into())), &order, Some(&list)), Follow::Replace, "another order, same depth");
    }

    #[test]
    fn a_place_and_its_page_go_both_ways() {
        let pages = [None, Some(HPage::Settings), Some(HPage::Orders), Some(HPage::Queue), Some(HPage::Goods), Some(HPage::Cands), Some(HPage::Export), Some(HPage::Payways), Some(HPage::Alerts), Some(HPage::PayLink), Some(HPage::Wallet), Some(HPage::Addrbook)];
        for p in pages {
            assert_eq!(page_of(place_of(p)), Some(p), "{p:?}");
        }
    }
}
