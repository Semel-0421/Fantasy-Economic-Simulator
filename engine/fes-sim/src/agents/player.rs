//! The peddler the player controls (C# `PlayerState` in `AgentTables.cs`, `agents.player`, versions 3–4).
use super::columns::{read_items, write_col};
use crate::error::SimError;
use crate::world::{Component, NodeTable, WayCost};
use fes_core::det::det_hash;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::{DetRandom, Fx, WorldLevel};
use fes_data::{MapDef, SimulationConfig};

/// The player on a tile without a settlement (tile territory, spec 7.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Walk {
    pub tile: i32,
    /// Node of the region the player was last in: the next gate asks for it.
    pub region: i32,
    /// The base fee of the road is paid since the last settlement.
    pub fee_paid: bool,
}

/// Even the fastest tile takes one permille of a week.
pub(crate) const MAX_WALK_STEPS: i32 = 1000;

/// Only the stops on an immediate walk may hold purchases during the open week.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WalkPath {
    pub start: Walk,
    /// Tile and whether the order ended in a settlement here.
    pub steps: Vec<(i32, bool)>,
}

/// The way of a planned journey (tile territory, spec 7.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Journey {
    /// From the settlement left to the destination, both included.
    pub tiles: Vec<i32>,
    /// Weeks the way took when it was planned.
    pub weeks: i32,
}

/// What this week of free movement has used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WalkWeek {
    pub way: WayCost,
    /// The danger of the steps, the armies counted.
    pub danger: Fx,
    pub guards: bool,
}

