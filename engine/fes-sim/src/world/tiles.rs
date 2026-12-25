//! The state of the tiles: their roads, saved, and their holders, which the map file gives (tile
//! territory, spec 7.2 and 7.10). Only a map whose tile file has the columns has either.
use super::nodes::NodeTable;
use super::trails::places;
use super::Component;
use crate::error::SimError;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::WorldLevel;
use fes_data::{LandTiles, RoadGrade, SimulationConfig, TileMap, TileTerrain};
use std::collections::BTreeMap;

/// The steps of a full paving (W16): its condition, rounded up to the next quarter.
pub const FULL_PAVING: u8 = 4;

/// The road of one tile: its grade and how many quarters of its paving are left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileRoad {
    pub grade: RoadGrade,
    pub paving: u8,
}

impl TileRoad {
    /// As built: paving and highway begin whole.
    pub fn new(grade: RoadGrade) -> Self {
        let paving = if grade >= RoadGrade::Paved {
            FULL_PAVING
        } else {
            0
        };
        Self { grade, paving }
    }
}

/// The road on each tile now. Section `world.tile_roads`, version 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileRoads {
    roads: Vec<TileRoad>,
    /// Each tile changed since the route table was built, with the road the table counts there.
    changed: BTreeMap<u32, TileRoad>,
}

impl TileRoads {
    /// The roads the world starts with.
    pub fn new(land: &LandTiles) -> Self {
        Self {
            roads: land
                .road
                .iter()
                .map(|&grade| TileRoad::new(grade))
                .collect(),
            changed: BTreeMap::new(),
        }
    }

    /// The roads as they are now.
    pub fn now(&self) -> &[TileRoad] {
        &self.roads
    }

    pub fn grade(&self, tile: usize) -> RoadGrade {
        self.roads[tile].grade
    }

    pub fn road(&self, tile: usize) -> TileRoad {
        self.roads[tile]
    }

    /// Builds, paves or lowers the road of a tile; its paving is whole again.
    pub fn set_grade(&mut self, tile: usize, grade: RoadGrade) {
        self.set(tile, TileRoad::new(grade));
    }

    /// The paving of a paved tile or a highway decayed or was mended to `quarters` of 4. A tile
    /// that never had paving keeps none.
    pub fn set_paving(&mut self, tile: usize, quarters: u8) {
        let grade = self.roads[tile].grade;
        if grade >= RoadGrade::Paved {
            let paving = quarters.min(FULL_PAVING);
            self.set(tile, TileRoad { grade, paving });
        }
    }

    fn set(&mut self, tile: usize, road: TileRoad) {
        let old = std::mem::replace(&mut self.roads[tile], road);
        let counted = *self.changed.entry(tile as u32).or_insert(old);
        if counted == road {
            self.changed.remove(&(tile as u32));
        }
    }

    /// The route table does not count the roads as they are now.
    pub fn is_changed(&self) -> bool {
        !self.changed.is_empty()
    }

    /// The route table is about to be built from the roads as they are now.
    pub fn settle(&mut self) {
        self.changed.clear();
    }

    /// The roads as the present route table counts them.
    pub fn counted(&self) -> Vec<TileRoad> {
        let mut roads = self.roads.clone();
        for (&tile, &road) in &self.changed {
            roads[tile as usize] = road;
        }
        roads
    }

    /// The entries are derived from the roads, so a saved road lies on land and every settlement
    /// has one, as in a tile file.
    pub fn validate(&self, map: &TileMap, nodes: &NodeTable) -> Result<(), SimError> {
        let counted = self.counted();
        let refuse = |what: String| Err(SimError::Invalid(format!("Saved roads: {what}.")));
        for (tile, &road) in self.roads.iter().enumerate() {
            let has_road = [road, counted[tile]].map(|road| road.grade != RoadGrade::None);
            if map.terrain[tile] == TileTerrain::Water && has_road != [false; 2] {
                return refuse(format!("tile {tile} is water and has a road"));
            }
        }
        for (node, tile) in places(map, nodes) {
            let bare = |road: &TileRoad| road.grade == RoadGrade::None;
            if bare(&self.roads[tile]) || bare(&counted[tile]) {
                let key = nodes.key_of(node);
                return refuse(format!("no road on the tile of '{key}'"));
            }
        }
        Ok(())
    }
}

fn write_road(w: &mut DotNetWriter<Vec<u8>>, road: TileRoad) {
    let _ = w.write_u8(road.grade as u8);
    let _ = w.write_u8(road.paving);
}

/// An unknown grade, or paving that the grade cannot have, is `IoError::InvalidLength`.
fn read_road(r: &mut DotNetReader) -> Result<TileRoad, IoError> {
    let grade = RoadGrade::from_u8(r.read_u8()?).ok_or(IoError::InvalidLength)?;
    let paving = r.read_u8()?;
    if paving > TileRoad::new(grade).paving {
        return Err(IoError::InvalidLength);
    }
    Ok(TileRoad { grade, paving })
}

impl Component for TileRoads {
    fn key(&self) -> &'static str {
        "world.tile_roads"
    }

    fn version(&self) -> i32 {
        1
    }

    fn reads_version(&self, version: i32) -> bool {
        version == self.version()
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let _ = w.write_i32(self.roads.len() as i32);
        self.roads.iter().for_each(|&road| write_road(w, road));
        let _ = w.write_i32(self.changed.len() as i32);
        for (&tile, &road) in &self.changed {
            let _ = w.write_i32(tile as i32);
            write_road(w, road);
        }
    }

    /// Another tile count than this map's is `IoError::InvalidLength`.
    fn read(&mut self, r: &mut DotNetReader, _version: i32) -> Result<(), IoError> {
        let size = self.roads.len();
        if usize::try_from(r.read_i32()?) != Ok(size) {
            return Err(IoError::InvalidLength);
        }
        for road in &mut self.roads {
            *road = read_road(r)?;
        }
        self.changed.clear();
        for _ in 0..r.read_i32()? {
            let tile = r.read_i32()?;
            if !usize::try_from(tile).is_ok_and(|tile| tile < size) {
                return Err(IoError::InvalidLength);
            }
            self.changed.insert(tile as u32, read_road(r)?);
        }
        if r.remaining() != 0 {
            return Err(IoError::InvalidLength);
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
