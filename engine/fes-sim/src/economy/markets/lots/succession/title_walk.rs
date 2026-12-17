//! Read-only owner walks over the shelf for per-pass title indexes (merchant bankruptcies, bank
//! auctions). They read only the owner of each lot, never a `LotFill` or its custody record.
use super::MarketStore;
use crate::stats::Account;
use std::collections::{BTreeMap, BTreeSet};

/// For the owners `keep` selects, the cells holding at least one of their lots, and the sequence
/// every later lot starts from.
pub(crate) type OwnerCellIndex = (u64, BTreeMap<Account, BTreeSet<usize>>);

impl MarketStore {
    /// The owner of every lot in `titled_lots` order.
    pub(crate) fn lot_owners(&self) -> impl Iterator<Item = Account> + '_ {
        self.lots
            .cells
            .values()
            .flat_map(|lots| lots.entries.iter().map(|lot| lot.owner))
    }

    /// One walk of the shelf: the cells of each owner `keep` selects. Together with
    /// `holds_title_since` it answers `has_title` while lots are only added (each with the next
    /// sequence, at the end of its cell), removed or changed in units; an owner given lots in
    /// place (`transfer_lot_title`) or a rewind past the walk needs a new walk.
    pub(crate) fn owner_cell_index(&self, keep: impl Fn(Account) -> bool) -> OwnerCellIndex {
        let mut cells = BTreeMap::<Account, BTreeSet<usize>>::new();
        for (&cell, lots) in &self.lots.cells {
            let mut last = None;
            for lot in &lots.entries {
                if last != Some(lot.owner) {
                    last = Some(lot.owner);
                    if keep(lot.owner) {
                        cells.entry(lot.owner).or_default().insert(cell);
                    }
                }
            }
        }
        (self.lots.next_sequence, cells)
    }

    /// `has_title(owner)` from the cells `owner` held lots in at `cutoff` plus the lots added
    /// since. `None` when the book is older than the index. Returns the lots read as well.
    pub(crate) fn holds_title_since(
        &self,
        owner: Account,
        cells: Option<&BTreeSet<usize>>,
        cutoff: u64,
    ) -> Option<(bool, u64)> {
        let book = &self.lots;
        if book.next_sequence < cutoff {
            return None;
        }
        let mut read = 0;
        for cell in cells.into_iter().flatten() {
            if let Some(lots) = book.cells.get(cell) {
                read += lots.entries.len() as u64;
                if lots.entries.iter().any(|lot| lot.owner == owner) {
                    return Some((true, read));
                }
            }
        }
        if book.next_sequence == cutoff {
            return Some((false, read));
        }
        for lots in book.cells.values() {
            for lot in lots.entries.iter().rev() {
                if lot.sequence < cutoff {
                    break;
                }
                read += 1;
                if lot.owner == owner {
                    return Some((true, read));
                }
            }
        }
        Some((false, read))
    }
}
