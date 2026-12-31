use super::super::{InventoryBasis, LotFill, ShelfCustody};
use super::*;
use crate::agents::receipts::ReceiptId;
use crate::world::Component;
use fes_core::io::DotNetReader;
use std::collections::BTreeMap;

const A: Account = Account::Group(0);
const B: Account = Account::Facility(1);
const HOUSE: Account = Account::Households(0);

fn market(price: i32) -> MarketStore {
    let mut market = MarketStore::new(1, 1, 1);
    market.price[0] = price;
    market
}

fn stocked(lots: &[(Account, i32)]) -> MarketStore {
    let mut market = market(10);
    deliver(&mut market, lots);
    market
}

fn deliver(market: &mut MarketStore, lots: &[(Account, i32)]) {
    for &(owner, units) in lots {
        assert!(market.consign_owned(0, owner, units));
    }
}

fn cost(book: i64, group: i64, tax: i128) -> InventoryBasis {
    let basis = InventoryBasis {
        group: Some((0, group)),
        ..InventoryBasis::FREE
    };
    InventoryBasis { book, ..basis }.with_tax(0, tax)
}

fn join(market: &mut MarketStore) {
    market.lots.join_quarter(|_| false);
}

/// Owner, units and arrival of every lot on the shelf.
fn shelf(market: &MarketStore) -> Vec<(Account, i32, u64)> {
    let lots = market.titled_lots();
    lots.map(|(_, lot)| (lot.owner, lot.units, lot.sequence))
        .collect()
}

fn sold(market: &MarketStore, units: i32) -> Vec<(Account, i32)> {
    let mut sold: Vec<(Account, i32)> = Vec::new();
    for fill in market.quote_owned(0, Account::Player(0), units) {
        match sold.last_mut() {
            Some(last) if last.0 == fill.owner => last.1 += fill.units,
            _ => sold.push((fill.owner, fill.units)),
        }
    }
    sold
}

fn bytes(market: &MarketStore) -> Vec<u8> {
    let mut w = DotNetWriter::new(Vec::new());
    market.write(&mut w);
    w.into_inner()
}

fn read(bytes: &[u8], version: i32) -> MarketStore {
    let mut market = MarketStore::new(1, 1, 1);
    market.read(&mut DotNetReader::new(bytes), version).unwrap();
    market
}

#[test]
fn deliveries_of_a_quarter_become_one_lot_with_their_whole_cost() {
    let mut market = market(10);
    for (units, basis) in [(3, cost(10, 11, 7)), (4, cost(9, 5, 1)), (1, cost(0, 0, 0))] {
        assert!(market.consign_owned_with_basis(0, A, units, basis));
    }
    join(&mut market);
    assert_eq!(shelf(&market), [(A, 8, 0)]);
    let (_, lot) = market.titled_lots().next().unwrap();
    assert_eq!(lot.basis, Some(cost(19, 16, 8)));
    assert_eq!(market.lots.physical_units(0), 8);
}

/// The mean by units: 78/7, 21/2 and 125/8 coins are rounded to the nearest, a half up.
#[test]
fn deliveries_at_different_prices_join_at_their_mean_price() {
    for (deliveries, price) in [
        ([(3, 10), (4, 12)], 11),
        ([(1, 10), (1, 11)], 11),
        ([(5, 13), (3, 20)], 16),
        ([(i32::MAX - 1, i32::MAX), (1, 1)], i32::MAX - 1),
    ] {
        let mut market = market(10);
        for (units, price) in deliveries {
            market.price[0] = price;
            assert!(market.consign_owned_with_basis(0, A, units, cost(9, 5, 1)));
        }
        join(&mut market);
        let lots: Vec<_> = market.titled_lots().map(|(_, lot)| lot).collect();
        let [lot] = lots[..] else {
            panic!("{deliveries:?}: {lots:?}");
        };
        let units: i32 = deliveries.iter().map(|delivery| delivery.0).sum();
        assert_eq!((lot.units, lot.intake_price), (units, price));
        assert_eq!((lot.sequence, lot.basis), (0, Some(cost(18, 10, 2))));
        let saved = bytes(&market);
        assert!(bytes(&read(&saved, market.version())) == saved);
    }
}

#[test]
fn the_deliveries_of_an_owner_sell_in_the_place_of_the_first() {
    let mut market = stocked(&[(A, 3), (B, 2), (A, 4), (B, 5), (A, 6)]);
    join(&mut market);
    assert_eq!(shelf(&market), [(A, 13, 0), (B, 7, 1)]);
    assert_eq!(sold(&market, 15), [(A, 13), (B, 2)]);
}

