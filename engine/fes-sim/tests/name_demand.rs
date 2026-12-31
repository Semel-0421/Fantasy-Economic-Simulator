//! What a protected name is worth outside its region (regional guilds design 8.4: PN4, PN5).
use crate::common::eras::mid;
use crate::common::land::node;
use crate::common::{build_sample, clear_market_cell, coin_gap, market_seller};
use crate::houses_consume::House;
use fes_core::{GoodId, QualityGrade, WorldLevel};
use fes_sim::agents::dispositions::Dispositions;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::regional_guilds::guild_region;
use fes_sim::agents::regional_guilds::types::{CLOSED, OPEN};
use fes_sim::agents::{GroupTable, HouseholdSpendingSystem};
use fes_sim::economy::markets::LotMark;
use fes_sim::economy::name_demand::{premium, wish};
use fes_sim::economy::{HouseholdCash, MarketStore, PricingSystem};
use fes_sim::stats::{Account, GoodsRecord};
use fes_sim::testing::{names, run_alone};
use fes_sim::views::{settlement, NameView};
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, WorldState};
use QualityGrade::{Best, High, Low, Mid};

pub(crate) const HOME: &str = "aur_n1_r1_c1";
pub(crate) const TOWN: &str = "aur_n1_r2_c1";
const ALE: &str = "ale";

fn world(sim: &mut Simulation) -> &mut WorldState {
    &mut sim.context_mut().world
}

fn region(sim: &Simulation, place: &str) -> i32 {
    guild_region(sim.context().services.get::<NodeTable>(), node(sim, place))
}

/// An open and a closed craft guild of the region of `HOME`.
pub(crate) fn guilds(sim: &mut Simulation) -> [i32; 2] {
    let home = region(sim, HOME);
    let groups = sim.world().get::<GroupTable>();
    let own = (0..groups.count()).filter(|&g| groups.is_craft_guild(g) && groups.node[g] == home);
    let own: Vec<i32> = own.map(|g| g as i32).take(2).collect();
    let types = world(sim).get_mut::<Dispositions>();
    [OPEN, CLOSED].map(|style| {
        let guild = own[usize::from(style)];
        types.set_style(guild, style);
        guild
    })
}

/// The ids of ale, the lowest grade first.
fn ales(sim: &Simulation) -> std::ops::Range<usize> {
    let lowest = GoodId::from(mid(sim, ALE).base_index(), Low).0 as usize;
    lowest..lowest + QualityGrade::COUNT
}

/// Gives a guild of `HOME` a name for ale; the seal of a workshop of its.
pub(crate) fn seal(sim: &mut Simulation, guild: i32) -> LotMark {
    let (home, ale) = (region(sim, HOME), mid(sim, ALE).base_index());
    let name = names::grant(world(sim), (home, guild), ale);
    LotMark { name, maker: 0 }
}

/// A town whose shelves are empty and whose households alone have coins, with an open and a closed
/// guild of the region of `HOME`.
pub(crate) struct Shop {
    pub(crate) sim: Simulation,
    pub(crate) market: usize,
    guilds: [i32; 2],
}

impl Shop {
    /// Ale costs `price` in every grade.
    pub(crate) fn at(place: &str, price: i32, lines: &[&str]) -> Self {
        Self::of(build_sample(lines), place, price)
    }

    pub(crate) fn of(mut sim: Simulation, place: &str, price: i32) -> Self {
        let guilds = guilds(&mut sim);
        let market = node(&sim, place) as usize;
        let ale = ales(&sim);
        let world = world(&mut sim);
        world.get_mut::<HouseholdCash>().cash.fill(0);
        let markets = world.get_mut::<MarketStore>();
        (0..markets.cell_count()).for_each(|cell| clear_market_cell(markets, cell));
        markets.good_base_demand[ale.clone()].fill(400);
        for good in ale {
            let cell = markets.try_find_cell(market, good as i32).expect("ale");
            markets.price[cell] = price;
        }
        Self {
            sim,
            market,
            guilds,
        }
    }

    fn cell(&self, grade: QualityGrade) -> usize {
        let good = GoodId::from(mid(&self.sim, ALE).base_index(), grade).0;
        let markets = self.sim.world().get::<MarketStore>();
        markets.try_find_cell(self.market, good).expect("ale")
    }

    fn purse(&self) -> usize {
        Account::Households(self.market as i32).node(self.sim.world()) as usize
    }

    /// The households have so many coins, and want ordinary goods for so many a week.
    pub(crate) fn fill(&mut self, coins: i64, desired: i64) {
        let purse = self.purse();
        let cash = world(&mut self.sim).get_mut::<HouseholdCash>();
        cash.desired.fill(0);
        (cash.cash[purse], cash.desired[purse]) = (coins, desired);
    }

