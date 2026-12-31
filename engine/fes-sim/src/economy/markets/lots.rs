//! A named lot is the physical stock. Price signals never create or consume title.
use super::MarketStore;
use crate::agents::cargo::CargoLot;
use crate::agents::receipts::{read_tag, write_tag, ReceiptId, ReceiptTag};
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
        Account::Noble(_) | Account::BankReserve(_) | Account::CrownPurse(_) => {
            return sovereign_seat(world, nodes, owner).map(|(_, continent)| continent)
        }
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
pub(super) mod cursor;
mod intake;
mod join;
mod mark;
mod pledges;
mod queries;
mod record;
mod reservations;

fn custody_account(custody: &ShelfCustody) -> Account {
    let ShelfCustody {
        contract: _,
        custodian,
    } = custody;
    *custodian
}

fn fill_row_accounts(fill: &LotFill) -> [Option<Account>; 3] {
    let LotFill {
        sequence: _,
        owner,
        units: _,
        intake_price: _,
        basis: _,
        basis_currency: _,
        agency,
        on_order: _,
        mark,
    } = fill;
    [
        Some(*owner),
        agency.as_ref().map(custody_account),
        mark.map(|seal| Account::Facility(seal.maker)),
    ]
}

impl LotBook {
    pub(super) fn lot_row_accounts(&self) -> impl Iterator<Item = Account> + '_ {
        let Self {
            cells,
            custody,
            receipts: _,       // Tags by physical lot sequence.
            pending_intake: _, // Only space and sequence numbers, by market cell.
            foreign_sales,
            next_sequence: _,
            quarter_start: _,
            pledges,
            pledges_by_cell: _, // Derived index of pledge ids per cell.
            reservations,
            sovereign_cells: _, // Derived index of cells with sovereign owners.
            traders: trader_shelves::TraderShelves { cells: _ }, // Derived from physical lots.
            sovereign_fills: _, // Owners are limited to noble and national accounts.
        } = self;
        let lots = cells
            .values()
            .flat_map(|CellLots { entries, units: _ }| entries);
        let stock = lots.flat_map(|lot| {
            let StoredLot {
                sequence: _,
                owner,
                units: _,
                intake_price: _,
                basis: _,
                basis_currency: _,
                on_order: _,
                mark,
            } = lot;
            [
                Some(*owner),
                mark.get().map(|seal| Account::Facility(seal.maker)),
            ]
        });
        let agencies = custody
            .values()
            .flat_map(|entries| entries.values())
            .map(custody_account);
        let foreign = foreign_sales.iter().map(|&(_, owner)| owner);
        let pledged = pledges.values().flat_map(Pledge::row_accounts);
        let held = reservations.values().flat_map(Reservation::row_accounts);
        stock
            .flatten()
            .chain(agencies)
            .chain(foreign)
            .chain(pledged)
            .chain(held)
    }

    #[cfg(any(test, feature = "testing"))]
    pub(super) fn dump_row_accounts(&self, account: Account, dump: &mut String) {
        use std::fmt::Write;

        for (&cell, lots) in &self.cells {
            let custody = self.custody.get(&cell);
            let fills = lots.entries.iter().map(|lot| lot.fill(custody));
            for fill in fills.filter(|fill| fill_row_accounts(fill).contains(&Some(account))) {
                let tag = self.receipts.get(&fill.sequence);
                writeln!(dump, "cell {cell} lot: {fill:?}, receipt: {tag:?}").unwrap();
            }
        }
        for (&cell, custody) in &self.custody {
            for (&sequence, agency) in custody
                .iter()
                .filter(|(_, a)| custody_account(a) == account)
            {
                writeln!(dump, "cell {cell} lot {sequence} custody: {agency:?}").unwrap();
            }
        }
        for &(cell, owner) in &self.foreign_sales {
            if owner == account {
                writeln!(dump, "cell {cell} foreign sale: f").unwrap();
            }
        }
        for (id, pledge) in &self.pledges {
            if pledge.row_accounts().any(|a| a == account) {
                writeln!(dump, "pledge {id}: {pledge:?}").unwrap();
            }
        }
        for (key, reservation) in &self.reservations {
            if reservation.row_accounts().any(|a| a == account) {
                writeln!(dump, "reservation {key:?}: {reservation:?}").unwrap();
            }
        }
    }
}

