//! Lots owned by a noble or a nation (Plan 4m Task 3A): a market at a nation's capital with a
//! cell of mid-grade solith, and readers of the sovereign owners' cash.
use super::build_unspoiled;
use super::coinage::assert_metal_identity;
use fes_core::{QualityGrade, WorldLevel};
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::production::lines::build_lines;
use fes_sim::agents::{BankState, DevelopmentState, FacilityTable, GroupTable, NobleState};
use fes_sim::economy::coinage::{Coinage, SOLITH};
use fes_sim::economy::markets::{consign_sovereign, SovereignFill};
use fes_sim::economy::metal_purchases::offer_bullion_lots;
use fes_sim::economy::sovereign_sales::held_by_open_receipts;
use fes_sim::economy::{HouseholdCash, MarketFlows, MarketStore};
use fes_sim::stats::Account;
use fes_sim::world::{NodeBanks, NodeSpecialties, NodeTable, RoadDistances};
use fes_sim::Simulation;

pub struct Capital {
    pub sim: Simulation,
    pub nation: usize,
    /// The nation's node: the house that holds the capital (`NobleState::city_holder`).
    pub house: usize,
    /// The capital's market: the city that is the nation's core.
    pub market: usize,
    /// Mid and high solith on that market.
    pub mid: usize,
    pub high: usize,
    /// A produce cell of the same market (no raw-metal rule).
    pub produce: usize,
}

impl Capital {
    pub fn noble(&self) -> Account {
        Account::Noble(self.house as i32)
    }

    pub fn crown(&self) -> Account {
        Account::BankReserve(self.nation as i32)
    }

    pub fn privy_purse(&self) -> Account {
        Account::CrownPurse(self.nation as i32)
    }

    pub fn household(&self) -> Account {
        Account::Households(self.market as i32)
    }

    pub fn markets(&self) -> &MarketStore {
        self.sim.world().get::<MarketStore>()
    }

    pub fn markets_mut(&mut self) -> &mut MarketStore {
        self.sim.context_mut().world.get_mut::<MarketStore>()
    }

    /// A lot of `owner` at the cell's price; the nation's mid solith comes out of its bullion.
    pub fn consign(&mut self, cell: usize, owner: Account, units: i32) -> bool {
        if (cell, owner) == (self.mid, self.crown()) {
            let nation = self.nation;
            let offered =
                offer_bullion_lots(self.sim.context_mut(), nation, SOLITH, i64::from(units));
            return offered == i64::from(units);
        }
        let price = self.markets().price[cell];
        consign_sovereign(self.sim.context_mut(), cell, owner, units, price)
    }

    /// The nation's solith: (bullion, offered, sold).
    pub fn solith(&self) -> (i64, i64, i64) {
        let c = self.sim.world().get::<Coinage>();
        let of = |column: &[Vec<i64>; 2]| column[SOLITH][self.nation];
        (of(&c.bullion), of(&c.offered), of(&c.sold))
    }

    pub fn sale_proceeds(&self) -> i64 {
        self.sim.world().get::<Coinage>().sale_proceeds[self.nation]
    }

    /// The identity of Y4, and the nation's solith lots, queued rows and held units beside
    /// `offered`.
    pub fn assert_offer(&self, what: &str) {
        assert_metal_identity(&self.sim, what);
        let db = &self.sim.context().services.database;
        let lots = i64::from(self.markets().owned_by(self.mid, self.crown()));
        let held = held_by_open_receipts(self.sim.world(), db, self.nation, SOLITH);
        let queued = i64::from(self.queued_units());
        assert_eq!(lots + queued + held, self.solith().1, "{what}");
    }

    pub fn wallet(&self) -> i64 {
        self.sim.world().get::<BankState>().reserve[self.nation]
    }

    pub fn purse(&self) -> i64 {
        self.sim.world().get::<NobleState>().cash[self.house]
    }

    pub fn queue(&self) -> Vec<SovereignFill> {
        self.markets().sovereign_fills().to_vec()
    }

    pub fn queued_units(&self) -> i32 {
        self.queue().iter().map(|row| row.units).sum()
    }

    /// Empties the cell and sets its price.
    pub fn clear(&mut self, cell: usize, price: i32) {
        let markets = self.markets_mut();
        for lot in markets
            .titled_lots()
            .filter(|(c, _)| *c == cell)
            .collect::<Vec<_>>()
        {
            markets.withdraw_owned(cell, lot.1.owner, lot.1.units);
        }
        markets.price[cell] = price;
        assert_eq!(markets.shelf_units(cell), 0);
    }

