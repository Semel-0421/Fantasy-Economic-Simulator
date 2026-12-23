//! Shelf owners indexed for one quarter opening, so a company closing reads only its owners'
//! cells and refreshes sale currencies only where the shelf changed since the last refresh.
use super::super::LotBook;
use super::{MarketStore, OwnerCurrencies, KINDS};
use crate::context::{Services, SimContext};
use crate::probe::Counter;
use crate::stats::Account;
use crate::world::NodeTable;
use std::collections::{BTreeMap, BTreeSet};

/// Lives in the services while a quarter opens. Every full refresh replaces `refreshed`, and one
/// after a rewind drops `index`, since a rewind can bring back lots the index never saw.
#[derive(Default)]
pub(super) struct ShelfOwners {
    index: Option<OwnerCells>,
    refreshed: Option<Refreshed>,
}

/// A superset of each indexed owner's cells: every cell it held a lot in at `cutoff`, plus the cells
/// it was given since. Later lots have sequences from `cutoff` on and sit at the end of their cells,
/// so the indexed cells plus the lots read back to `cutoff` answer `has_title` while lots are only
/// added, removed or changed in units; a title moved in place (`transfer_lot_title`) or a rewind
/// past the walk needs a new walk.
pub(crate) struct OwnerCells {
    cutoff: u64,
    cells: BTreeMap<Account, BTreeSet<usize>>,
}

/// The shelf when `foreign_sales` last matched the full refresh.
pub(super) struct Refreshed {
    /// Lot count and last sequence per cell: a cell keeps both only while its lots stay the same.
    cells: Vec<(usize, (usize, u64))>,
    currencies: Currencies,
}

/// Each owner's currency by kind and id.
struct Currencies([Vec<Option<i32>>; 4]);

impl ShelfOwners {
    pub(super) fn refreshed(ctx: &SimContext, owners: &OwnerCurrencies) -> Option<Refreshed> {
        ctx.services.try_get::<Self>()?;
        Some(Refreshed::of(&ctx.world.get::<MarketStore>().lots, owners))
    }

    pub(super) fn record_refresh(
        ctx: &mut SimContext,
        refreshed: Option<Refreshed>,
        keep_index: bool,
    ) {
        if let Some(shelf) = ctx.services.try_get_mut::<Self>() {
            shelf.refreshed = refreshed;
            if !keep_index {
                shelf.index = None;
            }
        }
    }
}

impl OwnerCells {
    /// One walk of the shelf, indexing the owners `keep` selects.
    fn build(book: &LotBook, keep: impl Fn(Account) -> bool) -> Self {
        let mut cells = BTreeMap::<_, BTreeSet<_>>::new();
        for (&cell, lots) in &book.cells {
            let runs = lots.entries.chunk_by(|a, b| a.owner == b.owner);
            let kept = runs.map(|run| run[0].owner).filter(|&owner| keep(owner));
            for owner in kept {
                cells.entry(owner).or_default().insert(cell);
            }
        }
        Self {
            cutoff: book.next_sequence,
            cells,
        }
    }

    /// `(cell, owner)` of each lot added since `cutoff`.
    fn added<'a>(&self, book: &'a LotBook) -> impl Iterator<Item = (usize, Account)> + 'a {
        let cutoff = self.cutoff;
        let cells = (book.next_sequence != cutoff).then_some(&book.cells);
        cells.into_iter().flatten().flat_map(move |(&cell, lots)| {
            let added = lots.entries.iter().rev();
            added
                .take_while(move |lot| lot.sequence >= cutoff)
                .map(move |lot| (cell, lot.owner))
        })
    }

    fn sync(&mut self, book: &LotBook) {
        let added: Vec<_> = self.added(book).collect();
        for (cell, owner) in added {
            self.cells.entry(owner).or_default().insert(cell);
        }
        self.cutoff = book.next_sequence;
    }

    /// `None` when the book is older than the index.
    fn of(&self, book: &LotBook, owner: Account) -> Option<BTreeSet<usize>> {
        if book.next_sequence < self.cutoff {
            return None;
        }
        let mut cells = self.cells.get(&owner).cloned().unwrap_or_default();
        let added = self.added(book).filter(|&(_, lot)| lot == owner);
        cells.extend(added.map(|(cell, _)| cell));
        Some(cells)
    }

    /// `MarketStore::has_title(owner)` for an indexed owner, with the lots read. `None` when the
    /// book is older than the index.
    pub(crate) fn has_title(&self, markets: &MarketStore, owner: Account) -> Option<(bool, u64)> {
        let book = &markets.lots;
        if book.next_sequence < self.cutoff {
            return None;
        }
        let mut read = 0;
        for cell in self.cells.get(&owner).into_iter().flatten() {
            let Some(lots) = book.cells.get(cell) else {
                continue;
            };
            read += lots.entries.len() as u64;
            if lots.entries.iter().any(|lot| lot.owner == owner) {
                return Some((true, read));
            }
        }
        for (_, lot) in self.added(book) {
            read += 1;
            if lot == owner {
                return Some((true, read));
            }
        }
        Some((false, read))
    }

    /// `of` for several owners at once, reading the added lots once.
    fn of_any(&self, book: &LotBook, owners: &BTreeSet<Account>) -> Option<BTreeSet<usize>> {
        if book.next_sequence < self.cutoff {
            return None;
        }
        let mut cells = BTreeSet::new();
        for owner in owners {
            cells.extend(self.cells.get(owner).into_iter().flatten());
        }
        let added = self.added(book).filter(|(_, lot)| owners.contains(lot));
        cells.extend(added.map(|(cell, _)| cell));
        Some(cells)
    }

    /// The seller keeps the cells where it still has a lot.
    fn retitle(
        &mut self,
        book: &LotBook,
        (seller, recipient): (Account, Account),
        moved: &BTreeSet<usize>,
    ) {
        if let Some(cells) = self.cells.get_mut(&seller) {
            let keeps = |lots: &super::CellLots| lots.entries.iter().any(|lot| lot.owner == seller);
            cells.retain(|cell| book.cells.get(cell).is_some_and(keeps));
        }
        self.cells.entry(recipient).or_default().extend(moved);
    }
}

