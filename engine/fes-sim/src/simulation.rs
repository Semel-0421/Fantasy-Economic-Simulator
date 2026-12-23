//! One running world (C# `GameSimulation`): step, queue commands, save and load.
use crate::builder::SimulationBuilder;
use crate::client::journal::{MerchantHistory, QuoteKey};
use crate::commands::{Command, CommandResult};
use crate::context::SimContext;
use crate::error::SimError;
use crate::event_record::SimEventRecord;
use crate::pipeline::TurnPipeline;
use crate::scenario::{ObjectiveView, ScenarioContract, ScenarioRun, StatementView};
use crate::world::WorldState;
use fes_data::database::GameDatabase;
use fes_data::MapDef;
use fes_save::{
    read_save_borrowed, write_save, SaveHeader, FORMAT_VERSION, STATISTICS_SECTION_KEY,
};

/// What one turn did, as plain data: the turn that ran and every event delivered during it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TurnReport {
    pub turn: i32,
    pub events: Vec<SimEventRecord>,
}

pub struct Simulation {
    history: MerchantHistory,
    pub(crate) ctx: SimContext,
    pub(crate) pipeline: TurnPipeline,
    data_hash: u64,
    pub(crate) scenario: Option<ScenarioRun>,
    /// Reused buffers for `preview_queued`; not simulation state.
    pub(crate) preview_scratch: crate::preview::Scratch,
}

impl Simulation {
    pub(crate) fn new(ctx: SimContext, pipeline: TurnPipeline, data_hash: u64) -> Self {
        Self {
            ctx,
            pipeline,
            data_hash,
            history: Default::default(),
            scenario: None,
            preview_scratch: Default::default(),
        }
    }

    pub fn history(&self) -> &MerchantHistory {
        &self.history
    }
    pub fn fork(&mut self, branch_id: u64) -> Result<(), SimError> {
        if !self.ctx.commands.is_empty() {
            return Err(SimError::Invalid("Cannot fork with pending orders".into()));
        }
        self.history.fork(branch_id)
    }
    pub fn confirm_quote(&mut self, key: QuoteKey, price: i32) -> Result<(), SimError> {
        self.history.confirm(&self.ctx, key, price)
    }

    /// Runs one turn.
    pub fn step(&mut self) -> Result<TurnReport, SimError> {
        let turn = self.turn();
        if self.scenario.as_ref().is_some_and(|s| s.ended) {
            return Err(SimError::Invalid("The scenario has ended.".into()));
        }
        self.pipeline.advance(&mut self.ctx)?;
        let mut events: Vec<SimEventRecord> = self
            .ctx
            .events
            .turn_log()
            .iter()
            .map(|e| SimEventRecord::of(e.as_ref()))
            .collect();
        if let Some(run) = self.scenario.as_mut() {
            run.after_turn(&mut self.ctx, &mut events);
        }
        self.history.close(&self.ctx)?;
        Ok(TurnReport { turn, events })
    }

