//! Every entry of the board pays more than the prices around it (design of the regional guilds
//! 8.3, RB5 and RB9): the least reward, topping up, and goods bought where the same good is on
//! order, which fill nothing.
use crate::requests_aggregate as flows;
use crate::requests_merchants as groups;
use crate::requests_player as player;
use crate::requests_post::{one_input_facility, posting_sample, price_outputs};
use crate::{common, common::build_written_roads};

use fes_core::{GoodId, QualityGrade};
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::nobles::NobleState;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::requests::least::{best_price_around, least_reward, open_entry};
use fes_sim::agents::requests::player::{refusal, PLAYER_GROUP};
use fes_sim::agents::requests::settle::{deliver_to_poster, withdraw_facility};
use fes_sim::agents::requests::{NewRequest, Poster, Request, RequestBoard, RequestSystem};
use fes_sim::agents::{FacilityTable, MerchantSystem};
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::testing::requests::post_funded;
use fes_sim::world::{NodeTable, RouteTable};
use fes_sim::{CommandResult, PlayerCommand, SimClock, Simulation, System};

const CITY: &str = "aur_n1_r2_c1";
const ACROSS: &str = "bor_n1_r1_c2";
/// Rewards that only the least reward moves.
const NO_RISE: [&str; 2] = [
    "facility.dividend_permille,0",
    "request.weekly_rise_permille,0",
];
const REWARD: i64 = 2_000;
const NEIGHBOUR: i64 = 70_000;

fn new_entry(sim: &Simulation, poster: Poster, node: i32, good: i32) -> NewRequest {
    let turn = sim.context().turn();
    NewRequest {
        poster,
        node,
        good,
        min_grade: GoodId(good).grade(),
        quantity: 100,
        reward: REWARD,
        posted: turn,
        deadline: turn + 30,
    }
}

fn entry(sim: &Simulation, r: usize) -> Request {
    sim.world().get::<RequestBoard>().requests()[r]
}

fn price(sim: &mut Simulation, node: i32, good: i32, coins: i64) {
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    let cell = markets.try_find_cell(node as usize, good).expect("a cell");
    markets.price[cell] = coins as i32;
}

/// The ends of the land ways out of a place that trade the good.
pub(crate) fn neighbours(sim: &Simulation, node: i32, good: i32) -> Vec<i32> {
    let routes = sim.context().services.get::<RouteTable>();
    let markets = sim.world().get::<MarketStore>();
    let ways = routes.out_of(node as usize).iter().map(|&w| w as usize);
    let mut ends: Vec<i32> = ways
        .filter(|&w| !routes.is_water(w))
        .map(|w| routes.to[w])
        .filter(|&n| markets.try_find_cell(n as usize, good).is_some())
        .collect();
    ends.sort_unstable();
    ends.dedup();
    ends
}

fn around(sim: &Simulation, node: i32, good: i32) -> (Option<i64>, Option<i64>) {
    let ctx = sim.context();
    let (markets, routes) = (ctx.world.get::<MarketStore>(), ctx.services.get());
    (
        best_price_around(markets, routes, node, good),
        least_reward(&ctx.services.database, markets, routes, node, good),
    )
}

/// One week of the board alone.
fn board_week(sim: &mut Simulation) {
    let ctx = sim.context_mut();
    RequestSystem::default().execute(ctx).expect("requests");
}

#[test]
fn the_reward_starts_above_the_dearest_market_around() {
    let mut sim = build_written_roads(&[]);
    let nodes = sim.context().services.get::<NodeTable>();
    let [city, across] = [CITY, ACROSS].map(|key| nodes.try_find(key).expect("a place").0);
    let goods = sim.world().get::<MarketStore>().good_weight.len() as i32;
    let trades = |sim: &Simulation, node: i32, good: i32| {
        let markets = sim.world().get::<MarketStore>();
        markets.try_find_cell(node as usize, good).is_some()
    };
    let good = (0..goods)
        .find(|&g| {
            let both = trades(&sim, city, g) && trades(&sim, across, g);
            both && neighbours(&sim, city, g).len() > 1
        })
        .expect("a good traded all around");
    price(&mut sim, city, good, 1_400);
    price(&mut sim, across, good, 9_000);
    for (n, node) in neighbours(&sim, city, good).into_iter().enumerate() {
        price(&mut sim, node, good, if n == 0 { 1_800 } else { 1_600 });
    }
    assert_eq!(around(&sim, city, good), (Some(1_800), Some(1_980)));
}

