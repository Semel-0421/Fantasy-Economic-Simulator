//! Phases, systems and the turn pipeline (C# `Core/Pipeline.cs`).
use crate::agents::companies;
use crate::agents::intermediation::carriage::utilisation;
use crate::agents::intermediation::{hiring::Conversion, tax::settle_weekly_company_tax};
use crate::agents::regional_guilds::books as guild_books;
use crate::context::SimContext;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::error::SimError;
use crate::world::NodeTable;

/// Fixed turn phases. Systems in a phase run in (order, id) order; events dispatch after each phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SimPhase {
    Commands = 0,
    Lod = 1,
    Environment = 2,
    Production = 3,
    Agents = 4,
    Markets = 5,
    Finance = 6,
    Guidance = 7,
    Cleanup = 8,
}

/// Named order bands inside a phase.
pub mod sim_order {
    pub const EARLY: i32 = -100;
    pub const DEFAULT: i32 = 0;
    pub const LATE: i32 = 100;
}

/// A unit of simulation behavior, registered from a module.
pub trait System: Send {
    #[cfg(feature = "testing")]
    fn live_values(&self) -> Vec<crate::testing::LiveValue> {
        Vec::new()
    }
    /// Stable id, e.g. "economy.pricing"; also keys the system's RNG stream.
    fn id(&self) -> &'static str;
    fn phase(&self) -> SimPhase;
    fn order(&self) -> i32 {
        0
    }
    /// Called once after every module has registered.
    fn initialize(&mut self, _ctx: &mut SimContext) -> Result<(), SimError> {
        Ok(())
    }
    /// Rebuilds derived (non-saved) state after a save is loaded.
    fn on_loaded(&mut self, _ctx: &mut SimContext) -> Result<(), SimError> {
        Ok(())
    }
    fn execute(&mut self, ctx: &mut SimContext) -> Result<(), SimError>;
}

/// C# `string.CompareOrdinal`: compares UTF-16 code units, which differs from byte order for
/// characters above U+FFFF versus U+E000..U+FFFF.
pub fn ordinal_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

pub struct TurnPipeline {
    systems: Vec<Box<dyn System>>,
}

impl TurnPipeline {
    #[cfg(feature = "testing")]
    pub(crate) fn live_values(&self) -> Vec<crate::testing::LiveValue> {
        self.systems.iter().flat_map(|s| s.live_values()).collect()
    }
    /// Sorted by (phase, order, id ordinal); the sort is stable.
    pub fn new(mut systems: Vec<Box<dyn System>>) -> Self {
        systems.sort_by(|a, b| {
            (a.phase(), a.order())
                .cmp(&(b.phase(), b.order()))
                .then_with(|| ordinal_cmp(a.id(), b.id()))
        });
        Self { systems }
    }