    fn coins(&self) -> i64 {
        self.sim.world().get::<HouseholdCash>().cash[self.purse()]
    }

    /// A dealer offers good ale under a new name of the guild.
    pub(crate) fn lay(&mut self, guild: usize, units: i64) {
        let mark = seal(&mut self.sim, self.guilds[guild]);
        let (cell, dealer) = (self.cell(High), market_seller(&mut self.sim, self.market));
        let goods = (units as i32, Some(mark));
        names::shelve(world(&mut self.sim), cell, dealer, goods, 1);
    }

    fn wish(&self) -> i64 {
        let ctx = self.sim.context();
        let ale = mid(&self.sim, ALE).base_index();
        wish(&ctx.world, &ctx.services, self.market, ale)
    }

    /// The ale the households of the town bought so far.
    pub(crate) fn bought(&self) -> Vec<GoodsRecord> {
        let homes = Account::Households(self.market as i32);
        let ale = mid(&self.sim, ALE).base_index();
        let goods = self.sim.world().journal.goods().iter();
        goods
            .filter(|sale| sale.buyer == homes && GoodId(sale.good).base_index() == ale)
            .copied()
            .collect()
    }

    /// What the households buy from what is left: units and coins of each sale.
    pub(crate) fn buy(&mut self) -> Vec<(i64, i64)> {
        let (before, gap) = (self.bought().len(), coin_gap(&self.sim));
        run_alone(&mut HouseholdSpendingSystem, self.sim.context_mut()).unwrap();
        assert_eq!(coin_gap(&self.sim), gap, "no coin made or lost");
        let new = self.bought().split_off(before);
        new.iter().map(|sale| (sale.qty, sale.value)).collect()
    }

    /// Stock and premium of each name at the player's place.
    fn shown(&mut self) -> Vec<(i64, i64)> {
        let player = world(&mut self.sim).get_mut::<PlayerState>();
        player.node = self.market as i32;
        player.travel_destination = -1;
        let ale = mid(&self.sim, ALE).base_index();
        let home = region(&self.sim, HOME);
        let names = settlement(&self.sim).unwrap().names;
        let shown = |name: NameView| {
            assert_eq!((name.region, name.good), (home, ale));
            (name.stock, name.premium_permille)
        };
        names.into_iter().map(shown).collect()
    }
}

#[test]
fn the_premium_falls_with_the_stock() {
    assert_eq!(premium(300, 0, 20, 4), 300);
    assert_eq!(premium(300, 20, 20, 4), 225);
    assert_eq!(premium(300, 79, 20, 4), 3, "rounded down");
    for stock in [80, 200] {
        assert_eq!(premium(300, stock, 20, 4), 0);
    }
    assert_eq!(premium(300, 0, 0, 4), 0, "nobody wants it");
    assert_eq!(premium(1_000, 1, i64::MAX, 52), 999);
}

#[test]
fn households_buy_a_name_from_what_is_left() {
    let mut shop = Shop::at(TOWN, 10, &[]);
    let wish = shop.wish();
    assert!(wish >= 20, "{wish}");
    shop.lay(0, 2 * wish);
    shop.fill(1_000, 1_000);
    assert_eq!(shop.buy(), []);
    shop.fill(1_200, 1_000);
    // Half of the premium of 150: 18 units of 10.75, a 19th would cost more than 200 in all.
    assert_eq!(shop.buy(), [(18, 193)]);
    assert_eq!(shop.coins(), 1_200 - 193);
}

/// Of a name with plenty on the shelf, a tenth of all the ale they bought before.
#[test]
fn it_comes_on_top_of_the_ordinary_wish() {
    let still = [
        "price.adjust_permille,0",
        "price.anchor_permille,0",
        "price.max_step_permille,0",
    ];
    let mut shop = Shop::at(TOWN, 1_000, &still);
    for grade in [Low, Mid, Best] {
        let (cell, dealer) = (shop.cell(grade), market_seller(&mut shop.sim, shop.market));
        names::shelve(world(&mut shop.sim), cell, dealer, (1_000_000, None), 1);
    }
    shop.lay(1, 1_000_000);
    shop.fill(1_000_000_000, 0);
    run_alone(&mut PricingSystem::default(), shop.sim.context_mut()).unwrap();
    let ordinary: i64 = shop.bought().iter().map(|sale| sale.qty).sum();
    assert!(ordinary >= 200, "{ordinary}");
    let more = ordinary / 10;
    assert_eq!(shop.buy(), [(more, 1_000 * more)]);
}

#[test]
fn not_in_its_own_region() {
    let mut shop = Shop::at(HOME, 1_000, &[]);
    assert!(shop.wish() > 10);
    shop.lay(1, 10);
    shop.fill(1_000_000, 0);
    assert_eq!(shop.shown(), [(10, 0)]);
    assert_eq!(shop.buy(), []);
}

