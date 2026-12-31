use super::Batching;
use crate::agents::production::{run_production, Week};
use crate::agents::FacilityTable;
use crate::{survey_definitions, Simulation, SimulationBuilder};

/// The world saved in `bytes` after one production job with `workers` workers split by
/// `sizes`: the job's week, the save, the hash and how many batches were read on several
/// threads (counted with the `probe` feature only).
fn produced(bytes: &[u8], workers: usize, sizes: Batching) -> (Week, Vec<u8>, u64, u64) {
    let (db, map) = survey_definitions();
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
    let (db, map) = survey_definitions();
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

#[test]
fn the_single_and_the_surveyed_job_log_the_same() {
    use crate::agents::groups::KIND_CLOSED_COMPANY;
    use crate::agents::GroupTable;
    use crate::stats::series::idle::Outcome;
    let (db, map) = survey_definitions();
    let mut sim = SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    sim.set_workers(1);
    for _ in 0..6 {
        sim.step().unwrap();
    }
    let (week, ..) = produced(&sim.save(), 1, Batching::RELEASE);
    let world = &mut sim.context_mut().world;
    let facilities = world.get::<FacilityTable>();
    let ran = |f: &usize| week.idle.outcome[*f] == Outcome::Ran as u8 && facilities.group[*f] >= 0;
    let group = facilities.group[(0..facilities.count()).find(ran).unwrap()];
    world.get_mut::<GroupTable>().kind[group as usize] = KIND_CLOSED_COMPANY;
    let bytes = sim.save();

    let (single, save, ..) = produced(&bytes, 1, Batching::RELEASE);
    let sizes = Batching {
        batch: 4,
        chunk: 1,
        min_forked: 0,
    };
    let (surveyed, other, ..) = produced(&bytes, 4, sizes);
    assert_eq!(surveyed, single);
    let log = |save: &[u8]| {
        let (db, map) = survey_definitions();
        let sim = Simulation::load(db, map, save).unwrap();
        sim.world().stats_series.idle.current.clone()
    };
    assert_eq!(log(&other), log(&save));
    assert!(!log(&save).rows.is_empty());
    for outcome in [Outcome::Blocked, Outcome::Ran] {
        assert!(
            single.idle.outcome.contains(&(outcome as u8)),
            "{outcome:?}"
        );
    }
}