impl WalkWeek {
    /// Silver a unit of the week's steps, rounded once; 0 without a step.
    pub fn charge(&self) -> i64 {
        if self.way == WayCost::default() {
            0
        } else {
            self.way.charge()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerState {
    node_count: i32,
    /// Tiles of a map with territory, 0 for other maps: only the first can be walked.
    tile_count: i32,
    /// In free movement the settlement last left or passed.
    pub node: i32,
    /// Coins carried, per continent currency.
    pub coins: Vec<i64>,
    /// Node the player is travelling to, or -1.
    pub travel_destination: i32,
    /// Turn on which the player reaches the destination.
    pub arrival_turn: i32,
    pub walk: Option<Walk>,
    /// The way of the trip, if it was planned over the tiles.
    pub journey: Option<Journey>,
    /// This week's travel is decided: the player set off or waits. Never saved; only a running
    /// week sets it, and `TravelSystem` clears it.
    pub(crate) week_spent: bool,
    /// Persist a walk between immediate moves until TravelSystem closes the week.
    pub(crate) week: WalkWeek,
    pub(crate) week_path: Option<WalkPath>,
}

impl PlayerState {
    pub fn new(nodes: &NodeTable) -> Self {
        Self {
            node_count: nodes.count() as i32,
            tile_count: 0,
            node: 0,
            coins: vec![0; nodes.continent_count() as usize],
            travel_destination: -1,
            arrival_turn: -1,
            walk: None,
            journey: None,
            week_spent: false,
            week: WalkWeek::default(),
            week_path: None,
        }
    }

    /// On a trip or on a tile without a settlement.
    pub fn is_travelling(&self) -> bool {
        self.travel_destination >= 0 || self.walk.is_some()
    }

    pub(crate) fn with_tiles(self, map: &MapDef) -> Self {
        let tiles = map.tiles.as_ref().filter(|tiles| tiles.land.is_some());
        let tile_count = tiles.map_or(0, |tiles| tiles.terrain.len() as i32);
        Self { tile_count, ..self }
    }

    /// The player at its start node, with the start cash in the local coin.
    pub fn at_start(
        nodes: &NodeTable,
        config: &SimulationConfig,
        seed: u64,
    ) -> Result<Self, SimError> {
        let mut player = Self::new(nodes);
        player.node = resolve_start_node(config, nodes, seed)?;
        let continent = nodes.continent[player.node as usize] as usize;
        player.coins[continent] = config.player_start_cash;
        Ok(player)
    }
}

impl PlayerState {
    fn write_place(&self, w: &mut DotNetWriter<Vec<u8>>, walk: Walk) {
        let _ = w.write_i32(self.tile_count);
        let _ = w.write_i32(walk.tile);
        let _ = w.write_i32(walk.region);
        let _ = w.write_bool(walk.fee_paid);
    }

    /// Another number of tiles than this map's is `IoError::InvalidLength`.
    fn read_walk(&self, r: &mut DotNetReader) -> Result<Option<Walk>, IoError> {
        if self.tile_count == 0 {
            return Ok(None);
        }
        let count = r.read_i32()?;
        let walk = Walk {
            tile: r.read_i32()?,
            region: r.read_i32()?,
            fee_paid: r.read_bool()?,
        };
        let known = (-1..self.tile_count).contains(&walk.tile)
            && (-1..self.node_count).contains(&walk.region);
        if count != self.tile_count || !known {
            return Err(IoError::InvalidLength);
        }
        Ok((walk.tile >= 0).then_some(walk))
    }

    fn read_journey(&self, r: &mut DotNetReader) -> Result<Option<Journey>, IoError> {
        if self.tile_count == 0 {
            return Ok(None);
        }
        let (weeks, count) = (r.read_i32()?, r.read_i32()?);
        if usize::try_from(count).map_or(true, |n| n > r.remaining() / size_of::<i32>()) {
            return Err(IoError::InvalidLength);
        }
        let tiles = (0..count).map(|_| r.read_i32());
        let tiles = tiles.collect::<Result<Vec<i32>, IoError>>()?;
        if tiles
            .iter()
            .any(|tile| !(0..self.tile_count).contains(tile))
        {
            return Err(IoError::InvalidLength);
        }
        Ok((weeks > 0).then_some(Journey { tiles, weeks }))
    }
}

/// A random village from the world seed, unless config names a start node (C# `ResolveStartNode`).
pub fn resolve_start_node(
    config: &SimulationConfig,
    nodes: &NodeTable,
    seed: u64,
) -> Result<i32, SimError> {
    if !config.player_start_node.is_empty() {
        return nodes
            .try_find(&config.player_start_node)
            .map(|n| n.0)
            .ok_or_else(|| {
                SimError::Invalid(format!(
                    "player.start_node '{}' is not on the map.",
                    config.player_start_node
                ))
            });
    }
    let villages = nodes.level_count(WorldLevel::Village);
    if villages == 0 {
        return Ok(0);
    }
    let stream = det_hash::of("agents.player.start");
    let draw = DetRandom::for_key(seed, 0, stream, 0, 0).next_int(villages);
    Ok(nodes.level_start(WorldLevel::Village) + draw)
}

impl Component for PlayerState {
    fn key(&self) -> &'static str {
        "agents.player"
    }

    fn version(&self) -> i32 {
        if self.week_path.is_some() {
            4
        } else {
            3
        }
    }

    fn reads_version(&self, version: i32) -> bool {
        matches!(version, 3 | 4)
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.node);
        let _ = w.write_i32(self.travel_destination);
        let _ = w.write_i32(self.arrival_turn);
        write_col(w, &self.coins);
        if self.tile_count > 0 {
            let walk = self.walk.unwrap_or(Walk {
                tile: -1,
                region: -1,
                fee_paid: false,
            });
            self.write_place(w, walk);
            let journey = self.journey.as_ref();
            let _ = w.write_i32(journey.map_or(0, |journey| journey.weeks));
            let tiles = journey.map_or(&[][..], |journey| &journey.tiles);
            let _ = w.write_i32(tiles.len() as i32);
            for &tile in tiles {
                let _ = w.write_i32(tile);
            }
        }
        if let Some(path) = &self.week_path {
            self.write_place(w, path.start);
            let _ = w.write_i32(path.steps.len() as i32);
            for &(tile, stop) in &path.steps {
                let _ = w.write_i32(tile);
                let _ = w.write_bool(stop);
            }
            self.week.way.write_walk(w);
            let _ = w.write_i64(self.week.danger.raw());
            let _ = w.write_bool(self.week.guards);
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        let node = r.read_i32()?;
        let destination = r.read_i32()?;
        if node < 0 || node >= self.node_count || destination < -1 || destination >= self.node_count
        {
            return Err(IoError::InvalidLength);
        }
        self.node = node;
        self.travel_destination = destination;
        self.arrival_turn = r.read_i32()?;
        self.week_spent = false;
        self.week = WalkWeek::default();
        self.week_path = None;
        let count = r.read_i32()?;
        if count < 0 || count as usize != self.coins.len() {
            return Err(IoError::InvalidLength);
        }
        read_items(r, &mut self.coins)?;
        self.walk = self.read_walk(r)?;
        self.journey = self.read_journey(r)?;
        if version == 3 {
            return Ok(());
        }
        if self.travel_destination >= 0 || self.journey.is_some() {
            return Err(IoError::InvalidLength);
        }
        let start = self.read_walk(r)?.ok_or(IoError::InvalidLength)?;
        let count = r.read_i32()?;
        if !(1..=MAX_WALK_STEPS).contains(&count) {
            return Err(IoError::InvalidLength);
        }
        let mut steps = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let tile = r.read_i32()?;
            if !(0..self.tile_count).contains(&tile) {
                return Err(IoError::InvalidLength);
            }
            steps.push((tile, r.read_bool()?));
        }
        self.week_path = Some(WalkPath { start, steps });
        self.week.way = WayCost::read_walk(r)?;
        let danger = r.read_i64()?;
        if danger < 0 {
            return Err(IoError::InvalidLength);
        }
        self.week.danger = Fx::from_raw(danger);
        self.week.guards = r.read_bool()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_tile(tile_count: i32, tile: i32) -> PlayerState {
        PlayerState {
            node_count: 4,
            tile_count,
            node: 1,
            coins: vec![7],
            travel_destination: -1,
            arrival_turn: -1,
            walk: Some(Walk {
                tile,
                region: 2,
                fee_paid: true,
            }),
            journey: Some(Journey {
                tiles: vec![0, tile],
                weeks: 2,
            }),
            week_spent: false,
            week: WalkWeek::default(),
            week_path: None,
        }
    }

    fn read_into(mut to: PlayerState, from: &PlayerState) -> Result<PlayerState, IoError> {
        let mut w = DotNetWriter::new(Vec::new());
        from.write(&mut w);
        let bytes = w.into_inner();
        to.read(&mut DotNetReader::new(&bytes), 3).map(|()| to)
    }

    #[test]
    fn only_a_save_of_as_many_tiles_is_read() {
        let saved = on_tile(6, 5);
        assert_eq!(read_into(on_tile(6, 0), &saved).as_ref(), Ok(&saved));
        assert!(read_into(on_tile(7, 0), &saved).is_err());
        assert!(read_into(on_tile(6, 0), &on_tile(6, 6)).is_err());
    }

    #[test]
    fn a_journey_of_an_impossible_number_of_tiles_is_refused() {
        let saved = on_tile(6, 5);
        let mut w = DotNetWriter::new(Vec::new());
        saved.write(&mut w);
        let bytes = w.into_inner();
        let count_at = bytes.len() - 3 * 4;
        assert_eq!(bytes[count_at..count_at + 4], 2_i32.to_le_bytes());
        for count in [-1, i32::MIN, 3, i32::MAX] {
            let mut bad = bytes.clone();
            bad[count_at..count_at + 4].copy_from_slice(&count.to_le_bytes());
            let read = on_tile(6, 0).read(&mut DotNetReader::new(&bad), 3);
            assert_eq!(read, Err(IoError::InvalidLength), "{count} tiles");
        }
    }
}
