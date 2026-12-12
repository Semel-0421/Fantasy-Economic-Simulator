use std::{ffi::OsString, path::PathBuf, process::ExitCode};

use fes_forecast::report::{check, compare_command, CheckOptions, CompareOptions};

const USAGE: &str = "usage: fes-forecast check --data <dir> [--era <1-4>] [--csv <file>]
       fes-forecast compare --data <dir> --actuals <file> [--era <1-4>] [--csv <file>]";

enum Mode {
    Check(CheckOptions),
    Compare(CompareOptions),
}

fn parse(mut args: impl Iterator<Item = OsString>) -> Option<Mode> {
    let command = args.next()?;
    let mut data = None;
    let mut actuals = None;
    let mut era = None;
    let mut csv = None;
    while let Some(arg) = args.next() {
        let value = args.next()?;
        if value.is_empty() || value.to_string_lossy().starts_with("--") {
            return None;
        }
        match arg.to_str()? {
            "--data" if data.is_none() => data = Some(PathBuf::from(value)),
            "--actuals" if actuals.is_none() => actuals = Some(PathBuf::from(value)),
            "--era" if era.is_none() => era = Some(value.to_str()?.parse().ok()?),
            "--csv" if csv.is_none() => csv = Some(PathBuf::from(value)),
            _ => return None,
        }
    }
    let data = data?;
    match command.to_str()? {
        "check" if actuals.is_none() => Some(Mode::Check(CheckOptions { data, era, csv })),
        "compare" => Some(Mode::Compare(CompareOptions {
            data,
            actuals: actuals?,
            era,
            csv,
        })),
        _ => None,
    }
}

fn main() -> ExitCode {
    let Some(mode) = parse(std::env::args_os().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let outcome = match mode {
        Mode::Check(options) => check(&options).map(|out| (out.text, u8::from(!out.viable))),
        Mode::Compare(options) => compare_command(&options).map(|out| (out.text, 0)),
    };
    match outcome {
        Ok((text, code)) => {
            print!("{text}");
            ExitCode::from(code)
        }
        Err(err) => {
            eprintln!("{err}");
            ExitCode::from(2)
        }
    }
}
