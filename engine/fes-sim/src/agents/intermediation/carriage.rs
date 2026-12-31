//! Shared records and allocation for detailed carriage.

use super::{CarriageAssignment, CarriageProgress, CarriageTerms, SettlementStatus};
use crate::agents::cargo::{CargoCapacity, CargoLot};
use crate::agents::ContractTable;
use crate::stats::Account;
use crate::world::{RoadDistances, RouteTable};
use fes_core::Fx;
use std::cmp::Reverse;
use std::collections::BTreeMap;

mod ask;
pub mod dispatch;
mod facility_direct;
pub(crate) mod market_load;
mod quote;
pub mod settlement;
pub mod utilisation;
pub use ask::{fault_forecast, marked_up};
pub(crate) use ask::{recorded_fault, FreightAsk};
#[cfg(test)]
pub(crate) use facility_direct::direct_facility_room;
pub(crate) use facility_direct::{
    direct_facility_room_with_inputs, dispatch_facility_direct, facility_vehicle_room,
    FacilityRoomMemo,
};
pub(crate) use quote::inputs::capacity_with_traits;
pub use quote::*;

pub(crate) fn route_fee(
    base: i32,
    unit_raw: i64,
    cost_raw: i64,
    factor_raw: i64,
    units: i64,
) -> i64 {
    let unit = Fx::round_shift(unit_raw.wrapping_mul(factor_raw));
    Fx::mul_int_clamped(i64::from(base), cost_raw) + Fx::mul_int_clamped(units, unit)
}

pub(crate) fn vehicle_upkeep(base: i64, trait_raw: i64, cost_raw: i64) -> i64 {
    Fx::mul_int_clamped(Fx::mul_int_clamped(base, trait_raw), cost_raw)
}

pub(crate) fn encounter_chance_at(danger: i64, vehicle: i64, value: i64, scale: i64) -> i64 {
    let scaled = Fx::ONE_RAW + value.wrapping_shl(Fx::FRACTION_BITS) / scale;
    let chance = danger.wrapping_mul(scaled) >> Fx::FRACTION_BITS;
    Fx::round_shift(chance.wrapping_mul(vehicle)).clamp(0, Fx::ONE_RAW)
}

/// The signed and in-transit weight unavailable to an aggregate row this week.
pub(crate) fn aggregate_commitments(
    contracts: &ContractTable,
    good_weights: &[i32],
) -> BTreeMap<i32, i64> {
    let mut commitments = BTreeMap::new();
    for shipment in contracts.intermediation.shipments.values() {
        add_weight(
            &mut commitments,
            shipment.carrying_row,
            shipment.reserved_capacity,
        );
    }
    for &id in contracts.aggregate_carriage.keys() {
        let terms = &contracts.intermediation.carriage[&id];
        if !contracts.carriage_progress[&id].departed && terms.status != SettlementStatus::Closed {
            let assignment = &contracts.detailed_carriage[&id];
            let weight =
                i64::from(terms.signed_units) * i64::from(good_weights[assignment.good as usize]);
            add_weight(&mut commitments, assignment.row, weight);
        }
    }
    commitments
}

fn add_weight(commitments: &mut BTreeMap<i32, i64>, row: i32, weight: i64) {
    let reserved = commitments.entry(row).or_insert(0);
    *reserved = reserved.saturating_add(weight.max(0));
}

/// A route followed by an aggregate shipment. The same path determines arrival and raid exposure.
pub(crate) struct AggregateRoute {
    pub roads: Vec<i32>,
    pub weeks: i32,
}

impl AggregateRoute {
    pub(crate) fn between(
        distances: &RoadDistances,
        routes: &RouteTable,
        origin: i32,
        destination: i32,
    ) -> Option<Self> {
        let weeks = distances.turns(origin, destination)?.max(1);
        let roads = distances.path(routes, origin, destination)?;
        Some(Self { roads, weeks })
    }

    /// For a load that was sent when the tables were others, see `RoadDistances::path_under_way`.
    pub(crate) fn under_way(
        distances: &RoadDistances,
        routes: &RouteTable,
        origin: i32,
        destination: i32,
    ) -> Option<Self> {
        Self::between(distances, routes, origin, destination).or_else(|| {
            let roads = distances.path_under_way(routes, origin, destination, 0)?;
            let weeks = |&road: &i32| routes.travel_turns[road as usize];
            let weeks = roads.iter().map(weeks).sum::<i32>().max(1);
            Some(Self { roads, weeks })
        })
    }
}

/// The contracts in progress by carrying row, in contract order. Neither changes while rows move
/// or are paid.
pub(crate) fn carriages_by_row(
    progress: &BTreeMap<i32, CarriageProgress>,
    assignments: &BTreeMap<i32, CarriageAssignment>,
) -> BTreeMap<i32, Vec<i32>> {
    let mut rows = BTreeMap::<_, Vec<_>>::new();
    for &id in progress.keys() {
        rows.entry(assignments[&id].row).or_default().push(id);
    }
    rows
}

/// The dispatch currently attributed to shared row costs.
pub(crate) fn dispatch_evidence(id: i32, progress: &CarriageProgress) -> Option<(i32, i32)> {
    if progress.replacement_departed || progress.replacement_source.is_some() {
        Some((id, progress.replacement_dispatch))
    } else {
        progress.departed.then_some((id, progress.dispatch))
    }
}

