use fes_data::FileDataSource;
use fes_sim::SimulationBuilder;
use std::path::Path;
use std::time::Instant;

fn main() {
    let root = std::env::args().nth(1).expect("data root");
    println!("dataset,pass,turn,kind,name,ms");
    for dataset in ["free", "fullscale"] {
        for pass in ["normal", "profile"] {
            let source = FileDataSource::new(Path::new(&root).join(dataset));
            let start = Instant::now();
            let builder = SimulationBuilder::from_data(&source, 1).unwrap();
            let loaded = start.elapsed().as_secs_f64() * 1000.;
            let paused = builder.pause_before_prehistory().unwrap();
            let assigned = start.elapsed().as_secs_f64() * 1000.;
            let warmed = paused.warm_up().unwrap();
            let warmed_ms = start.elapsed().as_secs_f64() * 1000.;
            let mut sim = warmed.arrive().unwrap();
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
            for turn in first..first + 52 {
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
                        remaining -= t;
                        println!("{dataset},{pass},{turn},{kind},{id},{t:.6}");
                    }
                    println!("{dataset},{pass},{turn},{kind},outside_timers,{remaining:.6}");
                }
            }
        }
    }
}