#[test]
fn between_quarters_the_order_of_arrival_stays() {
    let mut market = stocked(&[(A, 3), (B, 2)]);
    join(&mut market);
    market.lots.open_quarter();
    deliver(&mut market, &[(A, 4), (B, 1), (A, 5)]);
    join(&mut market);
    let lots = [(A, 3, 0), (B, 2, 1), (A, 9, 2), (B, 1, 3)];
    assert_eq!(shelf(&market), lots);
    assert_eq!(sold(&market, 15), [(A, 3), (B, 2), (A, 9), (B, 1)]);
}

#[test]
fn the_households_keep_their_priority() {
    let mut market = stocked(&[(A, 3), (HOUSE, 2), (A, 4), (HOUSE, 1)]);
    join(&mut market);
    assert_eq!(shelf(&market), [(A, 7, 0), (HOUSE, 3, 1)]);
    assert_eq!(sold(&market, 5), [(HOUSE, 3), (A, 2)]);
    market.lots.open_quarter();
    deliver(&mut market, &[(HOUSE, 6)]);
    join(&mut market);
    assert_eq!(sold(&market, 10), [(HOUSE, 9), (A, 1)]);
}

#[test]
fn lots_without_a_price_of_another_currency_or_kind_of_cost_stay_apart() {
    type Terms = (i32, Option<InventoryBasis>, Option<i32>);
    let group_only = InventoryBasis {
        group: Some((0, 1)),
        ..InventoryBasis::FREE
    };
    let other_group = InventoryBasis {
        group: Some((1, 1)),
        ..InventoryBasis::FREE
    };
    let (paid, tax_only) = (cost(1, 1, 1), InventoryBasis::tax_only(0, 1));
    let free = InventoryBasis::FREE;
    let pairs: [[Terms; 2]; 8] = [
        [(0, None, None), (11, None, None)],
        [(10, Some(paid), None), (10, Some(paid), Some(0))],
        [(10, Some(paid), Some(1)), (10, Some(paid), Some(0))],
        [(10, None, None), (10, Some(free), None)],
        [(10, Some(free), None), (10, Some(group_only), None)],
        [(10, Some(group_only), None), (10, Some(other_group), None)],
        [(10, Some(group_only), None), (10, Some(paid), None)],
        [
            (10, Some(tax_only), None),
            (10, Some(free.with_tax(0, 1)), None),
        ],
    ];
    for pair in pairs {
        let mut market = market(10);
        let [first, second] = pair;
        for (price, basis, currency) in [first, second, first, second] {
            assert!(market.lots.deposit(0, A, 1, price, basis, currency));
        }
        join(&mut market);
        assert_eq!(shelf(&market), [(A, 2, 0), (A, 2, 1)], "{pair:?}");
    }
}

/// Five deliveries of one owner of which `hold` holds the third: it keeps its entry and place, and
/// the others join past it.
#[track_caller]
fn assert_kept_apart(hold: impl FnOnce(&mut MarketStore), release: impl FnOnce(&mut MarketStore)) {
    let mut market = stocked(&[(A, 1), (A, 2), (A, 4), (A, 8), (A, 16)]);
    hold(&mut market);
    join(&mut market);
    assert_eq!(shelf(&market), [(A, 27, 0), (A, 4, 2)]);
    release(&mut market);
    let mut later = market.clone();
    join(&mut market);
    assert_eq!(shelf(&market), [(A, 31, 0)], "released within the quarter");
    later.lots.open_quarter();
    join(&mut later);
    assert_eq!(shelf(&later), [(A, 27, 0), (A, 4, 2)], "released after it");
}

fn third(market: &MarketStore) -> LotFill {
    market.titled_lots().nth(2).unwrap().1
}

#[test]
fn a_reserved_lot_stays_apart() {
    assert_kept_apart(
        |market| {
            let mut ordered = third(market);
            ordered.units = 1;
            market.lots.reserve_order(0, 0, 0, vec![ordered]);
        },
        |market| market.lots.reservations.clear(),
    );
}

#[test]
fn a_pledged_lot_stays_apart() {
    assert_kept_apart(
        |market| {
            assert!(market.pledge(0, A, 7, 7));
            // The first two lots are pledged as well: free them again.
            let pledged = market.lots.pledges.get_mut(&7).unwrap();
            pledged.fills.retain(|fill| fill.sequence == 2);
        },
        |market| market.release_pledge(7),
    );
}

#[test]
fn a_lot_in_custody_stays_apart() {
    let custody = ShelfCustody {
        contract: 1,
        custodian: B,
    };
    assert_kept_apart(
        |market| {
            market.lots.custody.insert(0, [(2, custody)].into());
        },
        |market| market.lots.custody.clear(),
    );
}

#[test]
fn a_lot_with_a_receipt_stays_apart() {
    assert_kept_apart(
        |market| {
            market.lots.receipts.insert(2, (ReceiptId(1), 0));
        },
        |market| market.lots.receipts.clear(),
    );
}

