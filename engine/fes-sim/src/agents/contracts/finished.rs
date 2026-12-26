//! Takes ended agreements out of the contract table once nothing reads them any more. Contract
//! IDs are never given again, so a cleared ID names nothing.
use super::ContractTable;
use crate::agents::contract_system::returning_legs;
use crate::agents::intermediation::{AgencyTerms, SettlementStatus};
use crate::agents::CargoTable;
use crate::economy::MarketStore;
use crate::SimContext;
use std::collections::BTreeSet;

/// Runs at the quarter end, after the statistics have read the quarter.
pub(crate) fn clear_finished(ctx: &mut SimContext) {
    if !ctx.clock().is_quarter_end() || ctx.world.try_get::<ContractTable>().is_none() {
        return;
    }
    let needed = needed_ids(ctx);
    let table = ctx.world.get_mut::<ContractTable>();
    table.clear_agencies(&needed);
    table.clear_carriage(&needed);
    table.clear_supplies();
}

/// The contracts that goods, an open claim, a load on the road or a returning row still name.
fn needed_ids(ctx: &SimContext) -> BTreeSet<i32> {
    let table = ctx.world.get::<ContractTable>();
    let mut ids = returning_legs(ctx);
    ids.extend(table.custody.waiting());
    let loads = table.intermediation.shipments.values();
    ids.extend(
        loads
            .filter(|load| load.units > 0)
            .map(|load| load.contract),
    );
    if let Some(cargo) = ctx.world.try_get::<CargoTable>() {
        ids.extend(
            cargo
                .basis_lots()
                .filter_map(|(_, _, lot)| lot.contract_id()),
        );
    }
    if let Some(markets) = ctx.world.try_get::<MarketStore>() {
        ids.extend(markets.agencies_owing_storage());
    }
    ids
}

impl ContractTable {
    /// Closed, with every coin of its freight and tolls settled, and named by nothing.
    fn carriage_is_finished(&self, id: i32, needed: &BTreeSet<i32>) -> bool {
        let state = &self.intermediation;
        let terms = &state.carriage[&id];
        let settled = self.carriage_progress.get(&id).is_none_or(|progress| {
            let mut dispatches = [progress.dispatch, progress.replacement_dispatch].into_iter();
            progress.toll_arrears.is_empty()
                && !dispatches.any(|dispatch| self.earned_freight_unpaid.contains_key(&dispatch))
        });
        terms.status == SettlementStatus::Closed
            && terms.closed_turn.is_some()
            && settled
            && state
                .escrows
                .get(&id)
                .is_none_or(|escrow| escrow.balance == 0)
            && !needed.contains(&id)
    }

    /// An agency and the carriage it ordered go together: a payment on either is booked on both.
    fn clear_agencies(&mut self, needed: &BTreeSet<i32>) {
        let state = &self.intermediation;
        let finished = |(id, terms): (&i32, &AgencyTerms)| {
            let ordered = terms.transport_contract;
            let done = terms.closed_turn.is_some()
                && !needed.contains(id)
                && ordered.is_none_or(|id| self.carriage_is_finished(id, needed));
            done.then_some(*id)
        };
        let gone: BTreeSet<i32> = state.agencies.iter().filter_map(finished).collect();
        let kept = |id: &i32| !gone.contains(id);
        self.intermediation.agencies.retain(|id, _| kept(id));
        self.agency_shelf.retain(|id, _| kept(id));
        self.custody.claims.retain(|claim| kept(&claim.contract));
    }

    /// A carriage ordered by an agency stays as long as the agency, whose load check reads it.
    fn clear_carriage(&mut self, needed: &BTreeSet<i32>) {
        let agencies = self.intermediation.agencies.values();
        let ordered: BTreeSet<i32> = agencies
            .filter_map(|terms| terms.transport_contract)
            .collect();
        let ids = self.intermediation.carriage.keys().copied();
        let gone: BTreeSet<i32> = ids
            .filter(|&id| !ordered.contains(&id) && self.carriage_is_finished(id, needed))
            .collect();
        if gone.is_empty() {
            return;
        }
        let kept = |id: &i32| !gone.contains(id);
        let state = &mut self.intermediation;
        state.carriage.retain(|id, _| kept(id));
        state.escrows.retain(|id, _| kept(id));
        state.shipments.retain(|_, load| kept(&load.contract));
        for terms in state.supply.values_mut() {
            terms.dispatch_schedule.retain(|leg| kept(&leg.shipment));
        }
        self.detailed_carriage.retain(|id, _| kept(id));
        self.carriage_progress.retain(|id, _| kept(id));
        self.aggregate_carriage.retain(|id, _| kept(id));
        self.custody.returns.retain(|id, _| kept(id));
        self.custody.claims.retain(|claim| kept(&claim.contract));
    }

    /// The terms of a supply outlive its row only for the legs still on their way.
    fn clear_supplies(&mut self) {
        let state = &mut self.intermediation;
        let standing: BTreeSet<i32> = state.supply_ids.iter().copied().collect();
        state
            .supply
            .retain(|id, terms| standing.contains(id) || !terms.dispatch_schedule.is_empty());
    }
}

#[cfg(test)]
#[path = "finished_tests.rs"]
mod tests;
