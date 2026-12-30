//! Households order what their market lacks with their own coins (regional guilds design 8.3, RB3
//! and RB4): which goods, how many orders a place has, who pays and who gets coins back.
use crate::common::{self, build_sample};
use crate::requests_post::posting_sample;

use fes_core::{GoodId, QualityGrade, WorldLevel};
use fes_data::defs::GoodTags;
use fes_save::{read_save, write_save};
use fes_sim::agents::nobles::{fief_purse, NobleState};
use fes_sim::agents::requests::least::open_entry;
use fes_sim::agents::requests::purse::{order_coins, split_back};
use fes_sim::agents::requests::settle::{deliver_to_poster, sweep};
use fes_sim::agents::requests::{NewRequest, Poster, Request, RequestBoard, RequestSystem};
use fes_sim::economy::{HouseholdCash, HouseholdState, MarketStore};
use fes_sim::stats::{transfer, Account, Record, TransferKind};
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, System};
use std::collections::{BTreeMap, BTreeSet};

const PLENTY: i32 = 1_000_000;
const RICH: i64 = 1_000_000_000_000;
/// Short for one week is enough, and the reward moves only with the prices around.
const AT_ONCE: [&str; 3] = [
    "request.town_short_weeks,1",
    "request.weekly_rise_permille,0",
    "facility.dividend_permille,0",
];

/// A large city in a world that sells plenty of everything, where nobody has a coin.
pub(crate) struct Place {
    pub sim: Simulation,
    pub node: i32,
}

impl Place {
    pub(crate) fn new(rows: &[&str]) -> Self {
        Self::of(posting_sample(&[&AT_ONCE, rows].concat()))
    }

    fn of(sim: Simulation) -> Self {
        let nodes = sim.context().services.get::<NodeTable>();
        let mut cities = 0..nodes.count() as i32;
        let node = cities.find(|&n| nodes.level_of(n) == WorldLevel::City);
        let mut place = Self {
            sim,
            node: node.expect("a city"),
        };
        let markets = place.sim.world().get::<MarketStore>();
        for cell in 0..markets.cell_count() {
            common::set_market_offer(&mut place.sim, cell, PLENTY);
        }
        let world = &mut place.sim.context_mut().world;
        world.get_mut::<NobleState>().cash.fill(0);
        world.get_mut::<HouseholdState>().population[place.node as usize] *= 100;
        let homes = world.get_mut::<HouseholdCash>();
        homes.home_grown.fill(0);
        homes.cash.fill(0);
        homes.desired.fill(0);
        place
    }

    fn cells(&self) -> std::ops::Range<usize> {
        let markets = self.sim.world().get::<MarketStore>();
        let n = self.node as usize;
        let start = markets.market_cell_start[n] as usize;
        start..start + markets.market_cell_count[n] as usize
    }

    fn cell(&self, good: i32) -> usize {
        let markets = self.sim.world().get::<MarketStore>();
        let cell = markets.try_find_cell(self.node as usize, good);
        cell.expect("the market carries the good")
    }

    /// Leaves `units` of the good on offer.
    fn offers(&mut self, good: i32, units: i64) {
        let cell = self.cell(good);
        common::set_market_offer(&mut self.sim, cell, units as i32);
    }

    pub(crate) fn lacks(&mut self, goods: &[i32]) {
        goods.iter().for_each(|&good| self.offers(good, 0));
    }

    pub(crate) fn price(&mut self, good: i32, coins: i32) {
        let markets = self.sim.context_mut().world.get_mut::<MarketStore>();
        for node in 0..markets.market_count() {
            if let Some(cell) = markets.try_find_cell(node, good) {
                markets.price[cell] = coins;
            }
        }
    }

    pub(crate) fn purse(&mut self, cash: i64, desired: i64) {
        let n = self.node as usize;
        let homes = self.sim.context_mut().world.get_mut::<HouseholdCash>();
        (homes.cash[n], homes.desired[n]) = (cash, desired);
    }

