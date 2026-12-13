use eravon_store::settings::TokenRow;
use eravon_vault::tokens::{self, Words};
pub use eravon_vault::tokens::Form;

use crate::house::i18n::Lang;

pub fn words(lang: Lang) -> &'static Words<'static> {
    match lang {
        Lang::Zh => &tokens::ZH,
        Lang::En => &tokens::EN,
    }
}

pub fn rows() -> std::sync::Arc<Vec<TokenRow>> {
    tokens::current_shared()
}

pub fn home(s: &eravon_vault::settings::Settings) -> u64 {
    eravon_vault::chains::home_chain(s)
}

pub fn here(data: &str, addr: &str) -> u64 {
    eravon_vault::store::network(data, addr).unwrap_or(eravon_literals::constants::default_network().chain_id)
}

pub fn chain_name(chain: u64, named: Option<&str>) -> String {
    chain_name_in(crate::lang::lang(), chain, named)
}

pub fn chain_name_in(lang: Lang, chain: u64, named: Option<&str>) -> String {
    match (eravon_literals::constants::network_of(chain), named.map(str::trim).filter(|n| !n.is_empty())) {
        (Some(n), _) => crate::house::i18n::get_named(lang, n.word).0,
        (None, Some(n)) => n.to_string(),
        (None, None) => crate::fill_in!(lang, crate::house::i18n::Key::ChainNumbered; chain.to_string()),
    }
}

pub fn name(chain: u64, lang: Lang, token: &str) -> String {
    tokens::name(&rows(), chain, token, words(lang))
}

pub fn amount(chain: u64, lang: Lang, raw: &str, recorded: Option<u64>, token: &str, form: Form) -> String {
    eravon_orders::table::amount_in(&rows(), chain, words(lang), raw, recorded, token, form)
}

pub fn pair(chain: u64, lang: Lang, raw: &str, recorded: Option<u64>, token: &str) -> (String, String) {
    eravon_orders::table::amount_pair_in(&rows(), chain, words(lang), raw, recorded, token)
}

pub fn parts(chain: u64, lang: Lang, raw: &str, recorded: Option<u64>, token: &str) -> ((String, String), String) {
    let rows = rows();
    let d = tokens::decimals_of(&rows, chain, token, recorded);
    (eravon_literals::units::pair(raw, d, None, words(lang)), tokens::name(&rows, chain, token, words(lang)))
}

pub fn have_need(chain: u64, lang: Lang, have: &str, need: &str, recorded: Option<u64>, token: &str) -> String {
    let rows = rows();
    let d = tokens::decimals_of(&rows, chain, token, recorded);
    let fig = |raw: &str| tokens::figure(raw, d, Form::Full, words(lang));
    let name = tokens::name(&rows, chain, token, words(lang));
    if d.is_some() { format!("{} / {} {name}", fig(have), fig(need)) } else { format!("{} / {} · {name}", fig(have), fig(need)) }
}

pub fn decimals_read(w: &eravon_cli::shared::Wire, token: &str) -> Option<u64> {
    tokens::decimals_of(&rows(), w.table.on, token, None).map(u64::from).or_else(|| eravon_standard::chain::side_decimals(&w.t, &w.table, token))
}

pub fn cut(chain: u64, lang: Lang, raw: &str, recorded: Option<u64>, token: &str) -> Option<String> {
    let (short, full) = pair(chain, lang, raw, recorded, token);
    (short != full).then_some(full)
}

pub fn eth_cut(lang: Lang, wei: &str) -> Option<String> {
    let (short, full) = eravon_literals::units::pair(wei, Some(eravon_literals::constants::NATIVE_DECIMALS), Some(eravon_literals::constants::NATIVE_SYMBOL), words(lang));
    (short != full).then_some(full)
}

pub fn word(chain: u64, raw: &str, recorded: Option<u64>, token: &str, form: Form) -> String {
    amount(chain, Lang::Zh, raw, recorded, token, form)
}

pub fn shown_word(chain: u64, raw: &str, recorded: Option<u64>, token: &str) -> String {
    pair(chain, Lang::Zh, raw, recorded, token).0
}

pub fn cell(chain: u64, cell: &str) -> Option<String> {
    eravon_goods::draft::token_address(chain, cell)
}

fn known(decimals: Option<u64>) -> Option<u8> {
    decimals.and_then(|d| u8::try_from(d).ok())
}

pub fn figure(lang: Lang, raw: &str, decimals: Option<u64>, form: Form) -> String {
    tokens::figure(raw, known(decimals), form, words(lang))
}

pub fn short(lang: Lang, raw: &str, decimals: Option<u64>) -> String {
    eravon_literals::units::pair(raw, known(decimals), None, words(lang)).0
}

pub fn figure_tip(lang: Lang, raw: &str, decimals: Option<u64>) -> eravon_ui::layer::Amount {
    let (shown, whole) = eravon_literals::units::pair(raw, known(decimals), None, words(lang));
    eravon_ui::layer::Amount::new(shown, whole)
}