    pub fn system_ids(&self) -> Vec<&'static str> {
        self.systems.iter().map(|s| s.id()).collect()
    }

    pub fn initialize(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        for s in &mut self.systems {
            s.initialize(ctx)?;
        }
        Ok(())
    }

    /// Clears per-turn transient state and lets systems rebuild derived state after a load.
    pub fn notify_loaded(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        ctx.commands.clear();
        ctx.events.reset();
        for s in &mut self.systems {
            s.on_loaded(ctx)?;
        }
        Ok(())
    }

    /// Runs the system with this id once, outside a turn (used by the step-replay harness).
    pub fn run_system(&mut self, id: &str, ctx: &mut SimContext) -> Result<(), SimError> {
        match self.systems.iter_mut().find(|s| s.id() == id) {
            Some(s) => run_step(s.as_mut(), ctx),
            None => Err(SimError::Invalid(format!(
                "no system '{id}' in the pipeline"
            ))),
        }
    }

    /// Like `advance`, but returns each system's run time and the event dispatch time of each phase
    /// (labelled `dispatch`), for profiling.
    pub fn advance_timed(
        &mut self,
        ctx: &mut SimContext,
    ) -> Result<Vec<(&'static str, std::time::Duration)>, SimError> {
        let origin = std::time::Instant::now();
        let mut now = || origin.elapsed().as_secs_f64() * 1000.0;
        let times = self.advance_clocked(ctx, &mut now)?;
        Ok(times
            .into_iter()
            .map(|(id, ms)| (id, std::time::Duration::from_secs_f64(ms / 1000.0)))
            .collect())
    }

    /// Like `advance_timed`, with the clock (milliseconds) supplied by the caller. Returns
    /// milliseconds per system and per dispatch.
    pub fn advance_clocked(
        &mut self,
        ctx: &mut SimContext,
        now: &mut dyn FnMut() -> f64,
    ) -> Result<Vec<(&'static str, f64)>, SimError> {
        // With feature `probe`, the `begin:*`/`finish:*` steps and sub-timers follow the system
        // rows (see `crate::probe`); without it the probe rows are empty.
        ctx.world.probe().open();
        let times = self.run_clocked(ctx, now);
        ctx.world.journal_archive.report(ctx.world.probe());
        let rows = ctx.world.probe().close();
        let mut times = times?;
        times.extend(rows);
        Ok(times)
    }

    fn run_clocked(
        &mut self,
        ctx: &mut SimContext,
        now: &mut dyn FnMut() -> f64,
    ) -> Result<Vec<(&'static str, f64)>, SimError> {
        let mut times = Vec::with_capacity(self.systems.len() + 9);
        ctx.timed("turn/opening", crate::turn_opening::start_systems)?;
        let mut i = 0;
        while i < self.systems.len() {
            let phase = self.systems[i].phase();
            while i < self.systems.len() && self.systems[i].phase() == phase {
                let start = now();
                run_step(self.systems[i].as_mut(), ctx)?;
                times.push((self.systems[i].id(), now() - start));
                i += 1;
            }
            let start = now();
            dispatch_phase(ctx)?;
            times.push(("dispatch", now() - start));
        }
        ctx.timed("turn/end", finish_turn)?;
        ctx.timed("turn/record_sizes", |ctx| crate::probe::record_sizes(ctx));
        Ok(times)
    }

    /// Every system's id, phase and order, in pipeline order.
    pub fn system_infos(&self) -> Vec<(&'static str, SimPhase, i32)> {
        self.systems
            .iter()
            .map(|s| (s.id(), s.phase(), s.order()))
            .collect()
    }

    /// Like `advance`, calling `observe` after the turn opening (`opening`), each system
    /// (`system:<id>`), each phase's event dispatch (`dispatch:<phase>`) and the clock (`clock`).
    pub fn advance_observed(
        &mut self,
        ctx: &mut SimContext,
        observe: &mut dyn FnMut(&str, &SimContext) -> Result<(), SimError>,
    ) -> Result<(), SimError> {
        crate::turn_opening::start_systems(ctx)?;
        observe("opening", ctx)?;
        let mut i = 0;
        while i < self.systems.len() {
            let phase = self.systems[i].phase();
            while i < self.systems.len() && self.systems[i].phase() == phase {
                run_step(self.systems[i].as_mut(), ctx)?;
                observe(&format!("system:{}", self.systems[i].id()), ctx)?;
                i += 1;
            }
            dispatch_phase(ctx)?;
            observe(&format!("dispatch:{phase:?}"), ctx)?;
        }
        finish_turn(ctx)?;
        observe("clock", ctx)
    }

    pub fn advance(&mut self, ctx: &mut SimContext) -> Result<(), SimError> {
        crate::turn_opening::start_systems(ctx)?;
        let mut i = 0;
        while i < self.systems.len() {
            let phase = self.systems[i].phase();
            while i < self.systems.len() && self.systems[i].phase() == phase {
                run_step(self.systems[i].as_mut(), ctx)?;
                i += 1;
            }
            dispatch_phase(ctx)?;
        }
        finish_turn(ctx)?;
        Ok(())
    }
}

