//! The living start's config: a sized world and the opening balances of its households and facilities.

use super::reader::{bad, Reader};
use super::SimulationConfig;
use crate::DataError;

pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    c.world_sized_start = r.flag("world.sized_start", c.world_sized_start)?;
    c.world_prehistory_weeks = r.int("world.prehistory_weeks", c.world_prehistory_weeks)?;
    c.start_facility_cash_weeks =
        r.int("start.facility_cash_weeks", c.start_facility_cash_weeks)?;
    c.start_stock_weeks = r.int("start.stock_weeks", c.start_stock_weeks)?;
    c.start_noble_purse_weeks = r.int("start.noble_purse_weeks", c.start_noble_purse_weeks)?;
    c.start_balance_spread_permille = r.int(
        "start.balance_spread_permille",
        c.start_balance_spread_permille,
    )?;
    c.start_history_events_min = r.int("start.history_events_min", c.start_history_events_min)?;
    c.start_history_events_max = r.int("start.history_events_max", c.start_history_events_max)?;
    if !(0..=104).contains(&c.world_prehistory_weeks) {
        return Err(bad("config.csv: world.prehistory_weeks needs 0 to 104."));
    }
    if c.start_facility_cash_weeks < 0 || c.start_stock_weeks < 0 || c.start_noble_purse_weeks < 0 {
        return Err(bad("config.csv: the start weeks need >= 0."));
    }
    if !(0..=1000).contains(&c.start_balance_spread_permille) {
        return Err(bad(
            "config.csv: start.balance_spread_permille needs 0 to 1000 permille.",
        ));
    }
    if c.start_history_events_min < 0 || c.start_history_events_max < c.start_history_events_min {
        return Err(bad(
            "config.csv: start.history_events_min needs >= 0 and <= start.history_events_max.",
        ));
    }
    if c.start_history_events_max > 16 {
        return Err(bad("config.csv: start.history_events_max needs <= 16."));
    }
    Ok(())
}
