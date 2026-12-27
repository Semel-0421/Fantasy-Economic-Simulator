use super::super::{definitions, WEEKS_PER_QUARTER};
use super::*;
use crate::agents::facilities::remote_sale::{delivered, opening, shelves, stock};
use crate::event_record::SimEventRecord;
use crate::{Simulation, SimulationBuilder};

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

type Offered = (crate::economy::markets::LotFill, Option<HiringComparison>);

/// Every lot's decision at the quarter opening saved in `bytes`, and how many lots lost a
/// surveyed row to an earlier lot. Without `batch` the lots are compared staged.
fn decisions(bytes: &[u8], workers: usize, batch: Option<usize>) -> (Vec<Offered>, usize) {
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
    let bytes = opening().save();
    let (staged, _) = decisions(&bytes, 1, None);
    assert!(
        staged
            .iter()
            .any(|(_, choice)| choice.as_ref().is_some_and(|choice| choice.hire.is_some())),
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
    while serial.turn() <= WEEKS_PER_QUARTER + 1 {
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

#[test]
fn the_rest_of_a_lot_takes_further_rows() {
    // Units on the rows the lots took, and how many rows.
    let hired = |(mut sim, lots): (Simulation, Vec<FacilityLot>)| {
        let ctx = sim.context_mut();
        let pass = HirePass::new(ctx, lots.clone(), QuoteInputs::for_lots(ctx, &lots));
        let mut applied = Applied::default();
        pass.surveyed(ctx, &mut applied).unwrap();
        let hires = applied
            .trace
            .iter()
            .filter_map(|(_, choice)| choice.as_ref());
        (
            hires.map(|choice| choice.units).sum::<i32>(),
            applied.assigned.len(),
        )
    };
    let opening = opening();
    let bytes = opening.save();
    for lot in shelves(opening.context()) {
        let [(parts, _), (joined, rows)] = delivered(&bytes, lot).map(hired);
        assert!(
            joined >= parts,
            "{joined} units of one lot, {parts} of its parts"
        );
        if rows > 1 {
            return;
        }
    }
    panic!("no lot took more than one row");
}

#[test]
fn a_lot_whose_load_takes_no_row_is_surveyed_once() {
    let opening = opening();
    let bytes = opening.save();
    // The pass over `lots` in the world saved in `bytes`, one lot a chunk.
    let trace = |bytes: &[u8], lots: &[FacilityLot], workers: Option<usize>| {
        let (db, map) = definitions();
        let mut sim = Simulation::load(db, map, bytes).unwrap();
        sim.set_workers(workers.unwrap_or(1));
        let ctx = sim.context_mut();
        let mut pass = HirePass::new(ctx, lots.to_vec(), QuoteInputs::for_lots(ctx, lots));
        pass.chunk = 1;
        let mut applied = Applied::default();
        match workers {
            Some(_) => pass.surveyed(ctx, &mut applied).unwrap(),
            None => pass.staged(ctx, &mut applied).unwrap(),
        }
        applied.trace
    };
    for lot in shelves(opening.context()) {
        let [_, (joined, large)] = delivered(&bytes, lot);
        let world = joined.save();
        // A trip was compared and no row was worth it.
        let refused = |load: &HiringComparison| load.hire.is_none() && load.travel_weeks.is_some();
        if !trace(&world, &large, None)[0]
            .1
            .as_ref()
            .is_some_and(refused)
        {
            continue;
        }
        let all = stock(joined.context());
        let staged = trace(&world, &all, None);
        let offers = staged.iter().map(|(fill, _)| fill.sequence);
        assert_eq!(offers.filter(|&at| at == large[0].fill.sequence).count(), 1);
        for pair in staged.windows(2) {
            let took = pair[0].1.as_ref().is_some_and(|load| load.hire.is_some());
            assert!(took || pair[0].0.sequence != pair[1].0.sequence);
        }
        for workers in [1, 4] {
            assert!(
                trace(&world, &all, Some(workers)) == staged,
                "{workers} workers"
            );
        }
        return;
    }
    panic!("no trip of a large lot was refused");
}
