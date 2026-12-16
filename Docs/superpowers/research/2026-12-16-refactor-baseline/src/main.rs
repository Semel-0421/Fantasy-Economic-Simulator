//! Turn timing baseline. Usage:
//! `fes-refactor-baseline <data root> [--dataset free|fullscale|s1|all] [--seed N] [--weeks N]
//! [--pass normal|profile|all] [--startup-limit N] [--digest PATH] [--invariants]` (defaults:
//! all = free and fullscale, 1, 52, all). `s1` is scenario `s1_first_venture` on the full-scale
//! data with its own seed (11): its 53 start-up weeks (prehistory and warm-up) are the measured
//! weeks, with no play weeks.
//! `--startup-limit N` stops after N start-up weeks (smoke runs only).
//! Rows are described in `src/lib.rs`. With the default feature `probe` the profile pass also
//! prints the engine's probe rows and counters; build with `--no-default-features` for a normal
//! pass without the probe compiled in.
//! `--digest PATH` writes the per-turn state digest (`src/digest.rs`) of one dataset and one pass
//! to PATH; `--invariants` checks `src/invariants.rs` after the opening and every week and fails
//! at the first violation. Timing rows still go to standard output.
use fes_data::FileDataSource;
use fes_refactor_baseline::{Digest, Invariants, Pass, Profiler, Run, HEADER};
use fes_sim::scenario::ScenarioDef;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Instant;

const S1: &str = "s1_first_venture";

struct Args {
    root: String,
    datasets: Vec<String>,
    passes: Vec<Pass>,
    seed: u64,
    weeks: Option<i32>,
    startup_limit: Option<i32>,
    digest: Option<String>,
    invariants: bool,
}

fn parse() -> Args {
    let mut it = std::env::args().skip(1);
    let mut args = Args {
        root: it.next().expect("data root"),
        datasets: vec!["free".into(), "fullscale".into()],
        passes: vec![Pass::Normal, Pass::Profile],
        seed: 1,
        weeks: None,
        startup_limit: None,
        digest: None,
        invariants: false,
    };
    while let Some(flag) = it.next() {
        if flag == "--invariants" {
            args.invariants = true;
            continue;
        }
        let value = it.next().unwrap_or_else(|| panic!("{flag} needs a value"));
        match flag.as_str() {
            "--dataset" if value != "all" => args.datasets = vec![value],
            "--dataset" => {}
            "--seed" => args.seed = value.parse().expect("--seed N"),
            "--weeks" => args.weeks = Some(value.parse().expect("--weeks N")),
            "--startup-limit" => args.startup_limit = Some(value.parse().expect("N")),
            "--digest" => args.digest = Some(value),
            "--pass" => {
                args.passes = match value.as_str() {
                    "normal" => vec![Pass::Normal],
                    "profile" => vec![Pass::Profile],
                    "all" => vec![Pass::Normal, Pass::Profile],
                    other => panic!("unknown pass {other}"),
                }
            }
            other => panic!("unknown flag {other}"),
        }
    }
    args
}

fn now() -> f64 {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.
}

fn main() {
    let args = parse();
    assert!(
        args.digest.is_none() || (args.datasets.len() == 1 && args.passes.len() == 1),
        "--digest needs one --dataset and one --pass"
    );
    let mut digest_out = args.digest.as_ref().map(|path| {
        let mut file = BufWriter::new(std::fs::File::create(path).expect("digest file"));
        writeln!(file, "{}", Digest::HEADER).expect("digest file");
        file
    });
    println!("{HEADER}");
    let root = Path::new(&args.root);
    for dataset in &args.datasets {
        let scenario = (dataset == "s1").then(|| {
            let text = std::fs::read_to_string(root.join("scenarios").join(format!("{S1}.ron")));
            ScenarioDef::parse(&text.expect("scenario file")).expect("scenario")
        });
        let data = if scenario.is_some() {
            "fullscale"
        } else {
            dataset
        };
        let source = FileDataSource::new(root.join(data));
        let run = Run {
            dataset,
            source: &source,
            seed: scenario.as_ref().map_or(args.seed, |def| def.seed),
            weeks: args
                .weeks
                .unwrap_or(if scenario.is_some() { 0 } else { 52 }),
            scenario,
            startup_limit: args.startup_limit,
        };
        for &pass in &args.passes {
            let mut out = |line: &str| println!("{line}");
            let mut profiler = Profiler::new(&run, pass, now, &mut out);
            let mut digest = digest_out
                .as_mut()
                .map(|file| Digest::new(dataset, file as &mut dyn Write));
            if let Some(digest) = digest.as_mut() {
                profiler = profiler.observe(digest);
            }
            let mut invariants = Invariants::default();
            if args.invariants {
                profiler = profiler.observe(&mut invariants);
            }
            profiler.run().unwrap();
            if args.invariants {
                eprintln!("{dataset} {}: invariants hold", pass.name());
            }
        }
    }
}
