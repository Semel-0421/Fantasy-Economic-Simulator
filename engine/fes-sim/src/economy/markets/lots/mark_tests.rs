//! The seal of a name on the lots of a shelf.
use super::*;
use crate::agents::cargo::CargoLot;
use crate::economy::markets::{InventoryBasis, LotFill};
use crate::stats::Account;
use crate::world::Component;

const MAKER: Account = Account::Facility(0);
const HOME: Account = Account::Households(0);
const BUYER: Account = Account::Merchant(0);
const SEAL: Option<LotMark> = Some(LotMark { name: 2, maker: 7 });

fn cost(units: i32) -> InventoryBasis {
    InventoryBasis {
        book: i64::from(units) * 5,
        ..InventoryBasis::FREE
    }
}

fn shelf_of(lots: &[(Account, i32, Option<LotMark>)]) -> MarketStore {
    let mut market = MarketStore::new(1, 1, 1);
    market.price[0] = 10;
    consign(&mut market, lots);
    market
}

fn consign(market: &mut MarketStore, lots: &[(Account, i32, Option<LotMark>)]) {
    for &(owner, units, mark) in lots {
        let lot = CargoLot::in_currency(units, Some(cost(units)), Some(0));
        assert!(market.consign_cargo(0, owner, lot.sealed(mark)));
    }
}

/// Units and seal of every lot on the shelf.
fn marks(market: &MarketStore) -> Vec<(i32, Option<LotMark>)> {
    let lots = market.titled_lots();
    lots.map(|(_, lot)| (lot.units, lot.mark)).collect()
}

fn saved(market: &MarketStore) -> Vec<u8> {
    let mut w = DotNetWriter::new(Vec::new());
    market.write(&mut w);
    w.into_inner()
}

fn loaded(bytes: &[u8], version: i32) -> Result<MarketStore, IoError> {
    let mut market = MarketStore::new(1, 1, 1);
    let read = market.read(&mut DotNetReader::new(bytes), version);
    read.map(|()| market)
}

#[test]
fn ordinary_buyers_take_unmarked_units_first() {
    let lots = [
        (MAKER, 3, SEAL),
        (HOME, 2, SEAL),
        (MAKER, 4, None),
        (HOME, 1, None),
    ];
    let market = shelf_of(&lots);
    let order = [
        (HOME, 1, None),
        (MAKER, 4, None),
        (HOME, 2, SEAL),
        (MAKER, 3, SEAL),
    ];
    for units in 1..=10 {
        let mut left = units;
        let due = order.iter().filter_map(|&(owner, held, mark)| {
            let taken = held.min(left);
            left -= taken;
            (taken > 0).then_some((owner, taken, mark))
        });
        let due: Vec<_> = due.collect();
        let row = |fill: LotFill| (fill.owner, fill.units, fill.mark);
        let quote = market.quote_owned(0, BUYER, units);
        assert_eq!(quote.into_iter().map(row).collect::<Vec<_>>(), due);
        // One lot at a time, the same order.
        let lazy = market.shelf_fills(0, BUYER, units, |_| true);
        assert_eq!(lazy.map(row).collect::<Vec<_>>(), due);
    }
}

#[test]
fn the_seal_stays_through_a_sale_undone_a_new_title_and_a_way_back_to_a_cart() {
    let mut market = shelf_of(&[(MAKER, 6, SEAL)]);
    let before = market.clone();
    for units in [2, 6] {
        let fills = market.quote_owned(0, BUYER, units);
        let liens = market.hold_owned(0, &fills).expect("goods on offer");
        market.restore_held(0, &fills, &liens);
        assert_eq!(market.lots, before.lots);
    }
    let fill = market.quote_owned(0, BUYER, 4)[0];
    assert!(market.replace_named_lot(0, fill, BUYER, cost(4), 0));
    assert_eq!(marks(&market), [(2, SEAL), (4, SEAL)]);
    let lots = market.withdraw_cargo(0, BUYER, 3);
    assert_eq!((lots.len(), lots[0].units, lots[0].mark), (1, 3, SEAL));
}

#[test]
fn a_quarter_joins_a_seal_only_with_its_like() {
    let other = Some(LotMark { name: 2, maker: 8 });
    let mut market = shelf_of(&[(MAKER, 3, SEAL), (MAKER, 4, None), (MAKER, 5, other)]);
    consign(&mut market, &[(MAKER, 1, None), (MAKER, 2, SEAL)]);
    market.lots.join_quarter(|_| false);
    assert_eq!(marks(&market), [(5, SEAL), (5, None), (5, other)]);
}

#[test]
fn a_save_keeps_the_seal_and_an_older_one_has_none() {
    let market = shelf_of(&[(MAKER, 3, SEAL), (HOME, 4, None)]);
    let bytes = saved(&market);
    assert_eq!(loaded(&bytes, 16).unwrap().lots, market.lots);
    assert!(loaded(&bytes, 15).is_err());
    let plain = shelf_of(&[(MAKER, 3, None)]);
    assert_eq!(loaded(&saved(&plain), 15).unwrap().lots, plain.lots);
}

#[test]
fn a_lost_name_leaves_no_seal() {
    let kept = Some(LotMark { name: 1, maker: 7 });
    let mut market = shelf_of(&[(MAKER, 3, SEAL), (HOME, 4, kept)]);
    assert!(market.pledge(0, MAKER, 2, 1));
    market.unseal(|name| name == 2);
    assert_eq!(marks(&market), [(3, None), (4, kept)]);
    assert_eq!(loaded(&saved(&market), 16).unwrap().lots, market.lots);
}
