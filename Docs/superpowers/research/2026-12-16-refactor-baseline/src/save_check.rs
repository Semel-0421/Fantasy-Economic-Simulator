//! Save round-trip check. At each chosen play turn the save bytes are loaded into a fresh
//! simulation (`Simulation::load`); the loaded copy must save back to the same bytes, and is then
//! stepped next to the uninterrupted run: after every week both must give the same save bytes and
//! the same events. A scenario run cannot resume from a snapshot (`simulation.rs` `load_with`
//! rejects the `scenario.run` section), so there the check only confirms the rejection and reports
//! "not applicable". Start-up weeks are not forked: only a play turn is a save a player can make.
use crate::section_digest::differing_sections;
use crate::{Observer, Stage};
use fes_data::database::GameDatabase;
use fes_data::{DataSource, MapDef};
use fes_sim::{SimError, SimEventRecord, Simulation};

/// Which play turns to save and reload at. A turn `T` means the save made when `T` is the next
/// turn to run (right after week `T - 1`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveTurns {
    /// The first play turn right after a quarter close (`T % 13 == 0`) and the first mid-quarter
    /// one (`T % 13 == 6`).
    Auto,
    At(Vec<i32>),
}

struct Fork {
    from: i32,
    /// `None` once the copy has run its weeks.
    sim: Option<Simulation>,
    weeks: i32,
}

pub struct SaveCheck<'a> {
    source: &'a dyn DataSource,
    turns: SaveTurns,
    /// Weeks each loaded copy is continued; `None`: to the end of the run.
    weeks: Option<i32>,
    forks: Vec<Fork>,
    auto_done: [bool; 2],
    scenario: Option<String>,
}

fn broken(what: String) -> SimError {
    SimError::Invalid(format!("save check: {what}"))
}

impl<'a> SaveCheck<'a> {
    pub fn new(source: &'a dyn DataSource, turns: SaveTurns, weeks: Option<i32>) -> Self {
        Self {
            source,
            turns,
            weeks,
            forks: Vec::new(),
            auto_done: [false; 2],
            scenario: None,
        }
    }

    fn load(&self, bytes: &[u8]) -> Result<Simulation, SimError> {
        let invalid = |e: fes_data::DataError| SimError::Invalid(e.to_string());
        let db = GameDatabase::load(self.source).map_err(invalid)?;
        let map = MapDef::load(self.source).map_err(invalid)?;
        Simulation::load(db, map, bytes)
    }

    fn due(&mut self, next: i32) -> bool {
        match &self.turns {
            SaveTurns::At(turns) => turns.contains(&next),
            SaveTurns::Auto => {
                let slot = match next % 13 {
                    0 => 0,
                    6 => 1,
                    _ => return false,
                };
                !std::mem::replace(&mut self.auto_done[slot], true)
            }
        }
    }

    /// One line per save point (or the scenario verdict), for the end of the run.
    pub fn summary(&self) -> Vec<String> {
        if let Some(verdict) = &self.scenario {
            return vec![verdict.clone()];
        }
        let mut lines: Vec<String> = self
            .forks
            .iter()
            .map(|f| {
                format!(
                    "saved before turn {} ({}), loaded, saved again: same bytes; continued {} weeks: same save bytes and events every week",
                    f.from,
                    crate::class(f.from),
                    f.weeks
                )
            })
            .collect();
        if let SaveTurns::At(turns) = &self.turns {
            for turn in turns {
                if !self.forks.iter().any(|f| f.from == *turn) {
                    lines.push(format!("turn {turn}: not reached, NOT CHECKED"));
                }
            }
        }
        if lines.is_empty() {
            lines.push("no save point reached, NOT CHECKED".into());
        }
        lines
    }

    /// True when every requested save point was reached (or the run is a scenario).
    pub fn complete(&self) -> bool {
        !self.summary().iter().any(|l| l.contains("NOT CHECKED"))
    }

    fn scenario(&mut self, sim: &Simulation) -> Result<(), SimError> {
        if self.scenario.is_some() {
            return Ok(());
        }
        match self.load(&sim.save()) {
            Err(SimError::Invalid(why)) if why.contains("Scenario snapshots") => {
                self.scenario = Some(
                    "not applicable: a scenario snapshot cannot resume as a saved game (load rejected it, as intended)"
                        .into(),
                );
                Ok(())
            }
            Err(other) => Err(broken(format!(
                "scenario snapshot rejected for another reason: {other}"
            ))),
            Ok(_) => Err(broken("a scenario snapshot loaded as a saved game".into())),
        }
    }
}

impl Observer for SaveCheck<'_> {
    fn observe(
        &mut self,
        stage: Stage,
        sim: &Simulation,
        events: &[SimEventRecord],
    ) -> Result<(), SimError> {
        if sim.is_scenario() {
            return self.scenario(sim);
        }
        let Stage::Play(turn) = stage else {
            return Ok(());
        };
        let next = sim.turn();
        let limit = self.weeks;
        let active = self.forks.iter().any(|f| f.sim.is_some());
        let due = self.due(next);
        if !active && !due {
            return Ok(());
        }
        let save = sim.save();
        for fork in &mut self.forks {
            let Some(copy) = fork.sim.as_mut() else {
                continue;
            };
            let report = copy.step()?;
            let what = format!("copy loaded before turn {}, after turn {turn}", fork.from);
            if report.turn != turn || copy.turn() != next {
                return Err(broken(format!("{what}: ran turn {}", report.turn)));
            }
            let copy = copy.save();
            if copy != save {
                let sections = differing_sections(&save, &copy)?;
                return Err(broken(format!(
                    "{what}: save bytes differ from the uninterrupted run in sections: {}",
                    sections.join("; ")
                )));
            }
            if report.events != events {
                let at = report.events.iter().zip(events).position(|(a, b)| a != b);
                return Err(broken(format!(
                    "{what}: events differ ({} against {}, first difference at index {at:?})",
                    report.events.len(),
                    events.len()
                )));
            }
            fork.weeks += 1;
            if limit.is_some_and(|n| fork.weeks >= n) {
                fork.sim = None;
            }
        }
        if due {
            let loaded = self.load(&save)?;
            let again = loaded.save();
            if again != save {
                let sections = differing_sections(&save, &again)?;
                return Err(broken(format!(
                    "save before turn {next}, load, save: bytes differ in sections: {}",
                    sections.join("; ")
                )));
            }
            self.forks.push(Fork {
                from: next,
                sim: (limit != Some(0)).then_some(loaded),
                weeks: 0,
            });
        }
        Ok(())
    }
}
