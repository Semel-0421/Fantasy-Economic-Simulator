//! The tile map and the trails over it, for the front end (hex trails, spec 8).
use crate::world::{NodeTable, RouteTable, TrailPaths};
use crate::SimContext;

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
    })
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
