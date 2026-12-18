//! Outside rows' prospective freight, priced once per year's signing for each row, shipper
//! currency and lane. An outside quote (`prospective_cost` with `own == false`) reads the row's
//! position, vehicle and employer, its carrier group's utilisation and tax regime, the shipper's
//! currency, exchange rates, routes, hazards and the turn. Signing writes supply contracts,
//! bookings and cash, none of which the quote reads, so a quote priced earlier in the run is the
//! quote now. Testing builds price every quote the old way as well and compare.
//!
//! The shipper enters an outside quote only through its currency: `prospective_cost` converts the
//! lane value into it and prices the freight in it, and the carrier's forecast never reads the
//! shipper. So the two sides of a pair, and every party paying in one currency, share quotes.
//!
//! A carrier group's utilisation (`group_utilisation`) is kept for the run as well. It reads the
//! rows' owners and groups, group kinds and headquarters, the membership changes, the rows' and
//! jurisdictions' trip weeks, the opening record and the turn. A signing adds a supply row and its
//! terms, books a row on it and pays a deposit through the exchange ledger: it writes none of
//! these, so a utilisation read earlier in the run is the utilisation now. Testing builds compare
//! every reused one with a live reading.
//!
//! The run's quotes are read-only while pairs are planned: each planner (the calling thread or
//! one worker) keeps the quotes it priced in its own `FreshCosts`, which the calling thread folds
//! into the run's `OutsideCosts` afterwards. Folding order does not matter: equal keys hold equal
//! values.
use super::{account, Lane};
use crate::agents::intermediation::carriage::utilisation::group_utilisation;
use crate::agents::intermediation::carriage::{prospective_cost_with, Prospect};
use crate::probe::{Counter, Probe};
use crate::world::{node_currency, NodeTable};
use crate::SimContext;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    row: i32,
    currency: i32,
    lane: Lane,
}

/// The quotes and utilisations read so far in this year's signing.
#[derive(Default)]
pub(in crate::agents::contract_system) struct OutsideCosts {
    known: HashMap<Key, Option<i64>>,
    utilisation: HashMap<i32, (i64, i64)>,
}

/// What one planner read that the run does not know yet, and how often it reused a value.
#[derive(Default)]
pub(in crate::agents::contract_system) struct FreshCosts {
    found: HashMap<Key, Option<i64>>,
    reused: u64,
    utilisation: HashMap<i32, (i64, i64)>,
    utilisation_reused: u64,
}

impl OutsideCosts {
    /// Takes in what a planner read and counts its reuse and pricing.
    pub(in crate::agents::contract_system) fn absorb(&mut self, probe: &Probe, fresh: FreshCosts) {
        probe.count(Counter::ContractOutsideReused, fresh.reused);
        probe.count(Counter::ContractOutsidePriced, fresh.found.len() as u64);
        let read = fresh.utilisation.len() as u64;
        probe.count(Counter::ContractUtilisationRead, read);
        probe.count(Counter::ContractUtilisationReused, fresh.utilisation_reused);
        self.known.extend(fresh.found);
        self.utilisation.extend(fresh.utilisation);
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
        let shipper = account(party);
        let nodes = ctx.services.get::<NodeTable>();
        let currency = node_currency(nodes, shipper.node(&ctx.world));
        let key = Key {
            row,
            currency,
            lane,
        };
        let cost = if let Some(&cost) = self.known.get(&key).or_else(|| fresh.found.get(&key)) {
            fresh.reused += 1;
            cost
        } else {
            let prospect = Prospect {
                shipper,
                row,
                origin: lane.origin,
                destination: lane.destination,
                good: lane.good,
                units: lane.units,
                unit_value: lane.unit_value,
                own: false,
            };
            let mut utilisation =
                |carrier| fresh.utilisation(ctx, carrier, self.utilisation.get(&carrier));
            let cost = prospective_cost_with(ctx, prospect, &mut utilisation);
            fresh.found.insert(key, cost);
            cost
        };
        #[cfg(feature = "testing")]
        assert_eq!(
            cost,
            super::cost_of(ctx, row, shipper, lane, false),
            "outside quote of row {row} for {party}"
        );
        cost
    }
}

impl FreshCosts {
    /// The carrier group's utilisation, read once in the run.
    fn utilisation(
        &mut self,
        ctx: &SimContext,
        carrier: i32,
        known: Option<&(i64, i64)>,
    ) -> (i64, i64) {
        let Some(&ratio) = known.or_else(|| self.utilisation.get(&carrier)) else {
            let ratio = group_utilisation(ctx, carrier);
            self.utilisation.insert(carrier, ratio);
            return ratio;
        };
        self.utilisation_reused += 1;
        #[cfg(feature = "testing")]
        assert_eq!(
            ratio,
            group_utilisation(ctx, carrier),
            "reused utilisation of group {carrier}"
        );
        ratio
    }
}

/// One weekly pass. Dispatch changes loads, bookings, cash and positions, but never
/// group membership, headquarters, opening records or previous-quarter trip weeks.
/// Keep only the ratios and price each prospect against the live world.
#[derive(Default)]
pub(in crate::agents::contract_system) struct DispatchCosts(FreshCosts);

impl DispatchCosts {
    pub(in crate::agents::contract_system) fn cost(
        &mut self,
        ctx: &SimContext,
        prospect: Prospect,
    ) -> Option<i64> {
        let cost = prospective_cost_with(ctx, prospect, &mut |carrier| {
            self.0.utilisation(ctx, carrier, None)
        });
        #[cfg(feature = "testing")]
        assert_eq!(
            cost,
            super::prospective_cost(ctx, prospect),
            "dispatch quote"
        );
        cost
    }

    pub(in crate::agents::contract_system) fn record(&self, probe: &Probe) {
        probe.count(
            Counter::DispatchUtilisationRead,
            self.0.utilisation.len() as u64,
        );
        probe.count(
            Counter::DispatchUtilisationReused,
            self.0.utilisation_reused,
        );
    }
}
