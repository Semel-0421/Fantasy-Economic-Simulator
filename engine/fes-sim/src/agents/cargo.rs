//! Goods held by carts, warehouses and merchant groups (C# `Cargo.cs`, `agents.cargo`).
use super::columns::{read_list, write_col};
use crate::economy::markets::InventoryBasis;
use crate::stats::Account;
use crate::world::Component;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

mod carriage;

/// One physical quantity row per holder and good; basis lots follow intake order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CargoTable {
    pub holder: Vec<i32>,
    pub good: Vec<i32>,
    pub quantity: Vec<i32>,
    pub(crate) basis: CargoBasis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CargoLot {
    pub units: i32,
    pub basis: Option<InventoryBasis>,
    pub basis_currency: Option<i32>,
    origin: Option<CargoOrigin>,
    pub(crate) title: Option<(Account, Option<i32>)>,
    replacement: bool,
}

/// Title metadata for one physical FIFO lot, saved in `agents.contracts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TitledCargoLot {
    pub holder: i32,
    pub good: i32,
    pub ordinal: i32,
    pub units: i32,
    pub owner: Account,
    pub contract_id: Option<i32>,
    pub replacement: bool,
}

impl TitledCargoLot {
    pub(crate) fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        for value in [self.holder, self.good, self.ordinal, self.units] {
            w.write_i32(value).unwrap();
        }
        let (tag, id) = match self.owner {
            Account::Households(id) => (0, id),
            Account::Merchant(id) => (1, id),
            Account::Facility(id) => (2, id),
            Account::Group(id) => (3, id),
            Account::Player(id) => (4, id),
            _ => unreachable!("cargo owner"),
        };
        w.write_u8(tag).unwrap();
        w.write_i32(id).unwrap();
        w.write_i32(self.contract_id.unwrap_or(-1)).unwrap();
    }

    pub(crate) fn read(r: &mut DotNetReader) -> Result<Self, IoError> {
        let holder = r.read_i32()?;
        let good = r.read_i32()?;
        let ordinal = r.read_i32()?;
        let units = r.read_i32()?;
        let tag = r.read_u8()?;
        let id = r.read_i32()?;
        let owner = match tag {
            0 => Account::Households(id),
            1 => Account::Merchant(id),
            2 => Account::Facility(id),
            3 => Account::Group(id),
            4 => Account::Player(id),
            _ => return Err(IoError::InvalidLength),
        };
        let contract = r.read_i32()?;
        if holder < 0 || good < 0 || ordinal < 0 || units <= 0 || id < 0 || contract < -1 {
            return Err(IoError::InvalidLength);
        }
        Ok(Self {
            holder,
            good,
            ordinal,
            units,
            owner,
            contract_id: (contract >= 0).then_some(contract),
            replacement: false,
        })
    }
}

pub(crate) fn holder_owns(holder: i32, owner: Account) -> bool {
    match owner {
        Account::Merchant(id) => holder == merchant_holder(id),
        Account::Facility(id) => holder == warehouse_holder(id),
        Account::Player(_) => holder == PLAYER_CART || guild_hall_of(holder).is_some(),
        _ => false,
    }
}

