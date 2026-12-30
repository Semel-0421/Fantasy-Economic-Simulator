//! Houses and the king spend more when a rival is close (splendour design SR4, SB1, SB2, SB5).
use crate::common::fiscal::{set_short, systems_of};
use crate::common::land::{node, LandMap, VILLAGE};
use crate::common::metals::set_turn;
use crate::common::splendour::QUARTER_END;
use crate::common::{
    assert_conserved, assert_saved_and_loaded, build_sample, coin_gap, market_seller,
    set_market_offer,
};
use crate::houses_consume::{House, NECESSITY, SEMI};
use crate::lord_works::{Manor, EXTRACTOR, IMPROVER, KEEP, WAY};
use fes_core::QualityGrade::{Best, High};
use fes_core::WorldLevel::{self, City};
use fes_core::{Fx, GoodId};
use fes_sim::agents::credit::BondOffers;
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::local_rule::{keep, LocalRule};
use fes_sim::agents::nobles::NobleSystem;
use fes_sim::agents::sites::open_site;
use fes_sim::agents::splendour::houses::extra;
use fes_sim::agents::splendour::{Host, Splendour, CALM};
use fes_sim::agents::NobleState;
use fes_sim::economy::house_demand::{buy_for_table, Table};
use fes_sim::economy::treasure::{Treasure, TreasureSystem};
use fes_sim::economy::{HouseholdCash, HouseholdState, MarketStore, PricingSystem};
use fes_sim::pipeline::System;
use fes_sim::stats::{Account, TransferKind};
use fes_sim::testing::run_alone;
use fes_sim::world::{NodeBanks, NodeTable, WorkHolder};
use fes_sim::Simulation;

/// Nine tenths more than the ordinary.
const LOUD: i32 = 1_900;
const FAR_VILLAGE: &str = "x_n1_r2_c1_v1";
const PLATE: &str = "argen_plate";
const PURSE: i64 = 10_000;
/// Of that purse: 2% in all, 60% of it for goods.
const SPENT: i64 = 200;
const GOODS: i64 = 120;
const WAGES: i64 = 80;
const EXTRA: i64 = 180;

fn set_pace(sim: &mut Simulation, node: i32, pace: i32) {
    let books = sim.context_mut().world.get_mut::<Splendour>();
    books.row_mut(Host::House(node)).pace = pace;
}

/// What a house spends of its coins in a week without a rival.
fn ordinary(coins: i64) -> i64 {
    Fx::from_permille(20).mul_int(coins)
}

fn cash_of(sim: &Simulation, node: i32) -> i64 {
    sim.world().get::<NobleState>().cash[node as usize]
}

impl House {
    /// It keeps nothing back.
    fn racing(level: WorldLevel, pace: i32) -> Self {
        let mut house = Self::at(level);
        set_pace(&mut house.sim, house.node, pace);
        house.earned(0);
        house.fill(PURSE);
        house
    }

    fn earned(&mut self, coins: i64) {
        let rule = self.sim.context_mut().world.get_mut::<LocalRule>();
        rule.income_last[self.node as usize] = coins;
    }

    /// Buys fine goods alone, for `budget`.
    fn show_off(&mut self, budget: i64) -> i64 {
        self.fill(budget);
        let table = Table {
            payer: Account::Noble(self.node),
            kind: TransferKind::Purchase,
            host: Host::House(self.node),
            market: self.market,
            budget,
            fine_only: true,
        };
        let ctx = self.sim.context_mut();
        buy_for_table(&mut ctx.world, &ctx.services, &table)
    }

    fn supply(&mut self, met: i64) {
        let place = self.node as usize;
        let people = self.sim.context_mut().world.get_mut::<HouseholdState>();
        people.necessity_wanted[place] = 1_000;
        people.necessity_met[place] = met;
    }
}

#[test]
fn a_house_in_a_race_spends_more() {
    let of = |reserve, pace| extra(SPENT, PURSE - SPENT, reserve, pace);
    assert_eq!(of(5_000, LOUD), EXTRA);
    assert_eq!(of(9_700, LOUD), 100);
    assert_eq!(of(9_900, LOUD), 0);
    assert_eq!(of(5_000, CALM), 0);
    assert_eq!(extra(i64::MAX / 2, i64::MAX, 0, 2 * CALM), i64::MAX / 2);

    for (pace, more) in [(CALM, 0), (LOUD, EXTRA)] {
        let mut house = House::racing(WorldLevel::Village, pace);
        house.one(SEMI, 10, 900);
        house.week();
        assert_eq!(house.paid(TransferKind::Purchase), GOODS + more);
        assert_eq!(house.paid(TransferKind::Wage), WAGES);
        assert_eq!(house.purse(), PURSE - SPENT - more);
    }
}

