//! Facility-owned loads handled by an employed row without a freight contract.
use super::dispatch::{detailed_load_room_with_inputs, holder_node, validate_intake};
use super::market_load::stage_titled_cargo;
use super::quote::inputs::capacity_with_traits;
use super::{licensed_for_load, AggregateRoute, CarriageLoad, CarriageMode, CarriageQuoteInputs};
use crate::agents::cargo::merchant_holder;
use crate::agents::facilities::{MODE_AUTOMATED, OWNER_NPC};
use crate::agents::intermediation::relocation::row_is_committed;
use crate::agents::intermediation::{CarriageIntake, SettlementStatus, Shipment};
use crate::agents::merchants::exits::dormancy::rests;
use crate::agents::merchants::MerchantTraitTable;
use crate::agents::requests::RequestBoard;
use crate::agents::{AgentTable, CargoTable, ContractTable, FacilityTable};
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::type_map::IntMap;
use crate::world::NodeTable;
use crate::{SimContext, SimError};

pub(crate) fn direct_facility_room(
    ctx: &SimContext,
    row: i32,
    facility: i32,
    origin: i32,
    destination: i32,
    good: i32,
) -> i32 {
    direct_facility_room_with_inputs(ctx, row, facility, origin, destination, good, None)
}

pub(crate) fn direct_facility_room_with_inputs(
    ctx: &SimContext,
    row: i32,
    facility: i32,
    origin: i32,
    destination: i32,
    good: i32,
    inputs: Option<&CarriageQuoteInputs>,
) -> i32 {
    if !employed_by_facility_group(ctx, row, facility) {
        return 0;
    }
    facility_vehicle_room_with_inputs(ctx, row, origin, destination, good, inputs, false)
}

fn employed_by_facility_group(ctx: &SimContext, row: i32, facility: i32) -> bool {
    let world = &ctx.world;
    let Some(&group) = world.get::<FacilityTable>().group.get(facility as usize) else {
        return false;
    };
    let employment = &world.get::<ContractTable>().intermediation.employment;
    group >= 0
        && employment
            .get(&row)
            .is_some_and(|job| job.employer == group)
}

/// Screen the vehicle and route independently of whether the opening hire has executed.
pub(crate) fn facility_vehicle_room(
    ctx: &SimContext,
    row: i32,
    origin: i32,
    destination: i32,
    good: i32,
) -> i32 {
    facility_vehicle_room_with_inputs(ctx, row, origin, destination, good, None, false)
}

impl CarriageQuoteInputs {
    pub(crate) fn facility_vehicle_room(
        &self,
        ctx: &SimContext,
        row: i32,
        origin: i32,
        destination: i32,
        good: i32,
    ) -> i32 {
        facility_vehicle_room_with_inputs(ctx, row, origin, destination, good, Some(self), false)
    }

    /// Price a row ready to resume service at a proposed home after relocation.
    pub(crate) fn projected_vehicle_room(
        &self,
        ctx: &SimContext,
        row: i32,
        home: i32,
        destination: i32,
        good: i32,
    ) -> i32 {
        facility_vehicle_room_with_inputs(ctx, row, home, destination, good, Some(self), true)
    }
}

fn facility_vehicle_room_with_inputs(
    ctx: &SimContext,
    row: i32,
    origin: i32,
    destination: i32,
    good: i32,
    inputs: Option<&CarriageQuoteInputs>,
    projected: bool,
) -> i32 {
    if !vehicle_available(ctx, row, origin, inputs, projected) {
        return 0;
    }
    available_vehicle_room(ctx, row, origin, destination, good, inputs, projected)
}

/// The screens that hold for every destination and good the row could carry from `origin`.
fn vehicle_available(
    ctx: &SimContext,
    row: i32,
    origin: i32,
    inputs: Option<&CarriageQuoteInputs>,
    projected: bool,
) -> bool {
    let world = &ctx.world;
    let table = world.get::<ContractTable>();
    if !vehicle_ready(ctx, row, origin, projected)
        || origin as usize >= ctx.services.get::<NodeTable>().count()
        || world.get::<RequestBoard>().lot_of(row).is_some()
        || rests(world, row)
    {
        return false;
    }
    let holder = merchant_holder(row);
    let busy = inputs.map_or_else(
        || {
            table.detailed_carriage.iter().any(|(&id, assignment)| {
                assignment.row == row
                    && table.intermediation.carriage[&id].status != SettlementStatus::Closed
            }) || table
                .intermediation
                .agencies
                .values()
                .any(|terms| terms.agent_row == row && terms.closed_turn.is_none())
                || world.get::<CargoTable>().holders().contains(&holder)
        },
        |inputs| inputs.has_carriage_or_agency(row) || inputs.carries_cargo(ctx, row),
    );
    !busy
}

