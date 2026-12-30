//! A house spends on goods for itself and keeps what it needs until its next tax (dispositions
//! design N1 to N4, plan P-e, P-f, P-n, P-q, P-r).
use crate::common::{
    assert_conserved, assert_saved_and_loaded, build_sample, clear_market_cell, market_seller,
    metals::{move_coins, set_turn},
    sample_config, set_market_offer,
};
use fes_core::{QualityGrade, WorldLevel};
use fes_data::{database::GameDatabase, MapDef};
use fes_sim::agents::local_rule::{keep, needs, LocalRule};
use fes_sim::agents::nobles::NobleSystem;
use fes_sim::agents::{FacilityTable, NobleState};
use fes_sim::economy::house_demand::buy_for_house;
use fes_sim::economy::markets::consign_sovereign;
use fes_sim::economy::treasure::Treasure;
use fes_sim::economy::{HouseholdState, MarketStore};
use fes_sim::pipeline::System;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, SimulationBuilder};
use QualityGrade::{Best, High, Low, Mid};

const LUXURIES: [&str; 2] = ["saffra", "mirel"];
pub const SEMI: &str = "ale";
pub const NECESSITY: &str = "bread";

/// A house and its market, where it wants the goods laid down there and nothing else.
pub struct House {
    pub sim: Simulation,
    pub node: i32,
    pub market: usize,
}

impl House {
    pub fn at(level: WorldLevel) -> Self {
        let sim = build_sample(&[]);
        let nodes = sim.context().services.get::<NodeTable>();
        let nobles = sim.world().get::<NobleState>();
        let node = nobles.houses(nodes).find(|&n| nodes.level_of(n) == level);
        let node = node.expect("a house of that level");
        let market = match level {
            WorldLevel::Village => nodes.ancestor_at(node, WorldLevel::City),
            _ => nodes.core[node as usize],
        };
        Self::buying_at(sim, node, market)
    }

    pub fn buying_at(mut sim: Simulation, node: i32, market: i32) -> Self {
        let markets = sim.context_mut().world.get_mut::<MarketStore>();
        markets.good_base_demand.fill(0);
        market_seller(&mut sim, market as usize);
        Self {
            sim,
            node,
            market: market as usize,
        }
    }

    pub fn cell(&self, good: &str, grade: QualityGrade) -> usize {
        let good = self
            .sim
            .context()
            .services
            .database
            .try_get_good(good, grade);
        let markets = self.sim.world().get::<MarketStore>();
        let cell = markets.try_find_cell(self.market, good.unwrap().0);
        cell.expect("a market cell")
    }

    /// Lays down `(price, units)` of the good by grade, the lowest first.
    pub fn offer(&mut self, good: &str, grades: [(i32, i32); 4]) {
        for (grade, terms) in [Low, Mid, High, Best].into_iter().zip(grades) {
            self.lay(good, grade, terms);
        }
    }

    pub fn lay(&mut self, good: &str, grade: QualityGrade, (price, units): (i32, i32)) {
        let cell = self.cell(good, grade);
        let markets = self.sim.context_mut().world.get_mut::<MarketStore>();
        let item = markets.cell_good[cell] as usize;
        markets.good_base_demand[item] = 1;
        markets.price[cell] = price;
        clear_market_cell(markets, cell);
        set_market_offer(&mut self.sim, cell, units);
    }

    pub fn one(&mut self, good: &str, price: i32, units: i32) {
        self.offer(good, [(price, 0), (price, 0), (price, 0), (price, units)]);
    }

    pub fn left(&self, good: &str) -> [i32; 4] {
        let markets = self.sim.world().get::<MarketStore>();
        [Low, Mid, High, Best].map(|grade| markets.shelf_units(self.cell(good, grade)))
    }

    pub fn bids(&self, good: &str) -> [i32; 4] {
        let markets = self.sim.world().get::<MarketStore>();
        [Low, Mid, High, Best].map(|grade| markets.input_bid[self.cell(good, grade)])
    }

    pub fn purse(&self) -> i64 {
        self.sim.world().get::<NobleState>().cash[self.node as usize]
    }

