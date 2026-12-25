//! The hex map of a data set: `map_tiles.csv`, written by `Tools/map-tiles` (hex trails, spec 5.1).
mod land;

use crate::map::MapNodeDef;
use crate::{CsvEnum, CsvTable, DataError};
use fes_core::det::det_hash::{combine, of};
use fes_core::WorldLevel;
use land::Places;
use std::collections::HashMap;

pub use land::{LandTiles, RoadGrade};

pub const MAP_TILES_FILE: &str = "map_tiles.csv";

/// Steps to the six neighbours, `(dq, dr)`.
const DIRECTIONS: [(i32, i32); 6] = [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)];

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileTerrain {
    Plains = 0,
    Pasture = 1,
    Forest = 2,
    Hills = 3,
    Mountain = 4,
    Coast = 5,
    Water = 6,
}

impl TileTerrain {
    pub const ALL: [TileTerrain; 7] = [
        Self::Plains,
        Self::Pasture,
        Self::Forest,
        Self::Hills,
        Self::Mountain,
        Self::Coast,
        Self::Water,
    ];

    /// The name in the tile file and in the config keys.
    pub fn name(self) -> &'static str {
        match self {
            Self::Plains => "plains",
            Self::Pasture => "pasture",
            Self::Forest => "forest",
            Self::Hills => "hills",
            Self::Mountain => "mountain",
            Self::Coast => "coast",
            Self::Water => "water",
        }
    }
}

impl CsvEnum for TileTerrain {
    const TYPE_NAME: &'static str = "TileTerrain";

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|t| t.name().eq_ignore_ascii_case(name))
    }
}

/// Pointy-top hexes in rows, tile `r * cols + column`. The column of the axial place `(q, r)` is
/// `q + r / 2` (rounded down): in row 3 the tile `q = 1` stands in column 2.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileMap {
    pub cols: i32,
    pub rows: i32,
    /// The east and west edges are joined.
    pub wrap: bool,
    pub terrain: Vec<TileTerrain>,
    pub river: Vec<bool>,
    /// The key of the node on the tile.
    pub node_key: Vec<Option<String>>,
    /// None when the file has no columns for it.
    pub land: Option<LandTiles>,
}

impl TileMap {
    /// The tile at `(q, r)`; a column past an edge wraps when the map does.
    pub fn index(&self, q: i32, r: i32) -> Option<usize> {
        if !(0..self.rows).contains(&r) {
            return None;
        }
        let mut column = i64::from(q) + i64::from(r / 2);
        if self.wrap {
            column = column.rem_euclid(i64::from(self.cols));
        }
        (0..i64::from(self.cols))
            .contains(&column)
            .then(|| r as usize * self.cols as usize + column as usize)
    }

    /// `(q, r)` of a tile, with its column inside the grid.
    pub fn axial(&self, tile: usize) -> (i32, i32) {
        let (r, column) = (tile as i32 / self.cols, tile as i32 % self.cols);
        (column - r / 2, r)
    }

    /// The up to six tiles that touch `tile`, in a fixed order.
    pub fn neighbours(&self, tile: usize) -> impl Iterator<Item = usize> + '_ {
        let (q, r) = self.axial(tile);
        DIRECTIONS
            .into_iter()
            .filter_map(move |(dq, dr)| self.index(q + dq, r + dr))
    }

    /// The tile one step from `tile` in a direction, 0 to 5 in the order of `neighbours`.
    pub fn neighbour(&self, tile: usize, direction: u8) -> Option<usize> {
        let (dq, dr) = *DIRECTIONS.get(usize::from(direction))?;
        let (q, r) = self.axial(tile);
        self.index(q + dq, r + dr)
    }

    /// The fewest steps between two tiles, over any ground.
    pub fn distance(&self, a: usize, b: usize) -> i32 {
        let ((aq, ar), (bq, br)) = (self.axial(a), self.axial(b));
        let steps = |dq: i32| {
            let dr = br - ar;
            dq.abs().max(dr.abs()).max((dq + dr).abs())
        };
        let straight = steps(bq - aq);
        if !self.wrap {
            return straight;
        }
        let around = steps(bq - aq - self.cols).min(steps(bq - aq + self.cols));
        straight.min(around)
    }

    pub(crate) fn parse(text: &str, nodes: &[MapNodeDef]) -> Result<TileMap, DataError> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let (cols, rows, wrap) = parse_grid(text)?;
        let table = CsvTable::parse(MAP_TILES_FILE, text)?;
        let size = i64::from(cols) * i64::from(rows);
        if table.row_count() as i64 != size {
            return Err(bad(format!(
                "{} tiles, but a grid of {cols} x {rows} has {size}.",
                table.row_count()
            )));
        }
        let size = size as usize;
        let mut loader = Loader {
            map: TileMap {
                cols,
                rows,
                wrap,
                terrain: vec![TileTerrain::Water; size],
                river: vec![false; size],
                node_key: vec![None; size],
                land: LandTiles::of_table(&table, size)?,
            },
            places: Places::new(nodes),
            seen: vec![false; size],
            unplaced: nodes.iter().map(|n| (n.key.as_str(), true)).collect(),
        };
        for row in 0..table.row_count() {
            loader.read(&table, row)?;
        }
        loader.finish(nodes)
    }

    pub(crate) fn hash_into(&self, h: u64) -> u64 {
        let grid = combine(self.cols as u64, self.rows as u64);
        let mut h = combine(h, combine(u64::from(of(MAP_TILES_FILE)), grid));
        h = combine(h, u64::from(self.wrap));
        for tile in 0..self.terrain.len() {
            let ground = self.terrain[tile] as u64 * 2 + u64::from(self.river[tile]);
            let node = self.node_key[tile].as_deref().map_or(0, of);
            h = combine(h, combine(ground, u64::from(node)));
        }
        self.land.as_ref().map_or(h, |land| land.hash_into(h))
    }
}

