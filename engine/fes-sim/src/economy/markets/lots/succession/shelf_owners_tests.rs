use super::*;
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use crate::agents::groups::KIND_PRIVATE_ENTERPRISE;
use crate::agents::{AgentTable, GroupTable};
use crate::economy::markets::InventoryBasis;
use crate::world::node_currency;

fn full_refresh(ctx: &SimContext) -> BTreeSet<(usize, Account)> {
    let nodes = ctx.services.get::<NodeTable>();
    let owners = OwnerCurrencies::new(&ctx.world, nodes);
    ctx.world
        .get::<MarketStore>()
        .foreign_sales_by_cell(nodes, &owners)
        .0
}

fn owner_lots(ctx: &SimContext, owner: Account) -> Vec<(usize, crate::economy::markets::LotFill)> {
    let cells = MarketStore::shelf_cells(ctx, owner);
    assert!(cells.is_some());
    let markets = ctx.world.get::<MarketStore>();
    markets.lots_owned_by(owner, cells.as_ref()).collect()
}

#[test]
fn a_retitled_refresh_reads_only_changed_cells_and_matches_the_full_refresh() {
    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let home = ctx.world.get::<MarketStore>().market_for_cell(0);
    let local = node_currency(nodes, home);
    let away = (0..nodes.count() as i32)
        .find(|&node| node_currency(nodes, node) != local)
        .unwrap();
    let groups = ctx.world.get_mut::<GroupTable>();
    let company = groups.add(KIND_PRIVATE_ENTERPRISE, away, -1, 0, false);
    let neighbour = groups.add(KIND_PRIVATE_ENTERPRISE, home, -1, 0, false);
    let moving = groups.add(KIND_PRIVATE_ENTERPRISE, home, -1, 0, false);
    let agents = ctx.world.get_mut::<AgentTable>();
    let row = agents.add(home, OWNER_NPC, 0, MODE_AUTOMATED, 0) as i32;
    let traveller = agents.add(away, OWNER_NPC, 0, MODE_AUTOMATED, 0) as i32;
    let (seller, recipient) = (Account::Group(company), Account::Merchant(row));
    let markets = ctx.world.get::<MarketStore>();
    let c: Vec<usize> = (0..markets.cell_count())
        .filter(|&cell| markets.market_for_cell(cell) == home)
        .take(4)
        .collect();
    assert_eq!(c.len(), 4);

    MarketStore::with_shelf_owners(ctx, |ctx| {
        let markets = ctx.world.get_mut::<MarketStore>();
        for &cell in &c {
            markets.price[cell] = 10;
        }
        for (cell, owner) in [
            (c[0], seller),
            (c[0], Account::Group(neighbour)),
            (c[1], Account::Group(moving)),
            (c[1], seller),
            (c[2], Account::Merchant(traveller)),
        ] {
            assert!(markets.consign_owned(cell, owner, 2));
        }
        assert!(MarketStore::retitled_sales(ctx, &BTreeSet::new()).is_none());
        MarketStore::refresh_sale_currencies(ctx);
        MarketStore::index_shelf_owners(ctx);

        // Changes the closing did not make: a foreign lot with no reserved sale, an emptied
        // owner, a group that moved abroad and a new group.
        let markets = ctx.world.get_mut::<MarketStore>();
        assert!(markets.consign_owned(c[3], Account::Merchant(traveller), 1));
        assert_eq!(
            markets.withdraw_owned(c[0], Account::Group(neighbour), 2),
            2
        );
        ctx.world.get_mut::<GroupTable>().node[moving as usize] = away;
        ctx.world
            .get_mut::<GroupTable>()
            .add(KIND_PRIVATE_ENTERPRISE, away, -1, 0, false);
        assert_ne!(
            ctx.world.get::<MarketStore>().lots.foreign_sales,
            full_refresh(ctx)
        );
        assert_eq!(
            owner_lots(ctx, Account::Merchant(traveller)).len(),
            2,
            "a lot added after indexing is found at its cell's end"
        );

        MarketStore::index_shelf_owners(ctx);
        let cells = MarketStore::shelf_cells(ctx, seller);
        assert_eq!(cells, Some(BTreeSet::from([c[0], c[1]])));
        let (read, _, _) = MarketStore::retitled_sales(ctx, cells.as_ref().unwrap()).unwrap();
        assert_eq!(read, BTreeSet::from([c[0], c[1], c[3]]));
        ctx.world.get_mut::<MarketStore>().transfer_company_stock(
            company,
            row,
            None,
            cells.as_ref(),
        );
        MarketStore::refresh_retitled_sale_currencies(ctx, seller, recipient, cells);

        assert_eq!(
            ctx.world.get::<MarketStore>().lots.foreign_sales,
            full_refresh(ctx)
        );
        assert!(owner_lots(ctx, seller).is_empty());
        assert_eq!(owner_lots(ctx, recipient).len(), 2);
        assert!(ctx.services.try_get::<ShelfOwners>().is_some());
    });
    assert!(ctx.services.try_get::<ShelfOwners>().is_none());
}

