//! Outside rows' prospective freight, priced once per year's signing for each row, party and
//! lane. An outside quote (`prospective_cost` with `own == false`) reads the row's position,
//! vehicle and employer, its carrier group's utilisation and tax regime, the shipper's currency,
//! exchange rates, routes, hazards and the turn. Signing writes supply contracts, bookings and
//! cash, none of which the quote reads, so a quote priced earlier in the run is the quote now.
//! Testing builds price every reused quote again and compare.
//!
//! The run's quotes are read-only while pairs are planned: each planner (the calling thread or
//! one worker) keeps the quotes it priced in its own `FreshCosts`, which the calling thread folds
//! into the run's `OutsideCosts` afterwards. Folding order does not matter: equal keys hold equal
//! quotes.
use super::{account, cost_of, Lane};
use crate::probe::{Counter, Probe};
use crate::SimContext;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    row: i32,
    party: i32,
    lane: Lane,
}

/// The quotes priced so far in this year's signing.
#[derive(Default)]
pub(in crate::agents::contract_system) struct OutsideCosts {
    known: HashMap<Key, Option<i64>>,
}

/// The quotes one planner priced that the run does not know yet, and how often it reused one.
#[derive(Default)]
pub(in crate::agents::contract_system) struct FreshCosts {
    found: HashMap<Key, Option<i64>>,
    reused: u64,
}

impl OutsideCosts {
    /// Takes in what a planner priced and counts its reuse and pricing.
    pub(in crate::agents::contract_system) fn absorb(&mut self, probe: &Probe, fresh: FreshCosts) {
        probe.count(Counter::ContractOutsideReused, fresh.reused);
        probe.count(Counter::ContractOutsidePriced, fresh.found.len() as u64);
        self.known.extend(fresh.found);
    }

    /// The outside quote of `row` carrying `lane` for `party`.
    pub(in crate::agents::contract_system) fn cost(
        &self,
        fresh: &mut FreshCosts,
        ctx: &SimContext,
        row: i32,
        party: i32,
        lane: Lane,
    ) -> Option<i64> {
        let key = Key { row, party, lane };
        let price = || cost_of(ctx, row, account(party), lane, false);
        let Some(&cost) = self.known.get(&key).or_else(|| fresh.found.get(&key)) else {
            let cost = price();
            fresh.found.insert(key, cost);
            return cost;
        };
        fresh.reused += 1;
        #[cfg(feature = "testing")]
        assert_eq!(
            cost,
            price(),
            "reused outside quote of row {row} for {party}"
        );
        cost
    }
}
