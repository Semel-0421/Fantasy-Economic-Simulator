//! Step-replay harness (behind the `testing` feature): replays one recorded turn
//! (`steps/turn_<t>.bin.gz`) record by record, running ported Rust systems against the recorded
//! state and applying the recorded changes for everything not yet ported.
use crate::error::SimError;
use crate::replay_services::{service_checks, ServiceTracker};
use crate::simulation::Simulation;
use crate::SimulationBuilder;
use fes_core::io::{DotNetReader, DotNetWriter};
use fes_data::database::GameDatabase;
use fes_data::MapDef;
use fes_save::{read_save_borrowed, RawSection, STATISTICS_SECTION_KEY};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

mod observations;

const LEGACY_MAGIC: &[u8; 8] = b"FESSTEP1";
const MAGIC: &[u8; 8] = b"FESSTEP2";

/// One recorded step: the label, the world hash after it and the sections whose bytes changed.
#[derive(Clone, Debug)]
pub struct StepRecord {
    pub label: String,
    pub world_hash: u64,
    pub sections: Vec<RawSection>,
    /// Checksummed current-week journal and capitalization evidence outside the world sections.
    pub observations: Option<Vec<u8>>,
}

impl StepRecord {
    fn world_sections(&self) -> impl Iterator<Item = &RawSection> {
        self.sections
            .iter()
            .filter(|s| s.key != STATISTICS_SECTION_KEY)
    }
}

/// A recorded turn: the save before it and every step's effect.
#[derive(Clone, Debug)]
pub struct StepFile {
    pub turn: i32,
    pub save: Vec<u8>,
    pub records: Vec<StepRecord>,
}

fn invalid(msg: impl Into<String>) -> SimError {
    SimError::Invalid(msg.into())
}

impl StepFile {
    pub fn read(path: &Path) -> Result<StepFile, SimError> {
        let file =
            std::fs::File::open(path).map_err(|e| invalid(format!("{}: {e}", path.display())))?;
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(file)
            .read_to_end(&mut bytes)
            .map_err(|e| invalid(format!("{}: {e}", path.display())))?;
        Self::parse(&bytes)
    }

    pub fn parse(bytes: &[u8]) -> Result<StepFile, SimError> {
        let mut r = DotNetReader::new(bytes);
        let observing = match r.read_bytes(MAGIC.len())? {
            x if x == MAGIC => true,
            x if x == LEGACY_MAGIC => false,
            _ => return Err(invalid("not a step file (bad magic)")),
        };
        let turn = r.read_i32()?;
        let save_len = len(r.read_i32()?)?;
        let save = r.read_bytes(save_len)?.to_vec();
        let count = len(r.read_i32()?)?;
        let mut records = Vec::new();
        for _ in 0..count {
            records.push(read_record(&mut r, observing)?);
        }
        if r.remaining() != 0 {
            return Err(invalid(format!("{} trailing bytes", r.remaining())));
        }
        Ok(StepFile {
            turn,
            save,
            records,
        })
    }
}

impl StepFile {
    /// The file bytes before compression: the layout `parse` reads.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = DotNetWriter::new(Vec::new());
        let observing = self
            .records
            .iter()
            .any(|record| record.observations.is_some());
        let _ = w.write_bytes(if observing { MAGIC } else { LEGACY_MAGIC });
        let _ = w.write_i32(self.turn);
        let _ = w.write_i32(self.save.len() as i32);
        let _ = w.write_bytes(&self.save);
        let _ = w.write_i32(self.records.len() as i32);
        for record in &self.records {
            let _ = w.write_string(&record.label);
            let _ = w.write_u64(record.world_hash);
            let _ = w.write_i32(record.sections.len() as i32);
            for s in &record.sections {
                let _ = w.write_string(&s.key);
                let _ = w.write_i32(s.version);
                let _ = w.write_i32(s.bytes.len() as i32);
                let _ = w.write_bytes(&s.bytes);
            }
            if observing {
                let observations = record.observations.as_deref().unwrap_or_default();
                let _ = w.write_i32(observations.len() as i32);
                let _ = w.write_bytes(observations);
            }
        }
        w.into_inner()
    }

    /// Writes the gzip of `encode` to `path` (the counterpart of `read`).
    pub fn write(&self, path: &Path) -> Result<(), SimError> {
        let fail = |e: std::io::Error| invalid(format!("{}: {e}", path.display()));
        let file = std::fs::File::create(path).map_err(fail)?;
        let mut gz = flate2::write::GzEncoder::new(file, flate2::Compression::default());
        gz.write_all(&self.encode()).map_err(fail)?;
        gz.finish().map_err(fail)?;
        Ok(())
    }

    /// Runs one turn of `sim` step by step and records each step: the save before the turn, then
    /// at the opening, per system, at phase dispatch and at the clock advance, the world hash
    /// and the sections whose bytes changed.
    pub fn record(sim: &mut Simulation) -> Result<StepFile, SimError> {
        let turn = sim.turn();
        let save = sim.save();
        let mut known: BTreeMap<String, RawSection> = sim
            .ctx
            .world
            .sections()
            .into_iter()
            .map(|s| (s.key.clone(), s))
            .collect();
        let mut records = Vec::new();
        let mut evidence = observations::Cursor::new(&sim.ctx.world);
        sim.pipeline
            .advance_observed(&mut sim.ctx, &mut |label, ctx| {
                // The clock consumes these inputs and may archive the live journal.
                let observations = (label != "clock").then(|| {
                    let captured = evidence.capture(&ctx.world);
                    evidence = observations::Cursor::new(&ctx.world);
                    observations::encode(label, captured)
                });
                records.push(StepRecord {
                    label: label.to_string(),
                    world_hash: ctx.world.hash(),
                    sections: take_changed(&mut known, ctx.world.sections()),
                    observations,
                });
                Ok(())
            })?;
        Ok(StepFile {
            turn,
            save,
            records,
        })
    }
}

