use super::{LotFill, MarketStore};
use crate::agents::{AgentTable, FacilityTable, GroupTable};
use crate::context::SimContext;
use crate::probe::Counter;
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, WorldState};
use std::collections::BTreeSet;

/// `lot_owner_currency` with the owner tables looked up once.
struct OwnerCurrencies<'a> {
    world: &'a WorldState,
    nodes: &'a NodeTable,
    agents: Option<&'a AgentTable>,
    facilities: Option<&'a FacilityTable>,
    groups: Option<&'a GroupTable>,
}

impl<'a> OwnerCurrencies<'a> {
    fn new(world: &'a WorldState, nodes: &'a NodeTable) -> Self {
        Self {
            world,
            nodes,
            agents: world.try_get(),
            facilities: world.try_get(),
            groups: world.try_get(),
        }
    }

    fn of(&self, owner: Account) -> Option<i32> {
        let home = match owner {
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
}

impl MarketStore {
    /// Every `(cell, owner)` whose owner is paid in another currency than the cell's market.
    pub(crate) fn refresh_sale_currencies(ctx: &mut SimContext) {
        let Some(markets) = ctx.world.try_get::<Self>() else {
            return;
        };
        let Some(nodes) = ctx.services.try_get::<NodeTable>() else {
            return;
        };
        let probe = ctx.world.probe();
        probe.count(Counter::SaleCurrencyRefresh, 1);
        let owners = OwnerCurrencies::new(&ctx.world, nodes);
        let mut foreign = BTreeSet::new();
        let mut visited = 0;
        for (&cell, lots) in &markets.lots.cells {
            if lots.entries.is_empty() {
                continue;
            }
            visited += lots.entries.len() as u64;
            let currency = Some(node_currency(nodes, markets.market_for_cell(cell)));
            // Lots of one owner often sit side by side.
            let mut last = None;
            for lot in &lots.entries {
                if last == Some(lot.owner) {
                    continue;
                }
                last = Some(lot.owner);
                if owners.of(lot.owner) != currency {
                    foreign.insert((cell, lot.owner));
                }
            }
        }
        probe.count(Counter::SaleCurrencyLots, visited);
        #[cfg(feature = "testing")]
        assert!(
            foreign == Self::foreign_sales_by_lot(markets, &ctx.world, nodes),
            "the per-cell sale currency refresh must match the per-lot one"
        );
        ctx.world.get_mut::<Self>().lots.foreign_sales = foreign;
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
        self.can_transfer_lot_title(Account::Facility(facility), false)
    }

    /// Company stock remains bound to any reservation, pledge, storage debt or agency.
    pub(crate) fn can_transfer_company_stock(&self, company: i32) -> bool {
        self.can_transfer_lot_title(Account::Group(company), true)
    }

    fn can_transfer_lot_title(&self, seller: Account, check_agency: bool) -> bool {
        !self.has_storage_debt(seller)
            && !self.lots_owned_by(seller).any(|(cell, lot)| {
                self.lots.held_units(cell, lot.sequence) > 0 || check_agency && lot.agency.is_some()
            })
    }

    /// `titled_lots` of one owner in the same order, read without copying the other lots.
    pub(crate) fn lots_owned_by(
        &self,
        owner: Account,
    ) -> impl Iterator<Item = (usize, LotFill)> + '_ {
        #[cfg(feature = "testing")]
        assert!(
            self.titled_lots()
                .filter(|(_, lot)| lot.owner == owner)
                .eq(self.owner_walk(owner)),
            "the owner walk must match the filtered walk of every lot"
        );
        self.owner_walk(owner)
    }

    fn owner_walk(&self, owner: Account) -> impl Iterator<Item = (usize, LotFill)> + '_ {
        self.lots.cells.iter().flat_map(move |(&cell, lots)| {
            let custody = self.lots.custody.get(&cell);
            lots.entries
                .iter()
                .filter(move |lot| lot.owner == owner)
                .map(move |lot| (cell, lot.fill(custody)))
        })
    }

    /// Keep arrival order, intake value and custody when the business changes ownership.
    pub(crate) fn transfer_facility_title(&mut self, facility: i32, previous_group: i32) {
        let seller = Account::Facility(facility);
        assert!(previous_group >= 0 && self.can_transfer_facility_title(facility));
        self.transfer_lot_title(seller, Account::Group(previous_group), None);
    }

    /// Leave each lot in shelf order and preserve its acquisition currency across account changes.
    pub(crate) fn transfer_company_stock(
        &mut self,
        company: i32,
        row: i32,
        implicit_currency: Option<i32>,
    ) {
        assert!(row >= 0 && self.can_transfer_company_stock(company));
        self.transfer_lot_title(
            Account::Group(company),
            Account::Merchant(row),
            implicit_currency,
        );
    }

    fn transfer_lot_title(
        &mut self,
        seller: Account,
        recipient: Account,
        implicit_currency: Option<i32>,
    ) {
        let stock = self
            .lots
            .cells
            .values_mut()
            .flat_map(|lots| &mut lots.entries)
            .filter(|lot| lot.owner == seller);
        for lot in stock {
            lot.owner = recipient;
            if lot.basis.is_some() {
                lot.basis_currency = lot.basis_currency.or(implicit_currency);
            }
        }
        let debts = self.remove_market_fee_account(seller);
        debug_assert!(debts.is_empty());
    }
}
