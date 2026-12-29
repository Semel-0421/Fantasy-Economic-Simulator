use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use fes_core::Fx;

const UNKNOWN_BOOK_COST: i64 = -1;

/// The lots that carry a basis, with their position, owner and basis currency.
fn with_basis(
    entries: &mut [super::StoredLot],
) -> impl Iterator<
    Item = (
        usize,
        crate::stats::Account,
        Option<i32>,
        &mut InventoryBasis,
    ),
> {
    entries
        .iter_mut()
        .enumerate()
        .filter_map(|(position, lot)| {
            let (owner, currency) = (lot.owner, lot.basis_currency.get());
            lot.basis
                .as_mut()
                .map(|basis| (position, owner, currency, basis))
        })
}

/// Total acquisition cost and any evidenced carrying cost of the controlling group, in local coins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InventoryBasis {
    pub book: i64,
    pub group: Option<(i32, i64)>,
    /// Plan 3 V48: an explicit company-tax cost that departs from the group's cost basis.
    pub tax: Option<LotTax>,
}

/// A lot's company-tax cost for one taxpayer group, in Q16 coins of the lot's basis currency.
///
/// Without a record the lot's tax cost is its cost basis: the group's carried cost when
/// the record names that group, else the book cost. An explicit record is written only where
/// the two differ, such as stock that entered company tax at zero cost (V48, R7) or goods
/// received in replacement that carry the lost goods' cost (V49).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LotTax {
    pub group: i32,
    pub raw: i128,
}

impl LotTax {
    fn share(self, units: i64, from_units: i64) -> Self {
        let (units, from) = (i128::from(units), i128::from(from_units));
        Self {
            raw: (self.raw / from) * units + (self.raw % from) * units / from,
            ..self
        }
    }
}

impl InventoryBasis {
    pub(crate) fn read_currency(r: &mut DotNetReader) -> Result<Option<i32>, IoError> {
        match r.read_i32()? {
            -1 => Ok(None),
            currency if currency >= 0 => Ok(Some(currency)),
            _ => Err(IoError::InvalidLength),
        }
    }

    /// Goods that cost nothing, which is not the same as goods of unknown cost.
    pub const FREE: Self = Self {
        book: 0,
        group: None,
        tax: None,
    };

    /// A known company-tax basis without a financial book valuation.
    pub fn tax_only(group: i32, raw: i128) -> Self {
        Self {
            book: UNKNOWN_BOOK_COST,
            group: None,
            tax: None,
        }
        .with_tax(group, raw)
    }

    /// The valuation used in financial accounts, if the original cost is known.
    pub fn book_cost(self) -> Option<i64> {
        (self.book >= 0).then_some(self.book)
    }

    /// The company-tax cost of this lot for `group`, in Q16 coins of its basis currency.
    pub fn tax_cost_raw(self, group: i32) -> i128 {
        match self.tax {
            Some(tax) if tax.group == group => tax.raw,
            _ => {
                let cost = self
                    .group
                    .filter(|&(id, _)| id == group)
                    .map_or_else(|| self.book_cost().unwrap_or(0), |(_, cost)| cost);
                i128::from(cost) * i128::from(Fx::ONE_RAW)
            }
        }
    }

    /// Revalue a tax-only basis and add costs that were capitalized in the receiving currency.
    pub(crate) fn carry_tax_only(self, group: i32, rate: Fx, extra: i64) -> Self {
        let scale = i128::from(Fx::ONE_RAW);
        let raw = self.tax_cost_raw(group);
        let rate = i128::from(rate.raw());
        let converted = (raw / scale)
            .saturating_mul(rate)
            .saturating_add(raw % scale * rate / scale);
        Self::tax_only(
            group,
            converted.saturating_add(i128::from(extra) * scale).max(0),
        )
    }

    /// The same lot with an explicit company-tax cost for `group`.
    pub fn with_tax(self, group: i32, raw: i128) -> Self {
        assert!(group >= 0 && raw >= 0);
        Self {
            tax: Some(LotTax { group, raw }),
            ..self
        }
    }

