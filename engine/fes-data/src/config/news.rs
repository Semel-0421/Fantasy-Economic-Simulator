use super::{statistics::permille, DataError, Reader, SimulationConfig};

const ERROR: &str = "news.tabloid_error_permille";
const WEIGHT: &str = "news.tabloid_weight_permille";
const RUMOUR: &str = "news.rumour_per_gap_permille";
const SKEW: &str = "news.leaning_skew_permille";

pub(super) fn read(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    c.news_tabloid_error_permille = permille(r, ERROR, 50)?;
    c.news_tabloid_weight_permille = permille(r, WEIGHT, 100)?;
    c.news_rumour_per_gap_permille = permille(r, RUMOUR, 50)?;
    c.news_leaning_skew_permille = permille(r, SKEW, 200)?;
    Ok(())
}

pub(super) fn omit_defaults(c: &mut SimulationConfig) {
    for (key, value, default) in [
        (ERROR, c.news_tabloid_error_permille, 50),
        (WEIGHT, c.news_tabloid_weight_permille, 100),
        (RUMOUR, c.news_rumour_per_gap_permille, 50),
        (SKEW, c.news_leaning_skew_permille, 200),
    ] {
        if value == default {
            c.effective.remove(key);
        }
    }
}
