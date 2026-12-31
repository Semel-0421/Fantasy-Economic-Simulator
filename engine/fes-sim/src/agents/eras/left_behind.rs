//! At the yearly tax, close only the private workshops left behind (X1 to X4).
use super::MethodShares;
use crate::agents::asset_prices::Refs;
use crate::agents::facilities::closing::{close_after_harvest, close_if_free, is_leaving};
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::KIND_STATE_ENTERPRISE;
use crate::agents::production::{
    lines::{output_cells, Lines},
    seasonal_output,
};
use crate::agents::{DemandForecast, FacilityTable, GroupTable};
use crate::clock::WEEKS_PER_YEAR;
use crate::context::SimContext;
use crate::events::EventBus;
use crate::seasons::crops::{Closing, StandingCrops};
use crate::world::WorldState;
use fes_core::Fx;
use std::collections::BTreeMap;

/// Only a type that has a later method can fall behind the rest of its trade.
fn left_behind(
    world: &WorldState,
    r: Refs,
    shares: &MethodShares,
    lines: &Lines,
    f: usize,
) -> bool {
    let table = world.get::<FacilityTable>();
    let def = &r.db.facilities[table.def_index[f] as usize];
    let group = table.group[f];
    let groups = world.get::<GroupTable>();
    if table.owner[f] != OWNER_NPC
        || def.state_owned
        || is_leaving(world, f)
        || group >= 0
            && (groups.is_player[group as usize] != 0
                || groups.kind[group as usize] == KIND_STATE_ENTERPRISE)
    {
        return false;
    }
    let current = table.method[f];
    if def
        .methods
        .last()
        .is_some_and(|method| method.era > current)
    {
        let nation = r.banks.nation_of(r.nodes, table.node[f]);
        if r.db
            .trade(def)
            .is_some_and(|trade| shares.newer_permille(nation, trade, current) > 500)
        {
            return true;
        }
    }
    // Read the same reachable market as the forecast. Missing evidence is not zero demand.
    let Some(cell) = output_cells(lines, f).next().filter(|&c| c >= 0) else {
        return false;
    };
    let recipe = table.recipe_of(r.db, f);
    let forecast = world.get::<DemandForecast>();
    let limit = Fx::from_permille(r.db.config.eras.left_use_permille).raw();
    forecast
        .by_recipe
        .get(&(cell, recipe.index as u32))
        .is_some_and(|p| p.used < limit)
}

/// A tied workshop keeps its place until it closes. From then on count a full year.
fn occupied(world: &WorldState, turn: i32) -> BTreeMap<i32, i32> {
    let table = world.get::<FacilityTable>();
    let mut counts = BTreeMap::new();
    for (f, &due) in table.due.iter().enumerate() {
        if due < 0 {
            continue;
        }
        let closed = table.closed[f];
        if is_leaving(world, f) || (closed >= 0 && turn - closed < WEEKS_PER_YEAR) {
            *counts.entry(table.node[f]).or_default() += 1;
        }
    }
    counts
}

/// Losses are negative profits. Resolve ties by row, without charging a place for a sale.
pub(crate) fn mark_due(
    (world, events): (&mut WorldState, &mut EventBus),
    r: Refs,
    shares: &MethodShares,
    lines: &Lines,
    losses: &mut [(usize, i64)],
    turn: i32,
) -> Vec<usize> {
    let rules = &r.db.config.eras;
    let mut counts = occupied(world, turn);
    let table = world.get::<FacilityTable>();
    losses.sort_unstable_by_key(|&(f, profit)| (table.node[f], profit, f));
    let mut marked = Vec::new();
    for &(f, _) in losses.iter() {
        let count = counts.entry(table.node[f]).or_default();
        if *count < rules.closures_per_place && left_behind(world, r, shares, lines, f) {
            *count += 1;
            marked.push(f);
        }
    }
    for &f in &marked {
        let table = world.get_mut::<FacilityTable>();
        table.due[f] = turn;
        if seasonal_output(r.db, table.recipe_of(r.db, f)).is_some() {
            close_after_harvest(world, events, turn, f);
        } else {
            world
                .get_mut::<StandingCrops>()
                .set_closing(f, Closing::WhenFree);
        }
    }
    marked
}

pub(super) fn close_due(ctx: &mut SimContext) {
    let table = ctx.world.get::<FacilityTable>();
    let crops = ctx.world.get::<StandingCrops>();
    let waiting = |&f: &usize| {
        table.due[f] >= 0 && matches!(crops.closing(f), Closing::WhenFree | Closing::AtYearEnd)
    };
    let rows: Vec<_> = (0..table.count()).filter(waiting).collect();
    for f in rows {
        close_if_free(ctx, f);
    }
}
