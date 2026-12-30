//! A small random map whose tiles hold the roads, with the whole engine on it.
use crate::agents::tile_works::TileWorksSystem;
use crate::pipeline::System;
use crate::world::land_samples::random_map;
use crate::world::{LandEntry, LandSource, RouteTable, TileRoads, TileWorks, Way, WorldState};
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, RoadGrade, TileTerrain};

/// Every settlement has every terrain tag, so that only the tiles decide what fits.
pub(crate) fn tile_sim(seed: u64) -> Simulation {
    let db = GameDatabase::load(&FileDataSource::new(flat_free_data_dir())).unwrap();
    let mut map = random_map(seed);
    let known = |terrain: &TileTerrain| db.tag_bit(terrain.name()).is_some();
    let tags = TileTerrain::ALL.into_iter().filter(known);
    let tags: Vec<String> = tags.map(|terrain| terrain.name().to_string()).collect();
    for node in &mut map.nodes {
        node.tags.clone_from(&tags);
    }
    let builder = SimulationBuilder::new(db, map, seed);
    builder.with_default_modules().unwrap().build().unwrap()
}

/// Every unpaved road but those under the settlements is gone and its ways lie open.
pub(crate) fn open_the_roads(sim: &mut Simulation) {
    let ctx = sim.context_mut();
    let places = &ctx.services.map.tiles.as_ref().unwrap().node_key;
    let roads = ctx.world.get_mut::<TileRoads>();
    for (tile, place) in places.iter().enumerate() {
        if roads.grade(tile) == RoadGrade::Road && place.is_none() {
            roads.set_grade(tile, RoadGrade::None);
        }
    }
}

/// Every site has had all its material and hands: only the weeks are left to pass.
pub(crate) fn supply_sites(world: &mut WorldState) {
    let works = world.get_mut::<TileWorks>();
    for at in 0..works.count() {
        if let Some(site) = &mut works.get_mut(at).site {
            site.steps = site.weeks;
        }
    }
}

/// Lays a road on these tiles and builds the tables, as a week does.
pub(crate) fn lay(sim: &mut Simulation, tiles: &[u32]) {
    let ctx = sim.context_mut();
    let roads = ctx.world.get_mut::<TileRoads>();
    for &tile in tiles {
        roads.set_grade(tile as usize, RoadGrade::Road);
    }
    TileWorksSystem.execute(ctx).unwrap();
}

pub(crate) fn has_entry(sim: &Simulation, (from, to): (i32, i32)) -> bool {
    let routes = sim.context().services.get::<RouteTable>();
    routes.between(from, to, Way::Land).is_some()
}

/// A route that `fits`, and the open tiles of another way that push it out of the table once they
/// are road.
pub(crate) fn way_crowded_out(
    sim: &Simulation,
    fits: impl Fn((i32, i32), &[RoadGrade]) -> bool,
) -> Option<(usize, Vec<u32>)> {
    let services = &sim.context().services;
    let routes = services.get::<RouteTable>();
    let roads = sim.world().get::<TileRoads>();
    let source = LandSource::of(services).unwrap();
    let ends = |r: usize| (routes.from[r], routes.to[r]);
    let grade = |&tile: &u32| roads.grade(tile as usize);
    let wanted: Vec<usize> = (0..routes.count())
        .filter(|&r| {
            let grades = |way: &LandEntry| way.tiles.iter().map(grade).collect::<Vec<_>>();
            routes
                .entry(r)
                .is_some_and(|way| fits(ends(r), &grades(way)))
        })
        .collect();
    (0..routes.count()).find_map(|other| {
        let way = routes.entry(other)?.tiles.iter().copied();
        let open: Vec<u32> = way.filter(|t| grade(t) == RoadGrade::None).collect();
        let mut laid = roads.clone();
        let mut lay = |&tile: &u32| laid.set_grade(tile as usize, RoadGrade::Road);
        open.iter().for_each(&mut lay);
        let after = source.build(laid.now(), &[]).unwrap().routes;
        let is_gone = |&&r: &&usize| after.between(ends(r).0, ends(r).1, Way::Land).is_none();
        wanted.iter().find(is_gone).map(|&r| (r, open))
    })
}
