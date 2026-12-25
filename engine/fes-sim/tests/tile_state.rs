//! The roads and holders of the tiles (tile territory, spec 7.2 and 7.10).
use crate::common;

use fes_core::io::{DotNetReader, DotNetWriter};
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::WorldLevel;
use fes_data::database::GameDatabase;
use fes_data::{LandTiles, MapDef, OverlaySource, RoadGrade, TileTerrain};
use fes_sim::world::{build_nodes, holders_by_range, TileHolders, TileRoads, TileWorks};
use fes_sim::{Component, Simulation, SimulationBuilder};

fn data() -> (GameDatabase, MapDef) {
    let source = common::sample_config(&[]);
    let db = GameDatabase::load(&source).expect("database");
    (db, MapDef::load(&source).expect("map"))
}

fn build(db: &GameDatabase, map: &MapDef) -> Simulation {
    SimulationBuilder::new(db.clone(), map.clone(), 42)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .expect("build")
}

/// The small map as the new files will have it: settlements only, every tile held, roads on all
/// land but the forests and under every settlement, water routes alone.
fn converted() -> (GameDatabase, MapDef) {
    let (db, mut map) = data();
    let nodes = build_nodes(&map, &db.config).expect("nodes");
    map.routes.retain(|r| r.terrain.is_water());
    let mut tiles = map.tiles.take().expect("a tile file");
    for key in &mut tiles.node_key {
        let level = |key: &String| nodes.level_of(nodes.try_find(key).unwrap().0);
        *key = key.take().filter(|key| level(key) >= WorldLevel::City);
    }
    let settled: Vec<(usize, i32)> = (0..tiles.terrain.len())
        .filter_map(|t| Some((t, nodes.try_find(tiles.node_key[t].as_deref()?)?.0)))
        .collect();
    let on_land = |t: usize| tiles.terrain[t] != TileTerrain::Water;
    let nearest_nation = |tile: usize| {
        let near = settled.iter().map(|&(at, n)| (tiles.distance(tile, at), n));
        let nation = nodes.ancestor_at(near.min().unwrap().1, WorldLevel::Nation);
        nodes.key_of(nation).to_string()
    };
    let size = tiles.terrain.len();
    let grade = |t: usize| match tiles.terrain[t] {
        TileTerrain::Forest if tiles.node_key[t].is_some() => RoadGrade::Road,
        TileTerrain::Water | TileTerrain::Forest => RoadGrade::None,
        TileTerrain::Hills => RoadGrade::Paved,
        _ => RoadGrade::Road,
    };
    let mut land = LandTiles {
        holder: (0..size)
            .map(|t| on_land(t).then(|| nearest_nation(t)))
            .collect(),
        road: (0..size).map(grade).collect(),
        flow: vec![None; size],
        shore: vec![false; size],
    };
    let nations = TileHolders::new(&land, &nodes).unwrap();
    let ruled = holders_by_range(&tiles, &nodes, &nations, &db.config);
    let key = |&node: &i32| (node >= 0).then(|| nodes.key_of(node).to_string());
    land.holder = ruled.iter().map(key).collect();
    tiles.land = Some(land);
    map.tiles = Some(tiles);
    (db, map)
}

fn roads(sim: &Simulation) -> &TileRoads {
    sim.world().get::<TileRoads>()
}

#[test]
fn a_set_without_the_columns_has_no_tile_state() {
    let (db, map) = data();
    let sim = build(&db, &map);
    assert!(sim.world().try_get::<TileRoads>().is_none());
    assert!(sim.context().services.try_get::<TileHolders>().is_none());
}

#[test]
fn two_builds_are_equal_and_start_with_the_roads_of_the_file() {
    let (db, map) = converted();
    let (one, two) = (build(&db, &map), build(&db, &map));
    assert_eq!(one.world_hash(), two.world_hash());
    assert_eq!(roads(&one), roads(&two));
    let holders = |sim: &Simulation| sim.context().services.get::<TileHolders>().clone();
    assert_eq!(holders(&one), holders(&two));
    let land = map.tiles.as_ref().unwrap().land.as_ref().unwrap();
    let grades: Vec<RoadGrade> = (0..land.road.len()).map(|t| roads(&one).grade(t)).collect();
    assert_eq!(grades, land.road);
    assert!(!roads(&one).is_changed());
}

