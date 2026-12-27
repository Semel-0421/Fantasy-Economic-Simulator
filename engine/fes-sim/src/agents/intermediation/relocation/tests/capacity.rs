use super::super::saved::{Portion, Trip};
use super::super::{assets, dispatch, group_is_relocating, row_is_committed};
use super::{group_cash, Fixture, Journey, ARRIVAL, DEPARTURE, TRAVEL};
use crate::agents::cargo::merchant_holder;
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use crate::agents::intermediation::carriage::dispatch::{
    sign_aggregate, sign_detailed, DetailedOrder,
};
use crate::agents::intermediation::carriage::CarriageMode;
use crate::agents::intermediation::{CarriageIntake, RiskTerms};
use crate::agents::merchants::MerchantSystem;
use crate::agents::{AgentTable, CargoTable, ContractTable, PolicyState};
use crate::economy::markets::InventoryBasis;
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::RouteHazards;
use crate::SimClock;
use fes_core::Fx;

const CASH: i64 = 240;
const PRICE: i32 = 30;
const STOCK: i32 = 3;
const CLIENT_UNITS: i32 = 2;
const CANCEL: i32 = DEPARTURE + 2;
const FINAL_RETURN: i32 = CANCEL + 2 * TRAVEL;

#[test]
fn relocation_releases_returning_row_when_source_intake_is_full() {
    for mode in [1, 2] {
        let mut fixture = Fixture::new(mode, 100);
        let journey = fixture.departure(CASH);
        let cell = common_cell(&fixture, journey.row);
        let basis = lock_shelf(&mut fixture, &journey, cell);
        let ctx = fixture.sim.context_mut();
        let config = &mut std::sync::Arc::make_mut(&mut ctx.services.database).config;
        config.merchant_max_weight.fill(0);
        config.merchant_max_size.fill(0);
        let markets = ctx.world.get_mut::<MarketStore>();
        let filler = Account::Households(fixture.origin);
        assert!(markets.consign_owned(cell, filler, markets.consign_room(cell)));
        let fill = markets
            .titled_lots()
            .filter(|&(slot, lot)| slot == cell && lot.owner == filler)
            .max_by_key(|&(_, lot)| lot.sequence)
            .unwrap()
            .1;

        let movement = ctx
            .world
            .get_mut::<ContractTable>()
            .relocations
            .moves
            .get_mut(&journey.company)
            .unwrap();
        movement.returning = true;
        movement.manifest[0].waiting -= 10;
        movement.manifest[1].waiting = 0;
        movement.trips.push(Trip {
            row: journey.row,
            arrival: ARRIVAL,
            upkeep: 0,
            paid_through: DEPARTURE,
            upkeep_node: fixture.origin,
            returning: true,
            portions: vec![
                Portion { item: 0, units: 10 },
                Portion {
                    item: 1,
                    units: i64::from(STOCK),
                },
            ],
        });
        fixture.opening(ARRIVAL);
        assert!(!row_is_committed(fixture.sim.world(), journey.row));
        assert_eq!(group_cash(&fixture, &journey), 10);
        assert_eq!(fixture.wallet(&journey), CASH - 10);
        assert_eq!(shelf_units(&fixture, &journey, cell), 0);
        assert!(group_is_relocating(fixture.sim.world(), journey.company));
        let ctx = fixture.sim.context_mut();
        assert!(ctx
            .world
            .get_mut::<MarketStore>()
            .withdraw_named_lot(cell, fill));
        dispatch(ctx);
        assert!(!group_is_relocating(fixture.sim.world(), journey.company));
        assert_eq!(group_cash(&fixture, &journey), CASH);
        assert_restored_basis(&fixture, &journey, cell, basis);
    }
}

