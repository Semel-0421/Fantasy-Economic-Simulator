//! Turn timing rows shared by the native binary (`src/main.rs`) and the wasm32 run
//! (`tests/wasm.rs`): CSV `dataset,pass,turn,kind,name,ms`.
//!
//! - `init` rows: `definitions`, `assignment`, `prehistory` (all start-up weeks), `arrival` and
//!   `startup` at the first play turn; with the probe, the opening assignment's `opening:*` rows
//!   and their `outside_timers` at turn -1; each start-up week's rows at its own turn.
//! - Week rows: `total`, then in the profile pass every system and probe row (labels with `/` are
//!   nested), `outside_timers` (the residual), timer call counts (`kind=calls`) and per-turn
//!   counters (`kind=count`, value in the `ms` column).
//!
//! The weeks measured carry their turn class (`ordinary`, `quarter_open`, `quarter_close`,
//! `year_open`, `year_close`): the play weeks, or for a scenario run its start-up weeks, which
//! otherwise are `init` rows.
use fes_data::DataSource;
use fes_sim::scenario::ScenarioDef;
use fes_sim::{SimError, SimEventRecord, Simulation, SimulationBuilder};

mod digest;
pub mod invariants;
pub mod save_check;
pub mod section_digest;
pub use digest::Digest;
pub use invariants::Invariants;
pub use save_check::{SaveCheck, SaveTurns};
pub use section_digest::{SectionDigest, SectionDump};

pub const HEADER: &str = "dataset,pass,turn,kind,name,ms";

/// Milliseconds from any origin: `Instant` natively, `performance.now` on wasm32.
pub type Clock = fn() -> f64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Pass {
    /// Plain turns timed from outside.
    Normal,
    /// `step_clocked` with the probe rows.
    Profile,
}

impl Pass {
    pub fn name(self) -> &'static str {
        match self {
            Pass::Normal => "normal",
            Pass::Profile => "profile",
        }
    }
}

/// One world to measure.
pub struct Run<'a> {
    /// The `dataset` column.
    pub dataset: &'a str,
    pub source: &'a dyn DataSource,
    /// A scenario's start-up weeks are the weeks measured.
    pub scenario: Option<ScenarioDef>,
    pub seed: u64,
    pub weeks: i32,
    /// Smoke runs only: stop after this many start-up weeks.
    pub startup_limit: Option<i32>,
}

/// The turn class of a week.
pub fn class(turn: i32) -> &'static str {
    match turn % 52 {
        0 => "year_open",
        51 => "year_close",
        n if n % 13 == 0 => "quarter_open",
        n if n % 13 == 12 => "quarter_close",
        _ => "ordinary",
    }
}

/// The point of a run an observer sees.
#[derive(Clone, Copy, Debug)]
pub enum Stage {
    /// After the opening assignment, before the first start-up week.
    Opening,
    /// After the start-up week that ran this turn.
    Startup(i32),
    /// After the play week that ran this turn.
    Play(i32),
}

impl Stage {
    pub fn phase(self) -> &'static str {
        match self {
            Stage::Opening => "opening",
            Stage::Startup(_) => "startup",
            Stage::Play(_) => "play",
        }
    }

    /// The turn that ran; -1 at the opening.
    pub fn turn(self) -> i32 {
        match self {
            Stage::Opening => -1,
            Stage::Startup(turn) | Stage::Play(turn) => turn,
        }
    }
}

/// Reads the world after the opening and after every week, outside the timed span.
pub trait Observer {
    fn observe(
        &mut self,
        stage: Stage,
        sim: &Simulation,
        events: &[SimEventRecord],
    ) -> Result<(), SimError>;
}

/// The events of the turn that ran last (the opening assignment's before the first turn).
fn turn_events(sim: &Simulation) -> Vec<SimEventRecord> {
    let log = sim.context().events.turn_log();
    log.iter().map(|e| SimEventRecord::of(e.as_ref())).collect()
}

/// Writes one pass of one run.
pub struct Profiler<'a> {
    run: &'a Run<'a>,
    pass: Pass,
    clock: Clock,
    out: &'a mut dyn FnMut(&str),
    observers: Vec<&'a mut dyn Observer>,
}

impl<'a> Profiler<'a> {
    pub fn new(run: &'a Run<'a>, pass: Pass, clock: Clock, out: &'a mut dyn FnMut(&str)) -> Self {
        assert!(
            run.scenario.is_none() || run.weeks == 0,
            "a scenario run measures its start-up weeks only"
        );
        Self {
            run,
            pass,
            clock,
            out,
            observers: Vec::new(),
        }
    }

    /// Adds an observer of the opening and of every week.
    pub fn observe(mut self, observer: &'a mut dyn Observer) -> Self {
        self.observers.push(observer);
        self
    }

    fn notify(
        &mut self,
        stage: Stage,
        sim: &Simulation,
        events: Option<Vec<SimEventRecord>>,
    ) -> Result<(), SimError> {
        if self.observers.is_empty() {
            return Ok(());
        }
        let events = events.unwrap_or_else(|| turn_events(sim));
        for observer in &mut self.observers {
            observer.observe(stage, sim, &events)?;
        }
        Ok(())
    }

