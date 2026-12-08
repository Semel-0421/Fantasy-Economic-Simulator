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
use crate::scenario::{ScenarioDef, ScenarioRules, ScenarioRun};
use crate::schedule::TierSchedule;
use crate::simulation::Simulation;
use crate::world::{NodeTable, StartMark, WorldModule, WorldState};
use fes_data::database::{data_hash, GameDatabase};
use fes_data::{DataSource, MapDef};
use std::sync::Arc;

enum SystemOverride {
    Replace(Box<dyn System>),
    Remove(&'static str),
}

pub struct SimulationBuilder {
    database: Arc<GameDatabase>,
    map: Arc<MapDef>,
    seed: u64,
    modules: Vec<Box<dyn Module>>,
    overrides: Vec<SystemOverride>,
    scenario: Option<ScenarioRules>,
    scenario_def: Option<ScenarioDef>,
    for_load: bool,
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
        }
    }

    /// Loads the definitions and the map from a data source and adds the default modules.
    pub fn from_data(source: &dyn DataSource, seed: u64) -> Result<Self, SimError> {
        let db = GameDatabase::load(source).map_err(|e| SimError::Invalid(e.to_string()))?;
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
            rules.opening = crate::scenario::Opening::Waiting;
        }
        rules.licences_anywhere = def.licences_anywhere;
        self.scenario = Some(rules);
        self.scenario_def = Some(def);
        self
    }

    /// Initializes section targets and systems without running a new game's arrival.
    pub(crate) fn for_load(mut self) -> Self {
        self.for_load = true;
        self
    }

    /// C# `SimulationBuilder.Build`: clock, services, overrides, the command system, the modules in
    /// dependency order, the pipeline, then `initialize`.
    pub fn build(self) -> Result<Simulation, SimError> {
        let prehistory = self.database.config.world_prehistory_weeks;
        let warmup = self.scenario_def.as_ref().map_or(0, |d| d.warmup_weeks);
        let mut services = Services::new(Arc::clone(&self.database), Arc::clone(&self.map));
        let scenario = self.scenario.is_some();
        let mut rules = self.scenario;
        let opening = rules
            .as_ref()
            .map_or(crate::scenario::Opening::Off, |r| r.opening);
        if prehistory == 0 {
            if let Some(mut r) = rules.take() {
                r.opening = crate::scenario::Opening::Off;
                services.add(r)?;
            }
        }
        let mut world = WorldState::new();
        world.add(SimClock::new(self.seed))?;
        world.add(StartMark {
            turn: prehistory + warmup,
        })?;
        let mut builder = SimBuilder::new(world, services);
        for o in self.overrides {
            match o {
                SystemOverride::Replace(s) => builder.replace_system(s)?,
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
        let mut sim = Simulation::new(ctx, pipeline, hash);
        if self.for_load {
            if prehistory > 0 {
                sim.ctx
                    .world
                    .add(crate::agents::start::history::HistoryLog::default())?;
            }
            return Ok(sim);
        }
        crate::stats::statement_history::initialize(&mut sim.ctx);
        if prehistory > 0 {
            let history = crate::agents::start::history::plan(&sim.ctx)?;
            sim.ctx.world.add(history)?;
        }
        for _ in 0..prehistory {
            crate::agents::start::history::apply_due(&mut sim.ctx)?;
            sim.pipeline.advance(&mut sim.ctx)?;
        }
        if let Some(mut r) = rules {
            r.opening = crate::scenario::Opening::Off;
            sim.ctx.services.add(r)?;
        }
        for _ in 0..warmup {
            sim.pipeline.advance(&mut sim.ctx)?;
        }
        // With prehistory enabled, households held the player's unplaced coins until arrival.
        if prehistory > 0 && self.scenario_def.is_none() {
            let nodes = sim.ctx.services.get::<NodeTable>();
            let at =
                crate::agents::player::resolve_start_node(&self.database.config, nodes, self.seed)?;
            crate::scenario::place_player(&mut sim.ctx, at, self.database.config.player_start_cash)
                .map_err(SimError::Invalid)?;
        }
        sim.ctx.world.get_mut::<StartMark>().turn = sim.turn();
        if scenario {
            sim.ctx.services.get_mut::<ScenarioRules>().opening = opening;
            let run = ScenarioRun::start(&mut sim.ctx, self.scenario_def.as_ref())
                .map_err(SimError::Invalid)?;
            sim.scenario = Some(run);
        }
        Ok(sim)
    }
}
