//! Goods held by carts, warehouses and merchant groups (C# `Cargo.cs`, `agents.cargo`).
use super::columns::{read_list, write_col};
use super::intermediation::state::Wire;
use super::receipts::{read_tag, write_tag, ReceiptId, ReceiptTag};
use crate::economy::markets::InventoryBasis;
use crate::probe::{Counter, Probe};
use crate::stats::Account;
use crate::world::{Component, EditUndo, PartialUndo, RollbackRegion};
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

mod carriage;
mod index;
mod tax;

/// One physical quantity row per holder and good; basis lots follow intake order.
#[derive(Clone, Debug, Default)]
pub struct CargoTable {
    holder: Vec<i32>,
    good: Vec<i32>,
    quantity: Vec<i32>,
    pub(crate) basis: CargoBasis,
    index: index::CargoIndex,
    /// The lot bases a closing settlement replaced.
    basis_log: tax::BasisLog,
}

impl PartialEq for CargoTable {
    fn eq(&self, other: &Self) -> bool {
        self.holder == other.holder
            && self.good == other.good
            && self.quantity == other.quantity
            && self.basis == other.basis
    }
}

impl Eq for CargoTable {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CargoLot {
    pub units: i32,
    pub basis: Option<InventoryBasis>,
    pub basis_currency: Option<i32>,
    origin: Option<CargoOrigin>,
    pub(crate) title: Option<(Account, Option<i32>)>,
    replacement: bool,
    /// Set on units bought in this turn's input window; cleared at the end of the turn.
    pub receipt: Option<ReceiptTag>,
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

/// The holder's own free units that no purchase of the open input window brought in.
fn ordinary(holder: i32, lot: &CargoLot) -> bool {
    lot.receipt.is_none() && uncommitted_owned(holder, *lot)
}

fn uncommitted_owned(holder: i32, lot: CargoLot) -> bool {
    lot.title
        .is_none_or(|(owner, contract)| contract.is_none() && holder_owns(holder, owner))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CargoOrigin {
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
        }
    }