    /// A wholesaler of the capital with coins, as an ordinary buyer.
    pub fn dealer(&mut self, cash: i64) -> Account {
        let node = self.market as i32;
        let groups = self.sim.context_mut().world.get_mut::<GroupTable>();
        let g = groups.add_wholesaler(node) as usize;
        groups.cash[g] = cash;
        Account::Group(g as i32)
    }

    /// Only the capital's households hold coins, and plenty of them; solith is cheap and wanted.
    pub fn rich_households(&mut self) {
        let good = self.markets().cell_good[self.mid] as usize;
        let markets = self.markets_mut();
        markets.good_base_demand[good] = 10_000;
        let cash = self.sim.context_mut().world.get_mut::<HouseholdCash>();
        cash.cash.fill(0);
        cash.cash[self.market] = 1_000_000_000;
    }

    /// A private facility with one required market input in the capital's continent and no
    /// aids: (facility, input cell).
    pub fn input_buyer(&self) -> (usize, usize) {
        let s = &self.sim.context().services;
        let w = self.sim.world();
        let (nodes, facilities) = (s.get::<NodeTable>(), w.get::<FacilityTable>());
        let markets = w.get::<MarketStore>();
        let lines = build_lines(
            &s.database,
            nodes,
            markets,
            s.get::<MarketFlows>(),
            s.get::<NodeSpecialties>(),
            s.get::<RoadDistances>(),
            facilities,
            w.get::<DevelopmentState>(),
        );
        let home = nodes.continent[self.market];
        (0..facilities.count())
            .find_map(|f| {
                let def = &s.database.facilities[facilities.def_index[f] as usize];
                let recipe = &s.database.recipes[def.method(s.database.era()).recipe];
                if def.state_owned || recipe.inputs.len() != 1 || !recipe.aids.is_empty() {
                    return None;
                }
                let cells: Vec<usize> = (lines.start[f]..lines.start[f + 1])
                    .filter(|&k| lines.is_input[k] == 1 && lines.cell[k] >= 0)
                    .map(|k| lines.cell[k] as usize)
                    .collect();
                let cell = *cells.first()?;
                let market = markets
                    .market_cell_start
                    .partition_point(|&at| at as usize <= cell)
                    - 1;
                (cells.len() == 1 && nodes.continent[market] == home).then_some((f, cell))
            })
            .expect("a facility buying one input in the capital's continent")
    }

    /// The player stands at the capital with coins.
    pub fn player_here(&mut self, coins: i64) {
        let player = self.sim.context_mut().world.get_mut::<PlayerState>();
        player.node = self.market as i32;
        player.coins.fill(coins);
    }
}

/// The sample world without spoilage, with these config rows, nation 0's capital market and its solith cells.
pub fn capital(config: &[&str]) -> Capital {
    capital_of(build_unspoiled(config))
}

/// The same fixture on a world of the test's own.
pub fn capital_of(sim: Simulation) -> Capital {
    let nodes = sim.context().services.get::<NodeTable>();
    let banks = sim.context().services.get::<NodeBanks>();
    let nation = 0;
    let house = banks.nation_node(nodes, nation) as usize;
    let market = nodes.core[house] as usize;
    assert_eq!(nodes.level_of(market as i32), WorldLevel::City);
    let db = &sim.context().services.database;
    let solith = db.try_get_good("solith", QualityGrade::Low).unwrap().0;
    let produce = db.try_get_good("produce", QualityGrade::Mid).unwrap().0;
    let markets = sim.world().get::<MarketStore>();
    let grades = markets.grade_cells(market, solith);
    let mid = grades[QualityGrade::Mid as usize].expect("mid solith at the capital");
    let high = grades[QualityGrade::High as usize].expect("high solith at the capital");
    let produce = markets.try_find_cell(market, produce).expect("produce");
    let mut c = Capital {
        sim,
        nation: nation as usize,
        house,
        market,
        mid,
        high,
        produce,
    };
    for cell in [mid, high, produce] {
        c.clear(cell, 25);
    }
    c
}

/// Another nation's capital on another continent, or on this one: (nation, market).
pub fn other_capital(c: &Capital, same_continent: bool) -> Option<(usize, usize)> {
    let nodes = c.sim.context().services.get::<NodeTable>();
    let banks = c.sim.context().services.get::<NodeBanks>();
    let home = nodes.continent[c.market];
    (0..banks.nation_count(nodes)).find_map(|n| {
        let market = nodes.core[banks.nation_node(nodes, n) as usize] as usize;
        (n as usize != c.nation && (nodes.continent[market] == home) == same_continent)
            .then_some((n as usize, market))
    })
}
