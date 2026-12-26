use super::*;
use crate::agents::contracts::tests::before_late_weeks;
use crate::agents::groups::{KIND_PRIVATE_ENTERPRISE, KIND_TRADING_COMPANY, KIND_WHOLESALER};
use crate::agents::intermediation::arrears::claim_tests::close_week;
use crate::agents::{AgentTable, GroupTable};
use crate::economy::settlement::accrue_storage;
use crate::economy::{clear_market_order, quote_market_order, MarketOrder};
use crate::SimClock;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

fn gain() -> ExpectedProfit {
    use super::super::expected_profit::{expected_profit, ProfitForecast};
    use super::super::tax::TaxAmount;

    expected_profit(
        ProfitForecast {
            revenue: TaxAmount::from_coins(1),
            ..ProfitForecast::default()
        },
        0,
        ExpectedProfit::ZERO,
    )
}

fn fixture(mode: i32) -> Simulation {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.lod_mode = mode;
    db.config.market_storage_permille_per_week = 7;
    for good in &mut db.goods {
        good.traits.spoil_permille = 50 * i32::from(good.stage == fes_data::defs::GoodStage::Raw);
    }
    db.config.market_commission_permille = 0;
    db.config.cart_max_weight = 1_000_000;
    db.config.cart_max_size = 1_000_000;
    SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap()
}

fn load(sim: &Simulation, save: &[u8]) -> Result<Simulation, SimError> {
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    Simulation::load(db, map, save)
}

fn reload(sim: &Simulation) -> Simulation {
    load(sim, &sim.save()).unwrap()
}

fn set_market(ctx: &mut SimContext, cell: usize, week: i32, price: i32) {
    ctx.world.get_mut::<SimClock>().turn = week;
    ctx.world.get_mut::<MarketStore>().price[cell] = price;
}

fn agent_row(ctx: &mut SimContext, custodian: Account, node: i32) -> i32 {
    let Account::Group(group) = custodian else {
        unreachable!()
    };
    let agents = ctx.world.get_mut::<AgentTable>();
    let row = agents.add(node, crate::agents::facilities::OWNER_NPC, 0, 0, 0);
    agents.group[row] = group;
    row as i32
}

fn posted(world: &WorldState, payer: Account, payee: Account, kind: TransferKind) -> i64 {
    world
        .journal
        .records()
        .iter()
        .filter(|row| row.payer == payer && row.payee == payee && row.kind == kind)
        .map(|row| row.amount)
        .sum()
}

#[test]
fn expiry_returns_only_the_part_of_the_load_that_reached_the_shelf() {
    let mut sim = fixture(1);
    let ctx = sim.context_mut();
    let market = ctx.world.get::<MarketStore>();
    let cell = 0;
    let destination = market.market_for_cell(cell);
    let good = market.cell_good[cell];
    let groups = ctx.world.get_mut::<GroupTable>();
    let consignor = Account::Group(groups.add(KIND_PRIVATE_ENTERPRISE, destination, -1, 0, false));
    let custodian = Account::Group(groups.add(KIND_TRADING_COMPANY, destination, -1, 100, false));
    let agent_row = agent_row(ctx, custodian, destination);
    set_market(ctx, cell, 0, 12);
    let id = sign(
        ctx,
        ShelfAgreement {
            consignor,
            custodian,
            agent_row,
            destination,
            good,
            units: 10,
            eta: 2,
            weeks: 12,
            unit_floor: 10,
            minimum_units: 0,
            minimum_revenue: 0,
            commission_permille: 100,
            penalty_permille: 200,
            waive_penalty: false,
        },
        gain(),
        gain(),
    )
    .unwrap();
    set_market(ctx, cell, 10, 12);
    let lot = ctx
        .world
        .get_mut::<MarketStore>()
        .consign_agency(
            cell,
            (consignor, 4, None, None),
            ShelfCustody {
                contract: id,
                custodian,
            },
        )
        .unwrap();
    let table = ctx.world.get_mut::<ContractTable>();
    let terms = table.intermediation.agencies.get_mut(&id).unwrap();
    terms.lot = lot;
    terms.loading = LoadingState::Loaded;
    table.agency_shelf.get_mut(&id).unwrap().arrived = Some(10);

    set_market(ctx, cell, 11, 12);
    finish_week(ctx);
    let table = ctx.world.get::<ContractTable>();
    assert_eq!(table.agency_shelf[&id].returned, 4);
}

#[derive(Clone, Copy)]
struct ShelfCase {
    cell: usize,
    id: i32,
    operator: Account,
    consignor: Account,
    custodian: Account,
    buyer: Account,
    order: MarketOrder,
}