    pub(crate) fn cash(&self) -> i64 {
        self.sim.world().get::<HouseholdCash>().cash[self.node as usize]
    }

    /// The house of the place holds these coins; its node.
    pub(crate) fn lord(&mut self, coins: i64) -> i32 {
        let nobles = self.sim.context_mut().world.get_mut::<NobleState>();
        let own = nobles.city_holder[self.node as usize];
        let house = if own >= 0 { own } else { self.node };
        nobles.cash[house as usize] = coins;
        assert_eq!(fief_purse(nobles, self.node), Some(house));
        house
    }

    pub(crate) fn week(&mut self) {
        let ctx = self.sim.context_mut();
        RequestSystem::default().execute(ctx).expect("requests");
    }

    pub(crate) fn orders(&self) -> Vec<Request> {
        let board = self.sim.world().get::<RequestBoard>().requests().iter();
        let own = |q: &&Request| q.poster == Poster::Town(self.node) && q.is_live();
        board.filter(own).copied().collect()
    }

    fn ordered(&self) -> Vec<i32> {
        self.orders().iter().map(|q| q.good).collect()
    }

    /// An entry of 100 units at 20: the households pay 1,500 and the house of the place 500.
    fn paid_by_both(&mut self, good: i32) -> (usize, i32) {
        self.entry(good, (100, 20), [1_500, 500])
    }

    /// An entry of `quantity` units at `reward` that takes all the coins of the households and of
    /// the house of the place.
    fn entry(
        &mut self,
        good: i32,
        (quantity, reward): (i64, i64),
        [homes, lord]: [i64; 2],
    ) -> (usize, i32) {
        self.purse(homes, 0);
        let house = self.lord(lord);
        let turn = self.sim.context().turn();
        let new = NewRequest {
            poster: Poster::Town(self.node),
            node: self.node,
            good,
            min_grade: GoodId(good).grade(),
            quantity,
            reward,
            posted: turn,
            deadline: turn + 8,
        };
        let paid = [
            (Account::Households(self.node), homes),
            (Account::Noble(house), lord),
        ];
        let ctx = self.sim.context_mut();
        let r = open_entry(&mut ctx.world, &ctx.services, new, &paid);
        (r.expect("a paid entry"), house)
    }

    pub(crate) fn run_out(&mut self) {
        let ctx = self.sim.context_mut();
        let turn = ctx.turn() + 8;
        sweep(&mut ctx.world, &mut ctx.events, turn);
    }

    pub(crate) fn house_cash(&self, house: i32) -> i64 {
        self.sim.world().get::<NobleState>().cash[house as usize]
    }
}

/// What the households of the city would order when it had nothing at all: the week's wish by
/// good, necessities and the other goods apart.
pub(crate) struct Wants {
    pub bread: BTreeMap<i32, i64>,
    cloth: BTreeMap<i32, i64>,
    treasure: Vec<i32>,
}

impl Wants {
    pub(crate) fn of_city() -> Self {
        let mut place = Place::new(&["order.max_open,100"]);
        for cell in place.cells() {
            common::set_market_offer(&mut place.sim, cell, 0);
        }
        place.purse(RICH, 0);
        place.week();
        let db = &place.sim.context().services.database;
        let is_bread = |q: &Request| {
            let traits = &db.goods[q.good as usize].traits;
            !traits.is_luxury && !traits.is_semi
        };
        let (kept, orders): (Vec<_>, Vec<_>) = place.orders().into_iter().partition(|q| {
            let tags = db.goods[q.good as usize].tags;
            tags.has(GoodTags::TREASURE)
        });
        let big = orders.iter().filter(|q| q.open >= 40);
        let (bread, cloth): (Vec<_>, Vec<_>) = big.partition(|q| is_bread(q));
        let wish = |orders: Vec<&Request>| orders.iter().map(|q| (q.good, q.open / 4)).collect();
        Self {
            bread: wish(bread),
            cloth: wish(cloth),
            treasure: kept.iter().map(|q| q.good).collect(),
        }
    }

