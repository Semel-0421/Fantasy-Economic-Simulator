//! Markets a facility lot can reach within its horizon, shared by one pass.
use crate::economy::MarketStore;
use crate::world::RoadDistances;
use crate::SimContext;
use std::collections::{BTreeMap, BTreeSet};

/// The full scan every indexed list must equal, in ascending node order.
pub(super) fn scan(
    ctx: &SimContext,
    origin: i32,
    good: i32,
    horizon: i32,
) -> impl Iterator<Item = i32> + '_ {
    let store = ctx.world.get::<MarketStore>();
    let roads = ctx.services.get::<RoadDistances>();
    (0..store.market_count() as i32).filter(move |&node| {
        node != origin
            && store.try_find_cell(node as usize, good).is_some()
            && in_reach(roads, origin, node, horizon)
    })
}

fn in_reach(roads: &RoadDistances, origin: i32, node: i32, horizon: i32) -> bool {
    roads
        .turns(origin, node)
        .is_some_and(|weeks| (1..horizon - 1).contains(&weeks))
}

/// Built once before a pass; the market layout and roads do not change inside one.
#[derive(Default)]
pub(super) struct DestinationIndex {
    horizon: i32,
    lists: BTreeMap<(i32, i32), Box<[i32]>>,
}

impl DestinationIndex {
    pub(super) fn build(
        ctx: &SimContext,
        origin_goods: impl IntoIterator<Item = (i32, i32)>,
        horizon: i32,
    ) -> Self {
        let store = ctx.world.get::<MarketStore>();
        let roads = ctx.services.get::<RoadDistances>();
        let keys: BTreeSet<_> = origin_goods.into_iter().collect();
        let mut lists = BTreeMap::new();
        let mut from = None;
        let mut reachable = Vec::new();
        for (origin, good) in keys {
            if from != Some(origin) {
                from = Some(origin);
                reachable.clear();
                reachable.extend(
                    (0..store.market_count() as i32)
                        .filter(|&node| node != origin && in_reach(roads, origin, node, horizon)),
                );
            }
            let list = reachable
                .iter()
                .copied()
                .filter(|&node| store.try_find_cell(node as usize, good).is_some())
                .collect();
            lists.insert((origin, good), list);
        }
        Self { horizon, lists }
    }

    /// `None` for a key or horizon the pass did not index; the caller then scans.
    pub(super) fn get(&self, origin: i32, good: i32, horizon: i32) -> Option<&[i32]> {
        if horizon != self.horizon {
            return None;
        }
        self.lists.get(&(origin, good)).map(|list| &**list)
    }
}
