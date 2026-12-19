//! `LotBook::select` one fill at a time: the same lots, order and values, without the copy.
use super::queries::held_of;
use super::{CellCustody, LotBook, LotFill, StoredLot};
use crate::economy::MarketStore;
use crate::stats::Account;

/// Where a traversal stands. Lots are found again by arrival sequence, so the lot just read may
/// shrink or leave the shelf before the next one is read.
#[derive(Clone, Debug)]
struct Cursor {
    cell: usize,
    cutoff: u64,
    units: i32,
    ordinary: bool,
    index: usize,
    last: Option<u64>,
}

impl Cursor {
    fn new(cell: usize, units: i32, cutoff: u64) -> Self {
        Self {
            cell,
            cutoff,
            units,
            ordinary: false,
            index: 0,
            last: None,
        }
    }

    /// Turns to the ordinary lots from the start; `None` when that turn was already taken.
    fn start_ordinary(&mut self) -> Option<()> {
        if self.ordinary {
            return None;
        }
        self.ordinary = true;
        self.index = 0;
        self.last = None;
        Some(())
    }

    fn resume(&self, lots: &[StoredLot]) -> usize {
        let Some(last) = self.last else {
            return self.index;
        };
        let kept = self.index > 0
            && lots
                .get(self.index - 1)
                .is_some_and(|lot| lot.sequence == last);
        if kept {
            self.index
        } else {
            lots.partition_point(|lot| lot.sequence <= last)
        }
    }

    fn step(
        &mut self,
        book: &LotBook,
        lots: &[StoredLot],
        custody: Option<&CellCustody>,
        eligible: impl Fn(&LotFill) -> bool,
    ) -> Option<LotFill> {
        if self.units <= 0 {
            return None;
        }
        loop {
            let index = self.resume(lots);
            let Some(lot) = lots.get(index).filter(|lot| lot.sequence < self.cutoff) else {
                self.start_ordinary()?;
                continue;
            };
            self.index = index + 1;
            self.last = Some(lot.sequence);
            if super::sovereign::first_rank(lot.owner) == self.ordinary {
                continue;
            }
            let lot = lot.fill(custody);
            if !eligible(&lot) {
                continue;
            }
            let take = (lot.units - book.held_units(self.cell, lot.sequence)).min(self.units);
            if take > 0 {
                self.units -= take;
                return Some(lot.allocate(take));
            }
        }
    }
}

struct ShelfFills<'a, F> {
    book: &'a LotBook,
    lots: &'a [StoredLot],
    custody: Option<&'a CellCustody>,
    cursor: Cursor,
    eligible: F,
}

impl<F: Fn(&LotFill) -> bool> Iterator for ShelfFills<'_, F> {
    type Item = LotFill;

    fn next(&mut self) -> Option<LotFill> {
        self.cursor
            .step(self.book, self.lots, self.custody, &self.eligible)
    }
}

/// A shelf quote read while its fills are consumed, one lot at a time.
pub(crate) struct ShelfWalk {
    cursor: Cursor,
    buyer: Account,
    local: bool,
    #[cfg(feature = "testing")]
    copied: std::vec::IntoIter<LotFill>,
}

impl ShelfWalk {
    /// Whether the walk takes `quote_owned_where` stock only.
    pub(crate) fn local(&self) -> bool {
        self.local
    }

    pub(crate) fn cell(&self) -> usize {
        self.cursor.cell
    }
}

/// A cell's ordinary stock on offer, and the part of it each household seller holds itself.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ShelfOffer {
    units: i64,
    households: Vec<(i32, i64)>,
}

impl ShelfOffer {
    fn add_lot(&mut self, owner: Account, units: i64) {
        self.units += units;
        if let Account::Households(id) = owner {
            self.households.push((id, units));
        }
    }

    /// Sorts the household sellers and adds up each one's parts.
    fn merge_households(&mut self) {
        self.households.sort_unstable_by_key(|held| held.0);
        self.households.dedup_by(|next, kept| {
            kept.0 == next.0 && {
                kept.1 += next.1;
                true
            }
        });
    }