fn bad(message: String) -> DataError {
    DataError::Format(format!("{MAP_TILES_FILE}: {message}"))
}

/// `cols`, `rows` and `wrap` of the first line, `# cols=<n> rows=<n> wrap=<0|1> seed=<text>`; the
/// seed only tells where the map came from.
fn parse_grid(text: &str) -> Result<(i32, i32, bool), DataError> {
    let first = text.lines().next().unwrap_or("");
    let mut given = HashMap::new();
    let parts = first.strip_prefix('#').unwrap_or("").split_whitespace();
    for (key, value) in parts.filter_map(|part| part.split_once('=')) {
        if !["cols", "rows", "wrap", "seed"].contains(&key) {
            return Err(bad(format!(
                "the first line has an unknown '{key}={value}'."
            )));
        }
        if given.insert(key, value).is_some() {
            return Err(bad(format!("the first line gives '{key}' twice.")));
        }
    }
    let value = |key| {
        let digits: &str = given.get(key)?;
        let plain = digits.bytes().all(|b| b.is_ascii_digit());
        plain.then(|| digits.parse::<i32>().ok())?
    };
    match (value("cols"), value("rows"), value("wrap")) {
        // With fewer a tile would be its own neighbour, or touch another twice.
        (Some(cols @ 1..=2), Some(1..), Some(1)) => {
            Err(bad(format!("wrap=1 needs at least 3 columns, not {cols}.")))
        }
        (Some(cols @ 1..), Some(rows @ 1..), Some(wrap @ 0..=1)) => Ok((cols, rows, wrap == 1)),
        _ => Err(bad(format!(
            "the first line must be '# cols=<n> rows=<n> wrap=<0|1>', not '{first}'."
        ))),
    }
}

struct Loader<'a> {
    map: TileMap,
    places: Places<'a>,
    seen: Vec<bool>,
    /// Every node key, and whether it still lacks a tile.
    unplaced: HashMap<&'a str, bool>,
}

impl Loader<'_> {
    fn read(&mut self, table: &CsvTable, row: usize) -> Result<(), DataError> {
        let refuse = |what: String| {
            Err(DataError::Format(format!(
                "{MAP_TILES_FILE} row {}: {what}",
                row + 1
            )))
        };
        let (q, r) = (table.get_int(row, "q")?, table.get_int(row, "r")?);
        let Some(tile) = self
            .map
            .index(q, r)
            .filter(|&tile| self.map.axial(tile) == (q, r))
        else {
            return refuse(format!("tile {q},{r} is outside the grid."));
        };
        if std::mem::replace(&mut self.seen[tile], true) {
            return refuse(format!("tile {q},{r} is given twice."));
        }
        self.map.terrain[tile] = table.get_enum(row, "terrain")?;
        self.map.river[tile] = match table.get_string(row, "river")?.as_str() {
            "" => false,
            "1" => true,
            other => return refuse(format!("river is '{other}', not 1 or empty.")),
        };
        if let Some(land) = &mut self.map.land {
            let ground = (self.map.terrain[tile], self.map.river[tile]);
            land.read(table, row, tile, ground, &self.places)
                .or_else(refuse)?;
        }
        let key = table.get_string(row, "node")?;
        if key.is_empty() {
            return Ok(());
        }
        match self.unplaced.get_mut(key.as_str()) {
            None => return refuse(format!("unknown node '{key}'.")),
            Some(false) => return refuse(format!("node '{key}' already has a tile.")),
            Some(unplaced) => *unplaced = false,
        }
        if self.map.terrain[tile] == TileTerrain::Water {
            return refuse(format!("node '{key}' stands on water."));
        }
        self.map.node_key[tile] = Some(key);
        Ok(())
    }

    fn finish(self, nodes: &[MapNodeDef]) -> Result<TileMap, DataError> {
        let place = |n: &&MapNodeDef| matches!(n.level, WorldLevel::City | WorldLevel::Village);
        match nodes
            .iter()
            .filter(place)
            .find(|n| self.unplaced[n.key.as_str()])
        {
            Some(n) => Err(bad(format!("node '{}' has no tile.", n.key))),
            None => {
                land::check(&self.map, nodes, &self.places).map_err(bad)?;
                Ok(self.map)
            }
        }
    }
}