    pub fn fill(&mut self, coins: i64) {
        let more = coins - self.purse();
        let nodes = self.sim.context().services.get::<NodeTable>();
        let continent = nodes.continent[self.node as usize];
        let places = &self.sim.world().get::<FacilityTable>().node;
        let near = |&node: &i32| nodes.continent[node as usize] == continent;
        let place = places.iter().position(near).unwrap();
        move_coins(&mut self.sim, Account::Noble(self.node), place, more);
    }

    fn buy(&mut self, budget: i64) -> i64 {
        self.fill(budget);
        self.spend(budget)
    }

    pub fn spend(&mut self, budget: i64) -> i64 {
        let had = self.purse();
        let ctx = self.sim.context_mut();
        let paid = buy_for_house(&mut ctx.world, &ctx.services, self.node, budget);
        assert_eq!(self.purse(), had - paid);
        paid
    }

    pub fn week(&mut self) {
        NobleSystem.execute(self.sim.context_mut()).unwrap();
    }

    /// What it paid of this kind so far.
    pub fn paid(&self, kind: TransferKind) -> i64 {
        let records = self.sim.world().journal.records().iter();
        let own = records.filter(|r| r.payer == Account::Noble(self.node) && r.kind == kind);
        own.map(|r| r.amount).sum()
    }
}

#[test]
fn a_house_splits_its_week_between_goods_and_wages() {
    let mut house = House::at(WorldLevel::Village);
    house.one(SEMI, 50, 9);
    house.fill(10_000);
    house.week();
    assert_eq!(house.paid(TransferKind::Wage), 80);
    assert_eq!(house.paid(TransferKind::Purchase), 100, "two of the 120");
    assert_eq!(house.purse(), 10_000 - 80 - 100);
    assert_eq!(house.left(SEMI), [0, 0, 0, 7]);
}

#[test]
fn it_spends_no_more_than_it_has() {
    let mut house = House::at(WorldLevel::Village);
    house.one(SEMI, 50, 9);
    house.fill(120);
    assert_eq!(house.spend(400), 100);
}

#[test]
fn a_village_without_a_city_buys_at_home() {
    let source = sample_config(&[]);
    let mut map = MapDef::load(&source).unwrap();
    let of = |map: &MapDef, level| map.nodes.iter().position(|n| n.level == level).unwrap();
    let region = map.nodes[of(&map, WorldLevel::Region)].key.clone();
    let village = of(&map, WorldLevel::Village);
    map.nodes[village].parent_key = region;
    let key = map.nodes[village].key.clone();
    let db = GameDatabase::load(&source).unwrap();
    let builder = SimulationBuilder::new(db, map, 42).with_default_modules();
    let sim = builder.unwrap().build().unwrap();
    let nodes = sim.context().services.get::<NodeTable>();
    let node = nodes.try_find(&key).unwrap().0;
    assert_eq!(nodes.ancestor_at(node, WorldLevel::City), -1);
    let mut house = House::buying_at(sim, node, node);
    house.lay(SEMI, Low, (50, 9));
    assert_eq!(house.buy(120), 100);
    let markets = house.sim.world().get::<MarketStore>();
    assert_eq!(markets.shelf_units(house.cell(SEMI, Low)), 7);
}

#[test]
fn it_takes_no_necessity_while_the_place_lacks_them() {
    for level in [WorldLevel::Village, WorldLevel::City] {
        let mut house = House::at(level);
        house.one(NECESSITY, 50, 9);
        let place = house.node as usize;
        let supply = |house: &mut House, met| {
            let world = &mut house.sim.context_mut().world;
            let people = world.get_mut::<HouseholdState>();
            people.necessity_wanted[place] = 1_000;
            people.necessity_met[place] = met;
        };
        supply(&mut house, 899);
        assert_eq!(house.buy(120), 0);
        assert_eq!(house.bids(NECESSITY), [0; 4], "nor does it ask for any");
        supply(&mut house, 1_000);
        assert_eq!(house.buy(120), 100);
    }
}

#[test]
fn it_buys_the_better_grade_first() {
    let mut house = House::at(WorldLevel::Village);
    house.offer(SEMI, [(20, 9), (60, 9), (80, 0), (100, 1)]);
    assert_eq!(house.buy(250), 100 + 2 * 60 + 20);
    assert_eq!(house.left(SEMI), [8, 7, 0, 0]);
    assert_eq!(house.bids(SEMI), [0; 4], "10 coins buy no unit of the best");
}

