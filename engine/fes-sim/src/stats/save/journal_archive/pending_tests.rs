//! A period whose compression is still with the worker behaves as the compressed period.
use super::super::{load_section, save_section, stats_version, StatsRollback};
use super::*;
use crate::Simulation;

/// A simulation just past its first quarter close, and the closing turn.
fn closed_quarter() -> (Simulation, i32) {
    let mut sim = crate::stats::journal_tests::seeded_fixture();
    for _ in 0..12 {
        sim.step().unwrap();
    }
    let closing_turn = sim.turn();
    sim.step().unwrap();
    (sim, closing_turn)
}

fn pending(sim: &Simulation, closing_turn: i32) -> bool {
    let slot = &sim.world().journal_archive.periods[&closing_turn];
    slot.period.peek().is_none()
}

fn reload(sim: &Simulation, save: &[u8]) -> Simulation {
    let services = &sim.context().services;
    Simulation::load((*services.database).clone(), (*services.map).clone(), save).unwrap()
}

#[test]
fn pending_period_saves_the_bytes_of_the_inline_compression() {
    let (sim, closing_turn) = closed_quarter();
    let archive = &sim.world().journal_archive;
    assert!(pending(&sim, closing_turn));
    assert_eq!(archive.closing_turns().collect::<Vec<_>>(), [closing_turn]);
    assert_eq!(archive.settled_len(), usize::MIN_BYTES);
    let version = stats_version(sim.world());
    let _ = (archive.has_relocation(), archive.has_carriage_links());
    assert!(
        pending(&sim, closing_turn),
        "the tag is read without waiting"
    );

    let save = sim.save();
    assert!(!pending(&sim, closing_turn));
    assert_eq!(save_section(sim.world()).version, version);
    assert_eq!(archive.settled_len(), archive.stored_len());
    let period = archive.period(closing_turn).unwrap();
    let raw = period.raw_bytes().unwrap();
    assert!(*period == ArchivedPeriod::compress(&raw, period.tag()));
    assert_eq!(reload(&sim, &save).save(), save);
}

#[test]
fn pending_period_read_weeks_later_matches_one_saved_at_once() {
    let (mut saved_at_once, closing_turn) = closed_quarter();
    let (mut left_pending, _) = closed_quarter();
    let at_close = saved_at_once.save();
    for _ in 0..3 {
        saved_at_once.step().unwrap();
        left_pending.step().unwrap();
    }
    let read = |sim: &Simulation| {
        let archive = &sim.world().journal_archive;
        let period = archive.read_period(closing_turn).unwrap().unwrap();
        period.journal.records().to_vec()
    };
    assert_eq!(read(&left_pending), read(&saved_at_once));
    assert_eq!(left_pending.save(), saved_at_once.save());
    assert_eq!(
        reload(&left_pending, &at_close).world().hash(),
        reload(&saved_at_once, &at_close).world().hash()
    );
}

#[test]
fn pending_period_survives_compare_rollback_and_load() {
    let (settled, closing_turn) = closed_quarter();
    let section = save_section(settled.world());
    let (mut sim, _) = closed_quarter();
    assert!(pending(&sim, closing_turn));

    let world = &mut sim.context_mut().world;
    let rollback = StatsRollback::capture(world);
    world.journal.clear();
    rollback.restore(world).unwrap();
    assert!(save_section(world) == section);

    let (mut sim, _) = closed_quarter();
    assert!(pending(&sim, closing_turn));
    let borrowed = fes_save::RawSection {
        key: section.key.clone(),
        version: section.version,
        bytes: section.bytes.as_slice(),
    };
    load_section(&mut sim.context_mut().world, &borrowed).unwrap();
    assert!(
        !pending(&sim, closing_turn),
        "the loaded period replaces it"
    );
    assert!(save_section(sim.world()) == section);
}

#[test]
fn pending_period_is_joined_when_its_simulation_moves_or_drops() {
    let (settled, closing_turn) = closed_quarter();
    let (sim, _) = closed_quarter();
    let moved = Box::new(sim);
    assert!(pending(&moved, closing_turn));
    assert_eq!(moved.save(), settled.save());

    let (sim, _) = closed_quarter();
    assert!(pending(&sim, closing_turn));
    drop(sim);
}
