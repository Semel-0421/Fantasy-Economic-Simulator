//! Who holds a tile, its road, where its river leaves and the shore (tile territory, spec 7.1).
use super::{TileMap, TileTerrain};
use crate::map::MapNodeDef;
use crate::{CsvTable, DataError};
use fes_core::det::det_hash::{combine, of};
use fes_core::WorldLevel;
use std::collections::HashMap;

const COLUMNS: [&str; 4] = ["holder", "road", "flow", "shore"];

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoadGrade {
    #[default]
    None = 0,
    Road = 1,
    Paved = 2,
    Highway = 3,
}

impl RoadGrade {
    pub const ALL: [RoadGrade; 4] = [Self::None, Self::Road, Self::Paved, Self::Highway];

    pub fn from_u8(value: u8) -> Option<Self> {
        Self::ALL.get(usize::from(value)).copied()
    }
}

/// One entry per tile, as in `TileMap`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LandTiles {
    /// The key of the region, or of the nation for crown waste; none on water.
    pub holder: Vec<Option<String>>,
    /// The roads the world starts with.
    pub road: Vec<RoadGrade>,
    /// The direction a river leaves its tile by, as `TileMap::neighbour` takes it.
    pub flow: Vec<Option<u8>>,
    /// The tile touches the open sea; a lake does not count.
    pub shore: Vec<bool>,
}

impl LandTiles {
    /// Empty for a file with the columns, none for a file without them.
    pub(super) fn of_table(table: &CsvTable, size: usize) -> Result<Option<Self>, DataError> {
        let missing: Vec<&str> = COLUMNS
            .into_iter()
            .filter(|column| !table.has_column(column))
            .collect();
        if missing.len() == COLUMNS.len() {
            return Ok(None);
        }
        if !missing.is_empty() {
            return Err(super::bad(format!(
                "{} belong together, but {} is missing.",
                COLUMNS.join(", "),
                missing.join(", ")
            )));
        }
        Ok(Some(Self {
            holder: vec![None; size],
            road: vec![RoadGrade::None; size],
            flow: vec![None; size],
            shore: vec![false; size],
        }))
    }

    /// Reads the columns of one tile; the error tells what is wrong with the row.
    pub(super) fn read(
        &mut self,
        table: &CsvTable,
        row: usize,
        tile: usize,
        (terrain, river): (TileTerrain, bool),
        places: &Places,
    ) -> Result<(), String> {
        let text = |column| table.get_string(row, column).unwrap_or_default();
        let water = terrain == TileTerrain::Water;
        let holder = text("holder");
        match (water, holder.is_empty()) {
            (true, false) => return Err(format!("water has the holder '{holder}'.")),
            (false, true) => return Err("land has no holder.".into()),
            (false, false) => {
                places.check_holder(&holder)?;
                self.holder[tile] = Some(holder);
            }
            (true, true) => {}
        }
        self.road[tile] = match text("road").as_str() {
            "" => RoadGrade::None,
            _ if water => return Err("a road on water.".into()),
            "1" => RoadGrade::Road,
            "2" => RoadGrade::Paved,
            "3" => RoadGrade::Highway,
            other => return Err(format!("road is '{other}', not 1 to 3 or empty.")),
        };
        self.flow[tile] = match (river, text("flow").as_str()) {
            (false, "") => None,
            (false, _) => return Err("a flow without a river.".into()),
            (true, way @ ("0" | "1" | "2" | "3" | "4" | "5")) => Some(way.as_bytes()[0] - b'0'),
            (true, other) => return Err(format!("the river's flow is '{other}', not 0 to 5.")),
        };
        self.shore[tile] = match text("shore").as_str() {
            "" => false,
            "1" => true,
            other => return Err(format!("shore is '{other}', not 1 or empty.")),
        };
        Ok(())
    }

    pub(super) fn hash_into(&self, h: u64) -> u64 {
        let mut h = combine(h, u64::from(of("land")));
        for tile in 0..self.holder.len() {
            let holder = self.holder[tile].as_deref().map_or(0, of);
            let flow = self.flow[tile].map_or(0, |way| u64::from(way) + 1);
            let marks = (self.road[tile] as u64) << 8 | flow << 1 | u64::from(self.shore[tile]);
            h = combine(h, combine(u64::from(holder), marks));
        }
        h
    }
}

/// The nodes by key, for the climb from a settlement to its region, nation and continent.
pub(super) struct Places<'a>(HashMap<&'a str, &'a MapNodeDef>);

impl<'a> Places<'a> {
    pub(super) fn new(nodes: &'a [MapNodeDef]) -> Self {
        Self(nodes.iter().map(|n| (n.key.as_str(), n)).collect())
    }

    /// `key` itself or the node above it at `level`.
    fn above(&self, key: &str, level: WorldLevel) -> Option<&'a str> {
        let mut node = *self.0.get(key)?;
        while node.level > level {
            // A parent of the same or a lower level is refused when the world is built.
            node = self
                .0
                .get(node.parent_key.as_str())
                .filter(|parent| parent.level < node.level)?;
        }
        (node.level == level).then_some(node.key.as_str())
    }

    fn check_holder(&self, key: &str) -> Result<(), String> {
        let Some(node) = self.0.get(key) else {
            return Err(format!("unknown holder '{key}'."));
        };
        if !matches!(node.level, WorldLevel::Region | WorldLevel::Nation) {
            return Err(format!("the holder '{key}' is no region and no nation."));
        }
        match self.above(key, WorldLevel::Nation) {
            Some(_) => Ok(()),
            None => Err(format!("the holder '{key}' lies in no nation.")),
        }
    }
}