fn open_shelf(sim: &mut Simulation) -> ShelfCase {
    let ctx = sim.context_mut();
    let markets = ctx.world.get::<MarketStore>();
    let cell = (0..markets.cell_good.len())
        .find(|&cell| markets.owned_units(cell) == 0)
        .expect("a market cell with no opening consignment");
    let destination = markets.market_for_cell(cell);
    let good = markets.cell_good[cell];
    let groups = ctx.world.get_mut::<GroupTable>();
    let operator = (0..groups.count())
        .find(|&id| groups.kind[id] == KIND_WHOLESALER && groups.node[id] == destination)
        .map(|id| id as i32)
        .unwrap_or_else(|| groups.add_wholesaler(destination));
    let operator = Account::Group(operator);
    let consignor = Account::Group(groups.add(KIND_PRIVATE_ENTERPRISE, destination, -1, 0, false));
    let custodian = Account::Group(groups.add(KIND_TRADING_COMPANY, destination, -1, 100, false));
    let buyer = Account::Group(groups.add(KIND_PRIVATE_ENTERPRISE, destination, -1, 1_000, false));
    let agreement = ShelfAgreement {
        consignor,
        custodian,
        agent_row: agent_row(ctx, custodian, destination),
        destination,
        good,
        units: 80,
        eta: 2,
        weeks: 10,
        unit_floor: 10,
        minimum_units: 0,
        minimum_revenue: 700,
        commission_permille: 100,
        penalty_permille: 200,
        waive_penalty: false,
    };
    let order = MarketOrder {
        buyer,
        cell,
        units: 40,
        limit: 12,
    };

    set_market(ctx, cell, 0, 9);
    assert!(sign(ctx, agreement, gain(), gain()).is_err());
    set_market(ctx, cell, 0, 12);
    assert!(sign(ctx, agreement, ExpectedProfit::ZERO, gain()).is_err());
    let id = sign(ctx, agreement, gain(), gain()).unwrap();
    assert_eq!(consignor.spendable(&ctx.world), Some(0));
    assert_eq!(custodian.spendable(&ctx.world), Some(100));
    ShelfCase {
        cell,
        id,
        operator,
        consignor,
        custodian,
        buyer,
        order,
    }
}

fn place_and_quote_at_floor(ctx: &mut SimContext, case: &ShelfCase) {
    let ShelfCase {
        cell,
        id,
        consignor,
        order,
        ..
    } = *case;
    set_market(ctx, cell, 1, 9);
    observe_week(ctx);
    set_market(ctx, cell, 2, 12);
    assert!(place_shelf(ctx, id, 80, None, None));
    assert!(!place_shelf(ctx, id, 80, None, None));
    assert!(ctx
        .world
        .get_mut::<MarketStore>()
        .consign_owned(cell, consignor, 20));
    accrue_storage(ctx).unwrap();
    let order_at_floor = quote_market_order(ctx, order).unwrap();
    assert_eq!(order_at_floor.fills[0].agency.unwrap().contract, id);
    assert_eq!(order_at_floor.storage, 6);
}

fn exclude_weeks_below_floor(ctx: &mut SimContext, case: &ShelfCase) {
    let ShelfCase {
        cell, id, order, ..
    } = *case;
    for week in 3..=5 {
        set_market(ctx, cell, week, 9);
        observe_week(ctx);
        observe_week(ctx);
        let below_floor = quote_market_order(ctx, order).unwrap();
        assert_eq!(below_floor.unfilled, 20);
        assert!(below_floor.fills.iter().all(|lot| lot.agency.is_none()));
    }
    let terms = &ctx.world.get::<ContractTable>().intermediation.agencies[&id];
    assert_eq!(terms.excluded_weeks, [3, 4, 5]);
    assert_eq!(adjusted_minima(terms), (0, 490));
}

fn assert_lots_survive_reload(sim: &Simulation, case: &ShelfCase) -> Simulation {
    let market = sim.context().world.get::<MarketStore>();
    let before: Vec<_> = market
        .titled_lots()
        .filter(|(at, _)| *at == case.cell)
        .collect();
    let mut reloaded = reload(sim);
    let market = reloaded.context_mut().world.get::<MarketStore>();
    assert_eq!(
        market
            .titled_lots()
            .filter(|(at, _)| *at == case.cell)
            .collect::<Vec<_>>(),
        before
    );
    assert_eq!(market.storage_owed(case.cell, case.consignor), 1);
    reloaded
}

fn assert_sale_postings(ctx: &mut SimContext, case: &ShelfCase) {
    let ShelfCase {
        cell,
        operator,
        consignor,
        custodian,
        buyer,
        order,
        ..
    } = *case;
    set_market(ctx, cell, 6, 12);
    let sale = clear_market_order(ctx, order).unwrap();
    assert_eq!((sale.gross, sale.storage, sale.buyer_debit), (480, 6, 480));
    assert_eq!(sale.fills[0].agency.unwrap().custodian, custodian);
    assert_eq!(
        ctx.world.get::<MarketStore>().storage_owed(cell, consignor),
        1
    );
    assert_eq!(
        posted(&ctx.world, buyer, consignor, TransferKind::Purchase),
        480
    );
    assert_eq!(
        posted(&ctx.world, consignor, operator, TransferKind::StorageFee),
        6
    );
    assert_eq!(
        posted(
            &ctx.world,
            custodian,
            consignor,
            TransferKind::StorageReimbursement
        ),
        6
    );
    assert_eq!(
        posted(
            &ctx.world,
            consignor,
            custodian,
            TransferKind::AgencyCommission
        ),
        48
    );
}

