//! V45 company utilisation and the V54 jurisdiction estimates.
use crate::agents::cargo::merchant_holder;
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::intermediation::{IntermediationState, OpeningUtilisation, SettlementStatus};
use crate::agents::{AgentTable, CargoTable, ContractTable, GroupTable};
use crate::clock::WEEKS_PER_QUARTER;
use crate::world::{NodeBanks, NodeTable, WorldState};
use crate::SimContext;
use fes_core::WorldLevel;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

const QUARTER: i64 = WEEKS_PER_QUARTER as i64;

/// Quote using the group's previous quarter, or the V54 estimate for its headquarters.
pub fn group_utilisation(ctx: &SimContext, group: i32) -> (i64, i64) {
    group_utilisation_at(ctx, group, None)
}

pub(crate) fn group_utilisation_at(
    ctx: &SimContext,
    group: i32,
    projected_headquarters: Option<i32>,
) -> (i64, i64) {
    let rows: Vec<_> = npc_rows(ctx)
        .filter_map(|(row, owner)| (owner == group).then_some(row))
        .collect();
    let carriers = |nation| Cow::Owned(carrier_rows(ctx, nation).collect());
    ratio_of(ctx, (group, &rows), projected_headquarters, carriers)
}

/// The rows both estimates walk, read once and shared by the quotes of one pass. Valid while no
/// NPC row changes its owner or group and no carrier group moves.
#[derive(Debug, Default)]
pub(crate) struct Fleets(OnceLock<FleetRows>);

#[derive(Debug, Default)]
struct FleetRows {
    groups: BTreeMap<i32, Vec<i32>>,
    /// By nation of the carrier group's headquarters.
    carriers: BTreeMap<i32, Vec<(i32, i32)>>,
}

impl Fleets {
    /// `group_utilisation` over the kept rows.
    pub(crate) fn utilisation(&self, ctx: &SimContext, group: i32) -> (i64, i64) {
        let fleets = self.0.get_or_init(|| FleetRows::build(ctx));
        let rows = fleets.groups.get(&group).map_or(&[][..], Vec::as_slice);
        let carriers = |nation| {
            let rows = fleets.carriers.get(&nation);
            Cow::Borrowed(rows.map_or(&[][..], Vec::as_slice))
        };
        let ratio = ratio_of(ctx, (group, rows), None, carriers);
        #[cfg(feature = "testing")]
        assert_eq!(ratio, group_utilisation(ctx, group), "fleet of {group}");
        ratio
    }
}

impl FleetRows {
    fn build(ctx: &SimContext) -> Self {
        let mut fleets = Self::default();
        for (row, group) in npc_rows(ctx) {
            fleets.groups.entry(group).or_default().push(row);
            if group_kind(ctx, group) == Some(KIND_CARRIER) {
                let nation = headquarters_nation(ctx, group);
                let carriers = fleets.carriers.entry(nation).or_default();
                carriers.push((row, group));
            }
        }
        fleets
    }
}

fn ratio_of<'a>(
    ctx: &SimContext,
    (group, rows): (i32, &[i32]),
    projected_headquarters: Option<i32>,
    carriers: impl FnOnce(i32) -> Cow<'a, [(i32, i32)]>,
) -> (i64, i64) {
    ctx.world
        .probe()
        .count(crate::probe::Counter::GroupUtilisation, 1);
    let contracts = &ctx.world.get::<ContractTable>().intermediation;
    if ctx.turn() >= WEEKS_PER_QUARTER {
        let (weeks, observed) =
            previous_weeks(ctx, contracts, rows.iter().map(|&row| (row, group)));
        if observed {
            return clamp_utilisation(weeks, rows.len() as i64 * QUARTER);
        }
    }
    let nation = projected_headquarters.map_or_else(
        || headquarters_nation(ctx, group),
        |home| nation_of(ctx, home),
    );
    jurisdiction_utilisation(ctx, nation, rows, carriers)
}

/// Estimate a general merchant's carrier utilisation using its home jurisdiction.
pub fn entrant_utilisation(ctx: &SimContext, home: i32, own_rows: &[i32]) -> (i64, i64) {
    let carriers = |nation| Cow::Owned(carrier_rows(ctx, nation).collect());
    jurisdiction_utilisation(ctx, nation_of(ctx, home), own_rows, carriers)
}

