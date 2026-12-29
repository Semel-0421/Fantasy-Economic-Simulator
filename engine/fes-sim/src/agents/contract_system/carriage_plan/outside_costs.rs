//! Outside rows' prospective freight, priced once per year's signing for each row, shipper
//! currency and lane. An outside quote (`prospective_cost` with `own == false`) reads the row's
//! position, vehicle and employer, its carrier group's utilisation and tax regime, the shipper's
//! currency, exchange rates, routes, hazards and the turn. Signing writes supply contracts,
//! bookings and cash, none of which the quote reads, so a quote priced earlier in the run is the
//! quote now. So it is with the carriers' characters and their records, which change at the end of
//! a week. Testing builds price every quote the old way as well and compare.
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
use super::{
    account, available_rows, blocked_row, company_returns, has_cargo, has_open_carriage, licensed,
    party_group, payroll_employer, prospective_cost, Account, AgentTable, CarrierOption, Lane,
    Live, RowFacts, Standing, MODE_AUTOMATED,
};
use crate::agents::intermediation::carriage::utilisation::Fleets;
use crate::agents::intermediation::carriage::{prospective_cost_with, FreightAsk, Prospect};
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
    known: HashMap<Key, Option<FreightAsk>>,
    utilisation: HashMap<i32, (i64, i64)>,
    fleets: Fleets,
}

/// What one planner read that the run does not know yet, and how often it reused a value.
#[derive(Default)]
pub(in crate::agents::contract_system) struct FreshCosts {
    found: HashMap<Key, Option<FreightAsk>>,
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
    ) -> Option<FreightAsk> {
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
            let mut utilisation = |carrier| {
                let known = self.utilisation.get(&carrier);
                fresh.utilisation(ctx, &self.fleets, carrier, known)
            };
            let cost = prospective_cost_with(ctx, prospect, &mut utilisation);
            fresh.found.insert(key, cost);
            cost
        };
        #[cfg(feature = "testing")]
        assert_eq!(
            cost,
            cost_of(ctx, row, shipper, lane, false),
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
        fleets: &Fleets,
        carrier: i32,
        known: Option<&(i64, i64)>,
    ) -> (i64, i64) {
        let Some(&ratio) = known.or_else(|| self.utilisation.get(&carrier)) else {
            let ratio = fleets.utilisation(ctx, carrier);
            self.utilisation.insert(carrier, ratio);
            return ratio;
        };
        self.utilisation_reused += 1;
        #[cfg(feature = "testing")]
        assert_eq!(
            ratio,
            fleets.utilisation(ctx, carrier),
            "reused utilisation of group {carrier}"
        );
        ratio
    }
}

/// One weekly pass. Dispatch changes loads, bookings, cash and positions, but never
/// group membership, headquarters, opening records or previous-quarter trip weeks.
/// Keep only the ratios and price each prospect against the live world.
#[derive(Default)]
pub(in crate::agents::contract_system) struct DispatchCosts {
    costs: FreshCosts,
    fleets: Fleets,
    /// Where the rows stand by a turn, from the first question on.
    standing: Option<(i32, Standing)>,
}

impl DispatchCosts {
    pub(in crate::agents::contract_system) fn cost(
        &mut self,
        ctx: &SimContext,
        prospect: Prospect,
    ) -> Option<FreightAsk> {
        let cost = prospective_cost_with(ctx, prospect, &mut |carrier| {
            self.costs.utilisation(ctx, &self.fleets, carrier, None)
        });
        #[cfg(feature = "testing")]
        assert_eq!(cost, prospective_cost(ctx, prospect), "dispatch quote");
        cost
    }

    /// The rows standing at `source` by `by_turn` that can be offered a load, with their group.
    fn rows_at(&mut self, ctx: &SimContext, source: i32, by_turn: i32) -> Vec<(i32, i32)> {
        let known = self.standing.take().filter(|&(turn, _)| turn == by_turn);
        let (_, standing) = self
            .standing
            .insert(known.unwrap_or_else(|| (by_turn, Standing::new(ctx, by_turn))));
        let rows = available_rows(ctx, by_turn, standing.at(source).iter().copied());
        #[cfg(feature = "testing")]
        assert_eq!(
            rows,
            rows_at_source(ctx, source, by_turn),
            "rows at {source}"
        );
        rows
    }

    pub(in crate::agents::contract_system) fn record(&self, probe: &Probe) {
        probe.count(
            Counter::DispatchUtilisationRead,
            self.costs.utilisation.len() as u64,
        );
        probe.count(
            Counter::DispatchUtilisationReused,
            self.costs.utilisation_reused,
        );
    }
}