    /// `eligible_owned_units` for the household account `buyer`.
    pub(crate) fn to_household(&self, buyer: i32) -> i64 {
        let own = self
            .households
            .binary_search_by_key(&buyer, |held| held.0)
            .map_or(0, |index| self.households[index].1);
        self.units - own
    }
}

impl LotBook {
    fn fills<'a, F: Fn(&LotFill) -> bool + 'a>(
        &'a self,
        cell: usize,
        units: i32,
        eligible: F,
    ) -> ShelfFills<'a, F> {
        ShelfFills {
            book: self,
            lots: self.cells.get(&cell).map_or(&[], |lots| &lots.entries),
            custody: self.custody.get(&cell),
            cursor: Cursor::new(cell, units, self.next_sequence),
            eligible,
        }
    }
}

impl MarketStore {
    /// `eligible_owned_units` and `owned_by` of `buyer`, in that order, from one reading of the
    /// cell.
    pub(crate) fn buyable_units(
        &self,
        cell: usize,
        buyer: Account,
        eligible: impl Fn(Account) -> bool,
    ) -> (i32, i32) {
        let book = &self.lots;
        let (mut others, mut own) = (0, 0);
        let entries = book.cells.get(&cell).map_or(&[][..], |lots| &lots.entries);
        let custody = book.custody.get(&cell);
        for lot in entries {
            if custody.is_some_and(|entries| entries.contains_key(&lot.sequence)) {
                continue;
            }
            if lot.owner == buyer {
                own += lot.units - book.held_units(cell, lot.sequence);
            } else if book.local_sale(cell, lot.owner) && eligible(lot.owner) {
                others += lot.units - book.held_units(cell, lot.sequence);
            }
        }
        #[cfg(feature = "testing")]
        assert_eq!(
            (others, own),
            (
                self.open_units_where(cell, buyer, &eligible),
                self.owned_by(cell, buyer)
            ),
            "one reading of the cell must match the two it replaces"
        );
        (others, own)
    }

