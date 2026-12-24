//! Directed trade links between markets (C# `RouteTable` and `WorldBuilder.BuildRoutes`).
use super::nodes::{build_csr, NodeTable};
use super::trails::{compute_trails, Trail};
use crate::error::SimError;
use fes_core::RouteTerrain;
use fes_data::map::{route_fault, RouteDef};
use fes_data::{MapDef, SimulationConfig};
use std::collections::BTreeSet;

/// Directed routes with stable ids; prehistory may reduce travel time and per-unit cost.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RouteTable {
    pub from: Vec<i32>,
    pub to: Vec<i32>,
    pub travel_turns: Vec<i32>,
    pub cost_per_unit: Vec<i32>,
    pub base_fee: Vec<i32>,
    pub terrain: Vec<u8>,
    /// CSR outgoing routes: routes of node n are `route_index[out_start[n]..out_start[n] + out_count[n]]`.
    pub out_start: Vec<i32>,
    pub out_count: Vec<i32>,
    pub route_index: Vec<i32>,
}

/// Whether goods that arrive by this route pay the tariff and the specialty surcharge of the place:
/// a trail has no gate.
pub fn arrival_levies_apply(routes: &RouteTable, route: usize) -> bool {
    !routes.is_trail(route)
}

impl RouteTable {
    pub fn count(&self) -> usize {
        self.from.len()
    }

    /// A back way over the tiles, not a route of the map data.
    pub fn is_trail(&self, route: usize) -> bool {
        self.terrain[route] == RouteTerrain::Trail as u8
    }

    /// The routes out of every node, by route id.
    pub fn rebuild_out_lists(&mut self, nodes: usize) {
        (self.out_start, self.out_count, self.route_index) =
            build_csr(&self.from, nodes, self.count());
    }

    /// The Road with a charge and the lowest cost per turn, as `(cost_per_unit, travel_turns)`; the
    /// first of equals.
    fn cheapest_road(&self) -> Option<(i32, i32)> {
        (0..self.count())
            .filter(|&r| self.terrain[r] == RouteTerrain::Road as u8 && self.cost_per_unit[r] > 0)
            .map(|r| (self.cost_per_unit[r], self.travel_turns[r]))
            .min_by(|a, b| {
                let cross = |x: &(i32, i32), y: &(i32, i32)| i64::from(x.0) * i64::from(y.1);
                cross(a, b).cmp(&cross(b, a))
            })
    }

    /// A route of the map data with its terrain counted: extra turns and scaled charges (DEC-025).
    /// A charge never becomes free.
    fn push(
        &mut self,
        ends: (i32, i32),
        r: &RouteDef,
        config: &SimulationConfig,
    ) -> Result<(), SimError> {
        let terrain = r.terrain as usize;
        let cost = config.terrain_cost_multiplier[terrain];
        let charge = |value: i32| match i64::from(value) {
            0 => 0,
            value => cost.mul_int(value).max(fes_data::money::LEAST_ROUTE_CHARGE),
        };
        let turns = i64::from(r.travel_turns) + i64::from(config.terrain_extra_turns[terrain]);
        let (unit, fee) = (charge(r.cost_per_unit), charge(r.base_fee));
        if let Some(fault) = route_fault(turns, unit, fee) {
            return Err(SimError::Invalid(format!(
                "Route {}->{} with its terrain {:?}: {fault}",
                r.from_key, r.to_key, r.terrain
            )));
        }
        self.from.push(ends.0);
        self.to.push(ends.1);
        self.terrain.push(r.terrain as u8);
        self.travel_turns.push(turns as i32);
        self.cost_per_unit.push(unit as i32);
        self.base_fee.push(fee as i32);
        Ok(())
    }

    /// Both ways of each trail, after the routes of the map data. Their values hold the terrain.
    fn push_trails(&mut self, trails: &[Trail]) {
        for t in trails {
            for (from, to) in [(t.a, t.b), (t.b, t.a)] {
                self.from.push(from);
                self.to.push(to);
                self.terrain.push(RouteTerrain::Trail as u8);
                self.travel_turns.push(t.travel_turns);
                self.cost_per_unit.push(t.cost_per_unit);
                self.base_fee.push(0);
            }
        }
    }
}

/// The tiles under the trails, derived from the map like the trails themselves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrailPaths {
    /// The routes of the map data come before this one.
    pub first_route: usize,
    /// `tiles[k]` belongs to route `first_route + 2k`, and reversed to the way back after it.
    pub tiles: Vec<Vec<u32>>,
}

impl TrailPaths {
    /// The tiles under a route from its start to its end; empty for a route of the map data.
    pub fn of(&self, route: usize) -> Vec<u32> {
        let Some(k) = route.checked_sub(self.first_route) else {
            return Vec::new();
        };
        let mut path = self.tiles[k / 2].clone();
        if k % 2 == 1 {
            path.reverse();
        }
        path
    }
}

/// The routes of the map data, then the trails of its tiles. A bad route or trail builds nothing.
pub fn build_routes(
    map: &MapDef,
    nodes: &NodeTable,
    config: &SimulationConfig,
) -> Result<(RouteTable, TrailPaths), SimError> {
    let count = map.routes.len();
    let ends = map
        .routes
        .iter()
        .map(|r| resolve(r, nodes))
        .collect::<Result<Vec<_>, _>>()?;
    let mut table = RouteTable::default();
    for (r, &ends) in map.routes.iter().zip(&ends) {
        table.push(ends, r, config)?;
    }
    let trails = map.tiles.as_ref().map_or(Ok(Vec::new()), |tiles| {
        let joined: BTreeSet<_> = ends.into_iter().collect();
        let direct = |a, b| joined.contains(&(a, b)) || joined.contains(&(b, a));
        compute_trails(tiles, nodes, config, &direct, table.cheapest_road())
    })?;
    table.push_trails(&trails);
    table.rebuild_out_lists(nodes.count());
    let paths = TrailPaths {
        first_route: count,
        tiles: trails.into_iter().map(|t| t.tiles).collect(),
    };
    Ok((table, paths))
}

/// The end nodes of a route of the map data, whose values must be in range.
fn resolve(r: &RouteDef, nodes: &NodeTable) -> Result<(i32, i32), SimError> {
    let from = nodes
        .try_find(&r.from_key)
        .ok_or_else(|| SimError::Invalid(format!("Route from unknown node '{}'.", r.from_key)))?;
    let to = nodes
        .try_find(&r.to_key)
        .ok_or_else(|| SimError::Invalid(format!("Route to unknown node '{}'.", r.to_key)))?;
    match r.fault() {
        Some(fault) => Err(SimError::Invalid(fault)),
        None => Ok((from.0, to.0)),
    }
}
