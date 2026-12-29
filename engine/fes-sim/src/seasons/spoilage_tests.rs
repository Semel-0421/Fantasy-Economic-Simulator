use super::spoilage::{
    spoil_shelves, spoil_week, store_weeks, survival_permille, StoreSpoilageSystem,
};
use crate::agents::cargo::CargoTable;
use crate::agents::demand_forecast::DemandForecastSystem;
use crate::agents::facilities::MODE_AUTOMATED;
use crate::agents::orders::DemandForecast;
use crate::agents::requests::{NewRequest, Poster, RequestBoard};
use crate::agents::{AgentTable, FacilityTable, HomeSurplusSystem, InputStore};
use crate::economy::markets::InventoryBasis;
use crate::economy::{HouseholdCash, MarketStore, PricingSystem};
use crate::stats::losses::{CarryingLossCause, CarryingLossKey, LossClass, MarketSpoilage};
use crate::stats::Account;
use crate::testing::requests::post_funded;
use crate::world::{Component, NodeTable};
use crate::{SimClock, SimContext, Simulation, SimulationBuilder, System};
use fes_core::io::{DotNetReader, DotNetWriter};
use fes_core::testing::free_data_dir;
use fes_core::{DetRandom, QualityGrade, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};

const SEED: u64 = 7;
const MODE_MANUAL: u8 = 0;
const MERCHANT_HOLDER_BASE: i32 = 2 << 28;

fn weekly(units: i64, permille: i32, turn: i32) -> i64 {
    spoil_week(
        units,
        permille,
        &mut DetRandom::for_key(SEED, turn, 1, 0, 0),
    )
}

fn mid(ctx: &SimContext, key: &str) -> i32 {
    let db = &ctx.services.database;
    db.try_get_good(key, QualityGrade::Mid).unwrap().0
}

/// A world whose households buy nothing.
fn quiet() -> Simulation {
    quiet_every(1)
}

/// `quiet`, with town markets that reprice every `period` turns.
fn quiet_every(period: i32) -> Simulation {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_prehistory_weeks = 0;
    db.config.tier_cadences[WorldLevel::City as usize].period = period;
    let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    m.good_base_demand.fill(0);
    m.demand.fill(0);
    let cash = sim.context_mut().world.get_mut::<HouseholdCash>();
    cash.pending_units.fill(0);
    cash.pending_necessity.fill(0);
    cash.home_grown.fill(0);
    sim
}

/// The emptied fish cell of a town.
fn fish_cell(ctx: &mut SimContext) -> (usize, usize) {
    let fish = mid(ctx, "fish");
    let nodes = ctx.services.get::<NodeTable>();
    let m = ctx.world.get::<MarketStore>();
    let (market, cell) = (0..m.market_count())
        .filter(|&n| nodes.level_of(n as i32) == WorldLevel::City)
        .find_map(|n| Some((n, m.try_find_cell(n, fish)?)))
        .expect("a fish market");
    empty(ctx.world.get_mut::<MarketStore>(), cell);
    (market, cell)
}

fn empty(m: &mut MarketStore, cell: usize) {
    for lot in m.quote_owned(cell, Account::Genesis, i32::MAX) {
        m.withdraw_owned(cell, lot.owner, lot.units);
    }
    assert_eq!(m.shelf_units(cell), 0);
}

fn put(ctx: &mut SimContext, cell: usize, owner: Account, units: i32) {
    let m = ctx.world.get_mut::<MarketStore>();
    assert!(m.consign_owned(cell, owner, units));
}

fn left(ctx: &SimContext, cell: usize) -> i32 {
    ctx.world.get::<MarketStore>().shelf_units(cell)
}

fn set_turn(ctx: &mut SimContext, turn: i32) {
    ctx.world.get_mut::<SimClock>().turn = turn;
}

/// The first turn from 4 on which towns reprice, or do not.
fn next_turn(ctx: &SimContext, due: bool) -> i32 {
    (4..8)
        .find(|&t| ctx.schedule.is_due(WorldLevel::City, t) == due)
        .unwrap()
}