fn recall_and_spoil(ctx: &mut SimContext, case: &ShelfCase) {
    let ShelfCase {
        cell,
        id,
        consignor,
        custodian,
        ..
    } = *case;
    assert!(recall(ctx, id, custodian, 20).is_empty());
    let recalled = recall(ctx, id, consignor, 20);
    assert_eq!(recalled.iter().map(|lot| lot.units).sum::<i32>(), 20);
    assert_eq!(recalled[0].owner, consignor);
    let spoiled = ctx
        .world
        .get_mut::<MarketStore>()
        .spoil_with_owners(cell, 2)
        .1;
    assert_eq!(
        spoiled
            .iter()
            .filter(|lot| lot.agency.is_some())
            .map(|lot| lot.units)
            .sum::<i32>(),
        1
    );
    for lot in spoiled {
        note_spoilage(&mut ctx.world, lot);
    }
}

fn assert_sales_survive_reload(ctx: &SimContext, id: i32, early_recall: bool) {
    let contracts = ctx.world.get::<ContractTable>();
    let terms = &contracts.intermediation.agencies[&id];
    assert_eq!(terms.excluded_weeks, [3, 4, 5]);
    assert_eq!(terms.sales.len(), 1);
    assert_eq!(
        (
            terms.sales[0].units,
            terms.sales[0].gross,
            terms.sales[0].commission
        ),
        (40, 480, 48)
    );
    assert_eq!(contracts.agency_shelf[&id].storage_withheld, 6);
    assert_eq!(contracts.agency_shelf[&id].reimbursement_paid, 6);
    assert_eq!(
        adjusted_minima(terms),
        (0, if early_recall { 367 } else { 490 })
    );
    assert_eq!(terms.unit_floor, 10);
}

fn assert_closing_settlement(ctx: &mut SimContext, case: &ShelfCase, early_recall: bool) {
    let ShelfCase {
        cell,
        id,
        consignor,
        custodian,
        ..
    } = *case;
    set_market(ctx, cell, 9, 12);
    finish_week(ctx);
    finish_week(ctx);
    let contracts = ctx.world.get::<ContractTable>();
    let terms = &contracts.intermediation.agencies[&id];
    let penalty = if early_recall { 0 } else { 2 };
    assert_eq!(terms.penalty, penalty);
    assert_eq!(terms.closed_turn, Some(9));
    assert_eq!(terms.penalty_balance, 0);
    let returned = contracts.agency_shelf[&id].returned;
    assert_eq!(
        40 + terms.recalls + terms.losses.iter().map(|loss| loss.units).sum::<i32>() + returned,
        80
    );
    let market = ctx.world.get::<MarketStore>();
    assert!(market
        .titled_lots()
        .filter(|(at, _)| *at == cell)
        .all(|(_, lot)| lot.agency.is_none()));
    assert_eq!(
        market.owned_by(cell, consignor),
        returned + if early_recall { 19 } else { 20 }
    );
    assert_eq!(
        posted(
            &ctx.world,
            custodian,
            consignor,
            TransferKind::AgencyPenalty
        ),
        penalty
    );
    assert_eq!(consignor.spendable(&ctx.world), Some(432 + penalty));
    assert_eq!(custodian.spendable(&ctx.world), Some(142 - penalty));
}

fn exercise_shelf(mode: i32, early_recall: bool) {
    let mut sim = fixture(mode);
    let case = open_shelf(&mut sim);
    place_and_quote_at_floor(sim.context_mut(), &case);
    exclude_weeks_below_floor(sim.context_mut(), &case);

    let mut sim = assert_lots_survive_reload(&sim, &case);
    let ctx = sim.context_mut();
    assert_sale_postings(ctx, &case);
    if early_recall {
        recall_and_spoil(ctx, &case);
    }
    let mut sim = reload(&sim);
    let ctx = sim.context_mut();
    assert_sales_survive_reload(ctx, case.id, early_recall);
    assert_closing_settlement(ctx, &case, early_recall);

    set_market(ctx, case.cell, 10, 12);
    accrue_storage(ctx).unwrap();
    assert_eq!(
        ctx.world
            .get::<MarketStore>()
            .storage_owed(case.cell, case.consignor),
        if early_recall { 4 } else { 6 }
    );
}

#[test]
fn detailed_shelf_restores_and_pays_the_worked_case_penalty() {
    exercise_shelf(1, false);
}

#[test]
fn aggregate_shelf_restores_and_pays_the_worked_case_penalty() {
    exercise_shelf(2, false);
}

#[test]
fn recall_and_spoilage_are_distinct_in_both_modes() {
    for mode in [1, 2] {
        exercise_shelf(mode, true);
    }
}