    pub(crate) fn with_receipt(self, receipt: Option<ReceiptTag>) -> Self {
        Self { receipt, ..self }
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

/// A row without a lot entry has no known cost or loading origin.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CargoBasis(BTreeMap<(i32, i32), VecDeque<CargoLot>>);

impl CargoBasis {
    pub(crate) fn add(&mut self, key: (i32, i32), previous: i32, lot: CargoLot) {
        if lot.basis.is_none()
            && lot.origin.is_none()
            && lot.title.is_none()
            && lot.receipt.is_none()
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

    /// Brings a row to the form it has when the units just taken out never arrived: goods without
    /// any record are one lot at the front, and no row when nothing else is left.
    // shortcut: a row that already held only such goods before the purchase is dropped too, which
    // changes the saved bytes but no lot; keeping it would need the row's earlier form.
    fn forget_purchases(&mut self, key: (i32, i32)) {
        let Some(row) = self.0.get_mut(&key) else {
            return;
        };
        let plain = |lot: &&CargoLot| **lot == CargoLot::new(lot.units, None);
        let count = row.iter().take_while(plain).count();
        if count == row.len() {
            self.0.remove(&key);
        } else if count > 1 {
            let units = row.drain(..count).map(|lot| lot.units).sum();
            row.push_front(CargoLot::new(units, None));
        }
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
        self.take_where(key, units, |lot| uncommitted_owned(key.0, *lot))
    }

    pub(crate) fn owned_units(&self, key: (i32, i32), total: i32) -> i32 {
        total
            - self
                .0
                .get(&key)
                .into_iter()
                .flatten()
                .filter(|lot| !uncommitted_owned(key.0, **lot))
                .map(|lot| lot.units)
                .sum::<i32>()
    }

    pub(crate) fn take_where(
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

    /// 5 adds the receipt tag; only a save made in an open input window has one.
    fn version(&self) -> i32 {
        if self.tagged_lots().next().is_some() {
            5
        } else {
            4
        }
    }

    fn write(&self, w: &mut DotNetWriter<Vec<u8>>) {
        write_col(w, &self.holder);
        write_col(w, &self.good);
        write_col(w, &self.quantity);
        let version = self.version();
        for (&holder, &good) in self.holder.iter().zip(&self.good) {
            let row = self.basis.0.get(&(holder, good));
            w.write_i32(row.map_or(0, |lots| lots.len()) as i32)
                .unwrap();
            for lot in row.into_iter().flatten() {
                write_lot(w, lot);
                write_tag(version >= 5, lot.receipt, w);
            }
        }
    }

    fn read(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        let result = self.read_rows(r, version);
        self.index.rebuild(&self.holder, &self.good);
        #[cfg(feature = "testing")]
        if result.is_ok() {
            self.check_index();
        }
        result
    }

    fn begin_undo(&mut self, region: RollbackRegion) -> Option<Box<dyn PartialUndo>> {
        EditUndo::begin(self, region)
    }
}

fn write_lot(w: &mut DotNetWriter<Vec<u8>>, lot: &CargoLot) {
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
        read_lot(r, 4, units)
    }
}

fn read_origin(r: &mut DotNetReader) -> Result<Option<CargoOrigin>, IoError> {
    Ok(match r.read_u8()? {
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
    })
}

/// Reads `count` lots of a holding of `quantity` units; returns the lots and the units left unassigned.
fn read_lots(
    r: &mut DotNetReader,
    version: i32,
    quantity: i32,
    count: i32,
) -> Result<(VecDeque<CargoLot>, i32), IoError> {
    let mut remaining = quantity;
    let mut lots = VecDeque::new();
    for _ in 0..count {
        let units = r.read_i32()?;
        if !(1..=remaining).contains(&units) {
            return Err(IoError::InvalidLength);
        }
        remaining -= units;
        lots.push_back(read_lot(r, version, units)?);
    }
    Ok((lots, remaining))
}

fn read_lot(r: &mut DotNetReader, version: i32, units: i32) -> Result<CargoLot, IoError> {
    let basis = InventoryBasis::read(r)?;
    let origin = if version == 2 { None } else { read_origin(r)? };
    let basis_currency = if version >= 4 && basis.is_some() {
        InventoryBasis::read_currency(r)?
    } else {
        None
    };
    let receipt = if version >= 5 { read_tag(r)? } else { None };
    Ok(CargoLot {
        basis_currency,
        origin,
        receipt,
        ..CargoLot::new(units, basis)
    })
}

impl CargoTable {
    fn read_rows(&mut self, r: &mut DotNetReader, version: i32) -> Result<(), IoError> {
        read_list(r, &mut self.holder)?;
        read_list(r, &mut self.good)?;
        read_list(r, &mut self.quantity)?;
        if !(1..=5).contains(&version)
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
            let (lots, remaining) = read_lots(r, version, quantity, count)?;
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

    /// Counts one lookup made by the caller and the rows a full scan of the table visits.
    #[inline(always)]
    pub(crate) fn probed(&self, probe: &Probe) -> &Self {
        probe.count(Counter::CargoLookups, 1);
        probe.count(Counter::CargoLookupRows, self.count() as u64);
        self
    }

    #[cfg(feature = "probe")]
    pub(crate) fn census(&self, census: &mut crate::probe::census::Census) {
        census.room::<[i32; 3]>("cargo.rows", self.count(), self.holder.capacity());
        let (mut lots, mut room) = (0, 0);
        for row in self.basis.0.values() {
            lots += row.len();
            room += row.capacity();
        }
        census.room::<CargoLot>("cargo.basis_lots", lots, room);
    }

    pub fn holders(&self) -> &[i32] {
        &self.holder
    }

    pub fn goods(&self) -> &[i32] {
        &self.good
    }

    pub fn quantities(&self) -> &[i32] {
        &self.quantity
    }

    /// Fault injection only: moves a row's quantity away from its lots.
    #[cfg(feature = "testing")]
    pub fn skew_quantity(&mut self, row: usize, delta: i32) {
        self.quantity[row] += delta;
    }

    /// Hands the row columns to a caller that edits them detached; the table is left empty.
    pub(crate) fn take_rows(&mut self) -> (Vec<i32>, Vec<i32>, Vec<i32>) {
        self.index.rebuild(&[], &[]);
        (
            std::mem::take(&mut self.holder),
            std::mem::take(&mut self.good),
            std::mem::take(&mut self.quantity),
        )
    }

    /// Replaces the row columns, in the given row order.
    pub(crate) fn restore_rows(&mut self, holder: Vec<i32>, good: Vec<i32>, quantity: Vec<i32>) {
        assert!(holder.len() == good.len() && holder.len() == quantity.len());
        self.holder = holder;
        self.good = good;
        self.quantity = quantity;
        self.index.rebuild(&self.holder, &self.good);
    }

    /// Panics unless the index equals one rebuilt from the columns.
    #[cfg(any(test, feature = "testing"))]
    pub fn check_index(&self) {
        assert!(
            self.index.matches(&self.holder, &self.good),
            "cargo index is stale"
        );
    }

    fn find(&self, holder: i32, good: i32) -> Option<usize> {
        let row = self.index.row(holder, good);
        #[cfg(feature = "testing")]
        assert_eq!(
            row,
            (0..self.count()).find(|&r| self.holder[r] == holder && self.good[r] == good),
            "cargo index row of holder {holder}, good {good}"
        );
        row
    }

    /// The holder's rows in ascending row number.
    fn rows_of(&self, holder: i32) -> impl DoubleEndedIterator<Item = usize> + '_ {
        let rows = self.index.rows_of(holder);
        #[cfg(feature = "testing")]
        assert!(
            (0..self.count())
                .filter(|&r| self.holder[r] == holder)
                .eq(rows.iter().map(|&r| r as usize)),
            "cargo index rows of holder {holder}"
        );
        rows.iter().map(|&r| r as usize)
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

    /// The units without a title: in a lost warehouse those the player left (DEC-052).
    pub(crate) fn untitled_quantity(&self, holder: i32, good: i32) -> i32 {
        let lots = self.basis.0.get(&(holder, good)).into_iter().flatten();
        let titled = lots.filter(|lot| lot.title.is_some());
        self.quantity_of(holder, good) - titled.map(|lot| lot.units).sum::<i32>()
    }

    pub(crate) fn take_untitled(&mut self, holder: i32, good: i32, units: i32) -> Vec<CargoLot> {
        assert!((0..=self.untitled_quantity(holder, good)).contains(&units));
        let untitled = |lot: &CargoLot| lot.title.is_none();
        let lots = self.basis.take_where((holder, good), units, untitled);
        self.drop_taken(holder, good, &lots);
        lots
    }

    /// The place the goods come to owns them: a facility's title does not go along.
    pub(crate) fn move_player_lots(&mut self, from: i32, to: i32, good: i32, units: i32) {
        for lot in self.take_with_basis(from, good, units) {
            let lot = match lot.title() {
                Some(_) => lot.without_title(),
                None => lot,
            };
            self.add_lot(to, good, lot);
        }
    }

    pub fn take_with_basis(&mut self, holder: i32, good: i32, units: i32) -> Vec<CargoLot> {
        assert!(
            (0..=self.owned_quantity(holder, good)).contains(&units),
            "holder-owned cargo quantity"
        );
        let lots = self.basis.take((holder, good), units);
        self.drop_taken(holder, good, &lots);
        lots
    }

    /// Books lots out of the row columns. Units of the open input window leave the table as if
    /// they had never been in it: the other rows keep their order.
    fn drop_taken(&mut self, holder: i32, good: i32, lots: &[CargoLot]) {
        let units = lots.iter().map(|lot| lot.units).sum::<i32>();
        let bought = lots.iter().filter(|lot| lot.receipt.is_some()).count();
        if bought > 0 {
            self.basis.forget_purchases((holder, good));
        }
        match self.find(holder, good) {
            Some(row) if bought > 0 && bought == lots.len() && self.quantity[row] == units => {
                self.holder.remove(row);
                self.good.remove(row);
                self.quantity.remove(row);
                self.index.rebuild(&self.holder, &self.good);
            }
            _ => self.change_quantity(holder, good, -units),
        }
    }

    fn receipt_units(&self, holder: i32, good: i32, keep: impl Fn(ReceiptTag) -> bool) -> i32 {
        let lots = self.basis.0.get(&(holder, good)).into_iter().flatten();
        lots.filter(|lot| lot.receipt.is_some_and(&keep))
            .map(|lot| lot.units)
            .sum()
    }

    /// Units the holder still has of the purchase `id`.
    pub fn units_with_receipt(&self, holder: i32, id: ReceiptId) -> i32 {
        self.rows_of(holder)
            .map(|r| self.receipt_units(holder, self.good[r], |tag| tag.0 == id))
            .sum()
    }

    /// The units that `take_untagged` can take.
    pub(crate) fn untagged_quantity(&self, holder: i32, good: i32) -> i32 {
        let lots = self.basis.0.get(&(holder, good)).into_iter().flatten();
        let others = lots.filter(|lot| !ordinary(holder, lot));
        self.quantity_of(holder, good) - others.map(|lot| lot.units).sum::<i32>()
    }

    /// `take_with_basis`, passing over the units bought in the open input window.
    pub(crate) fn take_untagged(&mut self, holder: i32, good: i32, units: i32) -> Vec<CargoLot> {
        assert!((0..=self.untagged_quantity(holder, good)).contains(&units));
        self.change_quantity(holder, good, -units);
        self.basis
            .take_where((holder, good), units, |lot| ordinary(holder, lot))
    }

    /// Removes the holder's units of the purchase `id`.
    pub(crate) fn remove_receipt(&mut self, holder: i32, good: i32, id: ReceiptId) {
        let bought = |tag: ReceiptTag| tag.0 == id;
        let units = self.receipt_units(holder, good, bought);
        let lots = self
            .basis
            .take_where((holder, good), units, |lot| lot.receipt.is_some_and(bought));
        self.drop_taken(holder, good, &lots);
    }

    /// Every lot bought in the open input window, with its holder and good.
    pub(crate) fn tagged_lots(
        &self,
    ) -> impl Iterator<Item = (i32, i32, CargoLot, ReceiptTag)> + '_ {
        self.basis.0.iter().flat_map(|(&(holder, good), lots)| {
            lots.iter()
                .filter_map(move |lot| Some((holder, good, *lot, lot.receipt?)))
        })
    }

    pub(crate) fn clear_receipts(&mut self) {
        for lot in self.basis.0.values_mut().flatten() {
            lot.receipt = None;
        }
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

    #[cfg(test)]
    pub(crate) fn first_lot(&self, holder: i32, good: i32) -> Option<CargoLot> {
        let units = self.owned_quantity(holder, good);
        if units <= 0 {
            return None;
        }
        let Some(lots) = self.basis.0.get(&(holder, good)) else {
            return Some(CargoLot::new(units, None));
        };
        lots.iter()
            .copied()
            .find(|lot| uncommitted_owned(holder, *lot))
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
                self.index.push(self.count(), holder, good);
                self.holder.push(holder);
                self.good.push(good);
                self.quantity.push(next as i32);
            }
            Some(r) if next == 0 => self.remove_row_swap_back(r),
            Some(r) => self.quantity[r] = next as i32,
        }
    }

    fn remove_row_swap_back(&mut self, row: usize) {
        let last = self.count() - 1;
        let moved = (row != last).then(|| (self.holder[last], self.good[last]));
        self.index
            .swap_remove(row, (self.holder[row], self.good[row]), moved);
        self.holder.swap_remove(row);
        self.good.swap_remove(row);
        self.quantity.swap_remove(row);
    }

    /// Clears the holder's own stock while retaining goods held for a client.
    pub fn clear(&mut self, holder: i32) {
        let goods: Vec<i32> = self.rows_of(holder).rev().map(|r| self.good[r]).collect();
        for good in goods {
            let units = self.owned_quantity(holder, good);
            self.take_with_basis(holder, good, units);
        }
    }

    /// C# `Collect`: the holder's `(good, quantity)` rows, sorted by good.
    pub fn collect(&self, holder: i32) -> Vec<(i32, i32)> {
        let mut items: Vec<(i32, i32)> = self
            .rows_of(holder)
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
        for r in self.rows_of(holder) {
            let g = self.good[r] as usize;
            weight += i64::from(self.quantity[r]) * i64::from(unit_weight[g]);
            size += i64::from(self.quantity[r]) * i64::from(unit_size[g]);
        }
        (weight, size)
    }
}

#[cfg(test)]
mod tests;
