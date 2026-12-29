use super::{CellLots, LotBook, LotFill, MarketStore, StoredLot};
use crate::agents::{AgentTable, FacilityTable, GroupTable};
use crate::context::SimContext;
use crate::parallel::ForkJoin;
use crate::probe::{Counter, Probe};
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, WorldState};
pub(crate) use shelf_owners::OwnerCells;
use shelf_owners::ShelfOwners;
use std::collections::BTreeSet;

mod shelf_owners;

/// Below this many lots per worker the sale currencies are refreshed on the calling thread.
const PARALLEL_LOTS: usize = 32_768;

/// The owner kinds whose currency can change, in `OwnerCurrencies::count` order.
const KINDS: [fn(i32) -> Account; 4] = [
    Account::Households,
    Account::Merchant,
    Account::Facility,
    Account::Group,
];

/// `lot_owner_currency` with the owner tables looked up once.
pub(crate) struct OwnerCurrencies<'a> {
    world: &'a WorldState,
    nodes: &'a NodeTable,
    agents: Option<&'a AgentTable>,
    facilities: Option<&'a FacilityTable>,
    groups: Option<&'a GroupTable>,
}

impl<'a> OwnerCurrencies<'a> {
    pub(crate) fn new(world: &'a WorldState, nodes: &'a NodeTable) -> Self {
        Self {
            world,
            nodes,
            agents: world.try_get(),
            facilities: world.try_get(),
            groups: world.try_get(),
        }
    }

    pub(crate) fn of(&self, owner: Account) -> Option<i32> {
        let home = match owner {
            Account::Noble(_) | Account::BankReserve(_) | Account::CrownPurse(_) => {
                return super::sovereign_seat(self.world, self.nodes, owner).map(|seat| seat.1)
            }
            Account::Player(currency) => {
                return (0..self.nodes.continent_count())
                    .contains(&currency)
                    .then_some(currency)
            }
            Account::Households(id)
                if (id as usize) < self.nodes.count()
                    && self.world.household_account_node(id) == id =>
            {
                Some(id)
            }
            Account::Merchant(id) => self.agents?.home.get(id as usize).copied(),
            Account::Facility(id) => self.facilities?.node.get(id as usize).copied(),
            Account::Group(id) => self.groups?.node.get(id as usize).copied(),
            _ => None,
        }?;
        self.nodes.continent.get(home as usize).copied()
    }

    /// How many owners of the kind `shelf_owners::KINDS[kind]` there are.
    fn count(&self, kind: usize) -> usize {
        match kind {
            0 => self.nodes.count(),
            1 => self.agents.map_or(0, |agents| agents.home.len()),
            2 => self
                .facilities
                .map_or(0, |facilities| facilities.node.len()),
            _ => self.groups.map_or(0, |groups| groups.node.len()),
        }
    }
}

/// `OwnerCurrencies` of every owner, read once for a pass that changes the world while it reads
/// them; the owner tables do not change while it runs.
pub(crate) struct KeptOwnerCurrencies {
    continents: i32,
    /// By kind, in `KINDS` order.
    kinds: [Vec<Option<i32>>; 4],
}

impl KeptOwnerCurrencies {
    pub(crate) fn new(world: &WorldState, nodes: &NodeTable) -> Self {
        let owners = OwnerCurrencies::new(world, nodes);
        Self {
            continents: nodes.continent_count(),
            kinds: std::array::from_fn(|kind| {
                let ids = 0..owners.count(kind) as i32;
                ids.map(|id| owners.of(KINDS[kind](id))).collect()
            }),
        }
    }

