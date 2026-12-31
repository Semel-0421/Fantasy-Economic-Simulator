//! What merchants fear of a fall in price, and what they do about it (regional guilds design 8.7,
//! MH1 and MH3).
use crate::common::coin_gap;
use crate::requests_merchants as groups;

use fes_core::{Fx, QualityGrade, SimDetail};
use fes_sim::agents::discontent::Discontent;
use fes_sim::agents::merchants::traits::{trait_of, AGGRESSIVE, CAUTIOUS, EXPEDITION};
use fes_sim::agents::price_swing::{fall_chance, MeanSwing};
use fes_sim::agents::requests::least::open_entry;
use fes_sim::agents::requests::settle::withdraw_facility;
use fes_sim::agents::requests::{NewRequest, Poster, RequestBoard};
use fes_sim::agents::{AgentTable, CargoTable, FacilityTable, MerchantSystem, PrivateBanks};
use fes_sim::agents::{GroupTable, LodState, PolicyState};
use fes_sim::economy::{HouseholdCash, HouseholdState, MarketStore};
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::world::{NodeTolls, RouteTable, WorldState};
use fes_sim::{Simulation, System};

pub(crate) const UNITS: i64 = 50;
pub(crate) const PRICE: i32 = 300;
/// Fifty units bring 1,000 as a free load and 850 as an order.
const THERE: i32 = 320;
const REWARD: i64 = 317;
/// A wild market: with the weeks of any trip the chance is the most there is.
pub(crate) const WILD: i64 = 500;

const FREE_ROADS: [&str; 15] = [
    "merchants.judge_hops,1",
    "merchants.continent.upkeep,0",
    "merchants.nation.upkeep,0",
    "merchants.region.upkeep,0",
    "merchants.city.upkeep,0",
    "merchants.village.upkeep,0",
    "merchants.vehicle0.cost_permille,1",
    "merchants.vehicle1.cost_permille,1",
    "merchants.vehicle2.cost_permille,1",
    "merchants.vehicle0.danger_permille,0",
    "merchants.vehicle1.danger_permille,0",
    "merchants.vehicle2.danger_permille,0",
    "merchants.cautious.min_margin_permille,0",
    "merchants.aggressive.min_margin_permille,0",
    "merchants.rumors,0",
];

fn permille(value: Fx) -> i64 {
    value.mul_int(1_000)
}

/// A merchant without goods at a market with fifty units; the only town that pays more for them
/// lies a road away.
pub(crate) struct Road {
    pub(crate) sim: Simulation,
    pub(crate) merchant: usize,
    pub(crate) town: i32,
    pub(crate) good: i32,
    pub(crate) gap: Vec<i64>,
}

impl Road {
    fn new(personality: i32, swing: i64, rows: &[&str]) -> Self {
        Self::from_place(None, personality, swing, rows)
    }

    /// The market with the units is at `place`, or at any road to the town.
    pub(crate) fn from_place(
        place: Option<i32>,
        personality: i32,
        swing: i64,
        rows: &[&str],
    ) -> Self {
        let rows = [&FREE_ROADS, rows].concat();
        let mut s = groups::scene(&rows, 1_000, true);
        let turn = s.sim.turn();
        let ctx = s.sim.context_mut();
        withdraw_facility(&mut ctx.world, &mut ctx.events, turn, s.f);
        let detail = &mut ctx.services.get_mut::<LodState>().detail;
        detail.fill(SimDetail::Detailed as u8);
        let tolls = ctx.services.get_mut::<NodeTolls>();
        tolls.tariff.fill(0);
        tolls.specialty_surcharge.fill(0);
        let world = &mut ctx.world;
        world.get_mut::<FacilityTable>().level.fill(0);
        let agents = world.get_mut::<AgentTable>();
        agents.trait_id[s.a] = trait_of(personality, EXPEDITION);
        agents.group[s.a] = -1;
        let people = world.get_mut::<HouseholdState>();
        people.population.fill(1_000_000);
        let homes = Account::Households(Account::Households(s.node).node(world));
        transfer(
            world,
            Account::Genesis,
            homes,
            100_000_000,
            TransferKind::Seeding,
        );
        world.get_mut::<HouseholdCash>().home_grown.fill(0);
        let books = world.get_mut::<Discontent>();
        books.swing.fill(Fx::from_permille(swing).raw());
        let mut road = Self {
            sim: s.sim,
            merchant: s.a,
            town: s.node,
            good: s.good,
            gap: Vec::new(),
        };
        let (source, good) = road.trade(place);
        road.good = good;
        let agents = road.world().get_mut::<AgentTable>();
        (agents.home[s.a], agents.node[s.a]) = (source, source);
        road.price_goods(source);
        road.gap = coin_gap(&road.sim);
        road
    }

