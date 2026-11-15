//! The request board's config: the facility input store (economy-flow spec 6.8, 6.9).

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
    Ok(())
}