fn legal_title(owner: Account) -> bool {
    match owner {
        Account::Households(id)
        | Account::Merchant(id)
        | Account::Facility(id)
        | Account::Group(id)
        | Account::Player(id) => id >= 0,
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CargoOrigin {
    Loaded(i32),
    Dispatched(i32),
    DispatchedUnknown,
}

impl CargoLot {
    fn new(units: i32, basis: Option<InventoryBasis>) -> Self {
        Self {
            units,
            basis,
            basis_currency: None,
            origin: None,
            title: None,
            replacement: false,
        }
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

    pub(crate) fn loaded(units: i32, basis: Option<InventoryBasis>, node: i32) -> Self {
        Self {
            units,
            basis,
            basis_currency: None,
            origin: Some(CargoOrigin::Loaded(node)),
            title: None,
            replacement: false,
        }
    }

    pub(crate) fn freight_source(self) -> Option<i32> {
        match self.origin {
            Some(CargoOrigin::Dispatched(node)) => Some(node),
            Some(CargoOrigin::DispatchedUnknown) => Some(crate::stats::freight::UNKNOWN_SOURCE),
            _ => None,
        }
    }

    pub(crate) fn allocate(self, units: i32) -> Self {
        Self {
            units,
            basis: self.basis.map(|cost| cost.allocate(units, self.units)),
            ..self
        }
    }
}

/// A row without a lot entry has no known cost or loading origin.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CargoBasis(BTreeMap<(i32, i32), VecDeque<CargoLot>>);

impl CargoBasis {
    pub(crate) fn add(&mut self, key: (i32, i32), previous: i32, lot: CargoLot) {
        if lot.basis.is_none()
            && lot.origin.is_none()
            && lot.title.is_none()
            && !self.0.contains_key(&key)
        {
            return;
        }
        let row = self.0.entry(key).or_insert_with(|| {
            if previous == 0 {
                return VecDeque::new();
            }
            VecDeque::from([CargoLot::new(previous, None)])
        });
        row.push_back(lot);
    }

    pub(crate) fn mark_dispatched(&mut self, key: (i32, i32), units: i32) {
        let row = self
            .0
            .entry(key)
            .or_insert_with(|| VecDeque::from([CargoLot::new(units, None)]));
        for lot in row {
            lot.origin = Some(match lot.origin {
                Some(CargoOrigin::Loaded(node)) => CargoOrigin::Dispatched(node),
                Some(origin) => origin,
                None => CargoOrigin::DispatchedUnknown,
            });
        }
    }

    pub(crate) fn take(&mut self, key: (i32, i32), units: i32) -> Vec<CargoLot> {
        self.take_where(key, units, |lot| {
            lot.title.is_none_or(|(owner, _)| holder_owns(key.0, owner))
        })
    }

    pub(crate) fn owned_units(&self, key: (i32, i32), total: i32) -> i32 {
        total
            - self
                .0
                .get(&key)
                .into_iter()
                .flatten()
                .filter(|lot| {
                    lot.title
                        .is_some_and(|(owner, _)| !holder_owns(key.0, owner))
                })
                .map(|lot| lot.units)
                .sum::<i32>()
    }

    fn take_where(
        &mut self,
        key: (i32, i32),
        mut units: i32,
        eligible: impl Fn(&CargoLot) -> bool,
    ) -> Vec<CargoLot> {
        if units == 0 {
            return Vec::new();
        }
        let Some(row) = self.0.get_mut(&key) else {
            return vec![CargoLot::new(units, None)];
        };
        let mut lots = Vec::new();
        let mut index = 0;
        while units > 0 {
            let lot = row
                .get_mut(index)
                .expect("cargo title covers requested stock");
            if !eligible(lot) {
                index += 1;
                continue;
            }
            let taken = units.min(lot.units);
            let part = lot.allocate(taken);
            lots.push(part);
            units -= taken;
            lot.units -= taken;
            if lot.units == 0 {
                row.remove(index);
            } else if let (Some(cost), Some(part)) = (&mut lot.basis, part.basis) {
                cost.subtract(part);
                index += 1;
            } else {
                index += 1;
            }
        }
        if row.is_empty() {
            self.0.remove(&key);
        }
        lots
    }
}

impl Component for CargoTable {
    fn key(&self) -> &'static str {
        "agents.cargo"
    }

    fn version(&self) -> i32 {
        4
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.holder);
        write_col(w, &self.good);
        write_col(w, &self.quantity);
        for (&holder, &good) in self.holder.iter().zip(&self.good) {
            let row = self.basis.0.get(&(holder, good));
            w.write_i32(row.map_or(0, |lots| lots.len()) as i32)
                .unwrap();
            for lot in row.into_iter().flatten() {
                w.write_i32(lot.units).unwrap();
                InventoryBasis::write(lot.basis, w);
                match lot.origin {
                    None => w.write_u8(0).unwrap(),
                    Some(CargoOrigin::Loaded(node)) => {
                        w.write_u8(1).unwrap();
                        w.write_i32(node).unwrap();
                    }
                    Some(CargoOrigin::Dispatched(node)) => {
                        w.write_u8(2).unwrap();
                        w.write_i32(node).unwrap();
                    }
                    Some(CargoOrigin::DispatchedUnknown) => w.write_u8(3).unwrap(),
                }
                if lot.basis.is_some() {
                    w.write_i32(lot.basis_currency.unwrap_or(-1)).unwrap();
                }
            }
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.holder)?;
        read_list(r, &mut self.good)?;
        read_list(r, &mut self.quantity)?;
        if !(1..=4).contains(&version)
            || self.good.len() != self.count()
            || self.quantity.len() != self.count()
        {
            return Err(IoError::InvalidLength);
        }
        let mut keys = BTreeSet::new();
        for ((&holder, &good), &units) in self.holder.iter().zip(&self.good).zip(&self.quantity) {
            if holder < 0 || good < 0 || units < 0 || !keys.insert((holder, good)) {
                return Err(IoError::InvalidLength);
            }
        }
        self.basis.0.clear();
        if version == 1 {
            return Ok(());
        }
        let min_lot_bytes = if version == 2 { 5 } else { 6 };
        for i in 0..self.count() {
            let count = r.read_i32()?;
            let quantity = self.quantity[i];
            if !(0..=quantity).contains(&count) || count as usize > r.remaining() / min_lot_bytes {
                return Err(IoError::InvalidLength);
            }
            if count == 0 {
                continue;
            }
            let mut remaining = quantity;
            let mut lots = VecDeque::new();
            for _ in 0..count {
                let units = r.read_i32()?;
                if !(1..=remaining).contains(&units) {
                    return Err(IoError::InvalidLength);
                }
                remaining -= units;
                let basis = InventoryBasis::read(r)?;
                let origin = if version == 2 {
                    None
                } else {
                    match r.read_u8()? {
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
                    }
                };
                let basis_currency = if version >= 4 && basis.is_some() {
                    InventoryBasis::read_currency(r)?
                } else {
                    None
                };
                lots.push_back(CargoLot {
                    units,
                    basis,
                    basis_currency,
                    origin,
                    title: None,
                    replacement: false,
                });
            }
            let key = (self.holder[i], self.good[i]);
            if remaining != 0 || self.basis.0.insert(key, lots).is_some() {
                return Err(IoError::InvalidLength);
            }
        }
        Ok(())
    }
}

/// C# `CargoHolders.PlayerCart`.
pub const PLAYER_CART: i32 = 0;
const GUILD_HALL_BASE: i32 = 3 << 28;

/// C# `CargoHolders.Warehouse`: the holder id of a facility's warehouse.
pub fn warehouse_holder(facility: i32) -> i32 {
    (1 << 28) + facility
}

/// C# `CargoHolders.Merchant`: the load of a merchant group.
pub fn merchant_holder(agent: i32) -> i32 {
    (2 << 28) + agent
}

/// C# `CargoHolders.GuildHall`: the holder id of a guild's hall.
pub fn guild_hall_holder(guild: i32) -> i32 {
    GUILD_HALL_BASE + guild
}

/// C# `CargoHolders.IsGuildHall`: the guild whose hall `holder` is, if it is one.
pub fn guild_hall_of(holder: i32) -> Option<i32> {
    let guild = holder.wrapping_sub(GUILD_HALL_BASE);
    (holder >= GUILD_HALL_BASE && guild < (1 << 28)).then_some(guild)
}

/// A carrier's or store's limits (C# `CargoCapacity`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CargoCapacity {
    pub max_weight: i64,
    pub max_size: i64,
}

