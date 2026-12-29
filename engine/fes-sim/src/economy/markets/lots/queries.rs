//! Per-cell unit queries. Each reads the cell's custody, foreign sales and holds once per call
//! instead of once per lot; the answers equal the per-lot walks kept as testing references.
//! A buyer sees every unit no order reserves: a pledge is a lien, not a lock. An owner may take
//! back or pledge only what is neither reserved nor pledged.
use super::{is_sovereign, CellCustody, LotBook, LotFill, MarketStore};
use crate::stats::Account;

/// A cell's reservation and pledge fills as (sequence, units), read once.
#[derive(Default)]
pub(super) struct Holds {
    reserved: Vec<(u64, i32)>,
    pledged: Vec<(u64, i32)>,
}

impl Holds {
    fn of(fills: &[(u64, i32)], sequence: u64) -> i32 {
        fills
            .iter()
            .filter(|&&(at, _)| at == sequence)
            .map(|&(_, units)| units)
            .sum()
    }

    /// Whether an order or a bill holds units of the lot.
    pub(super) fn names(&self, sequence: u64) -> bool {
        let mut held = self.reserved.iter().chain(&self.pledged);
        held.any(|&(at, _)| at == sequence)
    }

    /// The units of a lot a buyer may take.
    pub(super) fn on_offer(&self, sequence: u64, units: i32) -> i32 {
        units - Self::of(&self.reserved, sequence)
    }

    /// The units of a lot its owner may take. A reservation and a pledge may overlap.
    pub(super) fn free(&self, sequence: u64, units: i32) -> i32 {
        (self.on_offer(sequence, units) - Self::of(&self.pledged, sequence)).max(0)
    }
}

impl MarketStore {
    /// Lots that arrive from now on are this week's output.
    pub(crate) fn open_output(&mut self) {
        self.output_start = Some(self.lots.next_sequence);
    }

    /// What is left of the week's output is stock like any other.
    pub(crate) fn close_output(&mut self) {
        self.output_start = None;
    }

    /// What is left on offer of the lots that the facilities `maker` accepts put on this shelf this
    /// week.
    pub(crate) fn output_of_week(&self, cell: usize, maker: impl Fn(i32) -> bool) -> Vec<LotFill> {
        let made = |lot: &LotFill| {
            let Account::Facility(facility) = lot.owner else {
                return false;
            };
            self.output_start.is_some_and(|start| lot.sequence >= start)
                && lot.agency.is_none()
                && self.lots.local_sale(cell, lot.owner)
                && maker(facility)
        };
        self.lots
            .select(cell, i32::MAX, self.lots.next_sequence, made)
    }
}

impl LotBook {
    /// Empty (no allocation) when nothing in the cell is held.
    pub(super) fn cell_holds(&self, cell: usize) -> Holds {
        let held = |lot: &LotFill| (lot.sequence, lot.units);
        Holds {
            reserved: self.cell_reservations(cell).map(held).collect(),
            pledged: self.cell_pledges(cell).map(held).collect(),
        }
    }

    /// True when no owner of this cell is reserved for foreign settlement: every lot is local.
    pub(super) fn all_local(&self, cell: usize) -> bool {
        self.foreign_sales
            .range((cell, Account::Households(i32::MIN))..)
            .next()
            .is_none_or(|&(at, _)| at != cell)
    }

    pub(super) fn local_sale(&self, cell: usize, owner: Account) -> bool {
        !self.foreign_sales.contains(&(cell, owner))
    }

    /// Units of `owner` that are reserved or pledged.
    pub(crate) fn held_by(&self, cell: usize, owner: Account) -> i32 {
        self.cell_reservations(cell)
            .chain(self.cell_pledges(cell))
            .filter(|lot| lot.owner == owner)
            .map(|lot| lot.units)
            .sum()
    }

    /// Every unit titled to `owner` without agency, free or not.
    pub(crate) fn titled_to(&self, cell: usize, owner: Account) -> i64 {
        i64::from(self.owned_by(cell, owner)) + i64::from(self.held_by(cell, owner))
    }

    pub fn owned_by(&self, cell: usize, owner: Account) -> i32 {
        let units = self.cells.get(&cell).map_or(0, |lots| {
            let custody = self.custody.get(&cell);
            let holds = self.cell_holds(cell);
            lots.entries
                .iter()
                .filter(|lot| {
                    lot.owner == owner
                        && custody.is_none_or(|entries| !entries.contains_key(&lot.sequence))
                })
                .map(|lot| holds.free(lot.sequence, lot.units))
                .sum()
        });
        #[cfg(feature = "testing")]
        assert_eq!(
            units,
            self.free_units_reference(cell, owner),
            "owned_by of cell {cell}"
        );
        units
    }

    /// Sum of the units on offer in the lots `eligible` accepts. Its flag is true when every lot of the
    /// cell is a local sale, so callers may skip the per-owner foreign check.
    pub(super) fn units_where(
        &self,
        cell: usize,
        eligible: impl Fn(&LotFill, bool) -> bool,
    ) -> i32 {
        self.cells.get(&cell).map_or(0, |lots| {
            let custody = self.custody.get(&cell);
            let all_local = self.all_local(cell);
            let holds = self.cell_holds(cell);
            lots.entries
                .iter()
                .map(|lot| lot.fill(custody))
                .filter(|lot| eligible(lot, all_local))
                .map(|lot| holds.on_offer(lot.sequence, lot.units))
                .sum()
        })
    }

