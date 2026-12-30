//! The tile map and the trails over it, for the front end (hex trails, spec 8).
use crate::world::{
    NodeBanks, NodeTable, RouteTable, TileCosts, TileHolders, TileRoads, TileWorks, TrailPaths,
    Work, WorkDuty, WorkHolder, WorkLoss,
};
use crate::{Services, SimContext};
use fes_data::{TileMap, TileTerrain};
use std::collections::BTreeMap;

/// The tile grid of the map data. The lists hold one entry per tile, row by row: tile
/// `r * cols + column`, where the tile `(q, r)` stands in column `q + r / 2`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MapTilesView {
    pub cols: i32,
    pub rows: i32,
    /// The east and west edges are joined.
    pub wrap: bool,
    /// `TileTerrain` as its number: 0 plains, 1 pasture, 2 forest, 3 hills, 4 mountain, 5 coast,
    /// 6 water.
    pub terrain: Vec<u8>,
    pub river: Vec<bool>,
    /// The node on the tile, -1 for none.
    pub node: Vec<i32>,
    /// None for a tile file without territory.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub land: Option<MapLandView>,
}

/// Territory, roads, river ways and coast, one entry per tile as in `MapTilesView`.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MapLandView {
    /// The node of the region, or of the nation for crown waste; -1 on water.
    pub holder: Vec<i32>,
    /// `RoadGrade` as its number now: 0 none, 1 road, 2 paved, 3 highway.
    pub road: Vec<u8>,
    /// The neighbours to which a step is by road, as the walks and the routes count it: bit `d` for
    /// the one in direction `d` (0 to 5, as in `flow`). A road built or lost joins or parts with
    /// the next count of the roads, a week after `road` shows it at the latest.
    pub road_joins: Vec<u8>,
    /// Quarters of the paving that stand, 0 to 4; a highway worn down has 0.
    pub paving: Vec<u8>,
    /// The direction (0 to 5) the river leaves the tile by, -1 without a river.
    pub flow: Vec<i8>,
    /// The tile touches the open sea.
    pub shore: Vec<bool>,
    /// The body of water the tile is part of, -1 on land: water tiles that touch have one number,
    /// from 0 in the order of their first tiles. Read off the map alone; no rule uses it.
    pub water: Vec<i32>,
    /// Not by tile: each work with its tiles, the oldest first. A tile can be in several.
    pub works: Vec<MapWorkView>,
}

/// A work on tiles and who has the right to it (spec 7.7).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct MapWorkView {
    /// `WorkKind` as its number: 0 farmland, 1 mine, 2 harbour, 3 road, 4 paving, 5 highway,
    /// 6 temple, 7 wall, 8 checkpoint, 9 villa, 10 castle.
    pub kind: u8,
    pub tiles: Vec<i32>,
    /// The nodes that granted it, in the order of the tiles: regions, and the nation on crown waste.
    pub granted_by: Vec<i32>,
    pub holder: MapWorkHolder,
    pub duty: WorkDuty,
    /// The week the right ends by itself; None for no end.
    pub term: Option<i32>,
    pub lost_when: WorkLoss,
    /// Else it is under way.
    pub finished: bool,
    /// The week it is due, or was; -1 for a work of the map data.
    pub finished_by: i32,
    /// Of a building: its number among those of its kind at the place, from 1. 0 for the others.
    pub level: i32,
    /// 0 to 1,000; what nobody keeps falls to 0 and is gone.
    pub condition: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum MapWorkHolder {
    /// The node of the nation.
    Nation(i32),
    /// The node of the house.
    House(i32),
    Player,
    Nobody,
}

/// None when the map data has no tile file.
pub fn map_tiles(ctx: &SimContext) -> Option<MapTilesView> {
    let tiles = ctx.services.map.tiles.as_ref()?;
    let nodes = ctx.services.get::<NodeTable>();
    let node = |key: &Option<String>| {
        key.as_deref()
            .and_then(|key| nodes.try_find(key))
            .map_or(-1, |n| n.0)
    };
    Some(MapTilesView {
        cols: tiles.cols,
        rows: tiles.rows,
        wrap: tiles.wrap,
        terrain: tiles.terrain.iter().map(|&t| t as u8).collect(),
        river: tiles.river.clone(),
        node: tiles.node_key.iter().map(node).collect(),
        land: land(ctx, tiles),
    })
}

