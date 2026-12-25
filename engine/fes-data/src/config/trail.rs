//! Trails, the back ways over the tiles between places (hex trails, spec 5.2 to 5.4).

use super::reader::{bad, Reader};
use super::tiers_and_terrain::MOST_EXTRA_TURNS;
use super::SimulationConfig;
use crate::map::MOST_ROUTE_TURNS;
use crate::{DataError, TileTerrain};

/// The highest `trail.max_turns`.
const MOST_TURNS: i32 = 8;

/// Placeholders until the balancing pass; water is impassable and has no key.
pub(super) fn defaults(c: &mut SimulationConfig) {
    c.trail_tile_time_permille = [250, 250, 400, 500, 1000, 250, 0];
    c.trail_tile_charge = [100, 100, 200, 200, 400, 100, 0];
    c.trail_river_time_permille = 250;
    c.trail_max_turns = 3;
    c.trail_max_per_place = 4;
    c.trail_min_cost_per_unit_permille = 1500;
}

pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    let any = i32::MAX;
    for terrain in TileTerrain::ALL {
        if terrain == TileTerrain::Water {
            continue;
        }
        let (t, name) = (terrain as usize, terrain.name());
        let time = &mut c.trail_tile_time_permille[t];
        *time = within(r, &format!("trail.time.{name}"), *time, 1, any)?;
        let charge = &mut c.trail_tile_charge[t];
        *charge = within(r, &format!("trail.charge.{name}"), *charge, 1, any)?;
    }
    let river = &mut c.trail_river_time_permille;
    *river = within(r, "trail.river_time", *river, 0, any)?;
    const { assert!(MOST_TURNS + MOST_EXTRA_TURNS <= MOST_ROUTE_TURNS) };
    c.trail_max_turns = within(r, "trail.max_turns", c.trail_max_turns, 1, MOST_TURNS)?;
    c.trail_max_per_place = within(r, "trail.max_per_place", c.trail_max_per_place, 0, 12)?;
    let floor = &mut c.trail_min_cost_per_unit_permille;
    *floor = within(r, "trail.min_cost_per_unit", *floor, 0, any)?;
    Ok(())
}

pub(super) fn within(
    r: &mut Reader,
    key: &str,
    fallback: i32,
    least: i32,
    most: i32,
) -> Result<i32, DataError> {
    let value = r.int(key, fallback)?;
    if (least..=most).contains(&value) {
        return Ok(value);
    }
    let limit = if most == i32::MAX {
        format!("at least {least}")
    } else {
        format!("{least} to {most}")
    };
    Err(bad(&format!("config.csv: {key} must be {limit}.")))
}
