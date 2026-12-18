//! Accruals of companies closed in a quarter opening's exits, retired from the ledger in one
//! pass instead of one pass over the whole list per closing.
//!
//! A closing records its taxpayer, closing week and the list length. The entries it would have
//! removed stay in place but leave every reading of the ledger: the saved bytes, equality and
//! the period checks. `retire_deferred` removes them at once before the list is read by position
//! again. The record is transient ledger state, so a typed undo restores it and a section reload,
//! which reads the saved bytes, starts with none.
use super::{CompanyTaxLedger, TaxAccrual};
use crate::stats::Account;
use std::collections::BTreeMap;

/// Closing week and ledger length when each closed taxpayer's accruals were retired.
#[derive(Clone, Debug, Default)]
pub(crate) struct RetiringAccruals(BTreeMap<Account, (i32, usize)>);

impl RetiringAccruals {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether the entry at `index` was retired by a closing. Entries booked after the closing
    /// stay, as the closing's own removal would have kept them.
    pub(super) fn retires(&self, index: usize, entry: &TaxAccrual) -> bool {
        self.0
            .get(&entry.period.taxpayer)
            .is_some_and(|&(week, length)| index < length && entry.week <= week)
    }

    pub(crate) fn bytes(&self) -> usize {
        self.0.len() * std::mem::size_of::<(Account, (i32, usize))>()
    }
}

/// The entries of `accruals` that no closing retired, in list order.
pub(super) fn kept<'a>(
    accruals: &'a [TaxAccrual],
    retiring: &'a RetiringAccruals,
) -> impl Iterator<Item = &'a TaxAccrual> + 'a {
    let all = retiring.is_empty();
    accruals
        .iter()
        .enumerate()
        .filter(move |&(index, entry)| all || !retiring.retires(index, entry))
        .map(|(_, entry)| entry)
}

impl CompanyTaxLedger {
    /// The accruals as every reader sees them.
    pub(super) fn kept_accruals(&self) -> impl Iterator<Item = &TaxAccrual> + '_ {
        kept(&self.accruals, &self.retiring)
    }

    /// Whether closings left accruals for `retire_deferred`.
    pub(crate) fn has_deferred_retirement(&self) -> bool {
        !self.retiring.is_empty()
    }

    /// Retire `taxpayer`'s accruals through `week` as `retain_accruals` would, without moving
    /// the list.
    pub(crate) fn defer_retirement(&mut self, taxpayer: Account, week: i32) {
        if self.retiring.0.contains_key(&taxpayer) {
            self.retire_deferred();
        }
        #[cfg(feature = "testing")]
        let before = self.retiring.clone();
        let length = self.accruals.len();
        self.retiring.0.insert(taxpayer, (week, length));
        #[cfg(feature = "testing")]
        for (index, entry) in self.accruals.iter().enumerate() {
            let hidden = before.retires(index, entry);
            let removed = entry.period.taxpayer == taxpayer && entry.week <= week;
            assert_eq!(
                self.retiring.retires(index, entry),
                hidden || removed,
                "a deferred retirement must hide what the immediate removal removes"
            );
        }
    }

    /// Removes every deferred entry in one pass over the list.
    pub(crate) fn retire_deferred(&mut self) {
        if self.retiring.is_empty() {
            return;
        }
        #[cfg(feature = "testing")]
        let expected: Vec<TaxAccrual> = self.kept_accruals().cloned().collect();
        let retiring = std::mem::take(&mut self.retiring);
        let mut index = 0;
        self.accruals.retain(|entry| {
            let at = index;
            index += 1;
            !retiring.retires(at, entry)
        });
        #[cfg(feature = "testing")]
        assert!(
            *self.accruals == expected[..],
            "one retirement pass must leave the entries the closings kept"
        );
    }

    pub(super) fn retiring(&self) -> &RetiringAccruals {
        &self.retiring
    }

    pub(super) fn set_retiring(&mut self, retiring: RetiringAccruals) {
        self.retiring = retiring;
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

    #[test]
    fn deferred_retirement_matches_one_removal_per_closing() {
        let mut deferred = CompanyTaxLedger::default();
        let opening = [(0, 12), (1, 12), (2, 12), (0, 13), (1, 11), (0, 12)];
        for (coins, (group, week)) in (1..).zip(opening) {
            deferred.accruals.push(entry(group, week, coins));
        }
        let mut single = deferred.clone();
        let close = |deferred: &mut CompanyTaxLedger, single: &mut CompanyTaxLedger, group| {
            let taxpayer = Account::Group(group);
            deferred.defer_retirement(taxpayer, 12);
            single.retain_accruals(|entry| entry.period.taxpayer != taxpayer || entry.week > 12);
            assert_eq!(*deferred, *single);
        };
        close(&mut deferred, &mut single, 0);
        for late in [entry(0, 12, 7), entry(1, 12, 8)] {
            deferred.accruals.push(late.clone());
            single.accruals.push(late);
        }
        close(&mut deferred, &mut single, 1);
        close(&mut deferred, &mut single, 0);
        assert!(deferred.has_deferred_retirement());
        deferred.retire_deferred();
        assert!(!deferred.has_deferred_retirement());
        assert_eq!(*deferred.accruals, *single.accruals);
    }
}