#[test]
fn only_cash_settled_carrier_loss_reduces_both_minima() {
    let mut sim = fixture(2);
    let ctx = sim.context_mut();
    let market = ctx.world.get::<MarketStore>();
    let cell = 0;
    let destination = market.market_for_cell(cell);
    let good = market.cell_good[cell];
    let groups = ctx.world.get_mut::<GroupTable>();
    let consignor = Account::Group(groups.add(KIND_PRIVATE_ENTERPRISE, destination, -1, 0, false));
    let custodian = Account::Group(groups.add(KIND_TRADING_COMPANY, destination, -1, 100, false));
    let agreement = ShelfAgreement {
        consignor,
        custodian,
        agent_row: agent_row(ctx, custodian, destination),
        destination,
        good,
        units: 80,
        eta: 2,
        weeks: 10,
        unit_floor: 10,
        minimum_units: 40,
        minimum_revenue: 700,
        commission_permille: 100,
        penalty_permille: 200,
        waive_penalty: false,
    };
    set_market(ctx, cell, 0, 12);
    let cash = sign(ctx, agreement, gain(), gain()).unwrap();
    let in_kind = sign(ctx, agreement, gain(), gain()).unwrap();
    assert!(record_cash_settled_units(&mut ctx.world, cash, 8));
    set_market(ctx, cell, 2, 12);
    assert!(place_shelf(ctx, cash, 72, None, None));
    assert!(place_shelf(ctx, in_kind, 80, None, None));
    for week in 3..=5 {
        set_market(ctx, cell, week, 9);
        observe_week(ctx);
    }
    let sim = reload(&sim);
    let terms = &sim
        .context()
        .world
        .get::<ContractTable>()
        .intermediation
        .agencies;
    assert_eq!(adjusted_minima(&terms[&cash]), (36, 441));
    assert_eq!(adjusted_minima(&terms[&in_kind]), (40, 490));
    assert_eq!(terms[&cash].unit_floor, terms[&in_kind].unit_floor);
}

#[test]
fn agency_lot_buy_saves_and_loads() {
    let mut sim = fixture(1);
    let case = open_shelf(&mut sim);
    let ctx = sim.context_mut();
    set_market(ctx, case.cell, 2, 12);
    assert!(place_shelf(ctx, case.id, 80, None, None));
    let markets = ctx.world.get::<MarketStore>();
    let (node, good) = (
        markets.market_for_cell(case.cell),
        markets.cell_good[case.cell],
    );
    let player = ctx.world.get_mut::<crate::agents::PlayerState>();
    player.node = node;
    player.coins.fill(1_000);
    sim.open_week().unwrap().unwrap();
    let stock = |sim: &Simulation| {
        let board = crate::views::trade_board(sim, good, false).unwrap();
        let position = crate::preview::position(sim.context(), None).stock;
        assert!(position.contains(&(good, board.stock)));
        assert!(board.buy_max <= board.stock);
        board.stock
    };
    assert_eq!(stock(&sim), 80);
    // Below the agreed floor the lot is not for sale.
    set_market(sim.context_mut(), case.cell, 2, 9);
    assert_eq!(stock(&sim), 0);
    set_market(sim.context_mut(), case.cell, 2, 12);
    let buy = crate::PlayerCommand::BuyGoods {
        good,
        quantity: 2,
        pay_from_deposit: false,
    };
    let bought = sim.apply_now(buy, None).unwrap().result.unwrap().unwrap();
    let source = |sim: &Simulation| {
        let receipt = sim.world().get::<ReceiptBook>().get(bought).unwrap();
        receipt.fills[0].source.unwrap().agency.unwrap().contract
    };
    assert_eq!(source(&sim), case.id);
    let mut loaded = reload(&sim);
    assert_eq!(source(&loaded), case.id);
    assert_wrong_custody_is_refused(&sim, bought);
    sim.step().unwrap();
    loaded.step().unwrap();
    assert_eq!(sim.world_hash(), loaded.world_hash());
    let terms = &sim.world().get::<ContractTable>().intermediation.agencies[&case.id];
    assert_eq!(terms.sales[0].units, 2);
}

/// The lots of an open purchase pass the same contract checks as the lots still on the shelf.
fn assert_wrong_custody_is_refused(sim: &Simulation, bought: crate::agents::receipts::ReceiptId) {
    let breaks: [fn(&mut LotFill); 3] = [
        |lot| lot.agency.as_mut().unwrap().contract += 1,
        |lot| lot.agency.as_mut().unwrap().custodian = lot.owner,
        |lot| lot.sequence -= 1,
    ];
    for apply in breaks {
        let mut broken = reload(sim);
        let book = broken.context_mut().world.get_mut::<ReceiptBook>();
        let mut receipt = book.get(bought).unwrap().clone();
        apply(receipt.fills[0].source.as_mut().unwrap());
        apply(&mut receipt.escrow.as_mut().unwrap().quote.fills[0]);
        book.replace_for_tests(receipt);
        let services = &broken.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        let refused = Simulation::load(db, map, &broken.save()).err();
        let Some(SimError::Invalid(text)) = refused else {
            panic!("loaded, or failed otherwise: {refused:?}");
        };
        assert_eq!(text, "Invalid agency purchase in the save.");
    }
}