impl CargoCapacity {
    /// How many more units of this unit weight and size fit on top of `(weight, size)`.
    pub fn max_additional(&self, load: (i64, i64), unit_weight: i32, unit_size: i32) -> i32 {
        let mut fit = i64::from(i32::MAX);
        if unit_weight > 0 {
            fit = fit.min((self.max_weight - load.0) / i64::from(unit_weight));
        }
        if unit_size > 0 {
            fit = fit.min((self.max_size - load.1) / i64::from(unit_size));
        }
        if fit < 0 {
            0
        } else {
            fit as i32
        }
    }
}

impl CargoTable {
    pub fn count(&self) -> usize {
        self.holder.len()
    }

    fn find(&self, holder: i32, good: i32) -> Option<usize> {
        (0..self.count()).find(|&r| self.holder[r] == holder && self.good[r] == good)
    }

    /// Units of `good` the holder carries.
    pub fn quantity_of(&self, holder: i32, good: i32) -> i32 {
        self.find(holder, good).map_or(0, |r| self.quantity[r])
    }

    pub(crate) fn quantity_room(&self, holder: i32, good: i32) -> i32 {
        i32::MAX - self.quantity_of(holder, good)
    }

    /// Adds (positive) or removes (negative) units; a row reaching zero is removed (C# `Change`).
    pub fn change(&mut self, holder: i32, good: i32, delta: i32) {
        if delta > 0 {
            self.add_with_basis(holder, good, delta, None);
        } else if delta < 0 {
            self.take_with_basis(holder, good, delta.checked_neg().expect("cargo quantity"));
        }
    }

