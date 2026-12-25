//! Works on routes reach the tiles, and a changed road builds the tables again (tile territory,
//! spec 7.3 and 9 "Tables").
use crate::common::on_tiles::{build, load};
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::Fx;
use fes_data::{RoadGrade, TileTerrain};
use fes_save::{read_save, write_save, RawSection};
use fes_sim::agents::cargo::PLAYER_CART;
use fes_sim::agents::development::StateProject;
use fes_sim::agents::places::project_kind;
use fes_sim::agents::tile_works::TileWorksSystem;
use fes_sim::agents::{CargoTable, DevelopmentState, PlayerState};
use fes_sim::commands::travel::{trade_licenses_needed, Travel};
use fes_sim::scenario::{PendingRaid, ScenarioRules};
use fes_sim::world::{
    LandSource, NodeTable, RoadDistances, RoadState, RouteHazards, RouteTable, TileRoads, Way,
};
use fes_sim::{Command, Simulation, System};
use std::path::PathBuf;

const SECTION: &str = "world.tile_roads";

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

/// The entry of a pair in the present table: a changed road may bring or drop other entries, which
/// moves the ids.
fn entry_of(sim: &Simulation, (from, to): (i32, i32)) -> usize {
    routes(sim).between(from, to, Way::Land).unwrap()
}

/// W16: a table is built when the paving falls by a quarter, not each week.
#[test]
fn decay_builds_the_tables_once_a_quarter() {
    let mut sim = small();
    let (r, _) = bare_road(&sim);
    let pair = (routes(&sim).from[r], routes(&sim).to[r]);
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
        let r = entry_of(&sim, pair);
        state(&mut sim).condition[r] = condition;
        assert_eq!(run(&mut sim), builds, "condition {condition}");
        charges.push(routes(&sim).cost_per_unit[entry_of(&sim, pair)]);
    }
    assert!(charges.is_sorted());
    assert!(charges[0] < bare);
    assert_eq!(charges.last(), Some(&bare));
    let tile = routes(&sim).entry(entry_of(&sim, pair)).unwrap().tiles[0] as usize;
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
    let pair = (routes(&sim).from[r], routes(&sim).to[r]);
    let entry = |sim: &Simulation| entry_of(sim, pair);
    let charge = |sim: &Simulation| routes(sim).cost_per_unit[entry(sim)];
    let bare = charge(&sim);
    let development = sim.context_mut().world.get_mut::<DevelopmentState>();
    development.route_grade[r] = 1;
    state(&mut sim).condition[r] = 1000;
    assert!(run(&mut sim));
    let whole = charge(&sim);
    let r = entry(&sim);
    state(&mut sim).condition[r] = 0;
    assert!(run(&mut sim));
    let worn = charge(&sim);
    assert!(whole < worn && worn < bare, "{whole} < {worn} < {bare}");
    let tile = routes(&sim).entry(entry(&sim)).unwrap().tiles[0] as usize;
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

/// A road tile between two places: without its road some pairs lose their entry.
fn tile_between_places(sim: &Simulation) -> usize {
    let table = routes(sim);
    let tiles = sim.context().services.map.tiles.as_ref().unwrap();
    let free = |&&t: &&u32| tiles.node_key[t as usize].is_none();
    let inner = |r: usize| {
        let entry = table.entry(r).filter(|e| e.road && e.tiles.len() > 2)?;
        let inner = &entry.tiles[1..entry.tiles.len() - 1];
        inner.iter().find(free).copied()
    };
    let tile = (0..table.count()).find_map(inner);
    tile.expect("a tile between two places") as usize
}

/// What is kept by route follows its pair of places when the entries change.
#[test]
fn works_follow_their_pair_into_the_new_table() {
    let mut sim = small();
    let old = routes(&sim).clone();
    let cut = tile_between_places(&sim);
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
    roads.set_grade(cut, RoadGrade::None);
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

/// A scripted raid waits for its pair of places, not for a number in the table.
#[test]
fn a_raid_waits_for_its_way_across_a_rebuild() {
    let mut sim = small();
    let old = routes(&sim).clone();
    let cut = tile_between_places(&sim);
    let roads = sim.context_mut().world.get_mut::<TileRoads>();
    roads.set_grade(cut, RoadGrade::None);
    assert!(run(&mut sim));
    let (new, nodes) = (routes(&sim), sim.context().services.get::<NodeTable>());
    let moved = |&r: &usize| {
        let now = new.between(old.from[r], old.to[r], Way::Land);
        now.is_some_and(|now| now != r) && trade_licenses_needed(nodes, new, r).next().is_none()
    };
    let before = (0..new.count().min(old.count())).find(moved);
    let before = before.expect("a pair with another id");
    let raid = PendingRaid {
        from: old.from[before],
        to: old.to[before],
        loss_permille: 200,
    };
    let other = (new.from[before], new.to[before]);
    let ctx = sim.context_mut();
    let mut rules = ScenarioRules::scenario();
    rules.pending_raids.push(raid);
    ctx.services.add(rules).unwrap();
    let player = ctx.world.get_mut::<PlayerState>();
    player.coins.fill(1_000_000);
    let cargo = ctx.world.get_mut::<CargoTable>();
    cargo.change(PLAYER_CART, 0, 10);
    let mut held_after = |from: i32, to: i32| {
        let ctx = sim.context_mut();
        let player = ctx.world.get_mut::<PlayerState>();
        player.node = from;
        player.travel_destination = -1;
        let trip = Travel {
            destination: to,
            way: None,
            guards: false,
            insurance: false,
        };
        trip.apply(ctx);
        let cargo = ctx.world.get::<CargoTable>();
        cargo.quantity_of(PLAYER_CART, 0)
    };
    assert_eq!(
        held_after(other.0, other.1),
        10,
        "the old id is another way"
    );
    assert_eq!(held_after(raid.from, raid.to), 8);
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
