//! Who asks for a toll and a licence along a way over the tiles (tile territory, spec 7.5).
use super::nodes::NodeTable;
use super::tiles::TileHolders;
use fes_core::WorldLevel;

/// A road leads into the territory of another region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gate {
    /// The node of the region entered: its toll is due.
    pub region: i32,
    /// The node of the nation left, whose licence is needed; -1 within one nation.
    pub leaves: i32,
}

/// The node of the region a traveller was last in, -1 before any. Crown waste does not change it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastRegion(pub i32);

impl LastRegion {
    /// The region of a settlement, where a way starts.
    pub fn at(nodes: &NodeTable, node: i32) -> Self {
        Self(nodes.ancestor_at(node, WorldLevel::Region))
    }

    /// Moves on to `tile`; the gate, if the step is by road into another region. Off the road the
    /// region changes without one.
    pub fn step(
        &mut self,
        nodes: &NodeTable,
        holders: &TileHolders,
        tile: usize,
        by_road: bool,
    ) -> Option<Gate> {
        let region = holders.region(tile);
        if region < 0 || region == self.0 {
            return None;
        }
        let last = std::mem::replace(&mut self.0, region);
        let nation = |region: i32| nodes.ancestor_at(region, WorldLevel::Nation);
        let left = if last < 0 { -1 } else { nation(last) };
        let leaves = if left == nation(region) { -1 } else { left };
        by_road.then_some(Gate { region, leaves })
    }
}
