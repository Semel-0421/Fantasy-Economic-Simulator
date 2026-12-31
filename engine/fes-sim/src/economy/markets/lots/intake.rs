use super::LotBook;
use std::collections::BTreeMap;

/// Shelf space held while the merchant pass queues supplier-carried intake for settlement.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct PendingIntake {
    units: BTreeMap<usize, i32>,
    // A later split can use up to one lot sequence per reserved unit.
    sequences: u64,
}

impl PendingIntake {
    pub(super) fn is_empty(&self) -> bool {
        self.sequences == 0
    }
}

impl LotBook {
    #[cfg(feature = "testing")]
    pub(crate) fn intake_is_empty(&self) -> bool {
        self.pending_intake.units.is_empty() && self.pending_intake.is_empty()
    }

    pub fn consign_room(&self, cell: usize) -> i32 {
        let sequence_room = self.consign_sequence_room().min(i32::MAX as u64) as i32;
        let reserved = self.pending_intake.units.get(&cell).copied().unwrap_or(0);
        sequence_room.min(i32::MAX - self.physical_units(cell) - reserved)
    }

    pub(crate) fn consign_sequence_room(&self) -> u64 {
        u64::MAX - self.next_sequence - self.pending_intake.sequences
    }

    pub(crate) fn reserve_intake_room(&mut self, cell: usize, units: i32) {
        assert!(units > 0 && units <= self.consign_room(cell));
        *self.pending_intake.units.entry(cell).or_default() += units;
        self.pending_intake.sequences += units as u64;
    }

    pub(crate) fn release_intake_room(&mut self, cell: usize, units: i32) {
        let reserved = self
            .pending_intake
            .units
            .get_mut(&cell)
            .expect("queued supply arrival reserved shelf room");
        assert!(units > 0 && units <= *reserved);
        *reserved -= units;
        if *reserved == 0 {
            self.pending_intake.units.remove(&cell);
        }
        self.pending_intake.sequences -= units as u64;
    }
}

// The pending intake map is indexed by cell, with space counted in units.
const _: fn(&PendingIntake) = |PendingIntake {
                                   units: _,
                                   sequences: _,
                               }| {};

#[cfg(test)]
mod tests {
    use super::LotBook;
    use crate::stats::Account;

    #[test]
    fn pending_intake_keeps_ordinary_deposits_within_the_shelf_limit() {
        let mut book = LotBook::default();
        let seller = Account::Group(0);
        let buyer = Account::Group(1);
        let cell = 0;
        assert!(book.consign_at(cell, seller, i32::MAX - 5, 1));
        book.reserve_intake_room(cell, 4);
        assert!(!book.consign_at(cell, seller, 2, 1));
        assert!(book.consign_at(cell, seller, 1, 1));
        book.release_intake_room(cell, 4);
        assert!(book.consign_at(cell, buyer, 3, 1));
        assert!(book.consign_at(cell, seller, 1, 1));
        assert_eq!(book.consign_room(cell), 0);
    }
}
