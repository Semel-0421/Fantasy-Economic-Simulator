//! The composition root (C# `SimulationBuilder`): modules in dependency order, system overrides,
//! then the pipeline and its initialization.
use crate::agents::AgentsModule;
use crate::clock::SimClock;
use crate::commands::CommandSystem;
use crate::context::{Services, SimContext};
use crate::economy::EconomyModule;
use crate::error::SimError;
use crate::module::{module_order, Module, SimBuilder};
use crate::pipeline::System;
use crate::scenario::{Opening, ScenarioDef, ScenarioRules, ScenarioRun};
use crate::schedule::TierSchedule;
use crate::simulation::Simulation;
use crate::world::{NodeTable, StartMark, WorldModule, WorldState};
use fes_data::database::{data_hash, GameDatabase};
use fes_data::{DataSource, EraSpan, MapDef};
use std::sync::Arc;

enum SystemOverride {
    Replace(Box<dyn System>),
    Remove(&'static str),
}

pub(crate) struct ContractsRemoved;

pub struct SimulationBuilder {
    database: Arc<GameDatabase>,
    map: Arc<MapDef>,
    seed: u64,
    modules: Vec<Box<dyn Module>>,
    overrides: Vec<SystemOverride>,
    scenario: Option<ScenarioRules>,
    scenario_def: Option<ScenarioDef>,
    for_load: bool,
    workers: Option<usize>,
    #[cfg(feature = "probe")]
    probe_clock: Option<crate::probe::ProbeClock>,
}

/// A new simulation after opening assignment and before statement history and prehistory.
pub struct PausedSimulation {
    sim: Simulation,
    database: Arc<GameDatabase>,
    seed: u64,
    rules_after_prehistory: Option<ScenarioRules>,
    opening: Option<Opening>,
    scenario_def: Option<ScenarioDef>,
}

impl SimulationBuilder {
    /// A builder with no modules; add them with `add_module` or `with_default_modules`.
    pub fn new(database: GameDatabase, map: MapDef, seed: u64) -> Self {
        Self::shared(Arc::new(database), Arc::new(map), seed)
    }

    pub fn shared(database: Arc<GameDatabase>, map: Arc<MapDef>, seed: u64) -> Self {
        Self {
            database,
            map,
            seed,
            modules: Vec::new(),
            overrides: Vec::new(),
            scenario: None,
            scenario_def: None,
            for_load: false,
            workers: None,
            #[cfg(feature = "probe")]
            probe_clock: None,
        }
    }

    /// Loads the definitions and the map from a data source and adds the default modules.
    pub fn from_data(source: &dyn DataSource, seed: u64) -> Result<Self, SimError> {
        Self::from_data_in(source, EraSpan::FIRST, seed)
    }

    /// `from_data` for a world that starts in one era and holds the later ones of the span.
    pub fn from_data_in(
        source: &dyn DataSource,
        span: EraSpan,
        seed: u64,
    ) -> Result<Self, SimError> {
        let db = GameDatabase::load_eras(source, span);
        let db = db.map_err(|e| SimError::Invalid(e.to_string()))?;
        let map = MapDef::load(source).map_err(|e| SimError::Invalid(e.to_string()))?;
        Self::new(db, map, seed).with_default_modules()
    }

    /// Adds the world, economy and agents modules that are not added yet.
    pub fn with_default_modules(mut self) -> Result<Self, SimError> {
        let defaults: [Box<dyn Module>; 3] = [
            Box::new(WorldModule),
            Box::new(EconomyModule),
            Box::new(AgentsModule),
        ];
        for module in defaults {
            if !self.modules.iter().any(|m| m.id() == module.id()) {
                self = self.add_module(module)?;
            }
        }
        Ok(self)
    }

    /// Adds a module; ids must be unique.
    pub fn add_module(mut self, module: Box<dyn Module>) -> Result<Self, SimError> {
        if self.modules.iter().any(|m| m.id() == module.id()) {
            return Err(SimError::Invalid(format!(
                "Module '{}' is added twice.",
                module.id()
            )));
        }
        self.modules.push(module);
        Ok(self)
    }

    /// Runs `replacement` instead of the module system with the same id.
    pub fn replace_system(mut self, replacement: Box<dyn System>) -> Self {
        self.overrides.push(SystemOverride::Replace(replacement));
        self
    }

    /// Drops the module system with this id from the pipeline.
    pub fn remove_system(mut self, id: &'static str) -> Self {
        self.overrides.push(SystemOverride::Remove(id));
        self
    }

    /// Runs the world as a scenario with these teaching rules (spec 5.7); free mode never calls it.
    pub fn scenario_rules(mut self, rules: ScenarioRules) -> Self {
        self.scenario = Some(rules);
        self
    }

