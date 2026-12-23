//! Sign a preagreed detailed carriage shipment and load the shipper's original stock.
use super::market_load::stage_market_lots;
use super::quote::{licensed_for_load, CarriageLoad};
use super::{aggregate_commitments, carriage_destination, room_for_carriage, AggregateRoute};
use crate::agents::cargo::{
    guild_hall_of, merchant_holder, warehouse_holder, CargoCapacity, PLAYER_CART,
};
use crate::agents::facilities::MODE_AUTOMATED;
use crate::agents::groups::{business_blocked, KIND_CARRIER, KIND_GUILD, KIND_TRADING_COMPANY};
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::intermediation::{
    AggregateCarriage, CarriageAssignment, CarriageIntake, CarriageProgress, CarriageTerms, Escrow,
    LoadingState, RiskTerms, SettlementStatus,
};
use crate::agents::merchants::MerchantTraitTable;
use crate::agents::requests::RequestBoard;
use crate::agents::{
    AgentTable, CargoTable, ContractTable, FacilityTable, GroupTable, InputStore, LodState,
    PlayerState,
};
use crate::economy::{markets::LotFill, MarketStore};
use crate::stats::{transfer, Account, TransferKind};
use crate::world::{node_currency, NodeTable, RoadDistances, RouteTable, WorldState};
use crate::{SimContext, SimError};
use fes_core::{Fx, SimDetail};

/// Agreed terms for one shipment. The carrier group supplies the named carrying row.
/// Naming `MarketShelf` authorizes consignment at the final destination.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetailedOrder {
    pub shipper: Account,
    pub carrier: i32,
    pub row: i32,
    pub source_holder: i32,
    pub destination: i32,
    pub intake: CarriageIntake,
    pub good: i32,
    pub units: i32,
    pub unit_price: i64,
    pub freight: i64,
    pub risk: RiskTerms,
}

/// Sign and fund an order, leaving its original stock in the carrier row's custody.
/// The actual dispatch validates that row's licences and retains the signed obligation.
pub fn sign_detailed(ctx: &mut SimContext, order: DetailedOrder) -> Result<i32, SimError> {
    sign(ctx, order, false, None)
}

/// Reserve signed stock at the origin for an aggregate dispatch and deposit its freight.
pub fn sign_aggregate(ctx: &mut SimContext, order: DetailedOrder) -> Result<i32, SimError> {
    sign(ctx, order, true, None)
}

pub(super) fn screen_order(
    ctx: &SimContext,
    order: &DetailedOrder,
    aggregate: bool,
) -> Result<(i32, i32), SimError> {
    let signing = preflight(ctx, order, aggregate, order.shipper, false, true)?;
    Ok((signing.deadline, signing.currency))
}

/// Check a draft opening facility leg before its output exists. Signing always checks title.
pub(super) fn screen_opening_facility_order(
    ctx: &SimContext,
    order: &DetailedOrder,
    aggregate: bool,
) -> Option<(i32, i32)> {
    if ctx.turn() != 0
        || !matches!(order.shipper, Account::Facility(_))
        || order.intake != CarriageIntake::MarketShelf
        || super::quote::facility_market_node(order.source_holder).is_none()
    {
        return None;
    }
    let signing = preflight(ctx, order, aggregate, order.shipper, false, false).ok()?;
    Some((signing.deadline, signing.currency))
}

pub(crate) fn screen_agency_leg(
    ctx: &SimContext,
    order: &DetailedOrder,
    aggregate: bool,
    owner: Account,
    own_vehicle: bool,
) -> Result<(i32, i32), SimError> {
    let signing = preflight_agency_leg(ctx, order, aggregate, owner, own_vehicle)?;
    Ok((signing.deadline, signing.currency))
}

