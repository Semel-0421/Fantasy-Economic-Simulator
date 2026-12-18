use super::*;
use crate::agents::facilities::remote_sale::stock;
use crate::Simulation;
use crate::SimulationBuilder;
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

/// The world saved in `bytes` after the sale pass over its stock with `workers` workers,
/// `chunk` lots per worker, windows of at most `max_window` lots and windows of at most
/// `serial_window` lots surveyed serially: its save, its hash and how many lots had a chosen
/// sale.
fn sold(
    bytes: &[u8],
    workers: usize,
    chunk: usize,
    max_window: usize,
    serial_window: usize,
) -> (Vec<u8>, u64, usize) {
    let (db, map) = definitions();
    let mut sim = Simulation::load(db, map, bytes).unwrap();
    sim.set_workers(workers);
    let ctx = sim.context_mut();
    let lots = stock(ctx);
    let inputs = QuoteInputs::for_lots(ctx, &lots);
    let mut pass = SalePass::new(lots, inputs);
    pass.chunk = chunk;
    pass.max_window = max_window;
    pass.serial_window = serial_window;
    pass.sell_all(ctx).unwrap();
    let choices = pass.choices;
    (sim.save(), sim.world_hash(), choices)
}

#[test]
#[ignore = "long gate: worker-count determinism of sale pass over a quarter"]
fn windows_discards_and_resurveys_sell_as_one_worker_for_any_worker_count() {
    let (db, map) = definitions();
    let mut sim = SimulationBuilder::new(db, map, 42)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    sim.set_workers(1);
    while sim.turn() < QUARTER {
        sim.step().unwrap();
    }
    let bytes = sim.save();
    let (save, hash, choices) = sold(&bytes, 1, CHUNK, MAX_WINDOW, SERIAL_WINDOW);
    assert!(choices > 0, "the pass sold no lot");
    // Tiny chunks and windows put several sales in one window, so the loop discards and
    // resurveys; the defaults check the release settings. Windows hold at least one chunk
    // per worker. A serial window of 0 surveys every window in parallel, so the early stop
    // after a chosen sale skips lots.
    for (workers, chunk, max_window, serial) in [
        (1, 1, 1, SERIAL_WINDOW),
        (2, CHUNK, MAX_WINDOW, SERIAL_WINDOW),
        (2, 1, 2, 0),
        (2, 1, 3, 0),
        (4, CHUNK, MAX_WINDOW, SERIAL_WINDOW),
        (4, CHUNK, MAX_WINDOW, 0),
        (4, 1, 4, 0),
        (4, 2, 8, 0),
        (4, 2, 8, 4),
    ] {
        let (other, other_hash, other_choices) = sold(&bytes, workers, chunk, max_window, serial);
        let at = format!(
            "{workers} workers, chunks of {chunk}, windows of at most {max_window}, \
             serial up to {serial}"
        );
        assert_eq!(other_choices, choices, "{at}: lots with a chosen sale");
        assert_eq!(other_hash, hash, "{at}: world hash");
        assert!(other == save, "{at}: the saves differ");
    }
}
