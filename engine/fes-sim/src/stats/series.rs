//! History the statistics office keeps beside its other evidence: saved in the statistics section,
//! outside the world hash, and read by no agent (the published figures are the way out).
use crate::stats::macro_accounts::real::{ReferencePrices, REFERENCE_YEAR};
use crate::stats::macro_accounts::record::{self, BoundaryFlows, BoundaryTotals, PublicWageMarks};
use crate::stats::macro_accounts::MacroStore;
use crate::world::{NodeTable, WorldState};
use fes_core::{GoodId, QualityGrade, WorldLevel};

pub mod demand_moments;
pub mod idle;
pub mod inputs;
pub mod labour;
mod moments;
pub mod okun;
pub mod period;
pub mod price_moments;
pub mod rates;
pub mod shares;
pub use period::{PeriodRows, PeriodSeries};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatsSeries {
    /// The boundary lines of the macro accounts by region.
    pub boundary: BoundaryFlows,
    pub public_wages: PublicWageMarks,
    /// Prices for real GDP, starting in year 2 and linked at each later change of base.
    pub references: Vec<ReferencePrices>,
    pub(crate) figures: MacroStore,
    /// H9: unemployment against the output gap.
    pub okun: okun::OkunBook,
    /// H3: the rate every issuer's bonds accrue at.
    pub rates: rates::RateHistory,
    /// H1: weekly log price changes of every market cell.
    pub prices: price_moments::PriceMoments,
    /// H6: sales and price of every good by scope.
    pub demand: demand_moments::DemandBook,
    /// H5: what the facilities did with their weeks.
    pub idle: idle::IdleLog,
    /// H2: quarter-end share prices and the continents' share indices.
    pub shares: shares::ShareHistory,
}

impl StatsSeries {
    /// Year 2 opens the series. At later joins the old prices cover the entire link year.
    pub(crate) fn reference_for(&self, year: i32) -> Option<&ReferencePrices> {
        self.references
            .iter()
            .rev()
            .find(|base| base.year < year || (year == REFERENCE_YEAR && base.year == year))
    }

    pub(crate) fn valid_for(&self, world: &WorldState, mid_turn: bool) -> bool {
        let facilities = world
            .try_get::<crate::agents::FacilityTable>()
            .map_or(0, |table| table.count());
        let continents = world
            .try_get::<crate::economy::CurrencyState>()
            .map_or(0, |currency| currency.continent_count());
        let nodes = world
            .try_get::<crate::agents::PurseState>()
            .map_or(0, |purses| purses.node_float.len());
        let (cells, goods) = world
            .try_get::<crate::economy::MarketStore>()
            .map_or((0, 0), |m| (m.cell_count(), m.good_category.len() as i32));
        self.prices.valid_for(cells)
            && self.demand.iter().all(|(&(scope, good), row)| {
                scope.exists(nodes, continents)
                    && (0..goods).contains(&GoodId::from(good, QualityGrade::ALL[0]).0)
                    && row.valid()
            })
            && self.rates.valid_for(world)
            && self.shares.valid_for(world, facilities, continents)
            && idle::valid_for(&self.idle, nodes, mid_turn)
            && record::valid_flows(&self.boundary, nodes)
            && self
                .references
                .first()
                .is_none_or(|base| base.year == REFERENCE_YEAR && base.link.is_empty())
            && self
                .references
                .windows(2)
                .all(|pair| pair[0].year < pair[1].year)
            && self
                .references
                .iter()
                .all(|base| base.valid_for(goods, nodes, continents))
            && self.figures.valid_for(nodes, continents)
            && self
                .okun
                .iter()
                .all(|(scope, row)| scope.exists(nodes, continents) && row.valid())
    }

    /// The week's prices and sales, read before the quarter's journal is folded away.
    pub(crate) fn observe_week(ctx: &mut crate::SimContext) {
        let mark = ctx.world.probe().timer();
        let mut series = std::mem::take(&mut ctx.world.stats_series);
        let nodes = ctx.services.get::<crate::world::NodeTable>();
        let lambda = ctx.services.database.config.statistics_memory_week;
        let markets = ctx.world.get::<crate::economy::MarketStore>();
        let due = std::array::from_fn(|i| ctx.is_due(WorldLevel::ALL[i]));
        let periods =
            std::array::from_fn(|i| ctx.schedule.cadence(WorldLevel::ALL[i]).period as u32);
        series
            .prices
            .observe_week(nodes, markets, due, periods, lambda);
        ctx.world.probe().stop("stats/series/prices", mark);
        let mark = ctx.world.probe().timer();
        let units = demand_moments::week_units(&ctx.world, nodes, ctx.turn());
        demand_moments::observe_week(&mut series.demand, &units, lambda);
        ctx.world.probe().stop("stats/series/demand", mark);
        ctx.world.stats_series = series;
    }

    /// Counts the week into the period series.
    pub(crate) fn finish_week(&mut self, clock: &crate::clock::SimClock) {
        self.idle.finish_week(clock, idle::IdleTotals::add);
        self.boundary.finish_week(clock, BoundaryTotals::add);
    }

    /// Books the week's records on the boundary lines and forgets the marks of its public wages.
    pub(crate) fn record_boundary(world: &mut WorldState, nodes: &NodeTable, week: i32) {
        let mark = world.probe().timer();
        let mut flows = std::mem::take(&mut world.stats_series.boundary);
        record::record_week(&mut flows, world, nodes, week);
        world.stats_series.boundary = flows;
        world.stats_series.public_wages.ranges.clear();
        world.probe().stop("stats/series/boundary", mark);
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
        ctx.world.probe().stop("stats/series/shares", mark);
        let mark = ctx.world.probe().timer();
        series.rates.close_quarter(ctx);
        ctx.world.probe().stop("stats/series/rates", mark);
        let mark = ctx.world.probe().timer();
        if let Some(quarter) = ctx.world.stats_history.quarters.back() {
            let lambda = ctx.services.database.config.statistics_memory_quarter;
            demand_moments::close_quarter(&mut series.demand, quarter, lambda);
        }
        ctx.world.probe().stop("stats/series/demand", mark);
        let year = ctx.world.production_evidence.yearly.back();
        if let Some(year) =
            year.filter(|year| year.year == ctx.clock().year() + 1 && year.complete())
        {
            series.record_reference(ctx, year);
        }
        ctx.world.stats_series = series;
    }

    fn record_reference(
        &mut self,
        ctx: &crate::SimContext,
        year: &crate::stats::production_accounts::ProductionPeriod,
    ) {
        let nodes = ctx.services.get::<NodeTable>();
        let prices = match self.references.last() {
            None if year.year == REFERENCE_YEAR => {
                ReferencePrices::from_reference_year(year, nodes)
            }
            Some(old) if old.year < year.year && crate::stats::link_year(ctx, year.year) => {
                let Some(paid) = self
                    .boundary
                    .period(year.year, 0)
                    .filter(|p| p.weeks == year.weeks)
                else {
                    return;
                };
                ReferencePrices::linked(year, paid, nodes, old)
            }
            _ => return,
        };
        self.references.push(prices);
    }
}
