//! Whose purchases show, and through which door they come (splendour design SP3).
use crate::common::eras::mid;
use crate::common::land::node;
use crate::common::splendour::Show;
use crate::common::{
    build, build_sample, clear_market_cell, market_seller, sample_config, set_market_offer, Sample,
};
use crate::houses_consume::House;
use crate::makers_answer::Works;
use crate::name_demand::{guilds, seal, Shop, HOME, TOWN};
use crate::order_tax::Town;
use crate::{requests_aggregate, requests_merchants, requests_player};

use fes_core::QualityGrade::{self, Best, High, Mid};
use fes_core::{GoodId, WorldLevel};
use fes_data::database::GameDatabase;
use fes_data::defs::GoodTags;
use fes_data::{DataError, DataSource};
use fes_sim::agents::cargo::{merchant_holder, CargoTable, PLAYER_CART};
use fes_sim::agents::facilities::MODE_AUTOMATED;
use fes_sim::agents::groups::{
    KIND_GUILD, KIND_POSTAL_BANK, KIND_STATE_ENTERPRISE, KIND_TRADE_BANK, KIND_WHOLESALER,
};
use fes_sim::agents::regional_guilds::books::GuildBooks;
use fes_sim::agents::requests::settle::withdraw_facility;
use fes_sim::agents::requests::{request_id, Poster, RequestBoard};
use fes_sim::agents::splendour::{faded, figure, shows, worth, Host, Row, Splendour};
use fes_sim::agents::{AgentTable, FacilityTable, GroupTable, MerchantSystem};
use fes_sim::economy::markets::LotMark;
use fes_sim::economy::pricing::luxury_share;
use fes_sim::economy::treasure::{base_worth, Holder};
use fes_sim::economy::{HouseholdCash, MarketStore, PricingSystem};
use fes_sim::stats::{Account, GoodsRecord};
use fes_sim::testing::{names, run_alone};
use fes_sim::world::{NodeBanks, NodeTable, RoadDistances};
use fes_sim::{PlayerCommand, Simulation, System};
use std::sync::Arc;

const VILLAGE: &str = "aur_n1_r2_c1_v1";
const PLENTY: i64 = 1_000_000_000;

pub(crate) fn item(sim: &Simulation, key: &str, grade: QualityGrade) -> i32 {
    GoodId::from(mid(sim, key).base_index(), grade).0
}

/// The same good, but fine.
fn fine(good: i32) -> i32 {
    GoodId::from(GoodId(good).base_index(), High).0
}

/// What units of a good show at so much a thousand of its worth.
fn shown(db: &GameDatabase, good: i32, units: i64, permille: i64) -> i64 {
    let def = db.good(GoodId(good));
    let share = luxury_share(&db.config, def);
    worth(units, i64::from(def.base_price), share, permille)
}

fn ale(sim: &Simulation, units: i64, permille: i64) -> i64 {
    let good = item(sim, "ale", High);
    shown(&sim.context().services.database, good, units, permille)
}

fn row(sim: &Simulation, host: Host) -> Row {
    sim.world().get::<Splendour>().row(host)
}

fn used(sim: &Simulation, host: Host) -> i64 {
    row(sim, host).used
}

/// A dealer of the place lays goods on its shelf.
fn lay(sim: &mut Simulation, market: usize, good: i32, units: i32, mark: Option<LotMark>) {
    let dealer = market_seller(sim, market);
    let world = &mut sim.context_mut().world;
    let markets = world.get_mut::<MarketStore>();
    markets.good_base_demand[good as usize] = 400;
    let cell = markets.try_find_cell(market, good).expect("a shelf");
    names::shelve(world, cell, dealer, (units, mark), 1);
}

fn purchases(sim: &Simulation, place: i32) -> impl Iterator<Item = &GoodsRecord> {
    let homes = Account::Households(place);
    let goods = sim.world().journal.goods().iter();
    goods.filter(move |sale| sale.buyer == homes)
}

/// The households' wish of the week, and the payment for it.
fn shop_for_the_week(shop: &mut Shop) {
    run_alone(&mut PricingSystem::default(), shop.sim.context_mut()).unwrap();
    shop.buy();
}

/// The sample world with fine drinks on the shelves of villages too.
struct FineVillages(Sample);

impl DataSource for FineVillages {
    fn exists(&self, name: &str) -> bool {
        self.0.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        let text = self.0.read_text(name)?;
        let ranks = name == "market_profiles.csv";
        Ok(if ranks {
            text.replace("Village,drink,Low|Mid,", "Village,drink,*,")
        } else {
            text
        })
    }
}