    /// `titled_lots` of the cells in `cells` only, in the same order.
    pub(crate) fn titled_lots_in(
        &self,
        cells: std::ops::Range<usize>,
    ) -> impl Iterator<Item = (usize, LotFill)> + '_ {
        self.lots.cells.range(cells).flat_map(move |(&cell, lots)| {
            let custody = self.lots.custody.get(&cell);
            lots.entries
                .iter()
                .map(move |lot| (cell, lot.fill(custody)))
        })
    }

    /// `f(cell, quote_named_lot(cell, lot.owner, lot.sequence, lot.units))` of every titled lot
    /// whose cell and owner `keep` takes and whose quote is some, in `titled_lots` order. Each
    /// cell is looked up once instead of once per lot.
    pub(crate) fn for_each_named_lot(
        &self,
        keep: impl Fn(usize, Account) -> bool,
        mut f: impl FnMut(usize, LotFill),
    ) {
        let book = &self.lots;
        for (&cell, lots) in &book.cells {
            let custody = book.custody.get(&cell);
            let holds = book.cell_holds(cell);
            let named = lots
                .entries
                .iter()
                .filter(|lot| keep(cell, lot.owner))
                .filter_map(|lot| {
                    let fill = lot.fill(custody);
                    let held = held_of(&holds, lot.sequence);
                    let units = lot.units.min(lot.units - held);
                    (fill.agency.is_none() && units > 0).then(|| fill.allocate(units))
                });
            for fill in named {
                f(cell, fill);
            }
        }
    }

    pub(crate) fn titled_lot_count(&self, cell: usize) -> usize {
        self.lots
            .cells
            .get(&cell)
            .map_or(0, |lots| lots.entries.len())
    }

    /// `eligible_owned_units` of a cell for every household buyer at once.
    pub(crate) fn shelf_offer(
        &self,
        cell: usize,
        eligible: impl Fn(Account) -> bool,
    ) -> ShelfOffer {
        let book = &self.lots;
        let mut offer = ShelfOffer::default();
        let Some(lots) = book.cells.get(&cell) else {
            return offer;
        };
        let custody = book.custody.get(&cell);
        let holds = book.cell_holds(cell);
        for lot in &lots.entries {
            if custody.is_some_and(|entries| entries.contains_key(&lot.sequence))
                || !book.local_sale(cell, lot.owner)
                || !eligible(lot.owner)
            {
                continue;
            }
            let held = held_of(&holds, lot.sequence);
            let units = i64::from(lot.units - held);
            offer.add_lot(lot.owner, units);
        }
        offer.merge_households();
        offer
    }

    /// `quote_shelf` as an iterator over the unchanged shelf.
    pub(crate) fn shelf_fills<'a>(
        &'a self,
        cell: usize,
        buyer: Account,
        units: i32,
        eligible: impl Fn(&LotFill) -> bool + 'a,
    ) -> impl Iterator<Item = LotFill> + 'a {
        #[cfg(feature = "testing")]
        assert!(
            self.lots
                .fills(cell, units, |lot| lot.owner != buyer && eligible(lot))
                .eq(self.quote_open_shelf(cell, buyer, units, &eligible)),
            "lazy shelf quote differs from the copied quote"
        );
        self.lots
            .fills(cell, units, move |lot| lot.owner != buyer && eligible(lot))
    }

    /// `quote_shelf`, to be read with `next_fill` and the same `eligible`.
    pub(crate) fn walk_shelf(
        &self,
        cell: usize,
        buyer: Account,
        units: i32,
        _eligible: impl Fn(&LotFill) -> bool,
    ) -> ShelfWalk {
        ShelfWalk {
            cursor: Cursor::new(cell, units, self.lots.next_sequence),
            buyer,
            local: false,
            #[cfg(feature = "testing")]
            copied: self
                .quote_open_shelf(cell, buyer, units, _eligible)
                .into_iter(),
        }
    }

    /// `quote_owned_where`, to be read with `next_fill` and the same `eligible`.
    pub(crate) fn walk_owned_where(
        &self,
        cell: usize,
        buyer: Account,
        units: i32,
        _eligible: impl Fn(Account) -> bool,
    ) -> ShelfWalk {
        ShelfWalk {
            cursor: Cursor::new(cell, units, self.lots.next_sequence),
            buyer,
            local: true,
            #[cfg(feature = "testing")]
            copied: self
                .quote_open_where(cell, buyer, units, _eligible)
                .into_iter(),
        }
    }

    /// The next fill of the quote the walk was opened on. Between two calls only the lot read
    /// last may change.
    pub(crate) fn next_fill(
        &self,
        walk: &mut ShelfWalk,
        eligible: impl Fn(&LotFill) -> bool,
    ) -> Option<LotFill> {
        let (cell, buyer, local) = (walk.cursor.cell, walk.buyer, walk.local);
        let book = &self.lots;
        let fill = book.cells.get(&cell).and_then(|lots| {
            walk.cursor
                .step(book, &lots.entries, book.custody.get(&cell), |lot| {
                    lot.owner != buyer
                        && (!local || (lot.agency.is_none() && book.local_sale(cell, lot.owner)))
                        && eligible(lot)
                })
        });
        #[cfg(feature = "testing")]
        assert_eq!(
            fill,
            walk.copied.next(),
            "lazy shelf walk differs from the copied quote"
        );
        fill
    }

    /// Reads the walk to its end, so the fills a caller left unread are compared too.
    #[cfg(feature = "testing")]
    pub(crate) fn finish_walk(&self, mut walk: ShelfWalk, eligible: impl Fn(&LotFill) -> bool) {
        while self.next_fill(&mut walk, &eligible).is_some() {}
    }
}

