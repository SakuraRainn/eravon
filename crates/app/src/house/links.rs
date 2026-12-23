use crate::house::desk::Site;
use crate::house::seller::{Said, Tone};
use crate::house::shell::{Seat, Toast};
use crate::shell::Shell;
use crate::task::Kind;

impl Shell {
    pub(crate) fn take_url(&mut self, u: &str) {
        use crate::house::action::Action as Step;
        if self.house_in_flight(Kind::PayLink) || self.page_in_flight(Kind::Bo) || self.covered() || crate::house::web::waits_for_a_person(self) {
            self.desk.pending_url.push_back(u.to_string());
            self.desk.sh.toast(Toast { tone: Tone::Note, head: crate::house::i18n::t(crate::house::i18n::Key::ToastLinkQueued), next: String::new(), detail: None });
            self.desk.flush();
            return;
        }
        self.desk.web = None;
        let d = crate::house::link::dispatch(u);
        self.desk.sh.links.push((d.kind, d.bytes));
        if crate::house::link::route(&d) == crate::house::link::Route::Order {
            self.take_order(u);
            self.desk.tr.push(Step::Url, crate::house::mark::FEATURE, format!("{} · {} 字节", d.kind, d.bytes));
            self.desk.flush();
            return;
        }
        if matches!(crate::house::link::route(&d), crate::house::link::Route::Prove | crate::house::link::Route::Login) {
            crate::house::web::take(self, u);
            self.desk.tr.push(Step::Url, crate::house::mark::FEATURE, format!("{} · {} 字节", d.kind, d.bytes));
            self.desk.flush();
            return;
        }
        let known = d.kind != crate::house::seam::LINK_UNKNOWN;
        let head = format!("{}:{}", crate::house::i18n::t(if known { crate::house::i18n::Key::ToastLinkGot } else { crate::house::i18n::Key::ToastLinkUnknown }), d.kind);
        let data = self.desk.data.clone();
        let was = (self.desk.sh.stands(), self.desk.sh.paylink.clone());
        let key = crate::house::paylink::land_link(&mut self.desk.sh, &data, u, &d);
        let switching = self.desk.seat() != Seat::of_store(eravon_vault::vault::seat_of(self.settings.role));
        let refused = switching && matches!(crate::house::act::family_said_started(self, crate::action::Action::SwitchRole { to: eravon_vault::vault::role_of(self.desk.seat().store()) }), crate::action::Applied::Trouble(_));
        if refused {
            self.desk.sh.back_to(was.0);
            self.desk.sh.paylink = was.1;
            self.desk.tr.push(Step::Url, crate::house::mark::FEATURE, format!("{} · {} 字节 · 换席没成", d.kind, d.bytes));
            self.desk.flush();
            return;
        }
        if self.desk.sh.paylink.as_ref().is_some_and(|p| p.wants_open) {
            self.spawn_paylink_open();
        }
        if self.desk.seat() == Seat::Buyer && self.desk.sh.seller.page() == Some(crate::house::seller::Page::PayLink) {
            if switching {
                self.desk.goto_landed = Some(crate::house::seller::Page::PayLink);
            } else {
                self.desk.goto = Some(Some(crate::house::seller::Page::PayLink));
            }
        }
        if !switching {
            self.refresh_addr();
        }
        let next = crate::house::i18n::get_named(crate::lang::lang(), key).0;
        let head = if key == "toast.linkPay" { crate::house::i18n::t(crate::house::i18n::Key::ToastLinkPayGot) } else { head };
        self.desk.sh.toast(Toast { tone: if known { Tone::Note } else { Tone::Bad }, head, next, detail: None });
        self.desk.tr.push(Step::Url, crate::house::mark::FEATURE, format!("{} · {} 字节", d.kind, d.bytes));
        self.desk.flush();
        let _: Option<Said> = None;
    }

