use super::STEP_MARKETS;
use crate::economy::pricing::PricingSystem;
use crate::pipeline::System;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

fn definitions() -> (GameDatabase, MapDef) {
    let source = FileDataSource::new(flat_free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.lod_mode = 1;
    (db, MapDef::load(&source).unwrap())
}

/// The world saved in `bytes` after one pricing pass with `workers` workers stepping
/// `step_markets` markets per survey piece (0: serially): its save, its hash and how many
/// cells the survey stepped (counted with the `probe` feature only).
fn priced(bytes: &[u8], workers: usize, step_markets: usize) -> (Vec<u8>, u64, u64) {
    let (db, map) = definitions();
    let mut sim = Simulation::load(db, map, bytes).unwrap();
    sim.set_workers(workers);
    let ctx = sim.context_mut();
    ctx.world.probe().open();
    let mut system = PricingSystem {
        step_markets,
        ..PricingSystem::default()
    };
    system.execute(ctx).unwrap();
    #[cfg(feature = "probe")]
    let surveyed = {
        let label = crate::probe::Counter::PricingStepSurveyed.label();
        let counters = ctx.world.probe().counters();
        counters
            .into_iter()
            .find(|&(name, _)| name == label)
            .map_or(0, |(_, n)| n)
    };
    #[cfg(not(feature = "probe"))]
    let surveyed = 0;
    (sim.save(), sim.world_hash(), surveyed)
}

#[test]
fn surveyed_price_steps_match_the_serial_steps_for_any_worker_count() {
    let (db, map) = definitions();
    let mut sim = SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    sim.set_workers(1);
    let mut surveyed = 0;
    // Several turns, so that the slower market levels come due as well.
    for _ in 0..4 {
        for _ in 0..3 {
            sim.step().unwrap();
        }
        let bytes = sim.save();
        let (save, hash, _) = priced(&bytes, 1, 0);
        for workers in [1, 2, 4] {
            for step in [1, 3, STEP_MARKETS] {
                let at = format!("turn {}, {workers} workers, {step} markets", sim.turn());
                let (other, other_hash, cells) = priced(&bytes, workers, step);
                assert_eq!(other_hash, hash, "{at}: world hash");
                assert!(other == save, "{at}: the saves differ");
                surveyed += cells;
            }
        }
    }
    // Without the feature the probe counts nothing; with it, a world whose every turn has a
    // currency pair in play would never reach the survey.
    if cfg!(feature = "probe") {
        assert!(surveyed > 0, "no price step was surveyed");
    }
}