    /// The explicit tax cost `group` keeps when it moves this lot to another of its own
    /// accounts: scaled like its carried cost from `cost` to `converted` coins (an exchange or
    /// a revaluation), plus `extra` coins capitalized on the way. None without a record.
    pub(crate) fn carried_tax(
        self,
        group: i32,
        cost: i64,
        converted: i64,
        extra: i64,
    ) -> Option<LotTax> {
        let tax = self.tax.filter(|tax| tax.group == group)?;
        let raw = if cost > 0 && converted != cost {
            tax.raw * i128::from(converted) / i128::from(cost)
        } else {
            tax.raw
        };
        let raw = raw.saturating_add(i128::from(extra) * i128::from(Fx::ONE_RAW));
        Some(LotTax {
            group,
            raw: raw.max(0),
        })
    }

    /// Allocate a proportional integer cost. The units left in the lot retain any remainder.
    pub fn allocate(self, units: i32, from_units: i32) -> Self {
        self.allocate_quantity(i64::from(units), i64::from(from_units))
    }

    pub(crate) fn allocate_quantity(self, units: i64, from_units: i64) -> Self {
        assert!(from_units > 0 && (0..=from_units).contains(&units));
        let share = |cost| (i128::from(cost) * i128::from(units) / i128::from(from_units)) as i64;
        Self {
            book: self.book_cost().map_or(UNKNOWN_BOOK_COST, share),
            group: self.group.map(|(id, cost)| (id, share(cost))),
            tax: self.tax.map(|tax| tax.share(units, from_units)),
        }
    }

    pub(crate) fn is_valid(self) -> bool {
        (self.book_cost().is_some()
            || self.book == UNKNOWN_BOOK_COST && self.group.is_none() && self.tax.is_some())
            && self.group.is_none_or(|(id, cost)| id >= 0 && cost >= 0)
            && self.tax.is_none_or(|tax| tax.group >= 0 && tax.raw >= 0)
    }

    pub(crate) fn subtract(&mut self, allocated: Self) {
        if self.book_cost().is_some() {
            self.book -= allocated.book;
        }
        if let (Some((_, original)), Some((_, part))) = (&mut self.group, allocated.group) {
            *original -= part;
        }
        if let (Some(original), Some(part)) = (&mut self.tax, allocated.tax) {
            original.raw -= part.raw;
        }
    }

    /// The cost, with an unknown book cost read as 0; what is known for tax stays.
    pub(crate) fn or_free(basis: Option<Self>) -> Self {
        basis.map_or(Self::FREE, |basis| Self {
            book: basis.book_cost().unwrap_or(0),
            ..basis
        })
    }

    /// The cost at which goods go over to another owner: their book cost, an unknown one as 0. What
    /// the earlier owner carried or could still deduct stays behind.
    pub(crate) fn handed_over(self) -> Self {
        Self {
            book: Self::or_free(Some(self)).book,
            ..Self::FREE
        }
    }

    /// Two known costs as one, for the owner of the newer. What an earlier owner paid is handed
    /// over at its book cost: neither its carried cost nor its tax line goes on, as an input lot's
    /// does not (`tax_cost_raw`).
    pub(crate) fn joined(self, newer: Self) -> Self {
        if newer == Self::FREE {
            return self;
        }
        let (both, book) = ([self, newer], self.book.saturating_add(newer.book));
        let of_newer = newer.group.map(|(id, _)| id);
        let Some(owner) = of_newer.or(newer.tax.map(|tax| tax.group)) else {
            return Self { book, ..Self::FREE };
        };
        let carried = |c: Self| c.group.filter(|g| g.0 == owner).map_or(c.book, |g| g.1);
        let has_group = both.iter().any(|c| c.group.is_some_and(|g| g.0 == owner));
        let has_tax = both.iter().any(|c| c.tax.is_some_and(|t| t.group == owner));
        let raw = || {
            self.tax_cost_raw(owner)
                .saturating_add(newer.tax_cost_raw(owner))
        };
        Self {
            book,
            group: has_group.then(|| (owner, carried(self).saturating_add(carried(newer)))),
            tax: has_tax.then(|| LotTax {
                group: owner,
                raw: raw(),
            }),
        }
    }

