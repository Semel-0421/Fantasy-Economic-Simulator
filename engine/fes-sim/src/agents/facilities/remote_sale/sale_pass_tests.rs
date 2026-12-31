use super::super::{definitions, WEEKS_PER_QUARTER};
use super::*;
use crate::agents::facilities::remote_sale::{delivered, opening, shelves, stock};
use crate::agents::intermediation::agency::FacilityRetailQuotes;
use crate::agents::intermediation::expected_profit::RetailDelivery;
use crate::agents::intermediation::tax::TaxAmount;
use crate::Simulation;
use fes_core::Fx;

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
    let bytes = opening().save();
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

#[test]
fn the_rest_of_a_lot_is_offered_until_it_finds_no_sale() {
    let sold = |(mut sim, lots): (Simulation, Vec<FacilityLot>)| {
        let ctx = sim.context_mut();
        let units = |ctx: &SimContext| -> i32 {
            let left = lots.iter().filter_map(|lot| lot.on_shelf(ctx));
            left.map(|lot| lot.fill.units).sum()
        };
        let before = units(ctx);
        let mut pass = SalePass::new(lots.clone(), QuoteInputs::for_lots(ctx, &lots));
        pass.sell_all(ctx).unwrap();
        (before - units(ctx), pass.choices)
    };
    let opening = opening();
    let bytes = opening.save();
    for lot in shelves(opening.context()) {
        let [(parts, _), (joined, loads)] = delivered(&bytes, lot).map(sold);
        assert!(
            joined >= parts,
            "{joined} units of one lot, {parts} of its parts"
        );
        if loads > 1 {
            return;
        }
    }
    panic!("no lot was sold in more than one load");
}

#[test]
fn the_home_sale_of_a_load_waits_behind_the_rest_of_its_lot() {
    const LOAD: i32 = 1_000;
    let opening = opening();
    let bytes = opening.save();
    let value = |sim: &Simulation, lot: FacilityLot, fill, weeks| {
        let home = RetailDelivery {
            market: lot.origin,
            weeks: 0,
            surviving_share: i128::from(Fx::ONE_RAW),
            freight: TaxAmount::default(),
        };
        let retail = FacilityRetailQuotes::default();
        retail.proceeds_before(sim.context(), lot.cell, fill, LOAD, home, weeks)
    };
    let mut gained = false;
    for lot in shelves(opening.context()) {
        let [(apart, parts), (joined, lots)] = delivered(&bytes, lot);
        for weeks in [1, 5, WEEKS_PER_QUARTER] {
            let mut rest = Some(lots[0].fill);
            let mut values = Vec::new();
            // Loads leave the joined lot from its end, as the parts would from the last one.
            for part in parts.iter().rev() {
                let fill = rest.unwrap();
                let load = value(&joined, lots[0], fill, weeks);
                assert_eq!(load, value(&apart, *part, part.fill, weeks));
                values.push(load);
                rest = fill.without(LOAD);
            }
            assert!(rest.is_none());
            assert!(
                values.is_sorted(),
                "a load gains when fewer units wait before it"
            );
            gained |= values.first() < values.last();
        }
    }
    assert!(gained, "no load was worth more with fewer units before it");
}
