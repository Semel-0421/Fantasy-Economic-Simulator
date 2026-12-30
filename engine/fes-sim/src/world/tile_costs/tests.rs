//! The cost of a tile and of a step (tile territory, spec 7.3 and 7.6).
use super::*;
use crate::world::land_samples::Sample;
use fes_data::CsvTable;

const ROAD: TileRoad = TileRoad {
    grade: RoadGrade::Road,
    paving: 0,
};

fn paved(grade: RoadGrade, paving: u8) -> TileRoad {
    TileRoad { grade, paving }
}

fn config(rows: &str) -> SimulationConfig {
    let table = CsvTable::parse("config.csv", &format!("key,value\n{rows}")).unwrap();
    SimulationConfig::load(Some(&table)).unwrap()
}

fn tile(config: &SimulationConfig, terrain: TileTerrain, river: bool, road: TileRoad) -> TileCost {
    Rates { config }.tile(terrain, river, road, Fx::ONE)
}

/// Costs of tiles in a row, as a map has them.
fn costs(tiles: &[TileCost]) -> TileCosts {
    TileCosts {
        tiles: tiles.iter().copied().map(Some).collect(),
        watched: vec![false; tiles.len()],
    }
}

#[test]
fn a_road_has_the_values_of_the_road_and_takes_a_river_free() {
    let c = config("");
    for terrain in TileTerrain::ALL {
        if terrain == TileTerrain::Water {
            continue;
        }
        let t = terrain as usize;
        let (open, road) = (
            tile(&c, terrain, false, TileRoad::default()),
            tile(&c, terrain, false, ROAD),
        );
        assert_eq!(open.time, c.trail_tile_time_permille[t]);
        assert_eq!(open.charge, c.trail_tile_charge[t] * 1000);
        assert_eq!(road.time, c.road_tile_time_permille[t]);
        assert_eq!(road.charge, c.road_tile_charge[t] * 1000);
        assert!(road.road && !open.road);
        assert_eq!(tile(&c, terrain, true, ROAD), road);
        let ford = tile(&c, terrain, true, TileRoad::default());
        assert_eq!(ford.time, open.time + c.trail_river_time_permille);
        assert_eq!((ford.charge, ford.danger), (open.charge, open.danger));
    }
}

#[test]
fn six_road_tiles_of_plains_are_one_week_and_seven_are_two() {
    let c = config("");
    let row = costs(&[tile(&c, TileTerrain::Plains, false, ROAD); 8]);
    let weeks = |steps: u32| row.way(&(0..=steps).collect::<Vec<_>>()).unwrap().weeks();
    assert_eq!((weeks(6), weeks(7)), (1, 2));
}

#[test]
fn paving_takes_off_charge_and_danger_by_quarters_and_no_time() {
    let c = config("road.cost_reduction_permille,500\nroad.danger_reduction_permille,250\n");
    let at = |quarters| {
        tile(
            &c,
            TileTerrain::Plains,
            false,
            paved(RoadGrade::Paved, quarters),
        )
    };
    let road = tile(&c, TileTerrain::Plains, false, ROAD);
    assert_eq!(at(0), road);
    for quarters in 1..=FULL_PAVING {
        let (worse, better) = (at(quarters - 1), at(quarters));
        assert_eq!(better.time, road.time);
        assert!(better.charge < worse.charge && better.danger < worse.danger);
    }
    assert_eq!(at(FULL_PAVING).charge * 2, road.charge);
    assert_eq!(at(2).charge * 4, road.charge * 3);
    let left = Fx::from_permille(750);
    assert_eq!(
        at(FULL_PAVING).danger,
        (Fx::from_raw(road.danger) * left).raw()
    );
}

#[test]
fn a_highway_keeps_its_bonus_without_paving() {
    let c = config("state.highway_bonus_permille,500\n");
    let at = |grade, quarters| tile(&c, TileTerrain::Hills, false, paved(grade, quarters));
    for quarters in 0..=FULL_PAVING {
        let (plain, high) = (
            at(RoadGrade::Paved, quarters),
            at(RoadGrade::Highway, quarters),
        );
        assert!((plain.charge - 2 * high.charge).abs() <= 1);
        assert_eq!((high.time, high.danger), (plain.time, plain.danger));
    }
}

#[test]
fn a_step_is_the_mean_of_both_tiles_and_a_week_at_most() {
    let c = config("");
    let plains = tile(&c, TileTerrain::Plains, false, TileRoad::default());
    let forest = tile(&c, TileTerrain::Forest, false, TileRoad::default());
    let ford = tile(&c, TileTerrain::Mountain, true, TileRoad::default());
    let row = costs(&[plains, forest, ford, ford]);
    let step = row.step(0, 1).unwrap();
    assert_eq!(step.half_permille(), i64::from(plains.time + forest.time));
    assert_eq!(row.step(1, 0), Some(step));
    let (week, whole) = (row.step(2, 3).unwrap(), row.step(1, 2).unwrap());
    assert!(ford.time > 1000);
    assert_eq!((week.half_permille(), week.weeks()), (2000, 1));
    // A week on open ground, whatever the tiles would take without the cap.
    assert_eq!(week.danger(), Fx::from_raw(ford.danger));
    assert_eq!(whole.half_permille(), i64::from(forest.time + ford.time));
    let way = row.way(&[0, 1, 2]).unwrap();
    assert_eq!(way, step + whole);
}

#[test]
fn a_way_is_rounded_once() {
    let c = config("road.charge.plains,17\nroad.cost_reduction_permille,300\n");
    let stone = tile(&c, TileTerrain::Plains, false, paved(RoadGrade::Paved, 4));
    let row = costs(&[stone; 11]);
    let all: Vec<u32> = (0..11).collect();
    // Ten steps of 11.9 silver.
    assert_eq!(row.way(&all).unwrap().charge(), 119);
    assert_eq!(row.way(&all).unwrap().weeks(), 2);
    let nowhere = row.way(&all[..1]).unwrap();
    assert_eq!((nowhere.weeks(), nowhere.charge()), (1, 1));
}

#[test]
fn danger_goes_by_the_region_that_holds_the_tile() {
    let sample = Sample::random(3);
    let costs = sample.costs();
    let mut factors = std::collections::BTreeSet::new();
    for t in 0..sample.tiles().terrain.len() {
        let Some(cost) = costs.tile(t) else {
            assert_eq!(sample.tiles().terrain[t], TileTerrain::Water);
            continue;
        };
        if cost.road {
            continue;
        }
        let factor = sample.danger.of(sample.holders.region(t));
        let open = sample.config.terrain_danger[RouteTerrain::Trail as usize];
        assert_eq!(cost.danger, (open * factor).raw());
        factors.insert(factor);
    }
    assert_eq!(factors.len(), 2);
}
