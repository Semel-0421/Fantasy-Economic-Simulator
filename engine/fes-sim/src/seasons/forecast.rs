//! What is told of the coming harvests of a place: each good's shift and how good its yield is.
use super::calendar::Calendar;
use fes_data::SimulationConfig;

/// Yields under this are poor.
const FAIR_FROM: i32 = 950;
/// Yields over this are good.
const FAIR_TO: i32 = 1050;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum YieldBand {
    Poor,
    Fair,
    Good,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ForecastRow {
    /// Base good.
    pub good: i32,
    /// Weeks the season starts after (or before) its usual week.
    pub shift: i32,
    pub band: YieldBand,
    pub drought: bool,
    pub bumper: bool,
}

impl ForecastRow {
    pub(super) fn new(
        good: i32,
        shift: i32,
        yield_permille: i32,
        config: &SimulationConfig,
    ) -> Self {
        let band = match yield_permille {
            ..FAIR_FROM => YieldBand::Poor,
            FAIR_FROM..=FAIR_TO => YieldBand::Fair,
            _ => YieldBand::Good,
        };
        Self {
            good,
            shift,
            band,
            drought: yield_permille < config.seasons_drought_permille,
            bumper: yield_permille > config.seasons_bumper_permille,
        }
    }
}

/// The published rows at `turn`. The year's forecast opens before the first season of the place
/// and tells of every good's harvest of that year until its season ends.
pub fn forecast(
    calendar: &Calendar,
    config: &SimulationConfig,
    node: i32,
    turn: i32,
) -> Vec<ForecastRow> {
    let Some(year) = open_year(calendar, config.seasons_forecast_lead_weeks, node, turn) else {
        return Vec::new();
    };
    let rows = calendar.goods().iter().filter_map(|&good| {
        let harvest = calendar.harvest_at(node, good, year)?;
        (turn < harvest.start_turn + harvest.length)
            .then(|| ForecastRow::new(good, harvest.shift, harvest.yield_permille, config))
    });
    rows.collect()
}

/// The harvest year whose forecast opened last.
fn open_year(calendar: &Calendar, lead: i32, node: i32, turn: i32) -> Option<i32> {
    let leader = calendar.earliest_good(node)?;
    let now = calendar.harvest(node, leader, turn + lead)?.index;
    let opened = |&year: &i32| {
        calendar
            .harvest_at(node, leader, year)
            .is_some_and(|harvest| harvest.start_turn - lead <= turn)
    };
    (now - 1..=now).rev().find(opened)
}
