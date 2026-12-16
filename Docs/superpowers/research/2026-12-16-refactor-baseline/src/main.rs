//! Turn timing baseline. Usage:
//! `fes-refactor-baseline <data root> [--dataset free|fullscale|all] [--seed N] [--weeks N]
//! [--pass normal|profile|all]` (defaults: all, 1, 52, all).
//! With the default feature `probe` the profile pass also prints the engine's `begin:*`/`finish:*`
//! rows, sub-timer rows (labels with `/`), timer call counts (`kind=calls`) and per-turn counters
//! (`kind=count`, value in the `ms` column). Build with `--no-default-features` for a normal pass
//! without the probe compiled in.
use fes_data::FileDataSource;
use fes_sim::{Simulation, SimulationBuilder};
use std::path::Path;
use std::time::Instant;

struct Args {
    root: String,
    datasets: Vec<String>,
    passes: Vec<&'static str>,
    seed: u64,
    weeks: i32,
}

fn parse() -> Args {
    let mut it = std::env::args().skip(1);
    let mut args = Args {
        root: it.next().expect("data root"),
        datasets: vec!["free".into(), "fullscale".into()],
        passes: vec!["normal", "profile"],
        seed: 1,
        weeks: 52,
    };
    while let Some(flag) = it.next() {
        let value = it.next().unwrap_or_else(|| panic!("{flag} needs a value"));
        match flag.as_str() {
            "--dataset" if value != "all" => args.datasets = vec![value],
            "--dataset" => {}
            "--seed" => args.seed = value.parse().expect("--seed N"),
            "--weeks" => args.weeks = value.parse().expect("--weeks N"),
            "--pass" => {
                args.passes = match value.as_str() {
                    "normal" => vec!["normal"],
                    "profile" => vec!["profile"],
                    "all" => vec!["normal", "profile"],
                    other => panic!("unknown pass {other}"),
                }
            }
            other => panic!("unknown flag {other}"),
        }
    }
    args
}

fn main() {
    let args = parse();
    println!("dataset,pass,turn,kind,name,ms");
    for dataset in &args.datasets {
        for &pass in &args.passes {
            run(&args, dataset, pass);
        }
    }
}

fn run(args: &Args, dataset: &str, pass: &str) {
    let source = FileDataSource::new(Path::new(&args.root).join(dataset));
    let start = Instant::now();
    let builder = SimulationBuilder::from_data(&source, args.seed).unwrap();
    let loaded = start.elapsed().as_secs_f64() * 1000.;
    let paused = builder.pause_before_prehistory().unwrap();
    let assigned = start.elapsed().as_secs_f64() * 1000.;
    let warmed = paused.warm_up().unwrap();
    let warmed_ms = start.elapsed().as_secs_f64() * 1000.;
    let mut sim = warmed.arrive().unwrap();
    set_probe_clock(&mut sim);
    let total = start.elapsed().as_secs_f64() * 1000.;
    for (name, ms) in [
        ("definitions", loaded),
        ("assignment", assigned - loaded),
        ("prehistory", warmed_ms - assigned),
        ("arrival", total - warmed_ms),
        ("startup", total),
    ] {
        println!("{dataset},{pass},{},init,{name},{ms:.6}", sim.turn());
    }
    let first = sim.turn();
    for turn in first..first + args.weeks {
        let kind = match turn % 52 {
            0 => "year_open",
            51 => "year_close",
            n if n % 13 == 0 => "quarter_open",
            n if n % 13 == 12 => "quarter_close",
            _ => "ordinary",
        };
        let start = Instant::now();
        let mut now = || start.elapsed().as_secs_f64() * 1000.;
        let times = if pass == "profile" {
            sim.step_clocked(&mut now).unwrap()
        } else {
            let result = sim.step().unwrap();
            assert_eq!(result.turn, turn);
            Vec::new()
        };
        let ms = now();
        assert_eq!(sim.turn(), turn + 1);
        println!("{dataset},{pass},{turn},{kind},total,{ms:.6}");
        if pass == "profile" {
            let mut remaining = ms;
            for (id, t) in times {
                // Labels with `/` are sub-timers nested inside a top-level row.
                if !id.contains('/') {
                    remaining -= t;
                }
                println!("{dataset},{pass},{turn},{kind},{id},{t:.6}");
            }
            println!("{dataset},{pass},{turn},{kind},outside_timers,{remaining:.6}");
            print_probe(&sim, dataset, pass, turn);
        }
    }
}

#[cfg(feature = "probe")]
fn set_probe_clock(sim: &mut Simulation) {
    let origin = Instant::now();
    sim.set_probe_clock(Box::new(move || origin.elapsed().as_secs_f64() * 1000.));
}

#[cfg(not(feature = "probe"))]
fn set_probe_clock(_sim: &mut Simulation) {}

#[cfg(feature = "probe")]
fn print_probe(sim: &Simulation, dataset: &str, pass: &str, turn: i32) {
    for (name, calls) in sim.probe_calls() {
        println!("{dataset},{pass},{turn},calls,{name},{calls}");
    }
    for (name, value) in sim.probe_counters() {
        println!("{dataset},{pass},{turn},count,{name},{value}");
    }
}

#[cfg(not(feature = "probe"))]
fn print_probe(_sim: &Simulation, _dataset: &str, _pass: &str, _turn: i32) {}
