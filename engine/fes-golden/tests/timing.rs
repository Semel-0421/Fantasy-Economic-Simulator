//! Per-system timing on the sample world. Run with
//! `cargo test -p fes-golden --release --test timing -- --ignored --nocapture`.
use fes_core::testing::fullscale_data_dir;
use std::collections::BTreeMap;
use std::time::Duration;

/// Plays turns 0-53 of the full-scale world and prints per-turn and per-system times. Run with
/// `cargo test -p fes-golden --release --test timing full_scale -- --ignored --nocapture`.
#[test]
#[ignore]
fn full_scale_turns_0_to_53() {
    use fes_data::FileDataSource;
    use fes_sim::SimulationBuilder;
    use std::time::Instant;

    let source = FileDataSource::new(fullscale_data_dir());
    let mut sim = SimulationBuilder::from_data(&source, 1)
        .and_then(|b| b.build())
        .expect("build full-scale world");

    let mut turn_times = Vec::new();
    let mut per_system: BTreeMap<&'static str, Vec<Duration>> = BTreeMap::new();
    for _ in 0..54 {
        let start = Instant::now();
        let times = sim.step_timed().expect("step");
        let total = start.elapsed();
        turn_times.push(total);
        for (id, t) in times {
            per_system.entry(id).or_default().push(t);
        }
    }
    let secs = |d: &Duration| d.as_secs_f64();
    let avg = turn_times.iter().map(secs).sum::<f64>() / turn_times.len() as f64;
    let (worst_turn, worst) = turn_times
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.cmp(b.1))
        .unwrap();
    println!(
        "turns 0-53: average {avg:.3} s, worst {:.3} s (turn {worst_turn})",
        secs(worst)
    );
    println!("turn 52 (new year): {:.3} s", secs(&turn_times[52]));
    let mut medians: Vec<(&str, Duration, Duration)> = per_system
        .into_iter()
        .map(|(id, mut v)| {
            v.sort();
            (id, v[v.len() / 2], *v.last().unwrap())
        })
        .collect();
    medians.sort_by_key(|a| std::cmp::Reverse(a.1));
    for (id, median, max) in medians {
        println!(
            "{id}: median {:.2} ms, max {:.2} ms",
            median.as_secs_f64() * 1e3,
            max.as_secs_f64() * 1e3
        );
    }
}
