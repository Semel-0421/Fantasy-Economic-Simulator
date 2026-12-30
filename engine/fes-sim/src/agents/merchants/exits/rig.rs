//! One merchant row on its own account, for the tests of parts B and C.
use crate::agents::cargo::{merchant_holder, CargoLot};
use crate::agents::facilities::MODE_AUTOMATED;
use crate::agents::groups::KIND_COMPANY;
use crate::agents::intermediation::{
    CarriageIntake, CarriageProgress, CarriageTollArrear, Debt, DebtKind,
};
use crate::agents::private_banks::deposits::{deposit, CustodyTable};
use crate::agents::private_banks::merchants_bank;
use crate::agents::{AgentTable, CargoTable, ContractTable, GroupTable, MerchantSystem};
use crate::economy::markets::InventoryBasis;
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::stats::Account;
use crate::world::{node_currency, NodeTable, RouteTable};
use crate::{SimClock, SimContext, Simulation, SimulationBuilder, WorldState};
use fes_core::{testing::free_data_dir, Fx};
use fes_data::{database::GameDatabase, FileDataSource, MapDef, SimulationConfig};

pub(crate) const TURN: i32 = 20;

pub(crate) struct Solo {
    pub sim: Simulation,
    pub row: i32,
    /// The group that owns the row.
    pub owner: i32,
    pub home: i32,
}

impl Solo {
    /// A row with `coins`, a pack animal and no goods; its upkeep is 10 a week.
    pub fn new(coins: i64) -> Self {
        Self::with(coins, |_| {})
    }

    pub fn with(coins: i64, configure: impl FnOnce(&mut SimulationConfig)) -> Self {
        let source = FileDataSource::new(free_data_dir());
        let mut db = GameDatabase::load(&source).unwrap();
        db.config.world_prehistory_weeks = 0;
        db.config.merchant_upkeep = [10; 5];
        db.config.merchant_traits_enabled = false;
        db.config.merchant_vehicle_cost = [Fx::ONE; 3];
        configure(&mut db.config);
        let mut sim = SimulationBuilder::new(db, MapDef::load(&source).unwrap(), 42)
            .with_default_modules()
            .unwrap()
            .build()
            .unwrap();
        let ctx = sim.context_mut();
        ctx.services.get_mut::<RouteTable>().base_fee.fill(0);
        let world = &mut ctx.world;
        world.get_mut::<SimClock>().turn = TURN;
        world.journal.clear();
        let home = world.get::<AgentTable>().home[0];
        let owner = world
            .get_mut::<GroupTable>()
            .add(KIND_COMPANY, home, -1, 0, false);
        let agents = world.get_mut::<AgentTable>();
        agents.group[0] = owner;
        agents.node[0] = home;
        agents.destination[0] = -1;
        agents.arrival_turn[0] = -1;
        agents.vehicle[0] = 0;
        agents.mode[0] = MODE_AUTOMATED;
        agents.cash[0] = coins;
        world.get_mut::<CargoTable>().clear(merchant_holder(0));
        let table = world.get_mut::<ContractTable>();
        table.intermediation.employment.remove(&0);
        assert!(super::on_own_account(world, 0));
        Self {
            sim,
            row: 0,
            owner,
            home,
        }
    }

    /// Whether its save is accepted.
    pub fn loads(&self) -> bool {
        self.load().is_ok()
    }