    /// Runs the world as this scenario: its seed, the player at its start with its coins, its
    /// script and objectives, and the scenario rules (no random events or encounters).
    pub fn scenario(mut self, def: ScenarioDef) -> Self {
        self.seed = def.seed;
        let mut rules = ScenarioRules::scenario();
        if def.protected_opening {
            rules.opening = Opening::Waiting;
        }
        rules.licences_anywhere = def.licences_anywhere;
        self.scenario = Some(rules);
        self.scenario_def = Some(def);
        self
    }

    /// How many threads the simulation's parallel sections use, instead of `FES_WORKERS` or the
    /// machine's count (`ForkJoin::detect`). Results are the same for every count.
    pub fn workers(mut self, workers: usize) -> Self {
        self.workers = Some(workers);
        self
    }

    /// Feature `probe`: the clock (milliseconds) the new simulation's probe reads, from the opening
    /// assignment (`opening:*` rows) on; the same as `Simulation::set_probe_clock` afterwards.
    #[cfg(feature = "probe")]
    pub fn probe_clock(mut self, clock: crate::probe::ProbeClock) -> Self {
        self.probe_clock = Some(clock);
        self
    }

    /// Initializes section targets and systems without running a new game's arrival.
    pub(crate) fn for_load(mut self) -> Self {
        self.for_load = true;
        self
    }

    /// Builds the simulation and runs its startup through player placement.
    pub fn build(self) -> Result<Simulation, SimError> {
        if !self.for_load {
            return self.pause_before_prehistory()?.resume();
        }
        let PausedSimulation {
            mut sim, database, ..
        } = self.initialize_pipeline()?;
        if database.config.world_prehistory_weeks > 0 {
            sim.ctx
                .world
                .add(crate::agents::start::history::HistoryLog::default())?;
        }
        Ok(sim)
    }

    /// Initializes the pipeline and makes the new world's opening assignments before pausing.
    pub fn pause_before_prehistory(self) -> Result<PausedSimulation, SimError> {
        let mut paused = self.initialize_pipeline()?;
        if paused
            .sim
            .ctx
            .services
            .try_get::<ContractsRemoved>()
            .is_none()
        {
            let probe = paused.sim.ctx.world.probe();
            probe.open();
            let assigned = crate::agents::seeding::assign_opening(&mut paused.sim.ctx);
            paused.sim.ctx.world.probe().close();
            assigned?;
        }
        crate::agents::banks::sync_group_claims(&mut paused.sim.ctx.world);
        Ok(paused)
    }

    /// Builds the seeded starting state for tests that supply their own opening evidence.
    #[cfg(test)]
    pub(crate) fn build_seeded_fixture(self) -> Result<Simulation, SimError> {
        self.initialize_pipeline()?.resume()
    }

    fn initialize_pipeline(self) -> Result<PausedSimulation, SimError> {
        let prehistory = self.database.config.world_prehistory_weeks;
        let warmup = self.scenario_def.as_ref().map_or(0, |d| d.warmup_weeks);
        let mut services = Services::new(Arc::clone(&self.database), Arc::clone(&self.map));
        if let Some(workers) = self.workers {
            services.fork_join = crate::parallel::ForkJoin::new(workers);
        }
        let mut rules = self.scenario;
        let opening = rules.as_ref().map(|r| r.opening);
        if self.for_load && prehistory == 0 {
            if let Some(mut r) = rules.take() {
                r.opening = Opening::Off;
                services.add(r)?;
            }
        }
        let mut world = WorldState::new();
        #[cfg(feature = "probe")]
        if let Some(clock) = self.probe_clock {
            world.probe.set_clock(clock);
        }
        world.add(SimClock::new(self.seed))?;
        world.add(crate::turn_opening::TurnOpening::default())?;
        world.add(StartMark {
            turn: prehistory + warmup,
        })?;
        let mut builder = SimBuilder::new(world, services);
        for o in self.overrides {
            match o {
                SystemOverride::Replace(s) => builder.replace_system(s)?,
                SystemOverride::Remove(id @ "agents.contracts") => {
                    builder.remove_system(id)?;
                    builder.services.add(ContractsRemoved)?;
                }
                SystemOverride::Remove(id) => builder.remove_system(id)?,
            }
        }
        builder.add_system(Box::new(CommandSystem))?;
        for i in module_order(&self.modules)? {
            self.modules[i].register(&mut builder)?;
        }
        let mut pipeline = builder.build_pipeline()?;
        let schedule = TierSchedule::new(&self.database.config.tier_cadences)?;
        let mut ctx = SimContext::new(builder.world, builder.services, schedule)?;
        pipeline.initialize(&mut ctx)?;
        let hash = data_hash(&self.database, &self.map);
        Ok(PausedSimulation {
            sim: Simulation::new(ctx, pipeline, hash),
            database: self.database,
            seed: self.seed,
            rules_after_prehistory: rules,
            opening,
            scenario_def: self.scenario_def,
        })
    }
}

impl PausedSimulation {
    /// Reads the opening state before any prehistory turns have run.
    pub fn context(&self) -> &SimContext {
        self.sim.context()
    }

