//! A temple keeps a chest for the poor (building race design BK2; plan K-p and K-q).
use crate::buildings::{finish, level};
use crate::common::fiscal::systems_of;
use crate::common::land::{node, LandMap, MIDDLE, WEST};
use crate::common::metals::set_turn;
use crate::common::{assert_conserved, assert_saved_and_loaded, on_tiles};
use crate::household_orders::{Place, Wants};
use fes_core::testing::free_data_dir;
use fes_core::{GoodId, WorldLevel};
use fes_sim::agents::buildings::temple::{around_the_market, gift, room};
use fes_sim::agents::buildings::BuildingState;
use fes_sim::agents::household_growth::HouseholdGrowthSystem;
use fes_sim::agents::requests::least::open_entry;
use fes_sim::agents::requests::settle::deliver_to_poster;
use fes_sim::agents::requests::{NewRequest, Poster};
use fes_sim::economy::household_cash::QUINTILES;
use fes_sim::economy::HouseholdCash;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::testing::households::{buy_bread, pay_nobody};
use fes_sim::testing::run_alone;
use fes_sim::world::{NodeTable, TileWorks, WorkHolder, WorkKind};
use fes_sim::Simulation;

/// A purse whose households are told week by week what they hold and what their bread costs. A week's
/// coins are what they hold.
struct Parish {
    sim: Simulation,
    node: i32,
}

/// What the poor and the rich of a parish did in a week.
#[derive(Debug, PartialEq, Eq)]
struct Week {
    /// What nobody paid of the bread.
    short: i64,
    /// Given to the chest, and paid by it.
    given: i64,
    paid: i64,
}

impl Parish {
    fn new(temples: usize) -> Self {
        let map = LandMap::new(&["households.budget_weeks,1"]);
        let sim = systems_of(&map, &[]);
        let node = node(&sim, MIDDLE);
        let mut parish = Self { sim, node };
        for _ in 0..temples {
            parish.build(node);
        }
        parish.bread(1_250, 1_250);
        parish
    }

    fn build(&mut self, place: i32) {
        let temple = level(&self.sim, WorkKind::Temple, WorkHolder::Nation(0), place);
        finish(&mut self.sim, temple);
    }

    fn homes(&mut self) -> &mut HouseholdCash {
        self.sim.context_mut().world.get_mut()
    }

    fn state(&mut self) -> &mut BuildingState {
        self.sim.context_mut().world.get_mut()
    }

    /// What the week's bread of all five fifths costs, now and at base prices.
    fn bread(&mut self, now: i64, base: i64) {
        let n = self.node as usize;
        let homes = self.homes();
        homes.desired_necessity[n] = now;
        homes.necessity_at_base[n] = base;
    }

    fn chest(&self) -> i64 {
        self.sim.world().get::<BuildingState>().chest[self.node as usize]
    }

    fn fill(&mut self, coins: i64) {
        let n = self.node as usize;
        self.state().chest[n] = coins;
    }

    fn hold(&mut self, fifths: [i64; QUINTILES]) {
        let n = self.node as usize;
        let homes = self.homes();
        homes.cash[n] = fifths.iter().sum();
        homes.quintile_cash[n * QUINTILES..][..QUINTILES].copy_from_slice(&fifths);
    }

    fn fifths(&mut self) -> Vec<i64> {
        let n = self.node as usize;
        self.homes().quintile_cash[n * QUINTILES..][..QUINTILES].to_vec()
    }

    /// The part of the bread that its households can pay for.
    fn buys(&self) -> i64 {
        let config = &self.sim.context().services.database.config;
        let homes = self.sim.world().get::<HouseholdCash>();
        let (weeks, alms) = (config.household_budget_weeks, config.household_alms_share);
        let n = self.node as usize;
        let factor = homes.necessity_budget_factor(n, weeks, alms.raw(), self.chest());
        // The share is rounded down to a 65,536th part.
        (homes.desired_necessity[n] * factor + 0xffff) >> 16
    }

