use super::aggregate::Scope;
use super::{Account, GoodsRecord, Record, Sector, TransferKind};
use crate::agents::{FacilityTable, GroupTable, HouseholdSpendingSystem, PurseState};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::{HouseholdCash, MarketStore, PricingSystem};
use crate::world::NodeTable;
use crate::{SimContext, TurnPipeline};
use fes_core::{Fx, QualityGrade};
use std::collections::BTreeMap;
use std::sync::Arc;

#[test]
fn funded_market_purchase_releases_only_external_cost() {
    use crate::economy::markets::InventoryBasis;
    use crate::economy::settlement::{settle_market_purchase, take_purchase};

    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get::<MarketStore>();
    let good = ctx
        .services
        .database
        .try_get_good("grain", QualityGrade::Mid)
        .unwrap()
        .0;
    let (node, cell) = (0..nodes.count())
        .find_map(|node| markets.try_find_cell(node, good).map(|cell| (node, cell)))
        .unwrap();
    let continent = nodes.continent[node];
    let groups = ctx.world.get_mut::<GroupTable>();
    let group = groups.add_wholesaler(node as i32);
    let outside = groups.add_wholesaler(node as i32);
    groups.cash[group as usize] = 100;
    groups.cash[outside as usize] = 100;
    let seller = Account::Facility(0);
    ctx.world.get_mut::<FacilityTable>().group[0] = group;
    let market = ctx.world.get_mut::<MarketStore>();
    let old_stock = market.quote_owned(cell, Account::Group(-1), market.owned_units(cell));
    assert!(market.consume_owned(cell, &old_stock));
    assert!(market.consign_owned_with_basis(
        cell,
        seller,
        10,
        InventoryBasis {
            book: 100,
            group: Some((group, 60)),
        }
    ));
    for buyer in [Account::Group(group), Account::Group(outside)] {
        let market = ctx.world.get_mut::<MarketStore>();
        let lot = take_purchase(market, cell, buyer, 4)[0];
        assert_eq!(lot.owner, seller);
        settle_market_purchase(
            &mut ctx.world,
            cell,
            GoodsRecord {
                seller,
                buyer,
                good,
                qty: 4,
                value: 40,
                turn: 0,
            },
            lot,
        );
    }
    let journal = &ctx.world.journal;
    let [entry] = journal.external_inventory_costs() else {
        panic!("only the external sale releases cost")
    };
    assert_eq!(
        journal.goods()[entry.goods_index].buyer,
        Account::Group(outside)
    );
    let mut notes = super::inventory::InventoryNotes::new();
    super::inventory::close_notes(&mut notes, 0, &[], journal);
    let row = notes[&0][&group][0];
    assert_eq!(
        (
            row.continent,
            row.evidenced_sale_units,
            row.evidenced_cost_of_sales
        ),
        (continent, 4, 24)
    );
}

#[test]
fn retail_sale_releases_consolidated_cost_and_archives_the_remaining_stock() {
    use crate::economy::markets::InventoryBasis;

    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let (node, cell) = prepare_retail_grain_market(ctx);
    let nodes = ctx.services.get::<NodeTable>();
    let currency = nodes.continent[node as usize];
    let group = ctx.world.get_mut::<GroupTable>().add_wholesaler(node);
    let seller = Account::Group(group);
    fund_household_and_list_grain(ctx, node, cell, seller);
    let markets = ctx.world.get_mut::<MarketStore>();
    assert_eq!(markets.withdraw_owned(cell, seller, 10), 10);
    markets.price[cell] = 15;
    assert!(markets.consign_owned_with_basis(
        cell,
        seller,
        10,
        InventoryBasis {
            book: 100,
            group: Some((group, 60))
        }
    ));
    let mut retail = TurnPipeline::new(vec![
        Box::new(PricingSystem::default()),
        Box::new(HouseholdSpendingSystem),
    ]);
    retail.advance(ctx).unwrap();
    let [entry] = ctx.world.journal.external_inventory_costs() else {
        panic!("one cost entry expected")
    };
    assert_eq!(ctx.world.journal.goods()[entry.goods_index].value, 60);
    assert_eq!(
        entry.basis,
        Some(InventoryBasis {
            book: 40,
            group: Some((group, 24))
        })
    );
    for _ in 1..WEEKS_PER_QUARTER {
        retail.advance(ctx).unwrap();
    }
    let closing = ctx
        .world
        .journal_archive
        .read_period(WEEKS_PER_QUARTER - 1)
        .unwrap()
        .unwrap();
    let position = closing
        .closing_inventory
        .into_iter()
        .find(|&(g, c, _)| (g, c) == (group, currency))
        .unwrap()
        .2;
    assert_eq!(
        (
            position.known_units,
            position.unknown_units,
            position.group_cost
        ),
        (6, 0, 36)
    );
    assert_eq!(position.legal_cost - position.group_cost, 24);
    assert_eq!(closing.journal.external_inventory_costs().len(), 1);
    let turn = WEEKS_PER_QUARTER - 1;
    let expected_note = ctx.world.inventory_notes[&turn][&group][0];
    assert_eq!(
        (
            expected_note.inventory.group_cost,
            expected_note.evidenced_cost_of_sales
        ),
        (36, 24)
    );
    let db = (*ctx.services.database).clone();
    let map = (*ctx.services.map).clone();
    let restored = crate::Simulation::load(db, map, &sim.save()).unwrap();
    assert_eq!(
        restored.world().inventory_notes[&turn][&group][0],
        expected_note
    );
}