    fn take_order(&mut self, u: &str) {
        use crate::house::i18n::{t, Key};
        use eravon_cli::deskops::launch as l;
        let said = |sh: &mut Shell, tone: Tone, head: Key, next: Option<Key>, why: &str| {
            sh.desk.sh.toast(Toast { tone, head: t(head), next: next.map(t).unwrap_or_default(), detail: Some(why.to_string()) });
        };
        let Some(Ok(link)) = l::order_of(u) else {
            return said(self, Tone::Bad, Key::ToastLinkOrderBad, None, l::E_ORDER_LINK_FORM);
        };
        let data = self.desk.data.clone();
        let here = self.desk.seat();
        let other = if here == Seat::Buyer { Seat::Seller } else { Seat::Buyer };
        let order: Vec<Seat> = match link.seat {
            Some(s) => vec![Seat::of_store(s)],
            None => vec![here, other],
        };
        let key = |s: Seat| crate::house::shell::current_key(&data, s).unwrap_or_default();
        let added = order.iter().any(|s| crate::house::sync::chains_of(&data, &key(*s), crate::house::sync::ALL).contains(&link.chain));
        if !added {
            return said(self, Tone::Bad, Key::ToastLinkOrderChain, Some(Key::ToastLinkOrderChainNext), l::E_ORDER_LINK_CHAIN);
        }
        let found = order.iter().copied().find(|s| order_held(&data, &key(*s), *s, &link));
        let target = found.unwrap_or(order[0]);
        match crate::house::exec::core::switch_seat(self, target) {
            Ok(true) => {}
            refused => {
                self.desk.sh.toast(switch_refused(found.is_some(), refused));
                return;
            }
        }
        let tab = link.tab.as_deref().unwrap_or("overview");
        match target {
            Seat::Buyer => {
                let bt = crate::house::buyer_orders::Tab::of(tab).unwrap_or_default();
                if let Err(why) = crate::house::exec::core::buyer_order_on(self, &link.instance, link.chain, bt) {
                    self.desk.sh.toast(Toast { tone: Tone::Bad, head: t(Key::ToastLinkOrderNone), next: why, detail: Some("E_ORDERS_NONE".into()) });
                    return;
                }
            }
            Seat::Seller => {
                self.go_page_now(Some(crate::house::seller::Page::Orders));
                let st = crate::house::orders::Tab::of(tab).unwrap_or_default();
                self.orders_open_row_tab(link.instance.clone(), st, found.is_none(), Some(link.chain));
            }
        }
        match found {
            Some(_) => said(self, Tone::Note, Key::ToastLinkOrderGot, None, crate::house::seam::LINK_ORDER),
            None => self.desk.order_wish = Some((target, link.instance.clone(), link.chain)),
        }
    }

    pub(crate) fn order_wish_turn(&mut self) {
        use crate::house::i18n::{t, Key};
        let Some((seat, instance, chain)) = self.desk.order_wish.clone() else { return };
        if self.desk.seat() != seat {
            self.desk.order_wish = None;
            return;
        }
        if self.page_in_flight(Kind::Bo) || self.house_in_flight(Kind::Orders) || self.bo_waiting() {
            return;
        }
        let opened = match seat {
            Seat::Buyer => self.desk.sh.buyer_orders.as_ref().and_then(|b| b.open.as_ref()).is_some_and(|o| o.chain.is_some_and(|c| crate::house::link::same_order(&instance, chain, &o.instance, c))),
            Seat::Seller => self.desk.sh.seller.orders.as_ref().is_some_and(|o| o.sel.as_deref().zip(o.sel_chain).is_some_and(|(s, c)| crate::house::link::same_order(&instance, chain, s, c))),
        };
        self.desk.order_wish = None;
        let toast = if opened {
            Toast { tone: Tone::Note, head: t(Key::ToastLinkOrderGot), next: String::new(), detail: Some(crate::house::seam::LINK_ORDER.into()) }
        } else {
            Toast { tone: Tone::Bad, head: t(Key::ToastLinkOrderNone), next: t(Key::ToastLinkOrderNoneNext), detail: Some("E_ORDERS_NONE".into()) }
        };
        self.desk.sh.toast(toast);
        self.desk.flush();
    }

