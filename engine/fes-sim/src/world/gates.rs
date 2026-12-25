//! Who asks for a toll and a licence along a way over the tiles (tile territory, spec 7.5).
use super::entries::LandEntry;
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

/// What a place takes on cargo that comes by a route: a share of the cargo's value at `market`, for
/// the nation of `market` and in its coin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Levy {
    /// The node whose toll rate applies.
    pub toll: Option<i32>,
    /// The settlement entered: its surcharge falls on goods of its specialties.
    pub surcharge: Option<i32>,
    /// The cargo counts at the prices of the nearest market from here.
    pub market: i32,
}

impl Levy {
    /// Every place a route enters is a gate where no tile holds a road.
    pub(super) fn of_place(node: i32) -> Self {
        Self {
            toll: Some(node),
            surcharge: Some(node),
            market: node,
        }
    }

    /// The toll of a region, on the cargo's value at its core town.
    fn of_region(nodes: &NodeTable, region: i32) -> Self {
        Self {
            toll: Some(region),
            surcharge: None,
            market: nodes.core[region as usize],
        }
    }

    fn of_specialty(node: i32) -> Self {
        Self {
            toll: None,
            surcharge: Some(node),
            market: node,
        }
    }

    /// What a road way owes: a toll at every gate, the surcharge when it arrives by road.
    pub(crate) fn of_way(nodes: &NodeTable, entry: &LandEntry) -> Vec<Self> {
        let gates = entry.gates.iter();
        let tolls = gates.map(|gate| Self::of_region(nodes, gate.region));
        let end = entry.arrives_by_road.then(|| Self::of_specialty(entry.to));
        tolls.chain(end).collect()
    }

    /// A port is a gate: every landing owes the toll of its region and the surcharge of the port.
    pub(super) fn of_landing(nodes: &NodeTable, port: i32) -> Vec<Self> {
        let region = nodes.ancestor_at(port, WorldLevel::Region);
        let toll = (region >= 0).then(|| Self::of_region(nodes, region));
        toll.into_iter().chain([Self::of_specialty(port)]).collect()
    }

    /// The raw share due; `is_specialty` says whether the goods are a specialty of a settlement.
    pub fn rate(
        &self,
        tolls: &[i64],
        surcharges: &[i64],
        is_specialty: impl Fn(i32) -> bool,
    ) -> i64 {
        let toll = self.toll.map_or(0, |node| tolls[node as usize]);
        let special = self.surcharge.filter(|&node| is_specialty(node));
        toll + special.map_or(0, |node| surcharges[node as usize])
    }
}