/// Room on a row that passed `vehicle_available` at `origin`.
fn available_vehicle_room(
    ctx: &SimContext,
    row: i32,
    origin: i32,
    destination: i32,
    good: i32,
    inputs: Option<&CarriageQuoteInputs>,
    projected: bool,
) -> i32 {
    let world = &ctx.world;
    if origin == destination
        || validate_intake(ctx, destination, good, CarriageIntake::MarketShelf).is_err()
    {
        return 0;
    }
    let Some(route) = super::quote::route_between(ctx, origin, destination, inputs) else {
        return 0;
    };
    let load = CarriageLoad {
        shipper: Account::Merchant(row),
        source_holder: merchant_holder(row),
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
    let mode = if projected {
        CarriageMode::at_location(ctx, origin, origin)
    } else {
        CarriageMode::for_row(ctx, row).expect("screened row")
    };
    if mode == CarriageMode::Detailed {
        return detailed_load_room_with_inputs(ctx, row, destination, good, inputs);
    }
    let config = &ctx.services.database.config;
    let capacity = inputs.map_or_else(
        || capacity_with_traits(ctx, row, &MerchantTraitTable::new(config)).max_weight,
        |inputs| inputs.capacity(ctx, row).max_weight,
    );
    let unit_weight = i64::from(world.get::<MarketStore>().good_weight[good as usize]);
    let room = if unit_weight > 0 {
        capacity / unit_weight
    } else {
        i64::from(i32::MAX)
    };
    room.clamp(0, i64::from(i32::MAX)) as i32
}

/// Rooms one read-only pass has already screened. The owner clears it whenever
/// contracts, cargo or carrying rows change.
#[derive(Default)]
pub(crate) struct FacilityRoomMemo {
    available: IntMap<(i32, i32), bool>,
    rooms: IntMap<(i32, i32, i32), Vec<(i32, i32)>>,
}

impl FacilityRoomMemo {
    pub(crate) fn clear(&mut self) {
        self.available.clear();
        self.rooms.clear();
    }

    /// `direct_facility_room_with_inputs`; employment is read live.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn direct_room(
        &mut self,
        ctx: &SimContext,
        row: i32,
        facility: i32,
        origin: i32,
        destination: i32,
        good: i32,
        inputs: Option<&CarriageQuoteInputs>,
    ) -> i32 {
        if !employed_by_facility_group(ctx, row, facility) {
            return 0;
        }
        self.vehicle_room(ctx, row, origin, destination, good, inputs)
    }

    /// `facility_vehicle_room`. Only rows that pass the origin screen keep rooms.
    pub(crate) fn vehicle_room(
        &mut self,
        ctx: &SimContext,
        row: i32,
        origin: i32,
        destination: i32,
        good: i32,
        inputs: Option<&CarriageQuoteInputs>,
    ) -> i32 {
        let available = *self
            .available
            .entry((row, origin))
            .or_insert_with(|| vehicle_available(ctx, row, origin, inputs, false));
        let room = if available {
            let rooms = self.rooms.entry((row, origin, good)).or_default();
            match rooms.iter().find(|&&(to, _)| to == destination) {
                Some(&(_, room)) => room,
                None => {
                    let room =
                        available_vehicle_room(ctx, row, origin, destination, good, inputs, false);
                    rooms.push((destination, room));
                    room
                }
            }
        } else {
            0
        };
        #[cfg(feature = "testing")]
        assert_eq!(
            room,
            facility_vehicle_room_with_inputs(ctx, row, origin, destination, good, inputs, false),
            "stale facility room for row {row} from {origin} to {destination}, good {good}"
        );
        room
    }
}

fn vehicle_ready(ctx: &SimContext, row: i32, origin: i32, projected: bool) -> bool {
    let agents = ctx.world.get::<AgentTable>();
    let at = row as usize;
    at < agents.count()
        && agents.owner[at] == OWNER_NPC
        && agents.mode[at] == MODE_AUTOMATED
        && (projected
            || (agents.node[at] == origin
                && agents.destination[at] < 0
                && !row_is_committed(&ctx.world, row)))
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
            .probed(ctx.world.probe())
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
        stage_titled_cargo(cargo, holder, good, lot, owner, None, Some(origin));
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
