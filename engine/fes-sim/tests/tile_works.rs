//! Works on routes reach the tiles, and a changed road builds the tables again (tile territory,
//! spec 7.3 and 9 "Tables").
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::Fx;
use fes_data::database::GameDatabase;
use fes_data::{DataSource, InMemoryDataSource, MapDef, OverlaySource, RoadGrade, TileTerrain};
use fes_save::{read_save, write_save, RawSection};
use fes_sim::agents::development::StateProject;
use fes_sim::agents::places::project_kind;
use fes_sim::agents::tile_works::TileWorksSystem;
use fes_sim::agents::DevelopmentState;
use fes_sim::world::{
    LandSource, NodeTable, RoadDistances, RoadState, RouteHazards, RouteTable, TileRoads, Way,
};
use fes_sim::{Simulation, SimulationBuilder, System};
use std::path::PathBuf;

const SECTION: &str = "world.tile_roads";

/// A set on tiles with a flat start, which builds fast.
fn load(dir: PathBuf) -> (GameDatabase, MapDef) {
    let next = OverlaySource::next(dir);
    let config = next.read_text("config.csv").unwrap();
    let flat: Vec<&str> = config
        .lines()
        .map(|line| match line.split(',').next() {
            Some("world.sized_start") => "world.sized_start,0",
            Some("world.prehistory_weeks") => "world.prehistory_weeks,0",
            _ => line,
        })
        .collect();
    let mut top = InMemoryDataSource::new();
    top.add("config.csv", &flat.join("\n"));
    let source = OverlaySource::new(top, next);
    let db = GameDatabase::load(&source).expect("database");
    (db, MapDef::load(&source).expect("map"))
}

fn build(dir: PathBuf) -> Simulation {
    let (db, map) = load(dir);
    SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .expect("build")
}

fn small() -> Simulation {
    build(free_data_dir())
}

fn reload(sim: &Simulation) -> Simulation {
    let (db, map) = load(free_data_dir());
    Simulation::load(db, map, &sim.save()).expect("load")
}

fn routes(sim: &Simulation) -> &RouteTable {
    sim.context().services.get()
}

fn generation(sim: &Simulation) -> u64 {
    let distances = sim.context().services.get::<RoadDistances>();
    distances.generation()
}

/// The week's work on the tiles; whether it built the tables.
fn run(sim: &mut Simulation) -> bool {
    let before = generation(sim);
    TileWorksSystem.execute(sim.context_mut()).expect("works");
    assert!(!sim.world().get::<TileRoads>().is_changed());
    generation(sim) != before
}

fn state(sim: &mut Simulation) -> &mut RoadState {
    sim.context_mut().world.get_mut()
}

/// A road entry whose tiles all have a bare road, and its way back.
fn bare_road(sim: &Simulation) -> (usize, usize) {
    let (table, roads) = (routes(sim), sim.world().get::<TileRoads>());
    let bare = |&tile: &u32| roads.grade(tile as usize) == RoadGrade::Road;
    let r = (0..table.count())
        .find(|&r| {
            let entry = table.entry(r);
            entry.is_some_and(|e| e.road && e.tiles.len() > 3 && e.tiles.iter().all(bare))
        })
        .expect("a bare road");
    let back = table.between(table.to[r], table.from[r], Way::Land);
    (r, back.expect("a way back"))
}

/// The tables in use are the ones that the roads of the tiles give.
fn assert_tables_follow_the_roads(sim: &Simulation) {
    let services = &sim.context().services;
    let roads = sim.world().get::<TileRoads>().counted();
    let fresh = LandSource::of(services).unwrap().build(&roads).unwrap();
    let table = routes(sim);
    assert_eq!(table.cost_per_unit, fresh.routes.cost_per_unit);
    assert_eq!(
        (&table.from, &table.to),
        (&fresh.routes.from, &fresh.routes.to)
    );
    let nodes = services.get::<NodeTable>();
    let (reach, new) = (services.get::<RoadDistances>(), fresh.distances(nodes));
    for from in 0..nodes.count() as i32 {
        assert_eq!(reach.within(from, 8), new.within(from, 8));
        assert_eq!(reach.costs_from(from), new.costs_from(from));
    }
}

fn assert_start_is_settled(dir: PathBuf) {
    let mut sim = build(dir);
    let paved = |sim: &Simulation| {
        let roads = sim.world().get::<TileRoads>();
        let tiles = 0..roads.now().len();
        tiles
            .filter(|&t| roads.grade(t) >= RoadGrade::Paved)
            .count()
    };
    let before = paved(&sim);
    assert!(!run(&mut sim), "the works at the start are on the tiles");
    assert_eq!(paved(&sim), before);
}

#[test]
fn the_roads_of_the_small_file_are_the_works_of_the_start() {
    assert_start_is_settled(free_data_dir());
}

#[test]
fn the_roads_of_the_large_file_are_the_works_of_the_start() {
    assert_start_is_settled(fullscale_data_dir());
}

