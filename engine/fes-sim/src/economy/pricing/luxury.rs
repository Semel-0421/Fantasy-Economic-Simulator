//! How much the households of a place want luxuries: by their income, by what the rich have put by
//! (DEC-127) and, of what shows, by the pace of the race with the next town (splendour design SR4).
use crate::economy::{HouseholdCash, HouseholdState};
use fes_core::Fx;
use fes_data::SimulationConfig;

/// Relative to a default place of the level, raw Q16.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LuxuryWeights {
    pub ordinary: i64,
    /// Of goods that show.
    pub fine: i64,
}

impl LuxuryWeights {
    pub fn of(self, shows: bool) -> i64 {
        if shows {
            self.fine
        } else {
            self.ordinary
        }
    }
}

pub fn luxury_weights(
    cash: &HouseholdCash,
    households: &HouseholdState,
    node: usize,
    level: usize,
    pace: i32,
    config: &SimulationConfig,
) -> LuxuryWeights {
    let weekly_income = Fx::mul_int_clamped(
        households.population[node],
        households.income_per_head[node],
    );
    let wealth = cash.luxury_wealth_mul(
        node,
        weekly_income,
        config.luxury_wealth_per_year.raw(),
        config.luxury_wealth_cap.raw(),
    );
    let ordinary = households.luxury_weight(node, level, config) * Fx::from_raw(wealth);
    LuxuryWeights {
        ordinary: ordinary.raw(),
        fine: (ordinary * Fx::from_permille(i64::from(pace))).raw(),
    }
}