/// Record one finally compared load in the shipper's jurisdiction, including a load left unsent.
/// Call once for the load itself, after comparing alternatives. Previewing a quote records nothing.
pub fn record_compared_load(ctx: &mut SimContext, shipper_home: i32, travel_weeks: i32) {
    let nation = nation_of(ctx, shipper_home);
    if nation >= 0 && travel_weeks > 0 {
        ctx.world
            .get_mut::<ContractTable>()
            .intermediation
            .jurisdiction_compared_trip_weeks
            .entry(nation)
            .or_default()
            .current += i64::from(travel_weeks);
    }
}

/// Freeze opening R8 comparison evidence by nation before the opening assignment changes rows.
/// The caller supplies each nation's compared travel weeks, including loads left unsent.
pub fn record_opening_utilisation(
    ctx: &mut SimContext,
    compared_trip_weeks: impl IntoIterator<Item = (i32, i64)>,
) {
    if ctx.turn() != 0
        || !ctx
            .world
            .get::<ContractTable>()
            .intermediation
            .opening_utilisation
            .is_empty()
    {
        return;
    }
    let mut opening: BTreeMap<_, _> = (0..ctx
        .services
        .get::<NodeTable>()
        .level_count(WorldLevel::Nation))
        .map(|nation| {
            (
                nation,
                OpeningUtilisation {
                    numerator: 0,
                    denominator: 0,
                },
            )
        })
        .collect();
    for (nation, weeks) in compared_trip_weeks {
        if let Some(entry) = opening.get_mut(&nation) {
            entry.numerator += weeks.max(0);
        }
    }
    for &home in &ctx.world.get::<AgentTable>().home {
        if let Some(entry) = opening.get_mut(&nation_of(ctx, home)) {
            entry.denominator += QUARTER;
        }
    }
    ctx.world
        .get_mut::<ContractTable>()
        .intermediation
        .opening_utilisation = opening;
}

fn jurisdiction_utilisation<'a>(
    ctx: &SimContext,
    nation: i32,
    own_rows: &[i32],
    carriers: impl FnOnce(i32) -> Cow<'a, [(i32, i32)]>,
) -> (i64, i64) {
    let contracts = &ctx.world.get::<ContractTable>().intermediation;
    let opening = ctx.turn() < WEEKS_PER_QUARTER;
    let fixed = contracts.opening_utilisation.get(&nation);
    if let Some(fixed) = fixed.filter(|fixed| opening && fixed.denominator > 0) {
        return clamp_utilisation(fixed.numerator, fixed.denominator);
    }
    let carrier_rows = carriers(nation);
    if !opening {
        let (weeks, observed) = previous_weeks(ctx, contracts, carrier_rows.iter().copied());
        if observed {
            return clamp_utilisation(weeks, carrier_rows.len() as i64 * QUARTER);
        }
    }
    let owners = &ctx.world.get::<AgentTable>().owner;
    let eligible: BTreeSet<_> = carrier_rows
        .iter()
        .map(|&(row, _)| row)
        .chain(
            own_rows
                .iter()
                .copied()
                .filter(|&row| owners.get(row as usize) == Some(&OWNER_NPC)),
        )
        .collect();
    let numerator = if opening {
        fixed.map_or(0, |record| record.numerator)
    } else {
        contracts
            .jurisdiction_compared_trip_weeks
            .get(&nation)
            .map_or(0, |weeks| weeks.previous)
    };
    clamp_utilisation(numerator, eligible.len() as i64 * QUARTER)
}

fn previous_weeks(
    ctx: &SimContext,
    contracts: &IntermediationState,
    rows: impl Iterator<Item = (i32, i32)>,
) -> (i64, bool) {
    let boundary = ctx.turn() - ctx.turn() % WEEKS_PER_QUARTER;
    let mut weeks = 0;
    let mut observed = false;
    for (row, group) in rows {
        let previous_group = contracts
            .membership
            .get(&row)
            .and_then(|changes| changes.iter().find(|change| change.turn >= boundary))
            .map_or(group, |change| change.previous_group);
        if let Some(record) = contracts
            .row_trip_weeks
            .get(&row)
            .filter(|record| record.observed && group == previous_group)
        {
            weeks += record.previous;
            observed = true;
        }
    }
    (weeks, observed)
}

fn clamp_utilisation(weeks: i64, available: i64) -> (i64, i64) {
    if available <= 0 {
        return (1, QUARTER);
    }
    (weeks.clamp(available / QUARTER, available), available)
}

fn npc_rows(ctx: &SimContext) -> impl Iterator<Item = (i32, i32)> + '_ {
    let agents = ctx.world.get::<AgentTable>();
    (0..agents.count())
        .filter(|&row| agents.owner[row] == OWNER_NPC)
        .map(|row| (row as i32, agents.group[row]))
}

