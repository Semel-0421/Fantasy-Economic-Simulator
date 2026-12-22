//! History the statistics office keeps beside its other evidence: saved in the statistics section,
//! outside the world hash, and read by no agent (the published figures are the way out).
use crate::world::WorldState;

pub mod idle;
pub mod inputs;
pub mod labour;
pub mod period;
pub mod shares;
pub use period::{PeriodRows, PeriodSeries};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatsSeries {
    /// H5: what the facilities did with their weeks.
    pub idle: idle::IdleLog,
    /// H2: quarter-end share prices and the continents' share indices.
    pub shares: shares::ShareHistory,
}

impl StatsSeries {
    pub(crate) fn valid_for(&self, world: &WorldState) -> bool {
        let facilities = world
            .try_get::<crate::agents::FacilityTable>()
            .map_or(0, |table| table.count());
        let continents = world
            .try_get::<crate::economy::CurrencyState>()
            .map_or(0, |currency| currency.continent_count());
        let nodes = world
            .try_get::<crate::agents::PurseState>()
            .map_or(0, |purses| purses.node_float.len());
        self.shares.valid_for(facilities, continents) && idle::valid_for(&self.idle, nodes)
    }

    /// Counts the week into the period series.
    pub(crate) fn finish_week(&mut self, clock: &crate::clock::SimClock) {
        self.idle.finish_week(clock, idle::IdleTotals::add);
    }

    /// The quarter-end points, taken once the quarter's flows are folded.
    pub(crate) fn close_quarter(ctx: &mut crate::SimContext) {
        let mark = ctx.world.probe().timer();
        let mut series = std::mem::take(&mut ctx.world.stats_series);
        if ctx
            .world
            .try_get::<crate::agents::share_capital::ShareCapital>()
            .is_some()
            && ctx
                .world
                .try_get::<crate::agents::securities::AssetMarkets>()
                .is_some()
            && ctx.services.try_get::<crate::world::NodeBanks>().is_some()
        {
            series.shares.close_quarter(ctx);
        }
        ctx.world.stats_series = series;
        ctx.world.probe().stop("stats/series/shares", mark);
    }
}
