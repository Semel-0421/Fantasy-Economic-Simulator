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
    let mut coverage = Coverage::default();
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
        coverage.add(report.turn, &rows, total);
    }
    coverage.check(|turn| match turn % 13 {
        0 => "quarter opening",
        12 => "quarter end",
        _ => "ordinary",
    });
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
    let mut coverage = Coverage::default();
    let probed = paused
        .warm_up_with(&mut |sim| {
            let start = now();
            let rows = sim.step_clocked(&mut now)?;
            coverage.add(sim.turn() - 1, &rows, now() - start);
            weeks += 1;
            Ok(())
        })
        .expect("warm up")
        .arrive()
        .expect("arrive");
    assert_eq!(weeks, 4);
    coverage.check(|_| "start-up");
    assert_eq!(plain.turn(), probed.turn());
    assert!(plain.save() == probed.save(), "save bytes differ");
}

/// The turns of one clocked run: how much of each the top-level probe rows cover.
#[derive(Default)]
struct Coverage {
    /// Turn, total and top-level rows in milliseconds.
    #[cfg(feature = "probe")]
    turns: Vec<(i32, f64, f64)>,
}

#[cfg(not(feature = "probe"))]
impl Coverage {
    fn add(&mut self, _turn: i32, rows: &[(&'static str, f64)], _total: f64) {
        assert!(rows.iter().all(|(label, _)| !label.contains(':')));
    }

    fn check(&self, _kind: impl Fn(i32) -> &'static str) {}
}

#[cfg(feature = "probe")]
impl Coverage {
    /// The probe rows name every turn step; labels without `/` are the top-level rows.
    fn add(&mut self, turn: i32, rows: &[(&'static str, f64)], total: f64) {
        let has = |prefix: &str| rows.iter().any(|(label, _)| label.starts_with(prefix));
        assert!(has("begin:") && has("finish:"), "turn {turn}: {rows:?}");
        let top: f64 = rows
            .iter()
            .filter(|(label, _)| !label.contains('/'))
            .map(|(_, ms)| ms)
            .sum();
        assert!(top <= total, "turn {turn}: total {total}, rows {top}");
        self.turns.push((turn, total, top));
    }

    /// The rows cover all but 5 % of the median turn (the lower one of two) of each kind. A busy
    /// machine can stop the thread between two timers for over 10 ms, but only in a turn here and
    /// there; a step without a timer is missing from every turn of its kind.
    fn check(&self, kind: impl Fn(i32) -> &'static str) {
        let mut kinds = std::collections::BTreeMap::<_, Vec<_>>::new();
        for &(turn, total, top) in &self.turns {
            let share = (total - top) / total;
            kinds
                .entry(kind(turn))
                .or_default()
                .push((share, turn, total, top));
        }
        for (kind, mut turns) in kinds {
            turns.sort_by(|a, b| a.0.total_cmp(&b.0));
            let median = turns[(turns.len() - 1) / 2].0;
            assert!(
                median <= 0.05,
                "{kind}: (share without a row, turn, total, rows) {turns:?}"
            );
        }
    }
}

#[cfg(feature = "probe")]
fn coverage_of(untimed: [f64; 4]) -> Coverage {
    let mut coverage = Coverage::default();
    for (turn, ms) in (0..).zip(untimed) {
        let rows = [("begin:a", 10.0), ("begin:a/part", 5.0), ("finish:b", 10.0)];
        coverage.add(turn, &rows, 20.0 + ms);
    }
    coverage
}

#[cfg(feature = "probe")]
#[test]
fn a_pause_of_the_machine_is_no_missing_timer() {
    coverage_of([0.02, 16.0, 0.02, 0.02]).check(|_| "ordinary");
}

#[cfg(feature = "probe")]
#[test]
#[should_panic(expected = "quarter opening")]
fn a_step_without_a_timer_is_noticed_in_its_kind_of_turn() {
    let kind = |turn| {
        if turn < 2 {
            "ordinary"
        } else {
            "quarter opening"
        }
    };
    coverage_of([0.02, 0.02, 2.0, 2.0]).check(kind);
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