    pub(crate) fn bread(&self) -> i32 {
        *self.bread.keys().next().expect("a necessity is wanted")
    }

    fn treasure(&self) -> i32 {
        *self.treasure.first().expect("treasure is wanted")
    }

    pub(crate) fn cloths<const N: usize>(&self) -> [i32; N] {
        let mut goods = self.cloth.keys().copied();
        std::array::from_fn(|_| goods.next().expect("another good is wanted"))
    }
}

#[test]
fn what_households_lay_into_orders() {
    assert_eq!(order_coins(3_000, 1_000, 500), 1_000);
    assert_eq!(order_coins(1_000, 1_000, 500), 0);
    assert_eq!(order_coins(500, 1_000, 500), 0);
    assert_eq!(order_coins(1_001, 1_000, 500), 0);
}

#[test]
fn the_households_get_the_coin_that_does_not_divide() {
    assert_eq!(split_back(800, [1_500, 0, 500]), [600, 0, 200]);
    assert_eq!(split_back(7, [1, 0, 1]), [4, 0, 3]);
    assert_eq!(split_back(7, [2, 0, 0]), [7, 0, 0]);
    assert_eq!(split_back(7, [0, 0, 2]), [0, 0, 7]);
    assert_eq!(split_back(5, [0, 0, 0]), [0, 0, 5]);
    // Nobody gets more than the part it has left.
    assert_eq!(split_back(1, [0, 1, 1]), [0, 1, 0]);
    assert_eq!(split_back(2, [1, 1, 1]), [1, 1, 0]);
}

#[test]
fn a_hungry_town_without_a_rich_lord_orders_bread() {
    let bread = Wants::of_city().bread();
    let mut place = Place::new(&[]);
    place.price(bread, 100);
    place.purse(3_000, 1_000);
    place.lacks(&[bread]);
    place.week();
    let [q] = place.orders()[..] else {
        panic!("one order: {:?}", place.orders());
    };
    assert_eq!((q.good, q.payer), (bread, -1));
    assert!(q.escrow > 0 && q.escrow <= 1_000, "{q:?}");
    assert_eq!((q.purse_part, q.escrow), (q.escrow, q.reward * q.open));
    assert_eq!(place.cash(), 3_000 - q.escrow);
}

#[test]
fn the_lord_adds_what_is_missing_for_bread_only() {
    let wants = Wants::of_city();
    let (bread, [cloth]) = (wants.bread(), wants.cloths());
    let mut place = Place::new(&[]);
    let house = place.lord(RICH);
    place.purse(3_000, 1_000);
    place.lacks(&[bread]);
    place.week();
    let [q] = place.orders()[..] else {
        panic!("one order: {:?}", place.orders());
    };
    assert_eq!((q.open, q.payer), (4 * wants.bread[&bread], house));
    assert_eq!(q.purse_part, 1_000, "the households first");
    assert_eq!(place.house_cash(house), RICH - (q.escrow - 1_000));

    place.price(cloth, 100);
    place.purse(3_000, 1_000);
    place.lacks(&[cloth]);
    place.week();
    let orders = place.orders();
    let q = orders.iter().find(|q| q.good == cloth).expect("cloth too");
    assert_eq!((q.escrow, q.payer), (1_000, -1), "no coin of the lord");
    assert_eq!(q.purse_part, q.escrow);
}

#[test]
fn cloth_is_ordered_too() {
    let wants = Wants::of_city();
    let db = build_sample(&[]).context().services.database.clone();
    let luxury = |good: &&i32| db.goods[**good as usize].traits.is_luxury;
    let of_kind = |rich: bool| wants.cloth.keys().find(|good| luxury(good) == rich);
    for good in [of_kind(false), of_kind(true)] {
        let good = *good.expect("both kinds are wanted");
        let mut place = Place::new(&[]);
        place.purse(RICH, 0);
        place.lacks(&[good]);
        place.week();
        assert_eq!(place.ordered(), [good]);
        assert_eq!(place.orders()[0].open, 4 * wants.cloth[&good]);
    }
}

