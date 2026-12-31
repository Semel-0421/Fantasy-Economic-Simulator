//! Where the states and groups may build, and nation-wide price sums (C# `FacilityPlaces`,
//! `NationMarkets`, `DevelopmentState.LandProjectsAt`).
use super::development::DevelopmentState;
use super::groups::{GroupTable, KIND_STATE_ENTERPRISE};
use crate::economy::MarketStore;
use crate::world::NodeTable;
use fes_core::WorldLevel;
use fes_data::defs::FacilityDef;

/// C# `StateProjectKind`.
pub mod project_kind {
    pub const FARMLAND: u8 = 0;
    pub const MINE: u8 = 1;
    pub const HARBOR: u8 = 2;
    pub const HIGHWAY: u8 = 3;
    pub const ROAD: u8 = 4;
    pub const TEMPLE: u8 = 5;
    pub const WALL: u8 = 6;
    pub const CHECKPOINT: u8 = 7;
    pub const COUNT: usize = 8;
}

/// Whether anything can be built at a node: a class has no land of its own (DEC-105).
pub fn is_land(nodes: &NodeTable, node: i32) -> bool {
    !nodes.absorbed() || nodes.level[node as usize] >= WorldLevel::City as u8
}

/// C# `FacilityPlaces.Allowed`, terrain included: the facility's type may stand at this node.
pub fn allowed(def: &FacilityDef, nodes: &NodeTable, node: i32) -> bool {
    allowed_off_terrain(def, nodes, node)
        && (def.terrain_mask == 0 || nodes.tag_mask[node as usize] & def.terrain_mask != 0)
}

/// `allowed` without the terrain clause, for a node (a nation) that stands for the land below it.
pub fn allowed_off_terrain(def: &FacilityDef, nodes: &NodeTable, node: i32) -> bool {
    // DEC-104: a class has no land of its own, so a fine workshop stands only at a seat.
    !(nodes.absorbed()
        && def.core_only
        && nodes.level[node as usize] >= WorldLevel::City as u8
        && !nodes.is_seat(node))
}

/// C# `NationMarkets.AddPrices`: a good's price and anchor at each of the nodes carrying it.
pub fn add_prices(
    markets: &MarketStore,
    nodes: &[i32],
    good: i32,
    price: &mut i64,
    anchor: &mut i64,
) {
    for &node in nodes {
        if let Some(cell) = markets.try_find_cell(node as usize, good) {
            *price += i64::from(markets.price[cell]);
            *anchor += i64::from(markets.good_usual_price[good as usize]);
        }
    }
}

impl DevelopmentState {
    /// C# `LandProjectsAt`: farmland and mine projects planned or under way at a node.
    pub fn land_projects_at(&self, node: i32) -> i32 {
        self.projects
            .iter()
            .filter(|p| {
                p.node == node && (p.kind == project_kind::FARMLAND || p.kind == project_kind::MINE)
            })
            .count() as i32
    }
}

/// C# `GroupDirectory.StateEnterpriseOf`: the last state enterprise row at the nation node, or -1.
pub fn state_enterprise_of(groups: &GroupTable, nation_node: i32) -> i32 {
    (0..groups.count())
        .rposition(|g| groups.kind[g] == KIND_STATE_ENTERPRISE && groups.node[g] == nation_node)
        .map_or(-1, |g| g as i32)
}