#[cfg(test)]
mod restore_tests;
mod shelf_view;
mod sovereign;
#[cfg(test)]
mod sovereign_load_tests;
#[cfg(test)]
mod sovereign_tests;
mod succession;
#[cfg(test)]
mod tests;
mod trader_shelves;
pub use basis::{InventoryBasis, LotTax};
pub(crate) use join::join_deliveries;
pub use mark::LotMark;
pub(crate) use mark::{unseal, SEALED};
pub use pledges::HeldLien;
use pledges::Pledge;
use queries::Holds;
use record::{CellCustody, KnownCurrency, StoredLot};
pub use record::{LotFill, ShelfCustody};
use reservations::Reservation;
pub(crate) use shelf_view::{player_consign_room, ShelfView};
pub(crate) use sovereign::admits_fill;
pub use sovereign::{consign_sovereign, is_sovereign, sovereign_seat, SovereignFill};
pub(crate) use succession::{KeptOwnerCurrencies, OwnerCells};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct CellLots {
    entries: Vec<StoredLot>,
    units: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LotBook {
    cells: BTreeMap<usize, CellLots>,
    custody: BTreeMap<usize, CellCustody>,
    /// By lot sequence: units the player consigned from a purchase of the open input window.
    receipts: BTreeMap<u64, ReceiptTag>,
    pending_intake: intake::PendingIntake,
    // Legacy funding paths pay in shelf currency. Only household FX quotes may reach these lots.
    foreign_sales: BTreeSet<(usize, Account)>,
    next_sequence: u64,
    /// The first sequence of the current quarter of arrival.
    quarter_start: u64,
    pledges: BTreeMap<u64, Pledge>,
    pledges_by_cell: BTreeMap<usize, BTreeSet<u64>>,
    reservations: BTreeMap<(usize, usize), Reservation>,
    /// Cells holding a sovereign lot; derived, not saved.
    sovereign_cells: BTreeSet<usize>,
    traders: trader_shelves::TraderShelves,
    sovereign_fills: Vec<sovereign::SovereignFill>,
}

pub(super) fn owner_key(owner: Account) -> Option<(u8, i32)> {
    let key = match owner {
        Account::Households(id) => (0, id),
        Account::Merchant(id) => (1, id),
        Account::Facility(id) => (2, id),
        Account::Group(id) => (3, id),
        Account::Player(id) => (4, id),
        Account::Noble(id) => (5, id),
        Account::BankReserve(id) => (6, id),
        Account::CrownPurse(id) => (7, id),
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
        5 => Ok(Account::Noble(id)),
        6 => Ok(Account::BankReserve(id)),
        7 => Ok(Account::CrownPurse(id)),
        _ => Err(IoError::InvalidLength),
    }
}

impl MarketStore {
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

    /// Consigns a lot out of the player's cart, keeping its cost, its mark and its receipt tag.
    pub(crate) fn consign_cargo(&mut self, cell: usize, owner: Account, lot: CargoLot) -> bool {
        let sequence = self.lots.next_sequence;
        if !self.consign_owned_at(cell, owner, lot.units, lot.basis, lot.basis_currency) {
            return false;
        }
        if let Some(tag) = lot.receipt {
            self.lots.receipts.insert(sequence, tag);
        }
        if lot.on_order {
            self.lots.mark_last(cell);
        }
        self.seal_last(cell, lot.mark);
        true
    }

    /// Units in the cell's shelf lots that the player consigned from the purchase `id`.
    pub fn consigned_with_receipt(&self, cell: usize, id: ReceiptId) -> i32 {
        self.lots.receipt_units(cell, |tag| tag.0 == id)
    }

    /// Every shelf lot that the player consigned from a purchase of the open input window.
    pub(crate) fn tagged_lots(&self) -> impl Iterator<Item = (usize, LotFill, ReceiptTag)> + '_ {
        let tagged = self.lots.has_receipts();
        let lots = tagged.then(|| self.titled_lots()).into_iter().flatten();
        lots.filter_map(|(cell, lot)| {
            let tag = *self.lots.receipts.get(&lot.sequence)?;
            Some((cell, lot, tag))
        })
    }

    pub(crate) fn clear_receipts(&mut self) {
        self.lots.receipts.clear();
    }

    pub(crate) fn consign_agency(
        &mut self,
        cell: usize,
        stock: (Account, i32, Option<InventoryBasis>, Option<i32>),
        agency: ShelfCustody,
    ) -> Option<i32> {
        let price = *self.price.get(cell)?;
        if is_sovereign(agency.custodian) {
            return None;
        }
        let id = self.lots.deposit_agency(cell, stock, price, agency)?;
        self.deposited_owned[cell] = self.deposited_owned[cell].saturating_add(stock.1);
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

    /// Units in the cell's named lots, held and pledged units included (the book's own total).
    pub fn shelf_units(&self, cell: usize) -> i32 {
        self.lots.physical_units(cell)
    }

    pub(crate) fn has_agency_stock(&self, cell: usize) -> bool {
        self.lots.custody.contains_key(&cell)
    }

    pub fn owned_by(&self, cell: usize, owner: Account) -> i32 {
        self.lots.owned_by(cell, owner)
    }

    /// All physical titles, including reservations and pledges still in custody.
    pub fn titled_lots(&self) -> impl Iterator<Item = (usize, LotFill)> + '_ {
        self.lots.cells.iter().flat_map(move |(&cell, lots)| {
            let custody = self.lots.custody.get(&cell);
            lots.entries
                .iter()
                .map(move |lot| (cell, lot.fill(custody)))
        })
    }

    #[cfg(feature = "probe")]
    pub(crate) fn census(&self, census: &mut crate::probe::census::Census) {
        let cells = self.lots.cells.values();
        let (mut lots, mut room) = (0, 0);
        for cell in cells {
            lots += cell.entries.len();
            room += cell.entries.capacity();
        }
        census.room::<StoredLot>("markets.shelf_lots", lots, room);
        census.count("markets.lot_cells", self.lots.cells.len());
        let agency = self.lots.custody.values().map(BTreeMap::len);
        census.count("markets.agency_lots", agency.sum());
        census.count("markets.pledges", self.lots.pledges.len());
        census.count("markets.reservations", self.lots.reservations.len());
        census.count("markets.foreign_sales", self.lots.foreign_sales.len());
        census.count("markets.commission_carry", self.commission_carry.len());
        self.storage.census(census);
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

    pub(crate) fn titled_to(&self, cell: usize, owner: Account) -> i64 {
        self.lots.titled_to(cell, owner)
    }

    pub fn eligible_owned_units(
        &self,
        cell: usize,
        buyer: Account,
        eligible: impl Fn(Account) -> bool,
    ) -> i32 {
        let units = self.lots.units_where(cell, |lot, all_local| {
            lot.agency.is_none()
                && !is_sovereign(lot.owner)
                && lot.owner != buyer
                && (all_local || self.lots.local_sale(cell, lot.owner))
                && eligible(lot.owner)
        });
        #[cfg(feature = "testing")]
        assert_eq!(
            units,
            self.lots.units_where_reference(cell, |lot| {
                lot.agency.is_none()
                    && !is_sovereign(lot.owner)
                    && lot.owner != buyer
                    && self.lots.local_sale(cell, lot.owner)
                    && eligible(lot.owner)
            })
        );
        units
    }

    pub(crate) fn has_title(&self, account: Account) -> bool {
        match self.lots.kept_cells(account) {
            Some(cells) => !cells.is_empty(),
            None => self.owner_walk(account, None).next().is_some(),
        }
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
                    .get()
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
        self.validate_sovereign_lots(ctx)?;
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
        self.lots.quote_where(cell, buyer, units, eligible)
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
                lot.owner != buyer && !is_sovereign(lot.owner) && eligible(lot)
            })
    }

    /// Select this ordinary lot only, preserving its sequence and allocating its original basis.
    pub(crate) fn quote_named_lot(
        &self,
        cell: usize,
        owner: Account,
        sequence: u64,
        units: i32,
    ) -> Option<LotFill> {
        let lot = self.lots.lot(cell, sequence)?;
        let units = units.min(self.lots.free_units(cell, &lot));
        (lot.owner == owner && lot.agency.is_none() && units > 0).then(|| lot.allocate(units))
    }

    /// What `taker` may have of a lot a buyer's quote names: its owner may not take back what it
    /// pledged.
    pub(crate) fn units_for(&self, cell: usize, taker: Account, lot: &LotFill) -> i32 {
        if lot.owner != taker {
            return lot.units;
        }
        self.quote_named_lot(cell, taker, lot.sequence, lot.units)
            .map_or(0, |own| own.units)
    }

    pub(crate) fn withdraw_named_lot(&mut self, cell: usize, fill: LotFill) -> bool {
        self.quote_named_lot(cell, fill.owner, fill.sequence, fill.units) == Some(fill)
            && self.lots.take(cell, &[fill])
    }

    /// Space remaining once the paid units have left the shelf under their original title.
    pub(super) fn replacement_room(&self, cell: usize, released: i32) -> i32 {
        let sequence_room = (u64::MAX - self.lots.next_sequence).min(i32::MAX as u64) as i32;
        let remaining = (self.lots.physical_units(cell) - released.max(0)).max(0);
        sequence_room.min(i32::MAX - remaining)
    }

    /// Retitle paid goods on the shelf without counting new production or retail consumption.
    pub(crate) fn replace_named_lot(
        &mut self,
        cell: usize,
        fill: LotFill,
        buyer: Account,
        basis: InventoryBasis,
        currency: i32,
    ) -> bool {
        let Some(&price) = self.price.get(cell) else {
            return false;
        };
        if price < 0
            || fill.units > self.replacement_room(cell, fill.units)
            || owner_key(buyer).is_none()
            || !basis.is_valid()
            || currency < 0
            || !self.withdraw_named_lot(cell, fill)
        {
            return false;
        }
        assert!(self
            .lots
            .deposit(cell, buyer, fill.units, price, Some(basis), Some(currency)));
        self.seal_last(cell, fill.mark);
        true
    }

    /// Reduce a quote using its original lot's basis, even when some stock is on hold.
    pub(crate) fn clip_fill(&self, cell: usize, fill: LotFill, units: i32) -> LotFill {
        if units == fill.units {
            return fill;
        }
        self.lots.lot(cell, fill.sequence).unwrap().allocate(units)
    }

    /// Commit a funded quote, checking its complete allocation before changing any lot.
    pub fn consume_owned(&mut self, cell: usize, fills: &[LotFill]) -> bool {
        if !self.lots.take(cell, fills) {
            return false;
        }
        self.settle_held(cell, fills);
        true
    }

    /// Takes a quote's goods for a purchase that settles at the window's close; nothing counts
    /// as sold until then. The liens on what it took stay with the purchase; `None` when the
    /// goods are not there.
    pub(crate) fn hold_owned(&mut self, cell: usize, fills: &[LotFill]) -> Option<Vec<HeldLien>> {
        self.lots.hold(cell, fills)
    }

    /// Undoes `hold_owned`.
    pub(crate) fn restore_held(&mut self, cell: usize, fills: &[LotFill], liens: &[HeldLien]) {
        for &fill in fills {
            let restored = self.lots.restore(cell, fill);
            restored.expect("a held lot fits back on its shelf");
        }
        let repledged = self.lots.repledge(liens);
        repledged.expect("held pledged units fit back under their bill");
    }

    /// Hands the liens of a held purchase to the payment that follows.
    pub(crate) fn sell_held_liens(&mut self, liens: &[HeldLien]) {
        self.lots.sell_pledged(liens);
    }

    /// Whether `restore_held` takes every one of these fills of open purchases (a loaded save).
    pub(crate) fn can_restore(&self, bought: &[(usize, LotFill)], liens: &[HeldLien]) -> bool {
        self.lots.can_restore(bought, liens)
    }

    pub(crate) fn note_sold(&mut self, cell: usize, fills: &[LotFill]) {
        let units: i32 = fills.iter().map(|fill| fill.units).sum();
        if units > 0 {
            self.sold_owned[cell] = self.sold_owned[cell].saturating_add(units);
        }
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
        let fills = self.quote_own(cell, owner, units);
        self.lots.remove(cell, &fills).expect("fresh withdrawal");
        fills
    }

    /// The owner's own lots it may take back, neither reserved nor pledged, up to `units`.
    pub(crate) fn quote_own(&self, cell: usize, owner: Account, units: i32) -> Vec<LotFill> {
        self.lots.select_free(cell, units, |lot| {
            lot.owner == owner && lot.agency.is_none()
        })
    }

    /// `withdraw_owned_with_basis` as cart lots, with the marks and receipt tags they came with.
    pub(crate) fn withdraw_cargo(
        &mut self,
        cell: usize,
        owner: Account,
        units: i32,
    ) -> Vec<CargoLot> {
        let tags = self.lots.receipts.clone();
        self.withdraw_owned_with_basis(cell, owner, units)
            .into_iter()
            .map(|lot| {
                CargoLot::of(lot)
                    .with_receipt(tags.get(&lot.sequence).copied())
                    .bought_on_order(lot.on_order)
            })
            .collect()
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

    /// Ends the custody of the agency's lots, which stay on the shelf.
    pub(crate) fn release_agency(&mut self, cell: usize, id: i32) -> i32 {
        self.drop_agency_rests(id);
        let Some(custody) = self.lots.custody.get_mut(&cell) else {
            return 0;
        };
        let released = self.lots.cells.get(&cell).map_or(0, |lots| {
            lots.entries
                .iter()
                .filter(|lot| {
                    custody
                        .get(&lot.sequence)
                        .is_some_and(|agency| agency.contract == id)
                })
                .map(|lot| lot.units)
                .sum()
        });
        custody.retain(|_, agency| agency.contract != id);
        if custody.is_empty() {
            self.lots.custody.remove(&cell);
        }
        released
    }

    /// Apportion one physical loss by largest remainder; earlier lots win integer ties.
    /// Charge physical losses to the owners, including reserved or pledged lots.
    pub fn spoil_with_owners(&mut self, cell: usize, units: i64) -> (i64, Vec<LotFill>) {
        let weight = |lot: &StoredLot| i64::from(lot.units) * i64::from(!is_sovereign(lot.owner));
        let total: i64 = self
            .lots
            .cells
            .get(&cell)
            .map_or(0, |lots| lots.entries.iter().map(weight).sum());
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
        let custody = self.lots.custody.get(&cell);
        for (index, lot) in lots.entries.iter().enumerate() {
            let (floor, remainder) = quota(weight(lot));
            fills.push(LotFill {
                units: floor as i32,
                ..lot.fill(custody)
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
            *fill = lot.fill(custody).allocate(fill.units);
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
        (seen, receipts): (&mut BTreeSet<u64>, &mut BTreeMap<u64, ReceiptTag>),
    ) -> Result<(Self, CellCustody), IoError> {
        let mut lots = CellLots::default();
        let mut custody = CellCustody::new();
        for _ in 0..length {
            let sequence = r.read_u64()?;
            let (owner, on_order, mark) = StoredLot::read_owner(r, version)?;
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
            let basis_currency = if version >= 11 && basis.is_some() {
                InventoryBasis::read_currency(r)?
            } else {
                None
            };
            if let Some(agency) = ShelfCustody::read_lot(r, owner, version)? {
                custody.insert(sequence, agency);
            }
            if version >= 13 {
                receipts.extend(read_tag(r)?.map(|tag| (sequence, tag)));
            }
            lots.units = lots
                .units
                .checked_add(units)
                .ok_or(IoError::InvalidLength)?;
            lots.entries.push(StoredLot {
                sequence,
                owner,
                units,
                intake_price,
                basis,
                basis_currency: KnownCurrency::saved(basis_currency)?,
                on_order,
                mark: mark.into(),
            });
        }
        Ok((lots, custody))
    }
}

impl LotBook {
    pub(super) fn has_receipts(&self) -> bool {
        !self.receipts.is_empty()
    }

    fn receipt_units(&self, cell: usize, keep: impl Fn(ReceiptTag) -> bool) -> i32 {
        if self.receipts.is_empty() {
            return 0;
        }
        let lots = self.cells.get(&cell).into_iter().flat_map(|c| &c.entries);
        lots.filter(|lot| {
            self.receipts
                .get(&lot.sequence)
                .is_some_and(|&tag| keep(tag))
        })
        .map(|lot| lot.units)
        .sum()
    }

    pub(crate) fn agency_room(&self, cell: usize) -> i32 {
        if i32::try_from(self.next_sequence).is_err() {
            return 0;
        }
        self.consign_room(cell)
    }

    pub(crate) fn deposit_agency(
        &mut self,
        cell: usize,
        stock: (Account, i32, Option<InventoryBasis>, Option<i32>),
        intake_price: i32,
        custody: ShelfCustody,
    ) -> Option<i32> {
        let id = i32::try_from(self.next_sequence).ok()?;
        let (owner, units, basis, basis_currency) = stock;
        if !self.deposit(cell, owner, units, intake_price, basis, basis_currency) {
            return None;
        }
        self.custody
            .entry(cell)
            .or_default()
            .insert(id as u64, custody);
        Some(id)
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

    /// Refuses a sovereign owner: its lots enter only by `consign_sovereign`.
    pub(crate) fn deposit(
        &mut self,
        cell: usize,
        owner: Account,
        units: i32,
        intake_price: i32,
        basis: Option<InventoryBasis>,
        basis_currency: Option<i32>,
    ) -> bool {
        !is_sovereign(owner)
            && self.insert(cell, owner, units, intake_price, (basis, basis_currency))
    }

    fn insert(
        &mut self,
        cell: usize,
        owner: Account,
        units: i32,
        intake_price: i32,
        (basis, basis_currency): (Option<InventoryBasis>, Option<i32>),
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
        lots.entries.push(StoredLot {
            owner,
            units,
            intake_price,
            sequence,
            basis,
            basis_currency: basis_currency.into(),
            on_order: false,
            mark: None.into(),
        });
        lots.units += units;
        self.traders.add(owner, cell);
        if is_sovereign(owner) {
            self.sovereign_cells.insert(cell);
        }
        true
    }

    /// The lot that came to the cell last was bought where the good was on order.
    fn mark_last(&mut self, cell: usize) {
        let lots = self.cells.get_mut(&cell).expect("a cell with a lot");
        let lot = lots.entries.last_mut().expect("a cell with a lot");
        lot.on_order = StoredLot::may_be_marked(lot.owner);
    }

    pub(crate) fn reserve_for_foreign_settlement(&mut self, cell: usize, owner: Account) {
        self.foreign_sales.insert((cell, owner));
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

    pub(crate) fn quote_before(
        &self,
        cell: usize,
        buyer: Account,
        units: i32,
        cutoff: u64,
    ) -> Vec<LotFill> {
        self.select(cell, units, cutoff, |lot| {
            lot.agency.is_none()
                && !is_sovereign(lot.owner)
                && lot.owner != buyer
                && self.local_sale(cell, lot.owner)
        })
    }

    fn quote_where(
        &self,
        cell: usize,
        buyer: Account,
        units: i32,
        eligible: impl Fn(Account) -> bool,
    ) -> Vec<LotFill> {
        self.select(cell, units, self.next_sequence, |lot| {
            lot.agency.is_none()
                && !is_sovereign(lot.owner)
                && lot.owner != buyer
                && self.local_sale(cell, lot.owner)
                && eligible(lot.owner)
        })
    }

    /// A purchase: `take`, then a row for each sold sovereign fill.
    pub fn consume(&mut self, cell: usize, fills: &[LotFill]) -> bool {
        let taken = self.take(cell, fills);
        if taken {
            self.queue_sales(cell, fills);
        }
        taken
    }

    /// Removes a quote's units, refusing reserved ones; no sale is recorded. Pledged units go
    /// after their lot's free ones and wait for `claim_liens`.
    pub(crate) fn take(&mut self, cell: usize, fills: &[LotFill]) -> bool {
        let liens = self.hold(cell, fills);
        if let Some(liens) = &liens {
            self.sell_pledged(liens);
        }
        liens.is_some()
    }

    /// `take` for a purchase paid later, which keeps the liens on its pledged units.
    fn hold(&mut self, cell: usize, fills: &[LotFill]) -> Option<Vec<HeldLien>> {
        let offered = self.reservations.is_empty()
            || fills.iter().all(|fill| {
                self.lot(cell, fill.sequence).is_some_and(|lot| {
                    fill.units <= lot.units - self.reserved_units(cell, fill.sequence)
                })
            });
        if !offered {
            return None;
        }
        let liens = self.liens_on(cell, fills);
        self.remove(cell, fills)?;
        self.unpledge(&liens);
        Some(liens)
    }

    /// The lots a buyer may take from.
    fn select(
        &self,
        cell: usize,
        units: i32,
        cutoff: u64,
        eligible: impl Fn(&LotFill) -> bool,
    ) -> Vec<LotFill> {
        self.pick(cell, units, cutoff, Holds::on_offer, eligible)
    }

    /// The lots their owner may take from.
    fn select_free(
        &self,
        cell: usize,
        units: i32,
        eligible: impl Fn(&LotFill) -> bool,
    ) -> Vec<LotFill> {
        self.pick(cell, units, self.next_sequence, Holds::free, eligible)
    }

    fn pick(
        &self,
        cell: usize,
        mut units: i32,
        cutoff: u64,
        left: impl Fn(&Holds, u64, i32) -> i32,
        eligible: impl Fn(&LotFill) -> bool,
    ) -> Vec<LotFill> {
        let mut fills = Vec::new();
        let Some(lots) = self.cells.get(&cell) else {
            return fills;
        };
        let candidates = || lots.entries.iter().take_while(|lot| lot.sequence < cutoff);
        let ranks = (0..4).take_while(|&rank| rank < 2 || self.has_seals(cell));
        let custody = self.custody.get(&cell);
        let holds = self.cell_holds(cell);
        for lot in ranks.flat_map(|rank| candidates().filter(move |lot| lot.rank() == rank)) {
            if units <= 0 {
                break;
            }
            let lot = lot.fill(custody);
            if !eligible(&lot) {
                continue;
            }
            let take = left(&holds, lot.sequence, lot.units).min(units);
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
        let mut custody = self.custody.get_mut(&cell);
        let mut indices = Vec::with_capacity(fills.len());
        for fill in fills {
            let index = lots
                .entries
                .binary_search_by_key(&fill.sequence, |lot| lot.sequence)
                .ok()?;
            let lot = lots.entries[index].fill(custody.as_deref());
            if lot.owner != fill.owner
                || !(1..=lot.units).contains(&fill.units)
                || lot.allocate(fill.units).basis != fill.basis
                || lot.basis_currency != fill.basis_currency
                || (lot.agency, lot.mark) != (fill.agency, fill.mark)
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
            if lot.units == 0 && fill.agency.is_some() {
                custody.as_deref_mut().unwrap().remove(&lot.sequence);
            }
            if lot.units == 0 {
                self.receipts.remove(&lot.sequence);
            }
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
        if custody.is_some_and(|entries| entries.is_empty()) {
            self.custody.remove(&cell);
        }
        self.drop_sold_out(cell, fills);
        if self.sovereign_cells.contains(&cell) {
            self.remark_sovereign(cell);
        }
        Some(())
    }

    /// The exact inverse of `remove` for one fill: units return to their own lot, or the lot
    /// returns at its own arrival sequence. No new sequence is taken. `None`, with the cell left
    /// half done, when the fill never came from this shelf or no longer fits.
    pub(crate) fn restore(&mut self, cell: usize, fill: LotFill) -> Option<()> {
        if fill.sequence >= self.next_sequence {
            return None;
        }
        let custody = self.custody.get(&cell);
        let lots = self.cells.entry(cell).or_default();
        lots.units = lots.units.checked_add(fill.units)?;
        let place = lots
            .entries
            .binary_search_by_key(&fill.sequence, |lot| lot.sequence);
        match place {
            Ok(index) => {
                let lot = &mut lots.entries[index];
                let kept = lot.fill(custody);
                if (kept.owner, kept.agency, kept.mark) != (fill.owner, fill.agency, fill.mark) {
                    return None;
                }
                lot.units += fill.units;
                lot.basis = InventoryBasis::rejoined(lot.basis, fill.basis)?;
            }
            Err(index) => lots.entries.insert(
                index,
                StoredLot {
                    sequence: fill.sequence,
                    owner: fill.owner,
                    units: fill.units,
                    intake_price: fill.intake_price,
                    basis: fill.basis,
                    basis_currency: fill.basis_currency.into(),
                    on_order: fill.on_order,
                    mark: fill.mark.into(),
                },
            ),
        }
        if let Some(agency) = fill.agency {
            self.custody
                .entry(cell)
                .or_default()
                .insert(fill.sequence, agency);
        }
        self.traders.add(fill.owner, cell);
        if is_sovereign(fill.owner) {
            self.sovereign_cells.insert(cell);
        }
        Some(())
    }

    pub(super) fn write(&self, w: &mut DotNetWriter<Vec<u8>>, version: i32) {
        debug_assert!(self.pending_intake.is_empty());
        #[cfg(feature = "testing")]
        assert_eq!(self.traders, self.derived_traders());
        w.write_u64(self.next_sequence).unwrap();
        w.write_u32(self.cells.len() as u32).unwrap();
        for (&cell, lots) in &self.cells {
            w.write_u32(cell as u32).unwrap();
            w.write_u32(lots.entries.len() as u32).unwrap();
            let custody = self.custody.get(&cell);
            for lot in &lots.entries {
                lot.write(custody, w, version);
                write_tag(version >= 13, self.receipts.get(&lot.sequence).copied(), w);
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
        let mut custody = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let mut receipts = BTreeMap::new();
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
            let marks = (&mut seen, &mut receipts);
            let (lots, cell_custody) = CellLots::read(r, length, version, next_sequence, marks)?;
            cells.insert(cell, lots);
            if !cell_custody.is_empty() {
                custody.insert(cell, cell_custody);
            }
        }
        let mut book = Self {
            cells,
            custody,
            receipts,
            pending_intake: Default::default(),
            foreign_sales: BTreeSet::new(),
            next_sequence,
            // The lots of an older save stay as they are.
            quarter_start: next_sequence,
            reservations: BTreeMap::new(),
            pledges: BTreeMap::new(),
            pledges_by_cell: BTreeMap::new(),
            sovereign_cells: BTreeSet::new(),
            traders: Default::default(),
            sovereign_fills: Vec::new(),
        };
        if version >= 6 {
            book.read_reservations(r, cell_count)?;
        }
        if version >= 7 {
            book.read_pledges(r, cell_count)?;
        }
        if version >= 14 {
            book.read_sovereign_fills(r, cell_count)?;
        }
        if version >= 15 {
            book.quarter_start = r.read_u64()?;
            if book.quarter_start > next_sequence {
                return Err(IoError::InvalidLength);
            }
        }
        book.derive_sovereign_cells();
        book.traders = book.derived_traders();
        if r.remaining() != 0 {
            return Err(IoError::InvalidLength);
        }
        Ok(book)
    }
}
