//! The request board's config: the facility input store and the requests (economy-flow spec 6.2, 6.3, 6.8, 6.9).

use super::reader::{bad, Reader};
use super::SimulationConfig;
use crate::DataError;

pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    c.request_store_weeks = r.int("request.store_weeks", c.request_store_weeks)?;
    c.request_store_cap_weeks = r.int("request.store_cap_weeks", c.request_store_cap_weeks)?;
    c.request_start_store_weeks =
        r.int("request.start_store_weeks", c.request_start_store_weeks)?;
    if c.request_store_weeks < 0
        || c.request_store_cap_weeks < c.request_store_weeks
        || c.request_start_store_weeks < 0
        || c.request_start_store_weeks > c.request_store_cap_weeks
    {
        return Err(bad(
            "config.csv: request store weeks need 0 <= start <= cap and target <= cap.",
        ));
    }
    c.request_reach_turns = r.int("request.reach_turns", c.request_reach_turns)?;
    c.request_deadline_weeks = r.int("request.deadline_weeks", c.request_deadline_weeks)?;
    c.request_start_premium_permille = r.int(
        "request.start_premium_permille",
        c.request_start_premium_permille,
    )?;
    c.request_weekly_rise_permille = r.int(
        "request.weekly_rise_permille",
        c.request_weekly_rise_permille,
    )?;
    c.request_facility_upkeep_floor_weeks = r.int(
        "request.facility_upkeep_floor_weeks",
        c.request_facility_upkeep_floor_weeks,
    )?;
    if c.request_reach_turns < 0
        || c.request_deadline_weeks < 1
        || c.request_start_premium_permille < 0
        || c.request_weekly_rise_permille < 0
        || c.request_facility_upkeep_floor_weeks < 0
    {
        return Err(bad(
            "config.csv: request reach, premium, rise and floor need >= 0 and the deadline >= 1 week.",
        ));
    }
    Ok(())
}