fn shelf_pass(ctx: &mut SimContext) -> Vec<MarketSpoilage> {
    let mut lost = Vec::new();
    let empty = MarketStore::new(0, 0, 0);
    let mut markets = std::mem::replace(ctx.world.get_mut::<MarketStore>(), empty);
    spoil_shelves(ctx, &mut markets, &mut lost);
    *ctx.world.get_mut::<MarketStore>() = markets;
    lost
}

fn price(ctx: &mut SimContext) {
    PricingSystem::default().execute(ctx).unwrap();
}

fn store_pass(ctx: &mut SimContext) {
    StoreSpoilageSystem.execute(ctx).unwrap();
}

/// Facility 0 with an empty, roomy store of `good`.
fn empty_store(ctx: &mut SimContext, good: i32) {
    let store = ctx.world.get_mut::<InputStore>();
    store.clear(0, good);
    store.set_cap(0, good, 100_000);
}

fn held(ctx: &SimContext, good: i32) -> i64 {
    ctx.world.get::<InputStore>().held(0, good)
}

fn lost_units(ctx: &SimContext, node: i32, good: i32, class: LossClass) -> i64 {
    let rows = &ctx.world.loss_evidence.current;
    rows.get(&(node, good, class as u8))
        .map_or(0, |row| row.quantity)
}

fn cost(book: i64) -> Option<InventoryBasis> {
    Some(InventoryBasis {
        book,
        group: None,
        tax: None,
    })
}

#[test]
fn whole_lots_lose_the_rate() {
    assert_eq!(weekly(1000, 80, 0), 80);
    assert_eq!(weekly(1000, 250, 0), 250);
    for units in [0, 1, 7, 1_000_003] {
        assert_eq!(weekly(units, 1000, 3), units);
    }
}

#[test]
fn small_lots_lose_the_rate_on_average() {
    let losses: Vec<i64> = (0..10_000).map(|turn| weekly(5, 80, turn)).collect();
    assert!(losses.iter().all(|&loss| loss == 0 || loss == 1));
    let sum: i64 = losses.iter().sum();
    assert!((3_800..=4_200).contains(&sum), "{sum}");
}

#[test]
fn a_good_at_zero_never_spoils() {
    assert!((0..100).all(|turn| weekly(1_000_000, 0, turn) == 0));
}

#[test]
fn grain_loses_a_thousandth() {
    assert_eq!(weekly(10_000, 1, 0), 10);
}

#[test]
fn survival_compounds() {
    let fish: Vec<i64> = (0..=4).map(|w| survival_permille(250, w)).collect();
    assert_eq!(fish, [1000, 750, 562, 421, 315]);
    assert_eq!(survival_permille(1, 46), 954);
    assert_eq!(survival_permille(0, i32::MAX), 1000);
    assert_eq!(survival_permille(1, i32::MAX), 0);
}

#[test]
fn a_perishable_input_is_stored_for_one_week() {
    let sim = quiet();
    let ctx = sim.context();
    let db = &ctx.services.database;
    for (key, weeks) in [("fish", 1), ("meat", 1), ("grain", 6), ("salt", 6)] {
        assert_eq!(store_weeks(db, mid(ctx, key), 6), weeks, "{key}");
    }
}

#[test]
fn there_is_no_cover() {
    let mut sim = quiet();
    let ctx = sim.context_mut();
    let (_, cell) = fish_cell(ctx);
    put(ctx, cell, Account::Facility(0), 1000);
    ctx.world.get_mut::<MarketStore>().weekly_demand[cell] = 1000;
    price(ctx);
    assert_eq!(left(ctx, cell), 750);
}

#[test]
fn a_slow_market_spoils_every_week() {
    let mut sim = quiet_every(4);
    let ctx = sim.context_mut();
    let due = next_turn(ctx, true);
    let (_, cell) = fish_cell(ctx);
    put(ctx, cell, Account::Facility(0), 1000);
    for turn in due - 1..due + 3 {
        set_turn(ctx, turn);
        price(ctx);
        if turn == due - 1 {
            assert_eq!(left(ctx, cell), 750);
        }
    }
    assert!((315..=318).contains(&left(ctx, cell)));
}