/// Attach one transport leg to a signed agency agreement and stage the original title.
pub(crate) fn sign_agency_leg(
    ctx: &mut SimContext,
    order: DetailedOrder,
    aggregate: bool,
    agency: i32,
    owner: Account,
    own_vehicle: bool,
    market_fill: Option<LotFill>,
) -> Result<i32, SimError> {
    validate_market_fill(&order, owner, market_fill)?;
    let signing = preflight_agency_leg(ctx, &order, aggregate, owner, own_vehicle)?;
    let contracts = ctx.world.get::<ContractTable>();
    let valid_agreement = contracts
        .intermediation
        .agencies
        .get(&agency)
        .zip(contracts.agency_shelf.get(&agency))
        .is_some_and(|(terms, shelf)| {
            terms.signed_turn == ctx.turn()
                && terms.closed_turn.is_none()
                && terms.loading == LoadingState::Pending
                && terms.transport_contract.is_none()
                && terms.consignor == owner
                && terms.custodian == order.shipper
                && terms.destination == order.destination
                && terms.original_units == order.units
                && terms.eta
                    == signing.deadline - order.risk.deadline_margin
                        + i32::from(
                            super::quote::facility_market_node(order.source_holder).is_some(),
                        )
                && shelf.good == order.good
                && shelf.arrived.is_none()
        });
    if !valid_agreement {
        return Err(invalid("carriage order does not match the signed agency"));
    }
    Ok(stage(
        ctx,
        order,
        aggregate,
        owner,
        Some(agency),
        signing,
        market_fill,
    ))
}

fn preflight_agency_leg(
    ctx: &SimContext,
    order: &DetailedOrder,
    aggregate: bool,
    owner: Account,
    own_vehicle: bool,
) -> Result<Signing, SimError> {
    let carrier = Account::Group(order.carrier);
    let trading_company = matches!(order.shipper, Account::Group(id)
        if ctx.world.get::<GroupTable>().kind.get(id as usize) == Some(&KIND_TRADING_COMPANY));
    if !trading_company
        || order.intake != CarriageIntake::MarketShelf
        || owner == order.shipper
        || owner == carrier
        || own_vehicle != (order.shipper == carrier)
        || own_vehicle && (order.freight != 0 || order.risk != RiskTerms::default())
    {
        return Err(invalid("invalid agency carrier or intake"));
    }
    let signing = preflight(ctx, order, aggregate, owner, own_vehicle, true)?;
    let load = CarriageLoad {
        shipper: order.shipper,
        source_holder: order.source_holder,
        origin: signing.source,
        destination: order.destination,
        intake: order.intake,
        good: order.good,
        units: order.units,
        unit_value: order.unit_price,
        latest_deadline: signing.deadline,
    };
    if !licensed_for_load(ctx, order.row, load) || agency_destination_conflict(ctx, order) {
        return Err(invalid(
            "agency carrying row lacks a licence or has another destination",
        ));
    }
    Ok(signing)
}

pub(super) fn sign(
    ctx: &mut SimContext,
    order: DetailedOrder,
    aggregate: bool,
    market_fill: Option<LotFill>,
) -> Result<i32, SimError> {
    let owner = order.shipper;
    validate_market_fill(&order, owner, market_fill)?;
    let signing = preflight(ctx, &order, aggregate, owner, false, true)?;
    Ok(stage(
        ctx,
        order,
        aggregate,
        owner,
        None,
        signing,
        market_fill,
    ))
}

fn validate_market_fill(
    order: &DetailedOrder,
    owner: Account,
    market_fill: Option<LotFill>,
) -> Result<(), SimError> {
    if market_fill.is_some_and(|fill| {
        super::quote::facility_market_node(order.source_holder).is_none()
            || fill.owner != owner
            || fill.units != order.units
            || fill.agency.is_some()
    }) {
        return Err(invalid("market lot does not match the carriage order"));
    }
    Ok(())
}

