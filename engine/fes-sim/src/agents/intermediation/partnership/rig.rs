//! A small company with members for the tests of the merchant exits package.
use super::figures::{CompanyFigures, RowAssets};
use super::{assets, Liability, PartnershipBook, Stake, StakeForm, WorkingAccount};
use crate::agents::cargo::merchant_holder;
use crate::agents::contract_system::{of_merchant, ContractRoute, NewContract};
use crate::agents::facilities::OWNER_NPC;
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY, KIND_WHOLESALER};
use crate::agents::intermediation::tax::{
    TaxAmount, TaxJurisdictionPeriod, TaxPeriodKey, TaxVehicleBook,
};
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::merchant_vehicles::{vehicle_good, CART};
use crate::agents::orders::{Funding, OrderTable};
use crate::agents::{AgentTable, BankState, CargoTable, ContractTable, GroupTable, NobleState};
use crate::economy::markets::{dealer_offer, InventoryBasis};
use crate::economy::{CurrencyState, HouseholdCash, MarketStore};
use crate::schedule::TierSchedule;
use crate::stats::{reserve_order_cash, Account};
use crate::world::{node_currency, NodeTable};
use crate::{SimClock, SimContext, Simulation, SimulationBuilder, WorldState};
use fes_core::{testing::free_data_dir, Fx};
use fes_data::money::LEAST_DEALER_MARGIN;
use fes_data::{database::GameDatabase, FileDataSource, MapDef, SimulationConfig};

/// A quarter opening, late enough for the ages the tests set.
pub(crate) const OPENING: i32 = 26;

pub(crate) struct Firm {
    pub sim: Simulation,
    pub company: i32,
    pub rows: Vec<i32>,
    pub home: i32,
}

/// Upkeep 5 a week for every row and no wage: W = 5 × (12 + 8) = 100.
fn plain(config: &mut SimulationConfig) {
    config.world_prehistory_weeks = 0;
    config.merchant_upkeep = [5; 5];
    config.merchant_traits_enabled = false;
    config.merchant_vehicle_cost = [Fx::ONE; 3];
    config.merchant_reserve_upkeep_weeks = 12;
    config.merchant_exits.trade_weeks_trading = 8;
    config.merchant_exits.trade_weeks_carrier = 8;
    config.labor_weekly_wage = 0;
}

/// For tests that build their own company: the members of the start world hold no accounts, so an
/// opening posts only what the test sets up.
pub(crate) fn without_members(mut sim: Simulation) -> Simulation {
    let table = sim.context_mut().world.get_mut::<ContractTable>();
    table.partnership = PartnershipBook::default();
    sim
}

/// For tests that count every record: no house holds a coin, so no king fills the treasury (G10).
pub(crate) fn without_house_coins(mut sim: Simulation) -> Simulation {
    let world = &mut sim.context_mut().world;
    world.get_mut::<NobleState>().cash.fill(0);
    sim
}

impl Firm {
    pub fn trading() -> Self {
        let firm = Self::found(KIND_TRADING_COMPANY);
        let row = firm.next_row();
        assert_eq!(
            assets::working_cash(firm.world(), firm.config(), row),
            100,
            "the examples of the design use W = 100"
        );
        firm
    }

    pub fn carrier() -> Self {
        Self::found(KIND_CARRIER)
    }

    fn found(kind: u8) -> Self {
        let source = FileDataSource::new(free_data_dir());
        let mut db = GameDatabase::load(&source).unwrap();
        plain(&mut db.config);
        let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let ctx = sim.context_mut();
        ctx.world.get_mut::<SimClock>().turn = OPENING;
        ctx.world.journal.clear();
        let home = ctx.world.get::<AgentTable>().home[0];
        let groups = ctx.world.get_mut::<GroupTable>();
        let company = groups.add(kind, home, -1, 0, false);
        let book = &mut ctx.world.get_mut::<ContractTable>().partnership;
        *book = PartnershipBook::default();
        book.forms.insert(company, StakeForm::Closed);
        Self {
            sim,
            company,
            rows: vec![],
            home,
        }
    }