fn assert_departure_batches(fixture: &mut Fixture, journey: &Journey, fleet: &[i32]) {
    for turn in DEPARTURE..=CANCEL {
        fixture.opening(turn);
        dispatch(fixture.sim.context_mut());
        dispatch(fixture.sim.context_mut());
        assert_batch(fixture, journey, turn, false);
        assert_eq!(
            available(fixture, fleet),
            10 - (turn - DEPARTURE + 1) as usize
        );
        assert_eq!(fixture.wallet(journey), CASH);
        assert_eq!(group_cash(fixture, journey), 0);
    }
}

fn assert_return_batches(
    fixture: &mut Fixture,
    journey: &Journey,
    fleet: &[i32],
    (cell, good, locked): (usize, i32, i32),
    before: [i64; 2],
) {
    for turn in ARRIVAL..=FINAL_RETURN {
        fixture.opening(turn);
        let arrivals = (turn - (ARRIVAL + TRAVEL) + 1).max(0);
        let returned_cash = (i64::from(arrivals) * 100).min(CASH);
        assert_eq!(available(fixture, fleet), 7 + arrivals as usize);
        assert_eq!(fixture.wallet(journey), CASH - returned_cash);
        assert_eq!(group_cash(fixture, journey), returned_cash);
        fixture.assert_seat(journey, fixture.origin);
        if turn < ARRIVAL + TRAVEL {
            dispatch(fixture.sim.context_mut());
            assert_batch(fixture, journey, turn, true);
        }
        let restored = if turn < FINAL_RETURN { 1 } else { STOCK };
        assert_eq!(shelf_units(fixture, journey, cell), restored);
        assert_eq!(
            fixture
                .sim
                .world()
                .get::<CargoTable>()
                .quantity_of(locked, good),
            STOCK - restored
        );
        assert_eq!(fixture.currencies(), before);
    }
}

#[test]
fn relocation_caps_each_batch_and_releases_three_vehicles_on_separate_returns() {
    for mode in [1, 2] {
        let mut fixture = Fixture::new(mode, 100);
        let journey = fixture.departure(CASH);
        let fleet = fleet(&mut fixture, &journey);
        let cell = common_cell(&fixture, journey.row);
        let good = fixture.sim.world().get::<MarketStore>().cell_good[cell];
        let (client, carriage) = sign_client(&mut fixture, &journey, fleet[9], good, mode);
        let basis = lock_shelf(&mut fixture, &journey, cell);
        let before = fixture.currencies();

        assert_departure_batches(&mut fixture, &journey, &fleet);
        set_returning(&mut fixture, &journey);
        fixture.reload();
        assert_eq!(available(&fixture, &fleet), 7);
        assert_eq!(fixture.wallet(&journey), CASH);
        assert_eq!(journey.wallet.spendable(fixture.sim.world()), None);
        let locked = fixture.sim.world().get::<ContractTable>().relocations.moves[&journey.company]
            .manifest[1]
            .stock
            .as_ref()
            .unwrap()
            .locked_holder;
        assert_eq!(
            fixture
                .sim
                .world()
                .get::<CargoTable>()
                .quantity_of(locked, good),
            STOCK
        );
        assert_eq!(shelf_units(&fixture, &journey, cell), 0);
        assert_client_intact(&fixture, client, carriage);

        assert_return_batches(&mut fixture, &journey, &fleet, (cell, good, locked), before);
        assert!(!group_is_relocating(fixture.sim.world(), journey.company));
        assert_restored_basis(&fixture, &journey, cell, basis);
        assert_client_intact(&fixture, client, carriage);
        deliver_client(&mut fixture, client, carriage, good);
    }
}

fn fleet(fixture: &mut Fixture, journey: &Journey) -> Vec<i32> {
    let agents = fixture.sim.context_mut().world.get_mut::<AgentTable>();
    let mut fleet = vec![journey.row];
    for _ in 1..10 {
        let row = agents.add(fixture.origin, OWNER_NPC, 0, MODE_AUTOMATED, 0);
        agents.group[row] = journey.company;
        fleet.push(row as i32);
    }
    fleet
}

