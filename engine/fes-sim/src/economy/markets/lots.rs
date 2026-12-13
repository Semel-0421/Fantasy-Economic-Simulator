//! A named lot is the physical stock. Price signals never create or consume title.
use super::MarketStore;
use crate::agents::{AgentTable, FacilityTable, GroupTable};
use crate::context::SimContext;
use crate::error::SimError;
use crate::stats::Account;
use crate::world::NodeTable;
use fes_core::io::{DotNetReader, DotNetWriter, IoError};
use std::collections::{BTreeMap, BTreeSet};

/// Resolve a valid titled account to its cash currency, independently of the shelf's location.
pub(crate) fn lot_owner_currency(
    world: &crate::WorldState,
    nodes: &NodeTable,
    owner: Account,
) -> Option<i32> {
    let home = match owner {
        Account::Player(currency) => {
            return (0..nodes.continent_count())
                .contains(&currency)
                .then_some(currency)
        }
        Account::Households(id)
            if (id as usize) < nodes.count() && world.household_account_node(id) == id =>
        {
            Some(id)
        }
        Account::Merchant(id) => world
            .try_get::<AgentTable>()?
            .home
            .get(id as usize)
            .copied(),
        Account::Facility(id) => world
            .try_get::<FacilityTable>()?
            .node
            .get(id as usize)
            .copied(),
        Account::Group(id) => world
            .try_get::<GroupTable>()?
            .node
            .get(id as usize)
            .copied(),
        _ => None,
    }?;
    nodes.continent.get(home as usize).copied()
}

mod basis;
mod pledges;
mod reservations;
mod succession;
#[cfg(test)]
mod tests;
pub use basis::{InventoryBasis, LotTax};
use pledges::Pledge;
use reservations::Reservation;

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
}

/// The signed agency and its custodian. The lot's owner remains the consignor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShelfCustody {
    pub contract: i32,
    pub custodian: Account,
}