/// The walk over all rows that `DispatchCosts::rows_at` and `SigningRows::rows` stand for.
#[cfg(any(test, feature = "testing"))]
pub(super) fn rows_at_source(ctx: &SimContext, source: i32, by_turn: i32) -> Vec<(i32, i32)> {
    let agents = ctx.world.get::<AgentTable>();
    let rows = (0..agents.count() as i32).filter(|&row| {
        let at = row as usize;
        agents.node[at] == source && agents.destination[at] < 0
            || agents.destination[at] == source && agents.arrival_turn[at] <= by_turn
    });
    available_rows(ctx, by_turn, rows)
}

fn cost_of(
    ctx: &SimContext,
    row: i32,
    shipper: Account,
    lane: Lane,
    own: bool,
) -> Option<FreightAsk> {
    prospective_cost(ctx, prospect(row, shipper, lane, own))
}

pub(super) fn prospect(row: i32, shipper: Account, lane: Lane, own: bool) -> Prospect {
    Prospect {
        shipper,
        row,
        origin: lane.origin,
        destination: lane.destination,
        good: lane.good,
        units: lane.units,
        unit_value: lane.unit_value,
        own,
    }
}

pub(super) fn self_option(
    ctx: &SimContext,
    facts: &dyn RowFacts,
    row: i32,
    booked: bool,
    lane: Lane,
    by_turn: i32,
) -> Option<CarrierOption> {
    let shipper = Account::Merchant(row);
    let agents = ctx.world.get::<AgentTable>();
    let at = row as usize;
    let present = agents.node[at] == lane.origin && agents.destination[at] < 0
        || agents.destination[at] == lane.origin && agents.arrival_turn[at] <= by_turn;
    if !present
        || agents.mode[at] != MODE_AUTOMATED
        || (!booked && payroll_employer(&ctx.world, row).is_some())
        || blocked_row(ctx, row)
        || !facts.own_available(ctx, row, by_turn)
        || !licensed(ctx, row, shipper, lane)
    {
        return None;
    }
    if !booked
        && (facts.self_booked(ctx, row, by_turn)
            || facts.open_carriage(ctx, row)
            || has_cargo(ctx, row))
    {
        return None;
    }
    Some(CarrierOption {
        row,
        carrier: shipper,
        ask: cost_of(ctx, row, shipper, lane, true)?,
        own: true,
    })
}

/// The carrying party's options for one lane: its own vehicle first, by lowest cost then row,
/// then outside rows by lowest freight then row (R-44, l.340). `booked` is a merchant row already
/// tied to the contract (R-46); `by_turn` is when the row must stand at the source.
pub(in crate::agents::contract_system) fn carrier_options(
    costs: &mut DispatchCosts,
    ctx: &SimContext,
    party: i32,
    booked: Option<i32>,
    lane: Lane,
    by_turn: i32,
) -> Vec<CarrierOption> {
    let rows = costs.rows_at(ctx, lane.origin, by_turn);
    price_options(ctx, party, booked, lane, by_turn, rows, Some(costs))
}

pub(super) fn price_options(
    ctx: &SimContext,
    party: i32,
    booked: Option<i32>,
    lane: Lane,
    by_turn: i32,
    rows: Vec<(i32, i32)>,
    mut costs: Option<&mut DispatchCosts>,
) -> Vec<CarrierOption> {
    let shipper = account(party);
    let mut own = Vec::new();
    if party < 0 {
        own.extend(self_option(
            ctx,
            &Live,
            booked.unwrap_or(!party),
            booked.is_some(),
            lane,
            by_turn,
        ));
    }
    let mut outside = Vec::new();
    let returns = company_returns(ctx);
    let own_group = party_group(ctx, party);
    for (row, group) in rows {
        if !licensed(ctx, row, shipper, lane) {
            continue;
        }
        let mine = Some(group) == own_group && party >= 0;
        if returns
            .get(&row)
            .is_some_and(|booking| booking.until > by_turn)
            || mine && (has_open_carriage(ctx, row) || has_cargo(ctx, row))
        {
            continue;
        }
        let ask = match &mut costs {
            Some(cache) => cache.cost(ctx, prospect(row, shipper, lane, mine)),
            None => cost_of(ctx, row, shipper, lane, mine),
        };
        let Some(ask) = ask else {
            continue;
        };
        let option = CarrierOption {
            row,
            carrier: Account::Group(group),
            ask,
            own: mine,
        };
        if mine {
            own.push(option);
        } else if Some(group) != own_group {
            outside.push(option);
        }
    }
    own.sort_by_key(|option| (option.ask.asked, option.row));
    outside.sort_by_key(|option| (option.ask.asked, option.row));
    own.extend(outside);
    own
}
