//! Who can carry a supply lane: the carrying party's own vehicle (a trading company's member rows,
//! or a merchant row carrying for itself under R-46) and outside carrier rows at the source. Both
//! signing (R-44) and the weekly dispatch use the same candidates and prospective costs.
use super::supply_week::Row;
use super::{account, party_group};
use crate::agents::cargo::{merchant_holder, CargoCapacity};
use crate::agents::facilities::MODE_AUTOMATED;
use crate::agents::intermediation::carriage::{
    licensed_for_load, prospective_cost, AggregateRoute, CarriageLoad, CarriageMode, Prospect,
};
use crate::agents::intermediation::hiring::payroll_employer;
use crate::agents::intermediation::relocation::row_is_committed;
use crate::agents::intermediation::{CarriageIntake, SettlementStatus};
use crate::agents::merchants::{AgentTable, MerchantTraitTable};
use crate::agents::requests::RequestBoard;
use crate::agents::{CargoTable, ContractTable};
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::{RoadDistances, RouteTable};
use crate::SimContext;
use fes_core::Fx;
use std::collections::{BTreeMap, BTreeSet};

/// One weekly lane of a supply contract, priced in the carrying party's currency.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Lane {
    pub origin: i32,
    pub destination: i32,
    pub good: i32,
    pub units: i32,
    pub unit_value: i64,
}

/// A way to carry one load: the row, the carrier account named in the carriage contract, and
/// its whole-coin cost to the carrying party (freight for an outside row, cost for its own).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CarrierOption {
    pub row: i32,
    pub carrier: Account,
    pub cost: i64,
    pub own: bool,
}

mod outside_costs;
mod pass;

pub(super) use outside_costs::{DispatchCosts, FreshCosts, OutsideCosts};
pub(super) use pass::{SigningPass, SigningRows};

/// The row facts a quote reads: scanned live, or answered by a signing pass's record.
pub(super) trait RowFacts {
    fn self_booked(&self, ctx: &SimContext, row: i32, turn: i32) -> bool;
    fn open_carriage(&self, ctx: &SimContext, row: i32) -> bool;
    fn own_available(&self, ctx: &SimContext, row: i32, turn: i32) -> bool;
    /// The trait's vehicle capacity factor, raw.
    fn capacity_factor(&self, ctx: &SimContext, trait_id: usize) -> i64;
}

pub(super) struct Live;

impl RowFacts for Live {
    fn self_booked(&self, ctx: &SimContext, row: i32, turn: i32) -> bool {
        self_carriage_booked(ctx, row, turn)
    }

    fn open_carriage(&self, ctx: &SimContext, row: i32) -> bool {
        has_open_carriage(ctx, row)
    }

    fn own_available(&self, ctx: &SimContext, row: i32, turn: i32) -> bool {
        aggregate_own_available(ctx, row, turn)
    }

    fn capacity_factor(&self, ctx: &SimContext, trait_id: usize) -> i64 {
        MerchantTraitTable::new(&ctx.services.database.config).capacity_raw[trait_id]
    }
}

/// Weekly dispatch reads positions live, including movement since signing.
fn rows_at_source(ctx: &SimContext, source: i32, by_turn: i32) -> Vec<(i32, i32)> {
    let agents = ctx.world.get::<AgentTable>();
    let rows = (0..agents.count() as i32).filter(|&row| {
        let at = row as usize;
        agents.node[at] == source && agents.destination[at] < 0
            || agents.destination[at] == source && agents.arrival_turn[at] <= by_turn
    });
    available_rows(ctx, by_turn, rows)
}

fn available_rows(
    ctx: &SimContext,
    by_turn: i32,
    rows: impl Iterator<Item = i32>,
) -> Vec<(i32, i32)> {
    let agents = ctx.world.get::<AgentTable>();
    rows.filter(|&row| {
        agents.mode[row as usize] == MODE_AUTOMATED
            && !blocked_row(ctx, row)
            && !self_carriage_booked(ctx, row, by_turn)
    })
    .filter_map(|row| payroll_employer(&ctx.world, row).map(|group| (row, group)))
    .collect()
}

fn blocked_row(ctx: &SimContext, row: i32) -> bool {
    row_is_committed(&ctx.world, row)
        || ctx
            .world
            .get::<ContractTable>()
            .custody
            .pending_rows
            .contains_key(&row)
        || ctx.world.get::<RequestBoard>().lot_of(row).is_some()
}

