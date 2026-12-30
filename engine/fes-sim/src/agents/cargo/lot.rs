//! One physical lot of a hold: its cost, its way, its owner, and its bytes.
use crate::agents::intermediation::state::Wire;
use crate::agents::receipts::{read_tag, ReceiptTag};
use crate::economy::markets::{InventoryBasis, LotFill, LotMark, SEALED};
use crate::stats::Account;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CargoLot {
    pub units: i32,
    pub basis: Option<InventoryBasis>,
    pub basis_currency: Option<i32>,
    pub(super) origin: Option<CargoOrigin>,
    pub(crate) title: Option<(Account, Option<i32>)>,
    pub(super) replacement: bool,
    /// Set on units bought in this turn's input window; cleared at the end of the turn.
    pub receipt: Option<ReceiptTag>,
    /// Bought where the good was on order: it fills no request, wherever it is kept meanwhile.
    pub on_order: bool,
    pub mark: Option<LotMark>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CargoOrigin {
    Loaded(i32),
    Dispatched(i32),
    DispatchedUnknown,
}

impl CargoLot {
    pub(crate) fn new(units: i32, basis: Option<InventoryBasis>) -> Self {
        Self {
            units,
            basis,
            basis_currency: None,
            origin: None,
            title: None,
            replacement: false,
            receipt: None,
            on_order: false,
            mark: None,
        }
    }

    pub(crate) fn with_receipt(self, receipt: Option<ReceiptTag>) -> Self {
        Self { receipt, ..self }
    }

    pub(crate) fn bought_on_order(self, on_order: bool) -> Self {
        Self { on_order, ..self }
    }

    /// With the seal the goods had before.
    pub(crate) fn sealed(self, mark: Option<LotMark>) -> Self {
        Self { mark, ..self }
    }

    /// Units with nothing on record: no cost, no way, no owner, no purchase.
    pub(super) fn is_plain(&self) -> bool {
        *self == Self::new(self.units, None)
    }

    pub(crate) fn in_currency(
        units: i32,
        basis: Option<InventoryBasis>,
        currency: Option<i32>,
    ) -> Self {
        Self {
            basis_currency: basis.and(currency),
            ..Self::new(units, basis)
        }
    }

    /// The goods of a shelf lot, off the shelf.
    pub(crate) fn of(fill: LotFill) -> Self {
        Self::in_currency(fill.units, fill.basis, fill.basis_currency).sealed(fill.mark)
    }

    /// What was bought at one price out of lots of these units and seals: a lot for each seal, the
    /// units without one first.
    pub(crate) fn by_seal(
        mut self,
        sold: impl IntoIterator<Item = (i32, Option<LotMark>)>,
    ) -> Vec<Self> {
        let mut units = BTreeMap::new();
        for (part, mark) in sold {
            *units.entry(mark).or_insert(0) += part;
        }
        debug_assert_eq!(units.values().sum::<i32>(), self.units);
        let parts = units.into_iter().map(|(mark, units)| {
            let part = self.allocate(units);
            self = self.without(part);
            part.sealed(mark)
        });
        parts.collect()
    }

    pub(crate) fn loaded(units: i32, basis: Option<InventoryBasis>, node: i32) -> Self {
        Self {
            origin: Some(CargoOrigin::Loaded(node)),
            ..Self::new(units, basis)
        }
    }

    pub(crate) fn freight_source(self) -> Option<i32> {
        match self.origin {
            Some(CargoOrigin::Dispatched(node)) => Some(node),
            Some(CargoOrigin::DispatchedUnknown) => Some(crate::stats::freight::UNKNOWN_SOURCE),
            _ => None,
        }
    }

    /// What is left of the lot once `part`, allocated from it, is gone.
    pub(crate) fn without(self, part: Self) -> Self {
        let mut left = self;
        left.units -= part.units;
        if let (Some(cost), Some(taken)) = (&mut left.basis, part.basis) {
            cost.subtract(taken);
        }
        left
    }

    pub(crate) fn allocate(self, units: i32) -> Self {
        Self {
            units,
            basis: self.basis.map(|cost| cost.allocate(units, self.units)),
            ..self
        }
    }
}

/// The mark of goods bought where they were on order, beside the origin in one byte.
const ON_ORDER: u8 = 0x80;

pub(super) fn write_lot(w: &mut DotNetWriter<Vec<u8>>, lot: &CargoLot) {
    w.write_i32(lot.units).unwrap();
    InventoryBasis::write(lot.basis, w);
    let (tag, node) = match lot.origin {
        None => (0, None),
        Some(CargoOrigin::Loaded(node)) => (1, Some(node)),
        Some(CargoOrigin::Dispatched(node)) => (2, Some(node)),
        Some(CargoOrigin::DispatchedUnknown) => (3, None),
    };
    let on_order = if lot.on_order { ON_ORDER } else { 0 };
    w.write_u8(tag | on_order | LotMark::bit(lot.mark)).unwrap();
    if let Some(node) = node {
        w.write_i32(node).unwrap();
    }
    LotMark::write(lot.mark, w);
    if lot.basis.is_some() {
        w.write_i32(lot.basis_currency.unwrap_or(-1)).unwrap();
    }
}

/// A lot kept outside a hold. Its holder's record names the owner.
impl Wire for CargoLot {
    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        debug_assert!(self.title.is_none() && self.receipt.is_none());
        write_lot(w, self);
    }

    fn read(r: &mut DotNetReader) -> Result<Self, IoError> {
        let units = r.read_i32()?;
        if units <= 0 {
            return Err(IoError::InvalidLength);
        }
        read_body(r, 4, units, ON_ORDER | SEALED)
    }
}

type Way = (Option<CargoOrigin>, bool, Option<LotMark>);

/// The origin and the marks of a lot whose byte may hold `bits`; every other bit is refused.
fn read_origin(r: &mut DotNetReader, bits: u8) -> Result<Way, IoError> {
    let byte = r.read_u8()?;
    let origin = match byte & !bits {
        0 => None,
        3 => Some(CargoOrigin::DispatchedUnknown),
        tag @ (1 | 2) => {
            let node = r.read_i32()?;
            if node < 0 {
                return Err(IoError::InvalidLength);
            }
            Some(if tag == 1 {
                CargoOrigin::Loaded(node)
            } else {
                CargoOrigin::Dispatched(node)
            })
        }
        _ => return Err(IoError::InvalidLength),
    };
    Ok((origin, byte & ON_ORDER != 0, LotMark::read(byte, r)?))
}

pub(super) fn read_lot(
    r: &mut DotNetReader,
    version: i32,
    units: i32,
) -> Result<CargoLot, IoError> {
    let bits = if version >= 6 {
        ON_ORDER | SEALED
    } else {
        ON_ORDER
    };
    let lot = read_body(r, version, units, bits)?;
    let receipt = if version >= 5 { read_tag(r)? } else { None };
    Ok(lot.with_receipt(receipt))
}

fn read_body(
    r: &mut DotNetReader,
    version: i32,
    units: i32,
    bits: u8,
) -> Result<CargoLot, IoError> {
    let basis = InventoryBasis::read(r)?;
    let (origin, on_order, mark) = if version == 2 {
        (None, false, None)
    } else {
        read_origin(r, bits)?
    };
    let basis_currency = if version >= 4 && basis.is_some() {
        InventoryBasis::read_currency(r)?
    } else {
        None
    };
    Ok(CargoLot {
        basis_currency,
        origin,
        on_order,
        mark,
        ..CargoLot::new(units, basis)
    })
}