#[test]
fn a_small_part_goes_on_to_the_next_good() {
    let mut house = House::at(WorldLevel::Village);
    house.one(LUXURIES[0], 700, 9);
    house.one(SEMI, 550, 9);
    assert_eq!(house.buy(600), 550);
    assert_eq!(house.left(LUXURIES[0])[3], 9);
    assert_eq!(house.left(SEMI)[3], 8);
    assert_eq!(house.bids(LUXURIES[0]), [0; 4], "it could not pay for one");
}

/// Luxuries come before semi-luxuries, and of the same class the cheaper good comes first.
#[test]
fn the_goods_come_by_class_then_price() {
    let mut house = House::at(WorldLevel::Village);
    let [first, second] = LUXURIES;
    for (cheap, dear) in [(first, second), (second, first)] {
        house.one(cheap, 350, 9);
        house.one(dear, 400, 9);
        house.one(SEMI, 300, 9);
        // 300 to each: 300, 600 and then 200 + 300.
        assert_eq!(house.buy(900), 400 + 300);
        assert_eq!(house.left(cheap)[3], 9);
        assert_eq!((house.left(dear)[3], house.left(SEMI)[3]), (8, 8));
    }
}

#[test]
fn an_empty_market_leaves_a_bid_and_the_coins() {
    let mut house = House::at(WorldLevel::Village);
    house.offer(SEMI, [(20, 0), (30, 0), (40, 0), (50, 0)]);
    house.fill(10_000);
    house.week();
    assert_eq!(house.purse(), 10_000 - 80, "the wages alone");
    assert_eq!(house.bids(SEMI), [0, 0, 0, 2]);
    house.one(LUXURIES[0], 60, 0);
    house.one(SEMI, 60, 1);
    assert_eq!(house.buy(480), 60);
    assert_eq!(
        house.bids(LUXURIES[0]),
        [0, 0, 0, 4],
        "its coins stay with it"
    );
    assert_eq!(house.bids(SEMI), [0, 0, 0, 2 + 3]);
    let cell = house.cell(SEMI, Best);
    let markets = house.sim.context_mut().world.get_mut::<MarketStore>();
    markets.input_bid[cell] = i32::MAX - 1;
    house.buy(480);
    assert_eq!(house.bids(SEMI)[3], i32::MAX);
}

/// The one market it knows is the capital's.
#[test]
fn the_royal_house_buys_in_the_capital() {
    let mut house = House::at(WorldLevel::Nation);
    house.one(SEMI, 50, 9);
    house.fill(10_000);
    house.week();
    assert_eq!(house.paid(TransferKind::Purchase), 100);
    assert_eq!(house.left(SEMI), [0, 0, 0, 7]);
    // Its people are those of the capital.
    house.one(SEMI, 50, 0);
    house.one(NECESSITY, 40, 9);
    let market = house.market;
    let people = house.sim.context_mut().world.get_mut::<HouseholdState>();
    people.necessity_wanted[market] = 1_000;
    people.necessity_met[market] = 999;
    house.buy(100);
    assert_eq!(house.left(NECESSITY)[3], 9);
}

#[test]
fn a_treasure_it_buys_is_kept_and_its_own_offers_are_not_bought() {
    const PLATE: &str = "argen_plate";
    let mut house = House::at(WorldLevel::City);
    house.one(PLATE, 100, 1);
    let cell = house.cell(PLATE, Best);
    let owner = Account::Noble(house.node);
    let item = house.sim.world().get::<MarketStore>().cell_good[cell];
    let ctx = house.sim.context_mut();
    assert!(consign_sovereign(ctx, cell, owner, 3, 100));
    assert_eq!(house.buy(400), 100);
    let treasure = house.sim.world().get::<Treasure>();
    let k = treasure.items.len();
    let i = treasure.items.binary_search(&item).unwrap();
    assert_eq!(treasure.noble[house.node as usize * k + i], 1);
}