fn common_cell(fixture: &Fixture, row: i32) -> usize {
    let ctx = fixture.sim.context();
    let markets = ctx.world.get::<MarketStore>();
    let capacity = assets::vehicle_capacity(ctx, row);
    (0..markets.cell_count())
        .find(|&cell| {
            let good = markets.cell_good[cell];
            markets.market_for_cell(cell) == fixture.origin
                && markets
                    .try_find_cell(fixture.destination as usize, good)
                    .is_some()
                && capacity.max_additional(
                    (0, 0),
                    markets.good_weight[good as usize],
                    markets.good_size[good as usize],
                ) >= STOCK
        })
        .expect("the fixture has a traded good that fits the test vehicle")
}

fn lock_shelf(fixture: &mut Fixture, journey: &Journey, cell: usize) -> InventoryBasis {
    let ctx = fixture.sim.context_mut();
    let owner = Account::Group(journey.company);
    let basis = InventoryBasis {
        book: 27,
        group: Some((journey.company, 33)),
        tax: None,
    }
    .with_tax(journey.company, 21 * i128::from(Fx::ONE_RAW));
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.price[cell] = PRICE;
    assert!(markets.consign_owned_with_basis(cell, owner, STOCK, basis));
    let quotes = assets::quote(ctx, journey.company, fixture.origin, fixture.destination).unwrap();
    assert_eq!(quotes.len(), 1);
    assert_eq!(quotes[0].value(), i64::from(STOCK) * i64::from(PRICE));
    let mut ledger = std::mem::take(&mut ctx.world.get_mut::<ContractTable>().relocations);
    let assets = assets::lock(ctx, quotes, &mut ledger);
    let movement = ledger.moves.get_mut(&journey.company).unwrap();
    movement.ready_turn = FINAL_RETURN + 1;
    movement.moving_home.clear();
    movement.trips.clear();
    movement.last_dispatch = None;
    movement.manifest[0].waiting = CASH;
    movement.manifest.extend(assets);
    ctx.world.get_mut::<ContractTable>().relocations = ledger;
    ctx.world.get_mut::<MarketStore>().price[cell] = PRICE + 47;
    basis
}

fn available(fixture: &Fixture, fleet: &[i32]) -> usize {
    fleet
        .iter()
        .filter(|&&row| !row_is_committed(fixture.sim.world(), row))
        .count()
}

fn assert_batch(fixture: &Fixture, journey: &Journey, dispatched: i32, returning: bool) {
    let table = fixture.sim.world().get::<ContractTable>();
    let movement = &table.relocations.moves[&journey.company];
    let batch: Vec<_> = movement
        .trips
        .iter()
        .filter(|trip| trip.arrival == dispatched + TRAVEL && trip.returning == returning)
        .collect();
    assert_eq!(batch.len(), 1);
    let dispatch_value: i64 = batch[0]
        .portions
        .iter()
        .map(|part| part.units * movement.manifest[part.item as usize].unit_value)
        .sum();
    assert_eq!((dispatch_value, movement.cap), (100, 100));
    let carries_stock = if returning {
        dispatched == CANCEL + TRAVEL
    } else {
        dispatched == CANCEL
    };
    let units: i64 = batch[0]
        .portions
        .iter()
        .filter(|part| part.item == 1)
        .map(|part| part.units)
        .sum();
    assert_eq!(units, if carries_stock { 2 } else { 0 });
}

fn set_returning(fixture: &mut Fixture, journey: &Journey) {
    let world = &mut fixture.sim.context_mut().world;
    let movement = world
        .get_mut::<ContractTable>()
        .relocations
        .moves
        .get_mut(&journey.company)
        .unwrap();
    assert_eq!(movement.trips.len(), 3);
    assert_eq!(movement.manifest[1].waiting, 1);
    movement.returning = true;
}

fn shelf_units(fixture: &Fixture, journey: &Journey, cell: usize) -> i32 {
    fixture
        .sim
        .world()
        .get::<MarketStore>()
        .owned_by(cell, Account::Group(journey.company))
}