#[test]
fn a_market_that_does_not_reprice_this_turn_still_books_its_loss() {
    let mut sim = quiet_every(4);
    let ctx = sim.context_mut();
    let turn = next_turn(ctx, false);
    let (market, cell) = fish_cell(ctx);
    put(ctx, cell, Account::Facility(0), 1000);
    set_turn(ctx, turn);
    price(ctx);
    let good = mid(ctx, "fish");
    let class = LossClass::ProducerSpoilage;
    assert_eq!(lost_units(ctx, market as i32, good, class), 250);
}

#[test]
fn what_households_bought_this_week_does_not_spoil() {
    let run = |spoil: i32| {
        let mut sim = quiet();
        let ctx = sim.context_mut();
        let (market, cell) = fish_cell(ctx);
        let db = std::sync::Arc::make_mut(&mut ctx.services.database);
        let good = db.try_get_good("fish", QualityGrade::Mid).unwrap();
        db.goods[good.0 as usize].traits.spoil_permille = spoil;
        ctx.world.get_mut::<MarketStore>().good_base_demand[good.0 as usize] = 100;
        ctx.world.get_mut::<HouseholdCash>().cash[market] = 1_000_000;
        put(ctx, cell, Account::Facility(0), 1000);
        price(ctx);
        i64::from(left(ctx, cell))
    };
    let uneaten = run(0);
    assert!((1..1000).contains(&uneaten), "{uneaten}");
    let spoiled = uneaten - run(250);
    assert!((uneaten / 4..=uneaten / 4 + 1).contains(&spoiled));
}

#[test]
fn what_a_facility_bought_this_week_does_not_spoil() {
    let mut sim = quiet();
    let ctx = sim.context_mut();
    let fish = mid(ctx, "fish");
    empty_store(ctx, fish);
    store_pass(ctx);
    ctx.world.get_mut::<InputStore>().add(0, fish, 1000);
    price(ctx);
    assert_eq!(held(ctx, fish), 1000);
    for turn in [1, 2] {
        set_turn(ctx, turn);
        store_pass(ctx);
        assert!((562..=750).contains(&held(ctx, fish)));
    }
    assert!((562..=563).contains(&held(ctx, fish)));
}

#[test]
fn the_store_pass_runs_before_production_and_deliveries() {
    let sim = quiet();
    let ids = sim.pipeline.system_ids();
    let at = |id| ids.iter().position(|&s| s == id).unwrap();
    let pass = at("seasons.store_spoilage");
    assert!(pass < at("agents.production") && pass < at("agents.requests"));
}

#[test]
fn a_unit_spoils_once_a_week() {
    let mut sim = quiet();
    let ctx = sim.context_mut();
    let fish = mid(ctx, "fish");
    let (_, cell) = fish_cell(ctx);
    empty_store(ctx, fish);
    put(ctx, cell, Account::Facility(0), 1000);
    shelf_pass(ctx);
    set_turn(ctx, 1);
    store_pass(ctx);
    empty(ctx.world.get_mut::<MarketStore>(), cell);
    ctx.world.get_mut::<InputStore>().add(0, fish, 750);
    assert!(shelf_pass(ctx).iter().all(|loss| loss.cell != cell));
    assert_eq!(held(ctx, fish), 750);
    set_turn(ctx, 2);
    store_pass(ctx);
    assert!((562..=563).contains(&held(ctx, fish)));
}

#[test]
fn a_traders_fish_on_a_shelf_spoils_from_the_first_pass() {
    let mut sim = quiet();
    let ctx = sim.context_mut();
    let (market, cell) = fish_cell(ctx);
    put(ctx, cell, Account::Merchant(0), 1000);
    price(ctx);
    assert_eq!(left(ctx, cell), 750);
    let good = mid(ctx, "fish");
    let class = LossClass::TraderSpoilage;
    assert_eq!(lost_units(ctx, market as i32, good, class), 250);
}

/// A town's request for 100 units.
fn ask_town(ctx: &mut SimContext, node: i32, good: i32) -> usize {
    let new = NewRequest {
        poster: Poster::Town(node),
        node,
        good,
        min_grade: QualityGrade::Low,
        quantity: 100,
        reward: 1,
        posted: 0,
        deadline: 10,
    };
    post_funded(&mut ctx.world, new, Account::Noble(node))
}