    /// They buy what bread they can.
    fn market(&mut self) -> Week {
        let (n, bread) = (self.node as usize, self.buys());
        let before = (self.state().chest_given[n], self.state().chest_paid[n]);
        let short = self.homes().desired_necessity[n] - bread;
        let ctx = self.sim.context_mut();
        buy_bread(&mut ctx.world, self.node, bread);
        around_the_market(ctx, |ctx| {
            let cash = ctx.world.get::<HouseholdCash>().cash[n];
            assert!(cash >= 0, "no seller is paid with nothing");
            pay_nobody(&mut ctx.world);
        });
        Week {
            short,
            given: self.state().chest_given[n] - before.0,
            paid: self.state().chest_paid[n] - before.1,
        }
    }

    /// A week in which the four lower fifths hold `poor` in equal parts.
    fn week(&mut self, poor: i64, rich: i64) -> Week {
        let each = poor / 4;
        self.hold([each, each, each, each, rich]);
        self.market()
    }
}

fn week(short: i64, given: i64, paid: i64) -> Week {
    Week { short, given, paid }
}

#[test]
fn the_room_and_the_gift() {
    assert_eq!(room(1_000, 1_000, 4), 4_000);
    assert_eq!(room(2_500, 1_000, 4), 10_000);
    assert_eq!(room(9_000, 1_000, 4), 12_000, "three levels at most");
    assert_eq!(room(0, 1_000, 4), 0);
    assert_eq!(gift(100_000, 2_000, 500, 5, 4_000), 500);
    assert_eq!(gift(100_000, 2_000, 1_900, 5, 4_000), 100);
    assert_eq!(gift(100_000, 2_000, 500, 5, 30), 30);
    assert_eq!(gift(100_000, 2_000, 2_000, 5, 4_000), 0);
    assert_eq!(gift(100_000, 2_000, 500, 5, -1), 0, "over the room");
    assert_eq!(gift(-7, 0, 0, 5, 4_000), 0);
}

/// Four fifths need 1,000 and have 500, the rich hold 100,000. Then bread costs three times as much.
#[test]
fn the_example_of_the_spec() {
    let mut parish = Parish::new(1);
    for at in 1..=8 {
        assert_eq!(parish.week(500, 100_000), week(0, 500, 0), "week {at}");
        assert_eq!(parish.chest(), 500 * at);
    }
    assert_eq!(parish.week(500, 100_000), week(0, 0, 0), "it is full");

    parish.bread(3_750, 1_250);
    for at in 1..=8 {
        assert_eq!(parish.week(500, 100_000), week(0, 0, 500), "week {at}");
        assert_eq!(parish.chest(), 4_000 - 500 * at);
    }
    assert_eq!(parish.week(500, 100_000), week(500, 0, 0), "it is empty");
}

#[test]
fn the_rich_never_give_more_than_the_limit() {
    let mut parish = Parish::new(1);
    parish.bread(3_000, 3_000);
    assert_eq!(parish.week(500, 100_000), week(0, 100, 0), "alms 1,900");
    parish.bread(3_250, 3_250);
    assert_eq!(parish.week(500, 100_000), week(0, 0, 100), "alms 2,000");
}

#[test]
fn without_a_temple_nobody_gives() {
    let mut parish = Parish::new(0);
    assert_eq!(parish.week(500, 100_000), week(0, 0, 0));
    assert_eq!(parish.chest(), 0);
}

#[test]
fn nobody_rich_nobody_gives() {
    let mut parish = Parish::new(1);
    assert_eq!(parish.week(500, 0), week(750, 0, 0));
    parish.bread(0, 0);
    assert_eq!(parish.week(0, 0), week(0, 0, 0), "nobody lives there");
    parish.bread(1_250, 1_250);
    parish.fill(600);
    // The top fifth is no poor one: it goes without.
    assert_eq!(parish.week(500, 0), week(250, 0, 500));
}

