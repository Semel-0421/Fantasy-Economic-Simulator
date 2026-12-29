//! The seal of a protected name on a lot (regional guilds design 8.4, PN3). It stays through every
//! owner and store until the goods are used up or the name is lost.
use super::{LotBook, MarketStore};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::ops::Range;

/// The row of the name in `GuildBooks::names`, and the workshop that made the goods.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LotMark {
    pub name: u16,
    pub maker: i32,
}

/// Says in the byte of a lot's owner or origin that a `LotMark` follows.
pub(crate) const SEALED: u8 = 0x40;

impl LotMark {
    /// The bit for the byte before; `write` puts the mark after it.
    pub(crate) fn bit(mark: Option<Self>) -> u8 {
        if mark.is_some() {
            SEALED
        } else {
            0
        }
    }

    pub(crate) fn write(mark: Option<Self>, w: &mut DotNetWriter<Vec<u8>>) {
        if let Some(mark) = mark {
            w.write_i32(i32::from(mark.name)).unwrap();
            w.write_i32(mark.maker).unwrap();
        }
    }

    /// Where no byte before has room for the bit.
    pub(crate) fn write_alone(mark: Option<Self>, w: &mut DotNetWriter<Vec<u8>>) {
        w.write_u8(Self::bit(mark)).unwrap();
        Self::write(mark, w);
    }

    pub(crate) fn read_alone(r: &mut DotNetReader) -> Result<Option<Self>, IoError> {
        match r.read_u8()? {
            byte @ (0 | SEALED) => Self::read(byte, r),
            _ => Err(IoError::InvalidLength),
        }
    }

    /// The mark that follows a byte with this bit.
    pub(crate) fn read(byte: u8, r: &mut DotNetReader) -> Result<Option<Self>, IoError> {
        if byte & SEALED == 0 {
            return Ok(None);
        }
        let name = u16::try_from(r.read_i32()?).map_err(|_| IoError::InvalidLength)?;
        let maker = r.read_i32()?;
        let mark = (maker >= 0).then_some(Self { name, maker });
        mark.map(Some).ok_or(IoError::InvalidLength)
    }
}

/// Takes the seals of the names off that `lost` tells.
pub(crate) fn unseal(mark: &mut Option<LotMark>, lost: impl Fn(u16) -> bool) {
    if mark.is_some_and(|mark| lost(mark.name)) {
        *mark = None;
    }
}

impl LotBook {
    /// Puts the mark a lot had before on the lot that came to the cell last.
    pub(crate) fn seal_last(&mut self, cell: usize, mark: Option<LotMark>) {
        if mark.is_none() {
            return;
        }
        let lots = self.cells.get_mut(&cell).expect("a cell with a lot");
        lots.entries.last_mut().expect("a cell with a lot").mark = mark.into();
    }

    /// Whether a lot of the cell has a seal.
    pub(super) fn has_seals(&self, cell: usize) -> bool {
        let lots = self.cells.get(&cell);
        lots.is_some_and(|lots| lots.entries.iter().any(|lot| lot.mark.get().is_some()))
    }
}

impl MarketStore {
    /// `LotBook::seal_last`.
    pub(crate) fn seal_last(&mut self, cell: usize, mark: Option<LotMark>) {
        self.lots.seal_last(cell, mark);
    }

    /// The cells of a range with a seal on their shelves, in order.
    pub(crate) fn sealed_cells(&self, cells: Range<usize>) -> Vec<usize> {
        let stocked = self.lots.cells.range(cells).map(|(&cell, _)| cell);
        stocked.filter(|&cell| self.lots.has_seals(cell)).collect()
    }

    /// Every seal on a shelf, with the good it is on.
    pub(crate) fn seals(&self) -> impl Iterator<Item = (i32, LotMark)> + '_ {
        let lots = self.lots.cells.iter();
        lots.flat_map(|(&cell, lots)| {
            let good = self.cell_good[cell];
            let marks = lots.entries.iter().filter_map(|lot| lot.mark.get());
            marks.map(move |mark| (good, mark))
        })
    }

    pub(crate) fn unseal(&mut self, lost: impl Fn(u16) -> bool) {
        let lots = self.lots.cells.values_mut();
        let entries = lots.flat_map(|lots| &mut lots.entries);
        for lot in entries {
            let mut mark = lot.mark.get();
            unseal(&mut mark, &lost);
            lot.mark = mark.into();
        }
        self.lots.unseal_holds(&lost);
    }
}

#[cfg(test)]
#[path = "mark_tests.rs"]
mod tests;
