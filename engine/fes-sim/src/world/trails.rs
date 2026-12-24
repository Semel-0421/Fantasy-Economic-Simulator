//! Trails: back ways over the tiles between places whose land touches (hex trails, spec 5.2 to 5.4).
//! Derived from the tile file and the config with integer math in a fixed order; never saved.
#[cfg(test)]
mod tests;
use super::nodes::NodeTable;
use crate::error::SimError;
use fes_core::{Fx, RouteTerrain, WorldLevel};
use fes_data::map::route_fault;
use fes_data::{SimulationConfig, TileMap, TileTerrain};
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

/// Doubled time in permille of a week per turn.
const TURN: i64 = 2000;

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
    let mut search = Search::new(&ground, TURN * i64::from(config.trail_max_turns));
    let tile_of = |node: i32| places[places.partition_point(|&(id, _)| id < node)].1;
    let mut trails = Vec::new();
    let mut from = -1;
    for (a, b) in pairs {
        if a != from {
            search.run(&[(a, tile_of(a))]);
            from = a;
        }
        let Some(((time, charge), path)) = search.path_to(tile_of(b)) else {
            continue;
        };
        let turns = div_up(time, TURN).max(1) + i64::from(config.terrain_extra_turns[TRAIL]);
        if turns > i64::from(config.trail_max_turns) {
            continue;
        }
        let least = charge_floor(config, cheapest_road, turns);
        let cost = own_charge(config, charge).max(least);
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
    keep_cheapest(&mut trails, config.trail_max_per_place as usize);
    Ok(trails)
}

/// Rounded-up division; nothing here is negative.
fn div_up(value: i64, by: i64) -> i64 {
    value / by + i64::from(value % by != 0)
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

/// Drops every trail that one of its ends does not list among its `most` cheapest.
fn keep_cheapest(trails: &mut Vec<Trail>, most: usize) {
    let mut ways: Vec<(i32, i32, i32, i32, usize)> = Vec::with_capacity(2 * trails.len());
    for (k, t) in trails.iter().enumerate() {
        ways.push((t.a, t.travel_turns, t.cost_per_unit, t.b, k));
        ways.push((t.b, t.travel_turns, t.cost_per_unit, t.a, k));
    }
    ways.sort_unstable();
    let mut listed = vec![0; trails.len()];
    for own in ways.chunk_by(|x, y| x.0 == y.0) {
        for way in own.iter().take(most) {
            listed[way.4] += 1;
        }
    }
    let mut ends = listed.into_iter();
    trails.retain(|_| ends.next() == Some(2));
}

/// The ends trails may have, cities and villages, with their tiles, by node index.
fn places(tiles: &TileMap, nodes: &NodeTable) -> Vec<(i32, usize)> {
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

/// `(time, charge)`; a path sums both ends of each step, so its values are doubled.
type Reach = (i64, i64);

/// What each tile costs; `None` for water.
struct Ground<'a> {
    tiles: &'a TileMap,
    cost: Vec<Option<Reach>>,
}

impl<'a> Ground<'a> {
    fn new(tiles: &'a TileMap, config: &SimulationConfig) -> Self {
        let cost = tiles
            .terrain
            .iter()
            .zip(&tiles.river)
            .map(|(&terrain, &river)| {
                let river = i64::from(river) * i64::from(config.trail_river_time_permille);
                let t = terrain as usize;
                (terrain != TileTerrain::Water).then(|| {
                    (
                        i64::from(config.trail_tile_time_permille[t]) + river,
                        i64::from(config.trail_tile_charge[t]),
                    )
                })
            })
            .collect();
        Self { tiles, cost }
    }

    /// `so_far` and one step more; `None` over water.
    fn step(&self, so_far: Reach, from: usize, to: usize) -> Option<Reach> {
        let (a, b) = (self.cost[from]?, self.cost[to]?);
        Some((so_far.0 + a.0 + b.0, so_far.1 + a.1 + b.1))
    }

    /// The place each tile is cheapest to reach from, ties to the lower node index; -1 for none.
    fn land(&self, places: &[(i32, usize)]) -> Vec<i32> {
        let mut search = Search::new(self, i64::MAX);
        search.run(places);
        let owner = |label: Option<Label>| label.map_or(-1, |(_, owner)| owner);
        search.best.into_iter().map(owner).collect()
    }

    /// The pairs `(lower, higher)` of places whose land touches.
    fn borders(&self, land: &[i32]) -> BTreeSet<(i32, i32)> {
        let mut pairs = BTreeSet::new();
        for (tile, &a) in land.iter().enumerate() {
            let others = self.tiles.neighbours(tile).map(|to| land[to]);
            pairs.extend(others.filter(|&b| a >= 0 && a < b).map(|b| (a, b)));
        }
        pairs
    }
}

/// How far a tile is, and the start it is reached from.
type Label = (Reach, i32);

/// The cheapest paths from one or more tiles, no farther than `limit` of doubled time.
struct Search<'a> {
    ground: &'a Ground<'a>,
    limit: i64,
    best: Vec<Option<Label>>,
    previous: Vec<u32>,
    touched: Vec<usize>,
    heap: BinaryHeap<Reverse<(Label, usize)>>,
}

impl<'a> Search<'a> {
    fn new(ground: &'a Ground<'a>, limit: i64) -> Self {
        let size = ground.cost.len();
        Self {
            ground,
            limit,
            best: vec![None; size],
            previous: vec![0; size],
            touched: Vec::new(),
            heap: BinaryHeap::new(),
        }
    }

    /// Starts over from `starts`, `(node, tile)` each.
    fn run(&mut self, starts: &[(i32, usize)]) {
        for tile in self.touched.drain(..) {
            self.best[tile] = None;
        }
        for &(node, tile) in starts {
            self.offer(tile, tile, ((0, 0), node));
        }
        while let Some(Reverse((label, tile))) = self.heap.pop() {
            if self.best[tile] == Some(label) {
                self.spread(tile, label);
            }
        }
    }

    fn spread(&mut self, tile: usize, (reach, owner): Label) {
        let ground = self.ground;
        for to in ground.tiles.neighbours(tile) {
            if let Some(next) = ground.step(reach, tile, to) {
                self.offer(to, tile, (next, owner));
            }
        }
    }

    fn offer(&mut self, tile: usize, from: usize, label: Label) {
        let old = self.best[tile];
        if label.0 .0 > self.limit || old.is_some_and(|old| old <= label) {
            return;
        }
        if old.is_none() {
            self.touched.push(tile);
        }
        self.best[tile] = Some(label);
        self.previous[tile] = from as u32;
        self.heap.push(Reverse((label, tile)));
    }

    /// The way from the start to `end`, both ends included.
    fn path_to(&self, end: usize) -> Option<(Reach, Vec<u32>)> {
        let (reach, _) = self.best[end]?;
        let mut path = vec![end as u32];
        let mut at = end;
        while self.previous[at] as usize != at {
            at = self.previous[at] as usize;
            path.push(at as u32);
        }
        path.reverse();
        Some((reach, path))
    }
}