/// An open week at a shelf with a consigned lot and 20 units of the consignor's own behind it,
/// the custodian abroad and almost without cash, storage owed on both lots.
fn agency_window() -> (Simulation, ShelfCase, i32) {
    let mut sim = fixture(1);
    let case = open_shelf(&mut sim);
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<crate::world::NodeTable>();
    let here = case.consignor.node(&ctx.world);
    let abroad = (0..nodes.count() as i32)
        .find(|&n| nodes.continent[n as usize] != nodes.continent[here as usize])
        .expect("a second currency");
    let Account::Group(custodian) = case.custodian else {
        unreachable!()
    };
    let groups = ctx.world.get_mut::<GroupTable>();
    groups.node[custodian as usize] = abroad;
    groups.cash[custodian as usize] = 3;
    set_market(ctx, case.cell, 2, 12);
    assert!(place_shelf(ctx, case.id, 80, None, None));
    let markets = ctx.world.get_mut::<MarketStore>();
    assert!(markets.consign_owned(case.cell, case.consignor, 20));
    for _ in 0..4 {
        accrue_storage(ctx).unwrap();
    }
    let markets = ctx.world.get::<MarketStore>();
    let (node, good) = (
        markets.market_for_cell(case.cell),
        markets.cell_good[case.cell],
    );
    let player = ctx.world.get_mut::<crate::agents::PlayerState>();
    player.node = node;
    player.coins.fill(10_000);
    sim.open_week().unwrap().unwrap();
    (sim, case, good)
}

/// Buys each quantity, cancels the ones not kept after a save and a load, and settles.
fn settled_window(quantities: &[i32], kept: &[usize]) -> (Simulation, ShelfCase) {
    let (mut sim, case, good) = agency_window();
    let buy = |quantity| crate::PlayerCommand::BuyGoods {
        good,
        quantity,
        pay_from_deposit: false,
    };
    let bought: Vec<_> = quantities
        .iter()
        .map(|&units| sim.apply_now(buy(units), None).unwrap())
        .map(|outcome| outcome.result.unwrap().unwrap())
        .collect();
    let mut sim = reload(&sim);
    for (at, &receipt) in bought.iter().enumerate() {
        if !kept.contains(&at) {
            let cancel = crate::PlayerCommand::CancelPurchase { receipt };
            sim.apply_now(cancel, None).unwrap().result.unwrap();
        }
    }
    let ctx = sim.context_mut();
    crate::agents::receipts::settle_open(ctx);
    // The ids of the surviving receipts differ between the runs.
    ctx.world
        .get_mut::<crate::agents::cargo::CargoTable>()
        .clear_receipts();
    (sim, case)
}

fn assert_same_but_receipts(a: &Simulation, b: &Simulation) {
    let sections = |sim: &Simulation| sim.world().sections_except(&["agents.receipts"]);
    for (a, b) in sections(a).into_iter().zip(sections(b)) {
        assert!(a == b, "section {} differs", a.key);
    }
}

#[test]
fn agency_contract_untouched_by_cancel() {
    let (cancelled, case) = settled_window(&[30, 40], &[1]);
    let (only, _) = settled_window(&[40], &[0]);
    let contracts = only.world().get::<ContractTable>();
    let shelf = &contracts.agency_shelf[&case.id];
    assert!(shelf.storage_withheld > 0);
    assert!((1..shelf.reimbursement_due).contains(&shelf.reimbursement_paid));
    let sales = &contracts.intermediation.agencies[&case.id].sales;
    assert_eq!(sales.iter().map(|sale| sale.units).sum::<i32>(), 40);
    let journal = only.world().journal.records();
    assert!(journal.iter().any(|r| r.kind == TransferKind::FxFee));
    assert_same_but_receipts(&cancelled, &only);
}

#[test]
fn different_storage_keys_same_seller() {
    // 80 consigned units lie before the consignor's own 20. A surviving purchase settles the lots
    // it took, whatever was cancelled before it: (bought, kept, consigned and own units sold).
    for (bought, kept, sold) in [
        ([90, 5], 0, (80, 10)),
        ([90, 5], 1, (0, 5)),
        ([5, 90], 0, (5, 0)),
        ([5, 90], 1, (75, 15)),
    ] {
        let (sim, case) = settled_window(&bought, &[kept]);
        let left = |consigned| -> i32 {
            let lots = sim.world().get::<MarketStore>().titled_lots();
            lots.filter(|(at, lot)| *at == case.cell && lot.agency.is_some() == consigned)
                .map(|(_, lot)| lot.units)
                .sum()
        };
        assert_eq!((left(true), left(false)), (80 - sold.0, 20 - sold.1));
        let contracts = sim.world().get::<ContractTable>();
        let sales = &contracts.intermediation.agencies[&case.id].sales;
        assert_eq!(sales.iter().map(|sale| sale.units).sum::<i32>(), sold.0);
        let withheld = contracts.agency_shelf[&case.id].storage_withheld;
        assert_eq!(withheld > 0, sold.0 > 0);
        if kept == 0 {
            let (only, _) = settled_window(&bought[..1], &[0]);
            assert_same_but_receipts(&sim, &only);
        }
    }
    let (untouched, _) = settled_window(&[90, 5], &[]);
    let (idle, _) = settled_window(&[], &[]);
    assert_same_but_receipts(&untouched, &idle);
}

