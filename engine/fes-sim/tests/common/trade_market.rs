//! A market in an open week, for the immediate-trade tests (V44 Plan A).
use super::banks::set_deposit;
use super::{build_sample, clear_market_cell, market_seller};
use fes_core::QualityGrade;
use fes_sim::agents::banks::BankState;
use fes_sim::agents::cargo::{warehouse_holder, CargoTable, PLAYER_CART};
use fes_sim::agents::facilities::{FacilityTable, OWNER_PLAYER};
use fes_sim::agents::groups::{GroupTable, KIND_WHOLESALER};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::receipts::{ReceiptBook, ReceiptId};
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{PlayerCommand, RejectCode, SimEventRecord, Simulation};

pub struct Market {
    pub sim: Simulation,
    pub good: i32,
    pub cell: usize,
    pub node: i32,
}

/// `market_with` the default configuration.
pub fn market(shelf: i32, old: i32) -> Market {
    market_with(&[], shelf, old)
}

/// A hamlet market with a funded dealer, retail demand and an open week; the shelf holds
/// `shelf` units of a second, unfunded local dealer and the cart `old` older units.
pub fn market_with(config: &[&str], shelf: i32, old: i32) -> Market {
    let sim = build_sample(config);
    let nodes = sim.context().services.get::<NodeTable>();
    let node = nodes.try_find("aur_n1_r1_c1").unwrap().0;
    market_at(sim, node, shelf, old)
}

/// The same market at a bank branch, the player with a deposit there and no coins; the
/// state's own coins there are `reserve`.
pub fn bank_market(deposit: i64, reserve: i64) -> Market {
    let sim = build_sample(&[]);
    let nodes = sim.context().services.get::<NodeTable>();
    let banks = sim.context().services.get::<NodeBanks>();
    let markets = sim.world().get::<MarketStore>();
    let node = (0..nodes.count() as i32)
        .find(|&n| {
            banks.branch_nation(nodes, n) >= 0
                && markets.try_find_cell(n as usize, produce(&sim)).is_some()
        })
        .expect("a branch with a market");
    let mut m = market_at(sim, node, 10, 0);
    let nation = m.nation();
    let world = &mut m.sim.context_mut().world;
    world.get_mut::<PlayerState>().coins.fill(0);
    let bank = world.get_mut::<BankState>();
    set_deposit(bank, nation, deposit);
    bank.reserve[nation] = reserve;
    m
}

fn produce(sim: &Simulation) -> i32 {
    let db = &sim.context().services.database;
    db.try_get_good("produce", QualityGrade::Mid).unwrap().0
}

fn market_at(mut sim: Simulation, node: i32, shelf: i32, old: i32) -> Market {
    let good = produce(&sim);
    sim.open_week().unwrap().unwrap();
    let seller = market_seller(&mut sim, node as usize);
    let ctx = sim.context_mut();
    let player = ctx.world.get_mut::<PlayerState>();
    player.node = node;
    player.coins.fill(1_000_000);
    let groups = ctx.world.get_mut::<GroupTable>();
    for g in 0..groups.count() {
        if groups.node[g] == node && groups.kind[g] == KIND_WHOLESALER {
            groups.cash[g] = 0;
        }
    }
    let dealer = groups.add_wholesaler(node) as usize;
    groups.cash[dealer] = 1_000_000;
    ctx.world.get_mut::<HouseholdCash>().cash.fill(50_000);
    if old > 0 {
        ctx.world
            .get_mut::<CargoTable>()
            .change(PLAYER_CART, good, old);
    }
    let markets = ctx.world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(node as usize, good).unwrap();
    markets.good_base_demand[good as usize] = 400;
    fes_sim::testing::eras::set_base_price(markets, good, 1_000);
    markets.price[cell] = 1_000;
    clear_market_cell(markets, cell);
    if shelf > 0 {
        assert!(markets.consign_owned(cell, seller, shelf));
    }
    Market {
        sim,
        good,
        cell,
        node,
    }
}

impl Market {
    pub fn now(&mut self, cmd: PlayerCommand) -> Result<Option<ReceiptId>, RejectCode> {
        let out = self.sim.apply_now(cmd, None).unwrap();
        out.result.map_err(|r| r.code)
    }

    pub fn buy(&mut self, quantity: i32) -> ReceiptId {
        let good = self.good;
        let id = self
            .now(PlayerCommand::BuyGoods {
                good,
                quantity,
                pay_from_deposit: false,
            })
            .unwrap()
            .unwrap();
        let filled = self
            .sim
            .world()
            .get::<ReceiptBook>()
            .get(id)
            .unwrap()
            .filled;
        assert_eq!(filled, quantity);
        id
    }