/// Units a rich city orders of the good when so many are on offer.
fn ordered_beside(good: i32, offer: i64) -> i64 {
    let mut place = Place::new(&[]);
    place.purse(RICH, 0);
    place.offers(good, offer);
    place.week();
    place.orders()[0].open
}

/// What is laid by never fills the shelf, so four weeks of it would come every week.
#[test]
fn a_place_orders_a_week_of_treasure_and_four_of_anything_else() {
    let wants = Wants::of_city();
    let [cloth] = wants.cloths();
    for (good, weeks) in [(wants.treasure(), 1), (cloth, 4)] {
        let less = ordered_beside(good, 0) - ordered_beside(good, 2);
        assert_eq!(less, 2 * weeks, "{good}");
    }
}

#[test]
fn an_unmet_wish_for_treasure_does_not_pile_up() {
    let good = Wants::of_city().treasure();
    let mut place = Place::new(&[]);
    place.purse(RICH, 0);
    place.lacks(&[good]);
    place.week();
    let wish = place.orders()[0].open;
    for brought in [0, 0, wish / 2, 0, wish, 0] {
        let board = place.sim.world().get::<RequestBoard>();
        let own = |q: &Request| q.poster == Poster::Town(place.node) && q.is_live();
        let r = board.requests().iter().position(own).expect("an order");
        let world = &mut place.sim.context_mut().world;
        let done = deliver_to_poster(world, r, brought);
        assert_eq!(done.units, brought);
        place.purse(RICH, 0);
        place.week();
        let open = place.orders().iter().map(|q| q.open).sum::<i64>();
        assert_eq!(open, wish, "{brought} units are asked for again");
    }
}

/// [Lead 12-30]: a grade nobody makes would wait for a better one of a guild member alone.
#[test]
fn an_order_asks_for_the_lowest_grade_a_recipe_makes() {
    let wants = Wants::of_city();
    let place = Place::new(&[]);
    let markets = place.sim.world().get::<MarketStore>();
    let recipes = &place.sim.context().services.database.recipes;
    let made: BTreeSet<i32> = recipes
        .iter()
        .flat_map(|recipe| recipe.outputs.iter().map(|line| line.good.0))
        .collect();
    let mut grades = BTreeSet::new();
    for &good in wants.bread.keys().chain(wants.cloth.keys()) {
        assert!(made.contains(&good), "somebody makes {good}");
        let cheaper = QualityGrade::ALL
            .iter()
            .map(|&grade| GoodId::from(GoodId(good).base_index(), grade))
            .filter(|&other| other < GoodId(good));
        for other in cheaper {
            let carried = markets.try_find_cell(place.node as usize, other.0);
            assert!(carried.is_none() || !made.contains(&other.0), "{other:?}");
        }
        grades.insert(GoodId(good).grade());
    }
    assert_eq!(grades, [QualityGrade::Low, QualityGrade::Mid].into());
}

#[test]
fn a_dearer_grade_beside_a_cheaper_one_is_not_ordered() {
    let wants = Wants::of_city();
    let place = Place::new(&[]);
    let markets = place.sim.world().get::<MarketStore>();
    let kept = |good: i32| (0..markets.good_weight.len() as i32).contains(&good);
    let at_place = |good: i32| markets.try_find_cell(place.node as usize, good).is_some();
    let both = wants.bread.keys().chain(wants.cloth.keys());
    let above = both.filter(|&&good| kept(good + 1) && at_place(good + 1));
    let dearer: Vec<i32> = above
        .map(|good| good + 1)
        .filter(|&good| GoodId(good).grade() != QualityGrade::Low)
        .collect();
    assert!(!dearer.is_empty(), "a good in two grades");
    let mut place = Place::new(&["order.max_open,100"]);
    place.purse(RICH, 0);
    place.lacks(&dearer);
    place.week();
    assert!(place.ordered().is_empty());
}

