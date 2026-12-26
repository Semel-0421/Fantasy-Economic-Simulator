//! The shelf cells of each merchant and company, so reading one owner's lots skips all others.
use super::{LotBook, LotFill, StoredLot};
use crate::stats::Account;
use std::collections::{BTreeMap, BTreeSet};

/// Exactly the cells where each owner holds a lot; derived, not saved.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct TraderShelves {
    pub(super) cells: BTreeMap<Account, BTreeSet<usize>>,
}

impl TraderShelves {
    pub(super) fn add(&mut self, owner: Account, cell: usize) {
        if Self::keeps(owner) {
            self.cells.entry(owner).or_default().insert(cell);
        }
    }

    fn drop(&mut self, owner: Account, cell: usize) {
        if let Some(cells) = self.cells.get_mut(&owner) {
            cells.remove(&cell);
            if cells.is_empty() {
                self.cells.remove(&owner);
            }
        }
    }

    /// `None` for an owner whose shelves are not kept.
    pub(super) fn of(&self, owner: Account) -> Option<&BTreeSet<usize>> {
        static NO_CELLS: BTreeSet<usize> = BTreeSet::new();
        Self::keeps(owner).then(|| self.cells.get(&owner).unwrap_or(&NO_CELLS))
    }

    fn keeps(owner: Account) -> bool {
        matches!(owner, Account::Merchant(_) | Account::Group(_))
    }
}

impl LotBook {
    /// After the lots of `fills` lost units in `cell`.
    pub(super) fn drop_sold_out(&mut self, cell: usize, fills: &[LotFill]) {
        for fill in fills {
            let left = || self.lot(cell, fill.sequence).is_some();
            if TraderShelves::keeps(fill.owner) && !left() && !self.holds_lot(cell, fill.owner) {
                self.traders.drop(fill.owner, cell);
            }
        }
    }

    /// After lots of `from` in `cell` took the title of `to`.
    pub(super) fn retitled(&mut self, cell: usize, from: Account, to: Account) {
        self.traders.add(to, cell);
        if !self.holds_lot(cell, from) {
            self.traders.drop(from, cell);
        }
    }

    pub(super) fn derived_traders(&self) -> TraderShelves {
        let mut traders = TraderShelves::default();
        for (&cell, lots) in &self.cells {
            lots.entries
                .iter()
                .for_each(|lot| traders.add(lot.owner, cell));
        }
        traders
    }

    fn holds_lot(&self, cell: usize, owner: Account) -> bool {
        let owns = |lot: &StoredLot| lot.owner == owner;
        self.cells
            .get(&cell)
            .is_some_and(|lots| lots.entries.iter().any(owns))
    }
}
