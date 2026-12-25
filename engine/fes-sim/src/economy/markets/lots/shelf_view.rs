//! The market as the player's sales see it (V44 Plan A, U1): as if every open purchase of this
//! week's input window were cancelled. Buying stock and every NPC query read the live lots.
use super::{HeldLien, LotBook, LotFill};
use crate::agents::receipts::ReceiptBook;
use crate::economy::MarketStore;
use crate::stats::Account;
use crate::world::WorldState;
use std::collections::BTreeMap;

pub(crate) struct ShelfView<'a> {
    markets: &'a MarketStore,
    /// Only the cells open purchases took stock from, with that stock put back.
    changed: Option<LotBook>,
}

impl<'a> ShelfView<'a> {
    pub(crate) fn live(markets: &'a MarketStore) -> Self {
        Self {
            markets,
            changed: None,
        }
    }

    /// The live market outside the input window, where no receipt is open.
    pub(crate) fn after_cancel(world: &'a WorldState) -> Self {
        let markets = world.get::<MarketStore>();
        let liens: Vec<HeldLien> = world
            .try_get::<ReceiptBook>()
            .into_iter()
            .flat_map(ReceiptBook::held_liens)
            .collect();
        let bought: Vec<(usize, LotFill)> = world
            .try_get::<ReceiptBook>()
            .into_iter()
            .flat_map(ReceiptBook::open)
            .flat_map(|receipt| &receipt.fills)
            .filter_map(|fill| fill.source.map(|lot| (fill.cell, lot)))
            .collect();
        Self {
            markets,
            changed: (!bought.is_empty()).then(|| {
                let returned = markets.lots.with_returned(&bought, &liens);
                returned.expect("held lots fit back on their shelf")
            }),
        }
    }

    fn lots(&self, cell: usize) -> &LotBook {
        self.changed
            .as_ref()
            .filter(|book| book.cells.contains_key(&cell))
            .unwrap_or(&self.markets.lots)
    }

    pub(crate) fn owned_by(&self, cell: usize, owner: Account) -> i32 {
        self.lots(cell).owned_by(cell, owner)
    }

    /// `MarketStore::quote_owned_where` on this view.
    pub(crate) fn quote_owned_where(
        &self,
        cell: usize,
        buyer: Account,
        units: i32,
        eligible: impl Fn(Account) -> bool,
    ) -> Vec<LotFill> {
        self.lots(cell).quote_where(cell, buyer, units, eligible)
    }

    pub(crate) fn consign_room(&self, cell: usize) -> i32 {
        if cell < self.markets.cell_count() {
            self.lots(cell).consign_room(cell)
        } else {
            0
        }
    }
}

/// Shelf room for the player's goods: a purchase never raises it, so a cancel always fits back.
pub(crate) fn player_consign_room(world: &WorldState, cell: usize) -> i32 {
    ShelfView::after_cancel(world).consign_room(cell)
}

impl LotBook {
    /// The cells of `bought` with those units back in their lots, without the units the player
    /// consigned from the same purchases (a purchase can only be consigned in its own cell).
    fn with_returned(&self, bought: &[(usize, LotFill)], liens: &[HeldLien]) -> Option<Self> {
        let mut book = Self {
            pending_intake: self.pending_intake.clone(),
            foreign_sales: self.foreign_sales.clone(),
            next_sequence: self.next_sequence,
            pledges: self.pledges.clone(),
            pledges_by_cell: self.pledges_by_cell.clone(),
            reservations: self.reservations.clone(),
            ..Self::default()
        };
        for &(cell, lot) in bought {
            if !book.cells.contains_key(&cell) {
                self.copy_untagged(cell, &mut book);
            }
            book.restore(cell, lot)?;
        }
        book.repledge(liens)?;
        Some(book)
    }

    /// Whether the open purchases of a loaded save fit back: each lot at its own place, in one
    /// cell only and clear of the player's own consignments.
    pub(super) fn can_restore(&self, bought: &[(usize, LotFill)], liens: &[HeldLien]) -> bool {
        let mut cells: BTreeMap<u64, usize> = self
            .cells
            .iter()
            .flat_map(|(&cell, lots)| lots.entries.iter().map(move |lot| (lot.sequence, cell)))
            .collect();
        let single = |&(cell, lot): &(usize, LotFill)| {
            !self.receipts.contains_key(&lot.sequence)
                && *cells.entry(lot.sequence).or_insert(cell) == cell
        };
        bought.is_empty()
            || bought.iter().all(single) && self.with_returned(bought, liens).is_some()
    }

    fn copy_untagged(&self, cell: usize, into: &mut Self) {
        let mut lots = self.cells.get(&cell).cloned().unwrap_or_default();
        lots.entries
            .retain(|lot| !self.receipts.contains_key(&lot.sequence));
        lots.units = lots.entries.iter().map(|lot| lot.units).sum();
        for lot in &lots.entries {
            into.traders.add(lot.owner, cell);
        }
        into.cells.insert(cell, lots);
        if let Some(custody) = self.custody.get(&cell) {
            into.custody.insert(cell, custody.clone());
        }
    }
}