fn carrier_rows(ctx: &SimContext, nation: i32) -> impl Iterator<Item = (i32, i32)> + '_ {
    npc_rows(ctx).filter(move |&(_, group)| {
        group_kind(ctx, group) == Some(KIND_CARRIER) && headquarters_nation(ctx, group) == nation
    })
}

fn group_kind(ctx: &SimContext, group: i32) -> Option<u8> {
    let groups = ctx.world.get::<GroupTable>();
    groups.kind.get(group as usize).copied()
}

pub(in crate::agents::intermediation) fn group_headquarters(
    ctx: &SimContext,
    group: i32,
) -> Option<i32> {
    headquarters_in(&ctx.world, group)
}

pub(in crate::agents::intermediation) fn headquarters_in(
    world: &WorldState,
    group: i32,
) -> Option<i32> {
    let groups = world.get::<GroupTable>();
    let contracts = &world.get::<ContractTable>().intermediation;
    contracts.groups.get(&group).map_or_else(
        || groups.node.get(group as usize).copied(),
        |metadata| Some(metadata.headquarters),
    )
}

fn headquarters_nation(ctx: &SimContext, group: i32) -> i32 {
    group_headquarters(ctx, group).map_or(-1, |home| nation_of(ctx, home))
}

fn nation_of(ctx: &SimContext, node: i32) -> i32 {
    let nodes = ctx.services.get::<NodeTable>();
    if node < 0 || node as usize >= nodes.count() {
        return -1;
    }
    ctx.services.get::<NodeBanks>().nation_of(nodes, node)
}

pub(in crate::agents) fn record_week(ctx: &mut SimContext) {
    let turn = ctx.turn();
    let contracts = ctx.world.get::<ContractTable>();
    let agents = ctx.world.get::<AgentTable>();
    let mut travelling = BTreeSet::new();
    if !contracts.detailed_carriage.is_empty() {
        for (holder, _, lot) in ctx.world.get::<CargoTable>().basis_lots() {
            let Some(id) = lot.contract_id() else {
                continue;
            };
            if contracts.aggregate_carriage.contains_key(&id) {
                continue;
            }
            let Some(assignment) = contracts.detailed_carriage.get(&id) else {
                continue;
            };
            let row = assignment.row as usize;
            if holder == merchant_holder(assignment.row)
                && agents.destination[row] >= 0
                && turn < agents.arrival_turn[row]
                && lot.freight_source().is_some()
                && contracts.intermediation.carriage[&id].status != SettlementStatus::Closed
            {
                travelling.insert(assignment.row);
            }
        }
    }
    for shipment in contracts.intermediation.shipments.values() {
        let aggregate = contracts
            .aggregate_carriage
            .contains_key(&shipment.contract);
        let direct = shipment.direct_facility().is_some() && turn > shipment.dispatch_turn;
        if (aggregate || direct)
            && shipment.units > 0
            && (shipment.dispatch_turn..shipment.arrival_turn).contains(&turn)
        {
            travelling.insert(shipment.carrying_row);
        }
    }

    let contracts = &mut ctx.world.get_mut::<ContractTable>().intermediation;
    for row in travelling {
        contracts.row_trip_weeks.entry(row).or_default().current += 1;
    }
}

pub(crate) fn finish_quarter(ctx: &mut SimContext) {
    if !ctx.clock().is_quarter_end()
        || ctx.world.try_get::<ContractTable>().is_none()
        || ctx.world.try_get::<AgentTable>().is_none()
        || ctx.world.try_get::<GroupTable>().is_none()
    {
        return;
    }
    let observed: BTreeSet<_> = npc_rows(ctx)
        .filter(|&(_, group)| {
            matches!(
                group_kind(ctx, group),
                Some(KIND_CARRIER | KIND_TRADING_COMPANY)
            )
        })
        .map(|(row, _)| row)
        .collect();
    let contracts = &mut ctx.world.get_mut::<ContractTable>().intermediation;
    contracts
        .row_trip_weeks
        .retain(|row, _| observed.contains(row));
    for row in observed {
        let record = contracts.row_trip_weeks.entry(row).or_default();
        record.previous = std::mem::take(&mut record.current);
        record.observed = true;
    }
    for record in contracts.jurisdiction_compared_trip_weeks.values_mut() {
        record.previous = std::mem::take(&mut record.current);
        record.observed = true;
    }
}
