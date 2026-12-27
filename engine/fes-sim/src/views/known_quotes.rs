//! The last prices the player saw in each market (V44 Plan B, Task 2): no stock, demand or bids,
//! and nothing of a market they have not seen.
use crate::agents::known_quotes::{observe_here, KnownQuotes};
use crate::simulation::Simulation;
use crate::world::{node_currency, NodeTable};

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct KnownMarket {
    pub node: i32,
    pub currency: i32,
    pub seen_turn: i32,
    pub weeks_ago: i32,
    /// (good, price) of every good the market trades, by good.
    pub prices: Vec<(i32, i32)>,
}

/// Every market seen so far, by node; the one where the player stands has today's prices.
pub fn known_quotes(sim: &Simulation) -> Vec<KnownMarket> {
    let ctx = sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let mut seen = ctx.world.get::<KnownQuotes>().0.clone();
    seen.extend(observe_here(ctx));
    seen.into_iter()
        .map(|(node, o)| KnownMarket {
            node,
            currency: node_currency(nodes, node),
            seen_turn: o.turn,
            weeks_ago: ctx.turn() - o.turn,
            prices: o.prices,
        })
        .collect()
}