impl Refreshed {
    fn of(book: &LotBook, owners: &OwnerCurrencies) -> Self {
        let cells = book.cells.iter().map(|(&cell, lots)| {
            let last = lots.entries.last().map_or(0, |lot| lot.sequence);
            (cell, (lots.entries.len(), last))
        });
        Self {
            cells: cells.collect(),
            currencies: Currencies::of(owners),
        }
    }

    /// Cells whose lots were added or removed since `self`.
    fn changed_cells(&self, now: &Self, changed: &mut BTreeSet<usize>) {
        let (mut before, mut after) = (self.cells.iter().peekable(), now.cells.iter().peekable());
        loop {
            match (before.peek().copied(), after.peek().copied()) {
                (Some(old), Some(new)) if old.0 == new.0 => {
                    changed.extend((old.1 != new.1).then_some(old.0));
                    before.next();
                    after.next();
                }
                (Some(old), new) if new.is_none_or(|new| old.0 < new.0) => {
                    changed.insert(old.0);
                    before.next();
                }
                (_, Some(new)) => {
                    changed.insert(new.0);
                    after.next();
                }
                _ => break,
            }
        }
    }
}

impl Currencies {
    fn of(owners: &OwnerCurrencies) -> Self {
        Self(std::array::from_fn(|kind| {
            let ids = 0..owners.count(kind) as i32;
            ids.map(|id| owners.of(KINDS[kind](id))).collect()
        }))
    }

    fn changed<'a>(&'a self, now: &'a Self) -> impl Iterator<Item = Account> + 'a {
        (0..KINDS.len()).flat_map(move |kind| {
            let (before, after) = (&self.0[kind], &now.0[kind]);
            let currency = |ids: &[Option<i32>], id: usize| ids.get(id).copied().flatten();
            (0..before.len().max(after.len()))
                .filter(move |&id| currency(before, id) != currency(after, id))
                .map(move |id| KINDS[kind](id as i32))
        })
    }
}

/// The cells to read again, their foreign sales and the shelf they leave.
type RetitledSales = (BTreeSet<usize>, Vec<(usize, Account)>, Refreshed);

impl MarketStore {
    /// One walk of the shelf indexing the owners `keep` selects, for `OwnerCells::has_title`.
    pub(crate) fn owner_cells(&self, keep: impl Fn(Account) -> bool) -> OwnerCells {
        OwnerCells::build(&self.lots, keep)
    }

    /// Runs a quarter opening with its shelf owner index.
    pub(crate) fn with_shelf_owners<R>(
        ctx: &mut SimContext,
        opening: impl FnOnce(&mut SimContext) -> R,
    ) -> R {
        let added = ctx.services.add(ShelfOwners::default()).is_ok();
        let result = opening(ctx);
        if added {
            ctx.services.remove::<ShelfOwners>();
        }
        result
    }

    /// Indexes the lots added since the last call. Does nothing outside a quarter opening.
    pub(crate) fn index_shelf_owners(ctx: &mut SimContext) {
        let Some(markets) = ctx.world.try_get::<Self>() else {
            return;
        };
        let Some(shelf) = ctx.services.try_get_mut::<ShelfOwners>() else {
            return;
        };
        match &mut shelf.index {
            Some(index) if markets.lots.next_sequence >= index.cutoff => index.sync(&markets.lots),
            index => *index = Some(OwnerCells::build(&markets.lots, |_| true)),
        }
    }

    /// A superset of the shelf cells of every owner in `owners` in a quarter opening, read
    /// without counting an owner walk. `None` outside an opening or for a book older than the
    /// index.
    pub(crate) fn shelf_cells_of_any(
        services: &Services,
        markets: &Self,
        owners: &BTreeSet<Account>,
    ) -> Option<BTreeSet<usize>> {
        let index = services.try_get::<ShelfOwners>()?.index.as_ref()?;
        index.of_any(&markets.lots, owners)
    }