    pub(crate) fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    /// A market one road away from the town, and a necessity that both trade.
    fn trade(&self, place: Option<i32>) -> (i32, i32) {
        let services = &self.sim.context().services;
        let routes = services.get::<RouteTable>();
        let markets = self.sim.world().get::<MarketStore>();
        let trades = |node: i32, good: i32| markets.try_find_cell(node as usize, good).is_some();
        let goods = (0..).zip(&services.database.goods);
        let mut wanted = goods.filter(|(good, def)| {
            def.traits.is_necessity && !def.traits.is_luxury && trades(self.town, *good)
        });
        let ends = || routes.from.iter().zip(&routes.to);
        let fits = |from: i32| place.is_none_or(|place| place == from);
        let sources = || ends().filter(|(&from, &to)| to == self.town && fits(from));
        let trade = wanted.find_map(|(good, _)| {
            let mut from = sources().map(|(&from, _)| (from, good));
            from.find(|&(from, _)| trades(from, good))
        });
        trade.expect("a road to the town")
    }

    fn price_goods(&mut self, source: i32) {
        let (town, good) = (self.town, self.good);
        let markets = self.world().get_mut::<MarketStore>();
        for cell in 0..markets.cell_count() {
            if markets.cell_good[cell] == good {
                markets.price[cell] = 1;
            }
        }
        let at = |markets: &MarketStore, node: i32| markets.try_find_cell(node as usize, good);
        let (from, to) = (at(markets, source).unwrap(), at(markets, town).unwrap());
        (markets.price[from], markets.price[to]) = (PRICE, THERE);
        for lot in markets.quote_owned(from, Account::Genesis, i32::MAX) {
            markets.withdraw_owned(from, lot.owner, lot.units);
        }
        assert!(markets.consign_owned(from, Account::Households(source), UNITS as i32));
    }

    /// The households of the town order the fifty units.
    fn with_order(mut self) -> Self {
        let (turn, good, node) = (self.sim.turn(), self.good, self.town);
        let new = NewRequest {
            poster: Poster::Town(node),
            node,
            good,
            min_grade: fes_core::GoodId(good).grade(),
            quantity: UNITS,
            reward: REWARD,
            posted: turn - 1,
            deadline: turn + 12,
        };
        let homes = Account::Households(Account::Households(node).node(self.sim.world()));
        let ctx = self.sim.context_mut();
        let paid = [(homes, UNITS * REWARD)];
        open_entry(&mut ctx.world, &ctx.services, new, &paid).expect("a paid entry");
        self
    }

    pub(crate) fn go(&mut self) {
        let done = MerchantSystem::default().execute(self.sim.context_mut());
        done.expect("a week of the merchants");
        assert_eq!(coin_gap(&self.sim), self.gap, "coins stay");
    }

    /// The good is worth `price` in every market from now on. What `account` holds before the
    /// week in which the merchant sells its load.
    pub(crate) fn weeks_to_the_sale(&mut self, price: i32, account: Account) -> i64 {
        let good = self.good;
        for _ in 0..12 {
            let markets = self.world().get_mut::<MarketStore>();
            let cells = markets.cell_good.iter().zip(&mut markets.price);
            for (_, at) in cells.filter(|(of, _)| **of == good) {
                *at = price;
            }
            let before = account.spendable(self.sim.world()).expect("an account");
            self.sim.context_mut().clock_mut().turn += 1;
            self.go();
            if self.sim.world().get::<AgentTable>().load_cost[self.merchant] == 0 {
                return before;
            }
        }
        panic!("the merchant does not sell");
    }

    /// Whether the merchant leaves with the order; else it buys the free load.
    fn takes_the_order(mut self) -> bool {
        self.go();
        let world = self.sim.world();
        let lot = world.get::<RequestBoard>().lot_of(self.merchant as i32);
        let lot = lot.map(|lot| lot.units);
        if lot.is_none() {
            self.assert_left_with_the_load();
        }
        assert!(lot.is_none_or(|units| units == UNITS), "{lot:?}");
        lot.is_some()
    }

    fn assert_left_with_the_load(&self) {
        let (world, a) = (self.sim.world(), self.merchant);
        let agents = world.get::<AgentTable>();
        let load = (agents.destination[a], agents.load_cost[a]);
        assert_eq!(load, (self.town, UNITS * i64::from(PRICE)));
        let holder = fes_sim::agents::cargo::merchant_holder(a as i32);
        let aboard = world.get::<CargoTable>().quantity_of(holder, self.good);
        assert_eq!(i64::from(aboard), UNITS);
    }

    /// The premium for price cover, and what the bank guarantees.
    fn cover(mut self) -> (i64, i64) {
        self.go();
        self.assert_left_with_the_load();
        let world = self.sim.world();
        let banks = world.get::<PrivateBanks>();
        let own = Account::Merchant(self.merchant as i32);
        let premiums = world.journal.records().iter().filter(|r| {
            let bank = matches!(r.payee, Account::Group(g) if banks.nation_of(g) >= 0);
            r.kind == TransferKind::Premium && r.payer == own && bank
        });
        let premium = premiums.map(|r| r.amount).sum();
        let floor = world.get::<AgentTable>().hedge_floor[self.merchant];
        (premium, floor)
    }
}

