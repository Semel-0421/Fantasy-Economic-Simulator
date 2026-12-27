//! The macro accounts of a scope: production, income and money, built from the production accounts
//! and the journal. `lines` holds the boundary, the tables that say what counts where.
mod close;
pub mod gdp;
pub mod lines;
pub mod money;
pub mod real;
pub mod record;
pub(crate) mod release;

use super::aggregate::{
    push_year, valid_history, Scope, MAX_FIGURE_Q16, QUARTER_HISTORY, YEAR_HISTORY,
};
use super::office::Period;
use super::save::{read_ring, write_ring, Reader, Wire, Writer};
use super::series::okun::close_year;
use super::series::StatsSeries;
use crate::{SimContext, SimError};
use gdp::{Income, Memo, Production};
use money::{Money, RealRates};
use real::Real;
use std::collections::{BTreeMap, VecDeque};
use std::io;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroFigures {
    pub production: Production,
    pub income: Income,
    pub memo: Memo,
    pub real: Option<Real>,
    pub money: Money,
    pub rates: Option<RealRates>,
}

impl Scope {
    /// Whether coins are issued for it: a currency area or the world.
    fn has_issuer(self) -> bool {
        matches!(self, Self::World | Self::Continent(_))
    }
}

impl MacroFigures {
    /// What `close::figures` can have written for the scope.
    fn valid(&self, scope: Scope) -> bool {
        let (made, earned, memo) = (&self.production, &self.income, &self.memo);
        let sides = made.amounts().into_iter().chain(earned.amounts());
        let mut amounts = sides.chain(memo.amounts());
        let has_rates = !matches!(scope, Scope::Region(_));
        amounts.all(|amount| (-MAX_FIGURE_Q16..=MAX_FIGURE_Q16).contains(&amount))
            && made.gdp() == earned.gdp()
            && memo.unpriced_output_units >= 0
            && memo.unpriced_input_units >= 0
            && self.real.is_none_or(|real| real.valid())
            && self.money.valid(scope.has_issuer())
            && (has_rates || self.rates.is_none())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct MacroPeriod {
    pub year: i32,
    /// 0 for the year.
    pub quarter: u8,
    pub by_scope: BTreeMap<Scope, MacroFigures>,
}

/// The figures of the closed periods. Its fields are private so that `published` is the only way
/// to them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MacroStore {
    quarters: VecDeque<MacroPeriod>,
    yearly: VecDeque<MacroPeriod>,
}

impl MacroStore {
    pub(crate) fn push(&mut self, period: MacroPeriod) {
        if period.quarter == 0 {
            push_year(&mut self.yearly, period);
            return;
        }
        self.quarters.push_back(period);
        if self.quarters.len() > QUARTER_HISTORY {
            self.quarters.pop_front();
        }
    }

    fn period(&self, year: i32, quarter: u8) -> Option<&MacroPeriod> {
        let mut periods = self.quarters.iter().chain(&self.yearly);
        periods.find(|p| (p.year, p.quarter) == (year, quarter))
    }

    pub(crate) fn valid_for(&self, nodes: usize, continents: usize) -> bool {
        let valid = |p: &MacroPeriod, annual: bool| {
            let quarters = if annual { 0..=0 } else { 1..=4 };
            let mut scopes = p.by_scope.iter();
            p.year > 0
                && quarters.contains(&p.quarter)
                && scopes.all(|(&scope, row)| scope.exists(nodes, continents) && row.valid(scope))
        };
        valid_history(&self.quarters, &self.yearly, valid, |p| (p.year, p.quarter))
    }
}

impl Wire for MacroStore {
    const MIN_BYTES: usize = 2 * usize::MIN_BYTES;

    fn write(&self, w: &mut Writer) -> io::Result<()> {
        write_ring(w, &self.quarters)?;
        write_ring(w, &self.yearly)
    }

    fn read(r: &mut Reader) -> Result<Self, SimError> {
        Ok(Self {
            quarters: read_ring(r, QUARTER_HISTORY)?,
            yearly: read_ring(r, YEAR_HISTORY)?,
        })
    }
}

/// The quarter-end points of the series, then the figures of the closed quarter and, after the
/// fourth, of the year.
pub(crate) fn close_period(ctx: &mut SimContext) {
    let mark = ctx.world.probe().timer();
    StatsSeries::close_quarter(ctx);
    let mut series = std::mem::take(&mut ctx.world.stats_series);
    let clock = ctx.clock();
    let year = clock.year() + 1;
    let quarter = (clock.week() / crate::clock::WEEKS_PER_QUARTER + 1) as u8;
    for quarter in [Some(quarter), (quarter == 4).then_some(0)] {
        let closed = quarter.and_then(|quarter| close::figures(ctx, &series, (year, quarter)));
        let Some(period) = closed else {
            continue;
        };
        if period.quarter == 0 {
            let lambda = ctx.services.database.config.statistics_memory_year;
            let held = ctx.world.regional_evidence.yearly.back();
            held.inspect(|held| close_year(&mut series.okun, &period, held, lambda));
        }
        series.figures.push(period);
    }
    ctx.world.stats_series = series;
    ctx.world.probe().stop("quarter_close/macro", mark);
}

/// The one read path: the office table, the view and every later NPC reader.
pub fn published(ctx: &SimContext, scope: Scope, period: Period) -> Option<&MacroFigures> {
    let (year, quarter) = period.key()?;
    let lag = ctx.services.database.config.statistics_publish_lag_weeks;
    let figures = &ctx.world.stats_series.figures;
    period.released(ctx.turn(), lag).then_some(())?;
    figures.period(year, quarter)?.by_scope.get(&scope)
}