    /// A superset of `owner`'s shelf cells in a quarter opening, for `lots_owned_by`.
    pub(crate) fn shelf_cells(ctx: &SimContext, owner: Account) -> Option<BTreeSet<usize>> {
        let markets = ctx.world.try_get::<Self>()?;
        let cells = ctx
            .services
            .try_get::<ShelfOwners>()
            .and_then(|shelf| shelf.index.as_ref()?.of(&markets.lots, owner));
        let probe = ctx.world.probe();
        let walk = match cells {
            Some(_) => Counter::OwnerWalkIndexed,
            None => Counter::OwnerWalkFull,
        };
        probe.count(walk, 1);
        probe.count_with(Counter::OwnerWalkLots, || {
            let book = &markets.lots.cells;
            let read = |lots: &super::CellLots| lots.entries.len() as u64;
            match &cells {
                Some(cells) => cells
                    .iter()
                    .filter_map(|cell| book.get(cell))
                    .map(read)
                    .sum(),
                None => book.values().map(read).sum(),
            }
        });
        cells
    }

    /// `refresh_sale_currencies` after `seller`'s lots in `moved` went to `recipient`. In a quarter
    /// opening only the moved cells, the cells whose lots changed and the cells of owners whose
    /// currency changed since the last refresh are read again.
    pub(crate) fn refresh_retitled_sale_currencies(
        ctx: &mut SimContext,
        seller: Account,
        recipient: Account,
        moved: Option<BTreeSet<usize>>,
    ) {
        let Some(moved) = moved else {
            return Self::refresh_sale_currencies(ctx);
        };
        let Some((cells, foreign, refreshed)) = Self::retitled_sales(ctx, &moved) else {
            Self::retitle_shelf_owners(ctx, seller, recipient, &moved);
            return Self::refresh_every_sale_currency(ctx, true);
        };
        let probe = ctx.world.probe();
        probe.count(Counter::SaleCurrencyRetitles, 1);
        probe.count(Counter::SaleCurrencyRetitledCells, cells.len() as u64);
        let sales = &mut ctx.world.get_mut::<Self>().lots.foreign_sales;
        for &cell in &cells {
            let first = (cell, Account::Households(i32::MIN));
            let stale: Vec<_> = sales
                .range(first..)
                .take_while(|pair| pair.0 == cell)
                .copied()
                .collect();
            for pair in stale {
                sales.remove(&pair);
            }
        }
        sales.extend(foreign);
        #[cfg(feature = "testing")]
        {
            let nodes = ctx.services.get::<NodeTable>();
            let markets = ctx.world.get::<Self>();
            let owners = OwnerCurrencies::new(&ctx.world, nodes);
            let (full, _) = markets.foreign_sales_by_cell(nodes, &owners);
            assert_eq!(
                markets.lots.foreign_sales, full,
                "the retitled sale currency refresh must match the full refresh"
            );
        }
        Self::retitle_shelf_owners(ctx, seller, recipient, &moved);
        ShelfOwners::record_refresh(ctx, Some(refreshed), true);
    }

    fn retitle_shelf_owners(
        ctx: &mut SimContext,
        seller: Account,
        recipient: Account,
        moved: &BTreeSet<usize>,
    ) {
        let book = &ctx.world.get::<Self>().lots;
        let shelf = ctx.services.try_get_mut::<ShelfOwners>();
        if let Some(index) = shelf.and_then(|shelf| shelf.index.as_mut()) {
            index.retitle(book, (seller, recipient), moved);
        }
    }

    /// The cells to read again, their foreign sales and the shelf they leave.
    fn retitled_sales(ctx: &SimContext, moved: &BTreeSet<usize>) -> Option<RetitledSales> {
        let shelf = ctx.services.try_get::<ShelfOwners>()?;
        let (index, before) = (shelf.index.as_ref()?, shelf.refreshed.as_ref()?);
        let markets = ctx.world.try_get::<Self>()?;
        let nodes = ctx.services.try_get::<NodeTable>()?;
        let owners = OwnerCurrencies::new(&ctx.world, nodes);
        let now = Refreshed::of(&markets.lots, &owners);
        let mut cells = moved.clone();
        before.changed_cells(&now, &mut cells);
        for owner in before.currencies.changed(&now.currencies) {
            cells.extend(index.of(&markets.lots, owner)?);
        }
        let mut foreign = Vec::new();
        let mut visited = 0;
        for &cell in &cells {
            let Some(lots) = markets.lots.cells.get(&cell) else {
                continue;
            };
            visited += lots.entries.len() as u64;
            markets.foreign_in_cell(nodes, &owners, cell, lots, |pair| foreign.push(pair));
        }
        ctx.world
            .probe()
            .count(Counter::SaleCurrencyRetitledLots, visited);
        Some((cells, foreign, now))
    }
}

#[cfg(test)]
#[path = "shelf_owners_tests.rs"]
mod tests;
