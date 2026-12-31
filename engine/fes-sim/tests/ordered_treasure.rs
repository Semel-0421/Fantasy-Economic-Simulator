//! Treasure that the households of a place ordered joins what they keep, as a purchase off the
//! shelf does (metals design W2), whoever brings it.
use crate::common::{clear_market_cell, coin_gap};
use crate::makers_answer::Works;
use crate::order_tax::Town;
use crate::splendour_hosts::{item, refine, terms};
use crate::{requests_aggregate, requests_merchants, requests_player};

use fes_core::QualityGrade::{High, Mid};
use fes_core::{GoodId, WorldLevel};
use fes_data::defs::GoodTags;
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::facilities::MODE_AUTOMATED;
use fes_sim::agents::requests::settle::{deliver_to_poster, land_flights, sweep};
use fes_sim::agents::requests::{request_id, Flight, Poster, RequestBoard};
use fes_sim::agents::{AgentTable, FacilityTable};
use fes_sim::economy::treasure::Treasure;
use fes_sim::economy::MarketStore;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::testing::requests::bought_on_shelf;
use fes_sim::world::{NodeTable, RoadDistances};
use fes_sim::{PlayerCommand, Simulation};

/// The households of a place and the treasure they ordered.
#[derive(Clone, Copy)]
struct Homes {
    node: i32,
    good: i32,
}

/// Units of the good: laid by, on the shelf in the households' name, on it as bought goods.
#[derive(Debug, PartialEq, Eq)]
struct Held {
    laid_by: i64,
    on_shelf: i32,
    traced: Option<i64>,
}

impl Homes {
    fn account(&self, sim: &Simulation) -> Account {
        Account::Households(Account::Households(self.node).node(sim.world()))
    }

    fn cell(&self, sim: &Simulation) -> usize {
        let markets = sim.world().get::<MarketStore>();
        markets
            .try_find_cell(self.node as usize, self.good)
            .unwrap()
    }

    fn held(&self, sim: &Simulation) -> Held {
        let (world, cell) = (sim.world(), self.cell(sim));
        let treasure = world.get::<Treasure>();
        let i = treasure.items.binary_search(&self.good).expect("treasure");
        let markets = world.get::<MarketStore>();
        Held {
            laid_by: treasure.household[self.node as usize * treasure.items.len() + i],
            on_shelf: markets.owned_by(cell, self.account(sim)),
            traced: bought_on_shelf(world, cell),
        }
    }

    /// Units a seller got coins for.
    fn bought(&self, sim: &Simulation, is_seller: impl Fn(Account) -> bool) -> i64 {
        let own = (self.account(sim), self.good);
        let sales = sim.world().journal.goods().iter();
        let sales = sales.filter(|sale| (sale.buyer, sale.good) == own && is_seller(sale.seller));
        sales.map(|sale| sale.qty).sum()
    }

    fn under_way(&self, sim: &Simulation) -> Vec<Flight> {
        let flights = sim.world().get::<RequestBoard>().flights().iter();
        let own = (Poster::Town(self.node), self.good);
        let own = flights.filter(|flight| (flight.poster, flight.good) == own);
        own.copied().collect()
    }

    /// All they bought is laid by, but for what is still on the road, and none of it is on a shelf.
    fn assert_laid_by(&self, sim: &Simulation) {
        let on_the_road: i64 = self.under_way(sim).iter().map(|flight| flight.qty).sum();
        let laid_by = self.bought(sim, |_| true) - on_the_road;
        let only = Held {
            laid_by,
            on_shelf: 0,
            traced: None,
        };
        assert_eq!(self.held(sim), only);
    }

    /// Leaves no room for a single unit more on their shelf.
    fn fill_shelf(&self, sim: &mut Simulation) {
        let cell = self.cell(sim);
        let markets = sim.context_mut().world.get_mut::<MarketStore>();
        clear_market_cell(markets, cell);
        let room = markets.consign_room(cell);
        assert!(markets.consign_owned(cell, Account::Merchant(0), room));
        assert_eq!(markets.consign_room(cell), 0);
    }
}

fn merchant_scene() -> (Town, Homes) {
    let mut s = requests_merchants::scene(&[], 4_000, true);
    let argen = item(&s.sim, "argen", Mid);
    let good = refine(&mut s.sim, s.source, argen, 5_000);
    let homes = Homes { node: s.node, good };
    let terms = terms(&s.sim);
    (Town::ordering_good(s.sim, s.f, good, terms), homes)
}

/// Households whose order a flow of a city within these roads answers.
fn flow_scene() -> (Town, Homes) {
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
    let argen = item(&s.sim, "argen", Mid);
    let good = refine(&mut s.sim, city, argen, 60);
    let terms = terms(&s.sim);
    let town = Town::ordering_good(s.sim, s.f, good, terms);
    (town, Homes { node, good })
}

