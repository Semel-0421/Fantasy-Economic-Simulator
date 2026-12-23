//! The harvest calendar and the harvest forecast of a place.
use crate::context::SimContext;
use crate::seasons::calendar::Calendar;
use crate::seasons::forecast::{forecast, ForecastRow};
use crate::world::NodeTable;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct SeasonRow {
    /// Base good.
    pub good: i32,
    /// Week of the year in which the season usually starts, 0-based.
    pub start_week: i32,
    pub length: i32,
    /// Weeks to the next start; never 0.
    pub weeks_to_start: i32,
    pub in_season: bool,
}

/// One row per seasonal good; none for a node that is not on the map.
pub fn calendar_view(ctx: &SimContext, node: i32) -> Vec<SeasonRow> {
    let Some(calendar) = calendar_at(ctx, node) else {
        return Vec::new();
    };
    let turn = ctx.turn();
    let row = |&good: &i32| {
        Some(SeasonRow {
            good,
            start_week: calendar.usual_start_week(node, good)?,
            length: calendar.harvest(node, good, turn)?.length,
            weeks_to_start: calendar.weeks_to_next_start(node, good, turn)?,
            in_season: calendar.week_in_season(node, good, turn).is_some(),
        })
    };
    calendar.goods().iter().filter_map(row).collect()
}

/// The harvests of the place that are forecast this week.
pub fn forecast_view(ctx: &SimContext, node: i32) -> Vec<ForecastRow> {
    let config = &ctx.services.database.config;
    calendar_at(ctx, node).map_or_else(Vec::new, |calendar| {
        forecast(calendar, config, node, ctx.turn())
    })
}

fn calendar_at(ctx: &SimContext, node: i32) -> Option<&Calendar> {
    let nodes = ctx.services.get::<NodeTable>().count();
    let known = usize::try_from(node).is_ok_and(|node| node < nodes);
    known.then(|| ctx.services.get::<Calendar>())
}
