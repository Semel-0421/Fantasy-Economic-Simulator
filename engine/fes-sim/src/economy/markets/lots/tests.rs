use super::*;
use crate::world::Component;

#[cfg(target_pointer_width = "64")]
#[test]
fn stored_lot_fits_the_pre_agency_layout() {
    assert!(size_of::<StoredLot>() <= 112);
}

fn reload_with_same_titles(market: &MarketStore) -> MarketStore {
    let mut writer = DotNetWriter::new(Vec::new());
    market.write(&mut writer);
    let mut loaded = MarketStore::new(1, 1, 1);
    loaded
        .read(
            &mut DotNetReader::new(&writer.into_inner()),
            market.version(),
        )
        .unwrap();
    assert_eq!(
        loaded.titled_lots().collect::<Vec<_>>(),
        market.titled_lots().collect::<Vec<_>>()
    );
    loaded
}

#[test]
fn custody_survives_partial_loss_and_reload_and_is_removed_with_stock() {
    let mut market = MarketStore::new(1, 1, 1);
    let seller = Account::Group(0);
    let buyer = Account::Merchant(1);
    let custody = ShelfCustody {
        contract: 1,
        custodian: buyer,
    };
    assert!(market.consign_owned(0, seller, 2));
    assert_eq!(
        market.consign_agency(0, (seller, 4, None, None), custody),
        Some(1)
    );
    assert_eq!(market.version(), 15);
    assert_eq!(market.owned_units(0), 2);

    let (_, losses) = market.spoil_with_owners(0, 3);
    assert_eq!(losses[1].agency, Some(custody));
    assert_eq!(losses[1].units, 2);

    let mut loaded = reload_with_same_titles(&market);
    assert_eq!(
        loaded.recall_agency(0, custody.contract, 2)[0].agency,
        Some(custody)
    );
    assert!(!loaded.has_agency_stock(0));
    assert_eq!(loaded.owned_units(0), 1);
    assert_eq!(loaded.version(), 15);

    let stale = market.quote_shelf(0, buyer, 2, |lot| lot.agency.is_some());
    market.release_agency(0, custody.contract);
    assert!(!market.consume_owned(0, &stale));
    assert!(!market.has_agency_stock(0));
    assert_eq!(market.owned_units(0), 3);
    assert_eq!(market.version(), 15);
}

#[test]
fn lot_basis_reconciles_through_spoilage_withdrawal_and_reload() {
    let mut market = MarketStore::new(1, 1, 1);
    let seller = Account::Group(0);
    let buyer = Account::Merchant(1);
    let basis = InventoryBasis {
        book: 101,
        group: Some((0, 61)),
        tax: None,
    };
    market.price[0] = 20;
    assert!(market.consign_owned_with_basis(0, seller, 10, basis));
    market.price[0] = 40;
    assert_eq!(market.collateral_value(0, seller, 10), 200);
    let stale = market.quote_owned(0, buyer, 6);
    let quote = market.quote_owned(0, buyer, 4);
    assert_eq!(quote[0].basis, Some(basis.allocate(4, 10)));
    assert!(market.consume_owned(0, &quote));
    assert!(!market.consume_owned(0, &stale));
    let (_, spoiled) = market.spoil_with_owners(0, 2);

    let mut writer = DotNetWriter::new(Vec::new());
    market.write(&mut writer);
    let mut loaded = MarketStore::new(1, 1, 1);
    loaded
        .read(
            &mut DotNetReader::new(&writer.into_inner()),
            market.version(),
        )
        .unwrap();
    let remainder = loaded.withdraw_owned_with_basis(0, seller, 4);
    assert_eq!(remainder[0].units, 4);
    let costs = [quote[0], spoiled[0], remainder[0]].map(|f| f.basis.unwrap());
    assert_eq!(costs.iter().map(|cost| cost.book).sum::<i64>(), 101);
    assert_eq!(
        costs.iter().map(|cost| cost.group.unwrap().1).sum::<i64>(),
        61
    );
    assert_eq!(loaded.owned_units(0), 0);
}

