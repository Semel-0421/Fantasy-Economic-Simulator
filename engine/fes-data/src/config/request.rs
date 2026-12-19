//! The request board's config: the facility input store and the requests (economy-flow spec 6.2, 6.3, 6.8, 6.9).

use super::reader::{bad, Reader};
use super::SimulationConfig;
use crate::DataError;

/// Request-board plan Task 3: a loaded merchant group may deliver its own cargo to a request.
pub(super) const LOADED_TAKES_KEY: &str = "request.loaded_takes";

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
    c.request_town_short_permille =
        r.int("request.town_short_permille", c.request_town_short_permille)?;
    c.request_town_short_weeks = r.int("request.town_short_weeks", c.request_town_short_weeks)?;
    c.request_town_cap_permille =
        r.int("request.town_cap_permille", c.request_town_cap_permille)?;
    if c.request_town_short_permille < 0
        || c.request_town_short_weeks < 1
        || c.request_town_cap_permille < 1000
    {
        return Err(bad(
            "config.csv: request town short share needs >= 0, short weeks >= 1 and the cap >= 1000 permille.",
        ));
    }
    c.request_bond_permille = r.int("request.bond_permille", c.request_bond_permille)?;
    if !(0..=1000).contains(&c.request_bond_permille) {
        return Err(bad(
            "config.csv: request.bond_permille needs 0 to 1000 permille of a lot's reward.",
        ));
    }
    let loaded = r.int(LOADED_TAKES_KEY, i32::from(c.request_loaded_takes))?;
    if !(0..=1).contains(&loaded) {
        return Err(bad("config.csv: request.loaded_takes needs 0 or 1."));
    }
    c.request_loaded_takes = loaded == 1;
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
