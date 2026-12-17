use super::{LotBook, LotFill};
use crate::agents::OrderTable;
use crate::context::SimContext;
use crate::error::SimError;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};

/// Legacy units are taken off the shelf. Named units stay in their original lot until collection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Reservation {
    legacy: i32,
    fills: Vec<LotFill>,
}

fn retain_backed_units(fills: &mut Vec<LotFill>, sequence: u64, remaining: &mut i32) {
    if let Some(fill) = fills.iter_mut().find(|f| f.sequence == sequence) {
        fill.units = fill.units.min(*remaining);
        *remaining -= fill.units;
        fills.retain(|f| f.units > 0);
    }
}

impl LotBook {
    pub(super) fn lot(&self, cell: usize, sequence: u64) -> Option<LotFill> {
        let lots = &self.cells.get(&cell)?.entries;
        let i = lots
            .binary_search_by_key(&sequence, |lot| lot.sequence)
            .ok()?;
        Some(lots[i].fill(self.custody.get(&cell)))
    }

    pub(super) fn cell_reservations(&self, cell: usize) -> impl Iterator<Item = &LotFill> {
        self.reservations
            .range((cell, 0)..=(cell, usize::MAX))
            .flat_map(|(_, reservation)| &reservation.fills)
    }

    pub(super) fn held_units(&self, cell: usize, sequence: u64) -> i32 {
        if self.reservations.is_empty() && self.pledges.is_empty() {
            return 0;
        }
        self.cell_reservations(cell)
            .chain(self.cell_pledges(cell))
            .filter(|lot| lot.sequence == sequence)
            .map(|lot| lot.units)
            .sum()
    }

    pub(super) fn reserved_total(&self, cell: usize) -> i32 {
        if self.reservations.is_empty() && self.pledges.is_empty() {
            return 0;
        }
        self.cell_reservations(cell)
            .chain(self.cell_pledges(cell))
            .map(|lot| lot.units)
            .sum()
    }

    pub(crate) fn reserve_order(
        &mut self,
        cell: usize,
        row: usize,
        legacy: i32,
        mut fills: Vec<LotFill>,
    ) {
        if !fills.is_empty() {
            for fill in &mut fills {
                assert!(
                    fill.agency.is_none(),
                    "ordinary orders cannot hold agency custody"
                );
                fill.basis = None;
                fill.basis_currency = None;
            }
            assert!(self
                .reservations
                .insert((cell, row), Reservation { legacy, fills })
                .is_none());
        }
    }

    pub(crate) fn release_order(
        &mut self,
        cell: usize,
        row: usize,
        quantity: i32,
    ) -> (i32, Vec<LotFill>) {
        self.reservations.remove(&(cell, row)).map_or_else(
            || (quantity, Vec::new()),
            |mut r| {
                for fill in &mut r.fills {
                    *fill = self.lot(cell, fill.sequence).unwrap().allocate(fill.units);
                }
                (r.legacy, r.fills)
            },
        )
    }

    pub(crate) fn move_order(&mut self, cell: usize, last: usize, row: usize) {
        if let Some(reservation) = self.reservations.remove(&(cell, last)) {
            assert!(self.reservations.insert((cell, row), reservation).is_none());
        }
    }

    pub(super) fn adjust_reservations_after_loss(&mut self, cell: usize, losses: &[LotFill]) {
        for loss in losses {
            let mut remaining = self.lot(cell, loss.sequence).map_or(0, |lot| lot.units);
            for (_, reservation) in self.reservations.range_mut((cell, 0)..=(cell, usize::MAX)) {
                retain_backed_units(&mut reservation.fills, loss.sequence, &mut remaining);
            }
            for id in self.pledges_by_cell.get(&cell).into_iter().flatten() {
                let pledge = self.pledges.get_mut(id).unwrap();
                retain_backed_units(&mut pledge.fills, loss.sequence, &mut remaining);
            }
        }
    }

    fn validate_ready_orders(&self, o: &OrderTable) -> Result<(), SimError> {
        for row in 0..o.count() {
            if o.ready_turn[row] >= 0
                && self
                    .reservations
                    .get(&(o.cell[row] as usize, row))
                    .is_none_or(|r| r.legacy != 0)
            {
                return Err(SimError::Invalid(format!("Legacy order {row} holds anonymous stock; its seller cannot be identified. Use a save with titled inventory.")));
            }
        }
        Ok(())
    }