pub fn amount_tip(chain: u64, lang: Lang, raw: &str, recorded: Option<u64>, token: &str) -> eravon_ui::layer::Amount {
    let (shown, whole) = pair(chain, lang, raw, recorded, token);
    eravon_ui::layer::Amount::new(shown, whole)
}

pub fn native_tip(chain: u64, lang: Lang, wei: &str) -> eravon_ui::layer::Amount {
    let (shown, whole) = eravon_literals::units::pair(wei, Some(eravon_literals::constants::NATIVE_DECIMALS), Some(&native_name(chain, lang)), words(lang));
    eravon_ui::layer::Amount::new(shown, whole)
}

pub fn eth_tip(lang: Lang, wei: &str) -> eravon_ui::layer::Amount {
    let (shown, whole) = eravon_literals::units::pair(wei, Some(eravon_literals::constants::NATIVE_DECIMALS), Some(eravon_literals::constants::NATIVE_SYMBOL), words(lang));
    eravon_ui::layer::Amount::new(shown, whole)
}

pub fn native_name(chain: u64, lang: Lang) -> String {
    match eravon_literals::constants::native_of(chain) {
        Some(n) => n.to_string(),
        None => crate::house::i18n::get(lang, crate::house::i18n::Key::WlNative).0,
    }
}

pub fn native(chain: u64, lang: Lang, wei: &str, form: Form) -> String {
    let c = eravon_literals::constants::NATIVE_DECIMALS;
    tokens::amount(wei, Some(c), &native_name(chain, lang), form, words(lang))
}

pub fn native_shown(chain: u64, lang: Lang, wei: &str) -> String {
    native_tip(chain, lang, wei).shown
}

pub fn usd(cents: &eravon_terms::u256::U256) -> String {
    let plain = eravon_wallet::worth::usd_text(cents);
    let (int, frac) = plain.split_once('.').unwrap_or((plain.as_str(), "00"));
    format!("\u{2248} ${}.{frac}", eravon_literals::units::units_text(int, 0, true))
}

pub fn eth(lang: Lang, wei: &str, form: Form) -> String {
    let c = eravon_literals::constants::NATIVE_DECIMALS;
    tokens::amount(wei, Some(c), eravon_literals::constants::NATIVE_SYMBOL, form, words(lang))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amount_is_handed_as_figure_and_name() {
        let usdc = tokens::on_chain(&tokens::factory(), 1).into_iter().find(|r| r.label == "USDC").unwrap().address;
        let other = "0x4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e";
        assert_eq!(parts(1, Lang::En, "5", None, other), (("5 smallest units".to_string(), "5 smallest units".to_string()), "Not listed 0x4e4e…4e4e".to_string()));
        assert_eq!(parts(1, Lang::Zh, "1500000", None, &usdc), (("1.5".to_string(), "1.5".to_string()), "USDC".to_string()));
        assert_eq!(have_need(1, Lang::Zh, "0", "625000", None, &usdc), "0 / 0.625 USDC");
        assert_eq!(have_need(1, Lang::Zh, "5", "7", None, other), "5 最小单位 / 7 最小单位 · 未登载 0x4e4e…4e4e");
    }

    #[test]
    fn a_short_amount_comes_with_its_whole_one() {
        let usdc = tokens::on_chain(&tokens::factory(), 1).into_iter().find(|r| r.label == "USDC").unwrap().address;
        assert_eq!(pair(1, Lang::Zh, "1234567891", None, &usdc), ("1,234.567891 USDC".to_string(), "1,234.567891 USDC".to_string()));
        let a = eth_tip(Lang::En, "123456789012345678");
        assert_eq!((a.shown.as_str(), a.whole.as_str()), ("0.123456… ETH", "0.123456789012345678 ETH"));
        assert_eq!(cut(1, Lang::Zh, "1", Some(18), "0x4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e4e").as_deref(), Some("0.000000000000000001 未登载 0x4e4e…4e4e"));
    }

    #[test]
    fn dollars_are_written_with_thousands_and_two_places() {
        let c = eravon_terms::u256::U256::from_u64;
        assert_eq!(usd(&c(129650)), "\u{2248} $1,296.50");
        assert_eq!(usd(&c(5)), "\u{2248} $0.05");
        assert_eq!(usd(&c(0)), "\u{2248} $0.00");
        assert_eq!(usd(&c(123456789012)), "\u{2248} $1,234,567,890.12");
    }

    #[test]
    fn eth_is_written_with_the_native_decimals() {
        assert_eq!(eth(Lang::Zh, "1234500000000000000000", Form::Full), "1,234.5 ETH");
        assert_eq!(eth_tip(Lang::En, "123456789012345678").shown, "0.123456… ETH");
    }
}