#[test]
fn a_merchants_town_delivery_is_not_the_villages_harvest() {
    let mut sim = quiet();
    crate::testing::stop_spoilage(std::sync::Arc::make_mut(
        &mut sim.context_mut().services.database,
    ));
    let ctx = sim.context_mut();
    let (market, cell) = fish_cell(ctx);
    let (node, good) = (market as i32, mid(ctx, "fish"));
    let r = ask_town(ctx, node, good);
    let board = ctx.world.get_mut::<RequestBoard>();
    assert!(board.take_lot(r, 0, 100, 0, -1));
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.mode.fill(MODE_MANUAL);
    agents.mode[0] = MODE_AUTOMATED;
    (agents.node[0], agents.home[0]) = (node, node);
    (agents.destination[0], agents.arrival_turn[0]) = (-1, -1);
    let cargo = ctx.world.get_mut::<CargoTable>();
    cargo.clear(MERCHANT_HOLDER_BASE);
    cargo.change(MERCHANT_HOLDER_BASE, good, 100);
    assert!(!ctx
        .world
        .loss_evidence
        .unknown_consigned
        .contains_key(&cell));
    sim.step().unwrap();
    let world = sim.world();
    assert!(world.get::<RequestBoard>().lot_of(0).is_none(), "delivered");
    assert_eq!(world.loss_evidence.unknown_consigned[&cell], 100);
}

#[test]
fn a_town_delivery_is_not_the_villages_harvest() {
    use crate::agents::requests::settle;
    let cases = [(true, 0), (true, 100), (false, 0)];
    let paths = [false, true];
    for ((due, grown), by_flight) in cases.iter().flat_map(|&c| paths.map(|p| (c, p))) {
        let mut sim = quiet_every(4);
        let ctx = sim.context_mut();
        let (market, cell) = fish_cell(ctx);
        let (node, good) = (market as i32, mid(ctx, "fish"));
        ctx.world.get_mut::<MarketStore>().weekly_demand[cell] = 1000;
        if grown > 0 {
            let cash = ctx.world.get_mut::<HouseholdCash>();
            cash.before_harvest.resize(cash.home_grown.len(), 0);
            cash.home_grown[cell] = grown;
            HomeSurplusSystem.execute(ctx).unwrap();
            assert_eq!(left(ctx, cell), grown);
        }
        let r = ask_town(ctx, node, good);
        if by_flight {
            let board = ctx.world.get_mut::<RequestBoard>();
            assert!(board.send_flight(r, 100, node, 0).is_some());
            settle::land_flights(&mut ctx.world, 0);
        } else {
            let done = settle::deliver_to_poster(&mut ctx.world, r, 100);
            assert_eq!((done.units, done.overflow), (100, 0));
        }
        assert_eq!(left(ctx, cell), 100 + grown);
        let turn = next_turn(ctx, due);
        set_turn(ctx, turn);
        price(ctx);
        let lost = i64::from(100 + grown) / 4;
        let of = |class| lost_units(ctx, node, good, class);
        let (own, other) = (
            of(LossClass::ProducerSpoilage),
            of(LossClass::UnverifiedConsignment),
        );
        assert_eq!(own + other, lost, "{due} {grown}");
        // The unverified bound (100) covers the whole loss, so none of it is the village's.
        assert_eq!(own, 0, "{due} {grown}");
    }
}

