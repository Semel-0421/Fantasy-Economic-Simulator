//! Accruals of settled quarters, retired from the ledger in one pass over it.
use super::CompanyTaxLedger;
#[cfg(feature = "testing")]
use super::TaxAccrual;
use crate::agents::ContractTable;
use crate::stats::Account;
use crate::world::WorldState;
use std::collections::BTreeMap;

/// Taxpayers settled in one run of quarter settlements whose accruals through the closing
/// week still sit in the ledger. Retiring them together leaves the ledger as if each
/// settlement had removed its own: entries booked after a taxpayer settled stay.
///
/// Nothing may read the ledger's accruals between the first settlement and `retire_from`.
#[derive(Default)]
pub(crate) struct SettledAccruals {
    /// Closing week and ledger length when each taxpayer settled.
    settled: BTreeMap<Account, (i32, usize)>,
    #[cfg(feature = "testing")]
    reference: Reference,
}

impl SettledAccruals {
    pub(super) fn settle(&mut self, ledger: &mut CompanyTaxLedger, taxpayer: Account, week: i32) {
        // Positions count from the list with the closings' deferred entries gone.
        ledger.retire_deferred();
        if self.settled.contains_key(&taxpayer) {
            self.retire(ledger);
        }
        #[cfg(feature = "testing")]
        self.reference.settle(&ledger.accruals, taxpayer, week);
        self.settled.insert(taxpayer, (week, ledger.accruals.len()));
    }

    /// Remove the settled taxpayers' accruals from the world's ledger.
    pub(crate) fn retire_from(mut self, world: &mut WorldState) {
        if !self.settled.is_empty() {
            self.retire(&mut world.get_mut::<ContractTable>().company_tax);
        }
    }

    fn retire(&mut self, ledger: &mut CompanyTaxLedger) {
        // No closing runs among the settlements; were one to, its entries leave in this pass.
        #[cfg(feature = "testing")]
        assert!(!ledger.has_deferred_retirement());
        #[cfg(feature = "testing")]
        self.reference.follow(&ledger.accruals);
        let settled = std::mem::take(&mut self.settled);
        let retiring = std::mem::take(&mut ledger.retiring);
        let mut position = 0;
        ledger.accruals.retain(|entry| {
            let index = position;
            position += 1;
            !settled
                .get(&entry.period.taxpayer)
                .is_some_and(|&(week, length)| index < length && entry.week <= week)
                && !retiring.retires(index, entry)
        });
        #[cfg(feature = "testing")]
        std::mem::take(&mut self.reference).check(&ledger.accruals);
    }
}

/// The ledger as the settlements leave it when each removes its own accruals at once.
#[cfg(feature = "testing")]
#[derive(Default)]
struct Reference {
    kept: Vec<TaxAccrual>,
    followed: usize,
}

#[cfg(feature = "testing")]
impl Reference {
    /// Copy what the ledger gained since the last look. It only grows while settlements wait.
    fn follow(&mut self, ledger: &[TaxAccrual]) {
        self.kept.extend_from_slice(&ledger[self.followed..]);
        self.followed = ledger.len();
    }

    fn settle(&mut self, ledger: &[TaxAccrual], taxpayer: Account, week: i32) {
        self.follow(ledger);
        self.kept
            .retain(|entry| entry.period.taxpayer != taxpayer || entry.week > week);
    }

    fn check(self, ledger: &[TaxAccrual]) {
        assert!(
            self.kept == ledger,
            "batched accrual retirement differs from per-taxpayer retirement"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::{TaxAmount, TaxEntryKind, TaxPeriodKey};
    use super::*;

    fn entry(group: i32, week: i32, coins: i64) -> TaxAccrual {
        let taxpayer = Account::Group(group);
        TaxAccrual {
            actor: taxpayer,
            week,
            period: TaxPeriodKey {
                taxpayer,
                start_turn: 0,
            },
            currency: 0,
            to_jurisdiction_raw: fes_core::Fx::ONE_RAW,
            kind: TaxEntryKind::Fee,
            amount: TaxAmount::from_coins(coins),
            links: Vec::new(),
        }
    }

    fn coins(ledger: &CompanyTaxLedger) -> Vec<i64> {
        let unit = TaxAmount::from_coins(1).raw();
        let coins = |entry: &TaxAccrual| (entry.amount.raw() / unit) as i64;
        ledger.accruals.iter().map(coins).collect()
    }

    #[test]
    fn batched_retirement_matches_one_removal_per_settlement() {
        let mut batched = CompanyTaxLedger::default();
        let opening = [(0, 12), (1, 12), (2, 12), (0, 13), (1, 11), (0, 12)];
        for (coins, (group, week)) in (1..).zip(opening) {
            batched.accruals.push(entry(group, week, coins));
        }
        let mut single = batched.clone();
        let mut settled = SettledAccruals::default();
        let mut settle = |batched: &mut CompanyTaxLedger, single: &mut CompanyTaxLedger, group| {
            let taxpayer = Account::Group(group);
            settled.settle(batched, taxpayer, 12);
            single.retain_accruals(|entry| entry.period.taxpayer != taxpayer || entry.week > 12);
        };

        settle(&mut batched, &mut single, 0);
        // Booked after group 0 settled: kept whatever its week, as the single removal keeps it.
        for late in [entry(0, 12, 7), entry(1, 12, 8), entry(1, 13, 9)] {
            batched.accruals.push(late.clone());
            single.accruals.push(late);
        }
        settle(&mut batched, &mut single, 1);
        assert_eq!(coins(&batched), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
        // A taxpayer settling again first retires what waits.
        settle(&mut batched, &mut single, 0);
        assert_eq!(coins(&batched), [3, 4, 7, 9]);
        settled.retire(&mut batched);
        assert_eq!(coins(&batched), [3, 4, 9]);
        assert_eq!(batched, single);
    }
}