    /// The inverse of `subtract`: a tax-only basis stays tax-only. `None` when `part` was not
    /// split off this record, or the costs no longer fit.
    pub(crate) fn restored(self, part: Self) -> Option<Self> {
        let book = match (self.book_cost(), part.book_cost()) {
            (Some(left), Some(part)) => left.checked_add(part)?,
            (None, None) => UNKNOWN_BOOK_COST,
            _ => return None,
        };
        let group = match (self.group, part.group) {
            (Some((id, left)), Some((of, part))) if id == of => Some((id, left.checked_add(part)?)),
            (None, None) => None,
            _ => return None,
        };
        let tax = match (self.tax, part.tax) {
            (Some(left), Some(part)) if left.group == part.group => Some(LotTax {
                raw: left.raw.checked_add(part.raw)?,
                ..left
            }),
            (None, None) => None,
            _ => return None,
        };
        Some(Self { book, group, tax })
    }

    /// `restored` for lots with or without a recorded cost. `None` when only one has a record.
    pub(crate) fn rejoined(left: Option<Self>, part: Option<Self>) -> Option<Option<Self>> {
        match (left, part) {
            (Some(left), Some(part)) => left.restored(part).map(Some),
            (None, None) => Some(None),
            _ => None,
        }
    }

    /// Tags 0–2 keep the legacy layout. Tags 3 and 4 add an explicit tax cost, which only a
    /// company taxpayer's lot can carry. Tag 5 stores tax cost without book cost.
    pub(crate) fn write(basis: Option<Self>, w: &mut DotNetWriter<Vec<u8>>) {
        let Some(basis) = basis else {
            w.write_u8(0).unwrap();
            return;
        };
        debug_assert!(basis.is_valid());
        if let (None, Some(tax)) = (basis.book_cost(), basis.tax) {
            w.write_u8(5).unwrap();
            w.write_i32(tax.group).unwrap();
            w.write_bytes(&tax.raw.to_le_bytes()).unwrap();
            return;
        }
        let tag = match (basis.group, basis.tax) {
            (None, None) => 1,
            (Some(_), None) => 2,
            (None, Some(_)) => 3,
            (Some(_), Some(_)) => 4,
        };
        w.write_u8(tag).unwrap();
        w.write_i64(basis.book).unwrap();
        if let Some((id, cost)) = basis.group {
            w.write_i32(id).unwrap();
            w.write_i64(cost).unwrap();
        }
        if let Some(tax) = basis.tax {
            w.write_i32(tax.group).unwrap();
            w.write_bytes(&tax.raw.to_le_bytes()).unwrap();
        }
    }

    pub(crate) fn read(r: &mut DotNetReader) -> Result<Option<Self>, IoError> {
        let tag = r.read_u8()?;
        if tag == 0 {
            return Ok(None);
        }
        if tag > 5 {
            return Err(IoError::InvalidLength);
        }
        let book = if tag == 5 {
            UNKNOWN_BOOK_COST
        } else {
            r.read_i64()?
        };
        let group = if tag == 2 || tag == 4 {
            Some((r.read_i32()?, r.read_i64()?))
        } else {
            None
        };
        let tax = if tag >= 3 {
            let group = r.read_i32()?;
            let bytes = r.read_bytes(16)?.try_into().unwrap();
            Some(LotTax {
                group,
                raw: i128::from_le_bytes(bytes),
            })
        } else {
            None
        };
        let basis = Self { book, group, tax };
        if (tag != 5 && basis.book_cost().is_none()) || !basis.is_valid() {
            return Err(IoError::InvalidLength);
        }
        Ok(Some(basis))
    }
}