    pub fn sell(&mut self, quantity: i32) -> Result<i32, RejectCode> {
        let good = self.good;
        let id = self.now(PlayerCommand::SellGoods { good, quantity })?;
        let book = self.sim.world().get::<ReceiptBook>();
        Ok(book.get(id.unwrap()).unwrap().filled)
    }

    pub fn try_consign(&mut self, quantity: i32) -> Result<(), RejectCode> {
        let good = self.good;
        self.now(PlayerCommand::ConsignGoods { good, quantity })
            .map(|_| ())
    }

    pub fn consign(&mut self, quantity: i32) {
        self.try_consign(quantity).unwrap();
    }

    pub fn withdraw(&mut self, quantity: i32) {
        let good = self.good;
        self.now(PlayerCommand::WithdrawConsignment { good, quantity })
            .unwrap();
    }

    /// Gives the player a facility at the market; returns it and its warehouse.
    pub fn warehouse(&mut self) -> (i32, i32) {
        let facilities = self.sim.context_mut().world.get_mut::<FacilityTable>();
        let f = (0..facilities.count())
            .find(|&f| facilities.node[f] == self.node)
            .expect("a facility at the market");
        facilities.owner[f] = OWNER_PLAYER;
        (f as i32, warehouse_holder(f as i32))
    }

    pub fn carry(&mut self, facility: i32, quantity: i32, to_warehouse: bool) {
        let good = self.good;
        self.now(PlayerCommand::MoveCargo {
            facility,
            good,
            quantity,
            to_warehouse,
        })
        .unwrap();
    }

    pub fn cargo(&self) -> &CargoTable {
        self.sim.world().get::<CargoTable>()
    }

    pub fn in_cart(&self) -> i32 {
        self.cargo().quantity_of(PLAYER_CART, self.good)
    }

    pub fn tagged(&self, holder: i32, id: ReceiptId) -> i32 {
        self.cargo().units_with_receipt(holder, id)
    }

    pub fn consigned(&self, id: ReceiptId) -> i32 {
        let markets = self.sim.world().get::<MarketStore>();
        markets.consigned_with_receipt(self.cell, id)
    }

    /// Buys from the deposit; returns the units filled.
    pub fn buy_from_deposit(&mut self, quantity: i32) -> Result<i32, RejectCode> {
        let good = self.good;
        let id = self.now(PlayerCommand::BuyGoods {
            good,
            quantity,
            pay_from_deposit: true,
        })?;
        let book = self.sim.world().get::<ReceiptBook>();
        Ok(book.get(id.unwrap()).unwrap().filled)
    }

    /// The local bank's nation; the market must be a branch.
    pub fn nation(&self) -> usize {
        let services = &self.sim.context().services;
        let nodes = services.get::<NodeTable>();
        services.get::<NodeBanks>().branch_nation(nodes, self.node) as usize
    }

    pub fn coins(&self) -> i64 {
        self.sim.world().get::<PlayerState>().coins.iter().sum()
    }

    /// The market after a save and a load.
    pub fn copy(&self) -> Self {
        let services = &self.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        let mut sim = Simulation::load(db, map, &self.sim.save()).expect("load");
        // Catalogue data, which a save does not hold.
        let live = self.sim.world().get::<MarketStore>();
        let markets = sim.context_mut().world.get_mut::<MarketStore>();
        markets.good_base_demand.clone_from(&live.good_base_demand);
        markets.good_base_price.clone_from(&live.good_base_price);
        markets.good_usual_price.clone_from(&live.good_usual_price);
        Self { sim, ..*self }
    }

    /// What a large load of the player's older goods would sell for now: (price, units) tiers.
    pub fn bids(&self) -> Vec<(i32, i32)> {
        const LOAD: i32 = 2_000;
        let mut copy = self.copy();
        let cargo = copy.sim.context_mut().world.get_mut::<CargoTable>();
        cargo.change(PLAYER_CART, self.good, LOAD);
        let good = self.good;
        let quantity = LOAD;
        let Ok(id) = copy.now(PlayerCommand::SellGoods { good, quantity }) else {
            return Vec::new();
        };
        let book = copy.sim.world().get::<ReceiptBook>();
        let fills = &book.get(id.unwrap()).unwrap().fills;
        fills.iter().map(|f| (f.unit_price, f.units)).collect()
    }

    pub fn step(&mut self) -> Vec<SimEventRecord> {
        self.sim.step().expect("step").events
    }

    pub fn reload(&mut self) {
        *self = self.copy();
    }
}
