//! R7: purchased vehicles are capitalized and deducted evenly from the purchase turn to zero.
use super::{book, company_period, has_company_tax, taxpayer_group};
use crate::agents::intermediation::tax::{TaxAmount, TaxEntryKind, TaxVehicleBook};
use crate::agents::ContractTable;
use crate::clock::SimClock;
use crate::probe::Counter;
use crate::stats::Account;
use crate::world::{NodeTable, WorldState};
use fes_core::Fx;

const WEEKS_PER_YEAR: i128 = 52;

/// The accounting life ceil(52 × s / p) in weeks of a vehicle s steps above PACK (CART 1,
/// WAGON 2) at the configured annual one-step wear probability p. The configured value is a
/// permille, recovered exactly from its fixed-point form. Without wear there is no life.
pub fn vehicle_life_weeks(vehicle: u8, wear: Fx) -> Option<i32> {
    let one = i128::from(Fx::ONE_RAW);
    let permille = (i128::from(wear.raw()) * 1_000 + one / 2).div_euclid(one);
    let steps = i128::from(vehicle);
    if steps <= 0 || permille <= 0 {
        return None;
    }
    let weeks = (WEEKS_PER_YEAR * steps * 1_000 + permille - 1) / permille;
    i32::try_from(weeks).ok()
}

/// A row of a company taxpayer bought `vehicle` for `price` coins of `currency`. Any vehicle
/// it held is derecognized first, deducting its remaining book value once; the replaced
/// vehicle has no disposal proceeds. The new life is fixed now from the configured wear.
pub fn buy_vehicle(
    world: &mut WorldState,
    nodes: &NodeTable,
    row: i32,
    vehicle: u8,
    price: i64,
    currency: i32,
    wear: Fx,
) {
    let actor = Account::Merchant(row);
    let turn = world.get::<SimClock>().turn;
    let Some(group) = taxpayer_group(world, actor) else {
        return;
    };
    if company_period(world, actor, turn).is_none() {
        return;
    }
    dispose_vehicle(world, nodes, row);
    if price <= 0 {
        return;
    }
    world
        .get_mut::<ContractTable>()
        .company_tax
        .vehicle_books
        .insert(
            row,
            TaxVehicleBook {
                taxpayer: Account::Group(group),
                currency,
                purchase_turn: turn,
                life_weeks: vehicle_life_weeks(vehicle, wear),
                basis: TaxAmount::from_coins(price),
                depreciated: TaxAmount::default(),
            },
        );
}

/// Derecognize a row's vehicle at its actual disposal (replacement or bankrupt listing):
/// deduct the remaining tax book value once. Later sale proceeds have no tax cost.
pub fn dispose_vehicle(world: &mut WorldState, _nodes: &NodeTable, row: i32) {
    let Some(vehicle) = world
        .get_mut::<ContractTable>()
        .company_tax
        .vehicle_books
        .remove(&row)
    else {
        return;
    };
    book(
        world,
        Account::Merchant(row),
        TaxEntryKind::Disposal,
        vehicle.currency,
        vehicle.remaining_book_value(),
        Vec::new(),
    );
}

/// Book this week's depreciation of every vehicle: the change in the exact cumulative target
/// basis × weeks elapsed / life, counting the purchase turn. A repeated call books nothing.
pub fn accrue_vehicle_depreciation(world: &mut WorldState, _nodes: &NodeTable) {
    if !has_company_tax(world) {
        return;
    }
    let turn = world.get::<SimClock>().turn;
    let books: Vec<(i32, TaxVehicleBook)> = world
        .get::<ContractTable>()
        .company_tax
        .vehicle_books
        .iter()
        .map(|(&row, &vehicle)| (row, vehicle))
        .collect();
    world
        .probe()
        .count(Counter::TaxVehicleBooks, books.len() as u64);
    for (row, mut vehicle) in books {
        let Some(life) = vehicle.life_weeks else {
            continue;
        };
        let actor = Account::Merchant(row);
        if turn < vehicle.purchase_turn || company_period(world, actor, turn).is_none() {
            continue;
        }
        let elapsed = i128::from((turn - vehicle.purchase_turn + 1).min(life));
        let target = vehicle.basis.raw() * elapsed / i128::from(life);
        let increment = TaxAmount::from_raw(target - vehicle.depreciated.raw());
        if increment.raw() <= 0 || !vehicle.record_depreciation(increment) {
            continue;
        }
        world
            .get_mut::<ContractTable>()
            .company_tax
            .vehicle_books
            .insert(row, vehicle);
        book(
            world,
            actor,
            TaxEntryKind::Depreciation,
            vehicle.currency,
            increment,
            Vec::new(),
        );
    }
}