#[test]
fn the_fourth_order_is_kept_for_a_necessity() {
    let wants = Wants::of_city();
    let (bread, cloths) = (wants.bread(), wants.cloths::<4>());
    let mut place = Place::new(&[]);
    place.purse(RICH, 0);
    place.lacks(&cloths);
    place.week();
    assert_eq!(place.ordered().len(), 3, "a fourth other good stays out");
    place.lacks(&[bread]);
    place.week();
    let goods = place.ordered();
    assert_eq!((goods.len(), goods[3]), (4, bread));
    place.lacks(&wants.bread.keys().copied().collect::<Vec<_>>());
    place.week();
    assert_eq!(place.ordered(), goods, "four orders are the most");
}

#[test]
fn a_top_up_needs_no_slot() {
    let wants = Wants::of_city();
    let [cloth] = wants.cloths();
    let mut place = Place::new(&["order.max_open,2"]);
    place.purse(RICH, 0);
    let wish = wants.cloth[&cloth];
    place.offers(cloth, wish / 2);
    place.week();
    let before = place.orders()[0].open;
    assert_eq!(place.ordered(), [cloth]);
    place.lacks(&[cloth]);
    place.week();
    assert_eq!(place.ordered(), [cloth]);
    assert!(place.orders()[0].open > before);
}

#[test]
fn necessities_first_then_the_larger_gap() {
    let wants = Wants::of_city();
    let (bread, [small, whole, also_whole, large]) = (wants.bread(), wants.cloths());
    let mut place = Place::new(&[]);
    place.purse(RICH, 0);
    place.offers(bread, wants.bread[&bread] * 6 / 10);
    place.offers(small, wants.cloth[&small] * 6 / 10);
    place.offers(large, wants.cloth[&large] * 3 / 10);
    place.lacks(&[whole, also_whole]);
    place.week();
    assert_eq!(place.ordered(), [bread, whole, also_whole, large]);
}

#[test]
fn who_cannot_pay_one_unit_orders_nothing() {
    let bread = Wants::of_city().bread();
    let mut place = Place::new(&[]);
    place.price(bread, 1_500);
    place.lacks(&[bread]);
    place.purse(1_000 + 2 * 1_649, 1_000);
    place.week();
    assert_eq!(place.orders(), []);
    place.purse(1_000 + 2 * 1_650, 1_000);
    place.week();
    let orders = place.orders();
    assert_eq!((orders[0].open, orders[0].escrow), (1, 1_650));
}

#[test]
fn a_rise_and_a_new_order_share_the_weeks_coins() {
    let [cloth, other] = Wants::of_city().cloths();
    let mut place = Place::new(&[]);
    place.price(cloth, 1_000);
    place.price(other, 100);
    place.purse(100_000, 0);
    place.lacks(&[cloth]);
    place.week();
    let first = place.orders()[0];
    assert!(first.escrow > 0 && first.escrow <= 50_000);

    place.price(cloth, 1_100);
    place.purse(20_000, 0);
    place.lacks(&[other]);
    place.week();
    let orders = place.orders();
    assert_eq!(place.ordered(), [cloth, other]);
    assert!(orders[0].reward > first.reward);
    assert!(orders.iter().all(|q| q.purse_part == q.escrow));
    let laid = orders.iter().map(|q| q.escrow).sum::<i64>() - first.escrow;
    assert_eq!(place.cash(), 20_000 - laid);
    assert!(laid <= 10_000, "half of the coins for both: {laid}");
}