#[test]
fn a_sovereign_owner_cannot_sign_an_agency_as_consignor_or_custodian() {
    let mut sim = fixture(1);
    let ctx = sim.context_mut();
    let cell = 0;
    let market = ctx.world.get::<MarketStore>();
    let destination = market.market_for_cell(cell);
    let good = market.cell_good[cell];
    let groups = ctx.world.get_mut::<GroupTable>();
    let ordinary = Account::Group(groups.add(KIND_TRADING_COMPANY, destination, -1, 100, false));
    let agent_row = agent_row(ctx, ordinary, destination);
    set_market(ctx, cell, 0, 12);
    let agreement = |consignor, custodian| ShelfAgreement {
        consignor,
        custodian,
        agent_row,
        destination,
        good,
        units: 10,
        eta: 2,
        weeks: 12,
        unit_floor: 10,
        minimum_units: 0,
        minimum_revenue: 0,
        commission_permille: 100,
        penalty_permille: 200,
        waive_penalty: false,
    };
    for sovereign in [Account::Noble(0), Account::BankReserve(0)] {
        assert!(sign(ctx, agreement(sovereign, ordinary), gain(), gain()).is_err());
        assert!(sign(ctx, agreement(ordinary, sovereign), gain(), gain()).is_err());
    }
}

#[test]
fn a_contract_with_a_sovereign_party_is_refused_on_load_while_its_lots_travel() {
    let mut base = fixture(1);
    let case = open_shelf(&mut base);
    assert_eq!(base.world().get::<MarketStore>().owned_units(case.cell), 0);
    let currency = base.world().get::<ContractTable>().intermediation.agencies[&case.id].currency;
    let nodes = base.context().services.get::<NodeTable>();
    let noble = (0..)
        .map(Account::Noble)
        .find(|&owner| lot_owner_currency(base.world(), nodes, owner) == Some(currency))
        .expect("a noble paid in the contract's currency");
    let nation = Account::BankReserve(currency);
    let breaks: [fn(&mut AgencyTerms, Account); 2] = [
        |terms, party| terms.consignor = party,
        |terms, party| terms.custodian = party,
    ];
    for party in [noble, nation] {
        for apply in breaks {
            let mut broken = reload(&base);
            let contracts = broken.context_mut().world.get_mut::<ContractTable>();
            apply(
                contracts.intermediation.agencies.get_mut(&case.id).unwrap(),
                party,
            );
            let services = &broken.context().services;
            let (db, map) = ((*services.database).clone(), (*services.map).clone());
            let refused = Simulation::load(db, map, &broken.save()).err();
            let Some(SimError::Invalid(text)) = refused else {
                panic!("loaded, or failed otherwise: {refused:?}");
            };
            assert_eq!(text, "Invalid agency shelf custody in the save.");
        }
    }
}

#[test]
fn an_agency_lot_spoils_beside_a_free_and_a_pledged_lot() {
    use crate::agents::orders::DemandForecast;
    use crate::economy::PricingSystem;
    use crate::System;

    let mut sim = fixture(1);
    let case = open_shelf(&mut sim);
    let ctx = sim.context_mut();
    let markets = ctx.world.get_mut::<MarketStore>();
    let good = markets.cell_good[case.cell] as usize;
    markets.good_base_demand.fill(0);
    let goods = &mut std::sync::Arc::make_mut(&mut ctx.services.database).goods;
    goods[good].traits.spoil_permille = 250;
    set_market(ctx, case.cell, 2, 12);
    assert!(place_shelf(ctx, case.id, 80, None, None));
    let markets = ctx.world.get_mut::<MarketStore>();
    let free = Account::Facility(0);
    let pledged = Account::Merchant(0);
    assert!(markets.consign_owned(case.cell, free, 80));
    assert!(markets.consign_owned(case.cell, pledged, 40));
    assert!(markets.pledge(case.cell, pledged, 20, u64::MAX));
    let before = (
        markets.shelf_units(case.cell),
        markets.owned_units(case.cell),
    );
    PricingSystem::default().execute(ctx).unwrap();
    let markets = ctx.world.get::<MarketStore>();
    let after = (
        markets.shelf_units(case.cell),
        markets.owned_units(case.cell),
    );
    assert_eq!((before.0, before.0 - after.0), (200, 50));
    assert_eq!(markets.owned_by(case.cell, free), 60);
    let fall = i64::from(before.1 - after.1);
    let spoiled = &ctx.world.get::<DemandForecast>().spoiled;
    assert_eq!(spoiled[case.cell], fall);
    let terms = &ctx.world.get::<ContractTable>().intermediation.agencies[&case.id];
    let noted: i32 = terms.losses.iter().map(|loss| loss.units).sum();
    assert_eq!(noted, 20);
}