fn prepare_retail_grain_market(ctx: &mut SimContext) -> (i32, usize) {
    let db = Arc::make_mut(&mut ctx.services.database);
    db.config.market_decay_permille = 0;
    db.config.luxury_tax = Fx::ZERO;
    db.config.level_demand_weight.fill(Fx::ZERO);
    let good = db.try_get_good("grain", QualityGrade::Mid).unwrap().0;
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get::<MarketStore>();
    let (node, cell) = (0..nodes.count())
        .find_map(|n| {
            (ctx.world.household_account_node(n as i32) == n as i32
                && ctx.is_due(nodes.level_of(n as i32)))
            .then(|| markets.try_find_cell(n, good))
            .flatten()
            .map(|cell| (n as i32, cell))
        })
        .unwrap();
    (node, cell)
}

#[test]
fn player_consignment_persists_and_later_receipt_matches_cash_and_title() {
    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let (node, cell, good, continent, acquisition_currency) = prepare_consignment_market(ctx);
    let seller = Account::Player(continent);
    let balance = |ctx: &SimContext| {
        ctx.world.get::<crate::agents::player::PlayerState>().coins[continent as usize]
    };
    let opening = balance(ctx);
    #[cfg(feature = "scenario")]
    let mut statement = crate::scenario::statement::StatementLedger::start(ctx);
    consign_grain_lots(ctx, node, cell, seller, acquisition_currency);
    assert_eq!(balance(ctx), opening);
    let mut retail = TurnPipeline::new(vec![
        Box::new(PricingSystem::default()),
        Box::new(HouseholdSpendingSystem),
    ]);
    retail.advance(ctx).unwrap();
    let receipts = consignment_receipts(ctx);
    assert_consignment_receipts(&receipts, node, good, continent);
    assert_eq!(balance(ctx), opening + 40);
    let expected_costs = assert_player_sale_costs(ctx, acquisition_currency);
    #[cfg(feature = "scenario")]
    {
        statement.record(ctx, &receipts);
        assert!(statement.view(ctx).revenue > 0);
        assert_eq!(statement.view(ctx).revenue, statement.view(ctx).net_profit);
    }
    assert_eq!(ctx.world.get::<MarketStore>().owned_by(cell, seller), 6);
    let services = &ctx.services;
    let mut loaded = crate::Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .expect("load player-owned market lots");
    assert_eq!(
        crate::views::consignments(loaded.context()),
        crate::views::consignments(sim.context())
    );
    assert_eq!(balance(loaded.context()), opening + 40);
    assert_eq!(loaded.world().journal.player_sale_costs(), &expected_costs);
    for _ in 1..WEEKS_PER_QUARTER {
        retail.advance(loaded.context_mut()).unwrap();
    }
    assert!(loaded.world().journal.player_sale_costs().is_empty());
    let services = &loaded.context().services;
    let resumed = crate::Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &loaded.save(),
    )
    .unwrap();
    assert_archived_consignment(&resumed, &sim, &expected_costs, cell);
}

fn assert_archived_consignment(
    resumed: &crate::Simulation,
    sim: &crate::Simulation,
    expected_costs: &BTreeMap<usize, Vec<super::PlayerSaleCost>>,
    cell: usize,
) {
    let period = resumed
        .world()
        .journal_archive
        .read_period(WEEKS_PER_QUARTER - 1)
        .unwrap()
        .unwrap();
    assert_eq!(period.journal.player_sale_costs(), expected_costs);
    assert_eq!(period.journal.goods(), sim.world().journal.goods());
    assert_eq!(period.journal.records(), sim.world().journal.records());
    let lots = resumed
        .world()
        .get::<MarketStore>()
        .quote_owned(cell, Account::Genesis, 6);
    assert_eq!(lots.iter().map(|lot| lot.units).sum::<i32>(), 6);
    assert_eq!(
        lots.iter()
            .filter_map(|lot| lot.basis)
            .map(|basis| basis.book)
            .sum::<i64>()
            + 13,
        23
    );
}