    pub fn run(&mut self) -> Result<(), SimError> {
        let start = (self.clock)();
        let since = |clock: Clock| clock() - start;
        let builder = self.builder()?;
        let loaded = since(self.clock);
        let paused = builder.pause_before_prehistory()?;
        let assigned = since(self.clock);
        let mut lines = self.opening(paused.simulation(), assigned - loaded);
        self.notify(Stage::Opening, paused.simulation(), None)?;
        let mut weeks = 0;
        let limit = self.run.startup_limit;
        let warmed = paused.warm_up_with(&mut |sim| {
            if limit.is_some_and(|n| weeks >= n) {
                return Err(SimError::Invalid("start-up limit".into()));
            }
            weeks += 1;
            lines.extend(self.week(sim, true)?);
            Ok(())
        });
        self.print(&lines);
        if limit.is_some_and(|n| weeks >= n) && warmed.is_err() {
            return Ok(());
        }
        let warmed_ms = since(self.clock);
        let mut sim = warmed?.arrive()?;
        let total = since(self.clock);
        let turn = sim.turn();
        for (name, ms) in [
            ("definitions", loaded),
            ("assignment", assigned - loaded),
            ("prehistory", warmed_ms - assigned),
            ("arrival", total - warmed_ms),
            ("startup", total),
        ] {
            self.print(&[self.row(turn, "init", name, ms)]);
        }
        for _ in 0..self.run.weeks {
            let lines = self.week(&mut sim, false)?;
            self.print(&lines);
        }
        Ok(())
    }

    fn builder(&self) -> Result<SimulationBuilder, SimError> {
        let mut builder = SimulationBuilder::from_data(self.run.source, self.run.seed)?;
        if let Some(def) = &self.run.scenario {
            builder = builder.scenario(def.clone());
        }
        #[cfg(feature = "probe")]
        if self.pass == Pass::Profile {
            let clock = self.clock;
            builder = builder.probe_clock(Box::new(clock));
        }
        Ok(builder)
    }

    /// The opening assignment's probe rows (profile pass) at turn -1.
    fn opening(&self, sim: &Simulation, assignment: f64) -> Vec<String> {
        if self.pass == Pass::Normal {
            return Vec::new();
        }
        let rows = probe_rows(sim);
        let mut lines = self.timer_rows(-1, "init", assignment, &rows);
        lines.extend(self.probe_counts(sim, -1));
        lines
    }

    /// Runs one week: a start-up week (`advance_week`) or a play week (`step`), or `step_clocked`
    /// in the profile pass.
    fn week(&mut self, sim: &mut Simulation, startup: bool) -> Result<Vec<String>, SimError> {
        let turn = sim.turn();
        let kind = if startup && self.run.scenario.is_none() {
            "init"
        } else {
            class(turn)
        };
        let clock = self.clock;
        let start = clock();
        let mut now = || clock() - start;
        let (rows, events) = match self.pass {
            Pass::Profile => (sim.step_clocked(&mut now)?, None),
            Pass::Normal if startup => sim.advance_week().map(|()| (Vec::new(), None))?,
            Pass::Normal => {
                let report = sim.step()?;
                assert_eq!(report.turn, turn);
                (Vec::new(), Some(report.events))
            }
        };
        let ms = now();
        assert_eq!(sim.turn(), turn + 1);
        let stage = if startup {
            Stage::Startup(turn)
        } else {
            Stage::Play(turn)
        };
        self.notify(stage, sim, events)?;
        if self.pass == Pass::Normal {
            return Ok(vec![self.row(turn, kind, "total", ms)]);
        }
        let mut lines = vec![self.row(turn, kind, "total", ms)];
        lines.extend(self.timer_rows(turn, kind, ms, &rows));
        lines.extend(self.probe_counts(sim, turn));
        Ok(lines)
    }

    /// Each timer row, then the residual of the top-level rows (labels without `/`).
    fn timer_rows(&self, turn: i32, kind: &str, total: f64, rows: &[(&str, f64)]) -> Vec<String> {
        let mut remaining = total;
        let mut lines = Vec::with_capacity(rows.len() + 1);
        for &(id, ms) in rows {
            if !id.contains('/') {
                remaining -= ms;
            }
            lines.push(self.row(turn, kind, id, ms));
        }
        lines.push(self.row(turn, kind, "outside_timers", remaining));
        lines
    }

    #[cfg(feature = "probe")]
    fn probe_counts(&self, sim: &Simulation, turn: i32) -> Vec<String> {
        let (dataset, pass) = (self.run.dataset, self.pass.name());
        let calls = sim
            .probe_calls()
            .into_iter()
            .map(|(name, calls)| (name, calls, "calls"));
        let counts = sim
            .probe_counters()
            .into_iter()
            .map(|(name, n)| (name, n, "count"));
        calls
            .chain(counts)
            .map(|(name, n, kind)| format!("{dataset},{pass},{turn},{kind},{name},{n}"))
            .collect()
    }

    #[cfg(not(feature = "probe"))]
    fn probe_counts(&self, _sim: &Simulation, _turn: i32) -> Vec<String> {
        Vec::new()
    }

    fn row(&self, turn: i32, kind: &str, name: &str, ms: f64) -> String {
        let (dataset, pass) = (self.run.dataset, self.pass.name());
        format!("{dataset},{pass},{turn},{kind},{name},{ms:.6}")
    }

    fn print(&mut self, lines: &[String]) {
        for line in lines {
            (self.out)(line);
        }
    }
}

#[cfg(feature = "probe")]
fn probe_rows(sim: &Simulation) -> Vec<(&'static str, f64)> {
    sim.probe_rows()
}

#[cfg(not(feature = "probe"))]
fn probe_rows(_sim: &Simulation) -> Vec<(&'static str, f64)> {
    Vec::new()
}
