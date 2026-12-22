//! Consigning a load for facilities (lead's answer 1 to the merchant facility demand brief, from
//! the wholesaler design: delivery is not a sale; the consignor is paid when a buyer takes the
//! units and bears price and spoilage on the rest). Where facilities lack an input this week, a
//! detailed merchant may leave its own units on the cell's shelf under its title; a facility buys
//! them in its weekly run at the shelf price and pays the merchant through its ordinary purchase.
//!
//! A cell's room is what its lacking facilities can still take (`FacilityLack::room`: the input
//! store's cap less what the facility holds and less the units on offer to it in reach, merchants'
//! unsold consigned units included); units consigned during this job come off it as they are left.
//! A unit is worth at most the cap of the lack it fills, less what a consigned unit bears for a
//! week: the operator's commission and storage, and spoilage of a raw good.
use crate::agents::production::job::FacilityLack;

/// No room for this cell.
const NONE: u32 = u32::MAX;

/// One lack: the facility's room and what a unit consigned for it is worth to the merchant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Band {
    pub units: i64,
    pub value: i64,
}

#[derive(Default)]
pub(crate) struct ConsignRooms {
    slot: Vec<u32>,
    /// Per cell with room, its bands, dearest first.
    rooms: Vec<(usize, Vec<Band>)>,
}

impl ConsignRooms {
    pub(crate) fn clear(&mut self) {
        for &(cell, _) in &self.rooms {
            self.slot[cell] = NONE;
        }
        self.rooms.clear();
    }

    /// Adds `cell`'s lacks (dearest cap first), each worth `value(cap)` a unit; bands worth
    /// nothing are left out.
    pub(crate) fn add(&mut self, cell: usize, lacks: &[FacilityLack], value: impl Fn(i64) -> i64) {
        let mut bands: Vec<Band> = lacks
            .iter()
            .map(|lack| Band {
                units: lack.room,
                value: value(lack.cap),
            })
            .filter(|band| band.units > 0 && band.value > 0)
            .collect();
        bands.sort_by_key(|band| std::cmp::Reverse(band.value));
        if bands.is_empty() {
            return;
        }
        if cell >= self.slot.len() {
            self.slot.resize(cell + 1, NONE);
        }
        self.slot[cell] = self.rooms.len() as u32;
        self.rooms.push((cell, bands));
    }

    fn bands(&self, cell: usize) -> &[Band] {
        match self.slot.get(cell).copied() {
            Some(at) if at != NONE => &self.rooms[at as usize].1,
            _ => &[],
        }
    }

    /// Units the facilities of `cell` still have room for.
    pub(crate) fn units(&self, cell: usize) -> i64 {
        self.bands(cell).iter().map(|band| band.units).sum()
    }

    /// What the next consigned unit is worth (0 without room).
    pub(crate) fn unit_value(&self, cell: usize) -> i64 {
        self.bands(cell)
            .iter()
            .find(|band| band.units > 0)
            .map_or(0, |band| band.value)
    }

    /// What `units` consigned after `ahead` others are worth together; units beyond the room
    /// are worth nothing.
    pub(crate) fn value(&self, cell: usize, mut ahead: i64, mut units: i64) -> i64 {
        let mut worth = 0;
        for band in self.bands(cell) {
            let skip = ahead.min(band.units);
            ahead -= skip;
            let take = units.min(band.units - skip);
            worth += take * band.value;
            units -= take;
        }
        worth
    }

    /// Takes `units` off the room, dearest band first.
    pub(crate) fn take(&mut self, cell: usize, mut units: i64) {
        let Some(at) = self.slot.get(cell).copied().filter(|&at| at != NONE) else {
            return;
        };
        for band in &mut self.rooms[at as usize].1 {
            let take = units.min(band.units);
            band.units -= take;
            units -= take;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lack(units: i64, cap: i64) -> FacilityLack {
        FacilityLack {
            cell: 3,
            units,
            room: units,
            cap,
        }
    }

    #[test]
    fn value_never_exceeds_the_caps_nor_counts_units_beyond_the_lack() {
        let mut rng = fes_core::DetRandom::new(11);
        for _ in 0..500 {
            let lacks: Vec<FacilityLack> = (0..rng.next_int(5))
                .map(|_| lack(i64::from(rng.next_int(50)), i64::from(rng.next_int(70))))
                .collect();
            let charge = i64::from(rng.next_int(5));
            let mut rooms = ConsignRooms::default();
            rooms.add(3, &lacks, |cap| cap - charge);
            let lacked: i64 = lacks.iter().map(|l| l.units).sum();
            let top = lacks.iter().map(|l| l.cap).max().unwrap_or(0);
            assert!(rooms.units(3) <= lacked);
            assert!(rooms.unit_value(3) <= top);
            let units = i64::from(rng.next_int(200));
            let worth = rooms.value(3, 0, units);
            assert!(worth <= units.min(lacked) * top, "within the caps");
            assert_eq!(
                rooms.value(3, rooms.units(3), units),
                0,
                "nothing past the lack"
            );
            let before = rooms.units(3);
            rooms.take(3, units);
            assert_eq!(rooms.units(3), (before - units).max(0));
        }
    }

    #[test]
    fn dearest_band_first_and_clear_forgets() {
        let mut rooms = ConsignRooms::default();
        rooms.add(3, &[lack(5, 10), lack(4, 30)], |cap| cap - 1);
        assert_eq!(rooms.unit_value(3), 29);
        assert_eq!(rooms.value(3, 0, 6), 4 * 29 + 2 * 9);
        rooms.take(3, 4);
        assert_eq!(rooms.unit_value(3), 9);
        rooms.clear();
        assert_eq!((rooms.units(3), rooms.unit_value(3)), (0, 0));
    }
}