#[test]
fn the_extra_buys_best_then_high_and_nothing_else() {
    let mut house = House::racing(City, LOUD);
    house.offer(SEMI, [(10, 9), (10, 9), (60, 9), (100, 1)]);
    assert_eq!(house.show_off(250), 100 + 2 * 60);
    assert_eq!(house.left(SEMI), [9, 9, 7, 0]);
    assert_eq!(house.bids(SEMI), [0; 4], "30 coins buy no unit of the best");
    // Not even the best of what one builds with.
    house.offer(SEMI, [(10, 9), (10, 9), (60, 0), (100, 0)]);
    house.one("brick", 10, 9);
    assert_eq!(house.show_off(90), 0);
    assert_eq!(house.left("brick"), [0, 0, 0, 9]);
    assert_eq!(house.bids("brick"), [0; 4]);
}

/// Review focus 5: a rich house beside an empty shelf, week after week.
#[test]
fn an_empty_shelf_leaves_one_bid_and_the_coins() {
    let mut house = House::racing(WorldLevel::City, LOUD);
    let cell = house.cell(SEMI, Best);
    let good = house.sim.world().get::<MarketStore>().cell_good[cell];
    let config = &house.sim.context().services.database;
    let step = config.config.price_max_step;
    let price = config.good(GoodId(good)).base_price;
    // The goods are for 12 units and a bit, the extra for 18.
    let purse = 1_010 * i64::from(price);
    let wages = ordinary(purse) - ordinary(purse) * 600 / 1000;
    for week in 0..3 {
        house.offer(SEMI, [(price, 0); 4]);
        house.fill(purse);
        house.week();
        assert_eq!(house.purse(), purse - wages, "week {week}: the wages alone");
        assert_eq!(house.bids(SEMI), [0, 0, 0, 12 + 18], "week {week}");
        run_alone(&mut PricingSystem::default(), house.sim.context_mut()).unwrap();
        assert_eq!(house.bids(SEMI), [0; 4], "week {week}: answered once");
        let after = house.sim.world().get::<MarketStore>().price[cell];
        let most = i64::from(price) + step.mul_int(i64::from(price)) + 1;
        assert!(
            (i64::from(price)..=most).contains(&i64::from(after)),
            "{price} {after}"
        );
    }
}

#[test]
fn no_best_bread_while_the_place_is_short() {
    for level in [WorldLevel::Village, City] {
        let mut house = House::racing(level, LOUD);
        house.one(NECESSITY, 50, 9);
        house.supply(899);
        assert_eq!(house.show_off(180), 0);
        assert_eq!(house.bids(NECESSITY), [0; 4], "nor does it ask for any");
        house.supply(1_000);
        assert_eq!(house.show_off(180), 150);
    }
}

#[test]
fn the_king_waits_for_the_treasury() {
    for (short, more) in [(1, 0), (0, EXTRA)] {
        let mut king = House::racing(WorldLevel::Nation, LOUD);
        let services = &king.sim.context().services;
        let nation = services
            .get::<NodeBanks>()
            .nation_index(services.get::<NodeTable>(), king.node);
        king.one(SEMI, 10, 900);
        set_short(&mut king.sim, nation as usize, short);
        king.week();
        assert_eq!(
            king.paid(TransferKind::Purchase),
            GOODS + more,
            "{short} short"
        );
    }
}

/// S-g: in the week in which it places its coins, those of the coming table stay with it.
#[test]
fn the_fund_leaves_the_extra_alone() {
    const SAFE: u8 = 2;
    const SPARE: i64 = 961_000;
    let offered = |pace| {
        let mut manor = Manor::new(EXTRACTOR);
        manor.world_mut::<Dispositions>().house.fill(SAFE);
        manor.spare(SPARE);
        set_pace(&mut manor.sim, manor.house, pace);
        manor.invest();
        let offers = manor.sim.context().services.get::<BondOffers>();
        offers.nobles[manor.house as usize]
    };
    assert_eq!(offered(CALM), SPARE / 2);
    assert_eq!(offered(LOUD), (SPARE - ordinary(KEEP + SPARE) * 9 / 10) / 2);
}

/// Two village houses of a nation that closed the quarter alike, and a market each full of fine ale.
struct Rivals {
    sim: Simulation,
    houses: [i32; 2],
}