fn prepare_consignment_market(ctx: &mut SimContext) -> (i32, usize, i32, i32, i32) {
    let db = Arc::make_mut(&mut ctx.services.database);
    db.config.market_decay_permille = 0;
    db.config.luxury_tax = Fx::ZERO;
    db.config.level_demand_weight.fill(Fx::ZERO);
    let good = db.try_get_good("grain", QualityGrade::Mid).unwrap().0;
    let markets = ctx.world.get::<MarketStore>();
    let nodes = ctx.services.get::<NodeTable>();
    let (node, cell) = (0..nodes.count())
        .find_map(|node| {
            (ctx.world.household_account_node(node as i32) == node as i32
                && ctx.is_due(nodes.level_of(node as i32)))
            .then(|| markets.try_find_cell(node, good))
            .flatten()
            .map(|cell| (node as i32, cell))
        })
        .expect("a due household grain market");
    let continent = nodes.continent[node as usize];
    let acquisition_currency = nodes
        .continent
        .iter()
        .copied()
        .find(|&id| id != continent)
        .unwrap();
    (node, cell, good, continent, acquisition_currency)
}

fn consign_grain_lots(
    ctx: &mut SimContext,
    node: i32,
    cell: usize,
    seller: Account,
    acquisition_currency: i32,
) {
    use crate::economy::markets::InventoryBasis;
    fund_household_and_list_grain(ctx, node, cell, seller);
    let market = ctx.world.get_mut::<MarketStore>();
    assert_eq!(market.withdraw_owned(cell, seller, 10), 10);
    assert!(market.consign_owned_at(
        cell,
        seller,
        1,
        Some(InventoryBasis {
            book: 7,
            group: None
        }),
        None
    ));
    assert!(market.consign_owned_at(
        cell,
        seller,
        5,
        Some(InventoryBasis {
            book: 23,
            group: None
        }),
        Some(acquisition_currency)
    ));
    assert!(market.consign_owned(cell, seller, 4));
}

fn consignment_receipts(ctx: &SimContext) -> Vec<crate::SimEventRecord> {
    ctx.events
        .turn_log()
        .iter()
        .filter_map(|event| match crate::SimEventRecord::of(event.as_ref()) {
            crate::SimEventRecord::PlayerConsignmentSettled(receipt) => {
                Some(crate::SimEventRecord::PlayerConsignmentSettled(receipt))
            }
            _ => None,
        })
        .collect()
}

fn assert_consignment_receipts(
    receipts: &[crate::SimEventRecord],
    node: i32,
    good: i32,
    continent: i32,
) {
    let expected = super::PlayerConsignmentSettled {
        market: node,
        good,
        filled: 4,
        proceeds: 40,
        operator_fee: 0,
        continent,
        turn: 0,
    };
    assert_eq!(
        receipts,
        [
            crate::SimEventRecord::PlayerConsignmentSettled(super::PlayerConsignmentSettled {
                filled: 1,
                proceeds: 10,
                ..expected
            }),
            crate::SimEventRecord::PlayerConsignmentSettled(super::PlayerConsignmentSettled {
                filled: 3,
                proceeds: 30,
                ..expected
            }),
        ]
    );
}

fn assert_player_sale_costs(
    ctx: &SimContext,
    acquisition_currency: i32,
) -> BTreeMap<usize, Vec<super::PlayerSaleCost>> {
    use super::PlayerSaleCost;
    let expected_costs = BTreeMap::from([
        (
            0,
            vec![PlayerSaleCost {
                units: 1,
                valuation: None,
            }],
        ),
        (
            1,
            vec![PlayerSaleCost {
                units: 3,
                valuation: Some((acquisition_currency, 13)),
            }],
        ),
    ]);
    assert_eq!(ctx.world.journal.player_sale_costs(), &expected_costs);
    assert_eq!(
        (
            ctx.world
                .journal
                .goods()
                .iter()
                .map(|sale| sale.qty)
                .sum::<i64>(),
            ctx.world
                .journal
                .goods()
                .iter()
                .map(|sale| sale.value)
                .sum::<i64>()
        ),
        (4, 40)
    );
    expected_costs
}

