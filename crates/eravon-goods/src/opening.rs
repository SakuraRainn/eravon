use eravon_store::record::Kind;
use eravon_store::seam::Box_;

use crate::draft::Draft;
use crate::goods::{Fault, PART_DRAFT, PART_EDIT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opening {
    pub auto_open: bool,
    pub auto_relist: bool,
    pub buyer_may_open: bool,
    pub open_window: u64,
}

pub fn of(d: Option<&Draft>, home: &eravon_payways::ways::Ways) -> Opening {
    Opening {
        auto_open: d.and_then(|d| d.auto_open).unwrap_or(home.auto_open),
        auto_relist: home.auto_relist,
        buyer_may_open: !limited(d) && d.and_then(|d| d.buyer_may_open).unwrap_or(home.buyer_may_open),
        open_window: d.and_then(|d| d.open_window).unwrap_or(home.open_window),
    }
}

fn limited(d: Option<&Draft>) -> bool {
    d.is_some_and(|d| d.limit_orders)
}


pub fn later_stage(d: &Draft) -> bool {
    crate::series::cells(d).ok().flatten().is_some_and(|s| s.stage > 1)
}

pub fn cap_of(d: &Draft) -> Option<u64> {
    (d.limit_orders && !later_stage(d)).then(|| d.cap())
}


pub fn staged(own: Opening, before: Option<u64>) -> (u64, bool) {
    match before {
        Some(floor) => (own.open_window.max(floor), false),
        None => (own.open_window, own.buyer_may_open),
    }
}

pub fn home(data: &str, me: &str) -> Result<eravon_payways::ways::Ways, eravon_payways::fault::Fault> {
    eravon_payways::ways::read(data, me)
}

pub fn factory() -> eravon_payways::ways::Ways {
    eravon_payways::ways::view(&Default::default(), "")
}

pub fn auto_open_for(data: &str, me: &str, terms_hash: &str) -> Option<bool> {
    let own = crate::goods::by_terms(data, me, &[terms_hash]);
    match own.as_ref().and_then(|d| d.auto_open) {
        Some(b) => Some(b),
        None => home(data, me).ok().map(|w| w.auto_open),
    }
}

pub fn auto_relist_for(data: &str, me: &str, id: &str) -> bool {
    let own = crate::goods::load(data, me, id).ok().and_then(|d| d.auto_relist);
    own.unwrap_or_else(|| home(data, me).map_or(eravon_payways::ways::AUTO_RELIST_DEFAULT, |w| w.auto_relist))
}

pub fn set_auto_relist(data: &str, writer: &str, me: &str, now: u64, id: &str, on: Option<bool>) -> Result<usize, Fault> {
    set_own(data, writer, me, now, id, &|d| {
        let was = d.auto_relist;
        d.auto_relist = on;
        was != on
    })
}

pub fn set_auto_open(data: &str, writer: &str, me: &str, now: u64, id: &str, on: Option<bool>) -> Result<usize, Fault> {
    set_own(data, writer, me, now, id, &|d| {
        let was = d.auto_open;
        d.auto_open = on;
        was != on
    })
}

fn set_own(data: &str, writer: &str, me: &str, now: u64, id: &str, turn: &dyn Fn(&mut Draft) -> bool) -> Result<usize, Fault> {
    let pieces = crate::goods::pieces_of(data, me, id)?;
    let s = eravon_vault::store::open_write(data, writer, now)?;
    let owners = eravon_vault::store::archive_of(data, me)?;
    let mut n = 0;
    for p in &pieces {
        let Some((owner, rec)) = owners.iter().find_map(|o| s.get(o, Box_::Products, &p.id).ok().map(|r| (o.clone(), r))) else { continue };
        let chain = crate::goods::item_chain(&s, &owner, &rec, data, me);
        let mut parts: Vec<(String, Vec<u8>)> = Vec::new();
        for name in [PART_DRAFT, PART_EDIT] {
            if !rec.parts.iter().any(|(x, _)| x == name) {
                continue;
            }
            let b = s.part(&owner, Box_::Products, &p.id, name)?;
            let mut d = Draft::open(&b, chain).ok_or_else(|| Fault::Form(p.id.clone()))?;
            if turn(&mut d) {
                parts.push((name.to_string(), d.seal()));
            }
        }
        if parts.is_empty() {
            continue;
        }
        s.put(&owner, Kind::Product, &p.id, &rec.fields, &parts, now)?;
        n += 1;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home_of(auto_open: bool, buyer_may_open: bool, open_window: u64) -> eravon_payways::ways::Ways {
        eravon_payways::ways::Ways { auto_open, buyer_may_open, open_window, ..factory() }
    }

    #[test]
    fn a_product_takes_its_own_cells_and_the_home_ones_where_it_has_none() {
        let home = home_of(false, true, 7_200);
        let mut d = Draft::default();
        assert_eq!(of(Some(&d), &home), Opening { auto_open: false, auto_relist: true, buyer_may_open: true, open_window: 7_200 }, "victim: a seller whose old goods have no cells of their own");
        assert_eq!(of(None, &home), of(Some(&d), &home), "an order no product matches takes the home cells");
        d.auto_open = Some(true);
        d.buyer_may_open = Some(false);
        d.open_window = Some(3_600);
        assert_eq!(of(Some(&d), &home), Opening { auto_open: true, auto_relist: true, buyer_may_open: false, open_window: 3_600 }, "victim: a seller who set one product apart from the rest");
        let f = factory();
        assert_eq!(of(None, &f), Opening { auto_open: eravon_payways::ways::AUTO_OPEN_DEFAULT, auto_relist: eravon_payways::ways::AUTO_RELIST_DEFAULT, buyer_may_open: eravon_payways::ways::BUYER_MAY_OPEN_DEFAULT, open_window: eravon_payways::ways::OPEN_WINDOW_DEFAULT }, "no home cells: the factory ones");
    }

    #[test]
    fn a_later_stage_of_a_series_bars_the_buyer_and_takes_the_longer_window() {
        let own = Opening { auto_open: true, auto_relist: true, buyer_may_open: true, open_window: 3_600 };
        assert_eq!(staged(own, None), (3_600, true), "a product on its own keeps its cells");
        assert_eq!(staged(own, Some(7_200)), (7_200, false), "victim: a buyer let to open a later stage whose window the earlier one has not closed");
        assert_eq!(staged(Opening { open_window: 86_400, ..own }, Some(7_200)), (86_400, false), "the longer of the two");
    }

    #[test]
    fn an_order_opens_by_its_products_switch_and_by_the_home_one_when_no_product_matches() {
        use eravon_store::seam::Box_;
        const NOW: u64 = 1_790_000_000;
        let data = eravon_vault::testing::fresh();
        let mut v = eravon_vault::vault::create("48261537", eravon_store::vault::Seat::Seller, "主钥", Some("test test test test test test test test test test test junk"), NOW).expect("建得出库");
        v.write(&data).expect("落得下盘");
        let mut session = eravon_vault::session::Session::locked(&data);
        session.unlock("48261537").expect("开得了");
        let me = eravon_vault::accounts::who(&data, eravon_store::vault::Seat::Seller).expect("首枚钥").to_ascii_lowercase();
        let (h1, h2, h3) = (format!("0x{}", "ab".repeat(32)), format!("0x{}", "cd".repeat(32)), format!("0x{}", "ef".repeat(32)));
        let s = eravon_vault::store::open_write(&data, "goods-test", NOW).expect("可写");
        s.init(&eravon_store::settings::Global::default()).expect("铺得下");
        s.init_identity(&me, NOW).expect("登记身份");
        let own = Draft { auto_open: Some(false), ..Draft::default() };
        for (id, d, h) in [("p1", Draft::default(), &h1), ("p2", own, &h2)] {
            s.put(&me, Kind::Product, id, &[("draft".to_string(), "false".to_string()), ("version".to_string(), "1".to_string())], &[(PART_DRAFT.to_string(), d.seal())], NOW).expect("落档");
            s.put(&me, Kind::TermsDocument, &format!("terms-{id}-v1"), &[("termsHash".to_string(), h.clone())], &[], NOW).expect("条款");
        }
        drop(s);
        let at = |h: &str| auto_open_for(&data, &me, h);
        assert_eq!((at(&h1), at(&h2), at(&h3)), (Some(true), Some(false), Some(true)), "no cell of its own: the factory home value; an order no product matches: the same");
        eravon_payways::ways::save(&data, "goods-test", NOW + 1, &me, &eravon_payways::ways::Edit { auto_open: Some(false), ..Default::default() }).expect("家一级");
        assert_eq!((at(&h1), at(&h2), at(&h3)), (Some(false), Some(false), Some(false)), "victim: a seller whose products set nothing, following the home switch");
        assert_eq!(set_auto_open(&data, "goods-test", &me, NOW + 2, "p1", Some(true)).expect("切得了"), 1);
        assert_eq!((at(&h1), at(&h2), at(&h3)), (Some(true), Some(false), Some(false)), "victim: a seller who switched one product on and saw its old links' orders stay shut");
        let r = eravon_vault::store::open_read(&data).expect("可读");
        let d = Draft::open(&r.part(&me, Box_::Products, "p1", PART_DRAFT).expect("那一份"), 1).expect("读得回");
        assert_eq!(d.auto_open, Some(true), "the switch is on the disk, not only in the editor");
    }

    #[test]
    fn the_limit_switch_signs_the_buyer_out_and_a_later_stage_ignores_it() {
        let home = home_of(true, true, 3_600);
        let mut d = Draft { buyer_may_open: Some(true), ..Draft::default() };
        assert!(of(Some(&d), &home).buyer_may_open, "switch off: as before");
        d.limit_orders = true;
        assert!(!of(Some(&d), &home).buyer_may_open, "victim: a seller of a limited item whose buyers open past the cap themselves");
        assert!(!of(Some(&Draft { buyer_may_open: None, ..d.clone() }), &home).buyer_may_open, "the home switch is overruled too");
        assert_eq!(cap_of(&d), Some(1), "the cap defaults to 1");
        d.max_orders = Some(4);
        assert_eq!(cap_of(&d), Some(4));
        d.series_id = format!("0x{}", "ab".repeat(32));
        d.stages = "3".into();
        d.stage = "1".into();
        assert_eq!(cap_of(&d), Some(4), "the first stage of a series carries the cap");
        d.stage = "2".into();
        assert_eq!(cap_of(&d), None, "victim: a later stage taken down while a buyer of the first stage still waits to open it");
        d.limit_orders = false;
        d.stage = String::new();
        d.stages = String::new();
        d.series_id = String::new();
        assert_eq!(cap_of(&d), None, "switch off: no cap");
    }

    #[test]
    fn the_two_limit_cells_ride_the_draft_and_refuse_what_is_no_count() {
        let mut d = Draft::default();
        let old = d.seal();
        assert!(!String::from_utf8_lossy(&old).contains("limitOrders") && !String::from_utf8_lossy(&old).contains("maxOrders"), "a draft that never set them seals as before");
        assert_eq!(Draft::open(&old, 1).map(|x| (x.limit_orders, x.max_orders, x.cap())), Some((false, None, 1)), "an old draft reads with the switch off");
        assert!(d.set("limitOrders", "true") && d.set("maxOrders", "3"));
        assert!(!d.set("limitOrders", "yes") && !d.set("limitOrders", ""));
        for bad in ["0", "", "abc", "-1", "1.5", "9223372036854775808"] {
            assert!(!d.set("maxOrders", bad), "{bad:?}");
        }
        assert!(d.set("maxOrders", "9223372036854775807"), "the top of the draft's other whole-number cells");
        assert!(d.set("maxOrders", " 3 "));
        let back = Draft::open(&d.seal(), 1).expect("reads back");
        assert_eq!((back.limit_orders, back.max_orders), (true, Some(3)));
        assert!(d.set("limitOrders", "false"));
        assert!(!String::from_utf8_lossy(&d.seal()).contains("limitOrders"), "off is not written");
    }

    #[test]
    fn the_three_cells_ride_the_draft_and_an_old_draft_reads_with_none() {
        let mut d = Draft::default();
        let old = d.seal();
        assert!(!String::from_utf8_lossy(&old).contains("autoOpen"), "a draft that never set them seals as before");
        assert!(d.set("autoOpen", "false") && d.set("buyerMayOpen", "true") && d.set("openWindow", "86400"));
        assert!(!d.set("autoOpen", "yes") && !d.set("openWindow", "-1") && !d.set("openWindow", "1x"));
        let back = Draft::open(&d.seal(), 1).expect("reads back");
        assert_eq!((back.auto_open, back.buyer_may_open, back.open_window), (Some(false), Some(true), Some(86_400)));
        assert!(d.set("autoOpen", "") && d.set("openWindow", ""));
        assert_eq!((d.auto_open, d.open_window), (None, None), "an empty cell goes back to the home value");
        assert_eq!(Draft::open(&old, 1).map(|x| (x.auto_open, x.buyer_may_open, x.open_window)), Some((None, None, None)));
    }

}
