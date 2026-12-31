//! What became of the orders of each guild since its books last took it over
//! (`regional_guilds::books`). It is kept on the board, which the merchants' job takes out of the
//! world while it fills entries.
use super::{Request, RequestBoard};
use crate::agents::columns::{read_list, write_col};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

/// Places in the counts of entries.
pub(crate) const MADE: usize = 0;
pub(crate) const ENDED: usize = 1;
pub(crate) const RAN_OUT: usize = 2;
/// Places in the counts of units.
pub(crate) const ORDERED: usize = 0;
pub(crate) const FILLED: usize = 1;
pub(crate) const LEFT: usize = 2;

/// The orders of one guild.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GuildOrders {
    /// Entries made, ended for any reason, and ended at their deadline with units open.
    pub entries: [i32; 3],
    /// Units ordered, paid to who brought them, and paid back.
    pub units: [i64; 3],
}

impl GuildOrders {
    pub(crate) fn is_sound(&self) -> bool {
        self.entries.iter().all(|&n| n >= 0) && self.units.iter().all(|&n| n >= 0)
    }

    pub(crate) fn add(&mut self, other: &Self) {
        let entries = self.entries.iter_mut().zip(other.entries);
        entries.for_each(|(sum, n)| *sum = sum.saturating_add(n));
        let units = self.units.iter_mut().zip(other.units);
        units.for_each(|(sum, n)| *sum = sum.saturating_add(n));
    }
}

/// By guild. An entry of no guild is not counted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct OrderTally(BTreeMap<i32, GuildOrders>);

impl OrderTally {
    pub(super) fn entry(&mut self, guild: i32, what: usize) {
        if guild >= 0 {
            self.0.entry(guild).or_default().entries[what] += 1;
        }
    }

    pub(super) fn units(&mut self, guild: i32, what: usize, units: i64) {
        if guild >= 0 && units != 0 {
            self.0.entry(guild).or_default().units[what] += units;
        }
    }

    pub(crate) fn rows(&self) -> impl Iterator<Item = (i32, &GuildOrders)> + '_ {
        self.0.iter().map(|(&guild, orders)| (guild, orders))
    }

    pub(super) fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        let guilds: Vec<i32> = self.0.keys().copied().collect();
        let entries: Vec<[i32; 3]> = self.0.values().map(|orders| orders.entries).collect();
        let units: Vec<[i64; 3]> = self.0.values().map(|orders| orders.units).collect();
        write_col(w, &guilds);
        write_col(w, &entries);
        write_col(w, &units);
    }

    pub(super) fn read(&mut self, r: &mut DotNetReader) -> Result<(), IoError> {
        let (mut guilds, mut entries, mut units) = (Vec::new(), Vec::new(), Vec::new());
        read_list::<i32>(r, &mut guilds)?;
        read_list(r, &mut entries)?;
        read_list(r, &mut units)?;
        let ordered = guilds.is_sorted_by(|a, b| a < b);
        if !ordered || (entries.len(), units.len()) != (guilds.len(), guilds.len()) {
            return Err(IoError::InvalidLength);
        }
        let orders = entries.into_iter().zip(units);
        let orders = orders.map(|(entries, units)| GuildOrders { entries, units });
        self.0 = guilds.into_iter().zip(orders).collect();
        let sound = self.rows().all(|(guild, row)| guild >= 0 && row.is_sound());
        sound.then_some(()).ok_or(IoError::InvalidLength)
    }
}

impl Request {
    /// Units no coin has been paid out for: neither here nor on the road.
    pub(super) fn unpaid(&self) -> i64 {
        self.escrow / self.reward.max(1)
    }
}

impl RequestBoard {
    pub(crate) fn tally(&self) -> &OrderTally {
        &self.tally
    }

    pub(crate) fn take_tally(&mut self) -> OrderTally {
        std::mem::take(&mut self.tally)
    }
}

// The tally map is keyed by guild, with counts that never name workshops.
const _: fn(&OrderTally) = |OrderTally(_)| {};
const _: fn(&GuildOrders) = |GuildOrders {
                                 entries: _,
                                 units: _,
                             }| {};

#[cfg(test)]
mod tests {
    use super::*;

    fn loads(guilds: [i32; 2], filled: i64, ended: i32) -> bool {
        let orders = GuildOrders {
            entries: [1, ended, 0],
            units: [30, filled, 0],
        };
        let mut w = DotNetWriter::new(Vec::new());
        write_col(&mut w, &guilds);
        write_col(&mut w, &[orders.entries; 2]);
        write_col(&mut w, &[orders.units; 2]);
        let bytes = w.into_inner();
        let mut tally = OrderTally::default();
        tally.read(&mut DotNetReader::new(&bytes)).is_ok()
            && tally.rows().map(|(guild, _)| guild).eq(guilds)
    }

    #[test]
    fn a_tally_no_board_can_count_cannot_be_loaded() {
        assert!(loads([2, 7], 30, 1));
        assert!(!loads([7, 2], 30, 1), "not in order");
        assert!(!loads([2, 2], 30, 1), "twice");
        assert!(!loads([-1, 2], 30, 1), "no guild");
        assert!(!loads([2, 7], -1, 1));
        assert!(!loads([2, 7], 30, -1));
    }
}