#[test]
fn household_grain_purchase_reconciles_at_week_and_quarter_close() {
    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let db = Arc::make_mut(&mut ctx.services.database);
    db.config.market_decay_permille = 0;
    db.config.luxury_tax = Fx::ZERO;
    db.config.level_demand_weight.fill(Fx::ZERO);
    let grain = db.try_get_good("grain", QualityGrade::Mid).unwrap().0;
    let markets = ctx.world.get::<MarketStore>();
    let nodes = ctx.services.get::<NodeTable>();
    let (facility, node, cell) = ctx
        .world
        .get::<FacilityTable>()
        .node
        .iter()
        .enumerate()
        .find_map(|(id, &node)| {
            (ctx.world.household_account_node(node) == node && ctx.is_due(nodes.level_of(node)))
                .then(|| markets.try_find_cell(node as usize, grain))
                .flatten()
                .map(|cell| (id, node, cell))
        })
        .expect("a facility in a due grain market");
    let scope = Scope::Continent(nodes.continent[node as usize]);
    let category = markets.good_category[grain as usize];
    let seller = Account::Facility(facility as i32);
    let buyer = Account::Households(node);
    let opening_cash = ctx.world.get::<FacilityTable>().cash[facility];
    fund_household_and_list_grain(ctx, node, cell, seller);

    let mut retail = TurnPipeline::new(vec![
        Box::new(PricingSystem::default()),
        Box::new(HouseholdSpendingSystem),
    ]);
    retail.advance(ctx).unwrap();
    let markets = ctx.world.get::<MarketStore>();
    assert_eq!(markets.owned_by(cell, seller), 6);
    assert_eq!(markets.owned_by(cell, buyer), 0);
    let consumed = i64::from(10 - markets.lots.physical_units(cell));
    let spent = 100 - ctx.world.get::<HouseholdCash>().cash[node as usize];
    assert_eq!((consumed, spent), (4, 40));
    assert_eq!(
        ctx.world.get::<FacilityTable>().cash[facility] - opening_cash,
        spent
    );
    assert!(ctx.world.get::<PurseState>().float.iter().all(|&v| v == 0));
    assert_weekly_journal(ctx, buyer, seller, grain, consumed, spent);
    let deliveries = BTreeMap::from([((node, node, grain), consumed)]);
    assert_eq!(ctx.world.price_evidence.current.deliveries, deliveries);

    for _ in 1..WEEKS_PER_QUARTER {
        retail.advance(ctx).unwrap();
    }
    let closed = ctx.world.price_evidence.quarters.back().unwrap();
    assert_eq!(closed.weeks, WEEKS_PER_QUARTER as u32);
    assert_eq!(closed.deliveries, deliveries);
    let flows = &ctx.world.stats_history.quarters.back().unwrap().by_scope[&scope];
    assert_eq!(
        flows.goods,
        BTreeMap::from([((category, Sector::S11, Sector::S14), spent)])
    );
    assert_eq!(
        flows.cash,
        BTreeMap::from([((Sector::S14, Sector::S11, TransferKind::Purchase), spent)])
    );
}

fn fund_household_and_list_grain(ctx: &mut SimContext, node: i32, cell: usize, seller: Account) {
    let cash = ctx.world.get_mut::<HouseholdCash>();
    cash.cash[node as usize] = 100;
    // Isolate one funded order at the boundary between household demand and retail clearing.
    cash.pending_units[cell] = 4;
    let markets = ctx.world.get_mut::<MarketStore>();
    for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
        markets.withdraw_owned(cell, lot.owner, lot.units);
    }
    markets.price[cell] = 10;
    markets.demand[cell] = 4;
    ctx.world.journal.clear();
    assert!(ctx
        .world
        .get_mut::<MarketStore>()
        .consign_owned(cell, seller, 10));
    assert_eq!(ctx.world.get::<MarketStore>().lots.physical_units(cell), 10);
    assert!(ctx.world.journal.goods().is_empty());
    assert!(ctx.world.journal.records().is_empty());
}

fn assert_weekly_journal(
    ctx: &SimContext,
    buyer: Account,
    seller: Account,
    grain: i32,
    consumed: i64,
    spent: i64,
) {
    assert_eq!(
        ctx.world.journal.records(),
        &[Record {
            payer: buyer,
            payee: seller,
            amount: spent,
            kind: TransferKind::Purchase,
            turn: 0
        }]
    );
    assert_eq!(
        ctx.world.journal.goods(),
        &[GoodsRecord {
            seller,
            buyer,
            good: grain,
            qty: consumed,
            value: spent,
            turn: 0
        }]
    );
}
