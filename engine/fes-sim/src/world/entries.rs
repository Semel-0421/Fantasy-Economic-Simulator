//! The land entries of the route table, worked out from the tiles (tile territory, spec 7.3 to 7.6).
//! Derived with whole numbers in a fixed order; never saved.
#[cfg(test)]
mod tests;
use super::gates::{Gate, LastRegion, Levy};
use super::nodes::NodeTable;
use super::tile_costs::{TileCosts, WayCost, WEEK};
use super::tile_search::Search;
use super::tiles::TileHolders;
use super::trails::{keep_first, places, Ground, Trail};
use crate::error::SimError;
use fes_core::{Fx, WorldLevel};
use fes_data::map::route_fault;
use fes_data::{SimulationConfig, TileMap};
use std::collections::{BTreeMap, BTreeSet};

/// A way over land between two settlements, in one direction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LandEntry {
    pub from: i32,
    pub to: i32,
    /// Whole weeks, at least 1.
    pub weeks: i32,
    /// Silver a unit, with the discounts of the tiles.
    pub charge: i32,
    /// `road.base_fee` when a step of the way is by road.
    pub base_fee: i32,
    /// Road from end to end.
    pub road: bool,
    /// The last step is by road.
    pub arrives_by_road: bool,
    /// Without the army and the vehicle.
    pub danger: Fx,
    /// From the tile of `from` to the tile of `to`.
    pub tiles: Vec<u32>,
    /// In the order of the way, which starts in the region of `from`.
    pub gates: Vec<Gate>,
}

/// The land entries by route id. The water routes come first; then both ways of each pair of
/// places, one after the other, by the lower and the higher node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LandEntries {
    pub first_route: usize,
    pub entries: Vec<LandEntry>,
    /// Raw danger of each water route.
    pub water_danger: Vec<i64>,
    /// What each route owes on its cargo, by route id.
    pub levies: Vec<Vec<Levy>>,
}

impl LandEntries {
    /// `None` for a water route.
    pub fn of(&self, route: usize) -> Option<&LandEntry> {
        self.entries.get(route.checked_sub(self.first_route)?)
    }

    pub(super) fn danger(&self, route: usize) -> i64 {
        let land = self.of(route).map(|entry| entry.danger.raw());
        land.unwrap_or_else(|| self.water_danger[route])
    }
}

/// The land of each settlement: the tiles nearest to it over open ground. Roads do not move it
/// (W19).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettlementLand {
    owner: Vec<i32>,
    /// The settlements with their tiles, by node.
    places: Vec<(i32, usize)>,
    /// The pairs `(lower, higher)` whose land touches.
    borders: BTreeSet<(i32, i32)>,
}

impl SettlementLand {
    pub fn new(tiles: &TileMap, nodes: &NodeTable, config: &SimulationConfig) -> Self {
        let places = places(tiles, nodes);
        let ground = Ground::new(tiles, config);
        let owner = ground.land(&places);
        Self {
            borders: ground.borders(&owner),
            owner,
            places,
        }
    }

    /// The settlement whose land a tile is; -1 where none can be reached.
    pub fn of(&self, tile: usize) -> i32 {
        self.owner[tile]
    }

    /// The tile a settlement stands on.
    pub fn tile_of(&self, node: i32) -> Option<usize> {
        let at = self.places.binary_search_by_key(&node, |&(id, _)| id);
        at.ok().map(|at| self.places[at].1)
    }
}

/// What the entries are worked out from; only the costs change in play.
pub struct EntrySource<'a> {
    pub tiles: &'a TileMap,
    pub nodes: &'a NodeTable,
    pub holders: &'a TileHolders,
    pub land: &'a SettlementLand,
    pub costs: &'a TileCosts,
    pub config: &'a SimulationConfig,
}

