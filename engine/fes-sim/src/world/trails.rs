//! Trails: back ways over the tiles between places whose land touches (hex trails, spec 5.2 to 5.4).
//! Derived from the tile file and the config with integer math in a fixed order; never saved.
#[cfg(test)]
mod tests;
use super::nodes::NodeTable;
use super::tile_costs::{WayCost, WEEK};
use super::tile_search::Search;
use crate::error::SimError;
use fes_core::{Fx, RouteTerrain, WorldLevel};
use fes_data::map::route_fault;
use fes_data::{SimulationConfig, TileMap, TileTerrain};
use std::collections::BTreeSet;

const TRAIL: usize = RouteTerrain::Trail as usize;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trail {
    /// The lower node index.
    pub a: i32,
    pub b: i32,
    pub travel_turns: i32,
    pub cost_per_unit: i32,
    /// From the tile of `a` to the tile of `b`.
    pub tiles: Vec<u32>,
}

/// The trails of a map, sorted by `(a, b)`. `direct` answers whether the map data has a route
/// between two nodes, either way. `cheapest_road` is `(cost_per_unit, travel_turns)` of the Road
/// that charges and has the lowest cost per turn. A trail longer or dearer than a route
/// may be is refused.
pub fn compute_trails(
    tiles: &TileMap,
    nodes: &NodeTable,
    config: &SimulationConfig,
    direct: &dyn Fn(i32, i32) -> bool,
    cheapest_road: Option<(i32, i32)>,
) -> Result<Vec<Trail>, SimError> {
    let places = places(tiles, nodes);
    let ground = Ground::new(tiles, config);
    let mut pairs = ground.borders(&ground.land(&places));
    pairs.retain(|&(a, b)| {
        nodes.continent[a as usize] == nodes.continent[b as usize] && !direct(a, b)
    });
    let limit = WEEK * i64::from(config.trail_max_turns);
    let mut search = Search::new(tiles, |a, b| ground.step(a, b), limit);
    let tile_of = |node: i32| places[places.partition_point(|&(id, _)| id < node)].1;
    let mut trails = Vec::new();
    let mut from = -1;
    for (a, b) in pairs {
        if a != from {
            search.run(&[(a, tile_of(a))]);
            from = a;
        }
        let Some((way, path)) = search.path_to(tile_of(b)) else {
            continue;
        };
        let turns = i64::from(way.weeks()) + i64::from(config.terrain_extra_turns[TRAIL]);
        if turns > i64::from(config.trail_max_turns) {
            continue;
        }
        let least = charge_floor(config, cheapest_road, turns);
        let cost = own_charge(config, way.doubled_charge()).max(least);
        let cost = i64::try_from(cost).unwrap_or(i64::MAX);
        if let Some(fault) = route_fault(turns, cost, 0) {
            let (a, b) = (nodes.key_of(a), nodes.key_of(b));
            return Err(SimError::Invalid(format!("Trail {a}->{b}: {fault}")));
        }
        trails.push(Trail {
            a,
            b,
            travel_turns: turns as i32,
            cost_per_unit: cost as i32,
            tiles: path,
        });
    }
    keep_first(&mut trails, config.trail_max_per_place as usize, |t| {
        (t.travel_turns, t.cost_per_unit)
    });
    Ok(trails)
}

/// A path's doubled charge by the terrain's multiplier, rounded up.
fn own_charge(config: &SimulationConfig, doubled: i64) -> i128 {
    let whole = i128::from(doubled) * i128::from(config.terrain_cost_multiplier[TRAIL].raw());
    let by = 2 * i128::from(Fx::ONE_RAW);
    (whole + by - 1) / by
}

/// The least a trail of `turns` charges: a share of the cheapest road's charge per turn, and never
/// nothing.
fn charge_floor(config: &SimulationConfig, road: Option<(i32, i32)>, turns: i64) -> i128 {
    let least = i128::from(fes_data::money::LEAST_TRAIL_CHARGE);
    let Some((cost, road_turns)) = road else {
        return least;
    };
    let share = i128::from(config.trail_min_cost_per_unit_permille);
    let top = share * i128::from(cost) * i128::from(turns);
    let by = 1000 * i128::from(road_turns);
    ((top + by - 1) / by).max(least)
}

/// Drops every way that one of its ends does not list among its `most` first by `rank`, then by the
/// other end.
pub(super) fn keep_first<R: Ord>(ways: &mut Vec<Trail>, most: usize, rank: impl Fn(&Trail) -> R) {
    let mut order = Vec::with_capacity(2 * ways.len());
    for (k, way) in ways.iter().enumerate() {
        order.push((way.a, rank(way), way.b, k));
        order.push((way.b, rank(way), way.a, k));
    }
    order.sort_unstable();
    let mut listed = vec![0; ways.len()];
    for own in order.chunk_by(|x, y| x.0 == y.0) {
        for way in own.iter().take(most) {
            listed[way.3] += 1;
        }
    }
    let mut ends = listed.into_iter();
    ways.retain(|_| ends.next() == Some(2));
}

/// The ends trails may have, cities and villages, with their tiles, by node index.
pub(super) fn places(tiles: &TileMap, nodes: &NodeTable) -> Vec<(i32, usize)> {
    let mut places: Vec<(i32, usize)> = tiles
        .node_key
        .iter()
        .enumerate()
        .filter_map(|(tile, key)| Some((nodes.try_find(key.as_deref()?)?.0, tile)))
        .filter(|&(node, _)| matches!(nodes.level_of(node), WorldLevel::City | WorldLevel::Village))
        .collect();
    places.sort_unstable();
    places
}

/// What each tile costs; `None` for water.
pub(super) struct Ground<'a> {
    tiles: &'a TileMap,
    /// Half a step each: a path sums both ends of its steps, so its values are doubled.
    cost: Vec<Option<WayCost>>,
}

impl<'a> Ground<'a> {
    pub(super) fn new(tiles: &'a TileMap, config: &SimulationConfig) -> Self {
        let cost = tiles
            .terrain
            .iter()
            .zip(&tiles.river)
            .map(|(&terrain, &river)| {
                let river = i64::from(river) * i64::from(config.trail_river_time_permille);
                let t = terrain as usize;
                (terrain != TileTerrain::Water).then(|| {
                    WayCost::open(
                        i64::from(config.trail_tile_time_permille[t]) + river,
                        i64::from(config.trail_tile_charge[t]),
                    )
                })
            })
            .collect();
        Self { tiles, cost }
    }

    /// `None` over water.
    fn step(&self, from: usize, to: usize) -> Option<WayCost> {
        Some(self.cost[from]? + self.cost[to]?)
    }

    /// The place each tile is cheapest to reach from, ties to the lower node index; -1 for none.
    pub(super) fn land(&self, places: &[(i32, usize)]) -> Vec<i32> {
        let mut search = Search::new(self.tiles, |a, b| self.step(a, b), i64::MAX);
        search.run(places);
        search.owners()
    }

    /// The pairs `(lower, higher)` of places whose land touches.
    pub(super) fn borders(&self, land: &[i32]) -> BTreeSet<(i32, i32)> {
        let mut pairs = BTreeSet::new();
        for (tile, &a) in land.iter().enumerate() {
            let others = self.tiles.neighbours(tile).map(|to| land[to]);
            pairs.extend(others.filter(|&b| a >= 0 && a < b).map(|b| (a, b)));
        }
        pairs
    }
}
