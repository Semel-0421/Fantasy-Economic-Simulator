//! The `road.*` keys of a tile and the bounds of the factors on a way (tile territory, spec 7.3).
use fes_data::{CsvTable, DataError, SimulationConfig};

const LAND: [&str; 6] = ["plains", "pasture", "forest", "hills", "mountain", "coast"];

fn load(rows: &str) -> Result<SimulationConfig, DataError> {
    let table = CsvTable::parse("config.csv", &format!("key,value\n{rows}")).unwrap();
    SimulationConfig::load(Some(&table))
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
        assert!(load(&format!("{key},{value}\n")).is_ok(), "{key} = {value}");
    }
}

#[test]
fn every_land_terrain_has_a_road_time_and_charge() {
    let mut rows = String::from("road.base_fee,9\n");
    for (i, name) in LAND.iter().enumerate() {
        rows += &format!(
            "road.time.{name},{}\nroad.charge.{name},{}\n",
            10 + i,
            20 + i
        );
    }
    let c = load(&rows).unwrap();
    assert_eq!(c.road_tile_time_permille, [10, 11, 12, 13, 14, 15, 0]);
    assert_eq!(c.road_tile_charge, [20, 21, 22, 23, 24, 25, 0]);
    assert_eq!(c.road_base_fee, 9);
    for name in LAND {
        assert_range(&format!("road.time.{name}"), &["0", "-1"], &["1"]);
        assert_range(&format!("road.charge.{name}"), &["0", "-1"], &["1"]);
    }
    assert_range("road.base_fee", &["-1"], &["0"]);
    for key in ["road.build_cost_per_tile", "state.highway_cost_per_tile"] {
        assert_range(key, &["0", "-1"], &["1"]);
    }
    let detour = "road.entry_detour_permille";
    assert_range(detour, &["-1", "1001"], &["0", "250", "1000"]);
}

#[test]
fn a_key_at_its_default_leaves_the_data_hash() {
    let plain = load("").unwrap();
    let written =
        load("road.time.plains,166\nroad.base_fee,0\nroad.build_cost_per_tile,5000\n").unwrap();
    assert_eq!(plain.effective_values(), written.effective_values());
    assert_ne!(
        plain.effective_values(),
        load("road.base_fee,1\n").unwrap().effective_values()
    );
}

#[test]
fn open_ground_must_be_slower_and_dearer_than_a_road() {
    assert!(load("").unwrap().check_open_ground().is_ok());
    let refused = |rows: &str, key: &str| match load(rows).unwrap().check_open_ground() {
        Err(DataError::Format(message)) => assert!(message.contains(key), "{message}"),
        other => panic!("{rows}: {other:?}"),
    };
    for name in LAND {
        let times = format!("trail.time.{name},300\nroad.time.{name}");
        refused(&format!("{times},300\n"), &format!("trail.time.{name}"));
        assert!(load(&format!("{times},299\n"))
            .unwrap()
            .check_open_ground()
            .is_ok());
        let charges = format!("trail.charge.{name},150\nroad.charge.{name}");
        refused(&format!("{charges},101\n"), &format!("trail.charge.{name}"));
        assert!(load(&format!("{charges},100\n"))
            .unwrap()
            .check_open_ground()
            .is_ok());
    }
}

#[test]
fn factors_on_a_way_have_bounds() {
    for k in 0..3 {
        let key = |what: &str| format!("merchants.vehicle{k}.{what}_permille");
        assert_range(&key("capacity"), &["0", "-1", "1000001"], &["1", "1000000"]);
        assert_range(&key("cost"), &["-1", "1000001"], &["0", "1000000"]);
        assert_range(&key("danger"), &["-1", "1000001"], &["0", "1000000"]);
    }
    for key in [
        "road.cost_reduction_permille",
        "road.danger_reduction_permille",
        "state.highway_bonus_permille",
    ] {
        assert_range(key, &["-1", "1001"], &["0", "1000"]);
    }
}
