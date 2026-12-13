//! Facility-owned loads handled by an employed row without a freight contract.
use super::dispatch::{detailed_load_room, holder_node, validate_intake};
use super::{licensed_for_load, AggregateRoute, CarriageLoad, CarriageMode};
use crate::agents::cargo::merchant_holder;
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use crate::agents::intermediation::{CarriageIntake, SettlementStatus, Shipment};
use crate::agents::merchants::MerchantTraitTable;
use crate::agents::requests::RequestBoard;
use crate::agents::{AgentTable, CargoTable, ContractTable, FacilityTable};
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::NodeTable;
use crate::{SimContext, SimError};
use fes_core::Fx;

pub(crate) fn direct_facility_room(
    ctx: &SimContext,
    row: i32,
    facility: i32,
    origin: i32,
    destination: i32,
    good: i32,
) -> i32 {
    let world = &ctx.world;
    let Some(&group) = world.get::<FacilityTable>().group.get(facility as usize) else {
        return 0;
    };
    let employment = &world.get::<ContractTable>().intermediation.employment;
    if group < 0 || employment.get(&row).is_none_or(|job| job.employer != group) {
        return 0;
    }
    facility_vehicle_room(ctx, row, origin, destination, good)
}

/// Screen the vehicle and route independently of whether the opening hire has executed.
pub(crate) fn facility_vehicle_room(
    ctx: &SimContext,
    row: i32,
    origin: i32,
    destination: i32,
    good: i32,
) -> i32 {
    let world = &ctx.world;
    let agents = world.get::<AgentTable>();
    let at = row as usize;
    let table = world.get::<ContractTable>();
    if agents.node.get(at) != Some(&origin)
        || agents.owner[at] != OWNER_NPC
        || agents.mode[at] != MODE_AUTOMATED
        || agents.destination[at] >= 0
        || origin == destination
        || origin as usize >= ctx.services.get::<NodeTable>().count()
        || world.get::<RequestBoard>().lot_of(row).is_some()
        || table.custody.pending_rows.contains_key(&row)
        || table.detailed_carriage.iter().any(|(&id, assignment)| {
            assignment.row == row
                && table.intermediation.carriage[&id].status != SettlementStatus::Closed
        })
        || table
            .intermediation
            .agencies
            .values()
            .any(|terms| terms.agent_row == row && terms.closed_turn.is_none())
        || validate_intake(ctx, destination, good, CarriageIntake::MarketShelf).is_err()
    {
        return 0;
    }
    let cargo = world.get::<CargoTable>();
    let holder = merchant_holder(row);
    if cargo.holder.contains(&holder) {
        return 0;
    }
    let Some(route) =
        AggregateRoute::between(ctx.services.get(), ctx.services.get(), origin, destination)
    else {
        return 0;
    };
    let load = CarriageLoad {
        shipper: Account::Merchant(row),
        source_holder: holder,
        origin,
        destination,
        intake: CarriageIntake::MarketShelf,
        good,
        units: 1,
        unit_value: 0,
        latest_deadline: i32::MAX,
    };
    let routes = ctx.services.get::<crate::world::RouteTable>();
    if route.roads.iter().any(|&road| {
        !licensed_for_load(
            ctx,
            row,
            CarriageLoad {
                origin: routes.from[road as usize],
                destination: routes.to[road as usize],
                ..load
            },
        )
    }) {
        return 0;
    }
    if CarriageMode::for_row(ctx, row) == Some(CarriageMode::Detailed) {
        return detailed_load_room(ctx, row, destination, good);
    }
    let config = &ctx.services.database.config;
    let traits = MerchantTraitTable::new(config);
    let max_weight = config.merchant_max_weight[agents.scale[at] as usize];
    let capacity =
        config.merchant_vehicle_capacity[agents.vehicle[at] as usize].mul_int(Fx::mul_int_raw(
            max_weight,
            traits.capacity_raw[agents.trait_id[at] as usize],
        ));
    let unit_weight = i64::from(world.get::<MarketStore>().good_weight[good as usize]);
    let room = if unit_weight > 0 {
        capacity / unit_weight
    } else {
        i64::from(i32::MAX)
    };
    room.clamp(0, i64::from(i32::MAX)) as i32
}

/// Dispatch the staged facility-title stock to the named market.
pub(crate) fn dispatch_facility_direct(
    ctx: &mut SimContext,
    row: i32,
    facility: i32,
    source_holder: i32,
    destination: i32,
    good: i32,
    units: i32,
) -> Result<(), SimError> {
    let at = row as usize;
    let turn = ctx.turn();
    let origin = *ctx
        .world
        .get::<AgentTable>()
        .node
        .get(at)
        .ok_or_else(|| invalid("unknown facility carrying row"))?;
    let owner = Account::Facility(facility);
    let holder = merchant_holder(row);
    if units <= 0
        || direct_facility_room(ctx, row, facility, origin, destination, good) < units
        || holder_node(&ctx.world, source_holder) != Some(origin)
        || ctx
            .world
            .get::<CargoTable>()
            .available_title(source_holder, good, owner)
            < units
    {
        return Err(invalid(
            "facility stock or vehicle unavailable for dispatch",
        ));
    }
    let route =
        AggregateRoute::between(ctx.services.get(), ctx.services.get(), origin, destination)
            .expect("screened facility route");
    let aggregate = CarriageMode::for_row(ctx, row) == Some(CarriageMode::Aggregate);
    let first_turn = turn
        .checked_add(1)
        .ok_or_else(|| invalid("facility departure turn overflows"))?;
    let arrival_turn = first_turn
        .checked_add(route.weeks)
        .ok_or_else(|| invalid("facility arrival turn overflows"))?;
    let weight =
        i64::from(ctx.world.get::<MarketStore>().good_weight[good as usize]) * i64::from(units);
    let state = &mut ctx.world.get_mut::<ContractTable>().intermediation;
    if state.next_contract_id < 0 || state.next_contract_id == i32::MAX {
        return Err(invalid("cannot allocate facility shipment ID"));
    }
    let dispatch = state.allocate_contract_id();
    let previous = state.shipments.insert(
        dispatch,
        Shipment {
            contract: Shipment::DIRECT_FACILITY,
            lot: dispatch,
            owner,
            facility_title: Some(facility),
            agency: None,
            carrying_row: row,
            weight,
            dispatch_turn: turn,
            arrival_turn,
            reserved_capacity: weight,
            units,
            loss_applied: 0,
        },
    );
    assert!(previous.is_none());
    let cargo = ctx.world.get_mut::<CargoTable>();
    for lot in cargo.take_available_title(source_holder, good, owner, units) {
        cargo.add_lot(
            holder,
            good,
            lot.with_delivery_title(owner).with_loading_node(origin),
        );
    }
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.destination[at] = destination;
    // Both pre-movement markers precede a physical arrival from the next Agents pass.
    // Retain the dispatch mode if the next turn reclassifies the row's detailed status.
    agents.arrival_turn[at] = if aggregate { first_turn } else { turn };
    Ok(())
}

fn invalid(message: &str) -> SimError {
    SimError::Invalid(message.into())
}
