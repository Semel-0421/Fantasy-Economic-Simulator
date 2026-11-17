//! Recording of the kept golden runs: `start.save`, `turn0.json`, `turns.json` and step files.
use crate::load_definitions_with;
use crate::record_data::write_bytes;
use fes_data::database::GameDatabase;
use fes_data::MapDef;
use fes_sim::full_run::{final_sha256_32, section_hash};
use fes_sim::replay::StepFile;
use fes_sim::{Simulation, SimulationBuilder};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::{Path, PathBuf};

/// One kept golden run: what to build and what to record.
pub struct RunSpec {
    pub name: &'static str,
    pub seed: u64,
    /// `config.csv` rows (`key,value`) that replace the shipped ones.
    pub config: &'static [&'static str],
    /// Clock turns (before the turn runs) whose step files are recorded.
    pub step_turns: &'static [i32],
    /// Turns played and recorded in `turns.json`.
    pub turns: i32,
    /// Whether `start.save` and `turn0.json` are kept: the module-level build tests compare a
    /// rebuilt turn-0 world with them, which only the flat start allows.
    pub turn0: bool,
}

/// The kept runs pin the flat start (both living-start switches off): the module-level build tests
/// rebuild a turn-0 world from each run's rows and compare it with `start.save`, which a prehistory
/// would move. The living start is covered by `fullscale/turns.json` (the shipped full-scale
/// config) and by `tests/living_start.rs` (free mode, seeds 1 to 3).
const FLAT: [&str; 2] = ["world.sized_start,0", "world.prehistory_weeks,0"];

/// `Default_Seed1_Living` is the shipped default (living start on, free mode, seed 1): it keeps
/// only `turns.json`, so a change to the shipped start or to the economy in its first five years
/// shows as a diverging turn.
///
/// The kept runs, in the order `engine.yml` checks them.
pub const RUNS: &[RunSpec] = &[
    RunSpec {
        name: "Default_Seed1_ThirtyYears",
        seed: 1,
        config: &FLAT,
        step_turns: &[0, 1, 3, 51, 52, 53, 103, 104],
        turns: 1560,
        turn0: true,
    },
    RunSpec {
        name: "Default_Seed2",
        seed: 2,
        config: &FLAT,
        step_turns: &[],
        turns: 260,
        turn0: true,
    },
    RunSpec {
        name: "Default_Seed3",
        seed: 3,
        config: &FLAT,
        step_turns: &[],
        turns: 260,
        turn0: true,
    },
    RunSpec {
        name: "NoBills",
        seed: 1,
        config: &[
            "world.sized_start,0",
            "world.prehistory_weeks,0",
            "credit.bill_cap_weeks,0",
        ],
        step_turns: &[],
        turns: 260,
        turn0: true,
    },
    RunSpec {
        name: "Default_Seed1_Living",
        seed: 1,
        config: &[],
        step_turns: &[],
        turns: 260,
        turn0: false,
    },
];

/// The runs named by `--run`, or all of them.
pub fn select(run: Option<&str>) -> Result<Vec<&'static RunSpec>, String> {
    match run {
        None => Ok(RUNS.iter().collect()),
        Some(name) => match RUNS.iter().find(|r| r.name == name) {
            Some(spec) => Ok(vec![spec]),
            None => Err(format!("no run named '{name}'")),
        },
    }
}

fn run_dir(fixtures: &Path, spec: &RunSpec) -> PathBuf {
    fixtures.join("runs").join(spec.name)
}

fn definitions(
    spec: &RunSpec,
    fixtures: &Path,
    data: Option<&Path>,
) -> Result<(GameDatabase, MapDef), String> {
    let lines: Vec<String> = spec.config.iter().map(|l| l.to_string()).collect();
    load_definitions_with(&lines, fixtures, data)
}

fn build(spec: &RunSpec, db: &GameDatabase, map: &MapDef) -> Result<Simulation, String> {
    SimulationBuilder::new(db.clone(), map.clone(), spec.seed)
        .with_default_modules()
        .and_then(SimulationBuilder::build)
        .map_err(|e| format!("{}: {e}", spec.name))
}

