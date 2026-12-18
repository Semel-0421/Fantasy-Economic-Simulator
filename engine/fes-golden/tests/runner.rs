use fes_core::testing::{fixtures_dir, free_data_dir};
use fes_data::database::GameDatabase;
use fes_data::MapDef;
use fes_golden::record::{record, RecordKind, RecordOptions};
use fes_golden::runs::{run_runs, RunsOptions};
use fes_golden::{no_world, run, Options};
use fes_save::{read_save, RawSection};

fn options<'a>(run_name: Option<&str>, ported: &'a [&'a str]) -> Options<'a> {
    Options {
        build: no_world,
        ported,
        fixtures: fixtures_dir(),
        data: None,
        run: run_name.map(str::to_string),
    }
}

fn start_save_keys(run_name: &str) -> Vec<String> {
    let bytes = std::fs::read(
        fixtures_dir()
            .join("runs")
            .join(run_name)
            .join("start.save"),
    )
    .expect("start.save");
    read_save(&bytes)
        .expect("readable")
        .1
        .into_iter()
        .map(|s| s.key)
        .collect()
}

#[test]
fn reports_all_sections_not_ported_and_succeeds() {
    let mut out = String::new();
    let code = run(&options(None, &[]), &mut out);
    assert_eq!(code, 0, "{out}");
    for name in [
        "Default_Seed1_ThirtyYears",
        "Default_Seed2",
        "Default_Seed3",
        "NoBills",
    ] {
        assert!(out.contains(&format!("run {name}")), "{out}");
        for key in start_save_keys(name) {
            assert!(
                out.contains(&format!("{key}: not-ported")),
                "{name}/{key} missing in\n{out}"
            );
        }
    }
    assert!(out.contains("data hash: match"), "{out}");
    assert!(out.contains("round trip: match"), "{out}");
    assert!(out.contains(" 0 ported, "), "{out}");
    assert!(out.contains(", 0 different"), "{out}");
}

fn fake_world(_: &GameDatabase, _: &MapDef, _: u64) -> Result<Vec<RawSection>, String> {
    let key = start_save_keys("Default_Seed2")[0].clone();
    Ok(vec![RawSection {
        key,
        version: 1,
        bytes: vec![0xAB],
    }])
}

fn failing_world(_: &GameDatabase, _: &MapDef, _: u64) -> Result<Vec<RawSection>, String> {
    Err("boom".to_string())
}

#[test]
fn flags_a_wrong_section() {
    let key = start_save_keys("Default_Seed2")[0].clone();
    let ported = [key.as_str()];
    let mut opts = options(Some("Default_Seed2"), &ported);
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
    let mut opts = options(Some("Default_Seed2"), &ported);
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
    let mut out = String::new();
    assert_eq!(run(&options(Some("Nope"), &[]), &mut out), 1, "{out}");
    let dir = std::env::temp_dir().join("fes_golden_empty_runs");
    std::fs::create_dir_all(dir.join("runs")).unwrap();
    let mut opts = options(None, &[]);
    opts.fixtures = dir;
    let mut out = String::new();
    assert_eq!(run(&opts, &mut out), 1, "{out}");
    assert!(out.contains("no runs found"), "{out}");
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn record_kind(dir: &std::path::Path, kind: RecordKind) -> String {
    let opts = RecordOptions {
        fixtures: dir.to_path_buf(),
        data: Some(free_data_dir()),
        kind,
        run: Some("NoBills".to_string()),
        until: None,
    };
    let mut out = String::new();
    assert_eq!(record(&opts, &mut out), 0, "{out}");
    out
}

#[test]
#[ignore = "long gate: records and replays 260-turn NoBills run twice"]
fn record_then_check_round_trips() {
    let dir = std::env::temp_dir().join("fes_golden_round_trip");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&fixtures_dir(), &dir);
    record_kind(&dir, RecordKind::Base);
    record_kind(&dir, RecordKind::Runs);
    let mut opts = options(Some("NoBills"), fes_golden::ported_sections());
    opts.build = fes_sim::build_world;
    opts.fixtures = dir.clone();
    opts.data = Some(free_data_dir());
    let mut out = String::new();
    assert_eq!(run(&opts, &mut out), 0, "{out}");
    let runs = RunsOptions {
        fixtures: dir.clone(),
        data: Some(free_data_dir()),
        run: Some("NoBills".to_string()),
        until: None,
    };
    let mut out = String::new();
    assert_eq!(run_runs(&runs, &mut out), 0, "{out}");
    assert!(out.contains("final hash match"), "{out}");
    let name = "runs/NoBills/turns.json";
    let recorded = std::fs::read(dir.join(name)).unwrap();
    assert_eq!(recorded, std::fs::read(fixtures_dir().join(name)).unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn recorded_step_files_equal_the_committed_ones() {
    let fixtures = fixtures_dir();
    let run_dir = fixtures.join("runs/Default_Seed1_ThirtyYears");
    let (db, map) =
        fes_golden::load_definitions(&run_dir, &fixtures, Some(&free_data_dir())).unwrap();
    let mut sim = fes_sim::SimulationBuilder::new(db, map, 1)
        .with_default_modules()
        .and_then(fes_sim::SimulationBuilder::build)
        .unwrap();
    for turn in [0, 1] {
        while sim.turn() < turn {
            sim.step().unwrap();
        }
        let recorded = fes_sim::replay::StepFile::record(&mut sim).unwrap();
        let path = run_dir.join(format!("steps/turn_{turn}.bin.gz"));
        let committed = fes_sim::replay::StepFile::read(&path).unwrap();
        assert_eq!(recorded.encode(), committed.encode(), "turn {turn}");
    }
}