impl Rivals {
    fn new(ruling: u8, kept: &[&str]) -> Self {
        let sim = systems_of(&LandMap::new(&[]), kept);
        let houses = [VILLAGE, FAR_VILLAGE].map(|place| node(&sim, place));
        let mut rivals = Self { sim, houses };
        for house in houses {
            let world = &mut rivals.sim.context_mut().world;
            world.get_mut::<Dispositions>().ruling[house as usize] = ruling;
            world.get_mut::<LocalRule>().income_last[house as usize] = KEEP * 52 / 39;
            world
                .get_mut::<Splendour>()
                .row_mut(Host::House(house))
                .used = 100_000;
            rivals.stock(house);
        }
        rivals
    }

    /// Fine ale for a coin, more than anybody buys.
    fn stock(&mut self, node: i32) {
        let city = self
            .sim
            .context()
            .services
            .get::<NodeTable>()
            .ancestor_at(node, City);
        market_seller(&mut self.sim, city as usize);
        let good = self
            .sim
            .context()
            .services
            .database
            .try_get_good(SEMI, Best)
            .unwrap();
        let markets = self.sim.context_mut().world.get_mut::<MarketStore>();
        markets.good_base_demand.fill(0);
        markets.good_base_demand[good.0 as usize - Best as usize] = 1;
        let cell = markets
            .try_find_cell(city as usize, good.0)
            .expect("a shelf");
        markets.price[cell] = 1;
        set_market_offer(&mut self.sim, cell, 1_000_000);
    }

    fn fill(&mut self, coins: i64) {
        for house in self.houses {
            let world = &mut self.sim.context_mut().world;
            world.get_mut::<NobleState>().cash[house as usize] = coins;
        }
    }

    fn purses(&self) -> [i64; 2] {
        self.houses.map(|house| cash_of(&self.sim, house))
    }
}

#[test]
fn an_improver_does_not_race() {
    for (ruling, more) in [(IMPROVER, 0), (EXTRACTOR, SPENT)] {
        let mut rivals = Rivals::new(ruling, &[]);
        set_turn(&mut rivals.sim, QUARTER_END);
        rivals.sim.step().unwrap();
        rivals.fill(KEEP + PURSE);
        let spent = ordinary(KEEP + PURSE);
        NobleSystem.execute(rivals.sim.context_mut()).unwrap();
        let least = KEEP + PURSE - spent - more * spent / SPENT;
        for left in rivals.purses() {
            assert!(
                (least..=least + 2).contains(&left),
                "{ruling}: {left} {least}"
            );
        }
    }
}

/// S-j: nor does a loud week make it buy more treasure afterwards.
#[test]
fn the_extra_buys_no_treasure() {
    let [calm, loud] = [CALM, LOUD].map(|pace| {
        let mut house = House::racing(City, pace);
        house.one(SEMI, 10, 900);
        house.one(PLATE, 6, 900);
        house.week();
        let week = house.paid(TransferKind::Purchase);
        run_alone(&mut TreasureSystem, house.sim.context_mut()).unwrap();
        let after = house.paid(TransferKind::Purchase) - week;
        let kept = house.sim.world().get::<Treasure>();
        let node = house.node as usize;
        (week, after, house.left(PLATE), kept.last_outflow[node])
    });
    assert!(calm.1 > 0, "it buys treasure after a week like that");
    assert_eq!(loud.0, calm.0 + EXTRA);
    assert_eq!((loud.1, loud.2, loud.3), (calm.1, calm.2, calm.3));
}

/// What a race cost last week takes nothing off a week without coins.
#[test]
fn the_race_of_a_week_ends_with_it() {
    let mut rivals = Rivals::new(EXTRACTOR, &["agents.nobles", "economy.treasure"]);
    let [house, _] = rivals.houses;
    set_pace(&mut rivals.sim, house, LOUD);
    for (coins, raced) in [(KEEP + PURSE, true), (0, false)] {
        rivals.fill(coins);
        rivals.sim.step().unwrap();
        let calm = ordinary(coins);
        let outflow = rivals.sim.world().get::<Treasure>().last_outflow[house as usize];
        assert!((calm - 2..=calm).contains(&outflow), "{coins}: {outflow}");
        assert_eq!(coins - rivals.purses()[0] > calm, raced);
    }
}