#[test]
fn the_chance_follows_the_swing() {
    let chance = |swing, weeks| fall_chance(Fx::from_permille(swing), weeks, 2, 500);
    assert_eq!(chance(10, 3), Fx::from_permille(60), "as the fixed one was");
    assert_eq!(chance(40, 6), Fx::from_permille(480));
    assert_eq!(chance(50, 6), Fx::from_permille(500));
    assert_eq!(chance(0, 6), Fx::ZERO);
    let most = Fx::from_raw(i64::MAX >> 16);
    assert_eq!(fall_chance(most, 16, 1_000, 500), Fx::from_permille(500));
}

#[test]
fn a_market_without_a_last_price_counts_for_nothing() {
    let mean = |steps: &[(i32, i32, i32)]| {
        let mut swing = MeanSwing::default();
        for &(before, now, weeks) in steps {
            swing.add(before, now, weeks);
        }
        swing.mean().map(permille)
    };
    assert_eq!(mean(&[(100, 110, 1), (100, 80, 1)]), Some(150));
    assert_eq!(mean(&[(100, 110, 1), (0, 80, 1)]), Some(100));
    assert_eq!(mean(&[(100, 110, 1), (100, 80, 4)]), Some(75), "a week's");
    assert_eq!(mean(&[(0, 80, 1)]), None);
}

/// A thirteenth of the way from 130 permille to the week's 0; a good nobody trades keeps its swing.
#[test]
fn the_swing_follows_the_markets_of_the_nation() {
    let mut sim = crate::common::build_sample(&[]);
    let goods = sim.world().get::<PolicyState>().base_good_count;
    let world = &mut sim.context_mut().world;
    let start = Fx::from_permille(10).raw();
    assert!(world.get::<Discontent>().swing.iter().all(|&s| s == start));
    let markets = world.get_mut::<MarketStore>();
    markets.prev_price = markets.price.clone();
    let traded: std::collections::BTreeSet<_> = markets
        .cell_good
        .iter()
        .map(|good| *good as usize / QualityGrade::COUNT)
        .collect();
    let before = Fx::from_permille(130).raw();
    world.get_mut::<Discontent>().swing.fill(before);
    fes_sim::agents::price_swing::close_week(sim.context_mut());
    let swing = &sim.world().get::<Discontent>().swing;
    assert_eq!(swing.len() % goods, 0);
    let first = &swing[..goods];
    assert!(first.iter().any(|&s| s == before - before / 13));
    for (good, &s) in first.iter().enumerate() {
        assert!(s == before || traded.contains(&good), "good {good}");
    }
}

/// Of a load worth 16,000 a bank guarantees 14,400 for 128; one in two loads falls.
#[test]
fn a_wild_market_sells_cover_to_a_bold_merchant() {
    let cover = Road::new(AGGRESSIVE, WILD, &[]).cover();
    assert_eq!(cover, (128, 14_400));
}

#[test]
fn a_calm_one_sells_none() {
    assert_eq!(Road::new(AGGRESSIVE, 1, &[]).cover(), (0, 0));
}

/// A fall below 15,840 costs 160 and comes one time in two: 80, and three times that for the
/// cautious, who would sell at a loss.
#[test]
fn a_cautious_merchant_takes_the_order_a_bold_one_the_free_load() {
    let rows = [
        "merchants.hedge_floor_permille,990",
        "merchants.hedge_fee_permille,0",
    ];
    let takes = |personality, swing| {
        let road = Road::new(personality, swing, &rows);
        road.with_order().takes_the_order()
    };
    assert!(takes(CAUTIOUS, WILD), "760 against 850");
    assert!(!takes(AGGRESSIVE, WILD), "920 against 850");
    assert!(!takes(CAUTIOUS, 0), "prices stand still: 1,000 against 850");
}

#[test]
fn where_cover_is_sold_the_fee_is_the_risk() {
    let takes = |fee: i32, bank_coins: bool| {
        let fee = format!("merchants.hedge_fee_permille,{fee}");
        let rows = ["merchants.hedge_floor_permille,990", fee.as_str()];
        let mut road = Road::new(CAUTIOUS, WILD, &rows);
        if !bank_coins {
            let world = road.world();
            let banks = world.get::<PrivateBanks>().clone();
            let groups = world.get_mut::<GroupTable>();
            for bank in (0..groups.count()).filter(|&g| banks.nation_of(g as i32) >= 0) {
                groups.cash[bank] = 0;
            }
            road.gap = coin_gap(&road.sim);
        }
        road.with_order().takes_the_order()
    };
    assert!(!takes(5, true), "920 against 850");
    assert!(takes(10, true), "840 against 850");
    assert!(takes(5, false), "a bank without coins covers nothing");
}
