//! Planner probe (not for commit): per-system time by year, ThirtyYears setup (flat start, seed 1).
use fes_core::testing::free_data_dir;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::SimulationBuilder;
use std::collections::BTreeMap;
use std::time::Instant;

#[test]
#[ignore = "planner probe"]
fn system_profile() {
    let years: usize = std::env::var("FES_PROFILE_YEARS").ok().and_then(|v| v.parse().ok()).unwrap_or(5);
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_sized_start = false;
    db.config.world_prehistory_weeks = 0;
    let map = MapDef::load(&source).unwrap();
    let mut sim = SimulationBuilder::new(db, map, 1)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .unwrap();
    let origin = Instant::now();
    let mut now = || origin.elapsed().as_secs_f64() * 1000.0;
    for y in 0..years {
        let mut per: BTreeMap<&'static str, f64> = BTreeMap::new();
        let start = Instant::now();
        for _ in 0..52 {
            for (id, ms) in sim.step_clocked(&mut now).unwrap() {
                *per.entry(id).or_default() += ms;
            }
        }
        let total = start.elapsed().as_secs_f64();
        let mut top: Vec<_> = per.into_iter().collect();
        top.sort_by(|a, b| b.1.total_cmp(&a.1));
        let list: Vec<String> = top.iter().take(6).map(|(k, v)| format!("{k} {:.1}s", v / 1000.0)).collect();
        println!("year {}: {:.1}s total | {}", y + 1, total, list.join(" | "));
    }
}
