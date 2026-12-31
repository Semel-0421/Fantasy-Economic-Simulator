//! The wholesale bid schedules of one merchant job, found by cell in one array read instead of a
//! search of an ordered map. The trip search asks for a cell's bid on every route it weighs, so
//! the lookup is on the job's hottest path. Iteration stays in cell order, as the map's was.
use crate::economy::markets::WholesaleBids;

/// No schedule for this cell.
const NONE: u32 = u32::MAX;

/// Cell-keyed schedules: `slot[cell]` is the schedule's place in `entries`, or `NONE`.
#[derive(Default)]
pub(crate) struct CellBids {
    slot: Vec<u32>,
    /// Ascending by cell, one entry per cell.
    entries: Vec<(usize, WholesaleBids)>,
    /// Testing builds keep the old ordered map beside the index and check every lookup.
    #[cfg(feature = "testing")]
    shadow: std::collections::BTreeMap<usize, usize>,
}

impl CellBids {
    pub(crate) fn clear(&mut self) {
        for &(cell, _) in &self.entries {
            self.slot[cell] = NONE;
        }
        self.entries.clear();
        #[cfg(feature = "testing")]
        self.shadow.clear();
    }

    /// As `BTreeMap::extend`: a later schedule for the same cell replaces the earlier one.
    pub(crate) fn extend(&mut self, bids: impl IntoIterator<Item = (usize, WholesaleBids)>) {
        let mut sorted = true;
        let mut last = self.entries.last().map(|&(cell, _)| cell);
        for (cell, schedule) in bids {
            if cell >= self.slot.len() {
                self.slot.resize(cell + 1, NONE);
            }
            match self.slot[cell] {
                NONE => {
                    sorted &= last.is_none_or(|before| before < cell);
                    last = Some(cell);
                    self.slot[cell] = self.entries.len() as u32;
                    self.entries.push((cell, schedule));
                }
                at => self.entries[at as usize].1 = schedule,
            }
        }
        if !sorted {
            self.entries.sort_unstable_by_key(|&(cell, _)| cell);
            for (at, &(cell, _)) in self.entries.iter().enumerate() {
                self.slot[cell] = at as u32;
            }
        }
        #[cfg(feature = "testing")]
        {
            self.shadow.clear();
            self.shadow.extend(
                self.entries
                    .iter()
                    .enumerate()
                    .map(|(at, &(cell, _))| (cell, at)),
            );
            assert_eq!(self.shadow.len(), self.entries.len(), "cell bids index");
        }
    }

    fn at(&self, cell: usize) -> Option<usize> {
        let at = self
            .slot
            .get(cell)
            .copied()
            .filter(|&at| at != NONE)
            .map(|at| at as usize);
        #[cfg(feature = "testing")]
        assert_eq!(at, self.shadow.get(&cell).copied(), "cell bids of {cell}");
        at
    }

    pub(crate) fn get(&self, cell: &usize) -> Option<&WholesaleBids> {
        self.at(*cell).map(|at| &self.entries[at].1)
    }

    pub(crate) fn get_mut(&mut self, cell: &usize) -> Option<&mut WholesaleBids> {
        self.at(*cell).map(|at| &mut self.entries[at].1)
    }

    pub(crate) fn contains_key(&self, cell: &usize) -> bool {
        self.at(*cell).is_some()
    }

    /// In cell order.
    #[cfg(feature = "testing")]
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&usize, &WholesaleBids)> {
        self.entries.iter().map(|(cell, schedule)| (cell, schedule))
    }
}