    fn load(&self) -> Result<Simulation, crate::SimError> {
        let services = &self.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, &self.sim.save())
    }

    /// The simulation its save loads.
    pub fn reload(&self) -> Simulation {
        let mut loaded = self.load().unwrap();
        let services = &mut loaded.context_mut().services;
        services.get_mut::<RouteTable>().base_fee.fill(0);
        loaded
    }

    pub fn ctx(&mut self) -> &mut SimContext {
        self.sim.context_mut()
    }

    pub fn world(&self) -> &WorldState {
        self.sim.world()
    }

    pub fn world_mut(&mut self) -> &mut WorldState {
        &mut self.ctx().world
    }

    pub fn nodes(&self) -> &NodeTable {
        self.sim.context().services.get()
    }

    pub fn currency(&self) -> i32 {
        node_currency(self.nodes(), self.home)
    }

    pub fn debtor(&self) -> Account {
        Account::Merchant(self.row)
    }

    pub fn cash(&self) -> i64 {
        self.world().get::<AgentTable>().cash[self.row as usize]
    }

    pub fn table_mut(&mut self) -> &mut ContractTable {
        self.world_mut().get_mut()
    }

    pub fn households(&self) -> Account {
        Account::Households(self.home).canonical(self.world())
    }

    /// An own debt `age` weeks old.
    pub fn debt(&self, kind: DebtKind, age: i32, outstanding: i64) -> Debt {
        Debt {
            debtor: self.debtor(),
            creditor: self.households(),
            currency: self.currency(),
            kind,
            accrual_turn: TURN - age,
            row: Some(self.row),
            outstanding,
        }
    }

    pub fn owes(mut self, kind: DebtKind, age: i32, outstanding: i64) -> Self {
        let debt = self.debt(kind, age, outstanding);
        self.table_mut().intermediation.debts.push(debt);
        self
    }

    /// A toll the row owes as the shipper of contract 7, kept with its dispatch.
    pub fn owes_carriage_toll(mut self, age: i32, outstanding: i64) -> Self {
        let debt = Debt {
            row: None,
            ..self.debt(DebtKind::Toll, age, outstanding)
        };
        let mut progress = CarriageProgress::new(CarriageIntake::MarketShelf, 3, 4);
        let arrear = CarriageTollArrear { dispatch: 3, debt };
        progress.toll_arrears.push(arrear);
        self.table_mut().carriage_progress.insert(7, progress);
        self
    }

    /// Puts coins in hand into the vault of the row's bank.
    pub fn leave_at_bank(&mut self, coins: i64) {
        let (row, account) = (self.row, self.debtor());
        let world = self.world_mut();
        let bank = merchants_bank(world, row).expect("a trade bank");
        assert_eq!(deposit(world, account, bank, coins), coins);
    }

    pub fn at_bank(&self) -> i64 {
        let claims = self.world().get::<CustodyTable>().claims_of(self.debtor());
        claims.map(|(_, coins)| coins).sum()
    }

    /// (kind, week, outstanding) of the row's own debts.
    pub fn debts(&self) -> Vec<(DebtKind, i32, i64)> {
        let own = crate::agents::intermediation::partnership::assets::own_debts;
        own(self.world(), &[], self.row)
            .map(|debt| (debt.kind, debt.accrual_turn, debt.outstanding))
            .collect()
    }

    pub fn age(&self) -> i32 {
        super::own_debts::oldest_age(self.world(), self.row)
    }

    pub fn is_bankrupt(&mut self) -> bool {
        let row = self.row;
        super::list_bankrupts(self.ctx())
            .iter()
            .any(|&(bankrupt, _)| bankrupt == row)
    }

    pub fn collect(&mut self) {
        let ctx = self.ctx();
        let mut budget = ExchangeBudget::take(&mut ctx.world);
        super::own_debts::collect_own_debts(ctx, &mut budget);
        budget.put_back(&mut ctx.world);
    }

    pub fn run_merchants(&mut self) {
        MerchantSystem::default().run_detailed(self.ctx());
    }

    /// Cargo aboard that cost `cost`.
    #[allow(dead_code)]
    pub fn cargo(mut self, good: i32, units: i32, cost: i64) -> Self {
        let (holder, currency) = (merchant_holder(self.row), self.currency());
        let basis = InventoryBasis {
            book: cost,
            group: None,
            tax: None,
        };
        let mut lot = CargoLot::new(units, Some(basis));
        lot.basis_currency = Some(currency);
        let cargo = self.world_mut().get_mut::<CargoTable>();
        cargo.add_lot(holder, good, lot);
        self
    }
}