/// What only the whole map tells: settlements, ports, rivers and the road webs.
pub(super) fn check(map: &TileMap, nodes: &[MapNodeDef], places: &Places) -> Result<(), String> {
    match &map.land {
        Some(land) => Check { map, land, places }.run(nodes),
        None => Ok(()),
    }
}

struct Check<'a> {
    map: &'a TileMap,
    land: &'a LandTiles,
    places: &'a Places<'a>,
}

impl Check<'_> {
    fn run(&self, nodes: &[MapNodeDef]) -> Result<(), String> {
        let size = self.land.flow.len();
        (0..size).try_for_each(|tile| self.river(tile))?;
        (0..size).try_for_each(|tile| self.shore(tile))?;
        let tiles = self.map.node_key.iter().enumerate();
        let tile_of: HashMap<&str, usize> = tiles
            .filter_map(|(tile, key)| Some((key.as_deref()?, tile)))
            .collect();
        self.ports(nodes, &tile_of)?;
        // In the order of the nodes file, so the same fault is named every time.
        let settled: Vec<(&str, usize)> = nodes
            .iter()
            .filter_map(|n| Some((n.key.as_str(), *tile_of.get(n.key.as_str())?)))
            .collect();
        for &(key, tile) in &settled {
            self.settlement(key, tile)?;
        }
        self.webs(&settled)
    }

    fn river(&self, tile: usize) -> Result<(), String> {
        let Some(way) = self.land.flow[tile] else {
            return Ok(());
        };
        let fits = |to: usize| self.map.river[to] || self.map.terrain[to] == TileTerrain::Water;
        if self.map.neighbour(tile, way).is_some_and(fits) {
            return Ok(());
        }
        let (q, r) = self.map.axial(tile);
        Err(format!(
            "the flow {way} of tile {q},{r} leads to no river tile and no water."
        ))
    }

    /// Whether the water is the sea is the map tool's to check.
    fn shore(&self, tile: usize) -> Result<(), String> {
        if !self.land.shore[tile] {
            return Ok(());
        }
        let water = |at: usize| self.map.terrain[at] == TileTerrain::Water;
        let (q, r) = self.map.axial(tile);
        if water(tile) {
            return Err(format!("tile {q},{r} is water and cannot be a shore."));
        }
        if !self.map.neighbours(tile).any(water) {
            return Err(format!("the shore {q},{r} has no water beside it."));
        }
        Ok(())
    }

    fn ports(&self, nodes: &[MapNodeDef], tile_of: &HashMap<&str, usize>) -> Result<(), String> {
        let ports = || nodes.iter().filter(|n| n.port);
        let ashore = |n: &&MapNodeDef| {
            tile_of
                .get(n.key.as_str())
                .is_some_and(|&t| self.land.shore[t])
        };
        if let Some(n) = ports().find(|n| !ashore(n)) {
            return Err(format!("the port '{}' has no tile on the shore.", n.key));
        }
        let has_port = |nation: &&MapNodeDef| {
            ports().any(|n| self.places.above(&n.key, WorldLevel::Nation) == Some(&nation.key))
        };
        let mut nations = nodes.iter().filter(|n| n.level == WorldLevel::Nation);
        match nations.find(|n| !has_port(n)) {
            Some(n) => Err(format!("the nation '{}' has no port.", n.key)),
            None => Ok(()),
        }
    }

    fn settlement(&self, key: &str, tile: usize) -> Result<(), String> {
        let node = self.places.0[key];
        if !matches!(node.level, WorldLevel::City | WorldLevel::Village) {
            return Err(format!("node '{key}' has a tile but is no settlement."));
        }
        let region = self.places.above(key, WorldLevel::Region);
        let holder = self.land.holder[tile].as_deref();
        if region.is_none() || holder != region {
            return Err(format!(
                "node '{key}' stands on land of '{}', not of its region '{}'.",
                holder.unwrap_or(""),
                region.unwrap_or("")
            ));
        }
        if self.land.road[tile] == RoadGrade::None {
            return Err(format!("node '{key}' stands on no road."));
        }
        Ok(())
    }

    /// The settlements of a continent hang on one web of road tiles of that continent.
    fn webs(&self, settled: &[(&str, usize)]) -> Result<(), String> {
        let mut web_of: HashMap<&str, usize> = HashMap::new();
        let mut web = vec![usize::MAX; self.land.road.len()];
        for &(key, tile) in settled {
            let Some(continent) = self.continent(tile) else {
                return Err(format!("node '{key}' lies on no continent."));
            };
            let first = *web_of.entry(continent).or_insert_with(|| {
                self.mark_web(tile, continent, &mut web);
                tile
            });
            if web[tile] != first {
                return Err(format!(
                    "node '{key}' is not joined to the road web of '{continent}'."
                ));
            }
        }
        Ok(())
    }

    fn continent(&self, tile: usize) -> Option<&str> {
        let holder = self.land.holder[tile].as_deref()?;
        self.places.above(holder, WorldLevel::Continent)
    }

    fn mark_web(&self, from: usize, continent: &str, web: &mut [usize]) {
        let mut open = vec![from];
        web[from] = from;
        while let Some(tile) = open.pop() {
            let near = self.map.neighbours(tile).filter(|&next| {
                self.land.road[next] != RoadGrade::None
                    && web[next] != from
                    && self.continent(next) == Some(continent)
            });
            let near: Vec<usize> = near.collect();
            near.iter().for_each(|&next| web[next] = from);
            open.extend(near);
        }
    }
}
