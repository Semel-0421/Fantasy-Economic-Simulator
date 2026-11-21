//! The storage loss of unsold raw stock (stock-decay plan, Task 1).

use super::reader::{bad, Reader};
use super::SimulationConfig;
use crate::DataError;

pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    c.market_decay_permille = r.int("market.decay_permille", c.market_decay_permille)?;
    c.market_decay_cover_weeks = r.int("market.decay_cover_weeks", c.market_decay_cover_weeks)?;
    if !(0..=1000).contains(&c.market_decay_permille) {
        return Err(bad(
            "config.csv: market.decay_permille needs 0 to 1000 permille of the stock above cover.",
        ));
    }
    if c.market_decay_cover_weeks < 0 {
        return Err(bad(
            "config.csv: market.decay_cover_weeks needs 0 or more weeks of demand.",
        ));
    }
    Ok(())
}