#[test]
fn a_shelf_diff_names_added_removed_and_changed_cells() {
    let shelf = |cells: Vec<(usize, (usize, u64))>| Refreshed {
        cells,
        currencies: Currencies(Default::default()),
    };
    let before = shelf(vec![(0, (1, 4)), (2, (2, 7)), (5, (1, 9))]);
    let after = shelf(vec![(0, (1, 4)), (2, (2, 8)), (3, (1, 10))]);
    let mut changed = BTreeSet::new();
    before.changed_cells(&after, &mut changed);
    assert_eq!(changed, BTreeSet::from([2, 3, 5]));
}

/// The shelf cells of each merchant, company and facility, read from every lot.
fn trader_cells(market: &MarketStore) -> BTreeMap<Account, BTreeSet<usize>> {
    let mut cells = BTreeMap::<_, BTreeSet<_>>::new();
    for (cell, lot) in market.titled_lots() {
        if !matches!(lot.owner, Account::Households(_)) {
            cells.entry(lot.owner).or_default().insert(cell);
        }
    }
    cells
}

#[test]
fn the_trader_shelves_follow_every_change_of_the_lots() {
    let mut market = MarketStore::new(1, 4, 1);
    let (row, firm, maker) = (
        Account::Merchant(0),
        Account::Group(0),
        Account::Facility(0),
    );
    let check = |market: &MarketStore, step: &str| {
        assert_eq!(market.lots.traders.cells, trader_cells(market), "{step}");
    };
    let house = Account::Households(0);
    for (cell, owner) in [
        (0, row),
        (1, row),
        (3, firm),
        (2, maker),
        (0, row),
        (3, house),
    ] {
        assert!(market.consign_owned(cell, owner, 4));
    }
    check(&market, "consigned");
    let fills = market.quote_owned(0, firm, 8);
    assert!(market.lots.remove(0, &fills[..1]).is_some());
    check(&market, "one of two lots gone");
    assert!(market.lots.remove(0, &fills[1..]).is_some());
    check(&market, "both lots gone");
    for &fill in &fills {
        assert!(market.lots.restore(0, fill).is_some());
    }
    check(&market, "both lots back");
    market.transfer_lot_title(row, firm, None, Some(&BTreeSet::from([0, 2])));
    check(&market, "retitled in named cells");
    market.transfer_lot_title(maker, row, None, None);
    market.transfer_lot_title(firm, maker, None, None);
    check(&market, "retitled everywhere");
    let sequence = market.lots_owned_by(row, None).next().unwrap().1.sequence;
    market.lots.move_lot(1, sequence, 1, (row, firm, None));
    market.lots.move_lot(1, sequence, 3, (row, firm, None));
    check(&market, "moved in two parts");
    assert_eq!(market.lots.traders.cells.len(), 3);
    for owner in [row, firm, maker, house, Account::Facility(9)] {
        let held = market.titled_lots().any(|(_, lot)| lot.owner == owner);
        assert_eq!(market.has_title(owner), held, "{owner:?}");
    }
}

#[test]
fn a_handover_reaches_every_lot_of_the_facility_and_no_other() {
    let (maker, other) = (Account::Facility(0), Account::Facility(1));
    let paid = InventoryBasis {
        book: 9,
        group: Some((2, 7)),
        tax: None,
    };
    let mut market = MarketStore::new(1, 4, 1);
    for (cell, owner) in [(0, maker), (0, other), (2, maker), (3, other), (2, maker)] {
        assert!(market.consign_owned_with_basis(cell, owner, 4, paid.with_tax(2, 5)));
    }
    let mut walked = market.clone();
    walked.for_each_basis(|holder, _, basis| {
        if holder == maker {
            *basis = basis.handed_over();
        }
    });
    assert_ne!(walked, market);
    market.hand_over(maker);
    assert_eq!(market, walked);
}