fn has_cargo(ctx: &SimContext, row: i32) -> bool {
    !ctx.world
        .get::<CargoTable>()
        .collect(merchant_holder(row))
        .is_empty()
}

fn self_carriage_booked(ctx: &SimContext, row: i32, turn: i32) -> bool {
    self_carriage_bookings(ctx, turn).any(|booked| booked == row)
}

fn self_carriage_bookings(ctx: &SimContext, turn: i32) -> impl Iterator<Item = i32> + '_ {
    let contracts = ctx.world.get::<ContractTable>();
    (0..contracts.count()).filter_map(move |r| {
        let terms = &contracts.intermediation.supply[&contracts.intermediation.supply_ids[r]];
        let row = terms.linked_shipment?;
        (terms.closed_turn.is_none() && turn < contracts.end_turn[r]).then_some(row)
    })
}

fn has_open_carriage(ctx: &SimContext, row: i32) -> bool {
    open_carriage_rows(ctx).any(|open| open == row)
}

fn open_carriage_rows(ctx: &SimContext) -> impl Iterator<Item = i32> + '_ {
    let contracts = ctx.world.get::<ContractTable>();
    let open = move |id| contracts.intermediation.carriage[id].status != SettlementStatus::Closed;
    let assignments = contracts.detailed_carriage.iter();
    assignments.filter_map(move |(id, assignment)| open(id).then_some(assignment.row))
}

/// The owning row is tied until the supply stops dispatching. Aggregate jobs use a saved
/// shipment clock and leave the row at the origin, so reserve the return interval explicitly.
fn aggregate_own_available(ctx: &SimContext, row: i32, turn: i32) -> bool {
    !aggregate_own_rows(ctx, turn).any(|held| held == row)
}

/// The row of each aggregate own job still holding its vehicle at `turn`, in dispatch order.
fn aggregate_own_rows(ctx: &SimContext, turn: i32) -> impl Iterator<Item = i32> + '_ {
    let contracts = ctx.world.get::<ContractTable>();
    let roads = ctx.services.get::<RoadDistances>();
    let dispatches = contracts
        .intermediation
        .supply
        .values()
        .flat_map(|terms| terms.dispatch_schedule.iter());
    dispatches.filter_map(move |dispatch| {
        let id = dispatch.shipment;
        let aggregate = contracts.aggregate_carriage.get(&id)?;
        let assignment = &contracts.detailed_carriage[&id];
        let carriage = &contracts.intermediation.carriage[&id];
        if carriage.shipper != carriage.carrier {
            return None;
        }
        let held = carriage.closed_turn.is_none_or(|closed_turn| {
            let inbound = roads
                .turns(assignment.destination, aggregate.origin)
                .unwrap_or(i32::MAX);
            turn < closed_turn.saturating_add(inbound)
        });
        held.then_some(assignment.row)
    })
}

fn licensed(ctx: &SimContext, row: i32, shipper: Account, lane: Lane) -> bool {
    licensed_for_load(
        ctx,
        row,
        CarriageLoad {
            shipper,
            source_holder: merchant_holder(row),
            origin: lane.origin,
            destination: lane.destination,
            intake: CarriageIntake::MarketShelf,
            good: lane.good,
            units: lane.units,
            unit_value: lane.unit_value,
            latest_deadline: i32::MAX,
        },
    )
}

fn cost_of(ctx: &SimContext, row: i32, shipper: Account, lane: Lane, own: bool) -> Option<i64> {
    prospective_cost(ctx, prospect(row, shipper, lane, own))
}

fn prospect(row: i32, shipper: Account, lane: Lane, own: bool) -> Prospect {
    Prospect {
        shipper,
        row,
        origin: lane.origin,
        destination: lane.destination,
        good: lane.good,
        units: lane.units,
        unit_value: lane.unit_value,
        own,
    }
}

