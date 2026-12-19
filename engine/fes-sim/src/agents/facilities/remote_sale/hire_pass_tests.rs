use super::*;
use crate::agents::facilities::remote_sale::stock;
use crate::event_record::SimEventRecord;
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_data::{database::GameDatabase, FileDataSource, MapDef};

/// The first quarter opening after the opening assignment.
const QUARTER: i32 = 13;

fn definitions() -> (GameDatabase, MapDef) {
    let source = FileDataSource::new(flat_free_data_dir());
    let mut db = GameDatabase::load(&source).unwrap();
    db.config.lod_mode = 1;
    (db, MapDef::load(&source).unwrap())
}

fn world(workers: usize) -> Simulation {
    let (db, map) = definitions();
    let mut sim = SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    sim.set_workers(workers);
    sim
}

/// Every lot's decision at the quarter opening saved in `bytes`, and how many lots lost a
/// surveyed row to an earlier lot. Without `batch` the lots are compared staged.
fn decisions(
    bytes: &[u8],
    workers: usize,
    batch: Option<usize>,
) -> (Vec<Option<HiringComparison>>, usize) {
    let (db, map) = definitions();
    let mut sim = Simulation::load(db, map, bytes).unwrap();
    sim.set_workers(workers);
    let ctx = sim.context_mut();
    let lots = stock(ctx);
    let inputs = QuoteInputs::for_lots(ctx, &lots);
    let mut pass = HirePass::new(ctx, lots, inputs);
    let mut applied = Applied::default();
    match batch {
        Some(batch) => {
            assert!(pass.staging_restores(ctx));
            pass.batch = batch;
            pass.surveyed(ctx, &mut applied).unwrap();
        }
        None => pass.staged(ctx, &mut applied).unwrap(),
    }
    (applied.trace, applied.redecided)
}

#[test]
#[ignore = "long gate: same result for any worker count over a quarter"]
fn surveyed_lots_decide_as_staged_lots_for_any_worker_count() {
    let mut sim = world(1);
    while sim.turn() < QUARTER {
        sim.step().unwrap();
    }
    let bytes = sim.save();
    let (staged, _) = decisions(&bytes, 1, None);
    assert!(
        staged.iter().flatten().any(|choice| choice.hire.is_some()),
        "no lot took a row"
    );
    let mut lost = 0;
    for (workers, batch) in [(1, HirePass::BATCH), (2, HirePass::BATCH), (5, 97), (3, 1)] {
        let (surveyed, redecided) = decisions(&bytes, workers, Some(batch));
        assert_eq!(surveyed, staged, "{workers} workers, batches of {batch}");
        lost += redecided;
    }
    assert!(lost > 0, "no lot lost a surveyed row to an earlier lot");
}

/// Runs one turn: its events and, with the probe, how many lots the hiring pass surveyed.
fn turn(sim: &mut Simulation) -> (Vec<SimEventRecord>, u64) {
    #[cfg(feature = "probe")]
    let surveyed = {
        sim.step_clocked(&mut || 0.0).unwrap();
        let label = Counter::HireLotsSurveyed.label();
        let counters = sim.probe_counters();
        counters
            .into_iter()
            .find_map(|(name, count)| (name == label).then_some(count))
            .unwrap_or(0)
    };
    #[cfg(not(feature = "probe"))]
    let surveyed = {
        sim.step().unwrap();
        0
    };
    let events = sim.context().events.turn_log();
    let events = events
        .iter()
        .map(|event| SimEventRecord::of(event.as_ref()))
        .collect();
    (events, surveyed)
}

#[test]
#[ignore = "long gate: same result for any worker count over a quarter"]
fn saves_are_the_same_for_any_worker_count_through_a_quarter_opening() {
    let mut serial = world(1);
    let mut parallel = world(4);
    let mut surveyed = 0;
    while serial.turn() <= QUARTER + 1 {
        let at = serial.turn();
        let (events, lots) = turn(&mut serial);
        assert_eq!(turn(&mut parallel), (events, lots), "turn {at}");
        assert_eq!(serial.world_hash(), parallel.world_hash(), "turn {at}");
        surveyed += lots;
    }
    assert!(serial.save() == parallel.save(), "the saves differ");
    if cfg!(feature = "probe") {
        assert!(surveyed > 0, "the hiring pass surveyed no lot");
    }
}
