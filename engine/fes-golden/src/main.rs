//! `fes-golden check --fixtures <dir> [--run <name>] [--data <dir>]`
//! `fes-golden check --fixtures <dir> --steps [--system <id>] [--data <dir>]`
//! `fes-golden check --fixtures <dir> --runs [--run <name>] [--until <turn>] [--data <dir>]`
//! `fes-golden record --fixtures <dir> [--steps | --runs [--until <turn>] | --all] [--run <name>]`
use fes_golden::record::{record, RecordKind, RecordOptions};
use fes_golden::runs::{run_runs, RunsOptions};
use fes_golden::steps::{run_steps, StepOptions};
use fes_golden::{ported_sections, run, Options};
use std::path::PathBuf;
use std::process::ExitCode;

enum Mode {
    Sections(Options<'static>),
    Steps(StepOptions),
    Runs(RunsOptions),
    Record(RecordOptions),
}

#[derive(Default)]
struct Args {
    fixtures: Option<PathBuf>,
    data: Option<PathBuf>,
    run: Option<String>,
    system: Option<String>,
    until: Option<i32>,
    steps: bool,
    runs: bool,
    all: bool,
}

fn parse_args(mut args: impl Iterator<Item = String>) -> Option<Args> {
    let mut a = Args::default();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--steps" => a.steps = true,
            "--runs" => a.runs = true,
            "--all" => a.all = true,
            "--fixtures" => a.fixtures = Some(PathBuf::from(args.next()?)),
            "--data" => a.data = Some(PathBuf::from(args.next()?)),
            "--run" => a.run = Some(args.next()?),
            "--system" => a.system = Some(args.next()?),
            "--until" => a.until = Some(args.next()?.parse().ok()?),
            _ => return None,
        }
    }
    Some(a)
}

fn check_mode(a: Args) -> Option<Mode> {
    let fixtures = a.fixtures?;
    if a.all {
        return None;
    }
    if a.runs && !a.steps && a.system.is_none() {
        return Some(Mode::Runs(RunsOptions {
            fixtures,
            data: a.data,
            run: a.run,
            until: a.until,
        }));
    }
    if a.runs || a.until.is_some() {
        return None;
    }
    if a.steps {
        return Some(Mode::Steps(StepOptions {
            fixtures,
            data: a.data,
            system: a.system,
        }));
    }
    if a.system.is_some() {
        return None;
    }
    Some(Mode::Sections(Options {
        build: fes_sim::build_world,
        ported: ported_sections(),
        fixtures,
        data: a.data,
        run: a.run,
    }))
}

fn record_mode(a: Args) -> Option<Mode> {
    let kind = match (a.steps, a.runs, a.all) {
        (false, false, false) => RecordKind::Base,
        (true, false, false) => RecordKind::Steps,
        (false, true, false) => RecordKind::Runs,
        (false, false, true) => RecordKind::All,
        _ => return None,
    };
    if a.system.is_some() || (a.until.is_some() && kind != RecordKind::Runs) {
        return None;
    }
    Some(Mode::Record(RecordOptions {
        fixtures: a.fixtures?,
        data: a.data,
        kind,
        run: a.run,
        until: a.until,
    }))
}

fn parse() -> Option<Mode> {
    let mut args = std::env::args().skip(1);
    let command = args.next()?;
    let parsed = parse_args(args)?;
    match command.as_str() {
        "check" => check_mode(parsed),
        "record" => record_mode(parsed),
        _ => None,
    }
}

fn main() -> ExitCode {
    let Some(mode) = parse() else {
        eprintln!(
            "usage: fes-golden check --fixtures <dir> [--run <name>] [--data <dir>]
       fes-golden check --fixtures <dir> --steps [--system <id>] [--data <dir>]
       fes-golden check --fixtures <dir> --runs [--run <name>] [--until <turn>] [--data <dir>]
       fes-golden record --fixtures <dir> [--run <name>] [--data <dir>]
       fes-golden record --fixtures <dir> --steps [--run <name>] [--data <dir>]
       fes-golden record --fixtures <dir> --runs [--run <name>] [--until <turn>] [--data <dir>]
       fes-golden record --fixtures <dir> --all [--data <dir>]"
        );
        return ExitCode::from(2);
    };
    let mut out = String::new();
    let code = match mode {
        Mode::Sections(opts) => run(&opts, &mut out),
        Mode::Steps(opts) => run_steps(&opts, &mut out),
        Mode::Runs(opts) => run_runs(&opts, &mut out),
        Mode::Record(opts) => record(&opts, &mut out),
    };
    print!("{out}");
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