fn step(sim: &mut Simulation, name: &str) -> Result<(), String> {
    sim.step().map(|_| ()).map_err(|e| format!("{name}: {e}"))
}

/// `"world_hash":"..","sections":{..}` of the current world, hashes as decimal strings.
fn hashes_text(sim: &Simulation) -> String {
    let sections: BTreeMap<String, u64> = sim
        .world()
        .sections()
        .iter()
        .map(|s| (s.key.clone(), section_hash(&s.bytes)))
        .collect();
    let mut out = format!("\"world_hash\":\"{}\",\"sections\":{{", sim.world_hash());
    for (i, (key, hash)) in sections.iter().enumerate() {
        let sep = if i == 0 { "" } else { "," };
        let _ = write!(out, "{sep}\"{key}\":\"{hash}\"");
    }
    out.push('}');
    out
}

/// Writes `start.save` of each selected run; returns the files written.
pub fn record_saves(
    fixtures: &Path,
    data: Option<&Path>,
    run: Option<&str>,
) -> Result<Vec<PathBuf>, String> {
    let mut written = Vec::new();
    for spec in select(run)?.into_iter().filter(|s| s.turn0) {
        let (db, map) = definitions(spec, fixtures, data)?;
        let sim = build(spec, &db, &map)?;
        let path = run_dir(fixtures, spec).join("start.save");
        write_bytes(&path, &sim.save())?;
        written.push(path);
    }
    Ok(written)
}

/// Writes `turn0.json` and `turns.json` of each selected run, playing up to `until` turns.
pub fn record_turns(
    fixtures: &Path,
    data: Option<&Path>,
    run: Option<&str>,
    until: Option<i32>,
) -> Result<Vec<PathBuf>, String> {
    let mut written = Vec::new();
    for spec in select(run)? {
        let (db, map) = definitions(spec, fixtures, data)?;
        let mut sim = build(spec, &db, &map)?;
        let dir = run_dir(fixtures, spec);
        if spec.turn0 {
            let turn0 = format!("{{{}}}\n", hashes_text(&sim));
            write_bytes(&dir.join("turn0.json"), turn0.as_bytes())?;
            written.push(dir.join("turn0.json"));
        }
        let config = spec
            .config
            .iter()
            .map(|l| format!("{l:?}"))
            .collect::<Vec<_>>()
            .join(",");
        let mut text = format!(
            "{{\"name\":\"{}\",\"seed\":\"{}\",\"config\":[{config}],\"turns\":[",
            spec.name, spec.seed
        );
        let last = until.map_or(spec.turns, |u| u.min(spec.turns));
        for turn in 1..=last {
            step(&mut sim, spec.name)?;
            let sep = if turn == 1 { "\n" } else { ",\n" };
            let _ = write!(text, "{sep}{{\"turn\":{turn},{}}}", hashes_text(&sim));
        }
        let _ = writeln!(
            text,
            "\n],\"final_sha256_32\":\"{}\"}}",
            final_sha256_32(&sim)
        );
        write_bytes(&dir.join("turns.json"), text.as_bytes())?;
        written.push(dir.join("turns.json"));
    }
    Ok(written)
}

/// Writes the step files of each selected run that has any.
pub fn record_steps(
    fixtures: &Path,
    data: Option<&Path>,
    run: Option<&str>,
) -> Result<Vec<PathBuf>, String> {
    let mut written = Vec::new();
    for spec in select(run)? {
        if spec.step_turns.is_empty() {
            continue;
        }
        let (db, map) = definitions(spec, fixtures, data)?;
        let mut sim = build(spec, &db, &map)?;
        for &turn in spec.step_turns {
            while sim.turn() < turn {
                step(&mut sim, spec.name)?;
            }
            let file = StepFile::record(&mut sim).map_err(|e| format!("{}: {e}", spec.name))?;
            let path = run_dir(fixtures, spec)
                .join("steps")
                .join(format!("turn_{turn}.bin.gz"));
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            file.write(&path).map_err(|e| e.to_string())?;
            written.push(path);
        }
    }
    Ok(written)
}