    /// The simulation its save loads.
    pub fn reload(&self) -> Simulation {
        let services = &self.ctx().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, &self.sim.save()).unwrap()
    }

    pub fn ctx(&self) -> &SimContext {
        self.sim.context()
    }

    pub fn ctx_mut(&mut self) -> &mut SimContext {
        self.sim.context_mut()
    }

    pub fn world(&self) -> &WorldState {
        &self.ctx().world
    }

    pub fn world_mut(&mut self) -> &mut WorldState {
        &mut self.ctx_mut().world
    }

    pub fn nodes(&self) -> &NodeTable {
        self.ctx().services.get()
    }

    pub fn config(&self) -> &SimulationConfig {
        &self.ctx().services.database.config
    }

    pub fn currency(&self) -> i32 {
        node_currency(self.nodes(), self.home)
    }

    /// The next free row of the start world that nobody plays and nobody employs.
    pub fn next_row(&self) -> i32 {
        let agents = self.world().get::<AgentTable>();
        let mut rows = 0..agents.count() as i32;
        let employment = &self.table().intermediation.employment;
        rows.find(|row| {
            agents.owner[*row as usize] == OWNER_NPC
                && !employment.contains_key(row)
                && !self.rows.contains(row)
        })
        .unwrap()
    }

    pub fn company_coins(mut self, coins: i64) -> Self {
        let company = self.company as usize;
        self.world_mut().get_mut::<GroupTable>().cash[company] = coins;
        self
    }

    /// A partner that has paid in `s`.
    pub fn partner(mut self, coins: i64, s: i64, a: i64, k: i64) -> Self {
        self = self.hire(coins, a, k);
        let stake = Stake {
            company: self.company,
            stake: s,
            base: s,
            owed: 0,
            currency: self.currency(),
            liability: Liability::Unlimited,
        };
        let row = *self.rows.last().unwrap();
        let book = &mut self.table_mut().partnership;
        book.stakes.insert(row, stake);
        self
    }

    pub fn hire(mut self, coins: i64, a: i64, k: i64) -> Self {
        let row = self.next_row();
        let (company, home, currency) = (self.company, self.home, self.currency());
        let at = row as usize;
        let agents = self.world_mut().get_mut::<AgentTable>();
        agents.home[at] = home;
        agents.node[at] = home;
        agents.destination[at] = -1;
        agents.arrival_turn[at] = -1;
        agents.vehicle[at] = 0;
        agents.group[at] = company;
        agents.cash[at] = coins;
        let account = WorkingAccount {
            company,
            capital: a,
            own: k,
            held: 0,
            lost: 0,
            share: 500,
            currency,
            since: OPENING,
            stalled: 0,
            idle: 0,
        };
        self.table_mut().partnership.accounts.insert(row, account);
        self.rows.push(row);
        self
    }

    /// One unit that cost `cost` and sells at home for as much.
    pub fn lots(self, row: usize, cost: i64) -> Self {
        self.lots_worth(row, cost, cost)
    }

    pub fn lots_worth(mut self, row: usize, cost: i64, price: i64) -> Self {
        let (row, currency) = (self.rows[row], self.currency());
        let cargo = self.world().get::<CargoTable>();
        let markets = self.world().get::<MarketStore>();
        let (cell, good) = (0..markets.cell_good.len())
            .filter(|&cell| markets.market_for_cell(cell) == self.home)
            .map(|cell| (cell, markets.cell_good[cell]))
            .find(|&(_, good)| {
                let mut rows = self.rows.iter();
                rows.all(|&row| cargo.quantity_of(merchant_holder(row), good) == 0)
            })
            .expect("a good for a new lot");
        self.world_mut().get_mut::<MarketStore>().price[cell] = price as i32;
        let basis = InventoryBasis {
            book: cost,
            group: None,
            tax: None,
        };
        let cargo = self.world_mut().get_mut::<CargoTable>();
        let mut lot = crate::agents::cargo::CargoLot::new(1, Some(basis));
        lot.basis_currency = Some(currency);
        cargo.add_lot(merchant_holder(row), good, lot);
        self
    }

    /// The company owes the households of its home wages of this week.
    pub fn wages(self, coins: i64) -> Self {
        let creditor = Account::Households(self.home);
        self.owes(DebtKind::Wage, creditor, coins)
    }

    pub fn owes(mut self, kind: DebtKind, creditor: Account, coins: i64) -> Self {
        let debt = Debt {
            debtor: Account::Group(self.company),
            creditor,
            currency: self.currency(),
            kind,
            accrual_turn: OPENING,
            row: None,
            outstanding: coins,
        };
        self.table_mut().intermediation.debts.push(debt);
        self
    }

    /// The company holds an advance for goods it has not delivered.
    pub fn deposit(&mut self, coins: i64) {
        let (seller, buyer, home) = (self.company, of_merchant(self.next_row()), self.home);
        let route = ContractRoute {
            from_node: home,
            to_node: home,
            ..ContractRoute::default()
        };
        self.table_mut().add(NewContract {
            seller,
            buyer,
            route,
            quantity: 1,
            unit_price: coins,
            end_turn: OPENING + 13,
            prepaid: coins,
        });
    }

    /// The row sets `coins` aside in an order.
    pub fn reserve(&mut self, row: usize, coins: i64) {
        let (row, home) = (self.rows[row], self.home);
        let world = self.world_mut();
        assert!(reserve_order_cash(world, Account::Merchant(row), coins));
        let orders = world.get_mut::<OrderTable>();
        orders.add(row, home, 0, 1, OPENING, 0);
        let funding = Funding {
            amount: coins,
            limit: coins as i32,
            expires: OPENING + 13,
            ..Funding::default()
        };
        orders.fund(orders.count() - 1, funding);
    }

    /// A company with 400 coins and a member abroad, where a coin of the company buys two.
    pub fn abroad(coins: i64, s: i64, a: i64) -> (Self, [usize; 2]) {
        let mut firm = Self::trading().partner(coins, s, a, 0).company_coins(400);
        let (row, domestic) = (firm.rows[0], firm.currency());
        let nodes = firm.nodes();
        let node = (0..nodes.count())
            .find(|&node| nodes.continent[node] != domestic)
            .unwrap();
        let foreign = nodes.continent[node];
        let world = firm.world_mut();
        let reserves = &mut world.get_mut::<BankState>().international_reserve;
        reserves.fill(1000);
        let rates = &mut world.get_mut::<CurrencyState>().exchange_rate;
        rates.fill(Fx::ONE);
        rates[domestic as usize] = Fx::from_int(2);
        firm.settle(row, node as i32);
        (firm, [domestic as usize, foreign as usize])
    }

    /// The row lives at `node`, with the coins it has as coins of that place.
    pub fn settle(&mut self, row: i32, node: i32) {
        let currency = node_currency(self.nodes(), node);
        let agents = self.world_mut().get_mut::<AgentTable>();
        agents.home[row as usize] = node;
        agents.node[row as usize] = node;
        let accounts = &mut self.table_mut().partnership.accounts;
        if let Some(account) = accounts.get_mut(&row) {
            account.currency = currency;
        }
    }

    /// The company's coins and the first row's, each with the reserve of its currency.
    pub fn by_currency(&self, [domestic, foreign]: [usize; 2]) -> (i64, i64) {
        let reserve = &self.world().get::<BankState>().international_reserve;
        let home = self.company_cash() + reserve[domestic];
        (home, self.cash(0) + reserve[foreign])
    }

    /// A cart of the last row that stands in the books at `book` and sells at home for as much.
    pub fn cart(self, book: i64) -> Self {
        let last = self.rows.len() - 1;
        self.cart_of(last, book)
    }

    pub fn cart_of(mut self, row: usize, book: i64) -> Self {
        let row = self.rows[row];
        let vehicle = TaxVehicleBook {
            taxpayer: Account::Group(self.company),
            currency: self.currency(),
            purchase_turn: OPENING - 1,
            life_weeks: None,
            basis: TaxAmount::from_coins(book),
            depreciated: TaxAmount::from_coins(0),
        };
        self.world_mut().get_mut::<AgentTable>().vehicle[row as usize] = CART;
        let good = vehicle_good(&self.ctx().services.database, CART).unwrap();
        let home = self.home as usize;
        let markets = self.world_mut().get_mut::<MarketStore>();
        let cell = markets.try_find_cell(home, good).expect("a cart market");
        markets.price[cell] = book as i32;
        let books = &mut self.table_mut().company_tax.vehicle_books;
        books.insert(row, vehicle);
        self
    }

    /// A shelf lot of the last row at home, which cost `cost` a unit and sells for `price`.
    pub fn shelf(self, units: i32, cost: i64, price: i32) -> Self {
        let owner = Account::Merchant(*self.rows.last().unwrap());
        self.shelf_of(owner, (units, cost, price))
    }

    pub fn shelf_of(mut self, owner: Account, (units, cost, price): (i32, i64, i32)) -> Self {
        let home = self.home;
        let markets = self.world_mut().get_mut::<MarketStore>();
        let cell = (0..markets.cell_good.len())
            .find(|&cell| {
                markets.market_for_cell(cell) == home
                    && markets.owned_units(cell) == 0
                    && markets.consign_room(cell) >= units
            })
            .expect("an empty shelf");
        markets.price[cell] = price;
        let basis = InventoryBasis {
            book: cost * i64::from(units),
            group: None,
            tax: None,
        };
        assert!(markets.consign_owned_with_basis(cell, owner, units, basis));
        self
    }

    /// A dealer at home bids `bid` for a cart.
    pub fn dealer(&mut self, bid: i32) {
        let good = vehicle_good(&self.ctx().services.database, CART).unwrap();
        let home = self.home;
        let world = self.world_mut();
        let payer = world.household_account_node(home) as usize;
        let markets = world.get_mut::<MarketStore>();
        let cell = markets.try_find_cell(home as usize, good).unwrap();
        markets.price[cell] = bid + LEAST_DEALER_MARGIN;
        assert_eq!(dealer_offer(bid + LEAST_DEALER_MARGIN, 0), bid);
        let households = world.get_mut::<HouseholdCash>();
        households.cash[payer] = 100_000;
        households.pending_units[cell] = 1000;
        let groups = world.get_mut::<GroupTable>();
        let dealer = (0..groups.count())
            .find(|&group| groups.kind[group] == KIND_WHOLESALER && groups.node[group] == home);
        let dealer = dealer.unwrap_or_else(|| groups.add_wholesaler(home) as usize);
        groups.cash[dealer] = 10_000;
        self.ctx_mut().schedule = TierSchedule::every_turn();
    }

    /// Units on shelves that belong to the account.
    pub fn shelf_units(&self, owner: Account) -> i32 {
        let lots = self.world().get::<MarketStore>().titled_lots();
        let own = lots.filter(|(_, lot)| lot.owner == owner);
        own.map(|(_, lot)| lot.units).sum()
    }

    /// Opens the books of the company tax.
    pub fn tax_period(&mut self) -> TaxPeriodKey {
        let period = TaxPeriodKey {
            taxpayer: Account::Group(self.company),
            start_turn: OPENING - 13,
        };
        let terms = TaxJurisdictionPeriod {
            nation: 0,
            currency: self.currency(),
            rate_permille: 200,
            end_turn: None,
        };
        assert!(self.table_mut().company_tax.open_period(period, terms));
        period
    }

    /// Tax of the closed quarter that its assessment will ask for.
    pub fn tax_due(&mut self, coins: i64) {
        let period = self.tax_period();
        let ledger = &mut self.table_mut().company_tax;
        ledger.owe_quarter(OPENING - 1, period, coins);
        assert_eq!(self.figures().tax_due, coins);
    }

    pub fn table(&self) -> &ContractTable {
        self.world().get()
    }

    pub fn table_mut(&mut self) -> &mut ContractTable {
        self.world_mut().get_mut()
    }

    pub fn cash(&self, row: usize) -> i64 {
        self.world().get::<AgentTable>().cash[self.rows[row] as usize]
    }

    pub fn company_cash(&self) -> i64 {
        self.world().get::<GroupTable>().cash[self.company as usize]
    }

    pub fn account(&self, row: usize) -> &WorkingAccount {
        &self.table().partnership.accounts[&self.rows[row]]
    }

    pub fn stake(&self, row: usize) -> &Stake {
        &self.table().partnership.stakes[&self.rows[row]]
    }

    pub fn stakes(&self) -> Vec<&Stake> {
        let book = &self.table().partnership;
        let partners = book.partners(self.company).into_iter();
        partners.map(|row| &book.stakes[&row]).collect()
    }

    pub fn assets(&self, row: usize) -> RowAssets {
        assets::row_assets(self.world(), self.nodes(), &[], self.rows[row])
    }

    pub fn figures(&self) -> CompanyFigures {
        assets::company_figures(self.world(), self.nodes(), &[], self.company)
    }

    /// Coins of all merchants, groups and households.
    pub fn total_coins(&self) -> i64 {
        let world = self.world();
        world.get::<AgentTable>().cash.iter().sum::<i64>()
            + world.get::<GroupTable>().cash.iter().sum::<i64>()
            + world.get::<HouseholdCash>().cash.iter().sum::<i64>()
    }
}