/// The final destination of a row's open contracts. Contracts sharing a row share this destination.
pub fn carriage_destination(
    assignments: &BTreeMap<i32, CarriageAssignment>,
    terms: &BTreeMap<i32, CarriageTerms>,
    row: i32,
) -> Option<i32> {
    assignments.iter().find_map(|(&id, assignment)| {
        (assignment.row == row && terms[&id].status != SettlementStatus::Closed)
            .then_some(assignment.destination)
    })
}

/// Remaining units of either title that fit an addition to the current load.
/// Pass the final destination, even when the vehicle is moving through intermediate hops.
pub fn room_for_carriage(
    assigned_destination: Option<i32>,
    destination: i32,
    capacity: CargoCapacity,
    load: (i64, i64),
    unit: (i32, i32),
) -> i32 {
    if destination < 0
        || assigned_destination.is_some_and(|assigned| assigned != destination)
        || load.0 > capacity.max_weight
        || load.1 > capacity.max_size
    {
        return 0;
    }
    capacity.max_additional(load, unit.0, unit.1)
}

/// The total load value for encounter and guard decisions, and the own portion for insurance.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadValues {
    pub total: i64,
    pub own: i64,
}

/// Price the lots of one detailed row in the same currency. Legacy untitled goods belong to
/// that row. An explicit title qualifies as own if the row, its owning group or its employer
/// holds it.
pub fn load_values(
    row: i32,
    group: Option<i32>,
    employer: Option<i32>,
    lots: impl IntoIterator<Item = (i32, CargoLot)>,
    mut unit_price: impl FnMut(i32) -> i64,
) -> LoadValues {
    let mut values = LoadValues { total: 0, own: 0 };
    for (good, lot) in lots {
        let value = unit_price(good).max(0).saturating_mul(i64::from(lot.units));
        let own = lot.title.is_none_or(|(owner, _)| match owner {
            Account::Merchant(owner) => owner == row,
            Account::Group(owner) => Some(owner) == group || Some(owner) == employer,
            _ => false,
        });
        values.total = values.total.saturating_add(value);
        if own {
            values.own = values.own.saturating_add(value);
        }
    }
    values
}

/// A physical loss for one title bucket of one good.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RaidLoss {
    pub contract: Option<i32>,
    pub units: i32,
}

/// Apportion one good's raid loss without mutating cargo. Repeated lots of the same contract
/// share one bucket. Return positive awards in contract order, with uncontracted stock last.
pub fn allocate_raid_loss(
    loss: i32,
    lots: impl IntoIterator<Item = (Option<i32>, i32)>,
) -> Vec<RaidLoss> {
    let mut by_contract = BTreeMap::new();
    for (contract, units) in lots {
        assert!(units >= 0, "negative cargo units");
        *by_contract.entry(contract).or_insert(0i64) += i64::from(units);
    }
    let total: i64 = by_contract.values().sum();
    // A holder has one i32 quantity column per good.
    assert!(total <= i64::from(i32::MAX));
    let loss = i64::from(loss).clamp(0, total);
    if loss == 0 {
        return Vec::new();
    }
    let mut awards: Vec<_> = by_contract
        .into_iter()
        .map(|(contract, units)| {
            let numerator = loss * units;
            let award = RaidLoss {
                contract,
                units: (numerator / total) as i32,
            };
            (award, numerator % total)
        })
        .collect();
    let allocated: i64 = awards.iter().map(|(award, _)| i64::from(award.units)).sum();
    awards.sort_by_key(|(award, remainder)| (Reverse(*remainder), tie_key(award.contract)));
    for (award, _) in awards.iter_mut().take((loss - allocated) as usize) {
        award.units += 1;
    }
    awards.sort_by_key(|(award, _)| tie_key(award.contract));
    awards
        .into_iter()
        .map(|(award, _)| award)
        .filter(|award| award.units > 0)
        .collect()
}

fn tie_key(contract: Option<i32>) -> (bool, Option<i32>) {
    (contract.is_none(), contract)
}

pub(crate) fn expected_raid_loss(units: i32, rates: impl IntoIterator<Item = i64>) -> i32 {
    // Multiply in base 2^16 so even a long path retains the full fractional product.
    let scale = Fx::ONE_RAW as u64;
    let quantity = u64::try_from(units).expect("nonnegative shipment units");
    let mut product = vec![quantity % scale, quantity / scale];
    for rate in rates {
        let surviving = (Fx::ONE_RAW - rate.clamp(0, Fx::ONE_RAW)) as u64;
        let mut carry = 0;
        for digit in &mut product {
            let value = *digit * surviving + carry;
            *digit = value % scale;
            carry = value / scale;
        }
        product.push(carry);
    }
    let (fractional, whole) = product.split_last_chunk::<2>().unwrap();
    let rounded_up = fractional.split_last().is_some_and(|(&top, lower)| {
        top > scale / 2 || top == scale / 2 && lower.iter().any(|&digit| digit != 0)
    });
    // Half a surviving unit rounds down, which rounds half a lost unit away from zero.
    units - (whole[0] + whole[1] * scale + u64::from(rounded_up)) as i32
}

#[cfg(test)]
mod tests;
