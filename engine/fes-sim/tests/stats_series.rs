//! The statistics series and the published macro figures (plan of 2026-12-22).
use fes_core::testing::flat_free_data_dir as free_data_dir;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_save::{read_save, STATISTICS_SECTION_KEY};
use fes_sim::{Simulation, SimulationBuilder};

fn definitions() -> (GameDatabase, MapDef) {
    let source = FileDataSource::new(free_data_dir());
    (
        GameDatabase::load(&source).expect("database"),
        MapDef::load(&source).expect("map"),
    )
}

fn stepped(seed: u64, turns: usize) -> Simulation {
    let (db, map) = definitions();
    let mut sim = SimulationBuilder::new(db, map, seed)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .expect("build");
    for _ in 0..turns {
        sim.step().expect("step");
    }
    sim
}

fn statistics_section(save: &[u8]) -> Vec<u8> {
    let (_, sections) = read_save(save).expect("save");
    let section = sections
        .iter()
        .find(|s| s.key == STATISTICS_SECTION_KEY)
        .expect("the statistics section");
    assert_eq!(section.version, 25);
    section.bytes.to_vec()
}

/// Each series holds something after the run, so the two tests below compare more than defaults.
fn covers_every_series(sim: &Simulation) {
    let series = sim.world().stats_series();
    assert!(series
        .shares
        .index
        .iter()
        .all(|ring| ring.values.len() == 2));
    assert!(!series.shares.index.is_empty());
    assert!(series.rates.rate.values().any(|ring| ring.last() > Some(0)));
    assert_eq!(series.boundary.quarters.len(), 2);
    assert!(series.boundary.quarters.iter().all(|q| !q.rows.is_empty()));
    assert!(series.prices.weeks.contains(&30));
    assert!(series.demand.values().any(|row| row.quarters == 2));
    assert_eq!(series.idle.quarters.len(), 2);
    assert!(!series.idle.current.rows.is_empty());
}

#[test]
fn the_section_is_the_same_after_save_and_load() {
    let sim = stepped(1, 30);
    let saved = sim.save();
    let (db, map) = definitions();
    let loaded = Simulation::load(db, map, &saved).expect("load");
    assert_eq!(loaded.world().stats_series(), sim.world().stats_series());
    covers_every_series(&sim);
    assert!(loaded.save() == saved, "the save changed after a load");
}

#[test]
fn two_runs_of_one_seed_give_one_section() {
    let (a, b) = (stepped(1, 30), stepped(1, 30));
    assert!(statistics_section(&a.save()) == statistics_section(&b.save()));
    assert_eq!(a.world().stats_series(), b.world().stats_series());
}

#[test]
fn every_capacity_week_ran_or_has_one_reason() {
    let sim = stepped(1, 26);
    let quarters = &sim.world().stats_series().idle.quarters;
    assert_eq!(quarters.len(), 2);
    let (mut ran, mut idle) = (0, 0);
    for row in quarters.iter().flat_map(|quarter| quarter.rows.values()) {
        let idle_weeks: i64 = row.idle_weeks.iter().sum();
        assert_eq!(row.capacity_weeks, row.run_weeks + idle_weeks);
        assert!(row.made_units <= row.capacity_units || row.run_weeks > 0);
        ran += row.run_weeks;
        idle += idle_weeks;
    }
    assert!(ran > 0 && idle > 0, "{ran} run weeks, {idle} idle weeks");
}