fn self_option(
    ctx: &SimContext,
    facts: &dyn RowFacts,
    row: i32,
    booked: bool,
    lane: Lane,
    by_turn: i32,
) -> Option<CarrierOption> {
    let shipper = Account::Merchant(row);
    let agents = ctx.world.get::<AgentTable>();
    let at = row as usize;
    let present = agents.node[at] == lane.origin && agents.destination[at] < 0
        || agents.destination[at] == lane.origin && agents.arrival_turn[at] <= by_turn;
    if !present
        || agents.mode[at] != MODE_AUTOMATED
        || (!booked && payroll_employer(&ctx.world, row).is_some())
        || blocked_row(ctx, row)
        || !facts.own_available(ctx, row, by_turn)
        || !licensed(ctx, row, shipper, lane)
    {
        return None;
    }
    if !booked
        && (facts.self_booked(ctx, row, by_turn)
            || facts.open_carriage(ctx, row)
            || has_cargo(ctx, row))
    {
        return None;
    }
    Some(CarrierOption {
        row,
        carrier: shipper,
        cost: cost_of(ctx, row, shipper, lane, true)?,
        own: true,
    })
}

/// The carrying party's options for one lane: its own vehicle first, by lowest cost then row,
/// then outside rows by lowest freight then row (R-44, l.340). `booked` is a merchant row already
/// tied to the contract (R-46); `by_turn` is when the row must stand at the source.
pub(super) fn carrier_options(
    costs: &mut DispatchCosts,
    ctx: &SimContext,
    party: i32,
    booked: Option<i32>,
    lane: Lane,
    by_turn: i32,
) -> Vec<CarrierOption> {
    let rows = rows_at_source(ctx, lane.origin, by_turn);
    price_options(ctx, party, booked, lane, by_turn, rows, Some(costs))
}

fn price_options(
    ctx: &SimContext,
    party: i32,
    booked: Option<i32>,
    lane: Lane,
    by_turn: i32,
    rows: Vec<(i32, i32)>,
    mut costs: Option<&mut DispatchCosts>,
) -> Vec<CarrierOption> {
    let shipper = account(party);
    let mut own = Vec::new();
    if party < 0 {
        own.extend(self_option(
            ctx,
            &Live,
            booked.unwrap_or(!party),
            booked.is_some(),
            lane,
            by_turn,
        ));
    }
    let mut outside = Vec::new();
    let returns = company_returns(ctx);
    let own_group = party_group(ctx, party);
    for (row, group) in rows {
        if !licensed(ctx, row, shipper, lane) {
            continue;
        }
        let mine = Some(group) == own_group && party >= 0;
        if returns
            .get(&row)
            .is_some_and(|booking| booking.until > by_turn)
            || mine && (has_open_carriage(ctx, row) || has_cargo(ctx, row))
        {
            continue;
        }
        let cost = match &mut costs {
            Some(cache) => cache.cost(ctx, prospect(row, shipper, lane, mine)),
            None => cost_of(ctx, row, shipper, lane, mine),
        };
        let Some(cost) = cost else {
            continue;
        };
        let option = CarrierOption {
            row,
            carrier: Account::Group(group),
            cost,
            own: mine,
        };
        if mine {
            own.push(option);
        } else if Some(group) != own_group {
            outside.push(option);
        }
    }
    own.sort_by_key(|option| (option.cost, option.row));
    outside.sort_by_key(|option| (option.cost, option.row));
    own.extend(outside);
    own
}

/// The same vehicle capacity used by the executable load checks.
fn row_capacity(ctx: &SimContext, facts: &dyn RowFacts, row: i32) -> CargoCapacity {
    let agents = ctx.world.get::<AgentTable>();
    let config = &ctx.services.database.config;
    let at = row as usize;
    let vehicle = config.merchant_vehicle_capacity[agents.vehicle[at] as usize];
    let factor = facts.capacity_factor(ctx, agents.trait_id[at] as usize);
    let scale = agents.scale[at] as usize;
    let capacity = |limit| vehicle.mul_int(Fx::mul_int_raw(limit, factor));
    CargoCapacity {
        max_weight: capacity(config.merchant_max_weight[scale]),
        max_size: capacity(config.merchant_max_size[scale]),
    }
}

/// The units a candidate can fit at signing while preserving any cargo already held.
pub(super) fn prospective_room(ctx: &SimContext, facts: &dyn RowFacts, row: i32, good: i32) -> i32 {
    if facts.open_carriage(ctx, row) {
        return 0;
    }
    available_room(ctx, facts, row, good, false)
}

