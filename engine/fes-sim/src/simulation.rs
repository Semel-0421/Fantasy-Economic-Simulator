//! One running world (C# `GameSimulation`): step, queue commands, save and load.
use crate::agents::BondOffers;
use crate::builder::SimulationBuilder;
use crate::commands::{Command, CommandResult};
use crate::context::SimContext;
use crate::error::SimError;
use crate::event_record::SimEventRecord;
use crate::pipeline::TurnPipeline;
use crate::scenario::{ObjectiveView, ScenarioContract, ScenarioRun, StatementView};
use crate::world::WorldState;
use fes_data::database::GameDatabase;
use fes_data::{DataSource, EraSpan, MapDef};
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
    pub(crate) ctx: SimContext,
    pub(crate) pipeline: TurnPipeline,
    data_hash: u64,
    pub(crate) scenario: Option<ScenarioRun>,
    /// Reused buffers for `preview_queued`; not simulation state.
    pub(crate) preview_scratch: crate::preview::Scratch,
}

/// Why a loaded world holds pooled money without identifiable counterparties, if it does.
fn unsettled_pooled_state(world: &crate::world::WorldState) -> Option<&'static str> {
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
    if world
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
    }
}

fn validate_cargo(ctx: &SimContext) -> Result<(), SimError> {
    let Some(cargo) = ctx.world.try_get::<crate::agents::CargoTable>() else {
        return Ok(());
    };
    let good_count = ctx.services.database.goods.len();
    if cargo.goods().iter().any(|&id| id as usize >= good_count) {
        return Err(SimError::Invalid("Invalid cargo good ID.".into()));
    }
    let currencies = ctx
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
    Ok(())
}

impl Simulation {
    pub(crate) fn new(ctx: SimContext, pipeline: TurnPipeline, data_hash: u64) -> Self {
        Self {
            ctx,
            pipeline,
            data_hash,
            scenario: None,
            preview_scratch: Default::default(),
        }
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
        Ok(TurnReport { turn, events })
    }

    /// Runs one turn's pipeline only, without the event report: the start-up weeks of
    /// `PausedSimulation::warm_up`. A running scenario steps with `step`.
    pub fn advance_week(&mut self) -> Result<(), SimError> {
        if self.scenario.is_some() {
            return Err(SimError::Invalid("A scenario week runs with step.".into()));
        }
        self.pipeline.advance(&mut self.ctx)
    }

    /// Runs one turn and returns how long each system and each phase dispatch took. `step`
    /// never reads the clock.
    pub fn step_timed(&mut self) -> Result<Vec<(&'static str, std::time::Duration)>, SimError> {
        self.pipeline.advance_timed(&mut self.ctx)
    }

    /// Runs one turn timing each system with a caller clock in milliseconds; the turn's results
    /// are the same as `step`.
    pub fn step_clocked(
        &mut self,
        now: &mut dyn FnMut() -> f64,
    ) -> Result<Vec<(&'static str, f64)>, SimError> {
        self.pipeline.advance_clocked(&mut self.ctx, now)
    }

    /// How many threads this simulation's parallel sections use from now on (at least one). The
    /// turn's results are the same for every count.
    pub fn set_workers(&mut self, workers: usize) {
        self.ctx.services.fork_join = crate::parallel::ForkJoin::new(workers);
    }

    pub fn workers(&self) -> usize {
        self.ctx.services.fork_join.workers()
    }

    /// Feature `probe`: the clock (milliseconds) this simulation's probe timers read during
    /// `step_clocked`; without it the probe keeps counters only.
    #[cfg(feature = "probe")]
    pub fn set_probe_clock(&mut self, clock: crate::probe::ProbeClock) {
        self.ctx.world.probe.set_clock(clock);
    }

    /// Feature `probe`: the counters of this simulation's last `step_clocked` (reset each turn).
    #[cfg(feature = "probe")]
    pub fn probe_counters(&self) -> Vec<(&'static str, u64)> {
        self.ctx.world.probe().counters()
    }

    /// Feature `probe`: the timer rows (milliseconds) of the last probed span: the last
    /// `step_clocked`, or the opening assignment before the first turn.
    #[cfg(feature = "probe")]
    pub fn probe_rows(&self) -> Vec<(&'static str, f64)> {
        self.ctx.world.probe().rows()
    }

    /// Feature `probe`: how many times each probe row of the last `step_clocked` ran.
    #[cfg(feature = "probe")]
    pub fn probe_calls(&self) -> Vec<(&'static str, u64)> {
        self.ctx.world.probe().calls()
    }

