//! The macro figures the statistics office has released, for the front end.
use crate::clock::{WEEKS_PER_QUARTER, WEEKS_PER_YEAR};
use crate::stats::aggregate::{Scope, QUARTER_HISTORY, YEAR_HISTORY};
use crate::stats::macro_accounts::published;
use crate::stats::macro_accounts::release::{gdp_lines, money_lines, Line, Unit};
use crate::stats::office::Period;
use crate::SimContext;

const QUARTERS: i32 = WEEKS_PER_YEAR / WEEKS_PER_QUARTER;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct EraStatistics {
    pub curve: Vec<crate::agents::eras::EraYear>,
    pub royalties: Vec<crate::agents::eras::ResearchYear>,
}

pub fn era_statistics(ctx: &SimContext) -> EraStatistics {
    let state = ctx.world.get::<crate::agents::eras::TradeState>();
    EraStatistics {
        curve: state.curve.clone(),
        royalties: state.royalties.clone(),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MacroView {
    pub year: i32,
    /// 0 for the year.
    pub quarter: u8,
    /// The turn at which the office released it.
    pub release_week: i32,
    pub lines: Vec<MacroLineView>,
}

/// The value is a decimal string: a sum may pass what a JavaScript number holds.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct MacroLineView {
    pub key: &'static str,
    pub value: String,
    /// `coins`, `permille`, `ratio_q16` or `units`.
    pub unit: &'static str,
}

/// Q16 to a whole number, halves up.
fn whole(value: i128) -> i128 {
    (value + 32_768) >> 16
}

fn line_view(line: &Line) -> MacroLineView {
    let (value, unit) = match line.unit {
        Unit::Coins => (whole(line.value), "coins"),
        Unit::Rate => (whole(line.value * 1000), "permille"),
        Unit::Ratio => (line.value, "ratio_q16"),
        Unit::Units => (line.value, "units"),
    };
    MacroLineView {
        key: line.key,
        value: value.to_string(),
        unit,
    }
}

/// Whether the office shows a period, and if not, why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum MacroStatus {
    /// `macro_release` has it.
    Released,
    /// Held back: the period is not over.
    Running,
    /// Held back: the period is over, and the office publishes it at `release_week`.
    Compiling,
    /// Its release week has passed, but the office has no figures of it for the scope: it was not
    /// observed in full, or it is older than what the office keeps.
    NoFigures,
}

/// A period of the statistics office, released or held back. The release week is a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MacroPeriodView {
    pub year: i32,
    /// 0 for the year.
    pub quarter: u8,
    pub release_week: i32,
    pub status: MacroStatus,
}

fn lag(ctx: &SimContext) -> u32 {
    ctx.services.database.config.statistics_publish_lag_weeks
}

fn release_week(ctx: &SimContext, period: Period) -> Option<i32> {
    i32::try_from(period.release_week(lag(ctx))?).ok()
}

/// None for a period that cannot exist.
pub fn macro_period(ctx: &SimContext, scope: Scope, period: Period) -> Option<MacroPeriodView> {
    let (year, quarter) = period.key()?;
    let now = ctx.turn();
    let status = if i64::from(now) < period.end_week()? {
        MacroStatus::Running
    } else if !period.released(now, lag(ctx)) {
        MacroStatus::Compiling
    } else if published(ctx, scope, period).is_none() {
        MacroStatus::NoFigures
    } else {
        MacroStatus::Released
    };
    Some(MacroPeriodView {
        year,
        quarter,
        release_week: release_week(ctx, period)?,
        status,
    })
}

/// The quarters and then the years the office keeps, each list oldest first and up to the one
/// that runs now.
pub fn macro_calendar(ctx: &SimContext, scope: Scope) -> Vec<MacroPeriodView> {
    let clock = ctx.clock();
    let year = clock.year() + 1;
    let now = clock.year() * QUARTERS + clock.week() / WEEKS_PER_QUARTER;
    let quarters = (now - QUARTER_HISTORY as i32).max(0)..=now;
    let quarters = quarters.map(|q| Period::Quarter(q / QUARTERS + 1, (q % QUARTERS + 1) as u8));
    let years = ((year - YEAR_HISTORY as i32).max(1)..=year).map(Period::Year);
    let periods = quarters.chain(years);
    periods
        .filter_map(|period| macro_period(ctx, scope, period))
        .collect()
}

pub fn macro_release(ctx: &SimContext, scope: Scope, period: Period) -> Option<MacroView> {
    let (year, quarter) = period.key()?;
    let figures = published(ctx, scope, period)?;
    let mut lines = gdp_lines(figures, scope);
    lines.extend(money_lines(figures));
    Some(MacroView {
        year,
        quarter,
        release_week: release_week(ctx, period)?,
        lines: lines.iter().map(line_view).collect(),
    })
}