fn available_room(
    ctx: &SimContext,
    facts: &dyn RowFacts,
    row: i32,
    good: i32,
    returned: bool,
) -> i32 {
    let markets = ctx.world.get::<MarketStore>();
    let cargo = ctx.world.get::<CargoTable>();
    let holder = merchant_holder(row);
    let load = if returned {
        (0, 0)
    } else {
        cargo
            .probed(ctx.world.probe())
            .load_of(holder, &markets.good_weight, &markets.good_size)
    };
    let mut capacity = row_capacity(ctx, facts, row);
    if CarriageMode::for_row(ctx, row).is_some_and(CarriageMode::aggregate) {
        capacity.max_size = i64::MAX;
    }
    capacity
        .max_additional(
            load,
            markets.good_weight[good as usize],
            markets.good_size[good as usize],
        )
        .min(if returned {
            i32::MAX
        } else {
            cargo.probed(ctx.world.probe()).quantity_room(holder, good)
        })
}

/// Travel time for the complete round trip, including asymmetric routes.
pub(crate) fn round_trip_weeks(ctx: &SimContext, origin: i32, destination: i32) -> Option<i32> {
    let roads = ctx.services.get::<RoadDistances>();
    let outbound = roads
        .turns(origin, destination)
        .filter(|&weeks| weeks > 0)?;
    let inbound = roads
        .turns(destination, origin)
        .filter(|&weeks| weeks > 0)?;
    outbound.checked_add(inbound)
}

/// l.340: own vehicles must hold a weekly load for every week of a round trip, in weight units.
/// A merchant row carries alone; a trading company staggers its member rows at the source.
pub(super) fn own_capacity_fits(
    ctx: &SimContext,
    facts: &dyn RowFacts,
    rows: &[i32],
    good: i32,
    weekly: i32,
    round_trip: i32,
) -> bool {
    let unit = i128::from(ctx.world.get::<MarketStore>().good_weight[good as usize]);
    let capacity: i128 = rows
        .iter()
        .map(|&row| i128::from(row_capacity(ctx, facts, row).max_weight))
        .sum();
    capacity >= unit * i128::from(weekly) * i128::from(round_trip)
}

/// Actual and prospective company bookings occupy half-open intervals of dispatch weeks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Booking {
    supply: i32,
    row: i32,
    origin: i32,
    from: i32,
    until: i32,
    aggregate: bool,
    shipment: Option<i32>,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct CompanyCalendar {
    returns: BTreeMap<i32, Booking>,
    dates: BTreeMap<i32, Vec<Booking>>,
}

#[derive(Clone, Copy)]
struct DatedCapacity {
    option: CarrierOption,
    units: i32,
    ready: i32,
    interval: i32,
    aggregate: bool,
}

impl CompanyCalendar {
    pub(super) fn rebuild(ctx: &SimContext, first: i32) -> Self {
        ctx.world
            .probe()
            .count(crate::probe::Counter::CalendarRebuild, 1);
        Self::build(ctx, first, None)
    }

    /// The same calendar, its company rows read from the signing pass's record.
    pub(super) fn rebuild_in(ctx: &SimContext, pass: &SigningPass) -> Self {
        ctx.world
            .probe()
            .count(crate::probe::Counter::CalendarRebuild, 1);
        let calendar = Self::build(ctx, pass.by_turn(), Some(pass));
        #[cfg(feature = "testing")]
        assert_eq!(
            calendar,
            Self::build(ctx, pass.by_turn(), None),
            "signing pass calendar"
        );
        calendar
    }

    fn build(ctx: &SimContext, first: i32, pass: Option<&SigningPass>) -> Self {
        let mut calendar = Self {
            returns: company_returns(ctx),
            ..Self::default()
        };
        let contracts = ctx.world.get::<ContractTable>();
        let markets = ctx.world.get::<MarketStore>();
        let mut rows: Vec<_> = (0..contracts.count()).collect();
        rows.sort_unstable_by_key(|&r| contracts.intermediation.supply_ids[r]);
        for r in rows {
            let row = Row::read(contracts, r);
            let end = contracts.end_turn[r];
            if first >= end
                || row.carrying() < 0
                || contracts.intermediation.supply[&row.id]
                    .closed_turn
                    .is_some()
            {
                continue;
            }
            let lane = Lane {
                origin: row.from_node,
                destination: row.to_node,
                good: markets.cell_good[row.from],
                units: row.weekly,
                unit_value: row.unit,
            };
            let candidates = calendar.own_candidates(ctx, pass, lane, row.carrying(), first);
            let (_, dates) = calendar.project_dates(
                lane,
                row.id,
                first,
                end - first,
                contracts.undelivered[r],
                &candidates,
            );
            for date in dates {
                calendar.dates.entry(date.row).or_default().push(date);
            }
        }
        calendar
    }

