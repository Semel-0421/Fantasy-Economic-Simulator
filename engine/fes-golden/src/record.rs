//! `record` mode: writes the fixtures `check` reads, from the Rust engine.
use crate::record_data::{record_build, record_data, record_fullscale};
use crate::record_runs::{record_saves, record_steps, record_turns};
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// What one `record` call writes (the same split as the `check` modes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordKind {
    /// `data/*.json`, `build/*.json` and each run's `start.save`.
    Base,
    /// The step files of the runs that have any.
    Steps,
    /// Each run's `turn0.json` and `turns.json`.
    Runs,
    /// Everything, including `fullscale/turns.json`, for every kept run.
    All,
}

pub struct RecordOptions {
    pub fixtures: PathBuf,
    pub data: Option<PathBuf>,
    pub kind: RecordKind,
    pub run: Option<String>,
    pub until: Option<i32>,
}

fn base(opts: &RecordOptions, run: Option<&str>) -> Result<Vec<PathBuf>, String> {
    let data = opts.data.as_deref();
    let mut files = record_data(&opts.fixtures, data)?;
    files.extend(record_build(&opts.fixtures, data)?);
    files.extend(record_saves(&opts.fixtures, data, run)?);
    Ok(files)
}

fn record_files(opts: &RecordOptions) -> Result<Vec<PathBuf>, String> {
    let data = opts.data.as_deref();
    let run = opts.run.as_deref();
    match opts.kind {
        RecordKind::Base => base(opts, run),
        RecordKind::Steps => record_steps(&opts.fixtures, data, run),
        RecordKind::Runs => record_turns(&opts.fixtures, data, run, opts.until),
        RecordKind::All => {
            let mut files = base(opts, None)?;
            files.extend(record_steps(&opts.fixtures, data, None)?);
            files.extend(record_turns(&opts.fixtures, data, None, None)?);
            files.push(record_fullscale(&opts.fixtures)?);
            Ok(files)
        }
    }
}

fn shown(path: &Path, fixtures: &Path) -> String {
    path.strip_prefix(fixtures)
        .unwrap_or(path)
        .display()
        .to_string()
}

/// Records the selected fixtures, appending the written files to `out`; returns the exit code.
pub fn record(opts: &RecordOptions, out: &mut String) -> i32 {
    match record_files(opts) {
        Ok(files) => {
            for file in &files {
                let _ = writeln!(out, "wrote {}", shown(file, &opts.fixtures));
            }
            0
        }
        Err(e) => {
            let _ = writeln!(out, "error: {e}");
            1
        }
    }
}
