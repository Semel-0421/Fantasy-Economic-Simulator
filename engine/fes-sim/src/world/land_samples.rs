//! Small random maps whose tiles hold the roads, read by the loader like a data file.
use super::*;
use fes_core::DetRandom;
use fes_data::map::{NODES_FILE, ROUTES_FILE};
use fes_data::tiles::MAP_TILES_FILE;
use fes_data::{InMemoryDataSource, MapDef, SimulationConfig, TileMap};
use std::fmt::Write;

pub(crate) const COLS: usize = 13;
pub(crate) const ROWS: usize = 9;
const SIZE: usize = COLS * ROWS;
/// Two nations of two regions; each region has a city and two villages.
const REGIONS: usize = 4;

/// What the tables are built from.
pub(crate) struct Sample {
    pub map: MapDef,
    pub nodes: NodeTable,
    pub config: SimulationConfig,
    pub holders: TileHolders,
    pub land: SettlementLand,
    pub danger: RegionDanger,
    pub roads: TileRoads,
}

impl Sample {
    pub fn new(map: MapDef, config: SimulationConfig) -> Self {
        let nodes = build_nodes(&map, &config).unwrap();
        let tiles = map.tiles.as_ref().unwrap();
        let columns = tiles.land.as_ref().unwrap();
        Self {
            holders: TileHolders::new(columns, &nodes).unwrap(),
            land: SettlementLand::new(tiles, &nodes, &config),
            danger: RegionDanger::new(&map, &nodes, &config).unwrap(),
            roads: TileRoads::new(columns),
            nodes,
            config,
            map,
        }
    }

    pub fn random(seed: u64) -> Self {
        Self::new(random_map(seed), SimulationConfig::load(None).unwrap())
    }

    pub fn tiles(&self) -> &TileMap {
        self.map.tiles.as_ref().unwrap()
    }

    pub fn tables(&self) -> LandTables {
        self.tables_past(&[])
    }

    /// With these tiles watched.
    pub fn tables_past(&self, watched: &[bool]) -> LandTables {
        let source = LandSource {
            map: &self.map,
            tiles: self.tiles(),
            nodes: &self.nodes,
            config: &self.config,
            holders: &self.holders,
            land: &self.land,
            danger: &self.danger,
        };
        source.build(&self.roads.counted(), watched).unwrap()
    }

    pub fn costs(&self) -> TileCosts {
        self.tables().costs
    }

    pub fn entries(&self) -> Vec<LandEntry> {
        self.tables().routes.land.unwrap().entries
    }
}

/// `percent` of a hundred.
fn chance(rng: &mut DetRandom, percent: i32) -> bool {
    rng.next_int(100) < percent
}

/// Column and row.
fn place(tile: usize) -> (usize, usize) {
    (tile % COLS, tile / COLS)
}

/// Land with some lakes inside a border of water; every settlement joined to one before it by a
/// road, and three more roads.
pub(crate) fn random_map(seed: u64) -> MapDef {
    let mut rng = DetRandom::for_key(seed, 0, 7, 0, 0);
    let border = |t: usize| {
        let (column, r) = place(t);
        column == 0 || r == 0 || column == COLS - 1 || r == ROWS - 1
    };
    loop {
        let water: Vec<bool> = (0..SIZE)
            .map(|t| border(t) || chance(&mut rng, 8))
            .collect();
        if let Some(map) = try_map(&mut rng, &water) {
            return map;
        }
    }
}

fn neighbours(tile: usize) -> impl Iterator<Item = usize> {
    let shape = TileMap {
        cols: COLS as i32,
        rows: ROWS as i32,
        wrap: false,
        terrain: vec![fes_data::TileTerrain::Plains; SIZE],
        river: vec![false; SIZE],
        node_key: vec![None; SIZE],
        land: None,
    };
    shape.neighbours(tile).collect::<Vec<_>>().into_iter()
}