#[test]
fn an_estate_keeps_the_lots_its_batches_name() {
    let mut market = stocked(&[(A, 1), (A, 1), (B, 1), (B, 1)]);
    market.lots.join_quarter(|owner| owner == A);
    assert_eq!(shelf(&market), [(A, 1, 0), (A, 1, 1), (B, 2, 2)]);
}

#[test]
fn a_part_taken_from_a_joined_lot_goes_back_to_its_place() {
    let mut market = market(10);
    for (owner, units, basis) in [
        (A, 3, cost(10, 11, 7)),
        (B, 2, cost(3, 1, 1)),
        (A, 4, cost(9, 5, 1)),
    ] {
        assert!(market.consign_owned_with_basis(0, owner, units, basis));
    }
    for joined in [false, true] {
        if joined {
            join(&mut market);
            assert_eq!(shelf(&market), [(A, 7, 0), (B, 2, 1)]);
        }
        let before = market.clone();
        for units in 1..=9 {
            let bought = market.quote_owned(0, Account::Player(0), units);
            let liens = market.hold_owned(0, &bought).unwrap();
            market.restore_held(0, &bought, &liens);
            assert_eq!(market, before, "{units} units, joined: {joined}");
        }
    }
}

/// Units and the book, group and tax cost of each owner.
fn sums(market: &MarketStore) -> BTreeMap<Account, (i64, i64, i64, i128)> {
    let mut sums = BTreeMap::<_, (i64, i64, i64, i128)>::new();
    for (_, lot) in market.titled_lots() {
        let sum = sums.entry(lot.owner).or_default();
        sum.0 += i64::from(lot.units);
        if let Some(basis) = lot.basis {
            sum.1 += basis.book_cost().unwrap_or(0);
            sum.2 += basis.group.map_or(0, |(_, cost)| cost);
            sum.3 += basis.tax.map_or(0, |tax| tax.raw);
        }
    }
    sums
}

#[test]
fn units_and_costs_of_every_owner_are_equal_before_and_after_a_join() {
    let mut market = market(10);
    for step in 0..600_i64 {
        let owner = [A, B, HOUSE, Account::Merchant(3)][(step * step % 7 % 4) as usize];
        market.price[0] = 10 + (step % 3) as i32;
        let whole = cost(
            step * 7 % 101,
            step * 13 % 97,
            i128::from(step * 65_537 % 9_973),
        );
        let basis = match step % 5 {
            0 => None,
            1 => Some(InventoryBasis::tax_only(0, i128::from(step))),
            2 => Some(InventoryBasis { tax: None, ..whole }),
            _ => Some(whole),
        };
        let units = 1 + (step % 11) as i32;
        assert!(market.consign_owned_at(0, owner, units, basis, None));
        if step % 50 == 49 {
            let (before, lots) = (sums(&market), shelf(&market).len());
            join(&mut market);
            assert_eq!(sums(&market), before, "step {step}");
            assert!(shelf(&market).len() < lots, "step {step}");
            if step % 200 == 199 {
                market.lots.open_quarter();
            }
        }
    }
}

#[test]
fn a_save_keeps_the_quarter_and_reads_back_to_the_same_bytes() {
    let mut market = stocked(&[(A, 3), (B, 2)]);
    market.lots.open_quarter();
    deliver(&mut market, &[(A, 4), (B, 1), (A, 5)]);
    join(&mut market);
    let saved = bytes(&market);
    let mut loaded = read(&saved, market.version());
    assert_eq!(loaded, market);
    assert!(bytes(&loaded) == saved);
    for market in [&mut market, &mut loaded] {
        deliver(market, &[(A, 6)]);
        join(market);
        assert_eq!(shelf(market)[2], (A, 15, 2));
    }

    let mut late = saved.clone();
    let end = late.len() - 8;
    late[end..].copy_from_slice(&u64::MAX.to_le_bytes());
    let mut other = MarketStore::new(1, 1, 1);
    let refused = other.read(&mut DotNetReader::new(&late), market.version());
    assert!(refused.is_err(), "a quarter that begins after every lot");
}

#[test]
fn the_lots_of_an_older_save_stay_as_they_are() {
    let old = stocked(&[(A, 3), (B, 2), (A, 4)]);
    let mut saved = bytes(&old);
    saved.truncate(saved.len() - 8);
    let mut market = read(&saved, 14);
    join(&mut market);
    assert_eq!(shelf(&market), shelf(&old));
    deliver(&mut market, &[(A, 5), (B, 1), (A, 6)]);
    join(&mut market);
    let lots = [(A, 3, 0), (B, 2, 1), (A, 4, 2), (A, 11, 3), (B, 1, 4)];
    assert_eq!(shelf(&market), lots);
}