fn stage(
    ctx: &mut SimContext,
    order: DetailedOrder,
    aggregate: bool,
    owner: Account,
    agency: Option<i32>,
    signing: Signing,
    market_fill: Option<LotFill>,
) -> i32 {
    let table = ctx.world.get_mut::<ContractTable>();
    let state = &mut table.intermediation;
    let id = state.allocate_contract_id();
    let replacement_dispatch = state.allocate_contract_id();
    state.escrows.insert(
        id,
        Escrow {
            principal: order.shipper,
            currency: signing.currency,
            node: signing.principal_node,
            balance: 0,
        },
    );
    state
        .carriage
        .insert(id, signed_terms(&order, &signing, id, owner, aggregate));
    table.detailed_carriage.insert(
        id,
        CarriageAssignment {
            row: order.row,
            destination: order.destination,
            good: order.good,
            deadline_value: None,
            replacement_losses: Vec::new(),
        },
    );
    table.carriage_progress.insert(
        id,
        CarriageProgress::new(order.intake, id, replacement_dispatch),
    );
    let holder = if aggregate && market_fill.is_none() {
        order.source_holder
    } else {
        merchant_holder(order.row)
    };
    if aggregate {
        table.aggregate_carriage.insert(
            id,
            AggregateCarriage {
                source_holder: holder,
                origin: signing.source,
                replacement_ready: None,
            },
        );
    }
    if let Some(agency) = agency {
        let terms = state.agencies.get_mut(&agency).expect("signed agency");
        terms.transport_contract = Some(id);
        terms.carrying_row = Some(order.row);
        if !aggregate {
            terms.loading = LoadingState::Loaded;
        }
    }
    fund(ctx, &order, id);
    let cargo = ctx.world.get_mut::<CargoTable>();
    let loading_node = (!aggregate).then_some(signing.source);
    if let Some(fill) = market_fill {
        stage_market_lots(cargo, holder, order.good, id, loading_node, [fill]);
    } else {
        for lot in cargo.take_available_title(order.source_holder, order.good, owner, order.units) {
            let titled = lot.with_carriage_title(owner, id, false);
            cargo.add_lot(
                holder,
                order.good,
                loading_node.map_or(titled, |node| titled.with_loading_node(node)),
            );
        }
    }
    id
}

pub(super) fn signed_terms(
    order: &DetailedOrder,
    signing: &Signing,
    id: i32,
    owner: Account,
    aggregate: bool,
) -> CarriageTerms {
    CarriageTerms {
        shipper: order.shipper,
        carrier: Account::Group(order.carrier),
        owner,
        custodian: if aggregate {
            order.shipper
        } else {
            Account::Merchant(order.row)
        },
        lot: id,
        signed_units: order.units,
        delivered_units: 0,
        losses: Vec::new(),
        allowance_units: (i64::from(order.units) * i64::from(order.risk.allowance_permille) / 1_000)
            as i32,
        deadline_turn: signing.deadline,
        replacement_deadline_turn: signing.replacement_deadline,
        unit_price: order.unit_price,
        freight: order.freight,
        currency: signing.currency,
        risk: order.risk.clone(),
        replacement: None,
        penalty: 0,
        status: SettlementStatus::Open,
        settlements: Vec::new(),
        closed_turn: None,
    }
}

fn fund(ctx: &mut SimContext, order: &DetailedOrder, id: i32) {
    if order.freight > 0 {
        let start = ctx.world.journal.records().len();
        let deposit = transfer(
            &mut ctx.world,
            order.shipper,
            Account::ContractEscrow(id),
            order.freight,
            TransferKind::InternalFunding,
        );
        assert_eq!(deposit, order.freight, "preflight escrow funding");
        let end = ctx.world.journal.records().len();
        ctx.world.journal.link_carriage(start..end, &[(id, id)]);
    }
}

pub(super) struct Signing {
    pub(super) source: i32,
    pub(super) principal_node: i32,
    pub(super) currency: i32,
    pub(super) deadline: i32,
    pub(super) replacement_deadline: i32,
}

fn preflight(
    ctx: &SimContext,
    order: &DetailedOrder,
    aggregate: bool,
    owner: Account,
    own_vehicle: bool,
    require_title: bool,
) -> Result<Signing, SimError> {
    let world = &ctx.world;
    validate_new_order(world, order, owner)?;
    let source = carrier_source(ctx, order.row, order.carrier, aggregate)?;

    validate_intake(ctx, order.destination, order.good, order.intake)?;
    let nodes = ctx.services.get::<NodeTable>();
    if (source as usize) >= nodes.count() || source == order.destination {
        return Err(invalid("invalid loading node for the carriage route"));
    }
    let travel = carriage_weeks(ctx, source, order.destination, aggregate)
        .ok_or_else(|| invalid("no carriage route to the intake"))?;
    let deadline = ctx
        .turn()
        .checked_add(travel)
        .and_then(|turn| turn.checked_add(order.risk.deadline_margin))
        .ok_or_else(|| invalid("carriage deadline overflows"))?;
    let replacement_deadline = deadline
        .checked_add(order.risk.replacement_weeks)
        .ok_or_else(|| invalid("carriage replacement deadline overflows"))?;

    let cargo = world.get::<CargoTable>();
    if order.source_holder == merchant_holder(order.row)
        || holder_node(world, order.source_holder) != Some(source)
        || require_title
            && cargo.available_title(order.source_holder, order.good, owner) < order.units
    {
        return Err(invalid(
            "shipper does not have the available stock at the source",
        ));
    }
    let room = if aggregate {
        aggregate_load_room(ctx, order)
    } else {
        detailed_load_room(ctx, order.row, order.destination, order.good)
    };
    if room < order.units {
        return Err(invalid(
            "shared carrying row has insufficient room or another destination",
        ));
    }

    let legal_shipper = matches!(
        order.shipper,
        Account::Households(_)
            | Account::Merchant(_)
            | Account::Facility(_)
            | Account::Group(_)
            | Account::Player(_)
    );
    if !legal_shipper
        || !own_vehicle && order.shipper == Account::Group(order.carrier)
        || order
            .shipper
            .spendable(world)
            .is_none_or(|cash| cash.max(0) < order.freight)
    {
        return Err(invalid("shipper cannot fund the carriage escrow"));
    }
    let principal_node = order.shipper.node(world);
    let table = world.get::<ContractTable>();
    if (principal_node as usize) >= nodes.count()
        || !(0..=i32::MAX - 2).contains(&table.intermediation.next_contract_id)
    {
        return Err(invalid("cannot allocate carriage escrow and dispatch IDs"));
    }
    Ok(Signing {
        source,
        principal_node,
        currency: node_currency(nodes, principal_node),
        deadline,
        replacement_deadline,
    })
}