    fn units_of_free_lots(
        &self,
        cell: usize,
        all_local: bool,
        custody: Option<&CellCustody>,
    ) -> i32 {
        self.cells.get(&cell).map_or(0, |lots| {
            let holds = self.cell_holds(cell);
            lots.entries
                .iter()
                .filter(|lot| {
                    custody.is_none_or(|entries| !entries.contains_key(&lot.sequence))
                        && !is_sovereign(lot.owner)
                        && (all_local || self.local_sale(cell, lot.owner))
                })
                .map(|lot| holds.on_offer(lot.sequence, lot.units))
                .sum()
        })
    }

    pub fn units(&self, cell: usize) -> i32 {
        let all_local = self.all_local(cell);
        let custody = self.custody.get(&cell);
        // Reservations only name lots of their own cell, so with every lot free and local the
        // cell's total minus them is the per-lot sum.
        let units = if all_local && custody.is_none() && !self.has_sovereign(cell) {
            self.physical_units(cell) - self.reserved_total(cell)
        } else {
            self.units_of_free_lots(cell, all_local, custody)
        };
        #[cfg(feature = "testing")]
        assert_eq!(units, self.units_reference(cell), "units of cell {cell}");
        units
    }

    /// `available_to` with no list of the cell's reservations when every lot is free and local: the
    /// cell's total less its reserved total, less the buyer's own lots less theirs. The same
    /// sums in the same order; other cells take `available_to` itself.
    pub fn available_to_lean(&self, cell: usize, buyer: Account) -> i32 {
        if !self.all_local(cell) || self.custody.contains_key(&cell) || self.has_sovereign(cell) {
            return self.available_to(cell, buyer);
        }
        let lots = self.cells.get(&cell);
        let units = lots.map_or(0, |lots| lots.units) - self.reserved_total(cell);
        let owned: i32 = lots.map_or(0, |lots| {
            lots.entries
                .iter()
                .filter(|lot| lot.owner == buyer)
                .map(|lot| lot.units - self.reserved_units(cell, lot.sequence))
                .sum()
        });
        #[cfg(feature = "testing")]
        assert_eq!(
            units - owned,
            self.available_to(cell, buyer),
            "lean units of cell {cell} available to {buyer:?}"
        );
        units - owned
    }

    pub(crate) fn units_before(&self, cell: usize, cutoff: u64) -> i32 {
        let units = self.cells.get(&cell).map_or(0, |lots| {
            let custody = self.custody.get(&cell);
            let all_local = self.all_local(cell);
            let holds = self.cell_holds(cell);
            lots.entries
                .iter()
                .take_while(|lot| lot.sequence < cutoff)
                .filter(|lot| {
                    custody.is_none_or(|entries| !entries.contains_key(&lot.sequence))
                        && !is_sovereign(lot.owner)
                        && (all_local || self.local_sale(cell, lot.owner))
                })
                .map(|lot| holds.on_offer(lot.sequence, lot.units))
                .sum()
        });
        #[cfg(feature = "testing")]
        assert_eq!(
            units,
            self.units_before_reference(cell, cutoff),
            "units of cell {cell} before {cutoff}"
        );
        units
    }
}

/// The per-lot walks these queries replaced, kept for the testing shadow asserts.
#[cfg(feature = "testing")]
impl LotBook {
    pub(super) fn units_where_reference(
        &self,
        cell: usize,
        eligible: impl Fn(&LotFill) -> bool,
    ) -> i32 {
        self.cells.get(&cell).map_or(0, |lots| {
            let custody = self.custody.get(&cell);
            lots.entries
                .iter()
                .map(|lot| lot.fill(custody))
                .filter(|lot| eligible(lot))
                .map(|lot| lot.units - self.reserved_units(cell, lot.sequence))
                .sum()
        })
    }

    fn free_units_reference(&self, cell: usize, owner: Account) -> i32 {
        self.cells.get(&cell).map_or(0, |lots| {
            let custody = self.custody.get(&cell);
            lots.entries
                .iter()
                .map(|lot| lot.fill(custody))
                .filter(|lot| lot.owner == owner && lot.agency.is_none())
                .map(|lot| self.free_units(cell, &lot))
                .sum()
        })
    }

    fn units_reference(&self, cell: usize) -> i32 {
        self.units_where_reference(cell, |lot| {
            lot.agency.is_none() && !is_sovereign(lot.owner) && self.local_sale(cell, lot.owner)
        })
    }

    fn units_before_reference(&self, cell: usize, cutoff: u64) -> i32 {
        self.cells.get(&cell).map_or(0, |lots| {
            let custody = self.custody.get(&cell);
            lots.entries
                .iter()
                .take_while(|lot| lot.sequence < cutoff)
                .filter(|lot| {
                    custody.is_none_or(|entries| !entries.contains_key(&lot.sequence))
                        && !is_sovereign(lot.owner)
                        && self.local_sale(cell, lot.owner)
                })
                .map(|lot| lot.units - self.reserved_units(cell, lot.sequence))
                .sum()
        })
    }
}