fn assert_restored_basis(fixture: &Fixture, journey: &Journey, cell: usize, basis: InventoryBasis) {
    let market = fixture.sim.world().get::<MarketStore>();
    let lots: Vec<_> = market
        .titled_lots()
        .filter_map(|(shelf, lot)| {
            (shelf == cell && lot.owner == Account::Group(journey.company)).then_some(lot)
        })
        .collect();
    assert_eq!(lots.iter().map(|lot| lot.units).sum::<i32>(), STOCK);
    assert!(lots
        .iter()
        .all(|lot| lot.basis_currency == Some(fixture.source_currency)));
    assert_eq!(
        lots.iter().map(|lot| lot.basis.unwrap().book).sum::<i64>(),
        basis.book
    );
    assert_eq!(
        lots.iter()
            .map(|lot| lot.basis.unwrap().tax_cost_raw(journey.company))
            .sum::<i128>(),
        basis.tax_cost_raw(journey.company)
    );
}

fn sign_client(
    fixture: &mut Fixture,
    journey: &Journey,
    row: i32,
    good: i32,
    mode: i32,
) -> (Account, i32) {
    let ctx = fixture.sim.context_mut();
    let client = ctx
        .world
        .get_mut::<AgentTable>()
        .add(fixture.origin, OWNER_NPC, 0, 0, 0) as i32;
    let holder = merchant_holder(client);
    ctx.world
        .get_mut::<CargoTable>()
        .change(holder, good, CLIENT_UNITS);
    let aggregate = CarriageMode::for_row(ctx, row).unwrap().aggregate();
    assert_eq!(aggregate, mode == 2);
    let sign = if aggregate {
        sign_aggregate
    } else {
        sign_detailed
    };
    let owner = Account::Merchant(client);
    let carriage = sign(
        ctx,
        DetailedOrder {
            shipper: owner,
            carrier: journey.company,
            row,
            source_holder: holder,
            destination: fixture.destination,
            intake: CarriageIntake::MarketShelf,
            good,
            units: CLIENT_UNITS,
            unit_price: 1,
            freight: 0,
            risk: RiskTerms {
                deadline_margin: 20,
                ..RiskTerms::default()
            },
        },
    )
    .unwrap();
    (owner, carriage)
}

fn assert_client_intact(fixture: &Fixture, owner: Account, carriage: i32) {
    let world = fixture.sim.world();
    let contracts = world.get::<ContractTable>();
    let terms = &contracts.intermediation.carriage[&carriage];
    assert_eq!(terms.owner, owner);
    assert_eq!(
        contracts.detailed_carriage[&carriage].destination,
        fixture.destination
    );
    assert!(terms.losses.is_empty());
    let cargo = world.get::<CargoTable>();
    let titled_units: i32 = cargo
        .basis_lots()
        .filter(|&(_, _, lot)| lot.contract_id() == Some(carriage) && lot.title() == Some(owner))
        .map(|(_, _, lot)| lot.units)
        .sum();
    assert_eq!(titled_units, CLIENT_UNITS);
}

fn deliver_client(fixture: &mut Fixture, owner: Account, carriage: i32, good: i32) {
    let ctx = fixture.sim.context_mut();
    ctx.services.get_mut::<RouteHazards>().base_danger.fill(0);
    ctx.world.get_mut::<PolicyState>().licensed.fill(0);
    let mut merchants = MerchantSystem::default();
    for turn in FINAL_RETURN..=FINAL_RETURN + TRAVEL + 3 {
        ctx.world.get_mut::<SimClock>().turn = turn;
        merchants.run_detailed(ctx);
        let terms = &ctx.world.get::<ContractTable>().intermediation.carriage[&carriage];
        assert!(terms.losses.is_empty());
        if terms.delivered_units == CLIENT_UNITS {
            let market = ctx.world.get::<MarketStore>();
            let cell = market
                .try_find_cell(fixture.destination as usize, good)
                .unwrap();
            assert_eq!(market.owned_by(cell, owner), CLIENT_UNITS);
            return;
        }
    }
    panic!("the existing client leg did not reach its signed destination");
}
