//! Inputs reused across read-only quotes against the same carrying commitments.
use super::AggregateRoute;
use crate::agents::cargo::{merchant_holder, CargoCapacity, CargoLot};
use crate::agents::intermediation::carriage::utilisation::Fleets;
use crate::agents::intermediation::carriage::{route_fee, vehicle_upkeep};
use crate::agents::intermediation::SettlementStatus;
use crate::agents::merchants::statics::unit_factor;
use crate::agents::merchants::MerchantTraitTable;
use crate::agents::travel_costs::TravelCosts;
use crate::agents::{AgentTable, CargoTable, ContractTable};
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::SimContext;
use fes_core::Fx;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Clone, Default)]
struct RowCommitments {
    destination: Option<i32>,
    carrier_mode: Option<(Account, bool)>,
    mixed: bool,
}

#[derive(Clone, Copy)]
struct LoadDimensions {
    all: (i64, i64),
    owned_weight: i64,
}

struct RowCargo {
    dimensions: LoadDimensions,
    units: BTreeMap<i32, i32>,
}

/// A market lot offered as cargo without entering the cargo table. A quote reads it as the last
/// lot of its holder and good, where `CargoTable::add_titled_lot` would have put it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StagedTitle {
    pub holder: i32,
    pub good: i32,
    pub owner: Account,
    pub lot: CargoLot,
}

type Routes = BTreeMap<(i32, i32), Option<Arc<AggregateRoute>>>;

/// Use for one comparison pass. Source title, money and legal permissions are
/// still read from the live world when screening each candidate.
pub(crate) struct CarriageQuoteInputs {
    active: BTreeMap<i32, RowCommitments>,
    agencies: BTreeSet<i32>,
    reserved: BTreeMap<i32, i64>,
    pending: BTreeMap<(i32, i32), i64>,
    traits: MerchantTraitTable,
    staged: Option<StagedTitle>,
    cargo: RefCell<BTreeMap<i32, RowCargo>>,
    vehicles: RefCell<BTreeMap<i32, VehicleCosts>>,
    capacities: RefCell<BTreeMap<i32, CargoCapacity>>,
    routes: RefCell<Routes>,
    utilisation: RefCell<BTreeMap<i32, (i64, i64)>>,
    fleets: Arc<Fleets>,
}

impl CarriageQuoteInputs {
    pub(crate) fn new(ctx: &SimContext) -> Self {
        let mut inputs = Self {
            active: BTreeMap::new(),
            agencies: BTreeSet::new(),
            reserved: BTreeMap::new(),
            pending: BTreeMap::new(),
            traits: MerchantTraitTable::new(&ctx.services.database.config),
            staged: None,
            cargo: RefCell::default(),
            vehicles: RefCell::default(),
            capacities: RefCell::default(),
            routes: RefCell::default(),
            utilisation: RefCell::default(),
            fleets: Arc::default(),
        };
        inputs.add_commitments(ctx, i32::MIN);
        inputs
    }

    /// The same commitments for another evaluator of the same unchanged world, with nothing
    /// looked up yet.
    pub(crate) fn fork(&self) -> Self {
        Self {
            active: self.active.clone(),
            agencies: self.agencies.clone(),
            reserved: self.reserved.clone(),
            pending: self.pending.clone(),
            traits: self.traits.clone(),
            staged: None,
            cargo: RefCell::default(),
            vehicles: RefCell::default(),
            capacities: RefCell::default(),
            routes: RefCell::default(),
            utilisation: RefCell::default(),
            fleets: Arc::clone(&self.fleets),
        }
    }

    /// Offers `staged` to every quote made with these inputs until the next call.
    pub(crate) fn stage(&mut self, staged: Option<StagedTitle>) {
        self.staged = staged;
    }