    pub(super) fn allows(
        &self,
        ctx: &SimContext,
        option: CarrierOption,
        lane: Lane,
        supply: i32,
    ) -> bool {
        let turn = ctx.turn();
        let own_company = option.own && matches!(option.carrier, Account::Group(_));
        let until = if own_company {
            let Some(mode) = CarriageMode::for_row(ctx, option.row) else {
                return false;
            };
            let Some(outbound) = trip_weeks(ctx, lane.origin, lane.destination, mode.aggregate())
            else {
                return false;
            };
            let Some(inbound) = trip_weeks(ctx, lane.destination, lane.origin, mode.aggregate())
            else {
                return false;
            };
            turn.saturating_add(1)
                .saturating_add(outbound)
                .saturating_add(inbound)
        } else {
            turn.saturating_add(1)
        };
        self.dates.get(&option.row).is_none_or(|dates| {
            dates.iter().all(|booking| {
                (own_company && booking.supply >= supply)
                    || until <= booking.from
                    || turn >= booking.until
            })
        })
    }

    pub(super) fn signing_plan(
        &self,
        ctx: &SimContext,
        pass: Option<&SigningPass>,
        lane: Lane,
        party: i32,
        first: i32,
        term: i32,
    ) -> Option<(i64, i32)> {
        let candidates = self.own_candidates(ctx, pass, lane, party, first);
        let rows: Vec<_> = candidates.iter().map(|row| row.option.row).collect();
        let travel = round_trip_weeks(ctx, lane.origin, lane.destination)?;
        if !own_capacity_fits(ctx, facts(pass), &rows, lane.good, lane.units, travel) {
            return None;
        }
        let (fit, dates) = self.project_dates(lane, i32::MAX, first, term, 0, &candidates);
        let first = dates.first()?.row;
        let cost = candidates
            .iter()
            .find(|row| row.option.row == first)?
            .option
            .cost;
        Some((cost, fit))
    }

    fn own_candidates(
        &self,
        ctx: &SimContext,
        pass: Option<&SigningPass>,
        lane: Lane,
        party: i32,
        first: i32,
    ) -> Vec<DatedCapacity> {
        let agents = ctx.world.get::<AgentTable>();
        let shipper = account(party);
        let pass = pass.filter(|pass| pass.by_turn() == first);
        let facts = facts(pass);
        let walked;
        let members = match pass {
            Some(pass) => pass.members(party),
            None => {
                walked = company_rows(ctx, party, first);
                &walked
            }
        };
        let mut rows: Vec<_> = members
            .iter()
            .filter_map(|&row| {
                let at = row as usize;
                if !licensed(ctx, row, shipper, lane) {
                    return None;
                }
                let returning = self.returns.get(&row);
                let ready = if let Some(booking) = returning {
                    (booking.origin == lane.origin).then_some(booking.until.max(first))?
                } else if agents.destination[at] == lane.origin {
                    agents.arrival_turn[at].max(first)
                } else if agents.node[at] == lane.origin && agents.destination[at] < 0 {
                    first
                } else {
                    return None;
                };
                let aggregate = CarriageMode::for_row(ctx, row)?.aggregate();
                let units = if returning.is_some() {
                    available_room(ctx, facts, row, lane.good, true)
                } else if !has_cargo(ctx, row) {
                    prospective_room(ctx, facts, row, lane.good)
                } else {
                    return None;
                };
                let interval = trip_weeks(ctx, lane.origin, lane.destination, aggregate)?
                    .checked_add(trip_weeks(ctx, lane.destination, lane.origin, aggregate)?)?
                    .checked_add(1)?;
                let cost = cost_of(ctx, row, shipper, lane, true)?;
                (units > 0 && ready != i32::MAX).then_some(DatedCapacity {
                    option: CarrierOption {
                        row,
                        carrier: shipper,
                        cost,
                        own: true,
                    },
                    units,
                    ready,
                    interval,
                    aggregate,
                })
            })
            .collect();
        rows.sort_unstable_by_key(|row| (row.option.cost, row.option.row));
        rows
    }

