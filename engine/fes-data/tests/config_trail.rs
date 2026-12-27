//! The fifth terrain and the `trail.*` keys (hex trails, spec 5.2 to 5.5).
use fes_core::testing::{free_data_dir, fullscale_data_dir};
use fes_core::{Fx, RouteTerrain};
use fes_data::map::{NODES_FILE, ROUTES_FILE};
use fes_data::{CsvTable, DataError, FileDataSource, InMemoryDataSource, MapDef, SimulationConfig};

const PASSABLE: [&str; 6] = ["plains", "pasture", "forest", "hills", "mountain", "coast"];

fn load(rows: &str) -> Result<SimulationConfig, DataError> {
    let table = CsvTable::parse("config.csv", &format!("key,value\n{rows}")).unwrap();
    SimulationConfig::load(Some(&table))
}

#[test]
fn defaults_match_the_spec() {
    let c = load("").unwrap();
    assert_eq!(
        c.trail_tile_time_permille,
        [250, 250, 400, 500, 1000, 250, 0]
    );
    assert_eq!(c.trail_tile_charge, [100, 100, 200, 200, 400, 100, 0]);
    assert_eq!(c.trail_river_time_permille, 250);
    assert_eq!(c.trail_max_turns, 3);
    assert_eq!(c.trail_max_per_place, 4);
    assert_eq!(c.trail_min_cost_per_unit_permille, 1500);
    let trail = RouteTerrain::Trail as usize;
    assert_eq!(c.terrain_extra_turns[trail], 0);
    assert_eq!(c.terrain_cost_multiplier[trail], Fx::ONE);
}

#[test]
fn keys_override_defaults() {
    let mut rows = String::new();
    for (i, name) in PASSABLE.iter().enumerate() {
        rows += &format!(
            "trail.time.{name},{}\ntrail.charge.{name},{}\n",
            10 + i,
            20 + i
        );
    }
    rows += "trail.river_time,7\ntrail.max_turns,5\ntrail.max_per_place,6\ntrail.min_cost_per_unit,900\n";
    rows += "terrain.trail.extra_turns,1\nterrain.trail.cost_permille,2000\nterrain.trail.danger_permille,300\n";
    let c = load(&rows).unwrap();
    assert_eq!(c.trail_tile_time_permille, [10, 11, 12, 13, 14, 15, 0]);
    assert_eq!(c.trail_tile_charge, [20, 21, 22, 23, 24, 25, 0]);
    assert_eq!(
        (
            c.trail_river_time_permille,
            c.trail_max_turns,
            c.trail_max_per_place,
            c.trail_min_cost_per_unit_permille
        ),
        (7, 5, 6, 900)
    );
    let trail = RouteTerrain::Trail as usize;
    assert_eq!(c.terrain_extra_turns[trail], 1);
    assert_eq!(c.terrain_cost_multiplier[trail], Fx::from_permille(2000));
    assert_eq!(c.terrain_danger[trail], Fx::from_permille(300));
}

#[track_caller]
fn assert_range(key: &str, refused: &[&str], taken: &[&str]) {
    for value in refused {
        match load(&format!("{key},{value}\n")) {
            Err(DataError::Format(message)) => assert!(message.contains(key), "{message}"),
            other => panic!("{key} = {value}: {other:?}"),
        }
    }
    for value in taken {
        assert!(
            load(&format!("{key},{value}\n")).is_ok(),
            "{key} = {value} was refused"
        );
    }
}

#[test]
fn tile_times_and_charges_start_at_one() {
    for name in PASSABLE {
        assert_range(&format!("trail.time.{name}"), &["0", "-1"], &["1"]);
        assert_range(&format!("trail.charge.{name}"), &["0", "-1"], &["1"]);
    }
}

#[test]
fn river_time_is_not_negative() {
    assert_range("trail.river_time", &["-1"], &["0"]);
}

#[test]
fn max_turns_is_one_to_eight() {
    assert_range("trail.max_turns", &["0", "9"], &["1", "8"]);
}

#[test]
fn max_per_place_is_zero_to_twelve() {
    assert_range("trail.max_per_place", &["-1", "13"], &["0", "12"]);
}

#[test]
fn the_charge_floor_is_not_negative() {
    assert_range("trail.min_cost_per_unit", &["-1"], &["0"]);
}

#[test]
fn terrain_values_out_of_range_are_refused() {
    for name in ["road", "mountain", "river", "sea", "trail"] {
        let key = format!("terrain.{name}.cost_permille");
        // The last one wraps to 1000 when it is made a fixed-point number unchecked.
        assert_range(
            &key,
            &["-500", "100001", "281474976711656"],
            &["1", "100000"],
        );
        // The floor of trails is taken from the roads.
        match name {
            "road" => assert_range(&key, &["0"], &[]),
            _ => assert_range(&key, &[], &["0"]),
        }
        assert_range(
            &format!("terrain.{name}.danger_permille"),
            &["-1", "10001"],
            &["0", "10000"],
        );
        assert_range(
            &format!("terrain.{name}.extra_turns"),
            &["-1", "53", "2147483647"],
            &["0", "52"],
        );
    }
}

#[test]
fn shipped_configs_pass_the_ranges() {
    for dir in [free_data_dir(), fullscale_data_dir()] {
        let source = FileDataSource::new(dir);
        assert!(fes_data::database::GameDatabase::load(&source).is_ok());
    }
}

#[test]
fn water_has_no_key() {
    assert!(load("trail.time.water,1\n").is_err());
    assert!(load("trail.charge.water,1\n").is_err());
}

#[test]
fn trail_danger_is_above_every_other_terrain() {
    let danger = load("").unwrap().terrain_danger;
    let trail = RouteTerrain::Trail as usize;
    // Twice the mountain default of 100 permille.
    assert_eq!(
        danger[RouteTerrain::Mountain as usize],
        Fx::from_permille(100)
    );
    assert_eq!(danger[trail], Fx::from_permille(200));
    for (terrain, &other) in danger.iter().enumerate() {
        assert!(terrain == trail || other < danger[trail], "{terrain}");
    }
}

#[test]
fn a_trail_is_not_water() {
    assert!(!RouteTerrain::Trail.is_water());
}

#[test]
fn map_routes_refuses_trail_as_a_terrain() {
    for name in ["Trail", "trail"] {
        let mut source = InMemoryDataSource::new();
        source.add(
            NODES_FILE,
            "key,level,parent,climate,hemisphere\nw,Continent,,temperate,north\nc,City,w\nv,Village,c\n",
        );
        source.add(
            ROUTES_FILE,
            &format!("from,to,travel_turns,cost_per_unit,terrain\nc,v,1,1,Road\nv,c,1,1,{name}\n"),
        );
        match MapDef::load(&source) {
            Err(DataError::Format(message)) => {
                assert!(
                    message.contains("map_routes.csv row 2") && message.contains("rail"),
                    "{message}"
                );
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn the_ranges_of_a_settlement_are_named_and_not_negative() {
    let c = load("").unwrap();
    let hash = c.compute_hash();
    assert!(c.tile_city_range >= c.tile_village_range);
    for key in ["tile.city_range", "tile.village_range"] {
        assert_range(key, &["-1"], &["0", "1", "2", "3"]);
        assert_ne!(load(&format!("{key},5\n")).unwrap().compute_hash(), hash);
    }
}