#[test]
fn a_place_counts_what_its_people_buy_near_and_far() {
    let sim = build(&FineVillages(sample_config(&[])), 42);
    let mut shop = Shop::of(sim, VILLAGE, 100);
    let (city, good) = (node(&shop.sim, TOWN), item(&shop.sim, "ale", High));
    let village = shop.market;
    let markets = [village, city as usize];
    let sellers = markets.map(|market| market_seller(&mut shop.sim, market));
    for (market, units) in markets.into_iter().zip([1, 1_000_000]) {
        lay(&mut shop.sim, market, good, units, None);
    }
    shop.fill(PLENTY, 0);
    shop_for_the_week(&mut shop);

    let bought = |seller| {
        let sales = purchases(&shop.sim, village as i32);
        let sales = sales.filter(|sale| sale.seller == seller && sale.good == good);
        sales.map(|sale| sale.qty).sum::<i64>()
    };
    let [near, far] = sellers.map(bought);
    assert!(near == 1 && far > 0, "{near} {far}");
    let all = ale(&shop.sim, near + far, 1000);
    assert_eq!(used(&shop.sim, Host::Place(village as i32)), all);
    assert_eq!(row(&shop.sim, Host::Place(city)), Row::default());
}

#[test]
fn twice_the_price_the_same_splendour() {
    let [cheap, dear] = [1_000, 2_000].map(|price| {
        let mut house = House::at(WorldLevel::Village);
        house.offer("ale", [(price, 0), (price, 0), (price, 5), (price, 0)]);
        house.fill(100_000);
        assert_eq!(house.spend(100_000), 5 * i64::from(price));
        row(&house.sim, Host::House(house.node))
    });
    assert!(cheap.used > 0);
    assert_eq!(cheap, dear);
}

#[test]
fn a_named_good_counts_half_as_much_again() {
    // From what is left, in another region.
    let mut shop = Shop::at(TOWN, 1_000, &[]);
    shop.lay(1, 10);
    shop.fill(PLENTY, 0);
    let units: i64 = shop.buy().iter().map(|sale| sale.0).sum();
    assert!(units > 0);
    let place = Host::Place(shop.market as i32);
    assert_eq!(used(&shop.sim, place), ale(&shop.sim, units, 1500));

    // From the shelf like any other, at home.
    let mut shop = Shop::at(HOME, 1_000, &[]);
    shop.lay(1, 1_000);
    shop.fill(PLENTY, 0);
    shop_for_the_week(&mut shop);
    let units: i64 = shop.bought().iter().map(|sale| sale.qty).sum();
    assert!(units > 0);
    let place = Host::Place(shop.market as i32);
    assert_eq!(used(&shop.sim, place), ale(&shop.sim, units, 1500));
}

#[test]
fn a_house_counts_a_name_too() {
    let mut house = House::at(WorldLevel::Village);
    house.offer("ale", [(1_000, 0); 4]);
    let guild = guilds(&mut house.sim)[1];
    let mark = Some(seal(&mut house.sim, guild));
    let (market, good) = (house.market, item(&house.sim, "ale", High));
    lay(&mut house.sim, market, good, 3, mark);
    lay(&mut house.sim, market, good, 2, None);
    house.fill(100_000);
    house.spend(100_000);
    let all = ale(&house.sim, 3, 1500) + ale(&house.sim, 2, 1000);
    assert_eq!(used(&house.sim, Host::House(house.node)), all);
}

/// A lost name takes its seals along; a mark that is left says nothing.
#[test]
fn an_expired_name_counts_as_none() {
    let mut shop = Shop::at(HOME, 1_000, &[]);
    shop.lay(1, 1_000);
    let world = &mut shop.sim.context_mut().world;
    world.get_mut::<GuildBooks>().names[0].lost = 0;
    shop.fill(PLENTY, 0);
    shop_for_the_week(&mut shop);
    let units: i64 = shop.bought().iter().map(|sale| sale.qty).sum();
    assert!(units > 0);
    let place = Host::Place(shop.market as i32);
    assert_eq!(used(&shop.sim, place), ale(&shop.sim, units, 1000));
}

#[test]
fn a_house_counts_its_purchases() {
    let mut house = House::at(WorldLevel::City);
    house.offer("ale", [(10, 0), (10, 3), (10, 4), (10, 0)]);
    house.offer("luneth_silk", [(10, 0), (10, 0), (10, 0), (10, 2)]);
    house.fill(10_000);
    assert_eq!(house.spend(10_000), 90, "all of it");
    let silk = item(&house.sim, "luneth_silk", Best);
    let silk = shown(&house.sim.context().services.database, silk, 2, 1000);
    let own = row(&house.sim, Host::House(house.node));
    assert!(silk > 0);
    assert_eq!((own.used, own.lasting), (ale(&house.sim, 4, 1000), silk));
    let people = Host::Place(house.node);
    assert_eq!(row(&house.sim, people), Row::default(), "not its people");
}