    /// Runs one turn and returns how long each system and each phase dispatch took. Native only:
    /// `std::time::Instant` panics on `wasm32-unknown-unknown`; `step` never reads the clock.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn step_timed(&mut self) -> Result<Vec<(&'static str, std::time::Duration)>, SimError> {
        let result = self.pipeline.advance_timed(&mut self.ctx)?;
        self.history.close(&self.ctx)?;
        Ok(result)
    }

    /// Runs one turn timing each system with a caller clock in milliseconds (`performance.now` on
    /// `wasm32`); the turn's results are the same as `step`.
    pub fn step_clocked(
        &mut self,
        now: &mut dyn FnMut() -> f64,
    ) -> Result<Vec<(&'static str, f64)>, SimError> {
        let result = self.pipeline.advance_clocked(&mut self.ctx, now)?;
        self.history.close(&self.ctx)?;
        Ok(result)
    }

    /// What the Commands phase would answer for `cmd` now, without applying it (a UI preview,
    /// C# calling `ICommand.Validate`). Runs `prepare` then `validate` on the live context, so the
    /// unsaved bond-offer cache is refreshed exactly as a C# preview refreshes it.
    pub fn preview(&mut self, cmd: &dyn Command) -> CommandResult {
        cmd.prepare(&mut self.ctx);
        cmd.validate(&self.ctx)
    }

    /// Queues a player command for the next turn's Commands phase.
    pub fn queue(&mut self, cmd: Box<dyn Command>) {
        self.ctx.commands.enqueue_boxed(cmd);
    }

    /// The save file bytes (C# `GameSimulation.Save`).
    pub fn save(&self) -> Vec<u8> {
        let header = SaveHeader {
            format_version: FORMAT_VERSION,
            data_hash: self.data_hash,
            seed: self.ctx.seed(),
            turn: self.turn(),
        };
        let mut sections = self.ctx.world.sections();
        let stats = crate::stats::save_section(&self.ctx.world);
        let stats_at =
            sections.partition_point(|s| s.key.encode_utf16().lt(stats.key.encode_utf16()));
        sections.insert(stats_at, stats);
        if self.is_scenario() {
            // Native snapshots can be inspected, but a free-mode loader cannot restore scenario obligations.
            let at = sections.partition_point(|s| s.key.as_str() < "scenario.run");
            sections.insert(
                at,
                fes_save::RawSection {
                    key: "scenario.run".into(),
                    version: 1,
                    bytes: Vec::new(),
                },
            );
        }
        if let Some(history) = self.history.section() {
            let pos =
                sections.partition_point(|s| s.key.encode_utf16().lt(history.key.encode_utf16()));
            sections.insert(pos, history);
        }
        write_save(&header, &sections)
    }

    /// Builds a world from the definitions and the save's seed, then reads every section of the save
    /// into it. The save must come from the same definitions and map.
    pub fn load(db: GameDatabase, map: MapDef, bytes: &[u8]) -> Result<Simulation, SimError> {
        Self::load_with(db, map, bytes, |b| b)
    }

    /// Like `load`, with `configure` applied to the builder (after the default modules) so a caller
    /// can replace or remove systems.
    pub fn load_with(
        db: GameDatabase,
        map: MapDef,
        bytes: &[u8],
        configure: impl FnOnce(SimulationBuilder) -> SimulationBuilder,
    ) -> Result<Simulation, SimError> {
        let (header, mut sections) = read_save_borrowed(bytes)?;
        if sections.iter().any(|s| s.key == "scenario.run") {
            return Err(SimError::Invalid(
                "Scenario snapshots cannot resume as saved games.".into(),
            ));
        }
        let stats_at = sections
            .iter()
            .position(|s| s.key == STATISTICS_SECTION_KEY)
            .ok_or_else(|| SimError::MissingSection(STATISTICS_SECTION_KEY.into()))?;
        let stats = sections.remove(stats_at);
        if sections[stats_at..].iter().any(|s| s.key == stats.key) {
            return Err(SimError::DuplicateKey(stats.key));
        }
        let builder = SimulationBuilder::new(db, map, header.seed).with_default_modules()?;
        let mut sim = configure(builder).for_load().build()?;
        if header.data_hash != sim.data_hash {
            return Err(SimError::Invalid(format!(
                "Save data hash {} differs from the definitions' {}.",
                header.data_hash, sim.data_hash
            )));
        }
        let history = sections
            .iter()
            .position(|s| s.key == fes_save::MERCHANT_HISTORY_KEY)
            .map(|i| sections.remove(i));
        if sections
            .iter()
            .any(|s| s.key == fes_save::MERCHANT_HISTORY_KEY)
        {
            return Err(SimError::DuplicateKey(
                fes_save::MERCHANT_HISTORY_KEY.into(),
            ));
        }
        sim.ctx.world.load_sections(&sections)?;
        let world = &sim.ctx.world;
        let pooled_claims = world
            .try_get::<crate::agents::TraderLoans>()
            .is_some_and(|l| {
                l.owed_households
                    .iter()
                    .chain(&l.interest_households)
                    .chain(&l.owed_bank)
                    .chain(&l.interest_bank)
                    .any(|&v| v != 0)
            })
            || world
                .try_get::<crate::agents::BillTable>()
                .is_some_and(|b| b.count() != 0);
        let reason = if world
            .try_get::<crate::agents::PurseState>()
            .is_some_and(|p| p.float.iter().any(|&v| v != 0))
        {
            Some("pooled cash")
        } else if world
            .try_get::<crate::economy::HouseholdCash>()
            .is_some_and(|h| h.spent.iter().any(|&v| v != 0))
        {
            Some("unsettled household cash without recorded sellers")
        } else if pooled_claims {
            Some("pooled loans or bills")
        } else if let Some(m) = world.try_get::<crate::economy::MarketStore>() {
            if m.consigned_owed.iter().any(|&v| v != 0) {
                Some("unpaid pooled proceeds")
            } else if m.stock.iter().chain(&m.supply).any(|&v| v != 0)
                || m.consigned.iter().any(|&v| v != 0)
            {
                Some("anonymous market stock")
            } else {
                None
            }
        } else {
            None
        };
        if let Some(reason) = reason {
            return Err(SimError::Invalid(format!("Save turn {} contains {reason} without identifiable counterparties. Keep the original for an explicit migration, or start a new game.", header.turn)));
        }
        if let Some(markets) = sim.ctx.world.try_get::<crate::economy::MarketStore>() {
            markets.validate_lot_owners(&sim.ctx)?;
            crate::economy::MarketStore::refresh_sale_currencies(&mut sim.ctx);
        }
        if let Some(cargo) = sim.ctx.world.try_get::<crate::agents::CargoTable>() {
            let good_count = sim.ctx.services.database.goods.len();
            if cargo.good.iter().any(|&id| id as usize >= good_count) {
                return Err(SimError::Invalid("Invalid cargo good ID.".into()));
            }
            let currencies = sim
                .ctx
                .services
                .get::<crate::world::NodeTable>()
                .continent_count();
            if cargo.basis_lots().any(|(_, _, lot)| {
                lot.basis_currency
                    .is_some_and(|id| !(0..currencies).contains(&id))
            }) {
                return Err(SimError::Invalid(
                    "Invalid cargo acquisition currency.".into(),
                ));
            }
        }
        crate::agents::credit::validate_secured_bills(&sim.ctx)?;
        crate::stats::load_section(&mut sim.ctx.world, &stats)?;
        crate::agents::start::history::restore_roads(&mut sim.ctx)?;
        if let Some(section) = history {
            if header.turn != sim.turn() {
                return Err(SimError::Invalid("History clock mismatch".into()));
            }
            sim.history = MerchantHistory::decode(&sim.ctx, &section)?;
        }
        sim.pipeline.notify_loaded(&mut sim.ctx)?;
        sim.ctx.commands.clear();
        Ok(sim)
    }

    /// True when this world runs a scenario.
    pub fn is_scenario(&self) -> bool {
        self.scenario.is_some()
    }

    /// The scenario's results statement so far (`None` in free mode).
    pub fn statement(&self) -> Option<StatementView> {
        self.scenario.as_ref().map(|s| s.ledger.view(&self.ctx))
    }

    /// The scenario's objectives (empty in free mode).
    pub fn objectives(&self) -> Vec<ObjectiveView> {
        self.scenario
            .as_ref()
            .map_or_else(Vec::new, |s| s.objectives.views())
    }

    /// The contracts the scenario script offered (empty in free mode).
    pub fn scenario_contracts(&self) -> Vec<ScenarioContract> {
        self.scenario
            .as_ref()
            .map_or_else(Vec::new, |s| s.script.contracts.clone())
    }

    /// Accepts a contract the scenario script offered.
    pub fn accept_contract(&mut self, id: &str) -> Result<(), SimError> {
        let run = self
            .scenario
            .as_mut()
            .ok_or_else(|| SimError::Invalid("Not a scenario.".into()))?;
        if run.ended {
            return Err(SimError::Invalid("The scenario has ended.".into()));
        }
        run.script
            .accept(&mut self.ctx, id)
            .map_err(SimError::Invalid)
    }

    /// True once the scenario's last week has run.
    pub fn scenario_ended(&self) -> bool {
        self.scenario.as_ref().is_some_and(|s| s.ended)
    }

    pub fn world_hash(&self) -> u64 {
        self.ctx.world.hash()
    }

    pub fn turn(&self) -> i32 {
        self.ctx.turn()
    }

    pub fn world(&self) -> &WorldState {
        &self.ctx.world
    }

    /// Mutable access for tests that stage a state before stepping.
    #[cfg(feature = "testing")]
    pub fn context_mut(&mut self) -> &mut SimContext {
        &mut self.ctx
    }

    pub fn context(&self) -> &SimContext {
        &self.ctx
    }

    /// Every system's id, phase and order, in pipeline order.
    pub fn system_infos(&self) -> Vec<(&'static str, crate::pipeline::SimPhase, i32)> {
        self.pipeline.system_infos()
    }

    pub fn data_hash(&self) -> u64 {
        self.data_hash
    }
}
