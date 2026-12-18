use super::Batching;
use crate::agents::production::{run_production, Week};
use crate::agents::FacilityTable;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

fn definitions() -> (GameDatabase, MapDef) {
    let source = FileDataSource::new(flat_free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.lod_mode = 1;
    (db, MapDef::load(&source).unwrap())
}

/// The world saved in `bytes` after one production job with `workers` workers split by
/// `sizes`: the job's week, the save, the hash and how many batches were read on several
/// threads (counted with the `probe` feature only).
fn produced(bytes: &[u8], workers: usize, sizes: Batching) -> (Week, Vec<u8>, u64, u64) {
    let (db, map) = definitions();
    let mut sim = Simulation::load(db, map, bytes).unwrap();
    sim.set_workers(workers);
    let ctx = sim.context_mut();
    ctx.world.probe().open();
    let week = run_production(ctx, sizes);
    #[cfg(feature = "probe")]
    let batches = {
        let label = crate::probe::Counter::ProductionBatches.label();
        let counters = ctx.world.probe().counters();
        counters
            .into_iter()
            .find(|&(name, _)| name == label)
            .map_or(0, |(_, n)| n)
    };
    #[cfg(not(feature = "probe"))]
    let batches = 0;
    (week, sim.save(), sim.world_hash(), batches)
}

#[test]
fn the_forked_job_produces_as_the_serial_job_for_any_worker_count() {
    let (db, map) = definitions();
    let mut sim = SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    sim.set_workers(1);
    for _ in 0..6 {
        sim.step().unwrap();
    }
    let facilities = sim.context().world.get::<FacilityTable>().count();
    assert!(facilities > 8, "too few facilities to batch: {facilities}");
    let bytes = sim.save();
    let (week, save, hash, _) = produced(&bytes, 1, Batching::RELEASE);
    let mut batches = 0;
    // Small batches put many applied facilities between a reading and its use, so lines are
    // read again; the release sizes check the release settings.
    for workers in [1, 2, 4] {
        for (batch, chunk) in [(4, 1), (8, 3), (facilities, 2)] {
            let sizes = Batching {
                batch,
                chunk,
                min_forked: 0,
            };
            let at = format!("{workers} workers, batches of {batch}, chunks of {chunk}");
            let (other_week, other, other_hash, forked) = produced(&bytes, workers, sizes);
            batches += forked;
            assert_eq!(other_week, week, "{at}: the week");
            assert_eq!(other_hash, hash, "{at}: world hash");
            assert!(other == save, "{at}: the saves differ");
        }
        let (other_week, _, other_hash, _) = produced(&bytes, workers, Batching::RELEASE);
        assert_eq!(
            other_week, week,
            "{workers} workers, release sizes: the week"
        );
        assert_eq!(
            other_hash, hash,
            "{workers} workers, release sizes: world hash"
        );
    }
    if cfg!(feature = "probe") {
        assert!(batches > 0, "no batch was read on several threads");
    }
}