#[test]
fn paving_a_route_makes_its_tiles_cheaper_and_safer_both_ways() {
    let mut sim = small();
    let (r, back) = bare_road(&sim);
    let danger = |sim: &Simulation, r: usize| {
        let hazards = sim.context().services.get::<RouteHazards>();
        hazards.base_danger[r]
    };
    let before = [r, back].map(|r| (routes(&sim).cost_per_unit[r], danger(&sim, r)));
    let weeks = routes(&sim).travel_turns.clone();
    state(&mut sim).condition[r] = 1000;
    assert!(run(&mut sim));
    for (r, (charge, risk)) in [r, back].into_iter().zip(before) {
        assert!(routes(&sim).cost_per_unit[r] < charge);
        assert!(danger(&sim, r) < risk);
        let tiles = &routes(&sim).entry(r).unwrap().tiles;
        let roads = sim.world().get::<TileRoads>();
        assert!(tiles.iter().all(|&t| roads.road(t as usize).paving == 4));
    }
    assert_eq!(routes(&sim).travel_turns, weeks, "paving shortens no way");
    assert_tables_follow_the_roads(&sim);
}

/// W16: a table is built when the paving falls by a quarter, not each week.
#[test]
fn decay_builds_the_tables_once_a_quarter() {
    let mut sim = small();
    let (r, _) = bare_road(&sim);
    let bare = routes(&sim).cost_per_unit[r];
    let mut charges = Vec::new();
    for (condition, builds) in [
        (1000, true),
        (995, false),
        (751, false),
        (750, true),
        (501, false),
        (500, true),
        (250, true),
        (1, false),
        (0, true),
    ] {
        state(&mut sim).condition[r] = condition;
        assert_eq!(run(&mut sim), builds, "condition {condition}");
        charges.push(routes(&sim).cost_per_unit[r]);
    }
    assert!(charges.is_sorted());
    assert!(charges[0] < bare);
    assert_eq!(charges.last(), Some(&bare));
    let tile = routes(&sim).entry(r).unwrap().tiles[0] as usize;
    let grade = sim.world().get::<TileRoads>().grade(tile);
    assert_eq!(
        grade,
        RoadGrade::Road,
        "the road stays when its paving is lost"
    );
}

#[test]
fn a_highway_keeps_its_discount_without_paving() {
    let mut sim = small();
    let (r, _) = bare_road(&sim);
    let bare = routes(&sim).cost_per_unit[r];
    let development = sim.context_mut().world.get_mut::<DevelopmentState>();
    development.route_grade[r] = 1;
    state(&mut sim).condition[r] = 1000;
    assert!(run(&mut sim));
    let whole = routes(&sim).cost_per_unit[r];
    state(&mut sim).condition[r] = 0;
    assert!(run(&mut sim));
    let worn = routes(&sim).cost_per_unit[r];
    assert!(whole < worn && worn < bare, "{whole} < {worn} < {bare}");
    let tile = routes(&sim).entry(r).unwrap().tiles[0] as usize;
    let grade = sim.world().get::<TileRoads>().grade(tile);
    assert_eq!(grade, RoadGrade::Highway);
}

/// The merchants pay the charge of the table: the discount of a tile is taken off once.
#[test]
fn the_payment_and_the_table_use_one_charge() {
    let mut sim = small();
    let (r, _) = bare_road(&sim);
    let development = sim.context_mut().world.get_mut::<DevelopmentState>();
    development.route_grade[r] = 1;
    state(&mut sim).condition[r] = 1000;
    assert!(run(&mut sim));
    let ctx = sim.context();
    let costs = fes_sim::agents::travel_costs::TravelCosts {
        config: &ctx.services.database.config,
        routes: ctx.services.get(),
        hazards: ctx.services.get(),
        roads: ctx.world.get(),
        development: ctx.world.get(),
        purses: ctx.world.get(),
    };
    let table = routes(&sim);
    let step = (table.from[r], table.to[r]);
    let charge = Fx::from_int(i64::from(table.cost_per_unit[r]));
    assert_eq!(costs.per_unit_charge(r), charge);
    let reach = ctx.services.get::<RoadDistances>();
    if reach.next_hop(table, step.0, step.1) == Some(r as i32) {
        assert_eq!(reach.cost(step.0, step.1), Some(table.cost_per_unit[r]));
    }
}