#[test]
fn the_input_store_spoils() {
    let mut sim = quiet();
    let ctx = sim.context_mut();
    let (fish, salt) = (mid(ctx, "fish"), mid(ctx, "salt"));
    empty_store(ctx, fish);
    empty_store(ctx, salt);
    let store = ctx.world.get_mut::<InputStore>();
    store.add_with_basis(0, fish, 100, cost(1000));
    store.add_with_basis(0, fish, 300, cost(600));
    store.add(0, fish, 400);
    store.add(0, salt, 400);
    store_pass(ctx);
    assert_eq!((held(ctx, fish), held(ctx, salt)), (600, 400));
    let node = ctx.world.get::<FacilityTable>().node[0];
    let row = ctx.world.loss_evidence.current[&(node, fish, LossClass::StoreSpoilage as u8)];
    // The oldest 100 units at 10 and 100 of the next lot at 2.
    assert_eq!((row.quantity, row.value), (200, 1200));
    let carried = carried(ctx, fish);
    assert_eq!((carried.known_units, carried.legal_cost), (200, 1200));

    set_turn(ctx, 1);
    empty_store(ctx, fish);
    ctx.world.get_mut::<InputStore>().add(0, fish, 400);
    store_pass(ctx);
    let row = ctx.world.loss_evidence.current[&(node, fish, LossClass::StoreSpoilage as u8)];
    assert_eq!((row.quantity, row.value), (300, 1200), "units only");
}

fn carried(ctx: &SimContext, good: i32) -> crate::stats::inventory::MarketInventory {
    let node = ctx.world.get::<FacilityTable>().node[0];
    let owner = Account::Facility(0);
    let currency = ctx.services.get::<NodeTable>().continent[node as usize];
    ctx.world.loss_evidence.carrying.current[&CarryingLossKey {
        node,
        good,
        owner,
        group: crate::stats::inventory::owner_group(&ctx.world, owner),
        currency,
        cause: CarryingLossCause::StoreSpoilage,
    }]
}

#[test]
fn a_split_lot_keeps_its_exact_basis() {
    let mut sim = quiet();
    let ctx = sim.context_mut();
    let fish = mid(ctx, "fish");
    empty_store(ctx, fish);
    let store = ctx.world.get_mut::<InputStore>();
    store.add_with_basis(0, fish, 12, cost(10));
    store_pass(ctx);
    assert_eq!(held(ctx, fish), 9);
    let kept: i64 = ctx.world.get::<InputStore>().lots(0, fish)[0]
        .basis
        .and_then(InventoryBasis::book_cost)
        .unwrap();
    assert_eq!(i128::from(kept) + carried(ctx, fish).legal_cost, 10);
}

/// Across a quarter's end, with a good the facility's node does not trade.
#[test]
fn a_store_spoilage_loss_is_saved_and_loaded() {
    let mut sim = crate::stats::journal_tests::fixture();
    let ctx = sim.context_mut();
    let node = ctx.world.get::<FacilityTable>().node[0];
    let m = ctx.world.get::<MarketStore>();
    let db = &ctx.services.database;
    let good = db
        .goods
        .iter()
        .filter(|g| g.traits.spoil_permille > 5)
        .map(|g| g.id.0)
        .find(|&g| m.try_find_cell(node as usize, g).is_none())
        .expect("a perishable the node does not trade");
    for _ in 0..14 {
        let ctx = sim.context_mut();
        empty_store(ctx, good);
        let store = ctx.world.get_mut::<InputStore>();
        store.add_with_basis(0, good, 1000, cost(500));
        sim.step().unwrap();
    }
    let ctx = sim.context_mut();
    assert!(!ctx.world.loss_evidence.quarters.is_empty());
    assert!(lost_units(ctx, node, good, LossClass::StoreSpoilage) > 0);
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let loaded = Simulation::load(db, map, &sim.save()).unwrap();
    assert_eq!(loaded.world().loss_evidence, sim.world().loss_evidence);
    assert_eq!(
        loaded.world().get::<InputStore>(),
        sim.world().get::<InputStore>()
    );
}

#[test]
fn a_saved_store_loss_of_an_unknown_good_or_node_is_refused() {
    let sim = quiet();
    let world = &sim.context().world;
    let m = world.get::<MarketStore>();
    let class = LossClass::StoreSpoilage;
    let valid = |node: i32, good: i32| {
        let mut evidence = crate::stats::losses::LossEvidence::default();
        evidence.record_value((node, good, class), 3, 10, fes_core::Fx::ONE);
        evidence.valid_for(Some(m))
    };
    let goods = m.good_category.len() as i32;
    assert!(valid(0, goods - 1));
    assert!(!valid(0, goods) && !valid(0, -1));
    assert!(!valid(m.market_count() as i32, 0) && !valid(-1, 0));
}