#[test]
fn a_changed_road_is_saved_and_loaded() {
    let (db, map) = converted();
    let mut sim = build(&db, &map);
    let start = sim.world_hash();
    let world = &mut sim.context_mut().world;
    let (state, works) = world.get2_mut::<TileRoads, TileWorks>();
    let stretch = works.get(0).tiles.clone();
    works.decay(0, 300, state);
    assert_eq!(state.road(stretch[0] as usize).paving, 3);
    let terrain = &map.tiles.as_ref().unwrap().terrain;
    let bare = |&t: &usize| terrain[t] != TileTerrain::Water && state.grade(t) == RoadGrade::None;
    let tile = (0..terrain.len()).find(bare).unwrap();
    state.set_grade(tile, RoadGrade::Road);
    assert_ne!(sim.world_hash(), start);
    let loaded = Simulation::load(db.clone(), map.clone(), &sim.save()).expect("load");
    assert_eq!(loaded.world().get::<TileWorks>(), sim.world().get());
    assert_eq!(roads(&loaded), roads(&sim));
    assert_eq!(loaded.world_hash(), sim.world_hash());
    let holders = |sim: &Simulation| sim.context().services.get::<TileHolders>().clone();
    assert_eq!(holders(&loaded), holders(&sim));
}

#[test]
fn a_save_whose_paving_has_no_stretch_is_refused() {
    let (db, map) = converted();
    let mut sim = build(&db, &map);
    let state = sim.context_mut().world.get_mut::<TileRoads>();
    let tile = (0..).find(|&t| state.grade(t) == RoadGrade::Road).unwrap();
    state.set_grade(tile, RoadGrade::Paved);
    assert!(Simulation::load(db, map, &sim.save()).is_err());
}

fn grades(grades: &[RoadGrade]) -> TileRoads {
    TileRoads::new(&LandTiles {
        holder: vec![None; grades.len()],
        road: grades.to_vec(),
        flow: vec![None; grades.len()],
        shore: vec![false; grades.len()],
    })
}

fn read_into(size: usize, bytes: &[u8]) -> Result<TileRoads, fes_core::io::IoError> {
    let mut state = grades(&vec![RoadGrade::None; size]);
    state.read(&mut DotNetReader::new(bytes), 1).map(|()| state)
}

#[test]
fn a_section_of_another_size_or_grade_is_refused() {
    let state = grades(&RoadGrade::ALL);
    let mut w = DotNetWriter::new(Vec::new());
    state.write(&mut w);
    let bytes = w.into_inner();
    assert_eq!(read_into(4, &bytes), Ok(state));
    assert!(read_into(3, &bytes).is_err());
    assert!(read_into(5, &bytes).is_err());
    assert!(read_into(4, &bytes[..bytes.len() - 1]).is_err());
    // The count, then a grade and its paving for each tile.
    for (at, wrong) in [(4, 4), (5, 1), (11, 5)] {
        let mut bytes = bytes.clone();
        bytes[at] = wrong;
        assert!(read_into(4, &bytes).is_err(), "byte {at}");
    }
}

#[test]
fn a_changed_road_is_marked_until_it_is_as_the_table_counts_it() {
    let mut state = grades(&[RoadGrade::Road, RoadGrade::None]);
    let start = state.counted();
    state.set_grade(1, RoadGrade::Paved);
    state.set_paving(1, 2);
    state.set_paving(0, 2);
    assert_eq!((state.road(1).paving, state.road(0).paving), (2, 0));
    assert!(state.is_changed());
    assert_eq!(state.counted(), start);
    state.set_grade(1, RoadGrade::None);
    assert!(!state.is_changed());
}

