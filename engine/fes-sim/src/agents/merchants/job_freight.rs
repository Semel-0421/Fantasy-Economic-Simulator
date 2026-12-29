//! Detailed contracted carriage. The ordinary merchant path remains available after handover.
use super::job::{u, DetailedJob};
use crate::agents::intermediation::{
    CarriageProgress, DeadlineValue, Loss, LossCause, SettlementStatus,
};

mod intake;
mod payments;
mod replacement;
mod settle;

impl DetailedJob<'_> {
    pub(super) fn own_agency(&self, id: i32) -> bool {
        let terms = &self.s.carriage_terms[&id];
        self.s.carriage_agencies.contains_key(&id) && terms.shipper == terms.carrier
    }

    /// R-43/R-46: a supply leg its own shipper carries (a trading company's member row, or a
    /// merchant row carrying for itself) owes itself no carrier claims, like an own agency leg.
    pub(super) fn own_leg(&self, id: i32) -> bool {
        let terms = &self.s.carriage_terms[&id];
        self.own_agency(id)
            || self.s.supply_legs.contains_key(&id) && terms.shipper == terms.carrier
    }

    pub(super) fn returning_agency(&self, id: i32) -> bool {
        self.own_agency(id)
            && self.s.agency_terms[&self.s.carriage_agencies[&id]]
                .closed_turn
                .is_some()
    }

    pub(super) fn record_carriage_raid(&mut self, id: i32, replacement: bool, units: i32) {
        if units == 0 {
            return;
        }
        let loss = Loss {
            cause: LossCause::Raid,
            units,
        };
        if replacement {
            self.s
                .carriage_assignments
                .get_mut(&id)
                .expect("replacement carriage assignment")
                .replacement_losses
                .push(loss);
        } else {
            self.s
                .carriage_terms
                .get_mut(&id)
                .expect("original carriage terms")
                .losses
                .push(loss.clone());
            if let Some(agency) = self.s.carriage_agencies.get(&id) {
                self.s
                    .agency_terms
                    .get_mut(agency)
                    .unwrap()
                    .losses
                    .push(loss);
            }
        }
    }

    /// The row's open detailed carriages, in contract order.
    fn active_carriages(&self, row: usize) -> impl Iterator<Item = i32> + '_ {
        let of_row = self.s.row_carriages.get(&(row as i32));
        #[cfg(feature = "testing")]
        assert!(
            (self.s.carriage_progress.keys())
                .filter(|&id| self.s.carriage_assignments[id].row == row as i32)
                .eq(of_row.into_iter().flatten()),
            "stale carriages of row {row}"
        );
        of_row.into_iter().flatten().copied().filter(|id| {
            self.s.carriage_terms[id].status != SettlementStatus::Closed
                && !self.s.aggregate_carriage.contains_key(id)
        })
    }

    pub(super) fn has_executable_carriage(&self, row: usize) -> bool {
        self.active_carriages(row).next().is_some()
    }

    fn carriage_ids(&self, row: usize) -> Vec<i32> {
        self.active_carriages(row).collect()
    }

    /// Stable dispatch associations for shared route costs and own-group premium funding.
    pub(super) fn carriage_links(&self, row: usize) -> Vec<(i32, i32)> {
        self.carriage_ids(row)
            .into_iter()
            .filter_map(|id| self.carriage_link(id))
            .collect()
    }

    fn carriage_link(&self, id: i32) -> Option<(i32, i32)> {
        crate::agents::intermediation::carriage::dispatch_evidence(id, self.progress(id))
    }

    pub(super) fn count_carriage_travel_delay(&mut self, row: usize) {
        if self.s.destination[row] < 0 {
            return;
        }
        for id in self.carriage_ids(row) {
            if self.carrier_fault_in_transit(id) {
                self.count_carrier_fault(id);
            }
            self.observe_deadline(id);
        }
    }

    fn carrier_fault_in_transit(&self, id: i32) -> bool {
        let terms = &self.s.carriage_terms[&id];
        let progress = self.progress(id);
        if self.r.turn <= terms.deadline_turn {
            return false;
        }
        if progress.departed && self.original_held(id) > 0 {
            return true;
        }
        if let Some(replacement) = &terms.replacement {
            return replacement.cause != LossCause::Raid && self.replacement_held(id) > 0;
        }
        progress.replacement_source.is_some() && self.required_fault_replacement(id) > 0
    }

    pub(super) fn count_carrier_fault(&mut self, id: i32) {
        if self.own_leg(id) {
            return;
        }
        let progress = self.s.carriage_progress.get_mut(&id).unwrap();
        if progress.last_step == Some(self.r.turn) {
            return;
        }
        progress.last_step = Some(self.r.turn);
        progress.fault_weeks += 1;
    }

    pub(super) fn observe_deadline(&mut self, id: i32) {
        let assignment = &self.s.carriage_assignments[&id];
        let terms = &self.s.carriage_terms[&id];
        if self.r.turn < terms.deadline_turn
            || assignment.deadline_value.is_some()
            || self.own_leg(id)
        {
            return;
        }
        let cell = self.find_nearest_cell(assignment.destination, assignment.good);
        let price = self
            .p
            .price
            .get(u(cell))
            .copied()
            .unwrap_or(self.p.good_usual_price[u(assignment.good)]);
        let currency = self.p.continent[u(assignment.destination)];
        let claim_currency = self.carriage_damages_currency(id);
        let value = DeadlineValue {
            unit_price: i64::from(price.max(0)),
            currency,
            to_principal_raw: self.rate(currency, claim_currency).raw(),
        };
        self.s
            .carriage_assignments
            .get_mut(&id)
            .unwrap()
            .deadline_value = Some(value);
    }

    pub(super) fn step_carriage(&mut self, row: usize, may_depart: bool) {
        if self.s.destination[row] >= 0 {
            return;
        }
        self.collect_rows(row);
        let node = self.s.node[row];
        let ids = self.carriage_ids(row);
        for &id in &ids {
            self.observe_deadline(id);
            if self.returning_agency(id) || self.s.carriage_assignments[&id].destination == node {
                let accepted = self.accept_freight_at(id, node);
                self.settle_carriage_week(id, accepted);
            }
        }
        // The next reached node remains the return location while its intake is full.
        if !may_depart
            || ids
                .iter()
                .any(|&id| self.returning_agency(id) && self.original_held(id) > 0)
        {
            return;
        }
        if let Some(target) = self.carriage_hop_target(row, node) {
            self.carriage_hop(row, node, target);
        }
    }

    /// R-46/R-53: a row booked to a supply contract takes no other job; after delivering, it
    /// returns empty to the source for the next dispatch.
    pub(super) fn step_booked(&mut self, row: usize, source: i32, free: bool) {
        if free && self.s.destination[row] < 0 {
            self.advance_booked_return(row, source);
        }
        self.pay_upkeep(row);
    }

    fn advance_booked_return(&mut self, row: usize, source: i32) {
        let node = self.s.node[row];
        if node != source {
            // An empty vehicle has nothing to save by a slower way.
            let roads = self.p.roads;
            if let Some(route) = roads.hop_under_way(self.p.routes, node, source, 0) {
                self.depart(row, node, route);
            }
            return;
        }
        let Some(&id) = self.s.company_returns.get(&row) else {
            return;
        };
        // The closed leg's last pass records the empty return's arrival, so a later
        // ordinary job cannot restart the return.
        if self.s.carriage_terms[&id]
            .closed_turn
            .is_some_and(|closed| self.r.turn > closed)
        {
            self.s.carriage_progress.get_mut(&id).unwrap().last_step = Some(self.r.turn);
        }
    }

    /// The weeks to the first deadline of the loads on board; none without a load, which sends the
    /// row the fastest way.
    fn weeks_for_load(&self, ids: &[i32]) -> i32 {
        let deadline = |&id: &i32| {
            let terms = &self.s.carriage_terms[&id];
            if self.replacement_held(id) > 0 {
                Some(terms.replacement_deadline_turn)
            } else {
                (self.original_held(id) > 0).then_some(terms.deadline_turn)
            }
        };
        let first = ids.iter().filter_map(deadline).min();
        first.map_or(0, |turn| turn - self.r.turn)
    }

    fn carriage_hop(&mut self, row: usize, node: i32, target: i32) {
        let ids = self.carriage_ids(row);
        let left = self.weeks_for_load(&ids);
        let roads = self.p.roads;
        let Some(route) = roads.hop_under_way(self.p.routes, node, target, left) else {
            return;
        };
        let mut blocked = false;
        for &id in &ids {
            let assignment = &self.s.carriage_assignments[&id];
            let progress = &self.s.carriage_progress[&id];
            let awaiting_dispatch = !progress.departed
                || self.replacement_held(id) > 0 && !progress.replacement_departed;
            if !awaiting_dispatch
                || self.carriage_licence(row, node, assignment.destination, assignment.good)
            {
                continue;
            }
            blocked = true;
            if self.r.turn > self.s.carriage_terms[&id].deadline_turn {
                self.count_carrier_fault(id);
            }
        }
        if blocked {
            return;
        }
        for id in ids {
            let replacement = self.replacement_held(id) > 0;
            let progress = self.s.carriage_progress.get_mut(&id).unwrap();
            progress.departed = true;
            progress.replacement_departed |= replacement;
        }
        self.depart(row, node, route);
    }

    pub(super) fn carriage_licence(&self, row: usize, from: i32, to: i32, good: i32) -> bool {
        !(self.needs_license(from, good) || self.needs_license(to, good))
            || self.holds_trade_license(row, self.r.license_stream, self.r.licensed_permille)
    }

    pub(super) fn progress(&self, id: i32) -> &CarriageProgress {
        &self.s.carriage_progress[&id]
    }
}
