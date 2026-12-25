//! What C# `ArbitrageMerchantBehavior.Initialize` derives once from the map and config: per-node
//! specialty categories, ports for crossers, the way toward each continent, licensing rows, and
//! the per-level and per-vehicle limits.
use super::job::LevelLimits;
use crate::agents::PolicyState;
use crate::context::SimContext;
use crate::economy::MarketFlows;
use crate::world::{NodeBanks, NodeSpecialties, NodeTable, RoadDistances, RouteTable};
use fes_core::{Fx, QualityGrade};
use std::collections::VecDeque;

#[derive(Default)]
pub struct Statics {
    pub category_count: usize,
    /// Per (node, category): 1 when one of the node's specialty goods is in it.
    pub category_specialty: Vec<u8>,
    /// Per node: a large enough group based here may sail whatever its personality.
    pub node_port: Vec<u8>,
    /// Per (node, continent): the first route of the fewest hops there, or -1.
    pub route_toward: Vec<i32>,
    /// The build of the distances, and so of the routes, that `route_toward` belongs to.
    pub routes_build: u64,
    /// Per node: its row in `PolicyState::licensed`.
    pub license_row: Vec<i32>,
    pub levels: Vec<LevelLimits>,
    pub vehicle_capacity: Vec<i64>,
    pub vehicle_cost: Vec<i64>,
    /// Per vehicle: the factor on a route's per-unit charge, cost over capacity (DEC-139).
    pub vehicle_unit: Vec<i64>,
    pub vehicle_danger: Vec<i64>,
    pub vehicle_premium: Vec<i64>,
}

/// A vehicle's per-unit carriage factor: cost over capacity, so a bigger vehicle pays less per
/// unit. The cost itself when the capacity is not positive.
pub fn unit_factor(cost_raw: i64, capacity_raw: i64) -> i64 {
    if capacity_raw <= 0 {
        return cost_raw;
    }
    cost_raw * Fx::ONE_RAW / capacity_raw
}

impl Statics {
    pub fn new(ctx: &SimContext) -> Self {
        let db = &ctx.services.database;
        let c = &db.config;
        let nodes = ctx.services.get::<NodeTable>();
        let routes = ctx.services.get::<RouteTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let categories = ctx.services.get::<MarketFlows>().category_count;
        let specialties = ctx.services.get::<NodeSpecialties>();
        let mut category_specialty = vec![0u8; nodes.count() * categories];
        for n in 0..nodes.count() {
            let start = specialties.start[n] as usize;
            for k in start..start + specialties.count[n] as usize {
                let low = specialties.base_good[k] as usize * QualityGrade::COUNT;
                let category = db.goods[low].category_index as usize;
                category_specialty[n * categories + category] = 1;
            }
        }
        let mut node_port = vec![0u8; nodes.count()];
        for r in 0..routes.count() {
            let (from, to) = (routes.from[r] as usize, routes.to[r] as usize);
            if c.merchant_port_crossers && nodes.continent[from] != nodes.continent[to] {
                node_port[from] = 1;
            }
        }
        let policy = ctx.world.get::<PolicyState>();
        let license_row = (0..nodes.count() as i32)
            .map(|n| match banks.nation_of(nodes, n) {
                nation if nation < 0 => policy.nation_count as i32,
                nation => nation,
            })
            .collect();
        let levels = (0..c.merchant_max_weight.len())
            .map(|l| LevelLimits {
                max_weight: c.merchant_max_weight[l],
                max_size: c.merchant_max_size[l],
                upkeep: c.merchant_upkeep[l],
            })
            .collect();
        Self {
            category_count: categories,
            category_specialty,
            node_port,
            route_toward: ways_toward(nodes, routes),
            routes_build: ctx.services.get::<RoadDistances>().generation(),
            license_row,
            levels,
            vehicle_capacity: c
                .merchant_vehicle_capacity
                .iter()
                .map(|f| f.raw())
                .collect(),
            vehicle_cost: c.merchant_vehicle_cost.iter().map(|f| f.raw()).collect(),
            vehicle_unit: c
                .merchant_vehicle_cost
                .iter()
                .zip(&c.merchant_vehicle_capacity)
                .map(|(cost, capacity)| unit_factor(cost.raw(), capacity.raw()))
                .collect(),
            vehicle_danger: c.merchant_vehicle_danger.iter().map(|f| f.raw()).collect(),
            vehicle_premium: c.merchant_vehicle_premium.iter().map(|f| f.raw()).collect(),
        }
    }
}

/// C# `PrepareWaysHome`: a breadth-first search back from each continent's nodes.
fn ways_toward(nodes: &NodeTable, routes: &RouteTable) -> Vec<i32> {
    let continents = nodes.continent_count() as usize;
    let mut toward = vec![-1i32; nodes.count() * continents];
    let mut into = vec![Vec::new(); nodes.count()];
    for r in 0..routes.count() {
        into[routes.to[r] as usize].push(r);
    }
    for c in 0..continents {
        let mut seen: Vec<bool> = nodes.continent.iter().map(|&k| k == c as i32).collect();
        let mut frontier: VecDeque<i32> = (0..nodes.count() as i32)
            .filter(|&n| seen[n as usize])
            .collect();
        while let Some(at) = frontier.pop_front() {
            let mut way = Way {
                seen: &mut seen,
                toward: &mut toward[..],
                frontier: &mut frontier,
            };
            way.step_back(routes, &into[at as usize], c, continents);
        }
    }
    toward
}

/// One continent's search state in `ways_toward`.
struct Way<'a> {
    seen: &'a mut [bool],
    toward: &'a mut [i32],
    frontier: &'a mut VecDeque<i32>,
}

impl Way<'_> {
    /// Every unseen node that one of the routes `into` a node leaves goes that way toward
    /// continent `c`.
    fn step_back(&mut self, routes: &RouteTable, into: &[usize], c: usize, continents: usize) {
        for &r in into {
            let from = routes.from[r] as usize;
            if self.seen[from] {
                continue;
            }
            self.seen[from] = true;
            self.toward[from * continents + c] = r as i32;
            self.frontier.push_back(from as i32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fes_core::RouteTerrain;

    /// Accepted (hex trails, spec 7): a stranded group goes to its ship by the back way.
    #[test]
    fn ways_home_use_trails() {
        let sim = crate::SimulationBuilder::from_data(
            &fes_data::FileDataSource::new(fes_core::testing::flat_free_data_dir()),
            42,
        )
        .unwrap()
        .build()
        .unwrap();
        let nodes = sim.context().services.get::<NodeTable>();
        let on =
            |c: i32| (0..nodes.count() as i32).filter(move |&n| nodes.continent[n as usize] == c);
        let (start, port) = (on(0).next().unwrap(), on(0).nth(1).unwrap());
        let abroad = on(1).next().unwrap();
        let toward = |from: Vec<i32>, to: Vec<i32>, terrain: Vec<u8>| {
            let routes = RouteTable {
                from,
                to,
                terrain,
                ..RouteTable::default()
            };
            ways_toward(nodes, &routes)[start as usize * nodes.continent_count() as usize + 1]
        };
        let (sea, trail) = (RouteTerrain::Sea as u8, RouteTerrain::Trail as u8);
        assert_eq!(toward(vec![port], vec![abroad], vec![sea]), -1);
        assert_eq!(
            toward(vec![port, start], vec![abroad, port], vec![sea, trail]),
            1
        );
    }
}