/// The shelf of the worked case after a sale of 40 units.
fn sold_shelf() -> (Simulation, ShelfCase) {
    let mut sim = fixture(1);
    let case = open_shelf(&mut sim);
    let ctx = sim.context_mut();
    place_and_quote_at_floor(ctx, &case);
    exclude_weeks_below_floor(ctx, &case);
    set_market(ctx, case.cell, 6, 12);
    clear_market_order(ctx, case.order).unwrap();
    (sim, case)
}

/// Debts as (debtor, creditor, kind, week, coins).
fn debts(sim: &Simulation) -> Vec<(Account, Account, DebtKind, i32, i64)> {
    let table = sim.context().world.get::<ContractTable>();
    let debts = table.intermediation.debts.iter();
    let debts = debts.map(|d| (d.debtor, d.creditor, d.kind, d.accrual_turn, d.outstanding));
    debts.collect()
}

fn commission(case: &ShelfCase, week: i32, coins: i64) -> (Account, Account, DebtKind, i32, i64) {
    let kind = DebtKind::Commission;
    (case.consignor, case.custodian, kind, week, coins)
}

fn group_of(account: Account) -> usize {
    let Account::Group(group) = account else {
        unreachable!()
    };
    group as usize
}

/// The consignor takes coins in; what the agent holds after the week's collection.
fn consignor_earns(sim: &mut Simulation, case: &ShelfCase, coins: i64) -> i64 {
    let ctx = sim.context_mut();
    ctx.world.get_mut::<GroupTable>().cash[group_of(case.consignor)] += coins;
    close_week(ctx, fes_core::Fx::from_permille(50));
    case.custodian.spendable(&ctx.world).unwrap()
}

fn open_week(sim: &mut Simulation, week: i32) {
    let ctx = sim.context_mut();
    ctx.world.get_mut::<SimClock>().turn = week;
    let config = &ctx.services.database.config;
    crate::agents::intermediation::interest::grow_late_debts(&mut ctx.world, config);
}

/// A sale of 10,000 whose commission of 1,000 the consignor cannot pay.
fn sale_without_coins(ctx: &mut SimContext, case: &ShelfCase) {
    ctx.world.get_mut::<GroupTable>().cash[group_of(case.consignor)] = 0;
    let terms = &ctx.world.get::<ContractTable>().intermediation.agencies[&case.id];
    let sale = ShelfSale {
        custody: ShelfCustody {
            contract: case.id,
            custodian: case.custodian,
        },
        currency: terms.currency,
        units: 1,
        gross: 10_000,
        storage: 0,
    };
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    settle_sale(&mut ctx.world, &ctx.services, &mut budget, sale);
    budget.put_back(&mut ctx.world);
    // The unit never lay on the shelf.
    let state = &mut ctx.world.get_mut::<ContractTable>().intermediation;
    state.agencies.get_mut(&case.id).unwrap().original_units += 1;
}

#[test]
fn an_unpaid_commission_is_paid_later_with_its_interest() {
    let (mut sim, case) = sold_shelf();
    assert_eq!(debts(&sim), []);
    sale_without_coins(sim.context_mut(), &case);
    assert_eq!(debts(&sim), [commission(&case, 6, 1_000)]);
    let agent = consignor_earns(&mut sim, &case, 0);
    open_week(&mut sim, 7);
    assert_eq!(debts(&sim), [commission(&case, 6, 1_001)]);

    let mut sim = reload(&sim);
    assert_eq!(consignor_earns(&mut sim, &case, 600), agent + 600);
    assert_eq!(debts(&sim), [commission(&case, 6, 401)]);
    open_week(&mut sim, 8);
    let owed = debts(&sim)[0].4;
    let paid = posted_in(&mut sim, &case, |sim, case| {
        assert_eq!(consignor_earns(sim, case, 5_000), agent + 600 + owed);
    });
    assert_eq!((paid, debts(&sim)), (owed, vec![]));
}

/// The commission the consignor pays while `act` runs.
fn posted_in(
    sim: &mut Simulation,
    case: &ShelfCase,
    act: impl FnOnce(&mut Simulation, &ShelfCase),
) -> i64 {
    let (payer, payee, kind) = (
        case.consignor,
        case.custodian,
        TransferKind::AgencyCommission,
    );
    let before = posted(sim.world(), payer, payee, kind);
    act(sim, case);
    posted(sim.world(), payer, payee, kind) - before
}