/// Section 9, "Holders", told by the settlements around each tile.
fn assert_holders(db: &GameDatabase, map: &MapDef) {
    let tiles = map.tiles.as_ref().unwrap();
    let nodes = build_nodes(map, &db.config).unwrap();
    let holders = TileHolders::new(tiles.land.as_ref().unwrap(), &nodes).unwrap();
    let reach = |node| match nodes.level_of(node) {
        WorldLevel::City => db.config.tile_city_range,
        _ => db.config.tile_village_range,
    };
    let settled: Vec<(usize, i32)> = (0..tiles.terrain.len())
        .filter_map(|t| Some((t, nodes.try_find(tiles.node_key[t].as_deref()?)?.0)))
        .collect();
    for tile in 0..tiles.terrain.len() {
        let water = tiles.terrain[tile] == TileTerrain::Water;
        assert_eq!(holders.of(tile) < 0, water, "tile {tile}");
        let regions: Vec<i32> = settled
            .iter()
            .filter(|&&(at, node)| tiles.distance(tile, at) <= reach(node))
            .filter(|&&(_, n)| nodes.ancestor_at(n, WorldLevel::Nation) == holders.nation(tile))
            .map(|&(_, node)| nodes.ancestor_at(node, WorldLevel::Region))
            .collect();
        if holders.region(tile) >= 0 {
            assert!(regions.contains(&holders.region(tile)), "tile {tile}");
        } else {
            assert!(water || regions.is_empty(), "tile {tile} is waste");
        }
    }
    let ruled = holders_by_range(tiles, &nodes, &holders, &db.config);
    let given: Vec<i32> = (0..tiles.terrain.len()).map(|t| holders.of(t)).collect();
    assert_eq!(given, ruled);
}

#[test]
fn the_range_rule_leaves_no_tile_of_a_range_waste() {
    let (db, map) = converted();
    assert_holders(&db, &map);
}

fn assert_next(dir: std::path::PathBuf) {
    let source = OverlaySource::next(dir);
    let db = GameDatabase::load(&source).expect("database");
    let map = MapDef::load(&source).expect("map");
    assert_holders(&db, &map);
}

#[test]
fn the_next_small_map_loads_and_its_holders_follow_the_rule() {
    assert_next(free_data_dir());
}

#[test]
fn the_next_large_map_loads_and_its_holders_follow_the_rule() {
    assert_next(fullscale_data_dir());
}

#[test]
fn the_nearest_settlement_holds_and_the_lower_node_wins_a_tie() {
    let (db, map) = converted();
    let (nodes, tiles) = (
        build_nodes(&map, &db.config).unwrap(),
        map.tiles.as_ref().unwrap(),
    );
    let holders = TileHolders::new(tiles.land.as_ref().unwrap(), &nodes).unwrap();
    let ends = ["aur_n1_r1_c1", "aur_n1_r2_c1"].map(|key| nodes.try_find(key).unwrap().0);
    let regions = ends.map(|n| nodes.ancestor_at(n, WorldLevel::Region));
    assert!(ends[0] < ends[1]);
    let land: Vec<usize> = (0..tiles.terrain.len())
        .filter(|&t| holders.nation(t) == nodes.ancestor_at(ends[0], WorldLevel::Nation))
        .collect();
    // Two cities alone, laid three and four tiles apart: the tiles between them.
    let far = |a: usize, steps| land.iter().find(|&&b| tiles.distance(a, b) == steps);
    for steps in [3, 4] {
        let (a, b) = land
            .iter()
            .find_map(|&a| Some((a, *far(a, steps)?)))
            .unwrap();
        // The city with the higher index stands first in the file.
        let mut tiles = tiles.clone();
        tiles.node_key.fill(None);
        tiles.node_key[a.min(b)] = Some(nodes.key_of(ends[1]).to_string());
        tiles.node_key[a.max(b)] = Some(nodes.key_of(ends[0]).to_string());
        let ruled = holders_by_range(&tiles, &nodes, &holders, &db.config);
        for &tile in &land {
            let (high, low) = (
                tiles.distance(tile, a.min(b)),
                tiles.distance(tile, a.max(b)),
            );
            let expected = match (low <= 2, high <= 2) {
                (false, false) => holders.nation(tile),
                (true, _) if low <= high => regions[0],
                _ => regions[1],
            };
            assert_eq!(ruled[tile], expected, "tile {tile}");
        }
    }
}
