//! A read-only owner walk over the shelf: it reads only the owner of each lot, never a `LotFill`
//! or its custody record.
use super::MarketStore;
use crate::stats::Account;

impl MarketStore {
    /// The owner of every lot in `titled_lots` order.
    pub(crate) fn lot_owners(&self) -> impl Iterator<Item = Account> + '_ {
        self.lots
            .cells
            .values()
            .flat_map(|lots| lots.entries.iter().map(|lot| lot.owner))
    }
}