    pub(super) fn validate_orders(&self, ctx: &SimContext) -> Result<(), SimError> {
        let orders = ctx.world.try_get::<OrderTable>();
        if let Some(o) = orders {
            self.validate_ready_orders(o)?;
        }
        for (&(cell, row), reservation) in &self.reservations {
            let reserved = i64::from(reservation.legacy)
                + reservation
                    .fills
                    .iter()
                    .map(|lot| i64::from(lot.units))
                    .sum::<i64>();
            let valid = orders.is_some_and(|o| {
                o.cell.get(row) == Some(&(cell as i32))
                    && o.ready_turn.get(row).is_some_and(|&turn| turn >= 0)
                    && o.quantity
                        .get(row)
                        .is_some_and(|&qty| i64::from(qty) >= reserved)
            });
            if !valid {
                return Err(SimError::Invalid(format!(
                    "Invalid reservation for order {row} in cell {cell}."
                )));
            }
        }
        Ok(())
    }

    pub(crate) fn write_reservations(&self, w: &mut DotNetWriter<Vec<u8>>) {
        w.write_u32(self.reservations.len() as u32).unwrap();
        for (&(cell, row), reservation) in &self.reservations {
            w.write_u32(cell as u32).unwrap();
            w.write_u32(row as u32).unwrap();
            w.write_i32(reservation.legacy).unwrap();
            w.write_u32(reservation.fills.len() as u32).unwrap();
            for fill in &reservation.fills {
                w.write_u64(fill.sequence).unwrap();
                w.write_i32(fill.units).unwrap();
            }
        }
    }

    pub(super) fn read_reservations(
        &mut self,
        r: &mut DotNetReader,
        cell_count: usize,
    ) -> Result<(), IoError> {
        let count = r.read_u32()? as usize;
        if count > r.remaining() / 16 {
            return Err(IoError::InvalidLength);
        }
        for _ in 0..count {
            let cell = r.read_u32()? as usize;
            let row = r.read_u32()? as usize;
            let legacy = r.read_i32()?;
            let n = r.read_u32()? as usize;
            if cell >= cell_count
                || legacy < 0
                || n > r.remaining() / 12
                || self.reservations.contains_key(&(cell, row))
            {
                return Err(IoError::InvalidLength);
            }
            let fills = self.read_order_fills(r, cell, n)?;
            self.reservations
                .insert((cell, row), Reservation { legacy, fills });
        }
        Ok(())
    }
    fn read_order_fills(
        &self,
        r: &mut DotNetReader,
        cell: usize,
        n: usize,
    ) -> Result<Vec<LotFill>, IoError> {
        let mut fills = Vec::with_capacity(n);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..n {
            let seq = r.read_u64()?;
            let units = r.read_i32()?;
            let lot = self.lot(cell, seq).ok_or(IoError::InvalidLength)?;
            if lot.agency.is_some()
                || !seen.insert(seq)
                || !(1..=lot.units - self.held_units(cell, seq)).contains(&units)
            {
                return Err(IoError::InvalidLength);
            }
            fills.push(LotFill {
                units,
                basis: None,
                basis_currency: None,
                ..lot
            });
        }
        Ok(fills)
    }
}

impl LotBook {
    /// `units(cell) - owned_by(cell, buyer)` in one walk of the cell's lots: the custody map,
    /// the held units and the lots are each looked up once instead of once per lot and query.
    pub fn available_to(&self, cell: usize, buyer: crate::stats::Account) -> i32 {
        let custody = self.custody.get(&cell);
        let fast = self.foreign_sales.is_empty() && custody.is_none();
        let lots = self
            .cells
            .get(&cell)
            .filter(|lots| !lots.entries.is_empty());
        if !fast && lots.is_none() {
            // Both sums run over no lot.
            #[cfg(feature = "testing")]
            assert_eq!(
                self.units(cell) - self.owned_by(cell, buyer),
                0,
                "empty cell {cell}"
            );
            return 0;
        }
        let held: Vec<(u64, i32)> = if self.reservations.is_empty() && self.pledges.is_empty() {
            Vec::new()
        } else {
            self.cell_reservations(cell)
                .chain(self.cell_pledges(cell))
                .map(|lot| (lot.sequence, lot.units))
                .collect()
        };
        let held_of = |sequence: u64| -> i32 {
            held.iter()
                .filter(|&&(at, _)| at == sequence)
                .map(|&(_, units)| units)
                .sum()
        };
        let (mut units, mut owned) = (0i32, 0i32);
        if fast {
            units = self.physical_units(cell) - held.iter().map(|&(_, units)| units).sum::<i32>();
        }
        if let Some(lots) = lots {
            for lot in &lots.entries {
                let free = custody.is_none_or(|entries| !entries.contains_key(&lot.sequence));
                if !free {
                    continue;
                }
                let local = !fast && !self.foreign_sales.contains(&(cell, lot.owner));
                let mine = lot.owner == buyer;
                if !local && !mine {
                    continue;
                }
                let left = lot.units - held_of(lot.sequence);
                if local {
                    units += left;
                }
                if mine {
                    owned += left;
                }
            }
        }
        #[cfg(feature = "testing")]
        assert_eq!(
            units - owned,
            self.units(cell) - self.owned_by(cell, buyer),
            "units of cell {cell} available to {buyer:?}"
        );
        units - owned
    }
}
