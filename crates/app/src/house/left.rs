use std::sync::Arc;

use eravon_chain::endpoints::Table;
use eravon_chain::recall::{Recall, Store};
use eravon_chain::transport::Auto;
use eravon_scan::scan::Side;
use eravon_vault::chains::Left;

use crate::house::shell::Seat;

pub fn of(t: &Auto, table: &Table, data: &str, me: &str, seat: Seat, store: &Store, chain_time: u64) -> Left {
    let side = match seat {
        Seat::Seller => Side::Seller,
        Seat::Buyer => Side::Buyer,
    };
    let regs = crate::house::orders::injected();
    let logic = eravon_literals::constants::STANDARD_TABLE.logic;
    let w = eravon_watch::Wire { t, table, chain_id: table.on, logic, registries: &regs };
    let rows = eravon_chain::recall::within(&Recall::over(Arc::new(store.clone())), || eravon_orders::table::table_at(data, me, side, &w, chain_time));
    eravon_cli::deskops::chain::left(t, table, data, me, side, rows, chain_time)
}
