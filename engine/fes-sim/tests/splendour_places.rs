//! The rich of a place keep up with the next town (splendour design SR4; plan S-m).
use crate::common::land::node;
use crate::common::{build_sample, clear_market_cell, market_seller};
use crate::name_demand::{HOME, TOWN};
use crate::splendour_hosts::item;
use fes_core::QualityGrade::{self, Best, High, Low, Mid};
use fes_core::{Fx, GoodId};
use fes_data::defs::GoodTags;
use fes_sim::agents::splendour::{shows, Splendour, CALM};
use fes_sim::agents::HouseholdSpendingSystem;
use fes_sim::economy::pricing::demand::{cell_base, weekly, DemandParams, WeeklyWish};
use fes_sim::economy::pricing::fresh::FreshGroups;
use fes_sim::economy::pricing::luxury::luxury_weights;
use fes_sim::economy::pricing::luxury_share;
use fes_sim::economy::{
    CurrencyState, HouseholdCash, HouseholdState, MarketFlows, MarketStore, PricingSystem,
};
use fes_sim::stats::Account;
use fes_sim::testing::wishes::{wishes, Wishes};
use fes_sim::testing::{names, run_alone};
use fes_sim::world::NodeTable;
use fes_sim::{SimContext, Simulation};
use std::collections::BTreeSet;

const LOUD: i32 = 1_900;
const FASTEST: i32 = 2_000;

/// The sample world, every place of which has this pace.
fn racing(pace: i32) -> Simulation {
    let mut sim = build_sample(&[]);
    set_pace(&mut sim, pace);
    sim
}

/// `racing` with a hundred times the wishes, so that a small difference is more than a rounding.
fn crowded(pace: i32) -> Simulation {
    let mut sim = racing(pace);
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    markets.good_base_demand.iter_mut().for_each(|d| *d *= 100);
    sim
}

fn set_pace(sim: &mut Simulation, pace: i32) {
    let books = sim.context_mut().world.get_mut::<Splendour>();
    books.places.iter_mut().for_each(|row| row.pace = pace);
}

fn good_of(ctx: &SimContext, cell: usize) -> GoodId {
    GoodId(ctx.world.get::<MarketStore>().cell_good[cell])
}

/// The luxury part.
fn beyond_need(wish: WeeklyWish) -> i64 {
    wish.units - wish.met
}

/// The wish of a shelf by the rules of before the race, written out once more.
fn by_the_purse_alone(ctx: &SimContext, node: usize, cell: usize) -> WeeklyWish {
    let (world, db) = (&ctx.world, &ctx.services.database);
    let (markets, people) = (world.get::<MarketStore>(), world.get::<HouseholdState>());
    let (nodes, flows) = (
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<MarketFlows>(),
    );
    let (config, level) = (&db.config, usize::from(nodes.level[node]));
    let good = good_of(ctx, cell);
    let row = good.0 as usize;
    let category = markets.good_category[row] as usize;
    let of = |target| flows.multipliers[flows.multiplier_index(node, category, target)];
    let index = world.get::<CurrencyState>().price_index[nodes.continent[node] as usize];
    let mut value = Fx::from_raw(of(2)) * index;
    if markets.cell_specialty[cell] != 0 {
        value = value * config.specialty_price_multiplier;
    }
    let (base, anchor) = cell_base(
        markets.good_base_demand[row],
        markets.good_base_price[row],
        config.level_demand_weight[level].raw(),
        of(1),
        value.raw(),
    );
    let income = Fx::mul_int_clamped(people.population[node], people.income_per_head[node]);
    let wealth = world.get::<HouseholdCash>().luxury_wealth_mul(
        node,
        income,
        config.luxury_wealth_per_year.raw(),
        config.luxury_wealth_cap.raw(),
    );
    weekly(
        &DemandParams::from_config(config),
        base,
        markets.price[cell],
        anchor,
        luxury_share(config, db.good(good)).raw(),
        people.necessity_weight(node, level, config).raw(),
        (people.luxury_weight(node, level, config) * Fx::from_raw(wealth)).raw(),
    )
}

#[test]
fn an_even_pace_changes_no_wish() {
    let mut sim = crowded(CALM);
    let shelves = wishes(sim.context_mut());
    assert!(shelves.iter().any(|w| beyond_need(w.readers[0]) > 0));
    for Wishes {
        node,
        cell,
        readers,
    } in shelves
    {
        let before = by_the_purse_alone(sim.context(), node, cell);
        assert_eq!(readers, [before; 3], "cell {cell}");
    }
}