fn validate_new_order(
    world: &WorldState,
    order: &DetailedOrder,
    owner: Account,
) -> Result<(), SimError> {
    if order.units <= 0
        || order.unit_price < 0
        || order.freight < 0
        || !(0..=1_000).contains(&order.risk.allowance_permille)
        || order.risk.deadline_margin < 0
        || order.risk.replacement_weeks < 0
        || order.risk.weekly_penalty_permille < 0
    {
        return Err(invalid(
            "invalid detailed carriage quantity, money or risk terms",
        ));
    }
    if [owner, order.shipper, Account::Group(order.carrier)]
        .into_iter()
        .any(|actor| business_blocked(world, actor))
    {
        return Err(invalid("a party is closed to new carriage"));
    }
    Ok(())
}

pub(super) fn carriage_weeks(
    ctx: &SimContext,
    source: i32,
    destination: i32,
    aggregate: bool,
) -> Option<i32> {
    let roads = ctx.services.get::<RoadDistances>();
    if aggregate {
        return AggregateRoute::between(
            roads,
            ctx.services.get::<RouteTable>(),
            source,
            destination,
        )
        .map(|route| route.weeks);
    }
    roads.turns(source, destination).filter(|&weeks| weeks > 0)
}

pub(super) fn carrier_source(
    ctx: &SimContext,
    row: i32,
    carrier: i32,
    aggregate: bool,
) -> Result<i32, SimError> {
    let world = &ctx.world;
    let agents = world.get::<AgentTable>();
    let at = row as usize;
    let source = agents
        .node
        .get(at)
        .copied()
        .ok_or_else(|| invalid("unknown carrying row"))?;
    let detail = &ctx.services.get::<LodState>().detail;
    let table = world.get::<ContractTable>();
    if agents.mode[at] != MODE_AUTOMATED
        || agents.destination[at] >= 0
        || table.custody.pending_rows.contains_key(&row)
        || aggregate
            == [source, agents.home[at]]
                .into_iter()
                .any(|node| detail.get(node as usize) == Some(&(SimDetail::Detailed as u8)))
        || !matches!(
            world.get::<GroupTable>().kind.get(carrier as usize),
            Some(&(KIND_TRADING_COMPANY | KIND_CARRIER))
        )
        || payroll_employer(world, row) != Some(carrier)
        || world.get::<RequestBoard>().lot_of(row).is_some()
    {
        return Err(invalid("row is unavailable to the named carrier"));
    }
    if table.detailed_carriage.iter().any(|(&id, assignment)| {
        let terms = &table.intermediation.carriage[&id];
        assignment.row == row
            && terms.status != SettlementStatus::Closed
            && (terms.carrier != Account::Group(carrier)
                || table.aggregate_carriage.contains_key(&id) != aggregate)
    }) {
        return Err(invalid("carrying row is committed to another carrier"));
    }
    Ok(source)
}