    pub fn add_with_basis(
        &mut self,
        holder: i32,
        good: i32,
        units: i32,
        basis: Option<InventoryBasis>,
    ) {
        assert!(units > 0 && basis.is_none_or(InventoryBasis::is_valid));
        self.add_lot(holder, good, CargoLot::new(units, basis));
    }

    pub(crate) fn add_lot(&mut self, holder: i32, good: i32, lot: CargoLot) {
        let previous = self.quantity_of(holder, good);
        self.change_quantity(holder, good, lot.units);
        self.basis.add((holder, good), previous, lot);
    }

    pub fn add_titled_lot(
        &mut self,
        holder: i32,
        good: i32,
        owner: Account,
        contract_id: Option<i32>,
        mut lot: CargoLot,
    ) {
        assert!(
            holder >= 0
                && good >= 0
                && legal_title(owner)
                && lot.units > 0
                && lot.basis.is_none_or(InventoryBasis::is_valid)
                && contract_id.is_none_or(|id| id >= 0)
                && (!lot.replacement || contract_id.is_some())
        );
        lot.title = Some((owner, contract_id));
        self.add_lot(holder, good, lot);
    }

    pub(crate) fn titles(&self) -> Vec<TitledCargoLot> {
        self.basis
            .0
            .iter()
            .flat_map(|(&(holder, good), lots)| {
                lots.iter().enumerate().filter_map(move |(ordinal, lot)| {
                    lot.title.map(|(owner, contract_id)| TitledCargoLot {
                        holder,
                        good,
                        ordinal: ordinal as i32,
                        units: lot.units,
                        owner,
                        contract_id,
                        replacement: lot.replacement,
                    })
                })
            })
            .collect()
    }

    pub(crate) fn restore_titles(&mut self, titles: &[TitledCargoLot]) -> Result<(), IoError> {
        let mut seen = BTreeSet::new();
        for title in titles {
            let lot = self
                .basis
                .0
                .get(&(title.holder, title.good))
                .and_then(|lots| lots.get(title.ordinal as usize));
            if title.ordinal < 0
                || !legal_title(title.owner)
                || title.contract_id.is_some_and(|id| id < 0)
                || !seen.insert((title.holder, title.good, title.ordinal))
                || lot.is_none_or(|lot| lot.units != title.units)
            {
                return Err(IoError::InvalidLength);
            }
        }
        for lots in self.basis.0.values_mut() {
            for lot in lots {
                lot.title = None;
                lot.replacement = false;
            }
        }
        for title in titles {
            let lot = &mut self.basis.0.get_mut(&(title.holder, title.good)).unwrap()
                [title.ordinal as usize];
            lot.title = Some((title.owner, title.contract_id));
            lot.replacement = title.replacement;
        }
        Ok(())
    }

    pub(crate) fn owned_quantity(&self, holder: i32, good: i32) -> i32 {
        self.basis
            .owned_units((holder, good), self.quantity_of(holder, good))
    }

    pub(crate) fn collect_owned(&self, holder: i32) -> Vec<(i32, i32)> {
        self.collect(holder)
            .into_iter()
            .filter_map(|(good, _)| {
                let units = self.owned_quantity(holder, good);
                (units > 0).then_some((good, units))
            })
            .collect()
    }

    pub fn take_for_owner(
        &mut self,
        holder: i32,
        good: i32,
        owner: Account,
        units: i32,
    ) -> Vec<CargoLot> {
        let implicit = holder_owns(holder, owner);
        let available = self.basis.0.get(&(holder, good)).map_or_else(
            || {
                if implicit {
                    self.quantity_of(holder, good)
                } else {
                    0
                }
            },
            |lots| {
                lots.iter()
                    .filter(|lot| lot.title.map_or(implicit, |(title, _)| title == owner))
                    .map(|lot| lot.units)
                    .sum()
            },
        );
        assert!((0..=available).contains(&units), "cargo title quantity");
        let taken = self.basis.take_where((holder, good), units, |lot| {
            lot.title.map_or(implicit, |(title, _)| title == owner)
        });
        self.change_quantity(holder, good, -units);
        taken
    }