#[test]
fn perishable_inputs_open_with_one_week() {
    let sim = quiet();
    let ctx = sim.context();
    let db = &ctx.services.database;
    let facilities = ctx.world.get::<FacilityTable>();
    let mut opening = InputStore::default();
    let recipe = db
        .recipes
        .iter()
        .find(|r| r.inputs.iter().any(|l| l.good.0 == mid(ctx, "fish")))
        .unwrap();
    opening.stock_recipe(0, db, recipe);
    assert!(facilities.count() > 0);
    for line in &recipe.inputs {
        let need = i64::from(line.quantity);
        let weeks = i64::from(if line.good.0 == mid(ctx, "fish") {
            1
        } else {
            db.config.request_start_store_weeks
        });
        assert_eq!(opening.held(0, line.good.0), need * weeks);
        let cap = i64::from(db.config.request_store_cap_weeks);
        assert_eq!(opening.cap(0, line.good.0), need * cap);
    }
}

#[test]
fn mixed_owners_lose_in_proportion() {
    let mut sim = quiet();
    let ctx = sim.context_mut();
    let (market, cell) = fish_cell(ctx);
    let household = Account::Households(ctx.world.household_account_node(market as i32));
    let owners = [Account::Facility(0), Account::Merchant(0), household];
    for (owner, units) in owners.iter().zip([600, 1000, 400]) {
        put(ctx, cell, *owner, units);
    }
    let before = ctx.world.get::<MarketStore>().owned_units(cell);
    let lost = shelf_pass(ctx);
    let m = ctx.world.get::<MarketStore>();
    assert_eq!(owners.map(|o| m.owned_by(cell, o)), [450, 750, 300]);
    let row = lost.iter().find(|loss| loss.cell == cell).unwrap();
    assert_eq!((row.market, row.remaining_consigned), (market, 300));
    let spoiled = ctx.world.get::<DemandForecast>().spoiled[cell];
    assert_eq!(spoiled, i64::from(before - m.owned_units(cell)));
}

#[test]
fn spoilage_is_not_demand() {
    let mut sim = quiet();
    let ctx = sim.context_mut();
    let (_, cell) = fish_cell(ctx);
    let mut forecast = DemandForecastSystem::default();
    put(ctx, cell, Account::Facility(0), 1000);
    set_turn(ctx, 13);
    forecast.execute(ctx).unwrap();
    ctx.world.get_mut::<DemandForecast>().forecast[cell] = 0;
    for turn in 13..26 {
        set_turn(ctx, turn);
        shelf_pass(ctx);
    }
    assert!(left(ctx, cell) < 50);
    set_turn(ctx, 26);
    forecast.execute(ctx).unwrap();
    let state = ctx.world.get::<DemandForecast>();
    assert_eq!((state.forecast[cell], state.spoiled[cell]), (0, 0));
}

#[test]
fn a_store_of_any_size_spoils_without_overflow() {
    assert_eq!(weekly(i64::MAX, 1000, 0), i64::MAX);
    assert_eq!(
        weekly(5_000_000_000_000_003_000, 250, 0),
        1_250_000_000_000_000_750
    );
}

/// A version 1 section holds no spoiled units.
#[test]
fn an_older_forecast_loads_and_runs_a_week() {
    let mut sim = quiet();
    let ctx = sim.context_mut();
    let (_, cell) = fish_cell(ctx);
    let mut w = DotNetWriter::new(Vec::new());
    ctx.world.get::<DemandForecast>().write(&mut w);
    let mut bytes = w.into_inner();
    let column = 4 + 8 * ctx.world.get::<MarketStore>().cell_count();
    bytes.drain(2 * column..3 * column);
    let forecast = ctx.world.get_mut::<DemandForecast>();
    forecast.spoiled.clear();
    forecast.read(&mut DotNetReader::new(&bytes), 1).unwrap();
    put(ctx, cell, Account::Facility(0), 1000);
    shelf_pass(ctx);
    assert!(ctx.world.get::<DemandForecast>().spoiled[cell] > 0);
    set_turn(ctx, 13);
    DemandForecastSystem::default().execute(ctx).unwrap();
}