#[test]
fn both_payers_get_their_part_back() {
    let bread = Wants::of_city().bread();
    let mut place = Place::new(&[]);
    let (r, house) = place.paid_by_both(bread);
    let paid = deliver_to_poster(&mut place.sim.context_mut().world, r, 40);
    assert_eq!((paid.units, paid.coins), (40, 800));
    let q = place.orders()[0];
    assert_eq!((q.escrow, q.purse_part), (1_200, 900));
    place.run_out();
    assert_eq!((place.cash(), place.house_cash(house)), (900, 300));
}

#[test]
fn units_given_up_pay_both_back() {
    let bread = Wants::of_city().bread();
    let mut place = Place::new(&[]);
    let (_, house) = place.paid_by_both(bread);
    // 2,000 coins buy no unit at a reward of 2,200.
    place.price(bread, 2_000);
    place.week();
    assert_eq!(place.orders(), []);
    assert_eq!((place.cash(), place.house_cash(house)), (1_500, 500));
}

#[test]
fn the_lord_gets_no_coin_the_households_add() {
    let wants = Wants::of_city();
    let (bread, [cloth]) = (wants.bread(), wants.cloths());
    let mut place = Place::of(posting_sample(&[
        AT_ONCE[0],
        AT_ONCE[2],
        "request.weekly_rise_permille,50",
        "request.town_cap_permille,100000",
    ]));
    let (r, house) = place.entry(bread, (10, 1_000), [0, 10_000]);
    // The least reward of 1,650 leaves 6 units and 100 coins over, the rise to 1,750 costs 600.
    place.price(bread, 1_500);
    place.price(cloth, 150);
    place.lacks(&[cloth]);
    place.purse(2_000, 0);
    place.week();
    let orders = place.orders();
    let q = place.sim.world().get::<RequestBoard>().requests()[r];
    assert_eq!((q.open, q.reward, q.escrow), (6, 1_750, 10_500));
    assert_eq!((q.purse_part, place.house_cash(house)), (500, 0));
    // Half of the purse goes into orders: 500 are left for two units at 250.
    let other = orders.iter().find(|q| q.good == cloth).expect("cloth too");
    assert_eq!((other.open, other.escrow), (2, 500));
    assert_eq!(place.cash(), 1_000);
}

#[test]
fn the_house_lost_its_place_and_nothing_is_lost() {
    let bread = Wants::of_city().bread();
    let mut place = Place::new(&[]);
    let money = |place: &Place| common::continent_money(&place.sim, 0);
    let (_, house) = place.paid_by_both(bread);
    let opening = money(&place);
    let node = place.node;
    let nobles = place.sim.context_mut().world.get_mut::<NobleState>();
    let other = (0..nobles.cash.len() as i32).find(|&n| n != house && n != node);
    nobles.city_holder[node as usize] = other.expect("another house");
    place.run_out();
    assert_eq!((place.cash(), place.house_cash(house)), (1_500, 500));
    assert_eq!(money(&place), opening);
}

#[test]
fn coins_on_order_are_spent_and_not_lost_income() {
    let [cloth] = Wants::of_city().cloths();
    let mut place = Place::new(&[]);
    place.purse(0, 0);
    let (world, node) = (&mut place.sim.context_mut().world, place.node);
    let homes = Account::Households(node);
    transfer(
        world,
        Account::Genesis,
        homes,
        100_000,
        TransferKind::Seeding,
    );
    let income = |place: &Place| {
        let homes = place.sim.world().get::<HouseholdCash>();
        homes.year_income(place.node as usize)
    };
    let opening = income(&place);
    place.lacks(&[cloth]);
    place.week();
    assert!(place.cash() < 100_000);
    assert_eq!(income(&place), opening);
    place.run_out();
    assert_eq!((place.cash(), income(&place)), (100_000, opening));
}