    /// `CargoTable::available_title_lots`, followed by the staged lot when it answers the same
    /// holder, good and owner.
    pub(crate) fn available_title_lots<'a>(
        inputs: Option<&'a Self>,
        ctx: &'a SimContext,
        holder: i32,
        good: i32,
        owner: Account,
    ) -> impl Iterator<Item = CargoLot> + 'a {
        let staged = inputs
            .and_then(|inputs| inputs.staged)
            .filter(|staged| (staged.holder, staged.good, staged.owner) == (holder, good, owner))
            .map(|staged| staged.lot.with_open_title(owner));
        ctx.world
            .get::<CargoTable>()
            .probed(ctx.world.probe())
            .available_title_lots(holder, good, owner)
            .chain(staged)
    }

    pub(crate) fn available_title(
        inputs: Option<&Self>,
        ctx: &SimContext,
        holder: i32,
        good: i32,
        owner: Account,
    ) -> i32 {
        Self::available_title_lots(inputs, ctx, holder, good, owner)
            .map(|lot| lot.units)
            .sum()
    }

    /// A facility sale can append commitments and load their carrying rows. None
    /// of its signing paths closes or edits any earlier commitment.
    pub(crate) fn add_commitments(&mut self, ctx: &SimContext, first_id: i32) {
        let contracts = ctx.world.get::<ContractTable>();
        let markets = ctx.world.get::<MarketStore>();
        for (_, shipment) in contracts.intermediation.shipments.range(first_id..) {
            self.reserve(shipment.carrying_row, shipment.reserved_capacity);
            self.cargo.get_mut().remove(&shipment.carrying_row);
        }
        for (&id, assignment) in contracts.detailed_carriage.range(first_id..) {
            let terms = &contracts.intermediation.carriage[&id];
            if terms.status == SettlementStatus::Closed {
                continue;
            }
            let aggregate = contracts.aggregate_carriage.get(&id);
            let entry = self.active.entry(assignment.row).or_default();
            entry.destination.get_or_insert(assignment.destination);
            let pair = (terms.carrier, aggregate.is_some());
            entry.mixed |= *entry.carrier_mode.get_or_insert(pair) != pair;
            self.cargo.get_mut().remove(&assignment.row);
            let Some(stage) = aggregate.filter(|_| !contracts.carriage_progress[&id].departed)
            else {
                continue;
            };
            let units = i64::from(terms.signed_units);
            self.reserve(
                assignment.row,
                units * i64::from(markets.good_weight[assignment.good as usize]),
            );
            if stage.source_holder != merchant_holder(assignment.row) {
                *self
                    .pending
                    .entry((assignment.row, assignment.good))
                    .or_default() += units;
            }
        }
        self.agencies.extend(
            contracts
                .intermediation
                .agencies
                .range(first_id..)
                .filter_map(|(_, terms)| terms.closed_turn.is_none().then_some(terms.agent_row)),
        );
    }

    fn reserve(&mut self, row: i32, weight: i64) {
        let reserved = self.reserved.entry(row).or_default();
        *reserved = reserved.saturating_add(weight.max(0));
    }

    pub(in crate::agents::intermediation::carriage) fn conflicts(
        &self,
        row: i32,
        carrier: i32,
        aggregate: bool,
    ) -> bool {
        self.active.get(&row).is_some_and(|entry| {
            entry.mixed || entry.carrier_mode != Some((Account::Group(carrier), aggregate))
        })
    }

    pub(in crate::agents::intermediation::carriage) fn has_carriage_or_agency(
        &self,
        row: i32,
    ) -> bool {
        self.active.contains_key(&row) || self.agencies.contains(&row)
    }

    pub(in crate::agents::intermediation::carriage) fn destination(&self, row: i32) -> Option<i32> {
        self.active.get(&row).and_then(|entry| entry.destination)
    }

    pub(in crate::agents::intermediation::carriage) fn reserved(&self, row: i32) -> i64 {
        self.reserved.get(&row).copied().unwrap_or(0)
    }

    pub(in crate::agents::intermediation::carriage) fn pending(&self, row: i32, good: i32) -> i64 {
        self.pending.get(&(row, good)).copied().unwrap_or(0)
    }

    pub(in crate::agents::intermediation::carriage) fn capacity(
        &self,
        ctx: &SimContext,
        row: i32,
    ) -> CargoCapacity {
        *self
            .capacities
            .borrow_mut()
            .entry(row)
            .or_insert_with(|| capacity_with_traits(ctx, row, &self.traits))
    }

    pub(super) fn vehicle(&self, ctx: &SimContext, row: i32) -> VehicleCosts {
        *self
            .vehicles
            .borrow_mut()
            .entry(row)
            .or_insert_with(|| VehicleCosts::with_traits(ctx, row as usize, &self.traits))
    }

    pub(in crate::agents::intermediation::carriage) fn route(
        &self,
        ctx: &SimContext,
        origin: i32,
        destination: i32,
    ) -> Option<Arc<AggregateRoute>> {
        self.routes
            .borrow_mut()
            .entry((origin, destination))
            .or_insert_with(|| {
                AggregateRoute::between(ctx.services.get(), ctx.services.get(), origin, destination)
                    .map(Arc::new)
            })
            .clone()
    }

    pub(super) fn utilisation(&self, ctx: &SimContext, carrier: i32) -> (i64, i64) {
        *self
            .utilisation
            .borrow_mut()
            .entry(carrier)
            .or_insert_with(|| self.fleets.utilisation(ctx, carrier))
    }

    pub(in crate::agents::intermediation::carriage) fn cargo(
        &self,
        ctx: &SimContext,
        row: i32,
        good: i32,
    ) -> ((i64, i64), i64, i32) {
        let mut cargo = self.cargo.borrow_mut();
        let loaded = cargo.entry(row).or_insert_with(|| RowCargo::new(ctx, row));
        let quantity_room = i32::MAX - loaded.units.get(&good).copied().unwrap_or(0);
        (
            loaded.dimensions.all,
            loaded.dimensions.owned_weight,
            quantity_room,
        )
    }

    pub(in crate::agents::intermediation::carriage) fn carries_cargo(
        &self,
        ctx: &SimContext,
        row: i32,
    ) -> bool {
        !self
            .cargo
            .borrow_mut()
            .entry(row)
            .or_insert_with(|| RowCargo::new(ctx, row))
            .units
            .is_empty()
    }
}