/// The sections whose bytes differ from `known`, which is updated to match.
fn take_changed(known: &mut BTreeMap<String, RawSection>, now: Vec<RawSection>) -> Vec<RawSection> {
    let mut changed = Vec::new();
    for s in now {
        let same = known.get(&s.key).is_some_and(|k| k.bytes == s.bytes);
        if !same {
            known.insert(s.key.clone(), s.clone());
            changed.push(s);
        }
    }
    changed
}

fn len(n: i32) -> Result<usize, SimError> {
    usize::try_from(n).map_err(|_| invalid("negative length in step file"))
}

fn read_record(r: &mut DotNetReader, observing: bool) -> Result<StepRecord, SimError> {
    let label = r.read_string()?;
    let world_hash = r.read_u64()?;
    let n = len(r.read_i32()?)?;
    let mut sections = Vec::new();
    for _ in 0..n {
        let key = r.read_string()?;
        let version = r.read_i32()?;
        let size = len(r.read_i32()?)?;
        sections.push(RawSection {
            key,
            version,
            bytes: r.read_bytes(size)?.to_vec(),
        });
    }
    let observations = if observing {
        let size = len(r.read_i32()?)?;
        match (label.as_str(), size) {
            ("clock", 0) => None,
            ("clock", _) => return Err(invalid("clock cannot carry replay observations")),
            (_, 0) => return Err(invalid(format!("{label}: missing replay observations"))),
            (_, _) => Some(r.read_bytes(size)?.to_vec()),
        }
    } else {
        None
    };
    Ok(StepRecord {
        label,
        world_hash,
        sections,
        observations,
    })
}

/// What one record's replay found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepResult {
    /// The recorded changes were applied without running Rust code.
    Applied { label: String },
    /// Rust ran and every section equals the recorded state.
    Equal { label: String },
    /// Rust ran and `key` differs from the recorded state, first at byte `offset`. For a service
    /// (`key` starting `service:`), the live service differs from its rebuild from the recorded state
    /// at element `offset`; for a section only one side has, `offset` is 0.
    Different {
        label: String,
        key: String,
        offset: usize,
    },
}

#[derive(Clone, Debug, Default)]
pub struct ReplayReport {
    pub steps: Vec<StepResult>,
    /// Wall time of each ported system's run (id, time), in record order; excludes the compare.
    pub timings: Vec<(String, Duration)>,
}

impl ReplayReport {
    pub fn first_difference(&self) -> Option<&StepResult> {
        self.steps
            .iter()
            .find(|s| matches!(s, StepResult::Different { .. }))
    }
}

/// Replays `step` with the default systems. `ported` lists the system ids (without the `system:`
/// prefix) that run in Rust; every `opening`, `dispatch:` and `clock` record also runs in Rust.
pub fn replay_turn(
    step: &StepFile,
    db: &GameDatabase,
    map: &MapDef,
    ported: &[&str],
) -> Result<ReplayReport, SimError> {
    replay_turn_with(step, db, map, ported, |b| b)
}

/// Like `replay_turn`, with `configure` applied to the simulation builder (to swap in test systems).
pub fn replay_turn_with(
    step: &StepFile,
    db: &GameDatabase,
    map: &MapDef,
    ported: &[&str],
    configure: impl FnOnce(SimulationBuilder) -> SimulationBuilder,
) -> Result<ReplayReport, SimError> {
    let mut sim = Simulation::load_with(db.clone(), map.clone(), &step.save, configure)?;
    let mut expected = sections_by_key(&step.save)?;
    let mut report = ReplayReport::default();
    let mut services = ServiceTracker::new(service_checks());
    // A legacy step has no opening record: the opening still runs before its first system, and
    // the sections it writes stand in for the missing record.
    if step.records.first().is_none_or(|r| r.label != "opening") {
        crate::turn_opening::start_systems(&mut sim.ctx)?;
        expected = sections_by_key(&sim.save())?;
    }
    for record in &step.records {
        for s in record.world_sections() {
            expected.insert(s.key.clone(), s.clone());
        }
        let (result, took) = replay_record(&mut sim, record, &expected, ported, &mut services)?;
        if let Some(t) = took {
            report.timings.push((record.label.clone(), t));
        }
        report.steps.push(result);
        if sim.world_hash() != record.world_hash {
            return Err(invalid(format!(
                "{}: world hash {} differs from recorded {} after resync",
                record.label,
                sim.world_hash(),
                record.world_hash
            )));
        }
    }
    Ok(report)
}

