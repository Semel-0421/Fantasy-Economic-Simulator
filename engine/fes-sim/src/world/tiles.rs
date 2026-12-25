//! The state of the tiles: their roads, saved, and their holders, which the map file gives (tile
//! territory, spec 7.2 and 7.10). Only a map whose tile file has the columns has either.
use super::nodes::NodeTable;
use super::Component;
use crate::error::SimError;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::WorldLevel;
use fes_data::{LandTiles, RoadGrade, SimulationConfig, TileMap};

/// The road on each tile now. Section `world.tile_roads`, version 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileRoads {
    pub grade: Vec<RoadGrade>,
}

impl TileRoads {
    /// The roads the world starts with.
    pub fn new(land: &LandTiles) -> Self {
        Self {
            grade: land.road.clone(),
        }
    }
}

impl Component for TileRoads {
    fn key(&self) -> &'static str {
        "world.tile_roads"
    }

    fn version(&self) -> i32 {
        1
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.grade.len() as i32);
        for &grade in &self.grade {
            let _ = w.write_u8(grade as u8);
        }
    }

    /// Another tile count than this map's, or an unknown grade, is `IoError::InvalidLength`.
    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        if usize::try_from(r.read_i32()?) != Ok(self.grade.len()) {
            return Err(IoError::InvalidLength);
        }
        for grade in &mut self.grade {
            *grade = RoadGrade::from_u8(r.read_u8()?).ok_or(IoError::InvalidLength)?;
        }
        Ok(())
    }
}

/// Who holds each tile. Static, never saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileHolders {
    holder: Vec<i32>,
    region: Vec<i32>,
    nation: Vec<i32>,
}

impl TileHolders {
    pub fn new(land: &LandTiles, nodes: &NodeTable) -> Result<Self, SimError> {
        let index = |key: &Option<String>| match key {
            None => Ok(-1),
            Some(key) => nodes
                .try_find(key)
                .map(|node| node.0)
                .ok_or_else(|| SimError::Invalid(format!("Tile of unknown holder '{key}'."))),
        };
        let holder = land
            .holder
            .iter()
            .map(index)
            .collect::<Result<Vec<_>, _>>()?;
        let above = |level| {
            holder
                .iter()
                .map(|&h| nodes.ancestor_at(h, level))
                .collect()
        };
        Ok(Self {
            region: above(WorldLevel::Region),
            nation: above(WorldLevel::Nation),
            holder,
        })
    }

    /// The node of the region, or of the nation for crown waste; -1 on water.
    pub fn of(&self, tile: usize) -> i32 {
        self.holder[tile]
    }

    /// -1 on crown waste and on water.
    pub fn region(&self, tile: usize) -> i32 {
        self.region[tile]
    }

    /// -1 on water.
    pub fn nation(&self, tile: usize) -> i32 {
        self.nation[tile]
    }
}

/// The holder the range rule gives each tile within the nation that has it: the region of the
/// nearest settlement in whose range it lies, the lower node index on a tie, else the nation.
pub fn holders_by_range(
    tiles: &TileMap,
    nodes: &NodeTable,
    holders: &TileHolders,
    config: &SimulationConfig,
) -> Vec<i32> {
    let settled: Vec<(i32, usize, i32)> = tiles
        .node_key
        .iter()
        .enumerate()
        .filter_map(|(tile, key)| {
            let node = nodes.try_find(key.as_deref()?)?.0;
            let range = match nodes.level_of(node) {
                WorldLevel::City => config.tile_city_range,
                WorldLevel::Village => config.tile_village_range,
                _ => return None,
            };
            Some((node, tile, range))
        })
        .collect();
    let holder = |tile: usize| {
        let nation = holders.nation(tile);
        let near = settled.iter().filter_map(|&(node, at, range)| {
            let own = nodes.ancestor_at(node, WorldLevel::Nation) == nation;
            let distance = tiles.distance(tile, at);
            (own && distance <= range).then_some((distance, node))
        });
        near.min().map_or(nation, |(_, node)| {
            nodes.ancestor_at(node, WorldLevel::Region)
        })
    };
    (0..tiles.terrain.len()).map(holder).collect()
}