/// Every shelf of the sample world: its good, what it is asked for in peace and in the race.
fn in_peace_and_race() -> Vec<(GoodId, WeeklyWish, WeeklyWish)> {
    let [calm, loud] = [CALM, LOUD].map(|pace| {
        let mut sim = crowded(pace);
        wishes(sim.context_mut())
            .into_iter()
            .map(|w| (good_of(sim.context(), w.cell), w.readers[0]))
            .collect::<Vec<_>>()
    });
    let pairs = calm.into_iter().zip(loud);
    pairs.map(|(a, b)| (a.0, a.1, b.1)).collect()
}

#[test]
fn only_fine_goods_feel_the_race() {
    let sim = racing(CALM);
    let db = &sim.context().services.database;
    let (mut fine, mut plain, mut bricks) = (BTreeSet::new(), BTreeSet::new(), 0);
    for (good, calm, loud) in in_peace_and_race() {
        let (calm, loud) = (beyond_need(calm), beyond_need(loud));
        if !shows(db, good.0) {
            assert_eq!(calm, loud, "{good:?}");
            plain.insert(good.grade());
            bricks += i32::from(good.grade() >= High && calm > 0);
            continue;
        }
        let error = 10 * loud - 19 * calm;
        assert!(error.abs() <= 30 + calm / 50, "{calm} {loud}");
        if calm >= 100 {
            fine.insert(good.grade());
        }
    }
    assert_eq!(fine, BTreeSet::from([High, Best]));
    assert!(plain.is_superset(&BTreeSet::from([Low, Mid])));
    let capital = |good: i32| db.good(GoodId(good)).tags.has(GoodTags::CAPITAL);
    assert!(capital(item(&sim, "brick", High)));
    assert!(bricks > 0, "fine bricks are asked for as before");
}

#[test]
fn the_necessity_part_stays() {
    for (good, calm, loud) in in_peace_and_race() {
        assert_eq!((calm.met, calm.wanted), (loud.met, loud.wanted), "{good:?}");
    }
}

#[test]
fn the_race_comes_on_top_of_the_wealth_effect() {
    let mut sim = racing(CALM);
    let town = node(&sim, TOWN) as usize;
    let purses = sim.context_mut().world.get_mut::<HouseholdCash>();
    purses.quintile_cash.fill(1 << 40);
    let (cash, people) = (
        sim.world().get::<HouseholdCash>(),
        sim.world().get::<HouseholdState>(),
    );
    let services = &sim.context().services;
    let config = &services.database.config;
    let level = usize::from(services.get::<NodeTable>().level[town]);
    let of = |pace| luxury_weights(cash, people, town, level, pace, config);
    let plain = people.luxury_weight(town, level, config).raw();
    assert_eq!((of(LOUD).ordinary, of(CALM).fine), (4 * plain, 4 * plain));
    // The pace is a Q16 number of its own.
    let error = 10 * of(LOUD).fine - 76 * plain;
    assert!(error.abs() <= 1 + plain / 1_000, "{error} of {plain}");
}

/// A town with a shelf full of bread, all need, and one full of the best ale, all luxury.
struct Market {
    sim: Simulation,
    town: usize,
    goods: [i32; 2],
    prices: Vec<i32>,
}

impl Market {
    fn new(pace: i32) -> Self {
        let mut sim = racing(pace);
        let town = node(&sim, TOWN) as usize;
        let goods = [item(&sim, "bread", Mid), item(&sim, "ale", Best)];
        let dealer = market_seller(&mut sim, town);
        let world = &mut sim.context_mut().world;
        let markets = world.get_mut::<MarketStore>();
        (0..markets.cell_count()).for_each(|cell| clear_market_cell(markets, cell));
        for good in goods {
            let markets = world.get_mut::<MarketStore>();
            markets.good_base_demand[good as usize] = 4_000;
            let cell = markets.try_find_cell(town, good).expect("a shelf");
            names::shelve(world, cell, dealer, (1_000_000, None), 1);
        }
        let prices = world.get::<MarketStore>().price.clone();
        Self {
            sim,
            town,
            goods,
            prices,
        }
    }

