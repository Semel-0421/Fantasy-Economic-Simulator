use fes_core::testing::free_data_dir;
use fes_data::database::GameDatabase;
use fes_data::MapDef;
use fes_golden::record::{record, RecordKind, RecordOptions};
use fes_golden::runs::{run_runs, RunsOptions};
use fes_golden::{no_world, run, Options};
use fes_save::{read_save, RawSection};
use std::path::PathBuf;

const RUN: &str = "Default_Seed2";

/// Fixtures recorded for one test, removed with it.
struct Recorded(PathBuf);

impl Recorded {
    fn empty(test: &str) -> Recorded {
        let dir = std::env::temp_dir().join(format!("fes_golden_{test}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("runs")).unwrap();
        Recorded(dir)
    }

    fn of(test: &str, run: &str, until: Option<i32>) -> Recorded {
        let fixtures = Recorded::empty(test);
        for kind in [RecordKind::Base, RecordKind::Runs] {
            let opts = RecordOptions {
                fixtures: fixtures.0.clone(),
                data: Some(free_data_dir()),
                kind,
                run: Some(run.to_string()),
                until,
            };
            let mut out = String::new();
            assert_eq!(record(&opts, &mut out), 0, "{out}");
        }
        fixtures
    }

    fn options<'a>(&self, run_name: Option<&str>, ported: &'a [&'a str]) -> Options<'a> {
        Options {
            build: no_world,
            ported,
            fixtures: self.0.clone(),
            data: Some(free_data_dir()),
            run: run_name.map(str::to_string),
        }
    }

    fn keys(&self) -> Vec<String> {
        let path = self.0.join("runs").join(RUN).join("start.save");
        let (_, sections) = read_save(&std::fs::read(path).unwrap()).unwrap();
        sections.into_iter().map(|s| s.key).collect()
    }
}

impl Drop for Recorded {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn reports_all_sections_not_ported_and_succeeds() {
    let fixtures = Recorded::of("not_ported", RUN, Some(1));
    let mut out = String::new();
    let code = run(&fixtures.options(None, &[]), &mut out);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(&format!("run {RUN}")), "{out}");
    for key in fixtures.keys() {
        assert!(out.contains(&format!("{key}: not-ported")), "{key}: {out}");
    }
    assert!(out.contains("data hash: match"), "{out}");
    assert!(out.contains("round trip: match"), "{out}");
    assert!(out.contains(" 0 ported, "), "{out}");
    assert!(out.contains(", 0 different"), "{out}");
}

fn fake_world(_: &GameDatabase, _: &MapDef, _: u64) -> Result<Vec<RawSection>, String> {
    Ok(vec![RawSection {
        key: "core.clock".to_string(),
        version: 1,
        bytes: vec![0xAB],
    }])
}

fn failing_world(_: &GameDatabase, _: &MapDef, _: u64) -> Result<Vec<RawSection>, String> {
    Err("boom".to_string())
}

#[test]
fn flags_a_wrong_section() {
    let fixtures = Recorded::of("wrong_section", RUN, Some(1));
    let key = "core.clock";
    let ported = [key];
    let mut opts = fixtures.options(Some(RUN), &ported);
    opts.build = fake_world;
    let mut out = String::new();
    assert_eq!(run(&opts, &mut out), 1, "{out}");
    assert!(
        out.contains(&format!("{key}: ported-different (first differing byte 0)")),
        "{out}"
    );
    assert!(out.contains("1 different"), "{out}");
}

#[test]
fn builder_error_and_missing_key_fail() {
    let ported = ["no.such.key"];
    let fixtures = Recorded::of("builder_error", RUN, Some(1));
    let mut opts = fixtures.options(Some(RUN), &ported);
    opts.build = fake_world;
    let mut out = String::new();
    assert_eq!(run(&opts, &mut out), 1, "{out}");
    assert!(
        out.contains("no.such.key: ported-different (missing from save)"),
        "{out}"
    );
    opts.build = failing_world;
    let mut out = String::new();
    assert_eq!(run(&opts, &mut out), 1, "{out}");
    assert!(out.contains("boom"), "{out}");
}

#[test]
fn unknown_run_and_empty_fixtures_fail() {
    let fixtures = Recorded::of("unknown_run", RUN, Some(1));
    for (name, code) in [(RUN, 0), ("Nope", 1)] {
        let mut out = String::new();
        let options = fixtures.options(Some(name), &[]);
        assert_eq!(run(&options, &mut out), code, "{name}: {out}");
    }
    let fixtures = Recorded::empty("empty_runs");
    let mut out = String::new();
    assert_eq!(run(&fixtures.options(None, &[]), &mut out), 1, "{out}");
    assert!(out.contains("no runs found"), "{out}");
}

#[test]
#[ignore = "long gate: records and replays 260-turn NoBills run twice"]
fn record_then_check_round_trips() {
    let fixtures = Recorded::of("round_trip", "NoBills", None);
    let mut opts = fixtures.options(Some("NoBills"), fes_golden::ported_sections());
    opts.build = fes_sim::build_world;
    let mut out = String::new();
    assert_eq!(run(&opts, &mut out), 0, "{out}");
    let runs = RunsOptions {
        fixtures: fixtures.0.clone(),
        data: Some(free_data_dir()),
        run: Some("NoBills".to_string()),
        until: None,
    };
    let mut out = String::new();
    assert_eq!(run_runs(&runs, &mut out), 0, "{out}");
    assert!(out.contains("final hash match"), "{out}");
}