pub(crate) fn begin_turn(ctx: &mut SimContext) -> Result<(), SimError> {
    use crate::agents::facilities::remote_sale::queue_facility_hires;
    use crate::agents::intermediation::hiring::lifecycle::open_quarter;
    use crate::agents::intermediation::relocation;
    use crate::agents::intermediation::tax::{
        prepare_company_tax_periods, prepare_opening_company_tax_periods,
    };
    use crate::economy::MarketStore;
    let contracts = ctx
        .services
        .try_get::<crate::builder::ContractsRemoved>()
        .is_none();
    if contracts {
        ctx.timed("begin:grow_late_debts", |ctx| {
            let config = &ctx.services.database.config;
            crate::agents::intermediation::interest::grow_late_debts(&mut ctx.world, config);
        });
    }
    let moving = contracts && relocation::opening_has_relocations(&ctx.world);
    if moving {
        // Collect the transient facility requests before an opening FX posting closes that window.
        ctx.timed("begin:queue_facility_hires", queue_facility_hires)?;
        ctx.timed("begin:advance_at_opening", relocation::advance_at_opening);
    }
    if contracts {
        let label = "begin:prepare_opening_company_tax_periods";
        ctx.timed(label, prepare_opening_company_tax_periods);
    }
    ctx.timed(
        "begin:refresh_sale_currencies",
        MarketStore::refresh_sale_currencies,
    );
    ctx.timed("begin:bond_evidence", crate::stats::bond_evidence::begin);
    if contracts {
        if !moving {
            ctx.timed("begin:queue_facility_hires", queue_facility_hires)?;
        }
        ctx.timed("begin:open_quarter", |ctx| {
            MarketStore::with_shelf_owners(ctx, open_quarter)
        })?;
        if ctx.turn() % crate::clock::WEEKS_PER_QUARTER == 0 {
            ctx.timed(
                "begin:prepare_company_tax_periods",
                prepare_company_tax_periods,
            );
        }
        ctx.timed("begin:relocation_dispatch", relocation::dispatch);
        if moving {
            let label = "begin:refresh_sale_currencies_moving";
            ctx.timed(label, MarketStore::refresh_sale_currencies);
        }
    }
    // `open_quarter` may form a company: the claim columns follow for a save in the open week.
    crate::agents::banks::sync_group_claims(&mut ctx.world);
    debug_assert!(crate::agents::banks::claims_fit(&ctx.world));
    crate::economy::emergency::open_week(&mut ctx.world);
    Ok(())
}

/// Runs one system. It may add a group: the claim columns follow before the next step sees them.
pub(crate) fn run_step(system: &mut dyn System, ctx: &mut SimContext) -> Result<(), SimError> {
    system.execute(ctx)?;
    crate::agents::banks::sync_group_claims(&mut ctx.world);
    Ok(())
}

/// Dispatches a phase's events, whose handlers may add a group as a system may.
pub(crate) fn dispatch_phase(ctx: &mut SimContext) -> Result<(), SimError> {
    ctx.dispatch_events()?;
    crate::agents::banks::sync_group_claims(&mut ctx.world);
    Ok(())
}

/// The dealers settle first, for the fiscal week counts their tax; the houses' books come last, for
/// they count their share of it. All read the journal while it holds every record of the turn.
fn close_public_books(ctx: &mut SimContext) {
    ctx.timed("finish:trade_books", crate::agents::trade_books::close_week);
    ctx.timed("finish:fiscal_week", crate::economy::fiscal::close_week);
    ctx.timed("finish:local_rule", crate::agents::local_rule::close_week);
    ctx.timed("finish:splendour", crate::agents::splendour::close_week);
    ctx.timed("finish:guild_books", guild_books::close_week);
    ctx.timed("finish:discontent", crate::agents::discontent::close_week);
}