    /// Feature `probe`: how many entries the lists of the world hold, and how many still act.
    #[cfg(feature = "probe")]
    pub fn probe_census(&self) -> Vec<crate::probe::census::Entries> {
        crate::probe::census::Census::of(&self.ctx)
    }

    /// Feature `probe`: the bytes of each part of the saved statistics section.
    #[cfg(feature = "probe")]
    pub fn probe_statistics_parts(&self) -> Vec<(&'static str, usize)> {
        crate::stats::probe_section_parts(&self.ctx.world)
    }

    /// What the Commands phase would answer for `cmd` now, without applying it (a UI preview,
    /// C# calling `ICommand.Validate`). Runs `prepare` then `validate`, then puts the unsaved
    /// bond-offer cache back as it was, so a preview leaves no trace in the coming turn (unlike
    /// C#, where a preview refreshes the cache; that parity is dropped by decision).
    pub fn preview(&mut self, cmd: &dyn Command) -> CommandResult {
        let offers = self.ctx.services.try_get::<BondOffers>().cloned();
        cmd.prepare(&mut self.ctx);
        let result = cmd.validate(&self.ctx);
        if let (Some(offers), Some(slot)) = (offers, self.ctx.services.try_get_mut::<BondOffers>())
        {
            *slot = offers;
        }
        result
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
        write_save(&header, &sections)
    }

    /// Builds a world from the definitions and the save's seed, then reads every section of the save
    /// into it. The save must come from the same definitions and map.
    pub fn load(db: GameDatabase, map: MapDef, bytes: &[u8]) -> Result<Simulation, SimError> {
        Self::load_with(db, map, bytes, |b| b)
    }

    /// `load` with the eras the save was made with. One that no eras of `source` fit is refused like
    /// any save of other definitions.
    pub fn open(source: &dyn DataSource, bytes: &[u8]) -> Result<Simulation, SimError> {
        let (header, _) = read_save_borrowed(bytes)?;
        let span = EraSpan::of_hash(source, header.data_hash).unwrap_or(EraSpan::FIRST);
        let unread = |error: fes_data::DataError| SimError::Invalid(error.to_string());
        let db = GameDatabase::load_eras(source, span).map_err(unread)?;
        Self::load(db, MapDef::load(source).map_err(unread)?, bytes)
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
        crate::agents::tile_works::prepare_load(&mut sim.ctx, &sections)?;
        sim.ctx.world.load_sections(&sections)?;
        let reason = unsettled_pooled_state(&sim.ctx.world);
        if let Some(reason) = reason {
            return Err(SimError::Invalid(format!("Save turn {} contains {reason} without identifiable counterparties. Keep the original for an explicit migration, or start a new game.", header.turn)));
        }
        crate::agents::eras::validate(&sim.ctx)?;
        crate::agents::research::validate(&sim.ctx)?;
        crate::agents::private_banks::validate(&sim.ctx)?;
        crate::agents::private_banks::lender::rate_older_loans(&mut sim.ctx.world);
        crate::agents::intermediation::agency::owe_older_commissions(&mut sim.ctx.world);
        if let Some(markets) = sim.ctx.world.try_get::<crate::economy::MarketStore>() {
            markets.validate_lot_owners(&sim.ctx)?;
            crate::agents::receipts::validate(&sim.ctx)?;
            crate::economy::sovereign_sales::validate_offers(&sim.ctx)?;
            crate::economy::credibility::validate_supply(&sim.ctx)?;
            crate::economy::hoards::validate(&sim.ctx)?;
            crate::agents::known_quotes::validate(&sim.ctx)?;
            crate::economy::MarketStore::refresh_sale_currencies(&mut sim.ctx);
        }
        validate_cargo(&sim.ctx)?;
        crate::agents::credit::validate_secured_bills(&sim.ctx)?;
        crate::economy::fiscal::validate(&sim.ctx.world)?;
        debug_assert!(crate::agents::banks::claims_fit(&sim.ctx.world));
        crate::stats::load_section(&mut sim.ctx.world, &stats)?;
        crate::agents::plots::validate(&sim.ctx)?;
        crate::agents::road_works::validate(&sim.ctx)?;
        crate::agents::local_rule::validate(&sim.ctx)?;
        crate::agents::start::history::restore_roads(&mut sim.ctx)?;
        sim.pipeline.notify_loaded(&mut sim.ctx)?;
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
