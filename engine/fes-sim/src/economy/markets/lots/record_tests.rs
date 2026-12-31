//! The mark of goods bought where they were on order, on the lots of a shelf.
use super::super::MarketStore;
use super::*;
use crate::agents::cargo::CargoLot;
use crate::world::Component;

const PLAYER: Account = Account::Player(0);
const MAKER: Account = Account::Facility(0);

fn consign(market: &mut MarketStore, owner: Account, lots: &[(i32, bool)]) {
    for &(units, on_order) in lots {
        let basis = InventoryBasis {
            book: i64::from(units) * 5,
            ..InventoryBasis::FREE
        };
        let lot = CargoLot::in_currency(units, Some(basis), Some(0));
        assert!(market.consign_cargo(0, owner, lot.bought_on_order(on_order)));
    }
}

fn shelf_of(owner: Account, lots: &[(i32, bool)]) -> MarketStore {
    let mut market = MarketStore::new(1, 1, 1);
    market.price[0] = 10;
    consign(&mut market, owner, lots);
    market
}

/// Units and mark of every lot on the shelf.
fn marks(market: &MarketStore) -> Vec<(i32, bool)> {
    let lots = market.titled_lots();
    lots.map(|(_, lot)| (lot.units, lot.on_order)).collect()
}

fn taken_back(market: &mut MarketStore, units: i32) -> Vec<(i32, bool)> {
    let lots = market.withdraw_cargo(0, PLAYER, units).into_iter();
    lots.map(|lot| (lot.units, lot.on_order)).collect()
}

fn saved(market: &MarketStore) -> Vec<u8> {
    let mut w = DotNetWriter::new(Vec::new());
    market.write(&mut w);
    w.into_inner()
}

fn loaded(bytes: &[u8]) -> Result<MarketStore, IoError> {
    let mut market = MarketStore::new(1, 1, 1);
    let version = market.version();
    market
        .read(&mut DotNetReader::new(bytes), version)
        .map(|()| market)
}

#[test]
fn a_shelf_gives_the_mark_back_with_the_goods() {
    let mut market = shelf_of(PLAYER, &[(3, true), (4, false), (2, true)]);
    assert_eq!(marks(&market), [(3, true), (4, false), (2, true)]);
    // The earliest arrival is sold first and taken back first, marked or not.
    let sold = market.quote_owned(0, MAKER, 2);
    assert!(market.consume_owned(0, &sold));
    assert_eq!(taken_back(&mut market, 3), [(1, true), (2, false)]);
    assert_eq!(taken_back(&mut market, 9), [(2, false), (2, true)]);
}

#[test]
fn a_quarter_joins_marked_goods_only_with_marked_ones() {
    let mut market = shelf_of(PLAYER, &[(3, true), (4, false)]);
    let join = |market: &mut MarketStore| market.lots.join_quarter(|_| false);
    join(&mut market);
    assert_eq!(marks(&market), [(3, true), (4, false)]);
    consign(&mut market, PLAYER, &[(2, true), (1, false), (5, true)]);
    join(&mut market);
    assert_eq!(marks(&market), [(10, true), (5, false)]);
    let again = loaded(&saved(&market)).expect("two lots of a quarter");
    assert_eq!(marks(&again), marks(&market));
}

#[test]
fn a_sale_that_is_undone_leaves_the_mark() {
    for (sold, on_order) in [(2, true), (3, true), (2, false), (3, false)] {
        let mut market = shelf_of(PLAYER, &[(3, on_order)]);
        let before = market.clone();
        let fills = market.quote_owned(0, MAKER, sold);
        let liens = market.hold_owned(0, &fills).expect("goods on offer");
        market.restore_held(0, &fills, &liens);
        assert_eq!(market.lots, before.lots, "{sold} sold, {on_order}");
    }
}

#[test]
fn only_the_player_has_marked_goods_on_a_shelf() {
    for owner in [MAKER, Account::Group(0), Account::Merchant(0)] {
        assert_eq!(marks(&shelf_of(owner, &[(3, true)])), [(3, false)]);
        let market = shelf_of(PLAYER, &[(3, true)]);
        let mut lot = market.lots.cells[&0].entries[0];
        lot.pass_to(owner);
        assert_eq!((lot.owner, lot.on_order), (owner, false));
    }
}

#[test]
fn a_save_keeps_the_mark_and_refuses_every_other_bit() {
    let [marked, plain] = [true, false].map(|on| shelf_of(PLAYER, &[(3, on)]));
    let (bytes, plain) = (saved(&marked), saved(&plain));
    let places = 0..bytes.len();
    let at: Vec<_> = places.filter(|&i| bytes[i] != plain[i]).collect();
    let &[at] = &at[..] else {
        panic!("one byte holds the mark: {at:?}");
    };
    assert_eq!((bytes[at], plain[at]), (0x84, 4));
    assert_eq!(loaded(&bytes).unwrap().lots, marked.lots);
    for kind in 0..=u8::MAX {
        let mut other = bytes.clone();
        other[at] = kind;
        let known = kind == 0x84 || kind <= 7;
        assert_eq!(loaded(&other).is_ok(), known, "{kind:#x}");
    }
}