#[test]
fn holds_allocate_basis_from_physical_title_when_consumed() {
    let mut market = MarketStore::new(1, 1, 1);
    market.price[0] = 20;
    let seller = Account::Group(0);
    let basis = InventoryBasis {
        book: 101,
        group: None,
        tax: None,
    };
    assert!(market.consign_owned_with_basis(0, seller, 10, basis));
    let held = market.quote_owned(0, Account::Merchant(1), 3);
    market.lots.reserve_order(0, 0, 0, held);
    assert!(market.pledge(0, seller, 3, 1));
    assert_eq!(market.withdraw_owned(0, seller, 10), 4);
    let (_, reserved) = market.lots.release_order(0, 0, 3);
    assert!(market.consume_owned(0, &reserved));
    let pledged = market.consume_pledge_with_basis(1, 3).unwrap();
    assert_eq!(reserved[0].basis.unwrap().book, 30);
    assert_eq!(pledged[0].basis.unwrap().book, 31);
    assert_eq!(market.owned_units(0), 0);
}

#[test]
fn a_foreign_player_consignment_retains_its_book_currency_after_reload() {
    let mut market = MarketStore::new(1, 1, 1);
    let seller = Account::Player(1);
    let basis = InventoryBasis {
        book: 23,
        group: None,
        tax: None,
    };
    assert!(market.consign_owned_at(0, seller, 3, Some(basis), Some(0)));
    let mut stale = market.quote_owned(0, Account::Player(0), 1);
    stale[0].basis_currency = Some(1);
    assert!(!market.consume_owned(0, &stale));
    let mut bytes = DotNetWriter::new(Vec::new());
    market.write(&mut bytes);
    let mut loaded = MarketStore::new(1, 1, 1);
    loaded
        .read(
            &mut DotNetReader::new(&bytes.into_inner()),
            market.version(),
        )
        .unwrap();
    let first = loaded.withdraw_owned_with_basis(0, seller, 2);
    let (_, last) = loaded.spoil_with_owners(0, 1);
    assert_eq!(
        (first[0].basis_currency, last[0].basis_currency),
        (Some(0), Some(0))
    );
    assert_eq!(
        first[0].basis.unwrap().book + last[0].basis.unwrap().book,
        basis.book
    );
}

#[test]
fn legacy_title_does_not_inherit_collateral_value_as_cost() {
    let mut writer = DotNetWriter::new(Vec::new());
    writer.write_u64(1).unwrap(); // next sequence
    writer.write_u32(1).unwrap(); // populated cells
    writer.write_u32(0).unwrap(); // cell
    writer.write_u32(1).unwrap(); // lots
    writer.write_u64(0).unwrap(); // sequence
    writer.write_u8(3).unwrap(); // group owner
    writer.write_i32(0).unwrap(); // group ID
    writer.write_i32(5).unwrap(); // units
    writer.write_i32(20).unwrap(); // intake price
    writer.write_u32(0).unwrap(); // reservations
    writer.write_u32(0).unwrap(); // pledges
    let book = LotBook::read(&mut DotNetReader::new(&writer.into_inner()), 1, 7).unwrap();
    let quote = book.quote(0, Account::Player(0), 3);
    assert_eq!(quote[0].intake_price, 20);
    assert_eq!(quote[0].basis, None);
}

#[test]
fn one_reading_of_a_cell_matches_the_owner_filter_and_the_two_unit_sums() {
    let mut market = MarketStore::new(1, 1, 1);
    let (maker, group, trader) = (
        Account::Facility(0),
        Account::Group(0),
        Account::Merchant(1),
    );
    let custody = ShelfCustody {
        contract: 1,
        custodian: trader,
    };
    market.price[0] = 10;
    assert!(market.consign_owned(0, group, 2));
    assert!(market.consign_owned(0, maker, 3));
    assert!(market.consign_owned(0, trader, 5));
    assert!(market.consign_owned(0, group, 7));
    assert!(market
        .consign_agency(0, (group, 4, None, None), custody)
        .is_some());
    assert!(market.pledge(0, group, 1, 1));

    for owner in [maker, group, trader, Account::Merchant(9)] {
        let owned: Vec<_> = market
            .titled_lots()
            .filter(|(_, lot)| lot.owner == owner)
            .collect();
        let cells = owned.iter().map(|&(cell, _)| cell).chain([3]).collect();
        assert_eq!(market.lots_owned_by(owner, None).collect::<Vec<_>>(), owned);
        assert_eq!(
            market
                .lots_owned_by(owner, Some(&cells))
                .collect::<Vec<_>>(),
            owned
        );
        for excluded in [None, Some(trader)] {
            let eligible = |seller| Some(seller) != excluded;
            assert_eq!(
                market.buyable_units(0, owner, eligible),
                (
                    market.eligible_owned_units(0, owner, eligible),
                    market.owned_by(0, owner)
                )
            );
        }
    }
    assert_eq!(market.buyable_units(0, maker, |_| true), (14, 3));
    assert_eq!(market.buyable_units(3, maker, |_| true), (0, 0));
}