#[test]
fn an_agency_that_ends_does_not_lose_the_unpaid_commission() {
    let (mut sim, case) = sold_shelf();
    sale_without_coins(sim.context_mut(), &case);
    let ctx = sim.context_mut();
    set_market(ctx, case.cell, 12, 12);
    finish_week(ctx);
    crate::agents::contracts::finished::clear_finished(ctx);
    let agencies = &ctx.world.get::<ContractTable>().intermediation.agencies;
    assert!(!agencies.contains_key(&case.id));
    assert_eq!(debts(&sim), [commission(&case, 6, 1_000)]);

    let mut sim = reload(&sim);
    let agent = consignor_earns(&mut sim, &case, 0);
    assert_eq!(consignor_earns(&mut sim, &case, 1_000), agent + 1_000);
    assert_eq!(debts(&sim), []);
}

#[test]
fn a_late_commission_to_an_agent_abroad_is_paid_in_its_coins() {
    use crate::agents::seeding::continent_money;

    let (mut sim, case) = sold_shelf();
    sale_without_coins(sim.context_mut(), &case);
    let agent = group_of(case.custodian);
    let ctx = sim.context_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let groups = ctx.world.get_mut::<GroupTable>();
    let home = node_currency(nodes, groups.node[agent]);
    let abroad = (0..nodes.count() as i32).find(|&node| node_currency(nodes, node) != home);
    groups.node[agent] = abroad.expect("a second currency area");
    let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
    rates.fill(fes_core::Fx::ONE);
    rates[home as usize] = fes_core::Fx::from_permille(500);
    let reserves = &mut ctx.world.get_mut::<crate::agents::BankState>();
    reserves.international_reserve.fill(1_000_000);
    ctx.world.get_mut::<GroupTable>().cash[group_of(case.consignor)] = 5_000;
    ctx.world.get_mut::<SimClock>().turn = 7;
    let money = |ctx: &SimContext| -> Vec<i64> {
        let nodes = ctx.services.get::<NodeTable>();
        let areas = 0..nodes.continent_count() as usize;
        areas
            .map(|area| continent_money(&ctx.world, nodes, area))
            .collect()
    };
    let before = money(ctx);
    let held = case.custodian.spendable(&ctx.world).unwrap();
    // 1,000 coins of the consignor are 500 of the agent.
    assert_eq!(consignor_earns(&mut sim, &case, 0), held + 500);
    // They cost it 1,000 and the fee, 5% rounded down.
    let left = case.consignor.spendable(sim.world()).unwrap();
    assert_eq!(left, 5_000 - 1_049);
    assert_eq!(debts(&sim), []);
    assert_eq!(money(sim.context()), before);
}

fn owe_as_before(sim: &mut Simulation, case: &ShelfCase, balance: i64) {
    let table = sim.context_mut().world.get_mut::<ContractTable>();
    let agencies = &mut table.intermediation.agencies;
    agencies.get_mut(&case.id).unwrap().commission_balance = balance;
}

#[test]
fn an_unpaid_commission_of_an_older_save_is_owed_from_the_loading() {
    let (mut sim, case) = sold_shelf();
    owe_as_before(&mut sim, &case, 10_000);
    sim.context_mut().world.get_mut::<SimClock>().turn = 7;
    let mut older = load(&sim, &before_late_weeks(&sim)).unwrap();
    assert_eq!(debts(&older), [commission(&case, 7, 10_000)]);
    let agencies = &older.world().get::<ContractTable>().intermediation.agencies;
    assert_eq!(agencies[&case.id].commission_balance, 0);
    open_week(&mut older, 8);
    let mut older = reload(&older);
    assert_eq!(debts(&older), [commission(&case, 7, 10_019)]);
    consignor_earns(&mut older, &case, 20_000);
    assert_eq!(debts(&older), []);
}

#[test]
fn a_save_with_a_commission_balance_it_cannot_have_is_refused() {
    let (mut sim, case) = sold_shelf();
    let refused = |sim: &Simulation, save: &[u8]| load(sim, save).is_err();
    owe_as_before(&mut sim, &case, 1);
    assert!(refused(&sim, &sim.save()), "a debt that is no debt");
    owe_as_before(&mut sim, &case, -1);
    assert!(refused(&sim, &sim.save()), "negative");
    assert!(refused(&sim, &before_late_weeks(&sim)), "negative, older");
}

/// Commissions were no debts before version 16.
#[test]
fn an_older_save_with_a_commission_debt_is_refused() {
    let (mut sim, case) = sold_shelf();
    owe_as_before(&mut sim, &case, 0);
    assert!(load(&sim, &before_late_weeks(&sim)).is_ok());
    sale_without_coins(sim.context_mut(), &case);
    assert_eq!(debts(&sim).len(), 1);
    assert!(load(&sim, &sim.save()).is_ok());
    assert!(load(&sim, &before_late_weeks(&sim)).is_err());
}
