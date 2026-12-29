//! The ledger's typed undo of one closing settlement.
use super::allotment::AllotmentLedger;
use super::{
    CompanyTaxLedger, PendingTaxFxFee, PendingTaxQuarter, RetiringAccruals, TaxAccrual,
    TaxPeriodKey, TaxQuarterKey, TaxQuarterPayments,
};
use std::collections::BTreeMap;
use std::mem::size_of;

/// The parts of the ledger a closing settlement writes, as they were when it began. The accrual
/// list is not copied: it keeps what the settlement retires, and the record of retirements a
/// closing defers is copied with the rest. A settlement leaves the rates, the periods, the vehicle
/// books, the collected parts and the settled week alone.
#[derive(Clone)]
pub(crate) struct LedgerUndo {
    quarter_payments: BTreeMap<TaxQuarterKey, TaxQuarterPayments>,
    pending_fx_fees: Vec<PendingTaxFxFee>,
    pending_quarter: Option<PendingTaxQuarter>,
    allotment: AllotmentLedger,
    retiring: RetiringAccruals,
}

impl LedgerUndo {
    pub(crate) fn begin(ledger: &mut CompanyTaxLedger) -> Self {
        ledger.accruals.mark();
        Self {
            quarter_payments: ledger.quarter_payments.clone(),
            pending_fx_fees: ledger.pending_fx_fees.clone(),
            pending_quarter: ledger.pending_quarter.clone(),
            allotment: ledger.allotment.clone(),
            retiring: ledger.retiring().clone(),
        }
    }

    pub(crate) fn undo(&self, ledger: &mut CompanyTaxLedger) {
        ledger.accruals.undo();
        ledger.quarter_payments.clone_from(&self.quarter_payments);
        ledger.pending_fx_fees.clone_from(&self.pending_fx_fees);
        ledger.pending_quarter.clone_from(&self.pending_quarter);
        ledger.allotment.clone_from(&self.allotment);
        ledger.set_retiring(self.retiring.clone());
    }

    /// Ends the undo and keeps the ledger as it is.
    pub(crate) fn release(ledger: &mut CompanyTaxLedger) {
        ledger.accruals.release();
    }

    /// Bytes held for the undo, counting the retired accruals the ledger keeps for it.
    pub(crate) fn bytes(&self, ledger: &CompanyTaxLedger) -> usize {
        let pending = self.pending_quarter.as_ref();
        ledger.accruals.held() * size_of::<TaxAccrual>()
            + self.quarter_payments.len() * size_of::<(TaxQuarterKey, TaxQuarterPayments)>()
            + self.pending_fx_fees.len() * size_of::<PendingTaxFxFee>()
            + pending.map_or(0, |quarter| quarter.profits.len()) * size_of::<(TaxPeriodKey, i128)>()
            + self.allotment.bytes()
            + self.retiring.bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::intermediation::tax::allotment::AllotmentPeriod;
    use crate::stats::Account;

    #[test]
    fn the_undo_puts_back_the_parts_kept_outside_the_accrual_list() {
        let period = TaxPeriodKey {
            taxpayer: Account::Group(1),
            start_turn: 13,
        };
        let key = TaxQuarterKey { quarter: 1, period };
        let mut ledger = CompanyTaxLedger::default();
        ledger.quarter_payments.entry(key).or_default();
        ledger.pending_quarter = Some(PendingTaxQuarter {
            closing_week: 25,
            profits: BTreeMap::from([(period, 7)]),
        });
        *ledger.hold_cash_mut(4) = 9;
        let start = ledger.clone();
        let undo = LedgerUndo::begin(&mut ledger);

        ledger.quarter_payments.get_mut(&key).unwrap().assessment = Some(1);
        ledger.pending_quarter = None;
        ledger.pending_fx_fees.push(PendingTaxFxFee {
            payer: period.taxpayer,
            week: 26,
            currency: 0,
            amount: 2,
            reference_rates: vec![1],
        });
        *ledger.hold_cash_mut(4) = 0;
        let headquarters = AllotmentPeriod {
            headquarters: 0,
            state_permille: 500,
        };
        ledger.allotment.periods.insert(period, headquarters);
        assert!(ledger != start);
        assert!(undo.bytes(&ledger) > 0);
        undo.undo(&mut ledger);
        assert!(ledger == start);
    }
}