#[test]
fn the_king_is_house_and_crown_together() {
    let mut show = Show::new();
    let plate = show.good("argen_plate", Mid).id;
    let database = &mut show.sim.context_mut().services.database;
    Arc::make_mut(database).goods[plate.0 as usize].base_price = 200;
    let ctx = show.sim.context();
    let nodes = ctx.services.get::<NodeTable>();
    let king = nodes.level_start(WorldLevel::Nation) + 1;
    let nation = ctx.services.get::<NodeBanks>().nation_index(nodes, king);
    assert_eq!(nation, 1);
    assert_eq!(show.keeps(Holder::Noble(king), "argen_plate", Mid, 3), 600);
    assert_eq!(
        show.keeps(Holder::Crown(nation), "argen_plate", Mid, 2),
        400
    );
    show.keeps(Holder::State(nation), "argen_plate", Mid, 50);
    assert_eq!(show.figure(Host::House(king)), 250);
    assert_eq!(show.figure(Host::House(king - 1)), 0, "another king");
}

#[test]
fn jewellery_counts_once() {
    let mut shop = Shop::at(TOWN, 1_000, &[]);
    let (market, good) = (shop.market, item(&shop.sim, "solith_jewellery", High));
    let worth_of = |sim: &Simulation| {
        let ctx = sim.context();
        let homes = Holder::Households(market as i32);
        base_worth(&ctx.world, &ctx.services.database, homes)
    };
    let before = worth_of(&shop.sim);
    lay(&mut shop.sim, market, good, 1_000, None);
    let markets = shop.sim.context_mut().world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(market, good).unwrap();
    markets.price[cell] = 100;
    shop.fill(PLENTY, 0);
    shop_for_the_week(&mut shop);

    let place = Host::Place(market as i32);
    let kept = worth_of(&shop.sim);
    assert!(kept > before, "bought");
    assert_eq!(row(&shop.sim, place), Row::default());
    let ctx = shop.sim.context();
    let part = ctx.services.database.config.splendour.treasure_permille;
    let shown = figure(&ctx.world, &ctx.services, place);
    assert_eq!(shown, (kept * part + 500) / 1000);
}

#[test]
fn guilds_banks_wholesalers_and_state_enterprises_stay_at_zero() {
    let mut sim = build_sample(&[]);
    for _ in 0..3 {
        sim.step().unwrap();
    }
    let books = sim.world().get::<Splendour>();
    assert!(books.places.iter().any(|row| row.sum > 0), "people buy");
    let groups = sim.world().get::<GroupTable>();
    let kinds = [
        KIND_GUILD,
        KIND_POSTAL_BANK,
        KIND_TRADE_BANK,
        KIND_WHOLESALER,
        KIND_STATE_ENTERPRISE,
    ];
    for kind in kinds {
        let mut own = (0..groups.count()).filter(|&g| groups.kind[g] == kind);
        assert!(own.all(|g| books.row(Host::Owner(g as i32)) == Row::default()));
    }
}

/// What a place that bought nothing before shows when each of its purchases in the books of these
/// weeks counts once.
fn booked(sim: &Simulation, place: i32, first: i32) -> (i64, i64) {
    let db = &sim.context().services.database;
    let rules = &db.config.splendour;
    let (mut used, mut lasting) = (0, 0);
    for week in first..sim.turn() {
        for sale in purchases(sim, place).filter(|sale| sale.turn == week) {
            let tags = db.good(GoodId(sale.good)).tags;
            if tags.has(GoodTags::TREASURE) || !shows(db, sale.good) {
                continue;
            }
            let shown = shown(db, sale.good, sale.qty, 1000);
            *(if tags.has(GoodTags::LASTING) {
                &mut lasting
            } else {
                &mut used
            }) += shown;
        }
        used = faded(used, rules.used_weeks);
        lasting = faded(lasting, rules.lasting_weeks);
    }
    (used, lasting)
}

/// Households get a fine good they ordered; everything they buy in these weeks counts, at its sale.
fn assert_ordered_goods_show(
    mut town: Town,
    (node, good): (i32, i32),
    brought: fn(Account) -> bool,
) {
    let first = town.sim.turn();
    let place = Account::Households(node).node(town.sim.world());
    assert_eq!(row(&town.sim, Host::Place(place)), Row::default());
    town.payments();
    let ordered = purchases(&town.sim, place).any(|sale| sale.good == good && brought(sale.seller));
    assert!(ordered && shows(&town.sim.context().services.database, good));
    let own = row(&town.sim, Host::Place(place));
    let booked = booked(&town.sim, place, first);
    assert_eq!((own.used, own.lasting), booked);
}

