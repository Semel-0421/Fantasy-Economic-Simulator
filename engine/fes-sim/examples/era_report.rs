//! What the eras of a game cost (era change L3). `load` runs one world that starts in era 1 and
//! holds the eras up to `last`, and prints its size and its speed. One process a span: the
//! highest memory is that of the process.
//!
//! ```text
//! cargo run --release --example era_report --features testing -- load ../data/free 8 4
//! ```
//! With `testing` the weeks that open a quarter also copy and compare the whole world. The speed
//! of the game is that of a build without it, on all cores (`FES_WORKERS=0`, since cargo sets 1).
use fes_data::{EraSpan, FileDataSource};
use fes_sim::economy::MarketStore;
use fes_sim::{Simulation, SimulationBuilder};
use std::error::Error;
use std::time::Instant;

const SEED: u64 = 1;
const USAGE: &str = "era_report load <data dir> <weeks> <last era>";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["load", data, weeks, last] => load(data, weeks.parse()?, last.parse()?),
        _ => Err(USAGE.into()),
    }
}

fn load(data: &str, weeks: usize, last: u8) -> Result<(), Box<dyn Error>> {
    let span = EraSpan { start: 1, last };
    let mut sim =
        SimulationBuilder::from_data_in(&FileDataSource::new(data.into()), span, SEED)?.build()?;
    let times = (0..weeks)
        .map(|_| week_ms(&mut sim))
        .collect::<Result<Vec<_>, _>>()?;
    let mean = times.iter().sum::<f64>() / times.len().max(1) as f64;
    let longest = times.iter().copied().fold(0.0, f64::max);
    let weekly: Vec<String> = times.iter().map(|ms| format!("{ms:.0}")).collect();
    let cells = sim.world().get::<MarketStore>().cell_count();
    println!("market cells: {cells}");
    println!("save bytes: {}", sim.save().len());
    println!(
        "ms a week: mean {mean:.0}, longest {longest:.0} ({} workers; {})",
        sim.workers(),
        weekly.join(" ")
    );
    println!("highest memory: {}", peak_memory());
    Ok(())
}

fn week_ms(sim: &mut Simulation) -> Result<f64, Box<dyn Error>> {
    let began = Instant::now();
    sim.advance_week()?;
    Ok(began.elapsed().as_secs_f64() * 1000.0)
}

/// The most memory the process has held (Linux only).
fn peak_memory() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let peak = status.lines().find_map(|line| line.strip_prefix("VmHWM:"));
    peak.map_or("unknown".into(), |kb| kb.trim().into())
}