    /// `lot_owner_currency(world, nodes, owner)` as it was when the pass began.
    #[inline]
    pub(crate) fn of(&self, world: &WorldState, nodes: &NodeTable, owner: Account) -> Option<i32> {
        let read = |kind: usize, id: i32| self.kinds[kind].get(id as usize).copied().flatten();
        let currency = match owner {
            Account::Player(currency) => {
                (0..self.continents).contains(&currency).then_some(currency)
            }
            Account::Households(id) => read(0, id),
            Account::Merchant(id) => read(1, id),
            Account::Facility(id) => read(2, id),
            Account::Group(id) => read(3, id),
            Account::Noble(_) | Account::BankReserve(_) | Account::CrownPurse(_) => {
                super::sovereign_seat(world, nodes, owner).map(|seat| seat.1)
            }
            _ => None,
        };
        #[cfg(feature = "testing")]
        assert_eq!(
            currency,
            super::lot_owner_currency(world, nodes, owner),
            "kept owner currency differs from the tables"
        );
        #[cfg(not(feature = "testing"))]
        let _ = (world, nodes);
        currency
    }
}

impl MarketStore {
    /// Every `(cell, owner)` whose owner is paid in another currency than the cell's market.
    pub(crate) fn refresh_sale_currencies(ctx: &mut SimContext) {
        Self::refresh_every_sale_currency(ctx, false);
    }

    /// `keep_index` keeps a quarter opening's owner index, which a rewind would leave stale.
    fn refresh_every_sale_currency(ctx: &mut SimContext, keep_index: bool) {
        let Some(markets) = ctx.world.try_get::<Self>() else {
            return;
        };
        let Some(nodes) = ctx.services.try_get::<NodeTable>() else {
            return;
        };
        let probe = ctx.world.probe();
        probe.count(Counter::SaleCurrencyRefresh, 1);
        let owners = OwnerCurrencies::new(&ctx.world, nodes);
        let fork = ctx.services.fork_join;
        let (foreign, visited) = markets.foreign_sales_on(nodes, &owners, fork, probe);
        probe.count(Counter::SaleCurrencyLots, visited);
        #[cfg(feature = "testing")]
        assert!(
            foreign == Self::foreign_sales_by_lot(markets, &ctx.world, nodes),
            "the per-cell sale currency refresh must match the per-lot one"
        );
        let refreshed = ShelfOwners::refreshed(ctx, &owners);
        ctx.world.get_mut::<Self>().lots.foreign_sales = foreign;
        ShelfOwners::record_refresh(ctx, refreshed, keep_index);
    }

    fn foreign_sales_by_cell(
        &self,
        nodes: &NodeTable,
        owners: &OwnerCurrencies,
    ) -> (BTreeSet<(usize, Account)>, u64) {
        let mut foreign = BTreeSet::new();
        let mut visited = 0;
        for (&cell, lots) in &self.lots.cells {
            visited += lots.entries.len() as u64;
            self.foreign_in_cell(nodes, owners, cell, lots, |pair| {
                foreign.insert(pair);
            });
        }
        (foreign, visited)
    }

    /// `foreign_sales_by_cell`, with the cells read on the threads of `fork`. Each cell's pairs
    /// depend on that cell alone and the result is a set, so any worker count gives the same.
    fn foreign_sales_on(
        &self,
        nodes: &NodeTable,
        owners: &OwnerCurrencies,
        fork: ForkJoin,
        probe: &Probe,
    ) -> (BTreeSet<(usize, Account)>, u64) {
        let lots: usize = self
            .lots
            .cells
            .values()
            .map(|lots| lots.entries.len())
            .sum();
        let workers = fork.workers_for(lots / PARALLEL_LOTS);
        if workers <= 1 {
            probe.count(Counter::SaleCurrencySerial, 1);
            return self.foreign_sales_by_cell(nodes, owners);
        }
        probe.count(Counter::SaleCurrencyParallel, 1);
        let cells: Vec<(usize, &CellLots)> = self
            .lots
            .cells
            .iter()
            .map(|(&cell, lots)| (cell, lots))
            .collect();
        // Several runs of cells per worker even out cells of very different sizes.
        let chunk = cells.len().div_ceil(workers * 4);
        let mut scratch = vec![(); workers];
        let found = fork.map(probe, &cells, chunk, &mut scratch, |_, _, &(cell, lots)| {
            let mut pairs = Vec::new();
            self.foreign_in_cell(nodes, owners, cell, lots, |pair| pairs.push(pair));
            pairs
        });
        let foreign: BTreeSet<_> = found.into_iter().flatten().collect();
        #[cfg(feature = "testing")]
        assert!(
            self.foreign_sales_by_cell(nodes, owners) == (foreign.clone(), lots as u64),
            "the sale currency refresh on {workers} workers must match the one-thread refresh"
        );
        (foreign, lots as u64)
    }

