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
    assert_eq!(market.version(), 14);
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
    assert_eq!(loaded.version(), 14);

    let stale = market.quote_shelf(0, buyer, 2, |lot| lot.agency.is_some());
    market.release_agency(0, custody.contract);
    assert!(!market.consume_owned(0, &stale));
    assert!(!market.has_agency_stock(0));
    assert_eq!(market.owned_units(0), 3);
    assert_eq!(market.version(), 14);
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

/// Ten units of one lot, three pledged for bill 1 and four for bill 2.
fn twice_pledged_lot() -> MarketStore {
    let mut market = MarketStore::new(1, 1, 1);
    let owner = Account::Merchant(0);
    market.price[0] = 10;
    assert!(market.consign_owned(0, owner, 10));
    assert!(market.pledge(0, owner, 3, 1));
    assert!(market.pledge(0, owner, 4, 2));
    market
}

fn pledged(market: &MarketStore) -> (i32, i32) {
    (market.pledged_units(1), market.pledged_units(2))
}

/// The review's case, on the lot book: whichever purchase is cancelled, its own units go back.
#[test]
fn each_open_purchase_keeps_the_liens_on_its_own_units() {
    for cancelled in [0, 1] {
        let mut market = twice_pledged_lot();
        let mut hold = |units| {
            let fills = market.quote_owned(0, Account::Facility(0), units);
            let liens = market.hold_owned(0, &fills).unwrap();
            (fills, liens)
        };
        // Three free units go first, then the older bill's.
        let mut held = vec![hold(4), hold(3)];
        assert_eq!(pledged(&market), (0, 3));
        let (fills, liens) = held.remove(cancelled);
        market.restore_held(0, &fills, &liens);
        assert_eq!(pledged(&market), [(1, 3), (2, 4)][cancelled]);
        assert!(!market.lots.has_unpaid_liens());

        let (fills, liens) = &held[0];
        market.sell_held_liens(liens);
        let claims = market
            .lots
            .claim_liens(0, fills[0].sequence, fills[0].units);
        assert_eq!(claims, [vec![(1, 2), (2, 1)], vec![(1, 1)]][cancelled]);
        assert!(!market.lots.has_unpaid_liens());
    }
}

#[test]
fn a_bill_closed_under_an_open_purchase_neither_claims_nor_takes_units_back() {
    let mut market = twice_pledged_lot();
    let fills = market.quote_owned(0, Account::Facility(0), 8);
    let liens = market.hold_owned(0, &fills).unwrap();
    market.release_pledge(1);
    let mut settled = market.clone();
    settled.sell_held_liens(&liens);
    let claims = settled.lots.claim_liens(0, fills[0].sequence, 8);
    assert_eq!(claims, [(2, 2)]);
    market.restore_held(0, &fills, &liens);
    assert_eq!(pledged(&market), (0, 4));
}

/// The pledges section is the one of versions 7 to 14 (the writer goes back to 8): a save with
/// pledges of before the lien loads whole.
#[test]
fn a_save_of_an_older_version_with_pledges_loads() {
    for version in 8..=14 {
        let market = twice_pledged_lot();
        let mut writer = DotNetWriter::new(Vec::new());
        market.lots.write(&mut writer, version);
        market.lots.write_reservations(&mut writer);
        market.lots.write_pledges(&mut writer);
        if version >= 14 {
            market.lots.write_sovereign_fills(&mut writer);
        }
        let bytes = writer.into_inner();
        let lots = LotBook::read(&mut DotNetReader::new(&bytes), 1, version).unwrap();
        let mut loaded = twice_pledged_lot();
        loaded.lots = lots;
        assert_eq!(pledged(&loaded), (3, 4), "version {version}");
        assert_eq!(loaded.owned_units(0), 10, "version {version}");
    }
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

/// The review's case: four units on offer of a lot with eight pledged and six reserved.
#[test]
fn a_held_purchase_of_reserved_pledged_units_goes_back_under_its_pledge() {
    let mut market = MarketStore::new(1, 1, 1);
    let owner = Account::Merchant(0);
    let buyer = Account::Facility(0);
    market.price[0] = 10;
    assert!(market.consign_owned(0, owner, 10));
    assert!(market.pledge(0, owner, 8, 1));
    let order = market.quote_owned(0, buyer, 6);
    market.lots.reserve_order(0, 0, 0, order);
    let before = market.clone();
    let fills = market.quote_owned(0, buyer, 4);
    let liens = market.hold_owned(0, &fills).unwrap();
    assert_eq!(market.pledged_units(1), 4);
    assert!(market.can_restore(&[(0, fills[0])], &liens));
    market.restore_held(0, &fills, &liens);
    assert_eq!(market, before);
}

#[test]
fn liens_go_back_only_on_the_bills_own_lots_within_their_units() {
    let owner = Account::Merchant(0);
    let custody = ShelfCustody {
        contract: 1,
        custodian: Account::Merchant(1),
    };
    let mut market = twice_pledged_lot();
    let agency = (owner, 4, None, None);
    assert!(market.consign_agency(0, agency, custody).is_some());
    assert!(market.consign_owned(0, Account::Merchant(2), 4));
    let bought = market.quote_owned(0, Account::Facility(0), 1);
    let lots: Vec<u64> = market.titled_lots().map(|(_, l)| l.sequence).collect();
    assert!(market.hold_owned(0, &bought).is_some());
    for (lot, units, fits) in [(0, 3, true), (0, 4, false), (1, 1, false), (2, 1, false)] {
        let lien = HeldLien {
            bill: 1,
            sequence: lots[lot],
            units,
        };
        assert_eq!(
            market.can_restore(&[(0, bought[0])], &[lien]),
            fits,
            "{lot}"
        );
    }
}

/// A trader abroad: its own lot there is paid in another currency, so no buyer sees it.
#[test]
fn a_buyers_own_foreign_lot_is_not_taken_off_what_is_on_offer() {
    let mut market = MarketStore::new(1, 1, 1);
    let (trader, local) = (Account::Merchant(0), Account::Merchant(1));
    market.price[0] = 10;
    assert!(market.consign_owned(0, trader, 7));
    assert!(market.consign_owned(0, local, 5));
    market.lots.reserve_for_foreign_settlement(0, trader);
    // On offer: the five local units.
    assert_eq!(market.lots.available_to(0, trader), 5);
    assert_eq!(market.lots.available_to_lean(0, trader), 5);
    assert_eq!(market.lots.available_to(0, local), 0);
}