impl ShelfCustody {
    fn read_lot(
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

    fn write_lot(custody: Option<Self>, w: &mut DotNetWriter<Vec<u8>>, version: i32) {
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

    fn allocate(self, units: i32) -> Self {
        Self {
            units,
            basis: self.basis.map(|basis| basis.allocate(units, self.units)),
            ..self
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct CellLots {
    entries: Vec<LotFill>,
    units: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LotBook {
    cells: BTreeMap<usize, CellLots>,
    agency_cells: BTreeSet<usize>,
    // Legacy funding paths pay in shelf currency. Only household FX quotes may reach these lots.
    foreign_sales: BTreeSet<(usize, Account)>,
    next_sequence: u64,
    pledges: BTreeMap<u64, Pledge>,
    pledges_by_cell: BTreeMap<usize, BTreeSet<u64>>,
    reservations: BTreeMap<(usize, usize), Reservation>,
}

pub(super) fn owner_key(owner: Account) -> Option<(u8, i32)> {
    let key = match owner {
        Account::Households(id) => (0, id),
        Account::Merchant(id) => (1, id),
        Account::Facility(id) => (2, id),
        Account::Group(id) => (3, id),
        Account::Player(id) => (4, id),
        _ => return None,
    };
    (key.1 >= 0).then_some(key)
}

pub(super) fn decode_owner(tag: u8, id: i32) -> Result<Account, IoError> {
    if id < 0 {
        return Err(IoError::InvalidLength);
    }
    match tag {
        0 => Ok(Account::Households(id)),
        1 => Ok(Account::Merchant(id)),
        2 => Ok(Account::Facility(id)),
        3 => Ok(Account::Group(id)),
        4 => Ok(Account::Player(id)),
        _ => Err(IoError::InvalidLength),
    }
}

impl MarketStore {
    pub(crate) fn refresh_sale_currencies(ctx: &mut SimContext) {
        let Some(markets) = ctx.world.try_get::<Self>() else {
            return;
        };
        let Some(nodes) = ctx.services.try_get::<NodeTable>() else {
            return;
        };
        let foreign = markets
            .titled_lots()
            .filter_map(|(cell, lot)| {
                let market = markets.market_for_cell(cell);
                let currency = crate::world::node_currency(nodes, market);
                (lot_owner_currency(&ctx.world, nodes, lot.owner) != Some(currency))
                    .then_some((cell, lot.owner))
            })
            .collect();
        ctx.world.get_mut::<Self>().lots.foreign_sales = foreign;
    }
    /// Deposit already removed goods exactly once. No payment occurs at intake.
    pub fn consign_owned(&mut self, cell: usize, owner: Account, units: i32) -> bool {
        self.consign_owned_at(cell, owner, units, None, None)
    }

    pub fn consign_owned_with_basis(
        &mut self,
        cell: usize,
        owner: Account,
        units: i32,
        basis: InventoryBasis,
    ) -> bool {
        let currency = match owner {
            Account::Player(currency) => Some(currency),
            _ => None,
        };
        self.consign_owned_at(cell, owner, units, Some(basis), currency)
    }

    pub(crate) fn consign_owned_at(
        &mut self,
        cell: usize,
        owner: Account,
        units: i32,
        basis: Option<InventoryBasis>,
        basis_currency: Option<i32>,
    ) -> bool {
        if cell >= self.cell_count()
            || !self
                .lots
                .deposit(cell, owner, units, self.price[cell], basis, basis_currency)
        {
            return false;
        }
        self.deposited_owned[cell] = self.deposited_owned[cell].saturating_add(units);
        true
    }

    pub(crate) fn consign_agency(
        &mut self,
        cell: usize,
        stock: (Account, i32, Option<InventoryBasis>, Option<i32>),
        agency: ShelfCustody,
    ) -> Option<i32> {
        let id = i32::try_from(self.lots.next_sequence).ok()?;
        let (owner, units, basis, currency) = stock;
        if !self.consign_owned_at(cell, owner, units, basis, currency) {
            return None;
        }
        self.lots.cells.get_mut(&cell)?.entries.last_mut()?.agency = Some(agency);
        self.lots.agency_cells.insert(cell);
        Some(id)
    }

    pub fn consign_room(&self, cell: usize) -> i32 {
        if cell < self.cell_count() {
            self.lots.consign_room(cell)
        } else {
            0
        }
    }

    pub fn owned_units(&self, cell: usize) -> i32 {
        self.lots.units(cell)
    }

    pub(crate) fn has_agency_stock(&self, cell: usize) -> bool {
        self.lots.agency_cells.contains(&cell)
    }

    pub fn owned_by(&self, cell: usize, owner: Account) -> i32 {
        self.lots.owned_by(cell, owner)
    }

    /// All physical titles, including reservations and pledges still in custody.
    pub fn titled_lots(&self) -> impl Iterator<Item = (usize, LotFill)> + '_ {
        self.lots
            .cells
            .iter()
            .flat_map(|(&cell, lots)| lots.entries.iter().copied().map(move |lot| (cell, lot)))
    }

    pub(crate) fn title_units(&self, cell: usize, owner: Account) -> i32 {
        self.lots.cells.get(&cell).map_or(0, |lots| {
            lots.entries
                .iter()
                .filter(|lot| lot.owner == owner)
                .map(|lot| lot.units)
                .sum()
        })
    }

    pub(crate) fn player_consignment_cells(&self) -> impl Iterator<Item = usize> + '_ {
        self.lots.cells.iter().filter_map(|(&cell, lots)| {
            lots.entries
                .iter()
                .any(|lot| matches!(lot.owner, Account::Player(_)))
                .then_some(cell)
        })
    }

    pub(crate) fn pledged_by(&self, cell: usize, owner: Account) -> i32 {
        self.lots
            .cell_pledges(cell)
            .filter(|lot| lot.owner == owner)
            .map(|lot| lot.units)
            .sum()
    }

    pub(crate) fn held_by(&self, cell: usize, owner: Account) -> i32 {
        self.lots
            .cell_reservations(cell)
            .chain(self.lots.cell_pledges(cell))
            .filter(|lot| lot.owner == owner)
            .map(|lot| lot.units)
            .sum()
    }

    pub fn eligible_owned_units(
        &self,
        cell: usize,
        buyer: Account,
        eligible: impl Fn(Account) -> bool,
    ) -> i32 {
        self.lots.units_where(cell, |lot| {
            lot.agency.is_none()
                && lot.owner != buyer
                && self.lots.local_sale(cell, lot.owner)
                && eligible(lot.owner)
        })
    }

    pub(crate) fn has_title(&self, account: Account) -> bool {
        self.lots
            .cells
            .values()
            .any(|cell| cell.entries.iter().any(|lot| lot.owner == account))
    }

    pub(crate) fn validate_lot_owners(&self, ctx: &SimContext) -> Result<(), SimError> {
        crate::agents::order_system::validate_orders(ctx)?;
        self.lots.validate_orders(ctx)?;
        let nodes = ctx.services.get::<NodeTable>();
        let groups = ctx.world.try_get::<GroupTable>();
        let owner_currency = |owner| lot_owner_currency(&ctx.world, nodes, owner);
        for (&cell, lots) in &self.lots.cells {
            if let Some(lot) = lots
                .entries
                .iter()
                .find(|lot| owner_currency(lot.owner).is_none())
            {
                return Err(SimError::Invalid(format!(
                    "Invalid market lot owner {:?} for cell {cell}.",
                    lot.owner
                )));
            }
            if lots.entries.iter().any(|lot| {
                lot.basis_currency
                    .is_some_and(|id| !(0..nodes.continent_count()).contains(&id))
            }) {
                return Err(SimError::Invalid(format!(
                    "Invalid acquisition currency for cell {cell}."
                )));
            }
        }
        for &(market, owner) in self.commission_carry.keys() {
            if owner_currency(owner).is_none() {
                return Err(SimError::Invalid(format!(
                    "Invalid commission owner {owner:?} for market {market}."
                )));
            }
        }
        crate::agents::intermediation::agency::validate_shelf(ctx, self)?;
        self.validate_storage_owners(
            ctx.turn(),
            groups,
            ctx.world.try_get::<crate::agents::ContractTable>(),
            owner_currency,
        )
    }

    pub fn quote_owned(&self, cell: usize, buyer: Account, units: i32) -> Vec<LotFill> {
        self.lots.quote(cell, buyer, units)
    }

    /// The caller supplies canonical accounts and filters sellers it can actually pay.
    pub fn quote_owned_where(
        &self,
        cell: usize,
        buyer: Account,
        units: i32,
        eligible: impl Fn(Account) -> bool,
    ) -> Vec<LotFill> {
        self.lots
            .select(cell, units, self.lots.next_sequence, |lot| {
                lot.agency.is_none()
                    && lot.owner != buyer
                    && self.lots.local_sale(cell, lot.owner)
                    && eligible(lot.owner)
            })
    }

    pub(crate) fn quote_shelf(
        &self,
        cell: usize,
        buyer: Account,
        units: i32,
        eligible: impl Fn(&LotFill) -> bool,
    ) -> Vec<LotFill> {
        self.lots
            .select(cell, units, self.lots.next_sequence, |lot| {
                lot.owner != buyer && eligible(lot)
            })
    }

    /// Reduce a quote using its original lot's basis, even when some stock is on hold.
    pub(crate) fn clip_fill(&self, cell: usize, fill: LotFill, units: i32) -> LotFill {
        if units == fill.units {
            return fill;
        }
        let entries = &self.lots.cells[&cell].entries;
        let index = entries
            .binary_search_by_key(&fill.sequence, |lot| lot.sequence)
            .unwrap();
        entries[index].allocate(units)
    }

    /// Commit a funded quote, checking its complete allocation before changing any lot.
    pub fn consume_owned(&mut self, cell: usize, fills: &[LotFill]) -> bool {
        if !self.lots.consume(cell, fills) {
            return false;
        }
        let units: i32 = fills.iter().map(|fill| fill.units).sum();
        if units > 0 {
            self.sold_owned[cell] = self.sold_owned[cell].saturating_add(units);
        }
        true
    }

    /// Withdraw the owner's earliest available units without recording a sale.
    pub fn withdraw_owned(&mut self, cell: usize, owner: Account, units: i32) -> i32 {
        self.withdraw_owned_with_basis(cell, owner, units)
            .iter()
            .map(|fill| fill.units)
            .sum()
    }

    pub fn withdraw_owned_with_basis(
        &mut self,
        cell: usize,
        owner: Account,
        units: i32,
    ) -> Vec<LotFill> {
        let fills = self
            .lots
            .select(cell, units, self.lots.next_sequence, |lot| {
                lot.owner == owner && lot.agency.is_none()
            });
        self.lots.remove(cell, &fills).expect("fresh withdrawal");
        fills
    }

    pub(crate) fn recall_agency(&mut self, cell: usize, id: i32, units: i32) -> Vec<LotFill> {
        let fills = self
            .lots
            .select(cell, units, self.lots.next_sequence, |lot| {
                lot.agency.is_some_and(|agency| agency.contract == id)
            });
        self.lots.remove(cell, &fills).expect("fresh agency recall");
        fills
    }

    pub(crate) fn release_agency(&mut self, cell: usize, id: i32) {
        let Some(lots) = self.lots.cells.get_mut(&cell) else {
            return;
        };
        for lot in lots
            .entries
            .iter_mut()
            .filter(|lot| lot.agency.is_some_and(|agency| agency.contract == id))
        {
            lot.agency = None;
        }
        self.lots.refresh_agency_cell(cell);
    }

    /// Apportion one physical loss by largest remainder; earlier lots win integer ties.
    /// Charge physical losses to the owners, including reserved or pledged lots.
    pub fn spoil_with_owners(&mut self, cell: usize, units: i64) -> (i64, Vec<LotFill>) {
        let total = i64::from(self.lots.physical_units(cell));
        let lost = units.clamp(0, total);
        if lost == 0 {
            return (0, Vec::new());
        }
        let Some(lots) = self.lots.cells.get(&cell) else {
            return (0, Vec::new());
        };
        let quota = |n: i64| {
            let weight = i128::from(n) * i128::from(lost);
            (
                (weight / i128::from(total)) as i64,
                (weight % i128::from(total)) as i64,
            )
        };
        let mut base = 0;
        let mut fills = Vec::with_capacity(lots.entries.len());
        let mut remainders = Vec::with_capacity(lots.entries.len() + 1);
        for (index, lot) in lots.entries.iter().enumerate() {
            let (floor, remainder) = quota(i64::from(lot.units));
            fills.push(LotFill {
                units: floor as i32,
                ..*lot
            });
            if remainder > 0 {
                remainders.push((std::cmp::Reverse(remainder), index));
            }
            base += floor;
        }
        remainders.sort_unstable();
        for (_, index) in remainders.into_iter().take((lost - base) as usize) {
            fills[index].units += 1;
        }
        for (lot, fill) in lots.entries.iter().zip(&mut fills) {
            *fill = lot.allocate(fill.units);
        }
        fills.retain(|fill| fill.units > 0);
        self.lots
            .remove(cell, &fills)
            .expect("loss within lot quantities");
        self.lots.adjust_reservations_after_loss(cell, &fills);
        (0, fills)
    }
}

impl CellLots {
    fn read(
        r: &mut DotNetReader,
        length: usize,
        version: i32,
        next_sequence: u64,
        seen: &mut BTreeSet<u64>,
    ) -> Result<Self, IoError> {
        let mut lots = CellLots::default();
        for _ in 0..length {
            let sequence = r.read_u64()?;
            let tag = r.read_u8()?;
            let id = r.read_i32()?;
            let units = r.read_i32()?;
            let intake_price = if version >= 7 { r.read_i32()? } else { 0 };
            let basis = if version >= 8 {
                InventoryBasis::read(r)?
            } else {
                None
            };
            if intake_price < 0
                || sequence >= next_sequence
                || !seen.insert(sequence)
                || units <= 0
                || lots
                    .entries
                    .last()
                    .is_some_and(|lot| lot.sequence >= sequence)
            {
                return Err(IoError::InvalidLength);
            }
            let owner = decode_owner(tag, id)?;
            let basis_currency = if version >= 11 && basis.is_some() {
                InventoryBasis::read_currency(r)?
            } else {
                None
            };
            let agency = ShelfCustody::read_lot(r, owner, version)?;
            lots.units = lots
                .units
                .checked_add(units)
                .ok_or(IoError::InvalidLength)?;
            lots.entries.push(LotFill {
                sequence,
                owner,
                units,
                intake_price,
                basis,
                basis_currency,
                agency,
            });
        }
        Ok(lots)
    }
}

impl LotBook {
    pub(super) fn has_agency_custody(&self) -> bool {
        !self.agency_cells.is_empty()
    }

    pub fn consign_room(&self, cell: usize) -> i32 {
        let sequence_room = (u64::MAX - self.next_sequence).min(i32::MAX as u64) as i32;
        sequence_room.min(i32::MAX - self.physical_units(cell))
    }

    pub fn consign_at(
        &mut self,
        cell: usize,
        owner: Account,
        units: i32,
        intake_price: i32,
    ) -> bool {
        self.deposit(cell, owner, units, intake_price, None, None)
    }

    pub fn consign_with_basis(
        &mut self,
        cell: usize,
        owner: Account,
        units: i32,
        intake_price: i32,
        basis: InventoryBasis,
    ) -> bool {
        self.deposit(cell, owner, units, intake_price, Some(basis), None)
    }

    pub(crate) fn deposit(
        &mut self,
        cell: usize,
        owner: Account,
        units: i32,
        intake_price: i32,
        basis: Option<InventoryBasis>,
        basis_currency: Option<i32>,
    ) -> bool {
        if intake_price < 0
            || units <= 0
            || units > self.consign_room(cell)
            || owner_key(owner).is_none()
            || basis.is_some_and(|basis| !basis.is_valid())
            || basis_currency.is_some_and(|currency| currency < 0 || basis.is_none())
        {
            return false;
        }
        let sequence = self.next_sequence;
        self.next_sequence += 1;
        let lots = self.cells.entry(cell).or_default();
        lots.entries.push(LotFill {
            owner,
            units,
            intake_price,
            sequence,
            basis,
            basis_currency,
            agency: None,
        });
        lots.units += units;
        true
    }

    pub(crate) fn reserve_for_foreign_settlement(&mut self, cell: usize, owner: Account) {
        self.foreign_sales.insert((cell, owner));
    }

    pub fn owned_by(&self, cell: usize, owner: Account) -> i32 {
        self.units_where(cell, |lot| lot.owner == owner && lot.agency.is_none())
    }

    fn units_where(&self, cell: usize, eligible: impl Fn(&LotFill) -> bool) -> i32 {
        self.cells.get(&cell).map_or(0, |lots| {
            lots.entries
                .iter()
                .filter(|lot| eligible(lot))
                .map(|lot| lot.units - self.held_units(cell, lot.sequence))
                .sum()
        })
    }

    pub fn units(&self, cell: usize) -> i32 {
        if self.foreign_sales.is_empty() && !self.agency_cells.contains(&cell) {
            return self.physical_units(cell) - self.reserved_total(cell);
        }
        self.units_where(cell, |lot| {
            lot.agency.is_none() && self.local_sale(cell, lot.owner)
        })
    }

    fn local_sale(&self, cell: usize, owner: Account) -> bool {
        !self.foreign_sales.contains(&(cell, owner))
    }

    pub(crate) fn physical_units(&self, cell: usize) -> i32 {
        self.cells.get(&cell).map_or(0, |lots| lots.units)
    }

    pub fn quote(&self, cell: usize, buyer: Account, units: i32) -> Vec<LotFill> {
        self.quote_before(cell, buyer, units, self.next_sequence)
    }

    pub(crate) fn arrival_cutoff(&self) -> u64 {
        self.next_sequence
    }

    pub(crate) fn units_before(&self, cell: usize, cutoff: u64) -> i32 {
        self.cells.get(&cell).map_or(0, |lots| {
            lots.entries
                .iter()
                .take_while(|lot| lot.sequence < cutoff)
                .filter(|lot| lot.agency.is_none() && self.local_sale(cell, lot.owner))
                .map(|lot| lot.units - self.held_units(cell, lot.sequence))
                .sum()
        })
    }

    pub(crate) fn quote_before(
        &self,
        cell: usize,
        buyer: Account,
        units: i32,
        cutoff: u64,
    ) -> Vec<LotFill> {
        self.select(cell, units, cutoff, |lot| {
            lot.agency.is_none() && lot.owner != buyer && self.local_sale(cell, lot.owner)
        })
    }

    pub fn consume(&mut self, cell: usize, fills: &[LotFill]) -> bool {
        ((self.reservations.is_empty() && self.pledges.is_empty())
            || fills.iter().all(|fill| {
                self.lot(cell, fill.sequence).is_some_and(|lot| {
                    fill.units <= lot.units - self.held_units(cell, fill.sequence)
                })
            }))
            && self.remove(cell, fills).is_some()
    }

    fn select(
        &self,
        cell: usize,
        mut units: i32,
        cutoff: u64,
        eligible: impl Fn(&LotFill) -> bool,
    ) -> Vec<LotFill> {
        let mut fills = Vec::new();
        let Some(lots) = self.cells.get(&cell) else {
            return fills;
        };
        let candidates = || lots.entries.iter().take_while(|lot| lot.sequence < cutoff);
        let households = candidates().filter(|lot| matches!(lot.owner, Account::Households(_)));
        let ordinary = candidates().filter(|lot| !matches!(lot.owner, Account::Households(_)));
        for lot in households.chain(ordinary) {
            if units <= 0 {
                break;
            }
            if !eligible(lot) {
                continue;
            }
            let take = (lot.units - self.held_units(cell, lot.sequence)).min(units);
            if take > 0 {
                fills.push(lot.allocate(take));
                units -= take;
            }
        }
        fills
    }
    fn remove(&mut self, cell: usize, fills: &[LotFill]) -> Option<()> {
        if fills.is_empty() {
            return Some(());
        }
        let lots = self.cells.get_mut(&cell)?;
        let mut indices = Vec::with_capacity(fills.len());
        for fill in fills {
            let index = lots
                .entries
                .binary_search_by_key(&fill.sequence, |lot| lot.sequence)
                .ok()?;
            let lot = &lots.entries[index];
            if lot.owner != fill.owner
                || !(1..=lot.units).contains(&fill.units)
                || lot.allocate(fill.units).basis != fill.basis
                || lot.basis_currency != fill.basis_currency
                || lot.agency != fill.agency
            {
                return None;
            }
            indices.push((index, fill));
        }
        indices.sort_unstable_by_key(|&(index, _)| index);
        if indices.windows(2).any(|pair| pair[0].0 == pair[1].0) {
            return None;
        }
        let units = fills.iter().map(|fill| fill.units).sum::<i32>();
        for (index, fill) in indices {
            let lot = &mut lots.entries[index];
            lot.units -= fill.units;
            if let (Some(basis), Some(sold)) = (&mut lot.basis, fill.basis) {
                basis.subtract(sold);
            }
        }
        lots.units -= units;
        if lots.units == 0 {
            self.cells.remove(&cell);
        } else {
            lots.entries.retain(|lot| lot.units > 0);
        }
        if self.agency_cells.contains(&cell) {
            self.refresh_agency_cell(cell);
        }
        Some(())
    }

    fn refresh_agency_cell(&mut self, cell: usize) {
        if self
            .cells
            .get(&cell)
            .is_none_or(|lots| lots.entries.iter().all(|lot| lot.agency.is_none()))
        {
            self.agency_cells.remove(&cell);
        }
    }

    pub(super) fn write(&self, w: &mut DotNetWriter<Vec<u8>>, version: i32) {
        w.write_u64(self.next_sequence).unwrap();
        w.write_u32(self.cells.len() as u32).unwrap();
        for (&cell, lots) in &self.cells {
            w.write_u32(cell as u32).unwrap();
            w.write_u32(lots.entries.len() as u32).unwrap();
            for lot in &lots.entries {
                let (tag, id) = owner_key(lot.owner).expect("a real goods owner");
                w.write_u64(lot.sequence).unwrap();
                w.write_u8(tag).unwrap();
                w.write_i32(id).unwrap();
                w.write_i32(lot.units).unwrap();
                w.write_i32(lot.intake_price).unwrap();
                InventoryBasis::write(lot.basis, w);
                if lot.basis.is_some() {
                    w.write_i32(lot.basis_currency.unwrap_or(-1)).unwrap();
                }
                ShelfCustody::write_lot(lot.agency, w, version);
            }
        }
    }

    pub(super) fn read(
        r: &mut DotNetReader,
        cell_count: usize,
        version: i32,
    ) -> Result<Self, IoError> {
        let next_sequence = r.read_u64()?;
        let count = r.read_u32()? as usize;
        if count > cell_count || count > r.remaining() / 25 {
            return Err(IoError::InvalidLength);
        }
        let mut cells = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for _ in 0..count {
            let cell = r.read_u32()? as usize;
            let length = r.read_u32()? as usize;
            if cell >= cell_count
                || cells
                    .last_key_value()
                    .is_some_and(|(&previous, _)| cell <= previous)
                || length == 0
                || length > r.remaining() / 17
            {
                return Err(IoError::InvalidLength);
            }
            let lots = CellLots::read(r, length, version, next_sequence, &mut seen)?;
            cells.insert(cell, lots);
        }
        let agency_cells = cells
            .iter()
            .filter(|(_, lots)| lots.entries.iter().any(|lot| lot.agency.is_some()))
            .map(|(&cell, _)| cell)
            .collect();
        let mut book = Self {
            cells,
            agency_cells,
            foreign_sales: BTreeSet::new(),
            next_sequence,
            reservations: BTreeMap::new(),
            pledges: BTreeMap::new(),
            pledges_by_cell: BTreeMap::new(),
        };
        if version >= 6 {
            book.read_reservations(r, cell_count)?;
        }
        if version >= 7 {
            book.read_pledges(r, cell_count)?;
        }
        if r.remaining() != 0 {
            return Err(IoError::InvalidLength);
        }
        Ok(book)
    }
}
