//! `step_clocked` (and, with feature `probe`, the probe layer) leaves the turn unchanged.
use crate::common;

use fes_sim::event_record::SimEventRecord;
use fes_sim::{Simulation, SimulationBuilder};

const TURNS: i32 = 30;

fn free_world() -> Simulation {
    #[allow(unused_mut)]
    let mut sim = common::build(&common::sample_config(&[]), 7);
    #[cfg(feature = "probe")]
    sim.set_probe_clock(Box::new(ticks()));
    sim
}

/// A simulation can move to another thread, with or without the probe.
const _: fn() = || {
    fn send<T: Send>() {}
    send::<Simulation>();
};

/// A wall clock in milliseconds, as `advance_timed` uses.
fn ticks() -> impl Fn() -> f64 + Send + Sync {
    let origin = std::time::Instant::now();
    move || origin.elapsed().as_secs_f64() * 1000.0
}

#[test]
fn clocked_turns_match_plain_turns() {
    let mut plain = free_world();
    let mut clocked = free_world();
    let mut now = ticks();
    let mut opened_quarter = false;
    for _ in 0..TURNS {
        opened_quarter |= plain.turn() > 0 && plain.turn() % 13 == 0;
        let report = plain.step().expect("step");
        let start = now();
        let rows = clocked.step_clocked(&mut now).expect("step_clocked");
        let total = now() - start;
        let events: Vec<_> = clocked
            .context()
            .events
            .turn_log()
            .iter()
            .map(|e| SimEventRecord::of(e.as_ref()))
            .collect();
        assert_eq!(report.events, events, "events of turn {}", report.turn);
        check_rows(report.turn, &rows, total);
    }
    assert!(opened_quarter, "the run must cross a quarter opening");
    assert_eq!(plain.turn(), clocked.turn());
    assert!(plain.save() == clocked.save(), "save bytes differ");
}

/// Probing the opening assignment and the start-up weeks leaves the started world unchanged too.
#[test]
fn probed_start_up_matches_plain_start_up() {
    let source = common::sample_config(&["world.prehistory_weeks,4"]);
    let plain = common::build(&source, 7);
    let builder = SimulationBuilder::from_data(&source, 7).expect("builder");
    #[cfg(feature = "probe")]
    let builder = builder.probe_clock(Box::new(ticks()));
    let paused = builder.pause_before_prehistory().expect("opening");
    #[cfg(feature = "probe")]
    assert!(
        paused
            .simulation()
            .probe_rows()
            .iter()
            .any(|(label, _)| *label == "opening:plan_opening"),
        "{:?}",
        paused.simulation().probe_rows()
    );
    let mut now = ticks();
    let mut weeks = 0;
    let probed = paused
        .warm_up_with(&mut |sim| {
            let start = now();
            let rows = sim.step_clocked(&mut now)?;
            check_rows(sim.turn() - 1, &rows, now() - start);
            weeks += 1;
            Ok(())
        })
        .expect("warm up")
        .arrive()
        .expect("arrive");
    assert_eq!(weeks, 4);
    assert_eq!(plain.turn(), probed.turn());
    assert!(plain.save() == probed.save(), "save bytes differ");
}

#[cfg(not(feature = "probe"))]
fn check_rows(_turn: i32, rows: &[(&'static str, f64)], _total: f64) {
    assert!(rows.iter().all(|(label, _)| !label.contains(':')));
}

/// The probe rows name every turn step, and the top-level rows (labels without `/`) cover the
/// turn up to a small residual.
#[cfg(feature = "probe")]
fn check_rows(turn: i32, rows: &[(&'static str, f64)], total: f64) {
    let has = |prefix: &str| rows.iter().any(|(label, _)| label.starts_with(prefix));
    assert!(has("begin:") && has("finish:"), "turn {turn}: {rows:?}");
    let top: f64 = rows
        .iter()
        .filter(|(label, _)| !label.contains('/'))
        .map(|(_, ms)| ms)
        .sum();
    let residual = total - top;
    assert!(
        (0.0..=0.05 * total).contains(&residual),
        "turn {turn}: total {total}, rows {top}"
    );
}

#[cfg(feature = "probe")]
#[test]
fn probe_counts_a_quarter_opening() {
    let mut sim = free_world();
    let mut now = ticks();
    while sim.turn() < 13 {
        sim.step_clocked(&mut now).expect("step");
    }
    let rows = sim.step_clocked(&mut now).expect("quarter opening");
    assert!(rows.iter().any(|(label, _)| *label == "begin:open_quarter"));
    let counters = sim.probe_counters();
    let get = |name: &str| counters.iter().find(|(l, _)| *l == name).map(|c| c.1);
    assert!(get("size.agents").is_some_and(|n| n > 0), "{counters:?}");
    assert!(get("journal.records").is_some());
    assert!(sim
        .probe_calls()
        .iter()
        .any(|(label, calls)| *label == "begin:open_quarter" && *calls == 1));
}

/// Probe tables belong to one simulation: stepping another one in between changes nothing.
#[cfg(feature = "probe")]
#[test]
fn probes_of_two_simulations_are_separate() {
    let mut a = free_world();
    let mut b = free_world();
    let mut now = ticks();
    a.step_clocked(&mut now).expect("a turn 0");
    a.step_clocked(&mut now).expect("a turn 1");
    let (counters, calls) = (a.probe_counters(), a.probe_calls());
    b.step_clocked(&mut now).expect("b turn 0");
    assert_ne!(
        b.probe_counters(),
        counters,
        "turn 0 and turn 1 should differ"
    );
    assert_eq!(a.probe_counters(), counters);
    assert_eq!(a.probe_calls(), calls);
}
