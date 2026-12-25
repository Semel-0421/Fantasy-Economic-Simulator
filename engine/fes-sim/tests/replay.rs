use fes_core::testing::flat_free_data_dir as free_data_dir;
use fes_data::database::GameDatabase;
use fes_data::{FileDataSource, MapDef};
use fes_save::{read_save, write_save, RawSection};
use fes_sim::agents::lod_system::evaluate_lod;
use fes_sim::agents::LodState;
use fes_sim::economy::modifier_fold::rebuild_flows;
use fes_sim::economy::MarketFlows;
use fes_sim::replay::{StepFile, StepResult};
use fes_sim::{SimClock, SimContext, SimError, SimPhase, Simulation, SimulationBuilder, System};

fn definitions() -> (GameDatabase, MapDef) {
    let dir = free_data_dir();
    let source = FileDataSource::new(dir);
    (
        GameDatabase::load(&source).expect("database"),
        MapDef::load(&source).expect("map"),
    )
}

/// The seed-1 world at the start of turn `turn`.
fn world_at(turn: i32) -> Simulation {
    let (db, map) = definitions();
    let mut sim = SimulationBuilder::new(db, map, 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    while sim.turn() < turn {
        sim.step().unwrap();
    }
    sim
}

/// Turn `turn` of the seed-1 world, recorded by this build.
fn recorded_step(turn: i32) -> StepFile {
    StepFile::record(&mut world_at(turn)).unwrap()
}

/// The opening, every registered system, nine phase dispatches and the clock, whose hash is the
/// world's at the next turn.
#[test]
fn a_recorded_step_holds_the_whole_turn() {
    let step = recorded_step(1);
    let mut sim = world_at(1);
    assert_eq!(step.turn, 1);
    assert!(!step.save.is_empty());
    let labels: Vec<&str> = step.records.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels.first(), Some(&"opening"));
    assert_eq!(labels.last(), Some(&"clock"));
    let of = |kind: &str| -> Vec<&str> {
        let labels = labels.iter();
        labels.filter_map(|l| l.strip_prefix(kind)).collect()
    };
    let (mut ran, infos) = (of("system:"), sim.system_infos());
    let mut registered: Vec<&str> = infos.iter().map(|info| info.0).collect();
    ran.sort_unstable();
    registered.sort_unstable();
    assert_eq!(ran, registered);
    assert_eq!(of("dispatch:").len(), 9);
    assert_eq!(labels.len(), registered.len() + 9 + 2);
    let clock = step.records.last().unwrap();
    assert!(clock.sections.iter().any(|s| s.key == "core.clock"));
    sim.step().unwrap();
    assert_eq!(clock.world_hash, sim.world_hash());
}