#[test]
fn a_market_without_the_good_is_skipped() {
    let mut sim = build_written_roads(&[]);
    let nodes = sim.context().services.get::<NodeTable>().count() as i32;
    let markets = sim.world().get::<MarketStore>();
    let goods = markets.good_weight.len() as i32;
    let trades = |n: i32, g: i32| markets.try_find_cell(n as usize, g).is_some();
    let routes = sim.context().services.get::<RouteTable>();
    let a_neighbour_lacks = |n: i32, g: i32| {
        let ways = routes.out_of(n as usize).iter().map(|&w| w as usize);
        ways.filter(|&w| !routes.is_water(w))
            .any(|w| !trades(routes.to[w], g))
    };
    let (node, good, around_it) = (0..nodes)
        .flat_map(|n| (0..goods).map(move |g| (n, g)))
        .filter(|&(n, g)| !trades(n, g) && a_neighbour_lacks(n, g))
        .map(|(n, g)| (n, g, neighbours(&sim, n, g)))
        .find(|(.., ends)| ends.len() > 1)
        .expect("a place without the good beside some with it and some without");
    let continent = (0..nodes)
        .find(|&n| (0..goods).all(|g| !trades(n, g)) && routes.out_of(n as usize).is_empty())
        .expect("a node without a market or a way");
    for (n, place) in around_it.into_iter().enumerate() {
        price(&mut sim, place, good, if n == 0 { 1_800 } else { 1_600 });
    }
    assert_eq!(around(&sim, node, good), (Some(1_800), Some(1_980)));
    assert_eq!(around(&sim, continent, good), (None, None));
}

/// A facility with one input whose place has a land neighbour that trades the input, every price
/// around at 1,000, and an entry of 100 units at 2,000.
fn facility_entry(rows: &[&str]) -> (Simulation, usize, usize, i32, i32) {
    let mut sim = posting_sample(rows);
    let (f, _, good, _) = one_input_facility(&sim);
    let facilities = sim.context_mut().world.get_mut::<FacilityTable>();
    let node = facilities.node[f];
    facilities.cash[f] = 1_000_000_000;
    let beside = neighbours(&sim, node, good);
    for &place in beside.iter().chain([&node]) {
        price(&mut sim, place, good, 1_000);
    }
    let new = new_entry(&sim, Poster::Facility(f as i32), node, good);
    let world = &mut sim.context_mut().world;
    let r = post_funded(world, new, Account::Facility(f as i32));
    (sim, f, r, good, beside[0])
}

#[test]
fn a_taken_part_holds_the_reward() {
    let (mut sim, _, r, good, beside) = facility_entry(&NO_RISE);
    let node = entry(&sim, r).node;
    let board = sim.context_mut().world.get_mut::<RequestBoard>();
    assert!(board.take_lot(r, PLAYER_GROUP, 5, 0, 0));
    price(&mut sim, beside, good, NEIGHBOUR);
    board_week(&mut sim);
    assert_eq!(entry(&sim, r).reward, REWARD, "the taker judged it so");

    let world = &mut sim.context_mut().world;
    assert_eq!(deliver_to_poster(world, r, 5).units, 5);
    world.get_mut::<RequestBoard>().end_lot(PLAYER_GROUP, 5, 0);
    board_week(&mut sim);
    let q = entry(&sim, r);
    assert_eq!(Some(q.reward), around(&sim, node, good).1);
    assert_eq!(q.reward, NEIGHBOUR * 11 / 10);
    assert_eq!(q.escrow, q.reward * q.open);
}

#[test]
fn the_ceiling_gives_way_to_the_least_reward() {
    let mut rows = vec!["request.weekly_rise_permille,50"];
    rows.extend(&NO_RISE[..1]);
    let (mut sim, f, r, good, beside) = facility_entry(&rows);
    let node = entry(&sim, r).node;
    // The outputs are worth nothing: the break-even is under the prices around.
    price_outputs(&mut sim, f, 1);
    // Twice the anchor is the most a town offers on its own account.
    let base = sim.world().get::<MarketStore>().good_base_price[good as usize];
    assert!(i64::from(base) * 4 < NEIGHBOUR);
    let new = new_entry(&sim, Poster::Town(node), node, good);
    let world = &mut sim.context_mut().world;
    world.get_mut::<NobleState>().cash[node as usize] = 1_000_000_000;
    let town = post_funded(world, new, Account::Noble(node));
    for dearest in [NEIGHBOUR, NEIGHBOUR * 2] {
        price(&mut sim, beside, good, dearest);
        board_week(&mut sim);
        for (r, who) in [(r, "the facility"), (town, "the place")] {
            let q = entry(&sim, r);
            assert_eq!(q.reward, dearest * 11 / 10, "{who}");
            assert_eq!(q.escrow, q.reward * q.open, "{who}");
        }
    }
}

