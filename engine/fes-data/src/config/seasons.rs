//! The harvest year, the forecast, kept stock and fresh-first eating (seasons design, stage 1).

use super::reader::{bad, Reader};
use super::SimulationConfig;
use crate::harvest::LONGEST_SEASON;
use crate::DataError;

/// The largest shift of a season's start, early or late (C4).
const LARGEST_SHIFT: i32 = 2;
const WEEKS: i32 = 52;

pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    for old in ["market.decay_permille", "market.decay_cover_weeks"] {
        if r.get(old).is_some() {
            return Err(bad(&format!(
                "config.csv: {old} is gone; each good's rate is goods.csv spoil_permille."
            )));
        }
    }
    let keys: [(&str, &mut i32); 7] = [
        (
            "households.fresh_premium_permille",
            &mut c.households_fresh_premium_permille,
        ),
        (
            "seasons.harvest_year_lead_weeks",
            &mut c.seasons_harvest_year_lead_weeks,
        ),
        (
            "seasons.forecast_lead_weeks",
            &mut c.seasons_forecast_lead_weeks,
        ),
        ("seasons.drought_permille", &mut c.seasons_drought_permille),
        ("seasons.bumper_permille", &mut c.seasons_bumper_permille),
        (
            "seasons.keep_spoil_permille",
            &mut c.seasons_keep_spoil_permille,
        ),
        ("seasons.min_offer_weeks", &mut c.seasons_min_offer_weeks),
    ];
    for (key, value) in keys {
        *value = r.int(key, *value)?;
    }
    let (lead, forecast) = (
        i64::from(c.seasons_harvest_year_lead_weeks),
        i64::from(c.seasons_forecast_lead_weeks),
    );
    let latest = i64::from(WEEKS - LONGEST_SEASON - LARGEST_SHIFT);
    if forecast < 0 || lead < forecast + i64::from(LARGEST_SHIFT) || lead > latest {
        return Err(bad(
            "config.csv: seasons.harvest_year_lead_weeks needs 2 weeks more than seasons.forecast_lead_weeks, and at most 10.",
        ));
    }
    if c.households_fresh_premium_permille <= 1000 {
        return Err(bad(
            "config.csv: households.fresh_premium_permille needs more than 1000.",
        ));
    }
    if c.seasons_drought_permille < 0 || c.seasons_bumper_permille < c.seasons_drought_permille {
        return Err(bad(
            "config.csv: seasons.drought_permille needs 0 up to seasons.bumper_permille.",
        ));
    }
    if !(0..=1000).contains(&c.seasons_keep_spoil_permille) || c.seasons_min_offer_weeks < 1 {
        return Err(bad(
            "config.csv: seasons.keep_spoil_permille needs 0 to 1000, seasons.min_offer_weeks 1 or more.",
        ));
    }
    Ok(())
}
