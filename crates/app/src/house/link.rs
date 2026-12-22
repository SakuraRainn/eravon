use eravon_link::transport;
use eravon_link::token::Token;

use crate::house::seam;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dispatched {
    pub kind: &'static str,
    pub bytes: usize,
    pub body: Vec<u8>,
}

pub fn dispatch(text: &str) -> Dispatched {
    if eravon_cli::deskops::launch::order_of(text).is_some() {
        return Dispatched { kind: seam::LINK_ORDER, bytes: text.len(), body: Vec::new() };
    }
    if eravon_cli::deskops::web::prove_of(text).is_some() {
        return Dispatched { kind: seam::LINK_PROVE, bytes: text.len(), body: Vec::new() };
    }
    if eravon_cli::deskops::web::login_of(text).is_some() {
        return Dispatched { kind: seam::LINK_LOGIN, bytes: text.len(), body: Vec::new() };
    }
    let inner = eravon_cli::deskops::launch::split(text).link;
    match transport::decode(inner.as_bytes(), transport::LINK_PREFIX, Token::LinkPrefix, Token::LinkB64) {
        Ok(b) => Dispatched { kind: seam::LINK_OPEN, bytes: b.len(), body: b },
        Err(_) => Dispatched { kind: seam::LINK_UNKNOWN, bytes: 0, body: Vec::new() },
    }
}


pub fn same_order(instance: &str, chain: u64, at: &str, on: u64) -> bool {
    instance.eq_ignore_ascii_case(at) && chain == on
}

pub fn order_tab(text: &str) -> Option<String> {
    match eravon_cli::deskops::launch::order_of(text) {
        Some(Ok(l)) => Some(l.tab.unwrap_or_else(|| "overview".to_string())),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Pay,
    Order,
    Prove,
    Login,
    Unknown,
}

pub fn route(d: &Dispatched) -> Route {
    match d.kind {
        seam::LINK_OPEN => Route::Pay,
        seam::LINK_ORDER => Route::Order,
        seam::LINK_PROVE => Route::Prove,
        seam::LINK_LOGIN => Route::Login,
        _ => Route::Unknown,
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use eravon_terms::form;

    fn url(prefix: &str, body: &[u8]) -> String {
        format!("{prefix}{}", form::b64url_encode(body))
    }

    #[test]
    fn a_link_comes_apart_and_anything_else_is_named() {
        let p = b"0123456789";
        assert_eq!(dispatch(&url("eravon://open?e=", p)), Dispatched { kind: seam::LINK_OPEN, bytes: 10, body: p.to_vec() });
        assert_eq!(dispatch("eravon://nope?x=AAAA"), Dispatched { kind: seam::LINK_UNKNOWN, bytes: 0, body: Vec::new() });
        assert_eq!(route(&dispatch(&url("eravon://open?e=", p))), Route::Pay);
        assert_eq!(route(&dispatch("eravon://nope?x=AAAA")), Route::Unknown);
        let call = format!("{}{}{}{}", eravon_literals::literals::PREFIX_LAUNCH, form::b64url_encode(p), eravon_literals::literals::LAUNCH_BACK, form::b64url_encode(b"https://shop.example/"));
        assert_eq!(dispatch(&call), Dispatched { kind: seam::LINK_OPEN, bytes: 10, body: p.to_vec() }, "a call form is the link it carries");
        assert_eq!(route(&dispatch(&call)), Route::Pay);
    }

    #[test]
    fn an_order_link_routes_to_its_own_way_and_a_payment_link_routes_as_before() {
        let order = "eravon://order?i=0x00000000000000000000000000000000000000ab&c=10";
        assert_eq!(dispatch(order), Dispatched { kind: seam::LINK_ORDER, bytes: order.len(), body: Vec::new() });
        assert_eq!(route(&dispatch(order)), Route::Order);
        assert_eq!(route(&dispatch("eravon://order?c=10")), Route::Order, "an order link it cannot read still goes the order way, to be said invalid there");
        let p = b"0123456789";
        assert_eq!(dispatch(&url("eravon://open?e=", p)), Dispatched { kind: seam::LINK_OPEN, bytes: 10, body: p.to_vec() }, "a payment link as before");
        assert_eq!(route(&dispatch("eravon://orders?i=1")), Route::Unknown);
    }
}
