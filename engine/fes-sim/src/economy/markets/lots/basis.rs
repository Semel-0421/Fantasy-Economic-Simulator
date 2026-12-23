use fes_core::io::{DotNetReader, DotNetWriter, IoError};

/// Total acquisition cost and any evidenced carrying cost of the controlling group, in local coins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryBasis {
    pub book: i64,
    pub group: Option<(i32, i64)>,
}

impl InventoryBasis {
    pub(crate) fn read_currency(r: &mut DotNetReader) -> Result<Option<i32>, IoError> {
        match r.read_i32()? {
            -1 => Ok(None),
            currency if currency >= 0 => Ok(Some(currency)),
            _ => Err(IoError::InvalidLength),
        }
    }
    /// Allocate a proportional integer cost. The units left in the lot retain any remainder.
    pub fn allocate(self, units: i32, from_units: i32) -> Self {
        self.allocate_quantity(i64::from(units), i64::from(from_units))
    }

    pub(crate) fn allocate_quantity(self, units: i64, from_units: i64) -> Self {
        assert!(from_units > 0 && (0..=from_units).contains(&units));
        let share = |cost| (i128::from(cost) * i128::from(units) / i128::from(from_units)) as i64;
        Self {
            book: share(self.book),
            group: self.group.map(|(id, cost)| (id, share(cost))),
        }
    }

    pub(crate) fn is_valid(self) -> bool {
        self.book >= 0 && self.group.is_none_or(|(id, cost)| id >= 0 && cost >= 0)
    }

    pub(crate) fn subtract(&mut self, allocated: Self) {
        self.book -= allocated.book;
        if let (Some((_, original)), Some((_, part))) = (&mut self.group, allocated.group) {
            *original -= part;
        }
    }

    pub(crate) fn write(basis: Option<Self>, w: &mut DotNetWriter<Vec<u8>>) {
        match basis {
            None => w.write_u8(0).unwrap(),
            Some(Self { book, group: None }) => {
                w.write_u8(1).unwrap();
                w.write_i64(book).unwrap();
            }
            Some(Self {
                book,
                group: Some((id, cost)),
            }) => {
                w.write_u8(2).unwrap();
                w.write_i64(book).unwrap();
                w.write_i32(id).unwrap();
                w.write_i64(cost).unwrap();
            }
        }
    }

    pub(crate) fn read(r: &mut DotNetReader) -> Result<Option<Self>, IoError> {
        let tag = r.read_u8()?;
        let basis = match tag {
            0 => return Ok(None),
            1 => Self {
                book: r.read_i64()?,
                group: None,
            },
            2 => Self {
                book: r.read_i64()?,
                group: Some((r.read_i32()?, r.read_i64()?)),
            },
            _ => return Err(IoError::InvalidLength),
        };
        if !basis.is_valid() {
            return Err(IoError::InvalidLength);
        }
        Ok(Some(basis))
    }
}