/// What is kept by route follows its pair of places when the entries change.
#[test]
fn works_follow_their_pair_into_the_new_table() {
    let mut sim = small();
    let old = routes(&sim).clone();
    // Take the road off one tile between two places: some pairs lose their road entry.
    let cut = (0..old.count())
        .filter_map(|r| Some(old.entry(r)?).filter(|e| e.road && e.tiles.len() > 2))
        .find_map(|entry| {
            let inner = &entry.tiles[1..entry.tiles.len() - 1];
            let tiles = sim.context().services.map.tiles.as_ref().unwrap();
            let free = |&&t: &&u32| tiles.node_key[t as usize].is_none();
            inner.iter().find(free).copied()
        })
        .expect("a tile between two places");
    let marks = |r: usize| (r as i32 % 7, 100 + r as i32);
    for r in 0..old.count() {
        // Conditions of zero: the marks are no paving of their own.
        (state(&mut sim).owner[r], state(&mut sim).build_done_turn[r]) = marks(r);
    }
    let world = &mut sim.context_mut().world;
    let project = |route: i32| StateProject {
        kind: project_kind::ROAD,
        nation: 0,
        node: -1,
        route,
        def_index: -1,
        done_turn: 9,
    };
    let projects = (0..old.count() as i32).map(project).collect();
    world.get_mut::<DevelopmentState>().projects = projects;
    let roads = world.get_mut::<TileRoads>();
    roads.set_grade(cut as usize, RoadGrade::None);
    assert!(run(&mut sim));
    let new = routes(&sim);
    assert_ne!(old.from, new.from, "the cut changes the entries");
    let successor = |r: usize| {
        let way = if old.is_water(r) {
            Way::Water
        } else {
            Way::Land
        };
        new.between(old.from[r], old.to[r], way)
    };
    let kept: Vec<(usize, usize)> = (0..old.count())
        .filter_map(|r| Some((r, successor(r)?)))
        .collect();
    assert!(kept.len() < old.count());
    let state = sim.world().get::<RoadState>();
    assert_eq!(state.owner.len(), new.count());
    for &(before, now) in &kept {
        assert_eq!(
            (state.owner[now], state.build_done_turn[now]),
            marks(before)
        );
    }
    let projects = &sim.world().get::<DevelopmentState>().projects;
    let ends: Vec<i32> = projects.iter().map(|p| p.route).collect();
    let expected: Vec<i32> = kept.iter().map(|&(_, now)| now as i32).collect();
    assert_eq!(ends, expected);
    assert_tables_follow_the_roads(&sim);
}

#[test]
fn a_save_gives_back_the_tables_of_its_roads() {
    let mut sim = small();
    let (r, _) = bare_road(&sim);
    state(&mut sim).condition[r] = 600;
    let tile = routes(&sim).entry(r).unwrap().tiles[1] as usize;
    let cut = |sim: &mut Simulation, grade| {
        let roads = sim.context_mut().world.get_mut::<TileRoads>();
        roads.set_grade(tile, grade);
    };
    assert!(run(&mut sim));
    let same = |sim: &Simulation| {
        let loaded = reload(sim);
        assert_eq!(loaded.world_hash(), sim.world_hash());
        let (a, b) = (routes(sim), routes(&loaded));
        assert_eq!((&a.from, &a.to), (&b.from, &b.to));
        assert_eq!(a.cost_per_unit, b.cost_per_unit);
        let hazards = |sim: &Simulation| {
            let hazards = sim.context().services.get::<RouteHazards>();
            hazards.base_danger.clone()
        };
        assert_eq!(hazards(sim), hazards(&loaded));
        loaded
    };
    same(&sim);
    // Changed and not yet in the tables: they load as they were in use.
    cut(&mut sim, RoadGrade::None);
    let mut loaded = same(&sim);
    assert!(run(&mut sim) && run(&mut loaded));
    assert_eq!(loaded.world_hash(), sim.world_hash());
    same(&sim);
}

/// The save of a new game with its tile roads rewritten.
fn load_changed(change: impl Fn(&Simulation, &mut RawSection)) -> Result<Simulation, String> {
    let sim = small();
    let (header, mut sections) = read_save(&sim.save()).unwrap();
    let at = sections.iter().position(|s| s.key == SECTION).unwrap();
    change(&sim, &mut sections[at]);
    let (db, map) = load(free_data_dir());
    let bytes = write_save(&header, &sections);
    Simulation::load(db, map, &bytes).map_err(|e| e.to_string())
}

/// The bytes of one tile: the count, then a grade and its paving each.
fn write_tile(section: &mut RawSection, tile: usize, grade: RoadGrade) {
    section.bytes[4 + 2 * tile..][..2].copy_from_slice(&[grade as u8, 0]);
}

fn refusal(change: impl Fn(&Simulation, &mut RawSection)) -> String {
    load_changed(change).err().expect("a refused save")
}

#[test]
fn a_saved_road_on_water_is_refused() {
    let error = refusal(|sim, section| {
        let tiles = sim.context().services.map.tiles.as_ref().unwrap();
        let water = |&terrain: &TileTerrain| terrain == TileTerrain::Water;
        let tile = tiles.terrain.iter().position(water).unwrap();
        write_tile(section, tile, RoadGrade::Road);
    });
    assert!(error.contains("is water and has a road"), "{error}");
}

#[test]
fn a_saved_settlement_without_a_road_is_refused() {
    let error = refusal(|sim, section| {
        let tiles = sim.context().services.map.tiles.as_ref().unwrap();
        let tile = tiles.node_key.iter().position(Option::is_some).unwrap();
        write_tile(section, tile, RoadGrade::None);
    });
    assert!(error.contains("no road on the tile of"), "{error}");
}

#[test]
fn tile_roads_of_another_version_or_with_bytes_left_over_are_refused() {
    assert!(load_changed(|_, _| ()).is_ok());
    let error = refusal(|_, section| section.version = 2);
    assert!(
        error.contains("unsupported world.tile_roads section version 2"),
        "{error}"
    );
    refusal(|_, section| section.bytes.push(0));
}