/// Eight of a lot's ten units sold and not yet paid for, three of the ten pledged for bill 1 and
/// four for bill 2.
fn sold_from_a_pledged_lot() -> (MarketStore, LotFill) {
    let mut market = MarketStore::new(1, 1, 1);
    let owner = Account::Merchant(0);
    market.price[0] = 10;
    assert!(market.consign_owned(0, owner, 10));
    assert!(market.pledge(0, owner, 3, 1));
    assert!(market.pledge(0, owner, 4, 2));
    let bought = market.quote_owned(0, Account::Facility(0), 8);
    assert!(market.consume_owned(0, &bought));
    (market, bought[0])
}

fn pledged(market: &MarketStore) -> (i32, i32) {
    (market.pledged_units(1), market.pledged_units(2))
}

#[test]
fn a_cancelled_purchase_goes_back_under_its_bills() {
    let (market, bought) = sold_from_a_pledged_lot();
    // Three free units go first, then the older bill's.
    assert_eq!(pledged(&market), (0, 2));
    assert!(market.lots.has_unpaid_liens());
    let mut writer = DotNetWriter::new(Vec::new());
    market.write(&mut writer);
    let mut loaded = MarketStore::new(1, 1, 1);
    let bytes = writer.into_inner();
    loaded
        .read(&mut DotNetReader::new(&bytes), market.version())
        .unwrap();
    assert_eq!(loaded, market);
    assert!(!loaded.can_restore(&[]), "a sale nobody pays for");
    assert!(loaded.can_restore(&[(0, bought)]));

    // Cancelled in two parts, the last sold unit first.
    loaded.lots.restore(0, bought.allocate(3)).unwrap();
    assert_eq!(pledged(&loaded), (1, 4));
    loaded.lots.restore(0, bought.allocate(5)).unwrap();
    assert_eq!(pledged(&loaded), (3, 4));
    assert!(!loaded.lots.has_unpaid_liens());
}

#[test]
fn each_sold_pledged_unit_is_claimed_once_when_it_is_paid() {
    let (mut market, bought) = sold_from_a_pledged_lot();
    let sequence = bought.sequence;
    assert_eq!(market.lots.claim_liens(0, sequence, 4), [(1, 3), (2, 1)]);
    assert_eq!(market.lots.claim_liens(0, sequence, 4), [(2, 1)]);
    assert!(!market.lots.has_unpaid_liens());
}

#[test]
fn a_reserved_pledged_unit_is_neither_on_offer_nor_collateral_for_a_forced_sale() {
    let mut market = MarketStore::new(1, 1, 1);
    let owner = Account::Merchant(0);
    let buyer = Account::Facility(0);
    market.price[0] = 10;
    assert!(market.consign_owned(0, owner, 10));
    assert!(market.pledge(0, owner, 8, 1));
    let order = market.quote_owned(0, buyer, 6);
    market.lots.reserve_order(0, 0, 0, order);
    assert_eq!(market.owned_units(0), 4);
    assert_eq!(market.pledged_on_offer(1), 4);
    assert_eq!(market.withdraw_owned(0, owner, 10), 0);
    assert!(!market.consume_pledge(1, 5));
    assert!(market.consume_pledge(1, 4));
    assert_eq!(market.pledged_units(1), 4);
    let loaded = reload_with_same_titles(&market);
    assert_eq!(loaded, market, "the overlap survives a save");
}
