//! What a tile with a road costs (tile territory, spec 7.3), and what a road on it costs to build
//! (7.7).
use super::reader::{bad, Reader};
use super::trail::within;
use super::SimulationConfig;
use crate::{DataError, TileTerrain};

const TIME: [i32; 7] = [167, 167, 167, 250, 333, 167, 0];
const DETOUR: i32 = 250;
const CHARGE: [i32; 7] = [17, 17, 17, 34, 68, 17, 0];

/// A sixth of the price of a week, a tile.
const BUILD: i32 = 5_000;
const HIGHWAY: i32 = 16_700;

/// Placeholders until the balancing pass; water has no road and no key.
pub(super) fn defaults(c: &mut SimulationConfig) {
    c.road_tile_time_permille = TIME;
    c.road_tile_charge = CHARGE;
    c.road_base_fee = 0;
    c.road_build_cost_per_tile = BUILD;
    c.state_highway_cost_per_tile = HIGHWAY;
    c.road_entry_detour_permille = DETOUR;
}

pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    let land = TileTerrain::ALL.into_iter();
    for terrain in land.filter(|&terrain| terrain != TileTerrain::Water) {
        let (t, name) = (terrain as usize, terrain.name());
        for (key, value, default) in [
            ("time", &mut c.road_tile_time_permille[t], TIME[t]),
            ("charge", &mut c.road_tile_charge[t], CHARGE[t]),
        ] {
            let key = format!("road.{key}.{name}");
            *value = within(r, &key, *value, 1, i32::MAX)?;
            r.forget_default(&key, *value == default);
        }
    }
    for (key, value, least, default) in [
        ("road.base_fee", &mut c.road_base_fee, 0, 0),
        (
            "road.build_cost_per_tile",
            &mut c.road_build_cost_per_tile,
            1,
            BUILD,
        ),
        (
            "state.highway_cost_per_tile",
            &mut c.state_highway_cost_per_tile,
            1,
            HIGHWAY,
        ),
    ] {
        *value = within(r, key, *value, least, i32::MAX)?;
        r.forget_default(key, *value == default);
    }
    let detour = &mut c.road_entry_detour_permille;
    *detour = within(r, "road.entry_detour_permille", *detour, 0, 1000)?;
    r.forget_default("road.entry_detour_permille", *detour == DETOUR);
    Ok(())
}

impl SimulationConfig {
    /// Open ground must take longer than a road and charge at least `trail.min_cost_per_unit`
    /// times as much. Asked of a set whose tiles hold the roads.
    pub fn check_open_ground(&self) -> Result<(), DataError> {
        let least = i64::from(self.trail_min_cost_per_unit_permille);
        let land = TileTerrain::ALL.into_iter();
        for terrain in land.filter(|&terrain| terrain != TileTerrain::Water) {
            let (t, name) = (terrain as usize, terrain.name());
            if self.trail_tile_time_permille[t] <= self.road_tile_time_permille[t] {
                return Err(bad(&format!(
                    "config.csv: trail.time.{name} must be above road.time.{name}."
                )));
            }
            let open = i128::from(self.trail_tile_charge[t]) * 1000;
            if open < i128::from(least) * i128::from(self.road_tile_charge[t]) {
                return Err(bad(&format!(
                    "config.csv: trail.charge.{name} must be at least {least} permille of \
                     road.charge.{name}."
                )));
            }
        }
        Ok(())
    }
}