impl super::LotBook {
    /// Whether a lot of an owner `owns` accepts has a recorded basis.
    pub(crate) fn holds_basis(&self, owns: impl Fn(crate::stats::Account) -> bool) -> bool {
        let mut lots = self.cells.values().flat_map(|cell| &cell.entries);
        lots.any(|lot| lot.basis.is_some() && owns(lot.owner))
    }

    /// `holds_basis` read only on `cells`.
    pub(crate) fn holds_basis_in(
        &self,
        cells: &std::collections::BTreeSet<usize>,
        owns: impl Fn(crate::stats::Account) -> bool,
    ) -> bool {
        let mut lots = cells
            .iter()
            .filter_map(|cell| self.cells.get(cell))
            .flat_map(|cell| &cell.entries);
        lots.any(|lot| lot.basis.is_some() && owns(lot.owner))
    }

    /// Whether a lot with a recorded basis of an owner `owns` accepts sits outside `cells`.
    #[cfg(feature = "testing")]
    pub(crate) fn holds_basis_outside(
        &self,
        cells: &std::collections::BTreeSet<usize>,
        owns: impl Fn(crate::stats::Account) -> bool,
    ) -> bool {
        let mut lots = self
            .cells
            .iter()
            .filter(|(cell, _)| !cells.contains(cell))
            .flat_map(|(_, lots)| &lots.entries);
        lots.any(|lot| lot.basis.is_some() && owns(lot.owner))
    }

    /// `for_each_basis` on `cells` only, in the same cell and position order.
    pub(in crate::economy::markets) fn for_each_basis_in(
        &mut self,
        cells: &std::collections::BTreeSet<usize>,
        mut visit: impl FnMut((usize, usize), crate::stats::Account, Option<i32>, &mut InventoryBasis),
    ) {
        for &cell in cells {
            let Some(lots) = self.cells.get_mut(&cell) else {
                continue;
            };
            for (position, owner, currency, basis) in with_basis(&mut lots.entries) {
                visit((cell, position), owner, currency, basis);
            }
        }
    }

    /// Visit every shelf lot's basis with its cell and position, its owner and basis currency.
    pub(in crate::economy::markets) fn for_each_basis(
        &mut self,
        mut visit: impl FnMut((usize, usize), crate::stats::Account, Option<i32>, &mut InventoryBasis),
    ) {
        for (&cell, lots) in &mut self.cells {
            for (position, owner, currency, basis) in with_basis(&mut lots.entries) {
                visit((cell, position), owner, currency, basis);
            }
        }
    }

    /// The recorded basis of the lot at `position` on `cell`.
    pub(in crate::economy::markets) fn basis_mut(
        &mut self,
        (cell, position): (usize, usize),
    ) -> &mut InventoryBasis {
        let lot = &mut self
            .cells
            .get_mut(&cell)
            .expect("a shelf with lots")
            .entries[position];
        lot.basis.as_mut().expect("a lot with a basis")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::inventory::MarketInventory;

    #[test]
    fn tax_only_basis_survives_split_and_reload_without_valuing_the_book() {
        let mut remaining = InventoryBasis::tax_only(2, 101);
        let sold = remaining.allocate(1, 3);
        remaining.subtract(sold);
        assert_eq!((sold.tax_cost_raw(2), remaining.tax_cost_raw(2)), (33, 68));
        assert_eq!(sold.tax_cost_raw(9), 0);

        let mut writer = DotNetWriter::new(Vec::new());
        InventoryBasis::write(Some(remaining), &mut writer);
        let bytes = writer.into_inner();
        assert_eq!(bytes[0], 5);
        let restored = InventoryBasis::read(&mut DotNetReader::new(&bytes)).unwrap();
        assert_eq!(restored, Some(remaining));
        assert_eq!(restored.and_then(InventoryBasis::book_cost), None);
        let mut inventory = MarketInventory::default();
        inventory.add(2, 2, restored);
        assert_eq!(
            inventory,
            MarketInventory {
                unknown_units: 2,
                ..MarketInventory::default()
            }
        );
    }
}