#[test]
fn an_entry_whose_poster_cannot_pay_more_gives_up_units() {
    let (mut sim, f, r, good, beside) = facility_entry(&NO_RISE);
    // Nothing above the upkeep floor.
    sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = 0;
    price(&mut sim, beside, good, 2_400);
    board_week(&mut sim);
    let q = entry(&sim, r);
    assert_eq!((q.open, q.reward, q.escrow), (75, 2_640, 198_000));
    let cash = |sim: &Simulation| sim.world().get::<FacilityTable>().cash[f];
    assert_eq!(cash(&sim), 2_000, "what buys no unit goes back");
    // One unit costs more than all of it: the entry ends.
    price(&mut sim, beside, good, 500_000);
    board_week(&mut sim);
    assert_eq!(cash(&sim), 200_000);
    assert!(entry(&sim, r).closed);
}

#[test]
fn an_entry_without_coins_cannot_be_made() {
    let mut sim = posting_sample(&NO_RISE);
    let (f, _, good, _) = one_input_facility(&sim);
    let node = sim.world().get::<FacilityTable>().node[f];
    let payer = Account::Facility(f as i32);
    sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = 1_999;
    let new = NewRequest {
        reward: 20,
        ..new_entry(&sim, Poster::Facility(f as i32), node, good)
    };
    let free = NewRequest { reward: 0, ..new };
    let empty = NewRequest { quantity: 0, ..new };
    let small = NewRequest {
        quantity: 99,
        ..new
    };
    let before = sim.save();
    let ctx = sim.context_mut();
    let (world, services) = (&mut ctx.world, &ctx.services);
    for (new, paid, why) in [
        (new, vec![], "nobody pays"),
        (new, vec![(payer, 1_999)], "one coin short"),
        (new, vec![(payer, 2_001)], "one coin over"),
        (new, vec![(payer, 2_000)], "the payer has 1,999"),
        (new, vec![(payer, 2_010), (payer, -10)], "a payment back"),
        (free, vec![(payer, 0)], "no reward"),
        (empty, vec![(payer, 0)], "no units"),
    ] {
        assert_eq!(open_entry(world, services, new, &paid), None, "{why}");
    }
    assert_eq!(sim.save(), before, "nothing moved");
    let ctx = sim.context_mut();
    let (world, services) = (&mut ctx.world, &ctx.services);
    let r = open_entry(world, services, small, &[(payer, 1_980)]).expect("a paid entry");
    assert_eq!(world.get::<FacilityTable>().cash[f], 19);
    world.get_mut::<FacilityTable>().cash[f] = 5_000;
    let again = open_entry(world, services, small, &[(payer, 1_980)]);
    assert_eq!(again, None, "one entry a poster and good");
    assert_eq!(world.get::<FacilityTable>().cash[f], 5_000);
    assert_eq!(entry(&sim, r).escrow, 1_980);
}

/// The place orders the good, in another grade than `good`.
pub(crate) fn want(sim: &mut Simulation, node: i32, good: i32) {
    let base = good / QualityGrade::COUNT as i32 * QualityGrade::COUNT as i32;
    let other = (base..base + QualityGrade::COUNT as i32).find(|&g| g != good);
    let new = new_entry(sim, Poster::Town(node), node, other.unwrap());
    post_funded(&mut sim.context_mut().world, new, Account::Noble(node));
}

#[test]
fn goods_bought_where_the_good_is_on_order_fill_nothing() {
    let own_market = (false, false, false);
    let hungry = (true, true, false);
    let content = (true, false, true);
    for (far, on_order, taken) in [own_market, hungry, content] {
        let mut s = groups::scene(&[], 4_000, far);
        if on_order {
            want(&mut s.sim, s.source, s.good);
        }
        MerchantSystem::default().run_detailed(s.sim.context_mut());
        let board = s.sim.world().get::<RequestBoard>();
        let holds = board.lot_of(s.a as i32).is_some();
        assert_eq!(holds, taken, "a group, far {far}, on order {on_order}");
    }
    for on_order in [true, false] {
        let mut s = flows::scene(&[], 20, 50, 1, 1);
        if on_order {
            want(&mut s.sim, s.source, s.good);
        }
        s.sim.step().expect("step");
        assert_eq!(flows::in_flight(&s) == 0, on_order, "a flow");
    }
}

