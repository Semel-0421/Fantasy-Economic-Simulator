//! Detailed contracted carriage. The ordinary merchant path remains available after handover.
use super::job::{u, DetailedJob};
use crate::agents::intermediation::{CarriageProgress, DeadlineValue, LossCause, SettlementStatus};

mod intake;
mod payments;
mod replacement;
mod settle;

impl DetailedJob<'_> {
    fn active_carriage(&self, id: i32, row: usize) -> bool {
        self.s.carriage_assignments[&id].row == row as i32
            && self.s.carriage_terms[&id].status != SettlementStatus::Closed
            && !self.s.aggregate_carriage.contains_key(&id)
    }

    pub(super) fn has_executable_carriage(&self, row: usize) -> bool {
        self.s
            .carriage_progress
            .keys()
            .any(|&id| self.active_carriage(id, row))
    }

    fn carriage_ids(&self, row: usize) -> Vec<i32> {
        self.s
            .carriage_progress
            .keys()
            .copied()
            .filter(|&id| self.active_carriage(id, row))
            .collect()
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
        let progress = self.s.carriage_progress.get_mut(&id).unwrap();
        if progress.last_step == Some(self.r.turn) {
            return;
        }
        progress.last_step = Some(self.r.turn);
        progress.fault_weeks += 1;
    }

    pub(super) fn observe_deadline(&mut self, id: i32) {
        let terms = &self.s.carriage_terms[&id];
        let assignment = &self.s.carriage_assignments[&id];
        if self.r.turn < terms.deadline_turn || assignment.deadline_value.is_some() {
            return;
        }
        let cell = self.find_nearest_cell(assignment.destination, assignment.good);
        let price = self
            .p
            .price
            .get(u(cell))
            .copied()
            .unwrap_or(self.p.good_base_price[u(assignment.good)]);
        let currency = self.p.continent[u(assignment.destination)];
        let value = DeadlineValue {
            unit_price: i64::from(price.max(0)),
            currency,
            to_principal_raw: self.rate(currency, terms.currency).raw(),
        };
        self.s
            .carriage_assignments
            .get_mut(&id)
            .unwrap()
            .deadline_value = Some(value);
    }

    pub(super) fn step_carriage(&mut self, row: usize) {
        if self.s.destination[row] >= 0 {
            return;
        }
        self.collect_rows(row);
        let node = self.s.node[row];
        let ids = self.carriage_ids(row);
        for &id in &ids {
            self.observe_deadline(id);
            if self.s.carriage_assignments[&id].destination == node {
                let accepted = self.accept_freight(id);
                self.settle_carriage_week(id, accepted);
            }
        }
        if let Some(target) = self.carriage_hop_target(row, node) {
            self.carriage_hop(row, node, target);
        }
    }

    fn carriage_hop(&mut self, row: usize, node: i32, target: i32) {
        let Some(route) = self.p.roads.next_hop(self.p.routes, node, target) else {
            return;
        };
        let ids = self.carriage_ids(row);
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