#[test]
fn a_race_never_goes_under_the_keep() {
    let mut rivals = Rivals::new(EXTRACTOR, &["agents.nobles"]);
    let config = &rivals.sim.context().services.database.config;
    for house in rivals.houses {
        assert_eq!(keep(rivals.sim.world(), config, house), KEEP);
    }
    let mut raced = 0;
    for week in 0..26 {
        if week % 13 == 0 {
            rivals.fill(KEEP + 3_000);
        }
        for house in rivals.houses {
            rivals.stock(house);
        }
        let before = rivals.purses();
        rivals.sim.step().unwrap();
        for (had, left) in before.into_iter().zip(rivals.purses()) {
            let calm = had - ordinary(had);
            assert!(left >= calm.min(KEEP), "week {week}: {had} {left}");
            raced += i32::from(left < calm);
        }
    }
    assert!(raced >= 2, "both raced after the first quarter");
}

/// SB1: the coins a road under way still takes, though less was set aside.
#[test]
fn what_was_promised_to_a_site_is_left_alone() {
    const SPARE: i64 = 500;
    for (aside, more) in [(0, SPARE), (200, SPARE - 200)] {
        let mut manor = Manor::new(EXTRACTOR);
        let work = manor.paving(WorkHolder::House(manor.house), manor.place, &WAY, 0);
        let ctx = manor.sim.context_mut();
        open_site(&mut ctx.world, &ctx.services.database, work);
        let promised = manor.promised();
        assert!(promised > 0);
        manor.set_aside(if aside > 0 { promised + aside } else { 0 });
        // So much is left above it all once the ordinary 2% are spent.
        manor.spare((KEEP + promised + SPARE) * 50 / 49 - KEEP);
        set_pace(&mut manor.sim, manor.house, LOUD);
        let had = manor.cash();
        let market = manor.sim.context().services.get::<NodeTable>().core[manor.house as usize];
        let mut house = House::buying_at(manor.sim, manor.house, market);
        house.one(SEMI, 1, 1_000_000);
        house.week();
        let raced = had - ordinary(had) - house.purse();
        assert!((more - 2..=more + 2).contains(&raced), "{aside}: {raced}");
    }
}

#[test]
fn a_house_pays_no_luxury_tax() {
    let mut house = House::racing(City, LOUD);
    house.one(SEMI, 10, 900);
    house.week();
    let records = house.sim.world().journal.records().iter();
    let own = records.filter(|r| r.payer == Account::Noble(house.node));
    let taxed = own.filter(|r| r.kind == TransferKind::Tax).count();
    assert_eq!(taxed, 0);
    let units = 900 - house.left(SEMI)[3];
    assert_eq!(house.paid(TransferKind::Purchase), 10 * i64::from(units));
    assert_eq!(10 * i64::from(units), GOODS + EXTRA);
}

/// The figures of a world that does not race move no coin, however loud its houses are.
#[test]
fn without_a_race_splendour_moves_no_coin() {
    const ROWS: [&str; 2] = ["world.sized_start,1", "splendour.race_permille,0"];
    let mut worlds = [build_sample(&ROWS), build_sample(&ROWS)];
    let books = worlds[1].context_mut().world.get_mut::<Splendour>();
    let rows = books.houses.iter_mut().chain(&mut books.places);
    for row in rows.chain(&mut books.owners) {
        (row.used, row.quarters) = (1 << 40, [1 << 40; 4]);
    }
    for week in 0..15 {
        let [quiet, loud] = &mut worlds;
        quiet.step().unwrap();
        loud.step().unwrap();
        let coins = |sim: &Simulation| {
            let (world, journal) = (sim.world(), &sim.world().journal);
            let purses = [
                world.get::<HouseholdCash>().cash.clone(),
                world.get::<NobleState>().cash.clone(),
            ];
            let prices = world.get::<MarketStore>().price.clone();
            (
                journal.records().to_vec(),
                journal.goods().to_vec(),
                purses,
                prices,
            )
        };
        assert!(coins(quiet) == coins(loud), "week {week}");
        let books = loud.world().get::<Splendour>();
        assert!(books.houses.iter().all(|row| row.pace == CALM));
    }
}

#[test]
fn coins_are_conserved_over_a_quarter() {
    let mut sim = build_sample(&["world.sized_start,1"]);
    let gap = coin_gap(&sim);
    for row in &mut sim.context_mut().world.get_mut::<Splendour>().houses {
        row.pace = LOUD;
    }
    let mut fine = 0;
    for week in 0..13 {
        let turn = sim.turn();
        sim.step().unwrap();
        assert_conserved(&sim, &format!("week {week}"));
        assert_eq!(coin_gap(&sim), gap);
        let goods = sim.world().journal.goods().iter();
        let of_houses = goods.filter(|g| g.turn == turn && matches!(g.buyer, Account::Noble(_)));
        fine += of_houses.filter(|g| g.good % 4 >= High as i32).count();
    }
    assert!(fine > 0, "a house bought something fine");
    assert_saved_and_loaded(&sim);
}