/// The city sells the good in fine grade.
pub(crate) fn refine(sim: &mut Simulation, city: i32, good: i32, units: i32) -> i32 {
    let (from, fine) = (city as usize, fine(good));
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    let cells = [good, fine].map(|good| markets.try_find_cell(from, good).expect("a shelf"));
    markets.price[cells[1]] = markets.price[cells[0]];
    clear_market_cell(markets, cells[1]);
    set_market_offer(sim, cells[1], units);
    fine
}

pub(crate) fn terms(sim: &Simulation) -> (i64, i64) {
    let q = sim.world().get::<RequestBoard>().requests()[0];
    (q.open, q.reward)
}

#[test]
fn what_a_merchant_brings_shows() {
    let mut s = requests_merchants::scene(&[], 4_000, true);
    let good = refine(&mut s.sim, s.source, s.good, 5_000);
    let terms = terms(&s.sim);
    let town = Town::ordering_good(s.sim, s.f, good, terms);
    assert_ordered_goods_show(town, (s.node, good), |seller| {
        matches!(seller, Account::Merchant(_))
    });
}

#[test]
fn what_a_flow_brings_shows() {
    let mut s = requests_aggregate::scene(&[], 20, 60, 1, 1);
    let node = s.sim.world().get::<RequestBoard>().requests()[0].node;
    let services = &s.sim.context().services;
    let (nodes, roads) = (services.get::<NodeTable>(), services.get::<RoadDistances>());
    let near = roads.within(node, 3).iter().map(|&(place, _)| place);
    let mut cities = near.filter(|&n| n != node && nodes.level_of(n) == WorldLevel::City);
    let city = cities.next().expect("a city near by");
    let agents = s.sim.world().get::<AgentTable>();
    let idle = (0..agents.count()).find(|&a| agents.mode[a] == MODE_AUTOMATED);
    requests_aggregate::idle_groups(&mut s.sim, &[idle.unwrap()], city);
    let good = refine(&mut s.sim, city, s.good, 60);
    let terms = terms(&s.sim);
    let town = Town::ordering_good(s.sim, s.f, good, terms);
    assert_ordered_goods_show(town, (node, good), |_| true);
}

#[test]
fn what_the_player_brings_shows() {
    let mut s = requests_player::scene(0, false);
    let (good, units) = (fine(s.good), requests_player::UNITS);
    let world = &mut s.sim.context_mut().world;
    world.get_mut::<FacilityTable>().level.fill(0); // no maker fills the order first
    world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, good, units as i32);
    let terms = terms(&s.sim);
    let mut town = Town::ordering_good(s.sim, s.f, good, terms);
    let take = PlayerCommand::TakeRequest {
        request: request_id(Poster::Town(s.node), good),
        quantity: units,
    };
    town.sim.queue(take.into_command());
    assert_ordered_goods_show(town, (s.node, good), |seller| {
        matches!(seller, Account::Player(_))
    });
}

/// Of a maker's output for the order, what is fine.
#[test]
fn what_a_maker_brings_shows() {
    let mut works = Works::making(|db, base| shows(db, fine(GoodId::from(base, Mid).0)));
    let better = fine(works.good);
    works.order(30, 100_000);
    works.week_of(&[(works.good, 10), (better, 5)]);
    let place = Host::Place(works.node);
    let db = &works.sim.context().services.database;
    let own = row(&works.sim, place);
    assert_eq!(own.used + own.lasting, shown(db, better, 5, 1000));
}

/// Fine pots from the cart of a merchant who is at home, before it comes to a shelf.
#[test]
fn what_is_sold_at_the_door_shows() {
    let mut s = requests_merchants::scene(&["merchants.weigh_sales,0"], 1_000, false);
    let (home, good) = (s.source as usize, item(&s.sim, "pottery", High));
    let place = Account::Households(s.source).node(s.sim.world());
    let turn = s.sim.turn();
    let ctx = s.sim.context_mut();
    withdraw_facility(&mut ctx.world, &mut ctx.events, turn, s.f);
    let world = &mut ctx.world;
    let cash = world.get_mut::<HouseholdCash>();
    cash.home_grown.fill(0);
    cash.cash[place as usize] = PLENTY;
    let markets = world.get_mut::<MarketStore>();
    markets.good_base_demand[good as usize] = 400;
    let cell = markets.try_find_cell(home, good).expect("a shelf");
    clear_market_cell(markets, cell);
    let cart = merchant_holder(s.a as i32);
    names::load(world, (cart, good), (5, None), 1);
    MerchantSystem::default()
        .execute(s.sim.context_mut())
        .unwrap();

    let merchant = Account::Merchant(s.a as i32);
    let sales = purchases(&s.sim, place).filter(|sale| sale.seller == merchant);
    let units: i64 = sales.map(|sale| sale.qty).sum();
    assert!(units > 0, "sold at the door");
    let db = &s.sim.context().services.database;
    let own = row(&s.sim, Host::Place(place));
    assert_eq!(own.lasting, shown(db, good, units, 1000));
}
