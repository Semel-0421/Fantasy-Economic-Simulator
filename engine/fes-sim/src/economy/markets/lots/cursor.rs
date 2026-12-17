//! `LotBook::select` one fill at a time: the same lots, order and values, without the copy.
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
                if self.ordinary {
                    return None;
                }
                self.ordinary = true;
                self.index = 0;
                self.last = None;
                continue;
            };
            self.index = index + 1;
            self.last = Some(lot.sequence);
            if matches!(lot.owner, Account::Households(_)) == self.ordinary {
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
    pub(crate) fn titled_lot_count(&self, cell: usize) -> usize {
        self.lots
            .cells
            .get(&cell)
            .map_or(0, |lots| lots.entries.len())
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
                .eq(self.quote_shelf(cell, buyer, units, &eligible)),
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
            copied: self.quote_shelf(cell, buyer, units, _eligible).into_iter(),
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
                .quote_owned_where(cell, buyer, units, _eligible)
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