#[test]
fn only_the_top_fifth_pays_and_only_the_short_receive() {
    let mut parish = Parish::new(1);
    let n = parish.node as usize;
    parish.hold([300, 300, 300, 300, 100_000]);
    let income = parish.homes().year_income(n);
    assert_eq!(parish.market(), week(0, 500, 0));
    assert_eq!(parish.fifths(), [300, 300, 300, 300, 99_500]);
    assert_eq!(parish.homes().year_income(n), income, "a gift is no loss");

    // Two of them lack 200 and 150, the alms are 100.
    parish.fill(1_000);
    parish.hold([50, 100, 300, 400, 5_000]);
    let income = parish.homes().year_income(n);
    assert_eq!(parish.market(), week(0, 0, 250));
    assert_eq!(parish.fifths(), [193, 207, 300, 400, 5_000]);
    assert_eq!(parish.homes().year_income(n), income, "a help is no income");

    // The next settlement shares nothing out as income.
    let shares = parish.sim.context().services.database.config.clone();
    parish.homes().settle(n, &shares.quintile_income_share);
    let held = parish.homes().cash[n];
    assert_eq!(parish.fifths().iter().sum::<i64>(), held);
    assert!(parish.fifths()[4] < 5_000, "the rich paid the alms");
}

#[test]
fn a_decayed_temple_gives_its_surplus_to_the_poor() {
    let mut parish = Parish::new(1);
    let condition = |parish: &mut Parish, permille: i32| {
        let works = parish.sim.context_mut().world.get_mut::<TileWorks>();
        let temple = works.iter().position(|work| work.kind == WorkKind::Temple);
        let temple = temple.expect("a temple");
        let whole = works.iter().nth(temple).map_or(0, |work| work.condition);
        works.weather(temple, permille - whole);
    };
    parish.fill(4_000);
    condition(&mut parish, 500);
    let fed = [300, 300, 300, 300, 0];
    parish.hold(fed);
    assert_eq!(parish.market(), week(250, 0, 2_000));
    assert_eq!(parish.fifths(), [800, 800, 800, 800, 0], "in equal parts");
    condition(&mut parish, 0);
    parish
        .sim
        .context_mut()
        .world
        .get_mut::<TileWorks>()
        .clear_ruins();
    parish.hold(fed);
    assert_eq!(parish.market(), week(250, 0, 2_000), "nothing stands");
    assert_eq!(parish.chest(), 0);
}

/// The households of a region keep their coins with its core town.
#[test]
fn a_chest_at_no_purse_is_not_loaded() {
    let mut sim = systems_of(&LandMap::new(&["core.absorb,1"]), &[]);
    let (region, town) = (node(&sim, "x_n1_r1"), node(&sim, WEST));
    let shared = Account::PoorChest(region).node(sim.world());
    assert_eq!(shared, town);
    let mut stands_at = |place: i32| {
        let state = sim.context_mut().world.get_mut::<BuildingState>();
        state.chest.fill(0);
        state.chest[place as usize] = 7;
        let services = &sim.context().services;
        let (db, map) = (&services.database, &services.map);
        Simulation::load((**db).clone(), (**map).clone(), &sim.save()).err()
    };
    assert!(stands_at(town).is_none());
    let refused = stands_at(region).expect("nobody reads it").to_string();
    assert!(refused.contains("stands at no purse"), "{refused}");
}

/// The chest pays after the households and before the lord, with half of what it holds.
#[test]
fn an_order_takes_at_most_half() {
    let wants = Wants::of_city();
    let bread = wants.bread();
    let mut place = Place::new(&[]);
    place
        .sim
        .context_mut()
        .world
        .get_mut::<BuildingState>()
        .chest[place.node as usize] = 4_000;
    let chest = |place: &Place| place.sim.world().get::<BuildingState>().chest[place.node as usize];
    let house = place.lord(1_000_000_000);
    place.purse(3_000, 1_000);
    place.price(bread, 1_000);
    place.lacks(&[bread]);
    place.week();
    let [q] = place.orders()[..] else {
        panic!("one order: {:?}", place.orders());
    };
    assert_eq!((q.purse_part, q.chest_part), (1_000, 2_000));
    let paid = 1_000_000_000 - place.house_cash(house);
    assert_eq!((q.payer, paid), (house, q.escrow - 3_000));
    assert_eq!(chest(&place), 2_000);
    place.run_out();
    assert_eq!((place.cash(), chest(&place)), (3_000, 4_000));
    let state = place.sim.world().get::<BuildingState>();
    assert_eq!(state.chest_paid[place.node as usize], 0, "all came back");
}