/// The fewest steps over land.
fn way_over(water: &[bool], from: usize, to: usize) -> Option<Vec<usize>> {
    let mut before = vec![usize::MAX; SIZE];
    before[from] = from;
    let mut open = std::collections::VecDeque::from([from]);
    while let Some(tile) = open.pop_front() {
        for next in neighbours(tile).filter(|&t| !water[t]) {
            if before[next] == usize::MAX {
                before[next] = tile;
                open.push_back(next);
            }
        }
    }
    let mut way = vec![to];
    while *way.last()? != from {
        let back = before[*way.last()?];
        if back == usize::MAX {
            return None;
        }
        way.push(back);
    }
    Some(way)
}

fn try_map(rng: &mut DetRandom, water: &[bool]) -> Option<MapDef> {
    let free: Vec<usize> = (0..SIZE).filter(|&t| !water[t]).collect();
    let shore = |t: usize| neighbours(t).any(|n| water[n]);
    let mut settled: Vec<usize> = Vec::new();
    while settled.len() < 3 * REGIONS {
        let tile = free[rng.next_int(free.len() as i32) as usize];
        let is_port = settled.len().is_multiple_of(6);
        if !settled.contains(&tile) && (!is_port || shore(tile)) {
            settled.push(tile);
        }
    }
    let mut road = vec![0; SIZE];
    let mut joins: Vec<(usize, usize)> = (1..settled.len())
        .map(|k| (k, rng.next_int(k as i32) as usize))
        .collect();
    for _ in 0..3 {
        let mut any = || rng.next_int(settled.len() as i32) as usize;
        joins.push((any(), any()));
    }
    for (a, b) in joins {
        for tile in way_over(water, settled[a], settled[b])? {
            road[tile] = road[tile].max([1, 1, 1, 2, 3][rng.next_int(5) as usize]);
        }
    }
    let mut nodes = String::from("key,level,parent,port,climate,hemisphere,danger_permille\n");
    nodes += "w,Continent,,,temperate,north,\nn0,Nation,w,,,,\nn1,Nation,w,,,,\n";
    let key = |k: usize| format!("{}{k}", if k.is_multiple_of(3) { "c" } else { "v" });
    for region in 0..REGIONS {
        let danger = [String::new(), "2500".into()][region % 2].clone();
        writeln!(nodes, "r{region},Region,n{},,,,{danger}", region / 2).unwrap();
    }
    for k in (0..settled.len()).step_by(3) {
        let port = if k.is_multiple_of(6) { "1" } else { "" };
        writeln!(nodes, "{},City,r{},{port},,,", key(k), k / 3).unwrap();
        for v in [k + 1, k + 2] {
            writeln!(nodes, "{},Village,{},,,,", key(v), key(k)).unwrap();
        }
    }
    let mut tiles = format!("# cols={COLS} rows={ROWS} wrap=0\n");
    tiles += "q,r,terrain,river,node,holder,road,flow,shore\n";
    for t in 0..SIZE {
        let (column, r) = place(t);
        let q = column as i32 - (r / 2) as i32;
        if water[t] {
            writeln!(tiles, "{q},{r},water,,,,,,").unwrap();
            continue;
        }
        let names = ["plains", "pasture", "forest", "hills", "mountain", "coast"];
        let terrain = names[rng.next_int(6) as usize];
        let node = settled.iter().position(|&at| at == t);
        // Some waste between the regions.
        let region = node.map_or(rng.next_int(REGIONS as i32) as usize, |k| k / 3);
        let holder = if node.is_none() && chance(rng, 25) {
            format!("n{}", region / 2)
        } else {
            format!("r{region}")
        };
        let grade = [String::new(), "1".into(), "2".into(), "3".into()][road[t]].clone();
        let sea = if shore(t) { "1" } else { "" };
        let node = node.map(key).unwrap_or_default();
        writeln!(tiles, "{q},{r},{terrain},,{node},{holder},{grade},,{sea}").unwrap();
    }
    let mut source = InMemoryDataSource::new();
    source.add(NODES_FILE, &nodes);
    let sea = "c0,c6,1,300,Sea\nc6,c0,1,300,Sea\n";
    source.add(
        ROUTES_FILE,
        &format!("from,to,travel_turns,cost_per_unit,terrain\n{sea}"),
    );
    source.add(MAP_TILES_FILE, &tiles);
    Some(MapDef::load(&source).unwrap())
}