impl RowCargo {
    fn new(ctx: &SimContext, row: i32) -> Self {
        let cargo = ctx.world.get::<CargoTable>();
        let markets = ctx.world.get::<MarketStore>();
        let holder = merchant_holder(row);
        let probe = ctx.world.probe();
        let all = cargo
            .probed(probe)
            .load_of(holder, &markets.good_weight, &markets.good_size);
        let owned_weight = cargo
            .probed(probe)
            .collect_owned(holder)
            .into_iter()
            .map(|(good, units)| i64::from(markets.good_weight[good as usize]) * i64::from(units))
            .sum();
        Self {
            dimensions: LoadDimensions { all, owned_weight },
            units: cargo.probed(probe).collect(holder).into_iter().collect(),
        }
    }
}

pub(crate) fn capacity_with_traits(
    ctx: &SimContext,
    row: i32,
    traits: &MerchantTraitTable,
) -> CargoCapacity {
    let agents = ctx.world.get::<AgentTable>();
    let at = row as usize;
    let config = &ctx.services.database.config;
    let trait_capacity = traits.capacity_raw[agents.trait_id[at] as usize];
    let factor = config.merchant_vehicle_capacity[agents.vehicle[at] as usize];
    let scaled = |limit| factor.mul_int(Fx::mul_int_raw(limit, trait_capacity));
    let level = agents.scale[at] as usize;
    CargoCapacity {
        max_weight: scaled(config.merchant_max_weight[level]),
        max_size: scaled(config.merchant_max_size[level]),
    }
}

#[derive(Clone, Copy)]
pub(super) struct VehicleCosts {
    pub(super) upkeep: i64,
    cost: i64,
    unit_factor: i64,
    pub(super) danger: i64,
}

impl VehicleCosts {
    pub(super) fn new(ctx: &SimContext, row: usize) -> Self {
        Self::with_traits(
            ctx,
            row,
            &MerchantTraitTable::new(&ctx.services.database.config),
        )
    }

    fn with_traits(ctx: &SimContext, row: usize, traits: &MerchantTraitTable) -> Self {
        let agents = ctx.world.get::<AgentTable>();
        let config = &ctx.services.database.config;
        let vehicle = agents.vehicle[row] as usize;
        let cost = config.merchant_vehicle_cost[vehicle].raw();
        Self {
            upkeep: vehicle_upkeep(
                config.merchant_upkeep[agents.scale[row] as usize],
                traits.upkeep_raw[agents.trait_id[row] as usize],
                cost,
            ),
            cost,
            unit_factor: unit_factor(cost, config.merchant_vehicle_capacity[vehicle].raw()),
            danger: config.merchant_vehicle_danger[vehicle].raw(),
        }
    }

    pub(super) fn trip_cost(
        &self,
        travel: &TravelCosts,
        units: i32,
        route: &AggregateRoute,
        return_route: Option<&AggregateRoute>,
    ) -> (i32, i64) {
        let outbound = route
            .roads
            .iter()
            .map(|&road| self.road_cost(travel, road as usize, units));
        let inbound = return_route
            .into_iter()
            .flat_map(|back| &back.roads)
            .map(|&road| self.road_cost(travel, road as usize, 0));
        let weeks = route.weeks + return_route.map_or(0, |back| back.weeks);
        (weeks, outbound.chain(inbound).sum())
    }

    pub(super) fn road_cost(&self, travel: &TravelCosts, road: usize, units: i32) -> i64 {
        route_fee(
            travel.routes.base_fee[road],
            travel.per_unit_charge(road).raw(),
            self.cost,
            self.unit_factor,
            i64::from(units),
        )
    }
}

#[cfg(test)]
impl CarriageQuoteInputs {
    pub(crate) fn clear_for_test(&mut self, fault: &str) {
        match fault {
            "active" => self.active.clear(),
            "agencies" => self.agencies.clear(),
            "reserved" => self.reserved.clear(),
            "pending" => self.pending.clear(),
            _ => panic!("unknown fault {fault}"),
        }
    }
    pub(crate) fn initial_rates(ctx: &SimContext) -> BTreeMap<i32, (i64, i64)> {
        let count = ctx.world.get::<crate::agents::GroupTable>().kind.len();
        (0..count as i32)
            .map(|g| (g, super::group_utilisation(ctx, g)))
            .collect()
    }
    pub(crate) fn quoted_rates(&self) -> BTreeMap<i32, (i64, i64)> {
        self.utilisation.borrow().clone()
    }
    pub(crate) fn set_rate_for_test(&mut self, group: i32, rate: (i64, i64)) {
        self.utilisation.get_mut().insert(group, rate);
    }
}