fn land(ctx: &SimContext, tiles: &TileMap) -> Option<MapLandView> {
    let land = tiles.land.as_ref()?;
    let holders = ctx.services.get::<TileHolders>();
    let roads = ctx.world.get::<TileRoads>();
    let costs = ctx.services.get::<TileCosts>();
    let size = tiles.terrain.len();
    let joins = |tile: usize| {
        let by_road = |&way: &u8| {
            let beside = tiles.neighbour(tile, way);
            beside.is_some_and(|beside| costs.is_road(tile, beside))
        };
        (0..6).filter(by_road).fold(0, |mask, way| mask | 1 << way)
    };
    Some(MapLandView {
        holder: (0..size).map(|tile| holders.of(tile)).collect(),
        road: (0..size).map(|tile| roads.grade(tile) as u8).collect(),
        road_joins: (0..size).map(joins).collect(),
        paving: (0..size).map(|tile| roads.road(tile).paving).collect(),
        flow: land
            .flow
            .iter()
            .map(|way| way.map_or(-1, |way| way as i8))
            .collect(),
        shore: land.shore.clone(),
        water: bodies_of_water(tiles),
        works: works(ctx),
    })
}

fn bodies_of_water(tiles: &TileMap) -> Vec<i32> {
    let mut body = vec![-1; tiles.terrain.len()];
    let mut count = 0;
    for first in 0..body.len() {
        let mut open = vec![first];
        while let Some(tile) = open.pop() {
            if tiles.terrain[tile] == TileTerrain::Water && body[tile] < 0 {
                body[tile] = count;
                open.extend(tiles.neighbours(tile));
            }
        }
        count += i32::from(body[first] == count);
    }
    body
}

pub(super) fn holder(services: &Services, holder: WorkHolder) -> MapWorkHolder {
    match holder {
        WorkHolder::Nation(nation) => {
            let banks = services.get::<NodeBanks>();
            MapWorkHolder::Nation(banks.nation_node(services.get(), nation))
        }
        WorkHolder::House(house) => MapWorkHolder::House(house),
        WorkHolder::Player => MapWorkHolder::Player,
        WorkHolder::Nobody => MapWorkHolder::Nobody,
    }
}

fn works(ctx: &SimContext) -> Vec<MapWorkView> {
    let mut levels = BTreeMap::new();
    let mut level = |work: &Work| {
        let levels = levels.entry((work.from, work.kind as u8)).or_insert(0);
        *levels += i32::from(work.kind.is_building());
        *levels
    };
    let works = ctx.world.get::<TileWorks>().iter();
    let row = works.map(|work| MapWorkView {
        kind: work.kind as u8,
        tiles: work.tiles.iter().map(|&tile| tile as i32).collect(),
        granted_by: work.granted_by.clone(),
        holder: holder(&ctx.services, work.holder),
        duty: work.duty(),
        term: work.term(),
        lost_when: work.lost_when(),
        finished: work.finished,
        finished_by: work.finished_by,
        level: level(work),
        condition: work.condition,
    });
    row.collect()
}

/// The tiles `(q, r)` under a route; empty for a route of the map data.
pub(super) fn path(ctx: &SimContext, route: usize) -> Vec<[i32; 2]> {
    let Some(tiles) = &ctx.services.map.tiles else {
        return Vec::new();
    };
    let axial = |tile: u32| <[i32; 2]>::from(tiles.axial(tile as usize));
    let path = match ctx.services.get::<RouteTable>().entry(route) {
        Some(entry) => entry.tiles.clone(),
        None => ctx.services.get::<TrailPaths>().of(route),
    };
    path.into_iter().map(axial).collect()
}
