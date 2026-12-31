//! One lot of a shelf: its stored record, its bytes, and the part of it that a buyer picks.
use super::{decode_owner, owner_key, sovereign, InventoryBasis, LotMark, SEALED};
use crate::stats::Account;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::BTreeMap;

/// Part of a lot selected at its persisted arrival sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LotFill {
    pub sequence: u64,
    pub owner: Account,
    pub units: i32,
    pub intake_price: i32,
    pub basis: Option<InventoryBasis>,
    pub basis_currency: Option<i32>,
    pub agency: Option<ShelfCustody>,
    /// Goods the player bought where they were on order (`CargoLot::on_order`).
    pub on_order: bool,
    pub mark: Option<LotMark>,
}

/// The signed agency and its custodian. The lot's owner remains the consignor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShelfCustody {
    pub contract: i32,
    pub custodian: Account,
}

impl ShelfCustody {
    pub(super) fn read_lot(
        r: &mut DotNetReader,
        owner: Account,
        version: i32,
    ) -> Result<Option<Self>, IoError> {
        if version < 12 || !r.read_bool()? {
            return Ok(None);
        }
        let contract = r.read_i32()?;
        let custodian = decode_owner(r.read_u8()?, r.read_i32()?)?;
        if contract < 0 || custodian == owner {
            return Err(IoError::InvalidLength);
        }
        Ok(Some(Self {
            contract,
            custodian,
        }))
    }

    pub(super) fn write_lot(custody: Option<Self>, w: &mut DotNetWriter<Vec<u8>>, version: i32) {
        if version < 12 {
            return;
        }
        w.write_bool(custody.is_some()).unwrap();
        if let Some(agency) = custody {
            let (tag, id) = owner_key(agency.custodian).expect("a valid custodian");
            w.write_i32(agency.contract).unwrap();
            w.write_u8(tag).unwrap();
            w.write_i32(id).unwrap();
        }
    }
}

impl LotFill {
    pub(crate) fn sale_cost(self) -> Option<(i32, i64)> {
        self.basis_currency
            .zip(self.basis.and_then(InventoryBasis::book_cost))
    }

    /// What is left once `units` went off, with their share of the cost; `None` when nothing is.
    pub(crate) fn without(self, units: i32) -> Option<Self> {
        let mut left = Self {
            units: self.units - units,
            ..self
        };
        if let (Some(basis), Some(gone)) = (&mut left.basis, self.allocate(units).basis) {
            basis.subtract(gone);
        }
        (left.units > 0).then_some(left)
    }

    pub(crate) fn allocate(self, units: i32) -> Self {
        Self {
            units,
            basis: self.basis.map(|basis| basis.allocate(units, self.units)),
            ..self
        }
    }
}

// Most shelf stock has no agency contract. Keep its stored record compact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StoredLot {
    pub(super) sequence: u64,
    pub(super) owner: Account,
    pub(super) units: i32,
    pub(super) intake_price: i32,
    pub(super) basis: Option<InventoryBasis>,
    pub(super) basis_currency: KnownCurrency,
    pub(super) on_order: bool,
    pub(super) mark: StoredMark,
}

/// A currency or none, in one byte: -1 for none, as in a save.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct KnownCurrency(i8);

impl From<Option<i32>> for KnownCurrency {
    fn from(currency: Option<i32>) -> Self {
        Self(currency.map_or(-1, |c| i8::try_from(c).expect("few currencies")))
    }
}

impl KnownCurrency {
    /// One no world has is refused.
    pub(super) fn saved(currency: Option<i32>) -> Result<Self, IoError> {
        let is_known = currency.is_none_or(|c| i8::try_from(c).is_ok());
        is_known
            .then(|| currency.into())
            .ok_or(IoError::InvalidLength)
    }

    pub(super) fn get(self) -> Option<i32> {
        (self.0 >= 0).then_some(i32::from(self.0))
    }
}

/// A seal or none, in six bytes: maker -1 for none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(Rust, packed(2))]
pub(super) struct StoredMark {
    maker: i32,
    name: u16,
}

impl From<Option<LotMark>> for StoredMark {
    fn from(mark: Option<LotMark>) -> Self {
        Self {
            maker: mark.map_or(-1, |mark| mark.maker),
            name: mark.map_or(0, |mark| mark.name),
        }
    }
}

impl StoredMark {
    pub(super) fn get(self) -> Option<LotMark> {
        let Self { maker, name } = self;
        (maker >= 0).then_some(LotMark { name, maker })
    }
}

/// The mark `on_order`, beside the owner's kind in one byte.
const ON_ORDER: u8 = 0x80;

impl StoredLot {
    /// Only the player's goods carry a mark.
    pub(super) fn may_be_marked(owner: Account) -> bool {
        matches!(owner, Account::Player(_))
    }

    /// The owner and the marks out of the owner's kind and id; every other bit is refused, and the
    /// seal before version 16.
    pub(super) fn read_owner(
        r: &mut DotNetReader,
        version: i32,
    ) -> Result<(Account, bool, Option<LotMark>), IoError> {
        let (kind, id) = (r.read_u8()?, r.read_i32()?);
        let bits = if version >= 16 {
            ON_ORDER | SEALED
        } else {
            ON_ORDER
        };
        let (owner, on_order) = (decode_owner(kind & !bits, id)?, kind & ON_ORDER != 0);
        if on_order && !Self::may_be_marked(owner) {
            return Err(IoError::InvalidLength);
        }
        Ok((owner, on_order, LotMark::read(kind, r)?))
    }

    /// Ordinary buyers take the lower rank first: goods without a seal, and among each kind those
    /// of households.
    pub(super) fn rank(&self) -> u8 {
        2 * u8::from(self.mark.get().is_some()) + u8::from(!sovereign::first_rank(self.owner))
    }

    pub(super) fn pass_to(&mut self, owner: Account) {
        self.owner = owner;
        self.on_order &= Self::may_be_marked(owner);
    }

    pub(super) fn write(
        self,
        custody: Option<&CellCustody>,
        w: &mut DotNetWriter<Vec<u8>>,
        version: i32,
    ) {
        let (tag, id) = owner_key(self.owner).expect("a real goods owner");
        w.write_u64(self.sequence).unwrap();
        let on_order = if self.on_order { ON_ORDER } else { 0 };
        w.write_u8(tag | on_order | LotMark::bit(self.mark.get()))
            .unwrap();
        w.write_i32(id).unwrap();
        LotMark::write(self.mark.get(), w);
        w.write_i32(self.units).unwrap();
        w.write_i32(self.intake_price).unwrap();
        InventoryBasis::write(self.basis, w);
        if self.basis.is_some() {
            w.write_i32(i32::from(self.basis_currency.0)).unwrap();
        }
        ShelfCustody::write_lot(self.fill(custody).agency, w, version);
    }

    pub(super) fn fill(self, custody: Option<&CellCustody>) -> LotFill {
        LotFill {
            sequence: self.sequence,
            owner: self.owner,
            units: self.units,
            intake_price: self.intake_price,
            basis: self.basis,
            basis_currency: self.basis_currency.get(),
            agency: custody.and_then(|entries| entries.get(&self.sequence).copied()),
            on_order: self.on_order,
            mark: self.mark.get(),
        }
    }
}

pub(super) type CellCustody = BTreeMap<u64, ShelfCustody>;

#[cfg(test)]
#[path = "record_tests.rs"]
mod tests;