#[test]
fn a_place_without_people_keeps_nothing_and_does_not_panic() {
    let mut house = House::at(WorldLevel::Village);
    let node = house.node as usize;
    house.fill(0);
    let world = &mut house.sim.context_mut().world;
    world.get_mut::<LocalRule>().income_last[node] = 0;
    world.get_mut::<HouseholdState>().population[node] = 0;
    for _ in 0..2 {
        house.sim.step().unwrap();
        let ctx = house.sim.context();
        let config = &ctx.services.database.config;
        assert_eq!(keep(&ctx.world, config, house.node), 0);
        assert_eq!(needs(&ctx.world, config, house.node), 0);
    }
}

#[test]
fn coins_are_conserved_over_a_quarter() {
    let mut sim = build_sample(&["world.sized_start,1"]);
    let mut bought = 0;
    for week in 0..13 {
        sim.step().unwrap();
        assert_conserved(&sim, &format!("week {week}"));
        let turn = sim.context().turn() - 1;
        let goods = sim.world().journal.goods().iter();
        let treasure = &sim.world().get::<Treasure>().items;
        bought += goods
            .filter(|g| g.turn == turn && matches!(g.buyer, Account::Noble(_)))
            .filter(|g| !treasure.contains(&g.good))
            .count();
    }
    assert!(bought > 0, "a house bought");
    assert_saved_and_loaded(&sim);
}

#[test]
fn an_empty_opening_purse_still_has_a_keep() {
    let full = build_sample(&["world.sized_start,1", "start.noble_purse_weeks,52"]);
    let empty = build_sample(&["world.sized_start,1", "start.noble_purse_weeks,0"]);
    let purses = |sim: &Simulation| sim.world().get::<NobleState>().cash.clone();
    let income = &empty.world().get::<LocalRule>().income_last;
    assert!(purses(&empty).iter().all(|&coins| coins == 0));
    assert_eq!(income, &purses(&full));
    assert!(income.iter().any(|&coins| coins > 0));
}

/// The household tax of a year is paid in the first week of the next one.
#[test]
fn the_year_closes_with_its_tax_in_it() {
    let mut sim = build_sample(&["world.sized_start,1"]);
    let mut income = vec![0; sim.world().get::<NobleState>().cash.len()];
    let mut tax = 0;
    for turn in [0, 1, 52] {
        set_turn(&mut sim, turn);
        sim.step().unwrap();
        for r in sim
            .world()
            .journal
            .records()
            .iter()
            .filter(|r| r.turn == turn)
        {
            let Account::Noble(house) = r.payee else {
                continue;
            };
            let own = matches!(r.payer, Account::Noble(_) | Account::Households(_));
            match r.kind {
                TransferKind::Tax => tax += i64::from(turn == 52) * r.amount,
                TransferKind::Dividend | TransferKind::Interest | TransferKind::TollPart => {}
                TransferKind::Transfer if own => {}
                _ => continue,
            }
            income[house as usize] += r.amount;
        }
        let rule = sim.world().get::<LocalRule>();
        if turn == 52 {
            assert_eq!(rule.income_last, income);
            assert!(rule.income_year.iter().all(|&coins| coins == 0));
        } else {
            assert_eq!(rule.income_year, income);
        }
    }
    assert!(tax > 0, "the houses had their part of the tax in that week");
}

#[test]
fn what_is_needed_falls_to_the_next_tax() {
    let mut house = House::at(WorldLevel::Village);
    let (node, world) = (house.node, &mut house.sim.context_mut().world);
    world.get_mut::<LocalRule>().income_last[node as usize] = 1_040;
    for (week, needed) in [(0, 780), (26, 390), (51, 15), (52, 780)] {
        set_turn(&mut house.sim, week);
        let ctx = house.sim.context();
        let config = &ctx.services.database.config;
        assert_eq!(keep(&ctx.world, config, node), 780);
        assert_eq!(needs(&ctx.world, config, node), needed, "week {week}");
    }
    let world = &mut house.sim.context_mut().world;
    world.get_mut::<LocalRule>().income_last[node as usize] = i64::MAX;
    let ctx = house.sim.context();
    let kept = keep(&ctx.world, &ctx.services.database.config, node);
    assert_eq!(kept, (i128::from(i64::MAX) * 39 / 52) as i64);
}