/// The player at the place with what it ordered in the cart.
fn player_scene() -> (Town, Homes) {
    let mut s = requests_player::scene(0, false);
    let (good, units) = (item(&s.sim, "argen", High), requests_player::UNITS);
    let world = &mut s.sim.context_mut().world;
    world.get_mut::<FacilityTable>().level.fill(0); // no maker fills the order first
    let cart = world.get_mut::<CargoTable>();
    cart.change(PLAYER_CART, good, units as i32);
    let homes = Homes { node: s.node, good };
    let terms = terms(&s.sim);
    let mut town = Town::ordering_good(s.sim, s.f, good, terms);
    let take = PlayerCommand::TakeRequest {
        request: request_id(Poster::Town(s.node), good),
        quantity: units,
    };
    town.sim.queue(take.into_command());
    (town, homes)
}

fn maker_scene() -> (Works, Homes) {
    let mut works = Works::making(|db, base| {
        let good = db.good(GoodId::from(base, Mid));
        good.tags.has(GoodTags::TREASURE)
    });
    let homes = Homes {
        node: works.node,
        good: works.good,
    };
    let payer = homes.account(&works.sim);
    let world = &mut works.sim.context_mut().world;
    let kind = TransferKind::Seeding;
    transfer(world, Account::Genesis, payer, 3_000_000, kind);
    (works, homes)
}

#[test]
fn what_a_merchant_brings_is_laid_by() {
    let (mut town, homes) = merchant_scene();
    town.payments();
    let brought = homes.bought(&town.sim, |seller| matches!(seller, Account::Merchant(_)));
    assert_eq!(brought, requests_merchants::UNITS);
    homes.assert_laid_by(&town.sim);
}

#[test]
fn what_a_flow_brings_is_laid_by_when_it_lands() {
    let (mut town, homes) = flow_scene();
    town.payments();
    assert!(!homes.under_way(&town.sim).is_empty(), "on the road");
    homes.assert_laid_by(&town.sim);
    while !homes.under_way(&town.sim).is_empty() {
        town.sim.step().unwrap();
        homes.assert_laid_by(&town.sim);
    }
    assert!(homes.held(&town.sim).laid_by > 0);
}

#[test]
fn what_the_player_brings_is_laid_by() {
    let (mut town, homes) = player_scene();
    town.payments();
    let brought = homes.bought(&town.sim, |seller| matches!(seller, Account::Player(_)));
    assert_eq!(brought, requests_player::UNITS);
    homes.assert_laid_by(&town.sim);
}

#[test]
fn what_a_maker_brings_is_laid_by() {
    let (mut works, homes) = maker_scene();
    works.order(30, 100_000);
    works.week_of(&[(works.good, 10)]);
    assert_eq!(homes.bought(&works.sim, |_| true), 10);
    homes.assert_laid_by(&works.sim);
}

/// The households paid for a flight when it set off.
#[test]
fn a_flight_joins_the_treasure_of_an_order_that_was_closed_on_the_way() {
    let (mut town, homes) = flow_scene();
    town.payments();
    let gap = coin_gap(&town.sim);
    let flights = homes.under_way(&town.sim);
    let (last, units) = flights.iter().fold((0, 0), |(last, units), flight| {
        (last.max(flight.arrives), units + flight.qty)
    });
    assert!(units > 0);
    homes.fill_shelf(&mut town.sim);
    let before = homes.held(&town.sim).laid_by;
    let ctx = town.sim.context_mut();
    let own = |board: &RequestBoard| board.find(Poster::Town(homes.node), homes.good);
    let board = ctx.world.get_mut::<RequestBoard>();
    let order = own(board).expect("the rest is open");
    board.set_deadline(order, last - 1);
    sweep(&mut ctx.world, &mut ctx.events, last);
    assert_eq!(own(ctx.world.get()), None, "closed");
    land_flights(ctx, last);
    assert!(homes.under_way(&town.sim).is_empty());
    let after = homes.held(&town.sim);
    assert_eq!((after.laid_by - before, after.on_shelf), (units, 0));
    assert_eq!(coin_gap(&town.sim), gap, "coins stay");
}

#[test]
fn a_full_shelf_holds_no_treasure_back() {
    let (mut works, homes) = maker_scene();
    works.order(30, 100);
    homes.fill_shelf(&mut works.sim);
    let done = deliver_to_poster(&mut works.sim.context_mut().world, 0, 12);
    assert_eq!((done.units, done.coins, done.overflow), (12, 1_200, 0));
    let held = homes.held(&works.sim);
    assert_eq!((held.laid_by, held.on_shelf), (12, 0));
}

#[test]
fn one_and_eight_workers_lay_by_the_same() {
    let after = |workers: usize| {
        let (mut town, _) = merchant_scene();
        town.sim.set_workers(workers);
        town.payments();
        town.sim.world_hash()
    };
    assert_eq!(after(1), after(8));
}