    pub(crate) fn settle_from_link(&mut self, text: String) {
        match crate::house::asked(crate::house::buyer_orders::BOrders::settle_plan(&text)) {
            Err(e) => {
                self.desk.sh.toast(Toast { tone: Tone::Bad, head: e.detail.clone(), next: String::new(), detail: Some(e.name.clone()) });
                if let Some(b) = self.desk.sh.buyer_orders.as_mut() {
                    b.tell(e);
                }
            }
            Ok(()) => {
                self.spawn_bo_at(Site::Page, crate::house::flow::Ask::Asked, move |s, data, me, _| {
                    let mut b = crate::house::buyer_orders::BOrders::load(s, data, me);
                    b.land_settle(data, me, &text);
                    b
                });
            }
        }
    }
}

fn order_held(data: &str, me: &str, seat: Seat, link: &eravon_cli::deskops::launch::OrderLink) -> bool {
    let side = match seat {
        Seat::Buyer => eravon_scan::scan::Side::Buyer,
        Seat::Seller => eravon_scan::scan::Side::Seller,
    };
    !me.is_empty() && eravon_orders::table::table_unread(data, me, side, link.chain, (String::new(), String::new())).is_ok_and(|t| t.rows.iter().any(|r| crate::house::link::same_order(&link.instance, link.chain, &r.instance, r.chain_id)))
}

fn switch_refused(found: bool, refused: Result<bool, String>) -> Toast {
    use crate::house::i18n::{t, Key};
    match (found, refused) {
        (false, Err(why)) => Toast { tone: Tone::Bad, head: t(Key::ToastLinkOrderNone), next: why, detail: Some("E_ORDERS_NONE".into()) },
        (false, _) => Toast { tone: Tone::Bad, head: t(Key::ToastLinkOrderNone), next: t(Key::GoodsAskSave), detail: Some("E_ORDERS_NONE".into()) },
        (true, Err(why)) => Toast { tone: Tone::Bad, head: why, next: String::new(), detail: None },
        (true, _) => Toast { tone: Tone::Bad, head: t(Key::GoodsAskSave), next: String::new(), detail: None },
    }
}

#[cfg(test)]
mod order_link_tests {
    #[test]
    fn an_order_link_arriving_while_covered_waits_in_the_same_queue_as_a_payment_link() {
        let mut sh = crate::shell::Shell::boot(eravon_ui::skin::Dressed { found: eravon_ui::fonts::Found::none(), missing: Vec::new() });
        let link = "eravon://order?i=0x00000000000000000000000000000000000000ab&c=1";
        sh.desk.wizard_up = Some("unlock");
        assert!(sh.covered(), "behind a cover, as while the vault is locked");
        sh.take_url(link);
        assert_eq!(sh.desk.pending_url.iter().cloned().collect::<Vec<_>>(), vec![link.to_string()], "victim: a user whose order link is lost because the vault was locked");
        assert_eq!(sh.desk.sh.toasts.last().map(|t| t.head.clone()), Some(crate::house::i18n::t(crate::house::i18n::Key::ToastLinkQueued)));
        assert!(sh.desk.order_wish.is_none() && sh.desk.sh.links.is_empty(), "nothing taken before it is let through");
    }

    #[test]
    fn a_refused_seat_switch_for_an_order_found_in_the_other_seat_says_the_switch_was_refused() {
        use crate::house::i18n::{t, Key};
        let none = t(Key::ToastLinkOrderNone);
        let unsaved = super::switch_refused(true, Ok(false));
        assert!(unsaved.head == t(Key::GoodsAskSave) && unsaved.next.is_empty() && unsaved.detail.is_none(), "victim: a user with an unsaved draft told the order is not found, when the seat could not be left: {unsaved:?}");
        let held = super::switch_refused(true, Err("那一席在别处打开 · 请先关掉那一处".into()));
        assert!(held.head == "那一席在别处打开 · 请先关掉那一处" && held.head != none && held.detail.is_none(), "the refusal's own words: {held:?}");
        let lost = super::switch_refused(false, Ok(false));
        assert!(lost.head == none && lost.detail.as_deref() == Some("E_ORDERS_NONE"), "an order found nowhere is said as before: {lost:?}");
    }
}