pub(super) fn aggregate_load_room(ctx: &SimContext, order: &DetailedOrder) -> i32 {
    let world = &ctx.world;
    let agents = world.get::<AgentTable>();
    let markets = world.get::<MarketStore>();
    let table = world.get::<ContractTable>();
    let row = order.row as usize;
    let commitments = aggregate_commitments(table, &markets.good_weight);
    let reserved = commitments.get(&order.row).copied().unwrap_or(0);
    let config = &ctx.services.database.config;
    let traits = MerchantTraitTable::new(config);
    let capacity =
        config.merchant_vehicle_capacity[agents.vehicle[row] as usize].mul_int(Fx::mul_int_raw(
            config.merchant_max_weight[agents.scale[row] as usize],
            traits.capacity_raw[agents.trait_id[row] as usize],
        ));
    let good = order.good as usize;
    let unit = i64::from(markets.good_weight[good]);
    let cargo = world.get::<CargoTable>();
    let holder = merchant_holder(order.row);
    let own_weight: i64 = cargo
        .collect_owned(holder)
        .into_iter()
        .map(|(good, units)| i64::from(markets.good_weight[good as usize]) * i64::from(units))
        .sum();
    let free = capacity
        .saturating_sub(reserved)
        .saturating_sub(own_weight)
        .max(0);
    let pending: i64 = table
        .aggregate_carriage
        .iter()
        .filter(|&(&id, stage)| {
            let assignment = &table.detailed_carriage[&id];
            // Stock on the carrying holder already occupies its quantity column.
            stage.source_holder != holder
                && assignment.row == order.row
                && assignment.good == order.good
                && !table.carriage_progress[&id].departed
                && table.intermediation.carriage[&id].status != SettlementStatus::Closed
        })
        .map(|(&id, _)| i64::from(table.intermediation.carriage[&id].signed_units))
        .sum();
    let quantity_room = (i64::from(cargo.quantity_room(holder, order.good)) - pending).max(0);
    quantity_room.min(if unit > 0 { free / unit } else { quantity_room }) as i32
}

fn agency_destination_conflict(ctx: &SimContext, order: &DetailedOrder) -> bool {
    let table = ctx.world.get::<ContractTable>();
    carriage_destination(
        &table.detailed_carriage,
        &table.intermediation.carriage,
        order.row,
    )
    .is_some_and(|destination| destination != order.destination)
}

/// Available units on the named row for an agency shipment to this destination.
pub(crate) fn agency_leg_room(ctx: &SimContext, order: &DetailedOrder, aggregate: bool) -> i32 {
    if !aggregate {
        return detailed_load_room(ctx, order.row, order.destination, order.good);
    }
    if (order.row as usize) >= ctx.world.get::<AgentTable>().count()
        || (order.good as usize) >= ctx.world.get::<MarketStore>().good_weight.len()
        || agency_destination_conflict(ctx, order)
    {
        return 0;
    }
    aggregate_load_room(ctx, order)
}

pub(crate) fn validate_intake(
    ctx: &SimContext,
    destination: i32,
    good: i32,
    intake: CarriageIntake,
) -> Result<(), SimError> {
    let markets = ctx.world.get::<MarketStore>();
    if (destination as usize) >= ctx.services.get::<NodeTable>().count()
        || (good as usize) >= markets.good_weight.len()
    {
        return Err(invalid("unknown carriage destination or good"));
    }
    let facility_at_destination = |facility: i32| {
        let facilities = ctx.world.get::<FacilityTable>();
        let id = facility as usize;
        facilities.node.get(id) == Some(&destination) && facilities.level[id] > 0
    };
    let has_cell = match intake {
        CarriageIntake::FacilityInput(facility) => {
            facility_at_destination(facility)
                && ctx
                    .world
                    .get::<InputStore>()
                    .slots(facility as usize)
                    .iter()
                    .any(|slot| slot.good == good)
        }
        CarriageIntake::FacilityWarehouse(facility) => facility_at_destination(facility),
        CarriageIntake::MarketShelf => markets.try_find_cell(destination as usize, good).is_some(),
    };
    if !has_cell {
        return Err(invalid(
            "carriage intake cannot receive this good at the destination",
        ));
    }
    Ok(())
}

