//! The facility accounts whose commitments hold up a handover, read once for a pass over the
//! auctions.
use crate::agents::requests::{Poster, RequestBoard};
use crate::agents::BillRoom;
use crate::economy::MarketStore;
use crate::probe::Counter;
use crate::stats::Account;
use crate::world::WorldState;

/// What binds a facility to its outgoing operator, in the order the close looks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TitleSource {
    Lot,
    Bill,
    Flight,
}

impl TitleSource {
    const ALL: [Self; 3] = [Self::Lot, Self::Bill, Self::Flight];

    const fn bit(self) -> u8 {
        1 << self as u8
    }

    pub(super) const fn hit_counter(self) -> Counter {
        match self {
            Self::Lot => Counter::PendingTitleLotHits,
            Self::Bill => Counter::PendingTitleBillHits,
            Self::Flight => Counter::PendingTitleFlightHits,
        }
    }

    const fn row_counter(self) -> Counter {
        match self {
            Self::Lot => Counter::PendingTitleLotRows,
            Self::Bill => Counter::PendingTitleBillRows,
            Self::Flight => Counter::PendingTitleFlightRows,
        }
    }
}

/// Derived from the committed shelf lots, the storage debts, the secured bills and the request
/// flights; stale once any of them changes, so the owner drops it then. Free lots do not bind:
/// they pass with the facility.
#[derive(Default)]
pub(super) struct PendingTitles {
    /// By facility row, the sources that name it.
    held: Vec<u8>,
}

impl PendingTitles {
    pub(super) fn build(world: &WorldState) -> Self {
        let mut titles = Self::default();
        let facility = |account| match account {
            Account::Facility(f) => Some(f),
            _ => None,
        };
        let markets = world.get::<MarketStore>();
        let committed = markets.titled_lots().map(|(cell, lot)| {
            markets
                .is_committed(cell, &lot)
                .then(|| facility(lot.owner))
                .flatten()
        });
        let debtors = markets
            .storage_claims()
            .map(|(_, payer, _, _)| facility(payer));
        titles.read(world, TitleSource::Lot, committed.chain(debtors));
        let bills = world.get::<BillRoom>().secured.iter();
        titles.read(
            world,
            TitleSource::Bill,
            bills.map(|bill| facility(bill.borrower)),
        );
        let flights = world.get::<RequestBoard>().flights().iter();
        titles.read(
            world,
            TitleSource::Flight,
            flights.map(|flight| match flight.poster {
                Poster::Facility(f) => Some(f),
                Poster::Town(_) => None,
            }),
        );
        titles
    }

    fn read(
        &mut self,
        world: &WorldState,
        source: TitleSource,
        rows: impl Iterator<Item = Option<i32>>,
    ) {
        let visited = self.mark(source, rows);
        world.probe().count(source.row_counter(), visited);
    }

    /// Returns the rows walked.
    fn mark(&mut self, source: TitleSource, rows: impl Iterator<Item = Option<i32>>) -> u64 {
        let mut visited = 0;
        for row in rows {
            visited += 1;
            let Some(f) = row.and_then(|f| usize::try_from(f).ok()) else {
                continue;
            };
            if f >= self.held.len() {
                self.held.resize(f + 1, 0);
            }
            self.held[f] |= source.bit();
        }
        visited
    }

    /// The first source that names facility `f`.
    pub(super) fn first(&self, f: usize) -> Option<TitleSource> {
        let held = self.held.get(f).copied().unwrap_or(0);
        TitleSource::ALL
            .into_iter()
            .find(|source| held & source.bit() != 0)
    }

    /// The full scan `first` stands for.
    #[cfg(feature = "testing")]
    pub(super) fn scan(world: &WorldState, f: usize) -> Option<TitleSource> {
        let prior = Account::Facility(f as i32);
        let poster = Poster::Facility(f as i32);
        if !world
            .get::<MarketStore>()
            .can_transfer_facility_title(f as i32)
        {
            Some(TitleSource::Lot)
        } else if world.get::<BillRoom>().owes(prior) {
            Some(TitleSource::Bill)
        } else if world
            .get::<RequestBoard>()
            .flights()
            .iter()
            .any(|flight| flight.poster == poster)
        {
            Some(TitleSource::Flight)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_titles_answer_in_scan_order() {
        let mut titles = PendingTitles::default();
        let rows = [Some(3), None, Some(-1)];
        assert_eq!(titles.mark(TitleSource::Flight, rows.into_iter()), 3);
        assert_eq!(
            titles.mark(TitleSource::Bill, [Some(5), Some(3)].into_iter()),
            2
        );
        assert_eq!(titles.mark(TitleSource::Lot, [Some(3)].into_iter()), 1);
        assert_eq!(titles.first(3), Some(TitleSource::Lot));
        assert_eq!(titles.first(5), Some(TitleSource::Bill));
        assert_eq!(titles.first(4), None);
        assert_eq!(titles.first(99), None);
        titles.mark(TitleSource::Flight, [Some(4)].into_iter());
        assert_eq!(titles.first(4), Some(TitleSource::Flight));
    }
}
