//! Which eras a load means (era change L1, L2).
use crate::database::with_map;
use crate::tables::Tables;
use crate::{DataError, DataSource, MapDef};
use fes_core::det::det_hash::combine;

/// The last era of the data files.
pub(crate) const ERAS: u8 = 4;

/// The era in use in week 0 and the last one held: `1 <= start <= last <= 4`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EraSpan {
    pub start: u8,
    pub last: u8,
}

impl EraSpan {
    pub const FIRST: Self = Self { start: 1, last: 1 };

    fn all() -> impl Iterator<Item = Self> {
        (1..=ERAS).flat_map(|start| (start..=ERAS).map(move |last| Self { start, last }))
    }

    pub(crate) fn check(self) -> Result<Self, DataError> {
        let Self { start, last } = self;
        if start < 1 || last < start || last > ERAS {
            return Err(DataError::Format(format!(
                "eras must be 1 to {ERAS} and in order, not {start} to {last}."
            )));
        }
        Ok(self)
    }

    /// The content hash of a load. The first era alone hashes the files as they are; the others
    /// add their last era, and the era in use where it is an earlier one.
    pub(crate) fn hash(self, hashes: [u64; ERAS as usize]) -> u64 {
        let files = hashes[self.start as usize - 1];
        if self == Self::FIRST {
            return files;
        }
        let held = combine(files, u64::from(self.last));
        if self.start == self.last {
            return held;
        }
        combine(held, u64::from(self.start))
    }

    /// The span whose definitions and map give this data hash (that of a save header).
    pub fn of_hash(source: &dyn DataSource, hash: u64) -> Option<Self> {
        let hashes = Tables::read(source, 1).ok()?.hashes;
        let map = MapDef::load(source).ok()?.compute_hash();
        Self::all().find(|span| with_map(span.hash(hashes), map) == hash)
    }
}