    fn project_dates(
        &self,
        lane: Lane,
        supply: i32,
        first: i32,
        term: i32,
        mut pending: i64,
        candidates: &[DatedCapacity],
    ) -> (i32, Vec<Booking>) {
        let mut next_available: Vec<_> = candidates.iter().map(|row| row.ready).collect();
        let mut dates = Vec::new();
        let mut completed_term = 0;
        for week in 0..term {
            let from = first.saturating_add(week);
            pending += i64::from(lane.units);
            let candidate = candidates.iter().enumerate().find(|(i, row)| {
                let until = from.saturating_add(row.interval);
                next_available[*i] <= from
                    && self.unchallenged_dates(row.option.row, lane.origin, from, until)
            });
            let Some((i, row)) = candidate else {
                continue;
            };
            let until = from.saturating_add(row.interval);
            pending -= pending.min(i64::from(row.units));
            next_available[i] = until;
            dates.push(Booking {
                supply,
                row: row.option.row,
                origin: lane.origin,
                from,
                until,
                aggregate: row.aggregate,
                shipment: None,
            });
            if pending == 0 {
                completed_term = week + 1;
            }
        }
        (completed_term, dates)
    }

    fn unchallenged_dates(&self, row: i32, origin: i32, from: i32, until: i32) -> bool {
        self.dates.get(&row).is_none_or(|dates| {
            dates.iter().all(|booking| {
                booking.origin == origin && (until <= booking.from || from >= booking.until)
            })
        })
    }
}

fn facts(pass: Option<&SigningPass>) -> &dyn RowFacts {
    pass.map_or(&Live, |pass| pass)
}

/// The party's rows that can take a company load from `first`, in row order.
fn company_rows(ctx: &SimContext, party: i32, first: i32) -> Vec<i32> {
    let agents = ctx.world.get::<AgentTable>();
    let free = |&row: &i32| {
        agents.mode[row as usize] == MODE_AUTOMATED
            && payroll_employer(&ctx.world, row) == Some(party)
            && !blocked_row(ctx, row)
            && !self_carriage_booked(ctx, row, first)
    };
    (0..agents.count() as i32).filter(free).collect()
}

fn trip_weeks(ctx: &SimContext, from: i32, to: i32, aggregate: bool) -> Option<i32> {
    let roads = ctx.services.get::<RoadDistances>();
    if aggregate {
        return AggregateRoute::between(roads, ctx.services.get::<RouteTable>(), from, to)
            .map(|route| route.weeks);
    }
    (from == to).then_some(0).or_else(|| roads.turns(from, to))
}

fn scheduled_arrival(ctx: &SimContext, from: i32, to: i32, aggregate: bool) -> i32 {
    ctx.turn()
        .saturating_add(1)
        .saturating_add(trip_weeks(ctx, from, to, aggregate).unwrap_or(i32::MAX))
}

/// An open leg, or its empty return, is committed independently of the projection.
/// Aggregate rows already stand at the origin, so their return only holds the row for the
/// reverse travel interval. A detailed row follows the booked route until actually home.
fn company_returns(ctx: &SimContext) -> BTreeMap<i32, Booking> {
    let table = ctx.world.get::<ContractTable>();
    let agents = ctx.world.get::<AgentTable>();
    let active_sources: BTreeMap<_, _> = table
        .intermediation
        .supply_ids
        .iter()
        .copied()
        .zip(table.from_node.iter().copied())
        .collect();
    let mut returns = BTreeMap::new();
    for (&supply, terms) in &table.intermediation.supply {
        for dispatch in terms.dispatch_schedule.iter().rev() {
            let id = dispatch.shipment;
            let leg = &table.intermediation.carriage[&id];
            if leg.shipper != leg.carrier || !matches!(leg.carrier, Account::Group(_)) {
                continue;
            }
            let assignment = &table.detailed_carriage[&id];
            let row = assignment.row;
            let at = row as usize;
            if row < 0 || at >= agents.count() {
                continue;
            }
            let aggregate = table.aggregate_carriage.get(&id);
            let Some(origin) = aggregate
                .map(|load| load.origin)
                .or_else(|| active_sources.get(&supply).copied())
            else {
                continue;
            };
            let Some(until) = booking_release(
                ctx,
                table,
                id,
                row,
                origin,
                assignment.destination,
                leg.closed_turn,
            ) else {
                continue;
            };
            if aggregate.is_some() && until <= ctx.turn() {
                continue;
            }
            let booking = Booking {
                supply,
                row,
                origin,
                from: dispatch.dispatch_turn,
                until,
                aggregate: aggregate.is_some(),
                shipment: Some(id),
            };
            // Older legs have already completed their return before any new own booking.
            if returns
                .get(&row)
                .is_none_or(|old: &Booking| booking.from > old.from)
            {
                returns.insert(row, booking);
            }
        }
    }
    returns
}

