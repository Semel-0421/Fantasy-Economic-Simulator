//! `agents.tile_works`: writes the paving and the highways of the routes to the tiles they run over
//! and, when a road changed, builds the route tables again, at most once a week (tile territory,
//! spec 7.3). Until works belong to stretches of tiles, they are kept by route and move with the
//! pair of places. Only a set whose tiles hold the roads has this system.
use super::development::DevelopmentState;
use crate::context::{Services, SimContext};
use crate::error::SimError;
use crate::pipeline::{sim_order, SimPhase, System};
use crate::world::roads::{MAX_CONDITION, NO_OWNER};
use crate::world::{
    LandSource, NodeBanks, NodeTable, RoadDistances, RoadState, RouteHazards, RouteTable,
    TileCosts, TileRoad, TileRoads, Way, WorldState, FULL_PAVING,
};
use fes_core::WorldLevel;
use fes_data::RoadGrade;
use fes_save::RawSection;
use std::collections::BTreeMap;

/// After `agents.roads` and `agents.state_projects`, which finish works.
pub const ORDER: i32 = sim_order::LATE + 20;

/// `agents.tile_works`.
pub struct TileWorksSystem;

impl System for TileWorksSystem {
    fn id(&self) -> &'static str {
        "agents.tile_works"
    }

    fn phase(&self) -> SimPhase {
        SimPhase::Finance
    }

    fn order(&self) -> i32 {
        ORDER
    }

    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        lay_works(&mut ctx.world, ctx.services.get());
        let roads = ctx.world.get::<TileRoads>();
        if !roads.is_changed() {
            return Ok(());
        }
        let now = roads.now().to_vec();
        let old = build(&mut ctx.services, &now)?;
        carry_works(&mut ctx.world, &old, ctx.services.get());
        ctx.world.get_mut::<TileRoads>().settle();
        Ok(())
    }
}

/// Builds every table that hangs on the roads and gives back the old routes.
fn build(services: &mut Services, roads: &[TileRoad]) -> Result<RouteTable, SimError> {
    let nodes = services.get::<NodeTable>();
    let tables = LandSource::of(services)?.build(roads)?;
    let reach = tables.distances(nodes);
    *services.get_mut::<RouteHazards>() = RouteHazards::on_tiles(&tables.routes);
    *services.get_mut::<TileCosts>() = tables.costs;
    *services.get_mut::<RoadDistances>() = reach;
    Ok(std::mem::replace(services.get_mut(), tables.routes))
}

/// What the works on routes make of a tile.
#[derive(Clone, Copy, Default)]
struct Work {
    paving: u8,
    highway: bool,
}

/// Each tile has the best paving of the works that run over it. Where none is left the road stays;
/// where the road is gone no work brings it back.
fn lay_works(world: &mut WorldState, routes: &RouteTable) {
    let grades = &world.get::<DevelopmentState>().route_grade;
    let roads = world.get::<RoadState>();
    let mut works = BTreeMap::<u32, Work>::new();
    for (r, &grade) in grades.iter().enumerate() {
        let highway = grade > 0;
        let entry = routes.entry(r).filter(|_| highway || roads.is_paved(r));
        let paving = quarters(roads.condition[r]);
        for &tile in entry.iter().flat_map(|entry| &entry.tiles) {
            let work = works.entry(tile).or_default();
            work.paving = work.paving.max(paving);
            work.highway |= highway;
        }
    }
    let tiles = world.get_mut::<TileRoads>();
    for tile in 0..tiles.now().len() {
        let grade = tiles.grade(tile);
        if grade == RoadGrade::None {
            continue;
        }
        let Some(work) = works.get(&(tile as u32)) else {
            if grade >= RoadGrade::Paved {
                tiles.set_grade(tile, RoadGrade::Road);
            }
            continue;
        };
        let built = if work.highway {
            RoadGrade::Highway
        } else {
            RoadGrade::Paved
        };
        if grade < built {
            tiles.set_grade(tile, built);
        }
        tiles.set_paving(tile, work.paving);
    }
}

/// The condition of a paving, rounded up to the next quarter (W16).
fn quarters(condition: i32) -> u8 {
    let full = i32::from(FULL_PAVING);
    (condition * full + MAX_CONDITION - 1).div_euclid(MAX_CONDITION) as u8
}

/// The works kept by route follow their pair of places into the new table; those of a pair without
/// an entry over land are lost.
fn carry_works(world: &mut WorldState, old: &RouteTable, new: &RouteTable) {
    if (&old.from, &old.to) == (&new.from, &new.to) {
        return;
    }
    let successor = |r: usize| match old.is_water(r) {
        true => Some(r),
        false => new.between(old.from[r], old.to[r], Way::Land),
    };
    let was = std::mem::take(world.get_mut::<RoadState>());
    let mut roads = RoadState::with_routes(new.count());
    let mut grades = vec![0; new.count()];
    let development = world.get_mut::<DevelopmentState>();
    for (r, next) in (0..old.count()).filter_map(|r| Some((r, successor(r)?))) {
        roads.condition[next] = was.condition[r];
        roads.owner[next] = was.owner[r];
        roads.build_done_turn[next] = was.build_done_turn[r];
        grades[next] = development.route_grade[r];
    }
    development.route_grade = grades;
    development.projects.retain_mut(|project| {
        let Ok(route) = usize::try_from(project.route) else {
            return true;
        };
        let next = successor(route);
        project.route = next.map_or(-1, |route| route as i32);
        next.is_some()
    });
    *world.get_mut::<RoadState>() = roads;
}

/// Paves a route and its way back; `owner` pays the upkeep.
pub(crate) fn pave(world: &mut WorldState, routes: &RouteTable, route: usize, owner: i32) {
    let back = routes.between(routes.to[route], routes.from[route], Way::Land);
    let roads = world.get_mut::<RoadState>();
    for r in std::iter::once(route).chain(back) {
        roads.condition[r] = MAX_CONDITION;
        roads.owner[r] = owner;
    }
}

/// The index of the nation a place lies in, which keeps the roads that begin there.
pub(crate) fn keeper(services: &Services, node: i32) -> i32 {
    let nodes = services.get::<NodeTable>();
    let nation = nodes.ancestor_at(node, WorldLevel::Nation);
    if nation < 0 {
        return NO_OWNER;
    }
    services.get::<NodeBanks>().nation_index(nodes, nation)
}

/// Before a save is read: builds the tables that its roads had, so that whatever is kept by route
/// finds its place. Does nothing for a set whose tiles hold no roads.
pub(crate) fn prepare_load<B: AsRef<[u8]>>(
    ctx: &mut SimContext,
    sections: &[RawSection<B>],
) -> Result<(), SimError> {
    if !ctx.services.get::<RouteTable>().on_tiles() {
        return Ok(());
    }
    ctx.world.read_ahead::<TileRoads, B>(sections)?;
    let roads = ctx.world.get::<TileRoads>();
    let tiles = ctx.services.map.tiles.as_ref();
    let tiles = tiles.expect("a set on tiles");
    roads.validate(tiles, ctx.services.get::<NodeTable>())?;
    let counted = roads.counted();
    let old = build(&mut ctx.services, &counted)?;
    carry_works(&mut ctx.world, &old, ctx.services.get());
    Ok(())
}
