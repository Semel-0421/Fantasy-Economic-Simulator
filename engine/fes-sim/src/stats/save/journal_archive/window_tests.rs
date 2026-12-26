//! Which closed quarters the archive keeps, and how long their reconciliation stays.
use super::super::{save_section, StatsRollback};
use super::*;
use crate::stats::journal_tests::fixture;
use crate::{SimClock, Simulation, SimulationBuilder};

const FINDING: IntragroupReconciliation = IntragroupReconciliation {
    unmatched: 2,
    missing_basis: 1,
};

/// Closes the quarter with this index, counted from the start of the game; its closing turn.
fn close_quarter(sim: &mut Simulation, quarter: i32) -> i32 {
    let ctx = sim.context_mut();
    let turn = (quarter + 1) * WEEKS_PER_QUARTER - 1;
    ctx.world.get_mut::<SimClock>().turn = turn;
    crate::stats::finish_turn(ctx);
    turn
}

fn turns(sim: &Simulation) -> Vec<i32> {
    sim.world().journal_archive.closing_turns().collect()
}

fn findings(turn: i32, group: usize) -> BTreeMap<i32, BTreeMap<usize, IntragroupReconciliation>> {
    BTreeMap::from([(turn, BTreeMap::from([(group, FINDING)]))])
}

/// A world whose archive holds the quarters `0..closed`, as saves did before the rule.
fn piled_up(closed: i32) -> Simulation {
    let mut sim = fixture();
    let mut periods = BTreeMap::new();
    for quarter in 0..closed {
        close_quarter(&mut sim, quarter);
        let archive = &mut sim.context_mut().world.journal_archive;
        periods.append(&mut archive.periods);
    }
    sim.context_mut().world.journal_archive.periods = periods;
    sim
}

#[test]
fn only_the_quarter_closed_last_stays_readable() {
    let mut sim = fixture();
    for quarter in 0..6 {
        let turn = close_quarter(&mut sim, quarter);
        assert_eq!(turns(&sim), [turn]);
        let period = sim.world().journal_archive.read_period(turn);
        assert_eq!(period.unwrap().unwrap().closing_turn, turn);
    }
}

#[test]
fn a_save_with_older_quarters_loads_and_loses_them_at_the_next_close() {
    let mut sim = piled_up(5);
    let archive = &mut sim.context_mut().world.journal_archive;
    archive.reconciliation = findings(WEEKS_PER_QUARTER - 1, 0);
    let mut loaded = reloaded(&sim);
    assert_eq!(turns(&loaded), [12, 25, 38, 51, 64]);
    assert!(save_section(loaded.world()) == save_section(sim.world()));

    let turn = close_quarter(&mut loaded, 5);
    assert_eq!(turns(&loaded), [turn]);
    assert!(loaded.world().journal_archive.reconciliation.is_empty());
}

/// A group that no longer discloses is still read by its last public filing, however old.
#[test]
fn a_filing_shown_late_keeps_its_reconciliation() {
    let mut sim = fixture();
    let filed = close_quarter(&mut sim, 0);
    let eligible = crate::stats::disclosure::disclosure_eligibility(sim.world());
    let group = eligible.iter().position(|&public| !public).unwrap();
    let make_public = |sim: &mut Simulation| {
        let row = &mut sim.context_mut().world.group_statements.rows[group];
        row.quarters.last_mut().unwrap().public = true;
    };
    make_public(&mut sim);
    sim.context_mut().world.journal_archive.reconciliation = findings(filed, group);

    for quarter in 1..7 {
        close_quarter(&mut sim, quarter);
    }
    let mut sim = reloaded(&sim);
    let shown = crate::stats::statement_history::published(sim.context(), group).unwrap();
    assert_eq!((shown.year, shown.quarter), (1, 1));
    let archive = &sim.world().journal_archive;
    assert_eq!(archive.reconciliation(filed, group), Some(FINDING));

    make_public(&mut sim);
    for quarter in 7..9 {
        close_quarter(&mut sim, quarter);
    }
    let shown = crate::stats::statement_history::published(sim.context(), group).unwrap();
    assert_eq!((shown.year, shown.quarter), (2, 3));
    assert!(sim.world().journal_archive.reconciliation.is_empty());
}

#[test]
fn reconciliation_must_name_a_closed_quarter() {
    let sim = piled_up(2);
    let archive = &sim.world().journal_archive;
    let valid = |turn, group| archive.valid_reconciliation(&findings(turn, group), 3);
    assert!(valid(12, 0) && valid(25, 2));
    for (turn, group) in [(38, 0), (24, 0), (-1, 0), (12, 3)] {
        assert!(!valid(turn, group), "turn {turn}, group {group}");
    }
    let empty = JournalArchive::default();
    assert!(!empty.valid_reconciliation(&findings(12, 0), 3));
}

#[test]
fn a_reload_and_a_rollback_after_the_second_close_change_nothing() {
    let source = fes_data::FileDataSource::new(fes_core::testing::flat_free_data_dir());
    let mut sim = SimulationBuilder::from_data(&source, 1)
        .and_then(SimulationBuilder::build)
        .unwrap();
    let play = |sim: &mut Simulation, weeks| {
        for _ in 0..weeks {
            sim.step().unwrap();
        }
    };
    let start = sim.turn();
    play(&mut sim, 2 * WEEKS_PER_QUARTER - start % WEEKS_PER_QUARTER);
    let mut loaded = reloaded(&sim);

    let world = &mut loaded.context_mut().world;
    let rollback = StatsRollback::capture(world);
    world.journal.clear();
    rollback.restore(world).unwrap();
    assert!(save_section(loaded.world()) == save_section(sim.world()));

    play(&mut sim, WEEKS_PER_QUARTER + 1);
    play(&mut loaded, WEEKS_PER_QUARTER + 1);
    assert_eq!(turns(&sim).len(), 1);
    assert!(sim.save() == loaded.save(), "the saves differ");
}