    fn foreign_in_cell(
        &self,
        nodes: &NodeTable,
        owners: &OwnerCurrencies,
        cell: usize,
        lots: &CellLots,
        mut foreign: impl FnMut((usize, Account)),
    ) {
        let currency = Some(node_currency(nodes, self.market_for_cell(cell)));
        // Lots of one owner often sit side by side.
        let mut last = None;
        for lot in &lots.entries {
            if last == Some(lot.owner) {
                continue;
            }
            last = Some(lot.owner);
            if owners.of(lot.owner) != currency {
                foreign((cell, lot.owner));
            }
        }
    }

    /// The refresh one lot at a time, kept to check `refresh_sale_currencies`.
    #[cfg(feature = "testing")]
    fn foreign_sales_by_lot(
        markets: &Self,
        world: &WorldState,
        nodes: &NodeTable,
    ) -> BTreeSet<(usize, Account)> {
        markets
            .titled_lots()
            .filter_map(|(cell, lot)| {
                let market = markets.market_for_cell(cell);
                let currency = node_currency(nodes, market);
                (super::lot_owner_currency(world, nodes, lot.owner) != Some(currency))
                    .then_some((cell, lot.owner))
            })
            .collect()
    }
}

impl MarketStore {
    /// An outgoing facility can leave its merchandise with its group once prior commitments end.
    pub(crate) fn can_transfer_facility_title(&self, facility: i32) -> bool {
        self.can_transfer_lot_title(Account::Facility(facility), false, None)
    }

    /// Company stock remains bound to any reservation, pledge, storage debt or agency.
    /// `cells` holds at least every cell of the company's lots, when known.
    pub(crate) fn can_transfer_company_stock(
        &self,
        company: i32,
        cells: Option<&BTreeSet<usize>>,
    ) -> bool {
        self.can_transfer_lot_title(Account::Group(company), true, cells)
    }

    fn can_transfer_lot_title(
        &self,
        seller: Account,
        check_agency: bool,
        cells: Option<&BTreeSet<usize>>,
    ) -> bool {
        !self.has_storage_debt(seller) && self.are_free(seller, check_agency, cells)
    }

    /// Whether no reservation, pledge or agency holds a lot of `seller`.
    pub(crate) fn has_free_lots(&self, seller: Account) -> bool {
        self.are_free(seller, true, None)
    }

    fn are_free(
        &self,
        seller: Account,
        check_agency: bool,
        cells: Option<&BTreeSet<usize>>,
    ) -> bool {
        !self.lots_owned_by(seller, cells).any(|(cell, lot)| {
            self.lots.free_units(cell, &lot) < lot.units || check_agency && lot.agency.is_some()
        })
    }

