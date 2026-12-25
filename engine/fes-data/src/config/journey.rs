//! When two ways of a planned journey count as equal (tile territory, spec 7.4).
use super::reader::Reader;
use super::trail::within;
use super::SimulationConfig;
use crate::DataError;

const COST: i32 = 50;
const DANGER: i32 = 10;

/// Placeholders until the balancing pass.
pub(super) fn defaults(c: &mut SimulationConfig) {
    c.journey_cost_tolerance_permille = COST;
    c.journey_danger_tolerance_permille = DANGER;
}

pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    let cost = &mut c.journey_cost_tolerance_permille;
    *cost = within(r, "journey.cost_tolerance", *cost, 0, 1000)?;
    r.forget_default("journey.cost_tolerance", *cost == COST);
    let danger = &mut c.journey_danger_tolerance_permille;
    *danger = within(r, "journey.danger_tolerance", *danger, 0, 1000)?;
    r.forget_default("journey.danger_tolerance", *danger == DANGER);
    Ok(())
}