#[test]
fn two_named_ales_share_one_wish() {
    let mut shop = Shop::at(TOWN, 1_000, &[]);
    let wish = shop.wish();
    let half = wish / 2 + 1;
    shop.lay(1, half);
    shop.lay(0, half);
    let [open, closed] = [150, 300].map(|highest| premium(highest, 2 * half, wish, 4));
    assert!(0 < open && open < closed);
    assert_eq!(shop.shown(), [(half, closed), (half, open)]);
    shop.fill(1_000_000_000, 0);
    let rest = wish - half;
    let cheaper_first = [
        (half, half * (1_000 + open)),
        (rest, rest * (1_000 + closed)),
    ];
    assert_eq!(shop.buy(), cheaper_first);
}

#[test]
fn a_house_prefers_the_name() {
    let mut house = House::at(WorldLevel::Village);
    let guild = guilds(&mut house.sim)[1];
    let nodes = house.sim.context().services.get::<NodeTable>();
    let away = region(&house.sim, TOWN);
    assert_ne!(guild_region(nodes, house.market as i32), away);
    let (ale, goods) = (mid(&house.sim, ALE), ales(&house.sim));
    let world_of = world(&mut house.sim);
    world_of.get_mut::<MarketStore>().good_base_demand[goods].fill(400);
    let name = names::grant(world_of, (away, guild), ale.base_index());
    let mark = Some(LotMark { name, maker: 0 });
    for (grade, units) in [(High, 0), (Best, 5)] {
        house.lay(ALE, grade, (1_000, units));
    }
    let dealer = market_seller(&mut house.sim, house.market);
    let cells = [High, Best].map(|grade| house.cell(ALE, grade));
    for cell in cells {
        names::shelve(world(&mut house.sim), cell, dealer, (3, mark), 1);
    }
    let ctx = house.sim.context();
    let wish = wish(&ctx.world, &ctx.services, house.market, ale.base_index());
    let named = 1_000 + premium(300, 6, wish, 4);
    assert!(named > 1_000);
    let left = |house: &House| cells.map(|cell| names::shelf(house.sim.world(), cell));

    house.fill(20_000);
    assert_eq!(
        house.spend(2 * named),
        2 * named,
        "two of the best, by name"
    );
    let units = left(&house).map(|lots| lots.iter().map(|lot| lot.1 .0).collect::<Vec<_>>());
    assert_eq!(units, [vec![3], vec![5, 1]]);

    // Fewer are left, so the name brings more. The best grade without one comes before the next
    // grade with one.
    let named = 1_000 + premium(300, 4, wish, 4);
    let price = named + 5_000 + named;
    assert_eq!(house.spend(price), price);
    let units = left(&house).map(|lots| lots.iter().map(|lot| lot.1 .0).sum::<i32>());
    assert_eq!(units, [2, 0]);
}

/// Nobody wants the best ale but under its name, and there are coins for it.
#[test]
fn coins_are_conserved_over_a_quarter() {
    let mut sim = build_sample(&["world.sized_start,1"]);
    let guild = guilds(&mut sim)[1];
    let mark = Some(seal(&mut sim, guild));
    let (ale, market) = (ales(&sim), node(&sim, TOWN) as usize);
    let dealer = market_seller(&mut sim, market);
    let homes = Account::Households(market as i32);
    let purse = homes.node(sim.world()) as usize;
    world(&mut sim).get_mut::<HouseholdCash>().cash[purse] += 100_000_000;
    let (gap, mut dear) = (coin_gap(&sim), 0);
    for week in 0..13 {
        let markets = world(&mut sim).get_mut::<MarketStore>();
        markets.good_base_demand[ale.clone()].copy_from_slice(&[400, 400, 400, 0]);
        let best = ale.end as i32 - 1;
        let cells = ale
            .clone()
            .map(|good| markets.try_find_cell(market, good as i32));
        let cells: Vec<_> = cells.map(|cell| cell.expect("ale")).collect();
        cells.iter().for_each(|&cell| markets.price[cell] = 1_000);
        let cell = cells[3];
        clear_market_cell(markets, cell);
        names::shelve(world(&mut sim), cell, dealer, (2, mark), 1);
        sim.step().unwrap();
        assert_eq!(coin_gap(&sim), gap, "week {week}");
        // The books close with the quarter.
        let goods = sim.world().journal.goods().iter();
        let of_week = goods.filter(|sale| sale.turn == week && week < 12);
        let sales = of_week.filter(|sale| (sale.buyer, sale.good) == (homes, best));
        let price = i64::from(sim.world().get::<MarketStore>().price[cell]);
        dear += sales
            .filter(|sale| sale.qty == 2 && sale.value > 2 * price)
            .count();
    }
    assert_eq!(dear, 12, "each week two units over the shelf price");
}
