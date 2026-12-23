//! Planner probe (not for commit): how much of a recorded turn is simulation and how much is hashing.
use fes_core::testing::free_data_dir;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_sim::SimulationBuilder;
use std::time::{Duration, Instant};

#[test]
#[ignore = "planner probe"]
fn hash_cost() {
    let source = FileDataSource::new(free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.world_sized_start = false;
    db.config.world_prehistory_weeks = 0;
    let map = MapDef::load(&source).unwrap();
    let mut sim = SimulationBuilder::new(db, map, 2)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .unwrap();
    let (mut step, mut sections, mut world_hash, mut save) =
        (Duration::ZERO, Duration::ZERO, Duration::ZERO, Duration::ZERO);
    let mut bytes = 0usize;
    for _ in 0..260 {
        let t = Instant::now();
        sim.step().unwrap();
        step += t.elapsed();
        let t = Instant::now();
        let s = sim.world().sections();
        bytes = s.iter().map(|x| x.bytes.len()).sum();
        let _: u64 = s.iter().map(|x| fes_sim::full_run::section_hash(&x.bytes)).fold(0, u64::wrapping_add);
        sections += t.elapsed();
        let t = Instant::now();
        let _ = sim.world_hash();
        world_hash += t.elapsed();
    }
    let t = Instant::now();
    let _ = sim.save();
    save += t.elapsed();
    println!(
        "260 turns seed 2 flat: step {:.1}s, sections+fnv {:.1}s, world_hash {:.1}s, one save {:.3}s, world bytes at end {bytes}",
        step.as_secs_f64(),
        sections.as_secs_f64(),
        world_hash.as_secs_f64(),
        save.as_secs_f64()
    );
}