/// Remaining units for a detailed load of either title, including the same-good quantity limit.
pub fn detailed_load_room(ctx: &SimContext, row: i32, destination: i32, good: i32) -> i32 {
    let agents = ctx.world.get::<AgentTable>();
    let at = row as usize;
    let markets = ctx.world.get::<MarketStore>();
    if at >= agents.count()
        || (good as usize) >= markets.good_weight.len()
        || (destination as usize) >= ctx.services.get::<NodeTable>().count()
    {
        return 0;
    }
    let cargo = ctx.world.get::<CargoTable>();
    let holder = merchant_holder(row);
    let load = cargo.load_of(holder, &markets.good_weight, &markets.good_size);
    let table = ctx.world.get::<ContractTable>();
    let assigned = carriage_destination(
        &table.detailed_carriage,
        &table.intermediation.carriage,
        row,
    )
    .or_else(|| (agents.destination[at] >= 0).then_some(agents.destination[at]));
    let config = &ctx.services.database.config;
    let traits = MerchantTraitTable::new(config);
    let level = agents.scale[at] as usize;
    let trait_capacity = traits.capacity_raw[agents.trait_id[at] as usize];
    let factor = config.merchant_vehicle_capacity[agents.vehicle[at] as usize];
    let scaled = |limit| factor.mul_int(Fx::mul_int_raw(limit, trait_capacity));
    let capacity = CargoCapacity {
        max_weight: scaled(config.merchant_max_weight[level]),
        max_size: scaled(config.merchant_max_size[level]),
    };
    let unit = (
        markets.good_weight[good as usize],
        markets.good_size[good as usize],
    );
    room_for_carriage(assigned, destination, capacity, load, unit)
        .min(cargo.quantity_room(holder, good))
}

/// Load already-owned stock onto a stationary row committed to this destination.
pub fn load_own_detailed(
    ctx: &mut SimContext,
    row: i32,
    source_holder: i32,
    destination: i32,
    good: i32,
    units: i32,
    owner: Account,
) -> Result<(), SimError> {
    let world = &ctx.world;
    let agents = world.get::<AgentTable>();
    let at = row as usize;
    let source = agents
        .node
        .get(at)
        .copied()
        .ok_or_else(|| invalid("unknown carrying row"))?;
    let holder = merchant_holder(row);
    let table = world.get::<ContractTable>();
    if units <= 0
        || agents.mode[at] != MODE_AUTOMATED
        || agents.destination[at] >= 0
        || source == destination
        || source_holder == holder
        || carriage_destination(
            &table.detailed_carriage,
            &table.intermediation.carriage,
            row,
        ) != Some(destination)
        || detailed_load_room(ctx, row, destination, good) < units
    {
        return Err(invalid(
            "own cargo requires room on a row committed to the destination",
        ));
    }
    let own = match owner {
        Account::Merchant(id) => id == row,
        Account::Group(id) if id >= 0 => {
            agents.group[at] == id || payroll_employer(world, row) == Some(id)
        }
        _ => false,
    };
    if !own
        || holder_node(world, source_holder) != Some(source)
        || world
            .get::<CargoTable>()
            .available_title(source_holder, good, owner)
            < units
    {
        return Err(invalid(
            "carrying row's own stock is unavailable at the source",
        ));
    }
    let cargo = ctx.world.get_mut::<CargoTable>();
    for lot in cargo.take_available_title(source_holder, good, owner, units) {
        cargo.add_lot(holder, good, lot.with_loading_node(source));
    }
    Ok(())
}

pub(crate) fn holder_node(world: &WorldState, holder: i32) -> Option<i32> {
    if let Some(node) = super::quote::facility_market_node(holder) {
        return (node < world.get::<crate::economy::MarketStore>().market_count() as i32)
            .then_some(node);
    }
    if holder == PLAYER_CART {
        let player = world.get::<PlayerState>();
        return (!player.is_travelling()).then_some(player.node);
    }
    if let Some(group) = guild_hall_of(holder) {
        let groups = world.get::<GroupTable>();
        return (groups.kind.get(group as usize) == Some(&KIND_GUILD))
            .then(|| groups.node[group as usize]);
    }
    if holder >= merchant_holder(0) {
        let merchant = (holder - merchant_holder(0)) as usize;
        let agents = world.get::<AgentTable>();
        return agents
            .node
            .get(merchant)
            .copied()
            .filter(|_| agents.destination[merchant] < 0);
    }
    let facility = holder.checked_sub(warehouse_holder(0))?;
    world
        .get::<FacilityTable>()
        .node
        .get(facility as usize)
        .copied()
}

pub(super) fn invalid(message: &str) -> SimError {
    SimError::Invalid(message.into())
}

#[cfg(test)]
mod tests;
