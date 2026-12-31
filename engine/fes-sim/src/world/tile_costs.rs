//! What a step from tile to tile takes, costs and risks (tile territory, spec 7.3 and 7.6). The
//! entries of the route table and a player's own way read the same numbers.
#[cfg(test)]
mod tests;
use super::extras::RegionDanger;
use super::tiles::{TileHolders, TileRoad, FULL_PAVING};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::{Fx, RouteTerrain};
use fes_data::tiles::RoadGrade;
use fes_data::{SimulationConfig, TileMap, TileTerrain};
use std::ops::{Add, AddAssign};

/// Permille of a week, doubled: a way sums both ends of each step.
pub(super) const WEEK: i64 = 2000;
/// Thousandths of a silver, doubled.
pub(super) const SILVER: i64 = 2000;

/// One tile with its road, if it has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TileCost {
    /// Permille of a week.
    pub time: i32,
    /// Thousandths of a silver a unit, with the discounts of the road.
    pub charge: i32,
    /// Raw `Fx` a week, with the region's factor and the paving, without the army.
    pub danger: i64,
    pub road: bool,
}

/// The cost of a step or of a whole way in doubled whole numbers; the faster, then the cheaper,
/// then the safer is less.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct WayCost {
    time: i64,
    charge: i64,
    /// Raw `Fx` a week times permille of a week.
    danger: i64,
}

impl WayCost {
    pub(crate) fn write_walk(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i64(self.time);
        let _ = w.write_i64(self.charge);
        let _ = w.write_i64(self.danger);
    }

    pub(crate) fn read_walk(r: &mut DotNetReader) -> Result<Self, IoError> {
        let time = r.read_i64()?;
        let charge = r.read_i64()?;
        let danger = r.read_i64()?;
        if !(2..=WEEK).contains(&time)
            || !(0..=time * i64::from(i32::MAX)).contains(&charge)
            || danger < 0
        {
            return Err(IoError::InvalidLength);
        }
        Ok(Self {
            time,
            charge,
            danger,
        })
    }

    /// Half a step over open ground of a set without roads on its tiles, its charge in silver.
    pub(super) fn open(time: i64, charge: i64) -> Self {
        Self {
            time,
            charge,
            danger: 0,
        }
    }

    /// The charge before it is rounded: 2000 are a silver a unit.
    pub(crate) fn doubled_charge(&self) -> i64 {
        self.charge
    }

    /// Time in half permille: 2000 are a week.
    pub fn half_permille(&self) -> i64 {
        self.time
    }

    /// Rounded up, at least 1.
    pub fn weeks(&self) -> i32 {
        i32::try_from(div_up(self.time, WEEK).max(1)).unwrap_or(i32::MAX)
    }

    /// Silver a unit, rounded up once for the whole way; no way is free.
    pub fn charge(&self) -> i64 {
        div_up(self.charge, SILVER).max(1)
    }

    pub fn danger(&self) -> Fx {
        Fx::from_raw(self.danger / WEEK)
    }
}

impl Add for WayCost {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            time: self.time + other.time,
            charge: self.charge + other.charge,
            danger: self.danger + other.danger,
        }
    }
}

impl AddAssign for WayCost {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

/// Rounded-up division; nothing here is negative.
fn div_up(value: i64, by: i64) -> i64 {
    value / by + i64::from(value % by != 0)
}

/// The cost of every land tile, from the roads that the route table counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileCosts {
    tiles: Vec<Option<TileCost>>,
    /// By tile: whether a checkpoint watches it.
    watched: Vec<bool>,
}

impl TileCosts {
    /// An empty `watched` stands for a map without checkpoints.
    pub fn new(
        map: &TileMap,
        (roads, watched): (&[TileRoad], &[bool]),
        holders: &TileHolders,
        danger: &RegionDanger,
        config: &SimulationConfig,
    ) -> Self {
        let size = map.terrain.len();
        let watched: Vec<bool> = (0..size)
            .map(|tile| watched.get(tile) == Some(&true))
            .collect();
        let cost = |tile: usize| {
            let factor = danger.of(holders.region(tile));
            Rates { config }.on(map, (tile, watched[tile]), roads[tile], factor)
        };
        Self {
            tiles: (0..size).map(cost).collect(),
            watched,
        }
    }

    /// By tile, whether a checkpoint watches it.
    pub fn watched(&self) -> &[bool] {
        &self.watched
    }