/// One cell's titled stock as a pricing pass reads it for every cell it serves and steps
/// (`economy::pricing`): read once, then again only for a cell the pass changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CellTitles {
    /// `MarketStore::owned_units`.
    pub owned: i32,
    /// `owned` with the sovereign lots of a local sale: what a home-currency household walk
    /// (`MarketStore::walk_owned_where`) may buy.
    pub open: i32,
    /// `MarketStore::shelf_units`.
    pub physical: i32,
    /// `MarketStore::has_agency_stock`.
    pub agency: bool,
    /// The free units (held units off, at least zero a lot) of the asked owner's lots without
    /// agency: zero exactly when `withdraw_owned` of that owner takes nothing.
    pub own: i64,
    /// The free units of every lot without agency in a local sale: zero exactly when no buyer's
    /// `walk_owned_where` finds a fill.
    pub free: i64,
}

impl MarketStore {
    /// The cells in `cells` with lots, agency custody, reservations or pledges, ascending. Every
    /// other cell has no units of any kind (`CellTitles::default`, an empty `shelf_offer`).
    pub(crate) fn titled_cells_in(&self, cells: std::ops::Range<usize>) -> Vec<usize> {
        let book = &self.lots;
        let reserved = (cells.start, 0)..(cells.end, 0);
        let mut out: Vec<usize> = book
            .cells
            .range(cells.clone())
            .map(|(&cell, _)| cell)
            .chain(book.custody.range(cells.clone()).map(|(&cell, _)| cell))
            .chain(book.pledges_by_cell.range(cells).map(|(&cell, _)| cell))
            .chain(
                book.reservations
                    .range(reserved)
                    .map(|(&(cell, _), _)| cell),
            )
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// `CellTitles` of `cell`, with `owner` the account whose own lots `own` counts.
    /// `owned_units` with the sovereign lots of a local sale.
    fn open_units(&self, cell: usize, owned: i32) -> i32 {
        if self.lots.has_sovereign(cell) {
            self.open_units_where(cell, Account::Genesis, |_| true)
        } else {
            owned
        }
    }

    pub(crate) fn cell_titles(&self, cell: usize, owner: Account) -> CellTitles {
        let book = &self.lots;
        let owned = self.owned_units(cell);
        let mut titles = CellTitles {
            owned,
            open: self.open_units(cell, owned),
            physical: book.physical_units(cell),
            agency: self.has_agency_stock(cell),
            own: 0,
            free: 0,
        };
        let Some(lots) = book.cells.get(&cell) else {
            return titles;
        };
        let custody = book.custody.get(&cell);
        let holds = book.cell_holds(cell);
        for lot in &lots.entries {
            if lot.sequence >= book.next_sequence
                || custody.is_some_and(|entries| entries.contains_key(&lot.sequence))
            {
                continue;
            }
            let held = held_of(&holds, lot.sequence);
            let free = i64::from(lot.units - held).max(0);
            if lot.owner == owner {
                titles.own += free;
            }
            if book.local_sale(cell, lot.owner) {
                titles.free += free;
            }
        }
        titles
    }

    /// `cell_titles(cell, owner)` and, with `offer` and no agency stock, `shelf_offer` of the
    /// sellers whose currency is `home`, from one reading of the cell's lots (the pricing pass's
    /// shelf survey). `each` sees every lot as `titled_lots_in` gives it, in order, with its
    /// owner's `currency`.
    pub(crate) fn survey_cell(
        &self,
        cell: usize,
        owner: Account,
        (offer, home): (bool, i32),
        currency: impl Fn(Account) -> Option<i32>,
        mut each: impl FnMut(&LotFill, Option<i32>),
    ) -> (CellTitles, Option<ShelfOffer>) {
        let book = &self.lots;
        let owned = self.owned_units(cell);
        let mut titles = CellTitles {
            owned,
            open: self.open_units(cell, owned),
            physical: book.physical_units(cell),
            agency: self.has_agency_stock(cell),
            own: 0,
            free: 0,
        };
        let mut shelf = (offer && !titles.agency).then(ShelfOffer::default);
        let Some(lots) = book.cells.get(&cell) else {
            return (titles, shelf);
        };
        let custody = book.custody.get(&cell);
        let holds = book.cell_holds(cell);
        for lot in &lots.entries {
            let fill = lot.fill(custody);
            let lot_currency = currency(lot.owner);
            each(&fill, lot_currency);
            if fill.agency.is_some() {
                continue;
            }
            let held = held_of(&holds, lot.sequence);
            let local = book.local_sale(cell, lot.owner);
            if lot.sequence < book.next_sequence {
                let free = i64::from(lot.units - held).max(0);
                titles.own += free * i64::from(lot.owner == owner);
                titles.free += free * i64::from(local);
            }
            if let Some(shelf) = shelf
                .as_mut()
                .filter(|_| local && lot_currency == Some(home))
            {
                shelf.add_lot(lot.owner, i64::from(lot.units - held));
            }
        }
        if let Some(shelf) = &mut shelf {
            shelf.merge_households();
        }
        (titles, shelf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shelf() -> MarketStore {
        let mut market = MarketStore::new(1, 1, 1);
        for (owner, units) in [
            (Account::Group(0), 3),
            (Account::Households(0), 2),
            (Account::Group(1), 4),
            (Account::Households(1), 1),
            (Account::Group(2), 5),
        ] {
            assert!(market.consign_owned(0, owner, units));
        }
        market
    }

    fn read(market: &mut MarketStore, mut walk: ShelfWalk, consume: bool) -> Vec<LotFill> {
        let mut fills = Vec::new();
        while let Some(fill) = market.next_fill(&mut walk, |_| true) {
            if consume && fill.sequence % 2 == 0 {
                assert!(market.consume_owned(0, &[fill]));
            } else if consume {
                let part = market.clip_fill(0, fill, 1);
                assert!(market.consume_owned(0, &[part]));
            }
            fills.push(fill);
        }
        fills
    }

    #[test]
    fn lazy_shelf_walk_reads_the_copied_quote_while_lots_are_consumed() {
        let buyer = Account::Households(1);
        for units in [0, 1, 6, 9, i32::MAX] {
            for consume in [false, true] {
                let mut market = shelf();
                let copied = market.quote_shelf(0, buyer, units, |_| true);
                let walk = market.walk_shelf(0, buyer, units, |_| true);
                assert_eq!(read(&mut market, walk, consume), copied);

                let mut market = shelf();
                let copied = market.quote_owned_where(0, buyer, units, |_| true);
                let walk = market.walk_owned_where(0, buyer, units, |_| true);
                assert_eq!(read(&mut market, walk, consume), copied);
            }
        }
    }

    #[test]
    fn shelf_offer_equals_the_eligible_units_of_every_buyer() {
        let mut market = shelf();
        assert!(market.consign_owned(0, Account::Households(0), 6));
        market
            .lots
            .reserve_for_foreign_settlement(0, Account::Group(1));
        let fills = market.quote_owned(0, Account::Genesis, 4);
        market.lots.reserve_order(0, 0, 0, fills);
        let eligible = |owner: Account| owner != Account::Group(2);
        let offer = market.shelf_offer(0, eligible);
        for buyer in 0..3 {
            assert_eq!(
                offer.to_household(buyer),
                i64::from(market.eligible_owned_units(0, Account::Households(buyer), eligible))
            );
        }
        assert_eq!(offer.to_household(0), 3);
        assert_eq!(market.shelf_offer(1, eligible), ShelfOffer::default());
    }

    #[test]
    fn lazy_shelf_iterator_equals_the_copied_quote() {
        let market = shelf();
        let buyer = Account::Group(1);
        for units in [0, 2, 7, i32::MAX] {
            let odd = |lot: &LotFill| lot.sequence % 2 == 1;
            assert_eq!(
                market.shelf_fills(0, buyer, units, odd).collect::<Vec<_>>(),
                market.quote_shelf(0, buyer, units, odd)
            );
        }
    }
}