impl EntrySource<'_> {
    /// Both ways of every pair, by the lower and the higher node.
    pub fn entries(&self) -> Result<Vec<LandEntry>, SimError> {
        let mut ways = self.road_ways();
        let dropped = self.drop_detours(&mut ways);
        let joined: BTreeSet<(i32, i32)> = ways.iter().map(|way| (way.a, way.b)).collect();
        ways.extend(self.open_ways(&joined, &dropped));
        ways.sort_unstable_by_key(|way| (way.a, way.b));
        let mut entries = Vec::with_capacity(2 * ways.len());
        for way in ways {
            let mut back = way.tiles.clone();
            back.reverse();
            entries.push(self.entry((way.a, way.b), way.tiles)?);
            entries.push(self.entry((way.b, way.a), back)?);
        }
        Ok(entries)
    }

    /// From every city along the roads to each next city, and to every village before it. Another
    /// city ends the walk, a village does not.
    fn road_ways(&self) -> Vec<Trail> {
        let mut node_at = vec![-1; self.tiles.terrain.len()];
        for &(node, tile) in &self.land.places {
            node_at[tile] = node;
        }
        let city = |node: i32| node >= 0 && self.nodes.level_of(node) == WorldLevel::City;
        let mut ways = Vec::new();
        for &(from, start) in self.land.places.iter().filter(|&&(node, _)| city(node)) {
            let step = |a: usize, b: usize| {
                let goes_on = a == start || !city(node_at[a]);
                (goes_on && self.costs.is_road(a, b)).then(|| self.costs.step(a, b))?
            };
            let mut search = Search::new(self.tiles, step, i64::MAX);
            search.run(&[(from, start)]);
            // A pair of cities is found from both ends and taken from the lower.
            let mut met: Vec<(i32, usize)> = search
                .reached()
                .iter()
                .map(|&tile| (node_at[tile], tile))
                .filter(|&(to, _)| to >= 0 && to != from && (!city(to) || from < to))
                .collect();
            met.sort_unstable();
            ways.extend(met.into_iter().filter_map(|(to, tile)| {
                let (cost, tiles) = search.path_to(tile)?;
                Some(way((from, to), cost, tiles))
            }));
        }
        ways
    }

    /// Takes out each way that a chain of two others over one city replaces: the chain takes at
    /// most `road.entry_detour_permille` longer, in exact time. The walk gets round a city on the
    /// next road tile and would join it with places far behind.
    ///
    /// The slowest way is asked first, and only ways that still stand make a chain. Otherwise two
    /// near cities would each send a far place over the other, and neither would keep it.
    fn drop_detours(&self, ways: &mut Vec<Trail>) -> BTreeSet<(i32, i32)> {
        let longest = 1000 + i64::from(self.config.road_entry_detour_permille);
        let mut slowest_first = Vec::with_capacity(ways.len());
        // Per place its ways to cities, with their time.
        let mut near = vec![BTreeMap::new(); self.nodes.count()];
        let city = |node: i32| self.nodes.level_of(node) == WorldLevel::City;
        for way in ways.iter() {
            let time = self.time_of(way);
            slowest_first.push((time, way.a, way.b));
            let ends = [(way.a, way.b), (way.b, way.a)];
            for (place, other) in ends.into_iter().filter(|&(_, other)| city(other)) {
                near[place as usize].insert(other, time);
            }
        }
        slowest_first.sort_unstable_by(|a, b| b.cmp(a));
        let mut dropped = BTreeSet::new();
        for (time, a, b) in slowest_first {
            let onward = &near[b as usize];
            let replaced = near[a as usize].iter().any(|(city, there)| {
                let on = onward.get(city);
                on.is_some_and(|on| (there + on) * 1000 <= time * longest)
            });
            if replaced {
                near[a as usize].remove(&b);
                near[b as usize].remove(&a);
                dropped.insert((a, b));
            }
        }
        ways.retain(|way| !dropped.contains(&(way.a, way.b)));
        dropped
    }

    /// In half permille of a week.
    fn time_of(&self, way: &Trail) -> i64 {
        let cost = self.costs.way(&way.tiles).unwrap_or_default();
        cost.half_permille()
    }

    /// The direct way between two places of one continent whose land touches, by today's limits
    /// of a trail. A pair of `dropped` gets one only where it leaves the road.
    fn open_ways(
        &self,
        joined: &BTreeSet<(i32, i32)>,
        dropped: &BTreeSet<(i32, i32)>,
    ) -> Vec<Trail> {
        let limit = WEEK * i64::from(self.config.trail_max_turns);
        let mut search = Search::new(self.tiles, |a, b| self.costs.step(a, b), limit);
        let mut ways = Vec::new();
        let continent = &self.nodes.continent;
        let one_continent = |a: i32, b: i32| continent[a as usize] == continent[b as usize];
        let mut from = -1;
        for &(a, b) in self.land.borders.difference(joined) {
            if !one_continent(a, b) {
                continue;
            }
            let (Some(start), Some(end)) = (self.land.tile_of(a), self.land.tile_of(b)) else {
                continue;
            };
            if a != from {
                search.run(&[(a, start)]);
                from = a;
            }
            let by_road = |tiles: &[u32]| {
                let mut steps = tiles.windows(2);
                steps.all(|w| self.costs.is_road(w[0] as usize, w[1] as usize))
            };
            let found = search
                .path_to(end)
                .filter(|(_, tiles)| !dropped.contains(&(a, b)) || !by_road(tiles));
            ways.extend(found.map(|(cost, tiles)| way((a, b), cost, tiles)));
        }
        // By time alone: a charge changes with the paving, and the pairs must not.
        let time = |way: &Trail| self.time_of(way);
        keep_first(&mut ways, self.config.trail_max_per_place as usize, time);
        ways
    }

    fn entry(&self, (from, to): (i32, i32), tiles: Vec<u32>) -> Result<LandEntry, SimError> {
        let cost = self.costs.way(&tiles).unwrap_or_default();
        let mut last = LastRegion::at(self.nodes, from);
        let (mut gates, mut steps_by_road) = (Vec::new(), 0);
        let mut arrives_by_road = false;
        for pair in tiles.windows(2) {
            let (a, b) = (pair[0] as usize, pair[1] as usize);
            let by_road = self.costs.is_road(a, b);
            steps_by_road += usize::from(by_road);
            arrives_by_road = by_road;
            gates.extend(last.step(self.nodes, self.holders, b, by_road));
        }
        let base_fee = if steps_by_road > 0 {
            self.config.road_base_fee
        } else {
            0
        };
        let weeks = cost.weeks();
        if let Some(fault) = route_fault(i64::from(weeks), cost.charge(), i64::from(base_fee)) {
            let (a, b) = (self.nodes.key_of(from), self.nodes.key_of(to));
            return Err(SimError::Invalid(format!("Way {a}->{b}: {fault}")));
        }
        Ok(LandEntry {
            from,
            to,
            weeks,
            charge: cost.charge() as i32,
            base_fee,
            road: steps_by_road + 1 == tiles.len(),
            arrives_by_road,
            danger: cost.danger(),
            tiles,
            gates,
        })
    }
}

fn way((from, to): (i32, i32), cost: WayCost, mut tiles: Vec<u32>) -> Trail {
    if from > to {
        tiles.reverse();
    }
    Trail {
        a: from.min(to),
        b: from.max(to),
        travel_turns: cost.weeks(),
        cost_per_unit: i32::try_from(cost.charge()).unwrap_or(i32::MAX),
        tiles,
    }
}