fn replay_record(
    sim: &mut Simulation,
    record: &StepRecord,
    expected: &BTreeMap<String, RawSection>,
    ported: &[&str],
    services: &mut ServiceTracker,
) -> Result<(StepResult, Option<Duration>), SimError> {
    let changed: Vec<&str> = record.world_sections().map(|s| s.key.as_str()).collect();
    let label = record.label.clone();
    let observed = record
        .observations
        .as_deref()
        .map(|encoded| observations::verify(encoded, &label))
        .transpose()?;
    let before = observed.map(|_| observations::Cursor::new(&sim.ctx.world));
    let (runs_rust, took) = execute_record(sim, &label, ported)?;
    if !runs_rust {
        for s in record.world_sections() {
            observations::load_section(&mut sim.ctx.world, s, observed.is_some())?;
        }
        if let Some(payload) = observed {
            observations::apply(&mut sim.ctx.world, payload)?;
        }
        services.note(&label, &changed, false);
        return Ok((StepResult::Applied { label }, None));
    }
    let observation_difference = before
        .zip(observed)
        .and_then(|(cursor, expected)| differ_at(&cursor.capture(&sim.ctx.world), expected));
    let mut first = None;
    // Resync: the recorded state wins from here on.
    let actual = sim.ctx.world.sections();
    for s in &actual {
        let Some(e) = expected.get(&s.key) else {
            first = first.or(Some((s.key.clone(), 0)));
            continue;
        };
        if let Some(offset) = differ_at(&s.bytes, &e.bytes) {
            first = first.or(Some((s.key.clone(), offset)));
            observations::load_section(&mut sim.ctx.world, e, observed.is_some())?;
        }
    }
    // A recorded section Rust does not have.
    for key in expected.keys() {
        if !actual.iter().any(|s| s.key == *key) {
            first = first.or(Some((key.clone(), 0)));
        }
    }
    // Services, compared with their rebuild from the (resynced) recorded state.
    services.note(&label, &changed, true);
    if let Some((service, index)) = services.first_difference(&sim.ctx) {
        first = first.or(Some((service.to_string(), index)));
    }
    first =
        first.or(observation_difference.map(|offset| ("replay.observations".to_owned(), offset)));
    let result = match first {
        Some((key, offset)) => StepResult::Different { label, key, offset },
        None => StepResult::Equal { label },
    };
    Ok((result, took))
}

fn execute_record(
    sim: &mut Simulation,
    label: &str,
    ported: &[&str],
) -> Result<(bool, Option<Duration>), SimError> {
    match label.split_once(':') {
        Some(("system", id)) if ported.contains(&id) => {
            return timed(|| sim.pipeline.run_system(id, &mut sim.ctx)).map(|took| (true, took));
        }
        Some(("system", _)) => return Ok((false, None)),
        Some(("dispatch", _)) => crate::pipeline::dispatch_phase(&mut sim.ctx)?,
        _ if label == "opening" => crate::turn_opening::start_systems(&mut sim.ctx)?,
        _ if label == "clock" => crate::pipeline::finish_turn(&mut sim.ctx)?,
        _ => return Err(invalid(format!("unknown record label '{label}'"))),
    }
    Ok((true, None))
}

/// A save's sections by key, without the statistics snapshot.
fn sections_by_key(save: &[u8]) -> Result<BTreeMap<String, RawSection>, SimError> {
    let (_, sections) = read_save_borrowed(save)?;
    Ok(sections
        .into_iter()
        .filter(|s| s.key != STATISTICS_SECTION_KEY)
        .map(|s| {
            let section = RawSection {
                key: s.key,
                version: s.version,
                bytes: s.bytes.to_vec(),
            };
            (section.key.clone(), section)
        })
        .collect())
}

/// Offset of the first differing byte (the shorter length when one is a prefix of the other).
fn differ_at(a: &[u8], b: &[u8]) -> Option<usize> {
    a.iter()
        .zip(b)
        .position(|(x, y)| x != y)
        .or((a.len() != b.len()).then(|| a.len().min(b.len())))
}

/// Runs `f` and returns its result with how long it took.
fn timed<R, E>(f: impl FnOnce() -> Result<R, E>) -> Result<Option<std::time::Duration>, E> {
    let start = std::time::Instant::now();
    f()?;
    Ok(Some(start.elapsed()))
}
