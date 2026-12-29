//! Removes the evidence of settled quarters that nothing can read any more.
use super::{CompanyTaxLedger, TaxPeriodKey};
use crate::clock::WEEKS_PER_QUARTER;
use std::collections::BTreeSet;

impl CompanyTaxLedger {
    /// Drops every assessed quarter, then the periods that ended by `week` and that no accrual,
    /// open quarter or unpaid claim names. No later turn asks for a period ended by then.
    pub(super) fn prune_settled(&mut self, week: i32) {
        self.quarter_payments
            .retain(|_, payments| payments.assessment.is_none());
        self.parts
            .retain(|key, _| key.quarter >= week / WEEKS_PER_QUARTER);
        let mut ended: BTreeSet<TaxPeriodKey> = self
            .periods
            .iter()
            .filter(|(_, period)| period.end_turn.is_some_and(|end| end <= week))
            .map(|(&key, _)| key)
            .collect();
        if ended.is_empty() {
            return;
        }
        let pending = self.pending_quarter.iter().flat_map(|q| q.profits.keys());
        let named = self
            .kept_accruals()
            .map(|entry| entry.period)
            .chain(self.quarter_payments.keys().map(|key| key.period))
            .chain(pending.copied())
            .chain(self.allotment.claimed_periods());
        for key in named {
            ended.remove(&key);
        }
        for key in ended {
            self.periods.remove(&key);
            self.allotment.periods.remove(&key);
        }
    }
}