#[test]
fn replay_ignores_statistics_snapshot_in_the_start_save() {
    let (db, map) = definitions();
    let mut sim = SimulationBuilder::new(db.clone(), map.clone(), 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let step = StepFile::record(&mut sim).unwrap();
    let (_, sections) = read_save(&step.save).unwrap();
    assert!(sections.iter().any(|s| s.key == "stats.history"));
    assert!(step
        .records
        .iter()
        .all(|record| record.sections.iter().all(|s| s.key != "stats.history")));
    let report = fes_sim::replay::replay_turn(&step, &db, &map, &[]).unwrap();
    assert_eq!(report.first_difference(), None);
}

#[test]
fn statistics_match_after_resuming_an_active_quarter() {
    let (db, map) = definitions();
    let mut continuous = SimulationBuilder::new(db.clone(), map.clone(), 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    for _ in 0..7 {
        continuous.step().unwrap();
    }
    assert!(!continuous.world().journal.records().is_empty());
    let save = continuous.save();
    let mut resumed = Simulation::load(db, map, &save).unwrap();
    assert_eq!(resumed.save(), save);

    for _ in 7..13 {
        continuous.step().unwrap();
        resumed.step().unwrap();
    }
    let stats = &continuous.world().stats_history;
    assert_eq!(stats.quarters.back().unwrap().quarter, 1);
    assert_eq!(&resumed.world().stats_history, stats);
    assert_eq!(resumed.world_hash(), continuous.world_hash());
    assert!(resumed.world().journal.records().is_empty());
}

#[test]
fn load_requires_exactly_one_statistics_section() {
    let (db, map) = definitions();
    let sim = SimulationBuilder::new(db.clone(), map.clone(), 1)
        .with_default_modules()
        .unwrap()
        .build()
        .unwrap();
    let (header, mut sections) = read_save(&sim.save()).unwrap();
    let stats_at = sections
        .iter()
        .position(|s| s.key == "stats.history")
        .expect("statistics section");
    let stats = sections.remove(stats_at);
    let missing = write_save(&header, &sections);
    assert!(matches!(
        Simulation::load(db.clone(), map.clone(), &missing),
        Err(SimError::MissingSection(key)) if key == stats.key
    ));

    sections.insert(0, stats.clone());
    let reordered = write_save(&header, &sections);
    assert!(Simulation::load(db.clone(), map.clone(), &reordered).is_ok());

    sections.push(stats.clone());
    let duplicate = write_save(&header, &sections);
    assert!(matches!(
        Simulation::load(db, map, &duplicate),
        Err(SimError::DuplicateKey(key)) if key == stats.key
    ));
}

#[test]
fn replay_accepts_a_legacy_step_without_an_opening_record() {
    let (db, map) = definitions();
    // A legacy (FESSTEP1) step has no opening record and no observations. It is built from the
    // current recording, so new save sections do not leave it behind.
    let mut step = recorded_step(1);
    assert_eq!(step.turn, 1);

    let opening = step.records.remove(0);
    assert_eq!(opening.label, "opening");
    // The clock's bank accounting reads the journal entries the observations carry, which a
    // stripped current recording no longer has; a true legacy recording never needed them.
    assert_eq!(step.records.pop().unwrap().label, "clock");

    for record in &mut step.records {
        record.observations = None;
    }
    let bytes = step.encode();
    assert!(bytes.starts_with(b"FESSTEP1"));
    let legacy = StepFile::parse(&bytes).unwrap();
    assert!(legacy.records[0].label.starts_with("system:"));
    let report = fes_sim::replay::replay_turn(&legacy, &db, &map, &["core.commands"]).unwrap();
    assert_eq!(report.first_difference(), None);
}

#[test]
fn quarter_close_replays_with_mixed_and_all_rust_systems() {
    let (db, map) = definitions();
    let step = recorded_step(51);
    let all: Vec<&str> = step
        .records
        .iter()
        .filter_map(|record| record.label.strip_prefix("system:"))
        .collect();
    let mixed = [
        "core.commands",
        "agents.lod",
        "economy.world_events",
        "economy.modifier_fold",
        "agents.production",
        "economy.pricing",
        "agents.household_spending",
    ];
    for ported in [&mixed[..], &all[..]] {
        let report = fes_sim::replay::replay_turn(&step, &db, &map, ported).unwrap();
        assert_eq!(report.timings.len(), ported.len());
        assert_eq!(report.first_difference(), None);
    }
}

#[test]
fn replay_rejects_tampered_observations_of_a_skipped_system() {
    let (db, map) = definitions();
    let mut step = recorded_step(1);
    let record = step
        .records
        .iter_mut()
        .find(|record| {
            record.label.starts_with("system:")
                && record
                    .observations
                    .as_ref()
                    .is_some_and(|bytes| bytes.len() > 36)
        })
        .expect("system with journal evidence");
    let label = record.label.clone();
    *record.observations.as_mut().unwrap().last_mut().unwrap() ^= 1;
    let step = StepFile::parse(&step.encode()).unwrap();
    assert!(matches!(
        fes_sim::replay::replay_turn(&step, &db, &map, &[]),
        Err(SimError::Invalid(msg)) if msg == format!("{label}: replay observation checksum differs")
    ));
}

struct Wrong;

impl System for Wrong {
    fn id(&self) -> &'static str {
        "core.commands"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Commands
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        ctx.world.get_mut::<SimClock>().seed ^= 1;
        Ok(())
    }
}

#[test]
fn a_wrong_fake_system_is_reported_with_offset() {
    let (db, map) = definitions();
    let step = recorded_step(1);
    let report = fes_sim::replay::replay_turn_with(&step, &db, &map, &["core.commands"], |b| {
        b.replace_system(Box::new(Wrong))
    })
    .expect("replay");
    match report.first_difference() {
        Some(StepResult::Different { label, key, offset }) => {
            assert_eq!(label, "system:core.commands");
            assert_eq!(key, "core.clock");
            assert_eq!(*offset, 4);
        }
        other => panic!("expected a difference, got {other:?}"),
    }
}

/// A fold that leaves one multiplier off by one raw unit; correct on load.
struct WrongFold;

impl System for WrongFold {
    fn id(&self) -> &'static str {
        "economy.modifier_fold"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Environment
    }
    fn order(&self) -> i32 {
        fes_sim::sim_order::LATE
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        rebuild_flows(ctx);
        ctx.services.get_mut::<MarketFlows>().multipliers[3] ^= 1;
        Ok(())
    }
    fn on_loaded(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        rebuild_flows(ctx);
        Ok(())
    }
}

/// A lod system that flips one node's detail; correct on load.
struct WrongLod;

impl System for WrongLod {
    fn id(&self) -> &'static str {
        "agents.lod"
    }
    fn phase(&self) -> SimPhase {
        SimPhase::Lod
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        evaluate_lod(ctx);
        ctx.services.get_mut::<LodState>().detail[5] ^= 1;
        Ok(())
    }
    fn on_loaded(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        evaluate_lod(ctx);
        Ok(())
    }
}

fn first_difference_with(system: Box<dyn System>, ported: &[&str]) -> Option<StepResult> {
    let (db, map) = definitions();
    let step = recorded_step(1);
    let report =
        fes_sim::replay::replay_turn_with(&step, &db, &map, ported, |b| b.replace_system(system))
            .expect("replay");
    report.first_difference().cloned()
}

#[test]
fn a_wrong_service_is_reported_against_its_rebuild() {
    let wrong = |label: &str, key: &str, offset: usize| StepResult::Different {
        label: label.to_string(),
        key: key.to_string(),
        offset,
    };
    assert_eq!(
        first_difference_with(Box::new(WrongFold), &["economy.modifier_fold"]),
        Some(wrong(
            "system:economy.modifier_fold",
            "service:MarketFlows.multipliers",
            3
        ))
    );
    assert_eq!(
        first_difference_with(Box::new(WrongLod), &["agents.lod"]),
        Some(wrong("system:agents.lod", "service:LodState.detail", 5))
    );
}

#[test]
fn a_recorded_section_rust_lacks_is_reported() {
    let (db, map) = definitions();
    let mut step = recorded_step(1);
    let record = step
        .records
        .iter_mut()
        .find(|r| r.label.starts_with("dispatch:"))
        .unwrap();
    record.sections.push(RawSection {
        key: "zz.only_in_the_record".to_string(),
        version: 1,
        bytes: vec![1, 2, 3],
    });
    let label = record.label.clone();
    let report = fes_sim::replay::replay_turn(&step, &db, &map, &[]).expect("replay");
    assert_eq!(
        report.first_difference(),
        Some(&StepResult::Different {
            label,
            key: "zz.only_in_the_record".to_string(),
            offset: 0
        })
    );
}
