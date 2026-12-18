//! Turn timing baseline. Usage:
//! `fes-refactor-baseline <data root> [--dataset free|fullscale|s1|all] [--seed N] [--weeks N]
//! [--pass normal|profile|all] [--startup-limit N] [--digest PATH] [--invariants] [--keep-going]
//! [--section-digest PATH] [--dump-sections TURN DIR] [--save-check auto|T1,T2,..]
//! [--save-check-weeks N]` (defaults:
//! all = free and fullscale, 1, 52, all). `s1` is scenario `s1_first_venture` on the full-scale
//! data with its own seed (11): its 53 start-up weeks (prehistory and warm-up) are the measured
//! weeks, with no play weeks.
//! `--startup-limit N` stops after N start-up weeks (smoke runs only).
//! Rows are described in `src/lib.rs`. With the default feature `probe` the profile pass also
//! prints the engine's probe rows and counters; build with `--no-default-features` for a normal
//! pass without the probe compiled in.
//! `--digest PATH` writes the per-turn state digest (`src/digest.rs`) of one dataset and one pass
//! to PATH; `--invariants` checks `src/invariants.rs` after the opening and every week and fails
//! at the first violation (`--keep-going`: reports every violation on standard error, goes on and
//! exits 1 at the end). Timing rows still go to standard output.
//! `--section-digest PATH` writes one hash per save section per turn (`src/section_digest.rs`);
//! `--dump-sections TURN DIR` writes the raw section bytes after the week that ran TURN (-1: the
//! opening) into DIR. `--save-check` saves at the given play turns (`auto`: the first turn after a
//! quarter close and the first mid-quarter turn), loads each save into a fresh simulation and
//! continues it next to the run for `--save-check-weeks` weeks (default: to the end), failing at
//! the first difference (`src/save_check.rs`); normal pass only.
use fes_data::FileDataSource;
use fes_refactor_baseline::{
    Digest, Invariants, Pass, Profiler, Run, SaveCheck, SaveTurns, SectionDigest, SectionDump,
    HEADER,
};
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
    keep_going: bool,
    section_digest: Option<String>,
    dump_sections: Option<(i32, String)>,
    save_check: Option<SaveTurns>,
    save_check_weeks: Option<i32>,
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
        keep_going: false,
        section_digest: None,
        dump_sections: None,
        save_check: None,
        save_check_weeks: None,
    };
    while let Some(flag) = it.next() {
        if flag == "--invariants" {
            args.invariants = true;
            continue;
        }
        if flag == "--keep-going" {
            args.keep_going = true;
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
            "--section-digest" => args.section_digest = Some(value),
            "--dump-sections" => {
                let dir = it.next().expect("--dump-sections TURN DIR");
                args.dump_sections = Some((value.parse().expect("--dump-sections TURN DIR"), dir));
            }
            "--save-check" if value == "auto" => args.save_check = Some(SaveTurns::Auto),
            "--save-check" => {
                let turns = value
                    .split(',')
                    .map(|t| t.parse().expect("--save-check T1,T2"));
                args.save_check = Some(SaveTurns::At(turns.collect()));
            }
            "--save-check-weeks" => args.save_check_weeks = Some(value.parse().expect("N")),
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

fn csv(path: &str, header: &str) -> BufWriter<std::fs::File> {
    let mut file = BufWriter::new(std::fs::File::create(path).expect("digest file"));
    writeln!(file, "{header}").expect("digest file");
    file
}

fn main() {
    let args = parse();
    let single = args.datasets.len() == 1 && args.passes.len() == 1;
    let per_run = args.digest.is_some()
        || args.section_digest.is_some()
        || args.dump_sections.is_some()
        || args.save_check.is_some();
    assert!(
        !per_run || single,
        "--digest, --section-digest, --dump-sections and --save-check need one --dataset and one --pass"
    );
    assert!(
        args.save_check.is_none() || args.passes == [Pass::Normal],
        "--save-check needs --pass normal"
    );
    let mut digest_out = args.digest.as_ref().map(|path| csv(path, Digest::HEADER));
    let mut section_out = args
        .section_digest
        .as_ref()
        .map(|path| csv(path, SectionDigest::HEADER));
    let mut failed = false;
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
            let mut sections = section_out
                .as_mut()
                .map(|file| SectionDigest::new(dataset, file as &mut dyn Write));
            if let Some(sections) = sections.as_mut() {
                profiler = profiler.observe(sections);
            }
            let mut dump = args.dump_sections.as_ref().map(|(turn, dir)| SectionDump {
                turn: *turn,
                dir: dir.into(),
            });
            if let Some(dump) = dump.as_mut() {
                profiler = profiler.observe(dump);
            }
            let mut invariants = if args.keep_going {
                Invariants::keep_going()
            } else {
                Invariants::default()
            };
            if args.invariants {
                profiler = profiler.observe(&mut invariants);
            }
            let mut save_check = args
                .save_check
                .clone()
                .map(|turns| SaveCheck::new(&source, turns, args.save_check_weeks));
            if let Some(check) = save_check.as_mut() {
                profiler = profiler.observe(check);
            }
            profiler.run().unwrap();
            drop(profiler);
            if args.invariants && invariants.violations() == 0 {
                eprintln!("{dataset} {}: invariants hold", pass.name());
            } else if args.invariants {
                failed = true;
                let n = invariants.violations();
                eprintln!("{dataset} {}: {n} invariant violations", pass.name());
            }
            if let Some(check) = &save_check {
                for line in check.summary() {
                    eprintln!("{dataset} {}: save check: {line}", pass.name());
                }
                failed |= !check.complete();
            }
        }
    }
    if failed {
        std::process::exit(1);
    }
}
