//! The families that may buy a seized facility nobody won, read once for a pass over the auctions:
//! that of its node, then the richest seated in its nation, then the richest on its continent.
use crate::agents::asset_prices::Refs;
use crate::agents::groups::{GroupTable, KIND_PRIVATE_ENTERPRISE};
use crate::probe::Counter;
use crate::world::WorldState;

const TIERS: [Counter; 3] = [
    Counter::AuctionToNode,
    Counter::AuctionToNation,
    Counter::AuctionToContinent,
];

/// Stale once a facility is sold, so the owner drops it then. -1 where there is no family.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct AuctionBuyers {
    node: Vec<i32>,
    nation: Vec<i32>,
    continent: Vec<i32>,
}

impl AuctionBuyers {
    pub(super) fn build(world: &WorldState, r: Refs) -> Self {
        let mut buyers = Self {
            node: vec![-1; r.nodes.count()],
            nation: vec![-1; r.banks.nation_count(r.nodes) as usize],
            continent: vec![-1; r.nodes.continent_count() as usize],
        };
        let groups = world.get::<GroupTable>();
        // A tie stays with the lowest id.
        let richer = |g: usize, than: i32| than < 0 || groups.cash[g] > groups.cash[than as usize];
        let families = (0..groups.count())
            .filter(|&g| groups.kind[g] == KIND_PRIVATE_ENTERPRISE && groups.is_player[g] == 0);
        for g in families {
            let seat = groups.node[g];
            // As `family_at_node`: the last one founded there.
            buyers.node[seat as usize] = g as i32;
            let nation = buyers
                .nation
                .get_mut(r.banks.nation_of(r.nodes, seat) as usize);
            let continent = &mut buyers.continent[r.nodes.continent[seat as usize] as usize];
            let places = nation.into_iter().chain([continent]);
            for richest in places.filter(|than| richer(g, **than)) {
                *richest = g as i32;
            }
        }
        buyers
    }

    /// The first family in turn that has `needed` coins, with the counter of its tier.
    pub(super) fn first_able(
        &self,
        world: &WorldState,
        r: Refs,
        node: i32,
        needed: i64,
    ) -> Result<(i32, Counter), Counter> {
        let nation = r.banks.nation_of(r.nodes, node) as usize;
        let continent = r.nodes.continent[node as usize] as usize;
        let tiers = [
            self.node[node as usize],
            self.nation.get(nation).copied().unwrap_or(-1),
            self.continent[continent],
        ];
        if tiers.iter().all(|&family| family < 0) {
            return Err(Counter::AuctionFailFamily);
        }
        let cash = &world.get::<GroupTable>().cash;
        let able = |&(family, _): &(i32, Counter)| family >= 0 && cash[family as usize] >= needed;
        let found = tiers.into_iter().zip(TIERS).find(able);
        found.ok_or(Counter::AuctionFailCash)
    }
}