/// Agreements and sites that are over. The statistics have closed the quarter and its journal: no
/// posting names a cleared id.
fn clear_closed(ctx: &mut SimContext, contracts: bool) {
    if contracts {
        let clear = crate::agents::contracts::finished::clear_finished;
        ctx.timed("finish:clear_agreements", clear);
    }
    crate::agents::buildings::forget_orderers(ctx);
}

/// The week's company tax, then what else is late.
fn settle_company_debts(ctx: &mut SimContext) -> Result<(), SimError> {
    let Some(nodes) = ctx.services.try_get::<NodeTable>() else {
        return Ok(());
    };
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let mut conversion = Conversion {
        budget: &mut budget,
        fee_rate: ctx.services.database.config.exchange_fee,
    };
    let fork = ctx.services.fork_join;
    let config = &ctx.services.database.config;
    let tax = ctx.world.timed("finish:company_tax", |world| {
        settle_weekly_company_tax(world, nodes, &mut conversion, config, fork)
    });
    if tax.is_ok() {
        ctx.world.timed("finish:operating_arrears", |world| {
            crate::agents::intermediation::arrears::collect_operating_arrears(
                world,
                nodes,
                &mut conversion,
            )
        });
    }
    budget.put_back(&mut ctx.world);
    tax
}

/// Close period statistics after the final dispatch while the clock still names this turn.
pub(crate) fn finish_turn(ctx: &mut SimContext) -> Result<(), SimError> {
    crate::agents::sites::finish_player_roads(ctx);
    ctx.timed("finish:consignments", |ctx| {
        for sale in ctx.world.journal.player_consignments.drain(..) {
            ctx.events.publish(sale);
        }
    });
    ctx.timed(
        "finish:write_offs",
        crate::agents::private_banks::lender::publish_write_offs,
    );
    ctx.timed(
        "finish:accrue_storage",
        crate::economy::settlement::accrue_storage,
    )?;
    let contracts = ctx
        .services
        .try_get::<crate::builder::ContractsRemoved>()
        .is_none();
    if contracts {
        let finish_week = crate::agents::intermediation::agency::finish_week;
        ctx.timed("finish:agency_finish_week", finish_week);
        let retained = crate::agents::intermediation::partnership::closing::pay_retained;
        ctx.timed("finish:retained_companies", retained);
    }
    if contracts {
        settle_company_debts(ctx)?;
    }
    let looked_after = ctx.timed("finish:companies", companies::week::close_week);
    // It compares the closing balances, so what a company pays at its end comes before it.
    ctx.timed("finish:bond_evidence", crate::stats::bond_evidence::close);
    ctx.timed(
        "finish:surplus_levy",
        crate::agents::labor_market::levy_surplus,
    );
    if contracts && ctx.services.try_get::<NodeTable>().is_some() {
        let close = crate::agents::intermediation::partnership::week::close_merchant_week;
        ctx.timed("finish:merchant_week", close)?;
    }
    close_public_books(ctx);
    companies::freeze::check(&ctx.world, looked_after);
    ctx.timed("finish:stats", crate::stats::finish_turn);
    if ctx.events.pending_len() > 0 {
        ctx.timed("finish:dispatch", dispatch_phase)?;
    }
    ctx.timed("finish:news", crate::stats::news::finish_week);
    if contracts {
        ctx.timed("finish:utilisation_quarter", utilisation::finish_quarter);
    }
    clear_closed(ctx, contracts);
    // Plan 4c V0: the year-end snapshot after the last wallet movement of week 51, before the
    // new year's mint; the claim columns follow the group table for a save between turns.
    ctx.timed(
        "finish:fiscal_year_end",
        crate::economy::fiscal_year::snapshot_year_end,
    );
    ctx.timed(
        "finish:mining_year",
        crate::economy::mining_rights::close_year,
    );
    crate::agents::banks::sync_group_claims(&mut ctx.world);
    debug_assert!(crate::agents::banks::claims_fit(&ctx.world));
    crate::turn_opening::reset(ctx);
    ctx.timed("finish:join_lots", crate::economy::markets::join_deliveries);
    ctx.clock_mut().advance();
    Ok(())
}
