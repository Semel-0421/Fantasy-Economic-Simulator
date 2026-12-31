//! Which rows a pair's party lookups read, found once per year's signing. A lookup still applies
//! every one of its checks to the rows it reads; the index only leaves out rows whose node or
//! owner rules them out. Signing writes contracts and cash, never a facility's node, owner or
//! group, nor a row's home or owner, so the shortlists hold for the whole run.
use crate::agents::facilities::{FacilityTable, OWNER_NPC};
use crate::agents::merchants::AgentTable;
use crate::world::WorldState;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct PartyIndex {
    /// By node: facilities owned by an NPC group there, in row order.
    facilities: HashMap<i32, Vec<usize>>,
    /// By home node: NPC rows based there, in row order.
    homes: HashMap<i32, Vec<usize>>,
}

impl PartyIndex {
    pub(super) fn new(world: &WorldState) -> Self {
        let mut index = Self::default();
        let f = world.get::<FacilityTable>();
        for i in 0..f.count() {
            if f.owner[i] == OWNER_NPC && f.group[i] >= 0 {
                index.facilities.entry(f.node[i]).or_default().push(i);
            }
        }
        let agents = world.get::<AgentTable>();
        for a in 0..agents.count() {
            if agents.owner[a] == OWNER_NPC {
                index.homes.entry(agents.home[a]).or_default().push(a);
            }
        }
        index
    }

    /// The facilities at `node` a party lookup can pick, in row order.
    pub(super) fn facilities(&self, node: i32) -> &[usize] {
        self.facilities.get(&node).map_or(&[], Vec::as_slice)
    }

    /// The rows based at `node` that can be parties, in row order.
    pub(super) fn homes(&self, node: i32) -> &[usize] {
        self.homes.get(&node).map_or(&[], Vec::as_slice)
    }
}
