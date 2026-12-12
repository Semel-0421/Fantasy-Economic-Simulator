use std::{ffi::OsString, path::PathBuf, process::ExitCode};

use fes_forecast::report::{check, CheckOptions};

const USAGE: &str = "usage: fes-forecast check --data <dir> [--era <1-4>] [--csv <file>]";

fn parse(mut args: impl Iterator<Item = OsString>) -> Option<CheckOptions> {
    if args.next()? != "check" {
        return None;
    }
    let mut data = None;
    let mut era = None;
    let mut csv = None;
    while let Some(arg) = args.next() {
        let value = args.next()?;
        if value.is_empty() || value.to_string_lossy().starts_with("--") {
            return None;
        }
        match arg.to_str()? {
            "--data" if data.is_none() => data = Some(PathBuf::from(value)),
            "--era" if era.is_none() => era = Some(value.to_str()?.parse().ok()?),
            "--csv" if csv.is_none() => csv = Some(PathBuf::from(value)),
            _ => return None,
        }
    }
    Some(CheckOptions {
        data: data?,
        era,
        csv,
    })
}

fn main() -> ExitCode {
    let Some(options) = parse(std::env::args_os().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match check(&options) {
        Ok(out) => {
            print!("{}", out.text);
            ExitCode::from(u8::from(!out.viable))
        }
        Err(err) => {
            eprintln!("{err}");
            ExitCode::from(2)
        }
    }
}
