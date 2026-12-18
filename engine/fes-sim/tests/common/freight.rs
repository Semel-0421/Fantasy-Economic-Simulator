//! Physical freight on individual merchant trips in the all-detailed free world.
//! A load crossing two consecutive routes counts once on each leg.
use fes_sim::agents::cargo::merchant_holder;
use fes_sim::agents::{AgentTable, CargoTable, MerchantBankrupt};
use fes_sim::economy::MarketStore;
use fes_sim::Simulation;
use std::collections::BTreeSet;

pub struct OutboundLoads(Vec<(usize, i32, i64)>);

impl OutboundLoads {
    /// Capture cargo before merchants arrive and can sell or reload at their destination.
    pub fn observe(sim: &Simulation) -> Self {
        let ctx = sim.context();
        let agents = ctx.world.get::<AgentTable>();
        let cargo = ctx.world.get::<CargoTable>();
        let markets = ctx.world.get::<MarketStore>();
        let mut loads = Vec::new();
        for row in 0..cargo.count() {
            let Ok(agent) = usize::try_from(cargo.holders()[row] - merchant_holder(0)) else {
                continue;
            };
            let Some(&destination) = agents.destination.get(agent) else {
                continue;
            };
            if destination >= 0
                && destination != agents.node[agent]
                && agents.arrival_turn[agent] <= sim.turn()
            {
                let unit_weight = markets.good_weight[cargo.goods()[row] as usize];
                loads.push((
                    agent,
                    destination,
                    i64::from(cargo.quantities()[row]) * i64::from(unit_weight),
                ));
            }
        }
        Self(loads)
    }

    /// Exclude replaced merchants: bankruptcy can reset a merchant's node to its home.
    pub fn arrived_weight(self, sim: &Simulation) -> i64 {
        let ctx = sim.context();
        let agents = ctx.world.get::<AgentTable>();
        let replaced: BTreeSet<_> = ctx
            .events
            .turn_log()
            .iter()
            .filter_map(|e| e.as_ref().as_any().downcast_ref::<MerchantBankrupt>())
            .map(|e| e.merchant as usize)
            .collect();
        self.0
            .into_iter()
            .filter(|(agent, destination, _)| {
                agents.node[*agent] == *destination && !replaced.contains(agent)
            })
            .map(|(_, _, weight)| weight)
            .sum()
    }
}