    /// The paused simulation, read only (with feature `probe`, the opening assignment's rows).
    pub fn simulation(&self) -> &Simulation {
        &self.sim
    }

    fn initialize_history(&mut self) -> Result<(), SimError> {
        crate::stats::statement_history::initialize(&mut self.sim.ctx);
        if self.database.config.world_prehistory_weeks > 0 {
            let history = crate::agents::start::history::plan(&self.sim.ctx)?;
            self.sim.ctx.world.add(history)?;
        }
        Ok(())
    }

    /// Initializes statement and world history, then runs prehistory, warm-up and player placement.
    pub fn resume(self) -> Result<Simulation, SimError> {
        self.warm_up()?.arrive()
    }

    /// Stop after the last warm-up week and before the player arrives.
    pub fn warm_up(self) -> Result<WarmedSimulation, SimError> {
        self.warm_up_with(&mut Simulation::advance_week)
    }

    /// Like `warm_up`, running each prehistory and warm-up week through `week`, which must run
    /// exactly one turn (`Simulation::advance_week`, or `step_clocked` when profiling).
    pub fn warm_up_with(
        mut self,
        week: &mut dyn FnMut(&mut Simulation) -> Result<(), SimError>,
    ) -> Result<WarmedSimulation, SimError> {
        self.initialize_history()?;
        let prehistory = self.database.config.world_prehistory_weeks;
        let warmup = self.scenario_def.as_ref().map_or(0, |d| d.warmup_weeks);
        let mut sim = self.sim;
        for _ in 0..prehistory {
            crate::agents::start::history::apply_due(&mut sim.ctx)?;
            one_week(&mut sim, week)?;
        }
        if let Some(r) = self.rules_after_prehistory {
            WarmedSimulation::install_rules(&mut sim, r)?;
            if let Some(ScenarioDef {
                opening_buyer_hold: Some(hold),
                start_node,
                ..
            }) = &self.scenario_def
            {
                crate::scenario::rules::reserve_authored_opening(&mut sim.ctx, start_node, *hold)
                    .map_err(SimError::Invalid)?;
            }
        }
        for _ in 0..warmup {
            one_week(&mut sim, week)?;
        }
        Ok(WarmedSimulation {
            sim,
            database: self.database,
            seed: self.seed,
            opening: self.opening,
            scenario_def: self.scenario_def,
        })
    }
}

fn one_week(
    sim: &mut Simulation,
    week: &mut dyn FnMut(&mut Simulation) -> Result<(), SimError>,
) -> Result<(), SimError> {
    let turn = sim.turn();
    week(sim)?;
    if sim.turn() != turn + 1 {
        return Err(SimError::Invalid(format!(
            "a start-up week must run turn {turn} once"
        )));
    }
    Ok(())
}

pub struct WarmedSimulation {
    sim: Simulation,
    database: Arc<GameDatabase>,
    seed: u64,
    opening: Option<Opening>,
    scenario_def: Option<ScenarioDef>,
}

impl WarmedSimulation {
    fn install_rules(sim: &mut Simulation, mut rules: ScenarioRules) -> Result<(), SimError> {
        rules.opening = Opening::Off;
        sim.ctx.services.add(rules)
    }

    pub fn arrive(self) -> Result<Simulation, SimError> {
        let mut sim = self.sim;
        let prehistory = self.database.config.world_prehistory_weeks;
        // With prehistory enabled, households held the player's unplaced coins until arrival.
        if prehistory > 0 && self.scenario_def.is_none() {
            let nodes = sim.ctx.services.get::<NodeTable>();
            let at =
                crate::agents::player::resolve_start_node(&self.database.config, nodes, self.seed)?;
            crate::scenario::place_player(&mut sim.ctx, at, self.database.config.player_start_cash)
                .map_err(SimError::Invalid)?;
        }
        sim.ctx.world.get_mut::<StartMark>().turn = sim.turn();
        if let Some(opening) = self.opening {
            sim.ctx.services.get_mut::<ScenarioRules>().opening = opening;
            let run = ScenarioRun::start(&mut sim.ctx, self.scenario_def.as_ref())
                .map_err(SimError::Invalid)?;
            sim.scenario = Some(run);
        }
        Ok(sim)
    }
}

#[cfg(feature = "testing")]
mod warmed;