    /// `None` on water.
    pub fn tile(&self, tile: usize) -> Option<TileCost> {
        self.tiles[tile]
    }

    /// Both tiles have a road.
    pub fn is_road(&self, from: usize, to: usize) -> bool {
        let road = |tile: usize| self.tiles[tile].is_some_and(|t| t.road);
        road(from) && road(to)
    }

    /// Whoever enters a territory by this step passes its gate: by road or under the eyes of a
    /// checkpoint (building race design BK4).
    pub fn has_gate(&self, from: usize, to: usize) -> bool {
        self.watched[to] || self.is_road(from, to)
    }

    /// The step between two neighbours, the mean of the two and a week at most (W20); `None` when
    /// one is water.
    pub fn step(&self, from: usize, to: usize) -> Option<WayCost> {
        Some(Self::between(self.tiles[from]?, self.tiles[to]?))
    }

    fn between(a: TileCost, b: TileCost) -> WayCost {
        let whole = i64::from(a.time) + i64::from(b.time);
        let time = whole.min(WEEK);
        let danger = [a, b].map(|t| i128::from(t.time) * i128::from(t.danger));
        let danger = (danger[0] + danger[1]) * i128::from(time) / i128::from(whole);
        WayCost {
            time,
            charge: i64::from(a.charge) + i64::from(b.charge),
            danger: i64::try_from(danger).unwrap_or(i64::MAX),
        }
    }

    /// The steps along `tiles`, each beside the one before; `None` when one is water.
    pub fn way(&self, tiles: &[u32]) -> Option<WayCost> {
        self.way_with(tiles, |_| None)
    }

    /// As `way`, but some of its tiles would cost this instead.
    pub(super) fn way_with(
        &self,
        tiles: &[u32],
        other: impl Fn(usize) -> Option<TileCost>,
    ) -> Option<WayCost> {
        let cost = |tile: u32| other(tile as usize).or(self.tiles[tile as usize]);
        tiles.windows(2).try_fold(WayCost::default(), |sum, pair| {
            Some(sum + Self::between(cost(pair[0])?, cost(pair[1])?))
        })
    }
}

pub(super) struct Rates<'a> {
    pub config: &'a SimulationConfig,
}

impl Rates<'_> {
    /// `None` on water. A watched tile is safer.
    pub fn on(
        &self,
        map: &TileMap,
        (tile, watched): (usize, bool),
        road: TileRoad,
        factor: Fx,
    ) -> Option<TileCost> {
        let terrain = map.terrain[tile];
        if terrain == TileTerrain::Water {
            return None;
        }
        let mut cost = self.tile(terrain, map.river[tile], road, factor);
        if watched {
            let left = 1000 - self.config.buildings.checkpoint_safety_permille;
            cost.danger = cost.danger * left / 1000;
        }
        Some(cost)
    }

    fn tile(&self, terrain: TileTerrain, river: bool, road: TileRoad, factor: Fx) -> TileCost {
        let (c, t) = (self.config, terrain as usize);
        if road.grade == RoadGrade::None {
            let river = i64::from(river) * i64::from(c.trail_river_time_permille);
            return TileCost {
                time: whole(i64::from(c.trail_tile_time_permille[t]) + river),
                charge: whole(i64::from(c.trail_tile_charge[t]) * 1000),
                danger: (self.danger(RouteTerrain::Trail) * factor).raw(),
                road: false,
            };
        }
        let kind = if terrain == TileTerrain::Mountain {
            RouteTerrain::Mountain
        } else {
            RouteTerrain::Road
        };
        let left = |share: Fx| Fx::ONE - paved(share, road.paving);
        let highway = if road.grade == RoadGrade::Highway {
            Fx::ONE - c.state_highway_bonus
        } else {
            Fx::ONE
        };
        let charge = i64::from(c.road_tile_charge[t]) * 1000;
        TileCost {
            time: c.road_tile_time_permille[t],
            charge: whole((left(c.road_cost_reduction) * highway).mul_int(charge)),
            danger: (self.danger(kind) * factor * left(c.road_danger_reduction)).raw(),
            road: true,
        }
    }

    fn danger(&self, kind: RouteTerrain) -> Fx {
        self.config.terrain_danger[kind as usize]
    }
}

/// The part of a paving's effect that its quarters leave.
fn paved(full: Fx, quarters: u8) -> Fx {
    full * Fx::from_ratio(i64::from(quarters), i64::from(FULL_PAVING))
}

fn whole(value: i64) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}