#[test]
fn villages_that_share_a_purse_order_once() {
    let rows = [&AT_ONCE[..], &["core.absorb,1"]].concat();
    let mut sim = posting_sample(&rows);
    let cells = sim.world().get::<MarketStore>().cell_count();
    for cell in 0..cells {
        common::clear_market_cell(sim.context_mut().world.get_mut::<MarketStore>(), cell);
    }
    let world = &mut sim.context_mut().world;
    world.get_mut::<NobleState>().cash.fill(0);
    let homes = world.get_mut::<HouseholdCash>();
    homes.home_grown.fill(0);
    homes.desired.fill(0);
    homes.cash.fill(10_000_000);
    RequestSystem::default()
        .execute(sim.context_mut())
        .expect("requests");
    let purse_of = |node: i32| Account::Households(node).node(sim.world());
    let board = sim.world().get::<RequestBoard>().requests().iter();
    let mut laid = BTreeMap::<i32, i64>::new();
    for q in board.filter(|q| matches!(q.poster, Poster::Town(_))) {
        assert_eq!(purse_of(q.node), q.node, "the core town orders");
        *laid.entry(q.node).or_default() += q.purse_part;
    }
    assert!(!laid.is_empty());
    let homes = sim.world().get::<HouseholdCash>();
    for (node, coins) in laid {
        assert!(coins > 0 && coins <= 5_000_000);
        assert_eq!(homes.cash[node as usize], 10_000_000 - coins);
    }
    let nodes = sim.context().services.get::<NodeTable>().count() as i32;
    assert!((0..nodes).any(|n| purse_of(n) != n), "a shared purse");
}

#[test]
fn the_order_is_paid_before_deposits_and_fund_units() {
    let mut sim = build_sample(&AT_ONCE);
    let homes = sim.context_mut().world.get_mut::<HouseholdCash>();
    homes.cash.fill(1_000_000_000);
    let mut seen = 0;
    for _ in 0..6 {
        sim.step().expect("a week");
        let records = common::fiscal::turn_records(&sim);
        let of = |payer: Account, into: fn(&Account) -> bool| {
            let paid = |r: &Record| r.payer == payer && into(&r.payee);
            records.iter().position(paid)
        };
        let saves = |to: &Account| matches!(to, Account::BankTerm(_) | Account::BankFund(_));
        let orders = |to: &Account| matches!(to, Account::RequestEscrow(_));
        for node in 0..sim.world().get::<HouseholdCash>().cash.len() as i32 {
            let homes = Account::Households(node);
            if let (Some(order), Some(saved)) = (of(homes, orders), of(homes, saves)) {
                assert!(order < saved, "households of {node}");
                seen += 1;
            }
        }
    }
    assert!(seen > 0, "a week with an order and savings");
}

#[test]
fn an_order_of_two_payers_is_saved() {
    let sim = build_sample(&AT_ONCE);
    let mut place = Place::of(sim);
    place.paid_by_both(Wants::of_city().bread());
    let q = place.orders()[0];
    assert_eq!((q.purse_part, q.escrow), (1_500, 2_000));
    common::assert_saved_and_loaded(&place.sim);
}

#[test]
fn a_save_whose_entry_names_no_house_is_refused() {
    let mut place = Place::of(build_sample(&AT_ONCE));
    let (_, house) = place.paid_by_both(Wants::of_city().bread());
    let services = &place.sim.context().services;
    let (header, sections) = read_save(&place.sim.save()).expect("a save");
    let loads = |other: i32| {
        let mut sections = sections.clone();
        let mut board = sections.iter_mut().filter(|s| s.key == "agents.requests");
        let data = &mut board.next().expect("the board").bytes;
        assert_eq!(data[62..66], house.to_le_bytes());
        data[62..66].copy_from_slice(&other.to_le_bytes());
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, &write_save(&header, &sections)).map(|_| ())
    };
    let nodes = services.get::<NodeTable>().count() as i32;
    assert!(loads(nodes - 1).is_ok());
    for other in [nodes, -2] {
        let error = loads(other).expect_err("refused").to_string();
        assert!(error.contains("invalid payer of a request"), "{error}");
    }
}