#[test]
fn a_chest_orders_no_luxuries() {
    let [cloth] = Wants::of_city().cloths();
    let mut place = Place::new(&[]);
    let n = place.node as usize;
    place
        .sim
        .context_mut()
        .world
        .get_mut::<BuildingState>()
        .chest[n] = 4_000;
    place.purse(100_000, 0);
    place.lacks(&[cloth]);
    place.week();
    let orders = place.orders();
    assert!(!orders.is_empty());
    assert!(orders
        .iter()
        .all(|q| q.chest_part == 0 && q.purse_part == q.escrow));
}

#[test]
fn three_payers_get_their_parts_back() {
    let bread = Wants::of_city().bread();
    let mut place = Place::new(&[]);
    let node = place.node;
    let house = place.lord(2_000);
    place.purse(1_500, 0);
    let ctx = place.sim.context_mut();
    ctx.world.get_mut::<BuildingState>().chest[node as usize] = 500;
    let new = NewRequest {
        poster: Poster::Town(node),
        node,
        good: bread,
        min_grade: GoodId(bread).grade(),
        quantity: 1_000,
        reward: 4,
        posted: 0,
        deadline: 8,
    };
    let paid = [
        (Account::Households(node), 1_500),
        (Account::PoorChest(node), 500),
        (Account::Noble(house), 2_000),
    ];
    let r = open_entry(&mut ctx.world, &ctx.services, new, &paid).expect("a paid entry");
    assert_eq!(deliver_to_poster(&mut ctx.world, r, 400).coins, 1_600);
    let q = place.orders()[0];
    assert_eq!((q.purse_part, q.chest_part, q.escrow), (900, 300, 2_400));
    place.run_out();
    let state = place.sim.world().get::<BuildingState>();
    let (held, paid) = (state.chest[node as usize], state.chest_paid[node as usize]);
    assert_eq!((held, paid), (300, 200));
    assert_eq!((place.cash(), place.house_cash(house)), (900, 1_200));
}

#[test]
fn the_books_of_the_chest_begin_anew_each_year() {
    let mut parish = Parish::new(1);
    parish.week(500, 100_000);
    set_turn(&mut parish.sim, 52);
    run_alone(&mut HouseholdGrowthSystem, parish.sim.context_mut()).unwrap();
    let n = parish.node as usize;
    let state = parish.state();
    assert_eq!((state.chest[n], state.chest_given[n]), (500, 0));
    assert_eq!(state.chest_paid[n], 0);
}

/// Weeks of the whole world: a town whose purse is empty buys bread from its chest, another fills
/// its own.
#[test]
fn coins_are_conserved_and_the_ledger_loads_again() {
    let mut sim = on_tiles::build(free_data_dir());
    let nodes = sim.context().services.get::<NodeTable>();
    let cities = (0..nodes.count() as i32).filter(|&n| nodes.level_of(n) == WorldLevel::City);
    let [hungry, rich] = cities.take(2).collect::<Vec<_>>()[..] else {
        panic!("two cities");
    };
    for place in [hungry, rich] {
        let temple = level(&sim, WorkKind::Temple, WorkHolder::Nation(0), place);
        finish(&mut sim, temple);
    }
    for week in 0..3 {
        // Whatever the week brought them is gone, but for the chest.
        let world = &mut sim.context_mut().world;
        let cash = world.get::<HouseholdCash>().cash[hungry as usize];
        let (homes, lord) = (Account::Households(hungry), Account::Noble(hungry));
        transfer(world, homes, lord, cash, TransferKind::Transfer);
        let chest = Account::PoorChest(hungry);
        transfer(world, lord, chest, 200_000, TransferKind::Transfer);
        sim.step().unwrap();
        assert_conserved(&sim, &format!("week {week}"));
        let homes = sim.world().get::<HouseholdCash>();
        assert!(homes.cash.iter().all(|&coins| coins >= 0));
        assert_saved_and_loaded(&sim);
    }
    let state = sim.world().get::<BuildingState>();
    assert!(state.chest_paid[hungry as usize] > 0, "it paid for bread");
    assert!(state.chest_given[rich as usize] > 0, "the rich gave");
}