fn booking_release(
    ctx: &SimContext,
    table: &ContractTable,
    id: i32,
    row: i32,
    origin: i32,
    destination: i32,
    closed: Option<i32>,
) -> Option<i32> {
    let aggregate = table.aggregate_carriage.contains_key(&id);
    let inbound = trip_weeks(ctx, destination, origin, aggregate).unwrap_or(i32::MAX);
    if let Some(closed) = closed {
        if aggregate {
            return Some(closed.saturating_add(inbound));
        }
        let progress = table.carriage_progress.get(&id)?;
        if !progress.departed || progress.last_step.is_some_and(|step| step > closed) {
            return None;
        }
        let agents = ctx.world.get::<AgentTable>();
        let at = row as usize;
        let next = agents.destination[at];
        if next >= 0 {
            let remaining = trip_weeks(ctx, next, origin, false).unwrap_or(i32::MAX);
            return Some(agents.arrival_turn[at].saturating_add(remaining));
        }
        let node = agents.node[at];
        let remaining = trip_weeks(ctx, node, origin, false).unwrap_or(i32::MAX);
        return (node != origin).then_some(ctx.turn().saturating_add(remaining));
    }
    let arrive = outbound_arrival(ctx, table, id, row, origin, destination, aggregate);
    // Agents already ran this week. An open overdue delivery can close next week
    // at the earliest, then the empty trip still has to finish.
    Some(
        arrive
            .max(ctx.turn().saturating_add(1))
            .saturating_add(inbound),
    )
}

fn outbound_arrival(
    ctx: &SimContext,
    table: &ContractTable,
    id: i32,
    row: i32,
    origin: i32,
    destination: i32,
    aggregate: bool,
) -> i32 {
    if aggregate {
        return table
            .carriage_progress
            .get(&id)
            .and_then(|progress| table.intermediation.shipments.get(&progress.dispatch))
            .map(|shipment| shipment.arrival_turn)
            .unwrap_or_else(|| scheduled_arrival(ctx, origin, destination, true));
    }
    let agents = ctx.world.get::<AgentTable>();
    let at = row as usize;
    let next = agents.destination[at];
    if next >= 0 {
        let onward = trip_weeks(ctx, next, destination, false).unwrap_or(i32::MAX);
        agents.arrival_turn[at].saturating_add(onward)
    } else {
        scheduled_arrival(ctx, agents.node[at], destination, false)
    }
}

pub(super) fn company_return_pending(ctx: &SimContext, supply: i32) -> bool {
    company_returns(ctx)
        .values()
        .any(|booking| booking.supply == supply && !booking.aggregate)
}

#[derive(Default)]
pub(crate) struct CompanyJobBookings {
    pub detailed: BTreeMap<usize, i32>,
    pub aggregate: BTreeSet<i32>,
    pub returning: BTreeMap<usize, i32>,
}

/// Keep today's dispatches, ongoing returns and active self-carriage bookings available.
pub(crate) fn relocation_booked_rows(ctx: &SimContext) -> BTreeSet<i32> {
    let company = company_job_bookings(ctx);
    let mut rows = company.aggregate;
    rows.extend(company.detailed.into_keys().map(|row| row as i32));
    rows.extend(self_carriage_bookings(ctx, ctx.turn()));
    rows
}