/// The player stands at `node` and buys `units` there.
pub(crate) fn buy(s: &mut player::Scene, node: i32, units: i32) {
    let markets = s.sim.world().get::<MarketStore>();
    let cell = markets.try_find_cell(node as usize, s.good).unwrap();
    common::set_market_offer(&mut s.sim, cell, units);
    let continent = s.sim.context().services.get::<NodeTable>().continent[node as usize];
    let world = &mut s.sim.context_mut().world;
    let p = world.get_mut::<PlayerState>();
    p.node = node;
    p.coins[continent as usize] += 1_000_000;
    let command = PlayerCommand::BuyGoods {
        good: s.good,
        quantity: units,
        pay_from_deposit: false,
    };
    let command = command.into_command();
    assert_eq!(command.validate(s.sim.context()), CommandResult::Ok);
    command.apply(s.sim.context_mut());
    s.sim.context_mut().world.get_mut::<PlayerState>().node = s.node;
}

pub(crate) fn in_cart(s: &player::Scene) -> i32 {
    let cargo = s.sim.world().get::<CargoTable>();
    cargo.quantity_of(PLAYER_CART, s.good)
}

/// The player holds a lot of the facility's request, with `have` units from elsewhere.
pub(crate) fn lot_scene(have: i32) -> (player::Scene, i32) {
    let mut s = player::scene(have, false);
    let away = neighbours(&s.sim, s.node, s.good)[0];
    let board = s.sim.context_mut().world.get_mut::<RequestBoard>();
    let r = board.find(Poster::Facility(s.f as i32), s.good).unwrap();
    assert!(board.take_lot(r, PLAYER_GROUP, player::UNITS, 0, 0));
    (s, away)
}

pub(crate) fn deliver(s: &mut player::Scene) {
    let turn = s.sim.context().turn();
    let ctx = s.sim.context_mut();
    fes_sim::agents::requests::player::deliver_player_lot(&mut ctx.world, &ctx.services, turn);
}

pub(crate) fn why(s: &player::Scene) -> Option<&'static str> {
    refusal(s.sim.world(), s.sim.context().turn())
}

#[test]
fn the_players_goods_from_a_place_that_wants_them_fill_nothing() {
    let units = player::UNITS as i32;
    for at_home in [true, false] {
        let (mut s, away) = lot_scene(0);
        if !at_home {
            want(&mut s.sim, away, s.good);
        }
        let place = if at_home { s.node } else { away };
        buy(&mut s, place, units);
        assert_eq!(in_cart(&s), units);
        deliver(&mut s);
        assert_eq!(in_cart(&s), units, "at home {at_home}");
        assert_eq!(
            why(&s),
            Some("Goods bought where they were on order do not fill a request.")
        );
    }
}

#[test]
fn goods_bought_before_the_order_still_fill() {
    let units = player::UNITS as i32;
    let (mut s, away) = lot_scene(0);
    buy(&mut s, away, units);
    want(&mut s.sim, away, s.good);
    // Later goods of the same place, bought while it orders them, stay in the cart.
    buy(&mut s, away, 3);
    assert_eq!(why(&s), None);
    deliver(&mut s);
    assert_eq!(in_cart(&s), 3);
    let board = s.sim.world().get::<RequestBoard>();
    assert!(board.player_lot().is_none(), "delivered");
}

/// The coins of the houses that pay for entries, in their purses and on the board.
fn payers_coins(sim: &Simulation, houses: [i32; 2]) -> [i64; 2] {
    let purses = &sim.world().get::<NobleState>().cash;
    let board = sim.world().get::<RequestBoard>().requests();
    houses.map(|house| {
        let held = board.iter().filter(|q| q.payer == house);
        purses[house as usize] + held.map(|q| q.escrow - q.purse_part).sum::<i64>()
    })
}

#[test]
fn two_hungry_neighbours_lose_no_coins_to_carriers() {
    let mut s = groups::scene(&[], 4_000, true);
    let (home, away, good) = (s.node, s.source, s.good);
    let (f, turn) = (s.f, s.sim.context().turn());
    let ctx = s.sim.context_mut();
    withdraw_facility(&mut ctx.world, &mut ctx.events, turn, f);
    let own = ctx
        .world
        .get::<MarketStore>()
        .try_find_cell(home as usize, good);
    common::set_market_offer(&mut s.sim, own.unwrap(), 5_000);
    price(&mut s.sim, home, good, 4 * s.price);
    for node in [home, away] {
        let nobles = s.sim.context_mut().world.get_mut::<NobleState>();
        nobles.cash[node as usize] = 1_000_000_000;
        let new = new_entry(&s.sim, Poster::Town(node), node, good);
        let world = &mut s.sim.context_mut().world;
        post_funded(world, new, Account::Noble(node));
    }
    let opening = payers_coins(&s.sim, [home, away]);
    let mut merchants = MerchantSystem::default();
    for _ in 0..12 {
        board_week(&mut s.sim);
        merchants.run_detailed(s.sim.context_mut());
        s.sim.context_mut().world.get_mut::<SimClock>().turn += 1;
    }
    assert_eq!(payers_coins(&s.sim, [home, away]), opening);
}
