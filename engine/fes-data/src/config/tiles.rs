//! How far the land of a settlement reaches (tile territory, spec 7.2).
use super::reader::Reader;
use super::trail::within;
use super::SimulationConfig;
use crate::DataError;

const CITY_RANGE: i32 = 2;
const VILLAGE_RANGE: i32 = 1;

/// Placeholders until the balancing pass; the map tool gives the holders by the same ranges.
pub(super) fn defaults(c: &mut SimulationConfig) {
    c.tile_city_range = CITY_RANGE;
    c.tile_village_range = VILLAGE_RANGE;
}

pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    for (key, range, default) in [
        ("tile.city_range", &mut c.tile_city_range, CITY_RANGE),
        (
            "tile.village_range",
            &mut c.tile_village_range,
            VILLAGE_RANGE,
        ),
    ] {
        *range = within(r, key, *range, 0, i32::MAX)?;
        r.forget_default(key, *range == default);
    }
    Ok(())
}