/// The detailed pass executes empty returns; the aggregate pass only excludes their capacity.
pub(crate) fn company_job_bookings(ctx: &SimContext) -> CompanyJobBookings {
    let calendar = CompanyCalendar::rebuild(ctx, ctx.turn());
    let mut jobs = CompanyJobBookings::default();
    let today = calendar
        .dates
        .values()
        .flatten()
        .filter(|date| date.from == ctx.turn());
    for booking in today.chain(calendar.returns.values()) {
        if booking.aggregate {
            jobs.aggregate.insert(booking.row);
        } else {
            let row = booking.row as usize;
            jobs.detailed.insert(row, booking.origin);
            if let Some(id) = booking.shipment {
                jobs.returning.insert(row, id);
            }
        }
    }
    jobs
}

/// l.340: the longest term, at most `term`, whose every weekly obligation fits on a departure
/// before expiry. Departures leave every `interval` weeks from the first dispatch week; each
/// week's units wait for the next departure, so the last obligation week must be a departure.
pub fn fitted_term(term: i32, interval: i32) -> i32 {
    if term <= 0 || interval <= 1 {
        return term.max(0);
    }
    1 + (term - 1) / interval * interval
}

#[cfg(test)]
mod tests {
    use super::{CarrierOption, CompanyCalendar, DatedCapacity, Lane};
    use crate::stats::Account;

    #[test]
    fn signing_rows_preserve_order_and_recheck_bookings() {
        use super::{rows_at_source, AgentTable, ContractTable, SigningRows, MODE_AUTOMATED};
        use crate::agents::facilities::OWNER_NPC;
        use crate::agents::groups::{GroupTable, KIND_CARRIER};
        use crate::SimulationBuilder;
        use fes_core::testing::flat_free_data_dir;
        use fes_data::FileDataSource;

        let source = FileDataSource::new(flat_free_data_dir());
        let mut sim = SimulationBuilder::from_data(&source, 1)
            .and_then(|builder| builder.build())
            .unwrap();
        let ctx = sim.context_mut();
        let first = ctx.turn() + 1;
        let group = ctx
            .world
            .get_mut::<GroupTable>()
            .add(KIND_CARRIER, 0, -1, 100, false);
        let agents = ctx.world.get_mut::<AgentTable>();
        let mut added = Vec::new();
        for (node, dest, arrival) in [(1, 0, first), (0, -1, 0), (1, 0, first + 1), (0, 1, first)] {
            let at = agents.add(node, OWNER_NPC, 1, MODE_AUTOMATED, 100);
            agents.group[at] = group;
            agents.destination[at] = dest;
            agents.arrival_turn[at] = arrival;
            added.push((at as i32, group));
        }
        let mut index = SigningRows::new(ctx, first);
        let rows = index.rows(ctx, 0);
        assert!(rows.ends_with(&added[..2]));
        assert_eq!(rows, rows_at_source(ctx, 0, first));
        assert_eq!(index.rows(ctx, 1), rows_at_source(ctx, 1, first));
        let (_, _, id) = super::super::tests::supply_between(ctx, (0, 1), 1, first + 2, 0);
        let table = ctx.world.get_mut::<ContractTable>();
        table
            .intermediation
            .supply
            .get_mut(&id)
            .unwrap()
            .linked_shipment = Some(added[0].0);
        index.refresh(ctx);
        let remaining = index.rows(ctx, 0);
        assert_eq!(remaining, rows_at_source(ctx, 0, first));
        assert!(!remaining.contains(&added[0]));
        assert!(remaining.contains(&added[1]));
    }

    #[test]
    fn a_confirmed_company_schedule_excludes_overlapping_projections() {
        let first = 3;
        let term = 5;
        let lane = Lane {
            origin: 0,
            destination: 1,
            good: 0,
            units: 1,
            unit_value: 1,
        };
        for aggregate in [false, true] {
            let mut calendar = CompanyCalendar::default();
            let only = DatedCapacity {
                option: CarrierOption {
                    row: 0,
                    carrier: Account::Group(0),
                    cost: 1,
                    own: true,
                },
                units: term,
                ready: first,
                interval: term - 1,
                aggregate,
            };
            let (fit, dates) = calendar.project_dates(lane, 0, first, term, 0, &[only]);
            assert_eq!(fit, term);
            calendar.dates.insert(0, dates);
            let (fit, dates) = calendar.project_dates(lane, 1, first, term, 0, &[only]);
            assert_eq!(fit, 0);
            assert!(dates.is_empty());
        }
    }
}