    /// `titled_lots` of one owner in the same order, read without copying the other lots.
    /// The cells of a merchant, company or facility are known; for another owner `cells`, a superset of
    /// its cells, spares the walk of all.
    pub(crate) fn lots_owned_by<'a>(
        &'a self,
        owner: Account,
        cells: Option<&'a BTreeSet<usize>>,
    ) -> impl Iterator<Item = (usize, LotFill)> + 'a {
        #[cfg(feature = "testing")]
        assert!(
            self.titled_lots()
                .filter(|(_, lot)| lot.owner == owner)
                .eq(self.owner_walk(owner, cells)),
            "the owner walk must match the filtered walk of every lot"
        );
        self.owner_walk(owner, cells)
    }

    /// `lots_owned_by` without its check, for a reader of many owners.
    pub(crate) fn owner_walk<'a>(
        &'a self,
        owner: Account,
        cells: Option<&'a BTreeSet<usize>>,
    ) -> impl Iterator<Item = (usize, LotFill)> + 'a {
        let cells = self.lots.traders.of(owner).or(cells);
        let every = cells.is_none().then(|| self.lots.cells.iter());
        let listed = cells
            .into_iter()
            .flatten()
            .filter_map(|cell| self.lots.cells.get_key_value(cell));
        every
            .into_iter()
            .flatten()
            .chain(listed)
            .flat_map(move |(&cell, lots)| {
                let custody = self.lots.custody.get(&cell);
                lots.entries
                    .iter()
                    .filter(move |lot| lot.owner == owner)
                    .map(move |lot| (cell, lot.fill(custody)))
            })
    }

    /// Keep arrival order, intake value and custody when the business changes ownership. Never
    /// runs in a quarter opening, whose shelf owner index this would leave stale.
    pub(crate) fn transfer_facility_title(
        ctx: &mut SimContext,
        facility: i32,
        previous_group: i32,
    ) {
        debug_assert!(
            ctx.services.try_get::<ShelfOwners>().is_none(),
            "a facility title moved while the shelf owner index is live"
        );
        let markets = ctx.world.get_mut::<Self>();
        let seller = Account::Facility(facility);
        assert!(previous_group >= 0 && markets.can_transfer_facility_title(facility));
        markets.transfer_lot_title(seller, Account::Group(previous_group), None, None);
    }

    /// `transfer_facility_title` for a facility that closes: `heir`, paid in the same currency,
    /// also takes over the storage fees its lots owe.
    pub(crate) fn inherit_facility_title(
        world: &mut WorldState,
        nodes: &NodeTable,
        facility: i32,
        heir: Account,
    ) {
        let seller = Account::Facility(facility);
        let currency = super::lot_owner_currency(world, nodes, heir);
        debug_assert_eq!(currency, super::lot_owner_currency(world, nodes, seller));
        let markets = world.get_mut::<Self>();
        assert!(markets.has_free_lots(seller));
        let cells: BTreeSet<_> = markets.lots_owned_by(seller, None).map(|l| l.0).collect();
        markets.move_storage_debts(seller, heir);
        markets.transfer_lot_title(seller, heir, None, Some(&cells));
        for cell in cells {
            if currency != Some(node_currency(nodes, markets.market_for_cell(cell))) {
                markets.lots.reserve_for_foreign_settlement(cell, heir);
            }
        }
    }

    /// Leave each lot in shelf order and preserve its acquisition currency across account changes.
    pub(crate) fn transfer_company_stock(
        &mut self,
        company: i32,
        row: i32,
        implicit_currency: Option<i32>,
        cells: Option<&BTreeSet<usize>>,
    ) {
        assert!(row >= 0 && self.can_transfer_company_stock(company, cells));
        self.transfer_lot_title(
            Account::Group(company),
            Account::Merchant(row),
            implicit_currency,
            cells,
        );
    }

    /// The lots of a bankrupt row, with what it owes for their storage, pass to its estate; their
    /// (cell, sequence). Nothing may hold them by then but a buyer's order.
    pub(crate) fn transfer_to_estate(&mut self, row: i32, estate: i32) -> Vec<(usize, u64)> {
        let (seller, recipient) = (Account::Merchant(row), Account::Group(estate));
        let lots = self.lots_owned_by(seller, None);
        let lots: Vec<_> = lots.map(|(cell, lot)| (cell, lot.sequence)).collect();
        self.move_storage_debts(seller, recipient);
        self.transfer_lot_title(seller, recipient, None, None);
        lots
    }

    /// The lots of an owner without what is reserved, pledged or held for an agency.
    pub(crate) fn free_lots<'a>(
        &'a self,
        owner: Account,
        cells: Option<&'a BTreeSet<usize>>,
    ) -> impl Iterator<Item = (usize, LotFill)> + 'a {
        self.lots_owned_by(owner, cells)
            .filter(|(_, lot)| lot.agency.is_none())
            .filter_map(|(cell, lot)| {
                let units = self.lots.free_units(cell, &lot);
                (units > 0).then(|| (cell, lot.allocate(units)))
            })
    }

    /// Free units of single lots, by cell and sequence, pass to another owner. A whole lot keeps
    /// its sequence; the units of a split one become the last lot of the cell with their part of
    /// the cost, rounded down.
    pub(crate) fn move_titled(
        ctx: &mut SimContext,
        from: Account,
        to: Account,
        chosen: &[(usize, u64, i32)],
    ) {
        if chosen.is_empty() {
            return;
        }
        let nodes = ctx.services.get::<NodeTable>();
        let currency = |owner| super::lot_owner_currency(&ctx.world, nodes, owner);
        let implicit = currency(from).filter(|&source| Some(source) != currency(to));
        let book = &mut ctx.world.get_mut::<Self>().lots;
        for &(cell, sequence, units) in chosen {
            book.move_lot(cell, sequence, units, (from, to, implicit));
        }
        let cells = chosen.iter().map(|&(cell, ..)| cell).collect();
        Self::refresh_retitled_sale_currencies(ctx, from, to, Some(cells));
    }

    /// The units left of a lot; 0 once it is gone.
    pub(crate) fn lot_units(&self, cell: usize, sequence: u64) -> i32 {
        self.lots.lot(cell, sequence).map_or(0, |lot| lot.units)
    }

    pub(crate) fn lot_owner(&self, cell: usize, sequence: u64) -> Option<Account> {
        self.lots.lot(cell, sequence).map(|lot| lot.owner)
    }

    fn transfer_lot_title(
        &mut self,
        seller: Account,
        recipient: Account,
        implicit_currency: Option<i32>,
        cells: Option<&BTreeSet<usize>>,
    ) {
        let owned = self.owner_walk(seller, cells).map(|(cell, _)| cell);
        let owned: BTreeSet<usize> = owned
            .filter(|cell| cells.is_none_or(|cells| cells.contains(cell)))
            .collect();
        for cell in owned {
            let lots = self.lots.cells.get_mut(&cell).expect("an owned cell");
            for lot in lots.entries.iter_mut().filter(|lot| lot.owner == seller) {
                retitle_lot(lot, recipient, implicit_currency);
            }
            self.lots.retitled(cell, seller, recipient);
        }
        let debts = self.remove_market_fee_account(seller);
        debug_assert!(debts.is_empty());
    }
}