    /// A week in which every fifth of the town holds as much; what it buys of each good, in units
    /// and coins.
    fn week(&mut self, coins: i64) -> [(i64, i64); 2] {
        let homes = Account::Households(self.town as i32);
        let purse = homes.node(self.sim.world()) as usize;
        let world = &mut self.sim.context_mut().world;
        world
            .get_mut::<MarketStore>()
            .price
            .clone_from(&self.prices);
        let cash = world.get_mut::<HouseholdCash>();
        cash.cash[purse] = coins;
        cash.quintile_cash[5 * purse..][..5].fill(coins / 5);
        cash.spent_settled[purse] = cash.spent_year[purse] + cash.spent[purse];
        let old = world.journal.goods().len();
        run_alone(&mut PricingSystem::default(), self.sim.context_mut()).unwrap();
        run_alone(&mut HouseholdSpendingSystem, self.sim.context_mut()).unwrap();
        let sales = &self.sim.world().journal.goods()[old..];
        self.goods.map(|good| {
            let own = sales.iter().filter(|s| (s.buyer, s.good) == (homes, good));
            own.fold((0, 0), |sum, sale| (sum.0 + sale.qty, sum.1 + sale.value))
        })
    }
}

/// The budget of a week reads what the wishes of the week before would have cost.
#[test]
fn nobody_spends_what_is_not_left() {
    let weeks = racing(CALM)
        .context()
        .services
        .database
        .config
        .household_budget_weeks;
    let mut markets = [CALM, FASTEST].map(Market::new);
    let mut baskets = |coins: i64| {
        markets.each_mut().map(|market| {
            market.week(coins);
            let cash = market.sim.world().get::<HouseholdCash>();
            let need = cash.desired_necessity[market.town];
            let wished = cash.desired[market.town] - need;
            let spare = 5 * (coins / 5 / i64::from(weeks) - need / 5).max(0);
            (market.week(coins), wished, spare)
        })
    };
    for coins in [1_000_000, 10_000_000, 100_000_000] {
        let [(calm, _, _), (loud, wished, spare)] = baskets(coins);
        assert_eq!(calm[0], loud[0], "bread comes first");
        assert!(calm[0].0 > 0 && wished > spare, "{wished} {spare}");
        // A share of a wish is rounded to a unit.
        let price = loud[1].1.checked_div(loud[1].0).unwrap_or(0);
        assert!(loud[1].1 <= spare + price, "{loud:?} {spare}");
    }
    let [(calm, ..), (loud, wished, spare)] = baskets(1 << 32);
    assert!(wished < spare, "nothing holds these back");
    assert_eq!((loud[0], loud[1].0), (calm[0], 2 * calm[1].0));
}

#[test]
fn the_three_readers_agree() {
    let mut sim = racing(CALM);
    let places = [TOWN, HOME, "bor_n1_r1_c1"].map(|place| node(&sim, place) as usize);
    let books = sim.context_mut().world.get_mut::<Splendour>();
    for (place, pace) in places.into_iter().zip([CALM, LOUD, FASTEST]) {
        books.places[place].pace = pace;
    }
    let shelves = wishes(sim.context_mut());
    let ctx = sim.context();
    for place in places {
        let mut asked = 0;
        for shelf in shelves.iter().filter(|w| w.node == place) {
            let [pricing, forecast, bid] = shelf.readers;
            assert_eq!([forecast, bid], [pricing; 2], "{shelf:?}");
            if shows(&ctx.services.database, good_of(ctx, shelf.cell).0) {
                asked += beyond_need(pricing);
            }
        }
        assert!(asked > 0, "fine goods are asked for in {place}");
    }
}

/// Fresh and preserved food share one need, settled once for every reader.
#[test]
fn fine_food_feels_it_and_plain_food_does_not() {
    let luxuries = |pace| {
        let mut sim = racing(pace);
        run_alone(&mut PricingSystem::default(), sim.context_mut()).unwrap();
        let ctx = sim.context();
        let groups = ctx.world.get::<FreshGroups>();
        let cells = 0..ctx.world.get::<MarketStore>().cell_count();
        let mut sums = std::collections::BTreeMap::<QualityGrade, (i64, i64)>::new();
        for (cell, part) in cells.filter_map(|cell| Some((cell, groups.portion(cell)?))) {
            let sum = sums.entry(good_of(ctx, cell).grade()).or_default();
            *sum = (sum.0 + part.necessity, sum.1 + part.luxury);
        }
        sums
    };
    let (calm, loud) = (luxuries(CALM), luxuries(LOUD));
    for grade in [Low, Mid] {
        assert_eq!(calm[&grade], loud[&grade], "{grade:?}");
    }
    for grade in [High, Best] {
        assert_eq!(calm[&grade].0, loud[&grade].0);
        assert!(loud[&grade].1 > calm[&grade].1, "{grade:?}");
    }
}