    pub(crate) fn move_player_lots(&mut self, from: i32, to: i32, good: i32, units: i32) {
        for lot in self.take_with_basis(from, good, units) {
            self.add_lot(to, good, lot);
        }
    }

    pub fn take_with_basis(&mut self, holder: i32, good: i32, units: i32) -> Vec<CargoLot> {
        assert!(
            (0..=self.owned_quantity(holder, good)).contains(&units),
            "holder-owned cargo quantity"
        );
        self.change_quantity(holder, good, -units);
        self.basis.take((holder, good), units)
    }

    pub fn basis_lots(&self) -> impl Iterator<Item = (i32, i32, CargoLot)> + '_ {
        (0..self.count()).flat_map(|row| {
            let holder = self.holder[row];
            let good = self.good[row];
            self.basis
                .lots((holder, good), self.quantity[row])
                .map(move |lot| (holder, good, lot))
        })
    }

    pub(crate) fn first_lot(&self, holder: i32, good: i32) -> Option<CargoLot> {
        let units = self.owned_quantity(holder, good);
        if units <= 0 {
            return None;
        }
        let Some(lots) = self.basis.0.get(&(holder, good)) else {
            return Some(CargoLot::new(units, None));
        };
        lots.iter().copied().find(|lot| {
            lot.title
                .is_none_or(|(owner, _)| holder_owns(holder, owner))
        })
    }

    fn change_quantity(&mut self, holder: i32, good: i32, delta: i32) {
        let row = self.find(holder, good);
        let next = row.map_or(0, |r| i64::from(self.quantity[r])) + i64::from(delta);
        assert!(
            (0..=i64::from(i32::MAX)).contains(&next),
            "cargo of holder {holder}, good {good} would become {next}"
        );
        match row {
            None if next == 0 => {}
            None => {
                self.holder.push(holder);
                self.good.push(good);
                self.quantity.push(next as i32);
            }
            Some(r) if next == 0 => self.remove_row_swap_back(r),
            Some(r) => self.quantity[r] = next as i32,
        }
    }

    fn remove_row_swap_back(&mut self, row: usize) {
        self.holder.swap_remove(row);
        self.good.swap_remove(row);
        self.quantity.swap_remove(row);
    }

    /// Clears the holder's own stock while retaining goods held for a client.
    pub fn clear(&mut self, holder: i32) {
        for row in (0..self.count()).rev() {
            if self.holder[row] == holder {
                let good = self.good[row];
                let units = self.owned_quantity(holder, good);
                self.take_with_basis(holder, good, units);
            }
        }
    }

    /// C# `Collect`: the holder's `(good, quantity)` rows, sorted by good.
    pub fn collect(&self, holder: i32) -> Vec<(i32, i32)> {
        let mut items: Vec<(i32, i32)> = (0..self.count())
            .filter(|&r| self.holder[r] == holder)
            .map(|r| (self.good[r], self.quantity[r]))
            .collect();
        items.sort_by_key(|item| item.0);
        items
    }

    /// C# `CollectHolders`: distinct holders with any cargo, in row order.
    pub fn collect_holders(&self) -> Vec<i32> {
        let mut holders = Vec::new();
        for &h in &self.holder {
            if !holders.contains(&h) {
                holders.push(h);
            }
        }
        holders
    }

    /// Total (weight, size) the holder carries.
    pub fn load_of(&self, holder: i32, unit_weight: &[i32], unit_size: &[i32]) -> (i64, i64) {
        let (mut weight, mut size) = (0i64, 0i64);
        for r in 0..self.count() {
            if self.holder[r] != holder {
                continue;
            }
            let g = self.good[r] as usize;
            weight += i64::from(self.quantity[r]) * i64::from(unit_weight[g]);
            size += i64::from(self.quantity[r]) * i64::from(unit_size[g]);
        }
        (weight, size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_take_leaves_same_good_client_title_and_basis_untouched() {
        let holder = merchant_holder(0);
        let mut cargo = CargoTable::default();
        cargo.add_titled_lot(
            holder,
            1,
            crate::stats::Account::Merchant(1),
            Some(7),
            CargoLot::new(
                4,
                Some(InventoryBasis {
                    book: 41,
                    group: None,
                }),
            ),
        );
        cargo.add_with_basis(
            holder,
            1,
            3,
            Some(InventoryBasis {
                book: 23,
                group: None,
            }),
        );
        let sold = cargo.take_with_basis(holder, 1, 2);
        assert_eq!(sold[0].basis.unwrap().book, 15);
        assert_eq!(cargo.quantity_of(holder, 1), 5);
        assert_eq!(cargo.collect_owned(holder), vec![(1, 1)]);
        let client = cargo.take_for_owner(holder, 1, crate::stats::Account::Merchant(1), 2);
        assert_eq!(client[0].basis.unwrap().book, 20);
        assert_eq!(cargo.titles()[0].units, 2);
        assert_eq!(cargo.titles()[0].contract_id, Some(7));
    }

    #[test]
    fn title_extension_restores_same_good_owners_without_changing_cargo_wire() {
        let holder = merchant_holder(0);
        let mut cargo = CargoTable::default();
        cargo.add_with_basis(holder, 1, 3, None);
        cargo.add_titled_lot(
            holder,
            1,
            crate::stats::Account::Group(2),
            Some(9),
            CargoLot::new(
                4,
                Some(InventoryBasis {
                    book: 41,
                    group: None,
                }),
            ),
        );
        let mut save = DotNetWriter::new(Vec::new());
        cargo.write(&mut save);
        let bytes = save.into_inner();
        let mut loaded = CargoTable::default();
        loaded.read(&mut DotNetReader::new(&bytes), 4).unwrap();
        loaded.restore_titles(&cargo.titles()).unwrap();
        assert_eq!(loaded, cargo);
        let mut again = DotNetWriter::new(Vec::new());
        loaded.write(&mut again);
        assert_eq!(again.into_inner(), bytes);
        loaded.restore_titles(&cargo.titles()).unwrap();
        assert_eq!(loaded.collect_owned(holder), vec![(1, 3)]);
        let title = cargo.titles()[0];
        let mut out = DotNetWriter::new(Vec::new());
        title.write(&mut out);
        assert_eq!(
            TitledCargoLot::read(&mut DotNetReader::new(&out.into_inner())).unwrap(),
            title
        );
        loaded.clear(holder);
        assert_eq!(loaded.quantity_of(holder, 1), 4);
        assert!(loaded.collect_owned(holder).is_empty());
    }

    #[test]
    fn duplicate_legacy_cargo_rows_are_refused() {
        let mut legacy = DotNetWriter::new(Vec::new());
        write_col(&mut legacy, &[PLAYER_CART, PLAYER_CART]);
        write_col(&mut legacy, &[1, 1]);
        write_col(&mut legacy, &[2, 3]);
        let result = CargoTable::default().read(&mut DotNetReader::new(&legacy.into_inner()), 1);
        assert!(matches!(result, Err(IoError::InvalidLength)));
    }

    #[test]
    fn legacy_cargo_and_partial_known_lots_round_trip() {
        let holder = merchant_holder(0);
        let good = 1;
        let mut legacy = DotNetWriter::new(Vec::new());
        write_col(&mut legacy, &[holder]);
        write_col(&mut legacy, &[good]);
        write_col(&mut legacy, &[2]);
        let mut cargo = CargoTable::default();
        cargo
            .read(&mut DotNetReader::new(&legacy.into_inner()), 1)
            .unwrap();
        cargo.add_with_basis(
            holder,
            good,
            4,
            Some(InventoryBasis {
                book: 41,
                group: Some((3, 25)),
            }),
        );

        let sold = cargo.take_with_basis(holder, good, 3);
        assert_eq!(
            sold,
            [
                CargoLot::new(2, None),
                CargoLot::new(
                    1,
                    Some(InventoryBasis {
                        book: 10,
                        group: Some((3, 6))
                    })
                )
            ]
        );
        let mut save = DotNetWriter::new(Vec::new());
        cargo.write(&mut save);
        let mut loaded = CargoTable::default();
        loaded
            .read(&mut DotNetReader::new(&save.into_inner()), cargo.version())
            .unwrap();
        assert_eq!(loaded, cargo);
        assert_eq!(
            loaded.take_with_basis(holder, good, 3),
            [CargoLot::new(
                3,
                Some(InventoryBasis {
                    book: 31,
                    group: Some((3, 19))
                })
            )]
        );
        assert_eq!(loaded.count(), 0);
        assert!(loaded.basis.0.is_empty());
    }

    #[test]
    fn a_player_warehouse_round_trip_preserves_acquisition_currency_and_remainder() {
        let mut cargo = CargoTable::default();
        let basis = InventoryBasis {
            book: 23,
            group: None,
        };
        let good = 1;
        cargo.add_lot(
            PLAYER_CART,
            good,
            CargoLot::in_currency(3, Some(basis), Some(0)),
        );
        cargo.move_player_lots(PLAYER_CART, warehouse_holder(0), good, 2);
        let mut save = DotNetWriter::new(Vec::new());
        cargo.write(&mut save);
        let mut loaded = CargoTable::default();
        loaded
            .read(&mut DotNetReader::new(&save.into_inner()), cargo.version())
            .unwrap();
        loaded.move_player_lots(warehouse_holder(0), PLAYER_CART, good, 2);
        let lots = loaded.take_with_basis(PLAYER_CART, good, 3);
        assert_eq!(
            lots,
            [
                CargoLot::in_currency(
                    1,
                    Some(InventoryBasis {
                        book: 8,
                        group: None
                    }),
                    Some(0)
                ),
                CargoLot::in_currency(
                    2,
                    Some(InventoryBasis {
                        book: 15,
                        group: None
                    }),
                    Some(0)
                ),
            ]
        );
        loaded.add_with_basis(PLAYER_CART, good, 1, Some(basis));
        loaded.move_player_lots(PLAYER_CART, warehouse_holder(0), good, 1);
        loaded.move_player_lots(warehouse_holder(0), PLAYER_CART, good, 1);
        let legacy = loaded.take_with_basis(PLAYER_CART, good, 1);
        assert_eq!(
            (legacy[0].basis, legacy[0].basis_currency),
            (Some(basis), None)
        );
    }

    #[test]
    fn dispatched_origin_survives_save_and_partial_unload() {
        let holder = merchant_holder(0);
        let key = (holder, 1);
        let mut legacy = DotNetWriter::new(Vec::new());
        write_col(&mut legacy, &[holder]);
        write_col(&mut legacy, &[key.1]);
        write_col(&mut legacy, &[1]);
        legacy.write_i32(1).unwrap();
        legacy.write_i32(1).unwrap();
        InventoryBasis::write(
            Some(InventoryBasis {
                book: 8,
                group: None,
            }),
            &mut legacy,
        );
        let mut cargo = CargoTable::default();
        cargo
            .read(&mut DotNetReader::new(&legacy.into_inner()), 2)
            .unwrap();
        cargo.change_quantity(holder, key.1, 3);
        cargo.basis.add(key, 1, CargoLot::loaded(3, None, 6));
        assert_eq!(
            cargo.first_lot(holder, key.1).unwrap().freight_source(),
            None
        );
        cargo.basis.mark_dispatched(key, 4);
        cargo.change_quantity(holder, key.1, 1);
        cargo.basis.add(key, 4, CargoLot::loaded(1, None, 7));
        let mut save = DotNetWriter::new(Vec::new());
        cargo.write(&mut save);
        let mut loaded = CargoTable::default();
        loaded
            .read(&mut DotNetReader::new(&save.into_inner()), cargo.version())
            .unwrap();

        let first = loaded.take_with_basis(holder, key.1, 2);
        assert_eq!(
            first[0].freight_source(),
            Some(crate::stats::freight::UNKNOWN_SOURCE)
        );
        assert_eq!(first[0].basis.unwrap().book, 8);
        assert_eq!(first[1].freight_source(), Some(6));
        let remaining = loaded.take_with_basis(holder, key.1, 3);
        assert_eq!(remaining[0].freight_source(), Some(6));
        assert_eq!(remaining[0].units, 2);
        assert_eq!(remaining[1].freight_source(), None);
    }
}