impl LotBook {
    fn move_lot(
        &mut self,
        cell: usize,
        sequence: u64,
        units: i32,
        (from, to, implicit): (Account, Account, Option<i32>),
    ) {
        let lot = self.lot(cell, sequence).expect("a chosen lot");
        assert!(lot.owner == from && lot.agency.is_none());
        assert!((1..=self.free_units(cell, &lot)).contains(&units));
        if units < lot.units {
            let part = lot.allocate(units);
            self.remove(cell, &[part]).expect("free units of the lot");
            let currency = part.basis.and(part.basis_currency.or(implicit));
            let moved = self.deposit(cell, to, units, part.intake_price, part.basis, currency);
            assert!(moved, "the units fit back in their cell");
            self.seal_last(cell, part.mark);
            return;
        }
        let lots = self.cells.get_mut(&cell).expect("the cell of the lot");
        let at = lots
            .entries
            .binary_search_by_key(&sequence, |lot| lot.sequence);
        retitle_lot(&mut lots.entries[at.expect("the lot")], to, implicit);
        self.retitled(cell, from, to);
    }
}

fn retitle_lot(lot: &mut StoredLot, recipient: Account, implicit_currency: Option<i32>) {
    lot.pass_to(recipient);
    if lot.basis.is_some() {
        lot.basis_currency = lot.basis_currency.get().or(implicit_currency).into();
    }
}
