//! Free movement over the tiles (tile territory, spec 7.4 to 7.6 and section 9 "Two ways", "Gate").
use crate::common;

use common::continent_money;
use common::land::{node, tiles, LandMap, EAST, MIDDLE, VILLAGE, WEST};
use common::metals::set_turn;
use fes_core::Fx;
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::development::DevelopmentState;
use fes_sim::agents::licenses::{LicenseTable, TRADE_LICENSE_INTERNATIONAL};
use fes_sim::agents::player::{PlayerState, Walk};
use fes_sim::agents::purses::PurseState;
use fes_sim::agents::travel::TravelSystem;
use fes_sim::commands::travel::LOSS_CASH;
use fes_sim::commands::walk::{LeaveGoods, WalkTiles};
use fes_sim::commands::Command;
use fes_sim::economy::MarketStore;
use fes_sim::stats::TransferKind;
use fes_sim::views::{map_tiles, player_place, tiles_in_reach, TileInReach};
use fes_sim::world::{NodeSpecialties, NodeTable, NodeTolls, TileCosts};
use fes_sim::{PlayerCommand, RejectCode, RejectReason, SimEventRecord as E, Simulation, System};

/// Rows of the map: open plains, the road, open plains, mountains in columns 3 to 6.
const OPEN: i32 = 0;
const ROAD: i32 = 1;
const HILLS: i32 = 3;
const UNITS: i32 = 10;

/// The player with coins and a cart, moved by orders outside a running week.
pub(crate) struct Traveller {
    pub(crate) sim: Simulation,
}

pub(crate) fn traveller(config: &[&str]) -> Traveller {
    let mut sim = LandMap::new(config).build();
    let home = node(&sim, WEST);
    let world = &mut sim.context_mut().world;
    let player = world.get_mut::<PlayerState>();
    player.node = home;
    player.coins.fill(1_000_000);
    world.get_mut::<CargoTable>().clear(PLAYER_CART);
    Traveller { sim }
}

impl Traveller {
    /// A traveller with goods that every core town trades.
    pub(crate) fn loaded(config: &[&str]) -> Self {
        let mut walk = traveller(config);
        let good = walk.traded_good(false);
        walk.load(good, UNITS);
        walk
    }

    /// A light good with a price in each of the three cities; a specialty of the village or not.
    pub(crate) fn traded_good(&self, special: bool) -> i32 {
        let sim = &self.sim;
        let ctx = sim.context();
        let nodes = ctx.services.get::<NodeTable>();
        let own = ctx.services.get::<NodeSpecialties>();
        let markets = sim.world().get::<MarketStore>();
        let towns = [WEST, MIDDLE, EAST].map(|key| node(sim, key));
        let category = |good: usize| ctx.services.database.goods[good].category_index;
        let village = node(sim, VILLAGE);
        let known: Vec<i32> = (0..markets.good_weight.len())
            .filter(|&g| own.is_specialty(village, ctx.services.database.goods[g].id.base_index()))
            .map(category)
            .collect();
        let fits = |&g: &usize| {
            let priced = towns.iter().all(|&town| {
                let cell = markets.try_find_cell(nodes.core[town as usize] as usize, g as i32);
                cell.is_some_and(|cell| markets.price[cell] >= 100)
            });
            priced && markets.good_weight[g] <= 5 && known.contains(&category(g)) == special
        };
        let good = (0..markets.good_weight.len()).find(fits);
        good.expect("a good for the cart") as i32
    }

    pub(crate) fn load(&mut self, good: i32, units: i32) {
        let cart = self.sim.context_mut().world.get_mut::<CargoTable>();
        cart.change(PLAYER_CART, good, units);
    }

    pub(crate) fn cart(&self) -> Vec<(i32, i32)> {
        self.sim.world().get::<CargoTable>().collect(PLAYER_CART)
    }

    pub(crate) fn player(&self) -> &PlayerState {
        self.sim.world().get::<PlayerState>()
    }

    pub(crate) fn coins(&self) -> i64 {
        self.player().coins.iter().sum()
    }

    pub(crate) fn money(&self) -> i64 {
        let continents = self.player().coins.len();
        (0..continents).map(|c| continent_money(&self.sim, c)).sum()
    }

    pub(crate) fn tile(&self, row: i32, column: i32) -> i32 {
        row * tiles(&self.sim).cols + column
    }

    pub(crate) fn row(&self, row: i32, columns: impl IntoIterator<Item = i32>) -> Vec<i32> {
        columns.into_iter().map(|c| self.tile(row, c)).collect()
    }

    /// Puts the player on a bare tile, last in `region`.
    pub(crate) fn stand(&mut self, tile: i32, region: &str) {
        let walk = Walk {
            tile,
            region: node(&self.sim, region),
            fee_paid: true,
        };
        self.sim.context_mut().world.get_mut::<PlayerState>().walk = Some(walk);
    }

    pub(crate) fn order(&mut self, tiles: &[i32], guards: bool) -> Result<Vec<E>, RejectReason> {
        let order = walked(tiles, guards);
        let (money, cart, hash) = (self.money(), self.cart(), self.sim.world_hash());
        let refused = order.validate(self.sim.context()).reject();
        assert_eq!(self.sim.world_hash(), hash, "a check changes nothing");
        if let Some(reason) = refused {
            return Err(reason);
        }
        order.apply(self.sim.context_mut());
        assert_eq!(self.money(), money, "coins are conserved");
        assert_eq!(self.cart(), cart, "a step takes no goods");
        Ok(self.events())
    }

    pub(crate) fn go(&mut self, tiles: &[i32]) -> Vec<E> {
        self.order(tiles, false).expect("the way is open")
    }

    pub(crate) fn refusal(&mut self, tiles: &[i32]) -> RejectCode {
        self.order(tiles, false).expect_err("a refusal").code
    }

    pub(crate) fn events(&mut self) -> Vec<E> {
        let ctx = self.sim.context_mut();
        ctx.dispatch_events().unwrap();
        let log = ctx.events.turn_log().to_vec();
        ctx.events.reset();
        log.iter().map(|e| E::of(e.as_ref())).collect()
    }

    /// Closes the week, as the commands phase does, and opens the next.
    pub(crate) fn close(&mut self) -> Vec<E> {
        let (money, turn) = (self.money(), self.sim.turn());
        TravelSystem.execute(self.sim.context_mut()).unwrap();
        assert_eq!(self.money(), money, "coins are conserved");
        set_turn(&mut self.sim, turn + 1);
        self.events()
    }

    pub(crate) fn value_at(&self, town: &str) -> i64 {
        let markets = self.sim.world().get::<MarketStore>();
        let town = node(&self.sim, town) as usize;
        let price = |good| i64::from(markets.price[markets.try_find_cell(town, good).unwrap()]);
        let cart = self.cart();
        cart.iter().map(|&(g, n)| i64::from(n) * price(g)).sum()
    }

    /// Silver a unit along `path`, rounded once.
    pub(crate) fn charge(&self, path: &[i32]) -> i64 {
        let path: Vec<u32> = path.iter().map(|&tile| tile as u32).collect();
        let costs = self.sim.context().services.get::<TileCosts>();
        costs.way(&path).unwrap().charge()
    }

    pub(crate) fn licence(&mut self, nation: &str) {
        let (nation, turn) = (node(&self.sim, nation), self.sim.turn());
        let licences = self.sim.context_mut().world.get_mut::<LicenseTable>();
        licences.extend(TRADE_LICENSE_INTERNATIONAL, nation, turn);
    }
}

pub(crate) fn walked(tiles: &[i32], guards: bool) -> WalkTiles {
    WalkTiles {
        tiles: tiles.to_vec(),
        guards,
    }
}

pub(crate) fn tolls(events: &[E]) -> Vec<(i32, i64)> {
    let toll = |e: &E| match e {
        E::TollPaid(toll) => Some((toll.node, toll.coins)),
        _ => None,
    };
    events.iter().filter_map(toll).collect()
}

/// (carriage, base fee, guards) of the walks among `events`.
pub(crate) fn fees(events: &[E]) -> Vec<(i64, i64, i64)> {
    let paid = |e: &E| match e {
        E::PlayerWalked(walk) => Some((walk.carriage, walk.base_fee, walk.guards)),
        _ => None,
    };
    events.iter().filter_map(paid).collect()
}

pub(crate) fn encounters(events: &[E]) -> usize {
    let met = |e: &&E| matches!(e, E::TripEncounter(_));
    events.iter().filter(met).count()
}

#[test]
fn a_week_holds_its_allowance_and_carries_nothing_over() {
    let mut walk = traveller(&[]);
    // Bare tiles off the settlements of the road: 250 permille each.
    walk.stand(walk.tile(OPEN, 1), "x_n1_r1");
    let steps = |walk: &Traveller, from: i32| walk.row(OPEN, from + 1..=from + 5);
    let all = steps(&walk, 1);
    let long = walk.order(&all, false).unwrap_err();
    assert_eq!(long.code, RejectCode::WeekSpent);
    let args = [("left_permille", 0), ("needed_permille", 250)];
    assert_eq!(long.args, args.map(|(key, value)| (key.to_string(), value)));
    walk.go(&all[..2]);
    walk.go(&all[2..4]);
    assert_eq!(walk.refusal(&all[4..]), RejectCode::WeekSpent);
    walk.close();
    // A week waited adds nothing to the next one.
    walk.close();
    let next = steps(&walk, 5);
    assert_eq!(walk.refusal(&next), RejectCode::WeekSpent);
    walk.go(&next[..4]);
    assert_eq!(walk.player().walk.unwrap().tile, walk.tile(OPEN, 9));
}

#[test]
fn a_step_at_the_cap_needs_a_whole_week() {
    let mut walk = traveller(&[]);
    let slopes = walk.row(HILLS, 3..=6);
    walk.stand(slopes[0], "x_n1_r1");
    let costs = walk.sim.context().services.get::<TileCosts>();
    let step = costs.step(slopes[0] as usize, slopes[1] as usize).unwrap();
    assert_eq!(step.half_permille(), 2000);
    walk.go(&slopes[1..2]);
    assert_eq!(walk.refusal(&slopes[2..3]), RejectCode::WeekSpent);
    walk.close();
    walk.go(&slopes[2..3]);
    // Any other step of the week leaves too little.
    let mut walk = traveller(&[]);
    walk.stand(walk.tile(ROAD, 2), "x_n1_r1");
    walk.go(&[walk.tile(OPEN, 2)]);
    walk.stand(slopes[0], "x_n1_r1");
    assert_eq!(walk.refusal(&slopes[1..2]), RejectCode::WeekSpent);
}

#[test]
fn a_toll_is_due_where_a_road_enters_another_region() {
    // The village would end an order; the way starts behind it.
    let start = |config: &[&str]| {
        let mut walk = Traveller::loaded(config);
        walk.stand(walk.tile(ROAD, 4), "x_n1_r1");
        walk
    };
    let rate = |walk: &Traveller, region: &str, town: &str| {
        let ctx = walk.sim.context();
        let tolls = ctx.services.get::<NodeTolls>();
        let rate = tolls.tariff[node(&walk.sim, region) as usize];
        assert!(rate > 0);
        let due = Fx::from_raw(rate).mul_int(walk.value_at(town));
        assert!(due > 0);
        (node(&walk.sim, region), due)
    };
    let mut walk = start(&[]);
    let middle = rate(&walk, "x_n1_r2", MIDDLE);
    let west = rate(&walk, "x_n1_r1", WEST);
    // On waste, and from it back into the same region: none.
    let way = walk.row(ROAD, [5, 4]);
    assert_eq!(tolls(&walk.go(&way)), []);
    walk.close();
    // Out through another region and back: both, each to its own nation's account.
    let way = walk.row(ROAD, [5, 6, 7]);
    assert_eq!(tolls(&walk.go(&way)), [middle]);
    let records = walk.sim.world().journal.records().iter();
    let booked = records.filter(|record| record.kind == TransferKind::RoadToll);
    assert_eq!(booked.map(|record| record.amount).sum::<i64>(), middle.1);
    walk.close();
    let way = walk.row(ROAD, [6, 5, 4]);
    assert_eq!(tolls(&walk.go(&way)), [west]);

    // Off the road: none, and the region counts as entered.
    let mut walk = start(&[]);
    let way = walk.row(OPEN, [4, 5, 6, 7]);
    let events = walk.go(&way);
    assert_eq!(tolls(&events), []);
    assert_eq!(walk.player().walk.unwrap().region, middle.0);
    walk.close();
    let way = walk.row(ROAD, [7]);
    assert_eq!(tolls(&walk.go(&way)), []);
    // An empty cart has nothing to value.
    let mut walk = traveller(&[]);
    walk.stand(walk.tile(ROAD, 6), "x_n1_r1");
    let way = walk.row(ROAD, [7]);
    let events = walk.go(&way);
    assert_eq!((tolls(&events), fees(&events)), (vec![], vec![(0, 0, 0)]));
}

#[test]
fn a_loaded_cart_leaves_the_nation_by_road_with_its_licence_only() {
    let border = |walk: &mut Traveller| {
        walk.stand(walk.tile(OPEN, 9), "x_n1_r2");
        let way = [walk.tile(OPEN, 10)];
        (way, walk.tile(ROAD, 9), walk.row(ROAD, [10, 11]))
    };
    let mut walk = Traveller::loaded(&[]);
    let (off_road, town, _) = border(&mut walk);
    assert_eq!(tolls(&walk.go(&off_road)), []);
    // The last tile before the border is a village: the player set off from it.
    let from_town = |walk: &mut Traveller| {
        let village = node(&walk.sim, "x_n1_r2_c1_v1");
        let player = walk.sim.context_mut().world.get_mut::<PlayerState>();
        (player.node, player.walk) = (village, None);
        assert_eq!(player_place(walk.sim.context()).unwrap().tile, town);
        walk.tile(ROAD, 10)
    };
    let mut walk = Traveller::loaded(&[]);
    let over = from_town(&mut walk);
    // Column 10 is the village of the second nation: the order arrives there.
    assert_eq!(walk.refusal(&[over]), RejectCode::NoLicence);
    walk.licence("x_n1");
    let events = walk.go(&[over]);
    assert_eq!(tolls(&events)[0].0, node(&walk.sim, "x_n2_r1"));
    let mut empty = traveller(&[]);
    let over = from_town(&mut empty);
    empty.go(&[over]);
}

#[test]
fn an_order_without_the_coins_is_refused_as_a_whole() {
    let mut walk = Traveller::loaded(&[]);
    walk.stand(walk.tile(ROAD, 4), "x_n1_r1");
    let way = walk.row(ROAD, [5, 6, 7]);
    let had = walk.coins();
    let events = walk.go(&way);
    let price = had - walk.coins();
    let told: i64 = fees(&events).iter().map(|f| f.0 + f.1 + f.2).sum();
    assert_eq!(price, told + tolls(&events)[0].1);

    let short = |coins: i64| {
        let mut walk = Traveller::loaded(&[]);
        walk.stand(walk.tile(ROAD, 4), "x_n1_r1");
        let player = walk.sim.context_mut().world.get_mut::<PlayerState>();
        player.coins.fill(coins);
        walk
    };
    let mut walk = short(price - 1);
    assert_eq!(walk.refusal(&way), RejectCode::NoFunds);
    assert_eq!(walk.player().walk.unwrap().tile, walk.tile(ROAD, 4));
    walk.sim
        .context_mut()
        .world
        .get_mut::<PlayerState>()
        .coins
        .fill(price);
    walk.go(&way);
}

#[test]
fn carriage_is_rounded_once_a_week_and_the_base_fee_paid_once() {
    let config = ["road.base_fee,200", "road.cost_reduction_permille,500"];
    let mut whole = Traveller::loaded(&config);
    // From the city over the village to the bare road behind it.
    let way = whole.row(ROAD, [2, 3, 4, 5]);
    let charge = whole.charge(&whole.row(ROAD, 1..=5));
    let paid = fees(&whole.go(&way));
    // The base fee again after the village, which the order passes.
    assert_eq!(paid, [(i64::from(UNITS) * charge, 400, 0)]);
    assert_eq!(whole.player().node, node(&whole.sim, VILLAGE));

    // Beside the village nothing is passed: one base fee, however many orders.
    let mut parts = Traveller::loaded(&config);
    parts.stand(parts.tile(ROAD, 6), "x_n1_r1");
    let state = parts.sim.context_mut().world.get_mut::<PlayerState>();
    state.walk.as_mut().unwrap().fee_paid = false;
    // On and off the paved column 7: rounded by the step it would cost more.
    let way = parts.row(ROAD, [7, 6, 7, 6]);
    let mut paid = Vec::new();
    for &tile in &way {
        paid.extend(fees(&parts.go(&[tile])));
    }
    let charge = parts.charge(&parts.row(ROAD, [6, 7, 6, 7, 6]));
    assert!(charge < 4 * parts.charge(&parts.row(ROAD, [6, 7])));
    let carriage: i64 = paid.iter().map(|fee| fee.0).sum();
    assert_eq!(carriage, i64::from(UNITS) * charge);
    let base: Vec<i64> = paid.iter().map(|fee| fee.1).collect();
    assert_eq!(base, [200, 0, 0, 0]);
}

#[test]
fn a_settlement_ends_the_week_only_when_the_order_ends_there() {
    let mut walk = traveller(&[]);
    let way = walk.row(ROAD, [2, 3, 4]);
    walk.go(&way);
    let village = node(&walk.sim, VILLAGE);
    assert_eq!(
        (walk.player().node, walk.player().is_travelling()),
        (village, true)
    );
    walk.go(&[walk.tile(ROAD, 5)]);
    walk.close();
    // Back into the village: the week is over and the market opens with the arrival.
    let way = walk.row(ROAD, [4, 3]);
    walk.go(&way);
    let turn = walk.sim.turn();
    let player = walk.player();
    assert_eq!((player.walk, player.travel_destination), (None, village));
    assert_eq!(player.arrival_turn, turn + 1);
    assert_eq!(walk.refusal(&[walk.tile(ROAD, 4)]), RejectCode::Travelling);
    walk.close();
    assert!(walk.player().is_travelling());
    let events = walk.close();
    assert!(events
        .iter()
        .any(|e| matches!(e, E::PlayerArrived(a) if a.node == village)));
    assert!(!walk.player().is_travelling());
    walk.go(&[walk.tile(ROAD, 4)]);
}

#[test]
fn a_specialty_pays_its_surcharge_on_arriving_by_road() {
    let special = || {
        let mut walk = traveller(&[]);
        let good = walk.traded_good(true);
        walk.load(good, UNITS);
        walk
    };
    let village = |walk: &Traveller| node(&walk.sim, VILLAGE);
    let mut walk = special();
    let way = walk.row(ROAD, [2, 3]);
    let paid = tolls(&walk.go(&way));
    assert_eq!(paid.len(), 1);
    assert!(paid[0].0 == village(&walk) && paid[0].1 > 0);
    // Off the road, or in passing: none. Nor on other goods.
    let mut walk = special();
    walk.stand(walk.tile(OPEN, 3), "x_n1_r1");
    let way = walk.row(ROAD, [3]);
    assert_eq!(tolls(&walk.go(&way)), []);
    let mut walk = special();
    let way = walk.row(ROAD, [2, 3, 4]);
    assert_eq!(tolls(&walk.go(&way)), []);
    let mut walk = Traveller::loaded(&[]);
    let way = walk.row(ROAD, [2, 3]);
    assert_eq!(tolls(&walk.go(&way)), []);
}

#[test]
fn a_week_of_movement_has_one_roll_of_danger() {
    // A value scale of 1 makes the danger of any loaded week certain.
    let config = ["danger.value_scale,1"];
    let mut walk = Traveller::loaded(&config);
    let (coins, goods) = (walk.coins(), walk.cart());
    for column in [2, 3] {
        let events = walk.go(&[walk.tile(ROAD, column)]);
        assert_eq!(encounters(&events), 0);
    }
    let paid = coins - walk.coins();
    let events = walk.close();
    assert_eq!(encounters(&events), 1);
    let E::TripEncounter(met) = events[0] else {
        panic!("{events:?}");
    };
    assert_eq!(met.destination, node(&walk.sim, VILLAGE));
    assert!(met.loss_value > 0 && met.refund == 0);
    let lost_coins = walk.coins() < coins - paid;
    assert_ne!(lost_coins, walk.cart() != goods);
    // The week of the arrival and a week without a step hold no danger.
    assert_eq!(encounters(&walk.close()), 0);
    assert_eq!(encounters(&walk.close()), 0);
}

/// The army that counts is that of the nation holding the tile, crown waste included.
#[test]
fn the_army_of_the_holder_lowers_the_danger_of_a_step() {
    let danger = |secure: &str, from: i32, last_in: &str| {
        let mut walk = Traveller::loaded(&[]);
        walk.stand(walk.tile(OPEN, from), last_in);
        let nation = node(&walk.sim, secure) as usize;
        let world = &mut walk.sim.context_mut().world;
        let nation = world.get::<PurseState>().node_float[nation] as usize;
        let security = &mut world.get_mut::<DevelopmentState>().security;
        security.fill(0);
        security[nation] = Fx::from_permille(500).raw();
        let to = walk.tile(OPEN, from + 1);
        let rows = tiles_in_reach(walk.sim.context(), &walked(&[], false), false).unwrap();
        rows.iter().find(|row| row.way == [to]).unwrap().danger
    };
    // Column 5 is waste of the first nation, column 11 land of the second.
    for (from, last_in, own, other) in [
        (4, "x_n1_r1", "x_n1", "x_n2"),
        (10, "x_n2_r1", "x_n2", "x_n1"),
    ] {
        let (safe, open) = (danger(own, from, last_in), danger(other, from, last_in));
        assert!(safe > 0 && (safe * 2 - open).abs() <= 2, "{safe} {open}");
    }
}

#[test]
fn guards_are_hired_once_a_week() {
    let config = ["danger.value_scale,1", "guard.reduction_permille,1000"];
    let mut walk = Traveller::loaded(&config);
    walk.stand(walk.tile(OPEN, 1), "x_n1_r1");
    let way = walk.row(OPEN, [2, 3]);
    let first = walk.order(&way[..1], true).unwrap();
    let second = walk.order(&way[1..], true).unwrap();
    assert!(fees(&first)[0].2 > 0);
    assert_eq!(fees(&second)[0].2, 0);
    assert_eq!(encounters(&walk.close()), 0);
    let way = walk.row(OPEN, [4]);
    let next = walk.order(&way, true).unwrap();
    assert!(fees(&next)[0].2 > 0);
}

#[test]
fn an_order_that_is_no_way_is_refused() {
    let mut walk = traveller(&[]);
    for tiles in [
        vec![],
        walk.row(ROAD, [3]),
        walk.row(ROAD, [2, 2]),
        walk.row(ROAD, [0]),
        vec![-1],
        vec![i32::MAX],
    ] {
        assert_eq!(walk.refusal(&tiles), RejectCode::Other, "{tiles:?}");
    }
    let bare = common::build_written_roads(&[]);
    let order = walked(&[1], false);
    let refused = order.validate(bare.context()).reject().unwrap();
    assert_eq!(refused.code, RejectCode::NotOffered);
    assert_eq!(
        tiles_in_reach(bare.context(), &walked(&[], false), false),
        Ok(vec![])
    );
}

#[test]
fn every_tile_in_reach_costs_what_its_row_says() {
    let config = ["road.base_fee,200"];
    let reach = |walk: &Traveller, tiles: &[i32]| -> Vec<TileInReach> {
        tiles_in_reach(walk.sim.context(), &walked(tiles, false), false).unwrap()
    };
    let rows = reach(&Traveller::loaded(&config), &[]);
    assert!(rows.len() > 5);
    for row in &rows {
        let mut walk = Traveller::loaded(&config);
        let events = walk.go(&row.way);
        assert_eq!(fees(&events), [(row.carriage, row.base_fee, row.guards)]);
        assert_eq!(tolls(&events), row.tolls);
        assert_eq!(row.time_permille + row.left_permille, 1000);
        assert!(row.left_permille >= 0 && row.affordable && row.danger > 0);
    }
    // After the steps of an order before, the rest of the week is offered.
    let mut walk = Traveller::loaded(&config);
    let first = walk.row(ROAD, [2]);
    let later = reach(&walk, &first);
    walk.go(&first);
    assert_eq!(reach(&walk, &[]), later);
    assert!(later.len() < rows.len() + 1);
    // A way that ends in a settlement leaves nothing.
    assert_eq!(
        reach(&Traveller::loaded(&config), &walk.row(ROAD, [2, 3])),
        []
    );
}

/// Guards are in the bill of the order that hires them, whatever the orders before did.
#[test]
fn a_row_shows_the_guards_that_its_own_order_hires() {
    for (hired, wanted) in [(false, true), (true, true), (true, false)] {
        let mut walk = Traveller::loaded(&[]);
        walk.stand(walk.tile(OPEN, 1), "x_n1_r1");
        let way = walk.row(OPEN, [2, 3]);
        let queued = walked(&way[..1], hired);
        let rows = tiles_in_reach(walk.sim.context(), &queued, wanted).unwrap();
        let row = rows.iter().find(|row| row.way == way[1..]).unwrap();
        walk.order(&way[..1], hired).unwrap();
        let paid = fees(&walk.order(&way[1..], wanted).unwrap());
        assert_eq!(paid, [(row.carriage, row.base_fee, row.guards)]);
        assert_eq!(row.guards > 0, !hired);
    }
}

#[test]
fn a_preview_of_goods_left_behind_books_no_loss() {
    let mut walk = Traveller::loaded(&[]);
    walk.stand(walk.tile(OPEN, 2), "x_n1_r1");
    let (good, _) = walk.cart()[0];
    let leave = LeaveGoods { good, quantity: 1 };
    let before = walk.sim.world().inventory_write_offs().clone();
    for _ in 0..2 {
        let seen = walk.sim.preview_queued(&leave);
        assert_eq!(seen.error, None);
        assert_eq!(walk.sim.world().inventory_write_offs(), &before);
    }
    leave.apply(walk.sim.context_mut());
    assert_ne!(walk.sim.world().inventory_write_offs(), &before);
}

#[test]
fn an_overloaded_cart_does_not_move() {
    let mut walk = Traveller::loaded(&["cargo.cart.max_weight,1"]);
    let way = walk.row(ROAD, [2]);
    assert_eq!(walk.refusal(&way), RejectCode::CartFull);
}

/// The orders of one queue share the week: one allowance, one rounding, one base fee, one roll.
#[test]
fn orders_queued_together_share_the_week() {
    let config = ["road.base_fee,200", "danger.value_scale,1"];
    let mut walk = Traveller::loaded(&config);
    let start = walk.tile(OPEN, 1);
    walk.stand(start, "x_n1_r1");
    let way = walk.row(OPEN, 2..=6);
    for step in &way {
        let order = PlayerCommand::WalkTiles {
            tiles: vec![*step],
            guards: false,
        };
        walk.sim.queue(order.into_command());
    }
    let events = walk.sim.step().unwrap().events;
    // Four open tiles fill a week; the fifth order finds nothing left.
    let paid = fees(&events);
    assert_eq!(paid.len(), 4);
    assert_eq!(walk.player().walk.unwrap().tile, way[3]);
    let carriage: i64 = paid.iter().map(|fee| fee.0).sum();
    let path = [&[start], &way[..4]].concat();
    assert_eq!(carriage, i64::from(UNITS) * walk.charge(&path));
    assert_eq!(encounters(&events), 1);
}

/// A first step pays the base fee of the road where the map shows a road to that neighbour.
#[test]
fn the_roads_of_the_map_are_those_a_step_uses() {
    let mut walk = traveller(&["road.base_fee,200"]);
    let map = map_tiles(walk.sim.context()).unwrap().land.unwrap();
    let file = tiles(&walk.sim).clone();
    let mut seen = [0; 2];
    for tile in (0..map.holder.len()).filter(|&tile| map.holder[tile] >= 0) {
        walk.stand(tile as i32, "x_n1_r1");
        let player = walk.sim.context_mut().world.get_mut::<PlayerState>();
        player.walk.as_mut().unwrap().fee_paid = false;
        let rows = tiles_in_reach(walk.sim.context(), &walked(&[], false), false).unwrap();
        for row in rows.iter().filter(|row| row.way.len() == 1) {
            let beside = |&way: &u8| file.neighbour(tile, way) == Some(row.way[0] as usize);
            let way = (0..6).find(beside).unwrap();
            let joined = map.road_joins[tile] >> way & 1 == 1;
            assert_eq!(row.base_fee > 0, joined, "{tile} to {}", row.way[0]);
            seen[usize::from(joined)] += 1;
        }
    }
    assert!(seen[0] > 0 && seen[1] > 0, "{seen:?}");
}

/// The walks of the queue as the view shows them: their steps, and the time now and after them.
fn queued(walk: &Traveller) -> (Vec<i32>, i32, i32) {
    let place = player_place(walk.sim.context()).unwrap();
    let left = (place.left_permille, place.queued_left_permille);
    (place.queued_steps, left.0, left.1)
}

#[test]
fn immediate_walk_preserves_the_budget_and_costs_across_save_and_preview() {
    let mut walk = Traveller::loaded(&["road.base_fee,200", "road.cost_reduction_permille,500"]);
    walk.sim.open_week().unwrap().unwrap();
    let path = walk.row(ROAD, [1, 2, 3, 4, 5]);
    let mut paid = Vec::new();
    for &tile in &path[1..] {
        let cmd = PlayerCommand::WalkTiles {
            tiles: vec![tile],
            guards: true,
        };
        let before = walk.player().clone();
        assert!(walk
            .sim
            .preview_queued(cmd.clone().into_command().as_ref())
            .error
            .is_none());
        assert_eq!(walk.player(), &before);
        let out = walk.sim.apply_now(cmd, None).unwrap();
        out.result.unwrap();
        paid.extend(fees(&out.events));
        let loaded = common::saved_and_loaded(&walk.sim);
        assert_eq!(loaded.world().get::<PlayerState>(), walk.player());
        walk.sim = loaded;
    }
    assert_eq!(
        paid.iter().map(|p| p.0).sum::<i64>(),
        i64::from(UNITS) * walk.charge(&path)
    );
    assert_eq!(paid.iter().map(|p| p.1).sum::<i64>(), 400);
    assert_eq!(paid.iter().filter(|p| p.2 > 0).count(), 1);
    assert!(queued(&walk).1 < 1000);
    walk.sim.step().unwrap();
    assert_eq!(queued(&walk).1, 1000);
    common::assert_saved_and_loaded(&walk.sim);
}

#[test]
fn immediate_walk_remembers_prices_only_at_market_stops() {
    use fes_sim::views::known_quotes;

    let mut walk = traveller(&[]);
    walk.stand(walk.tile(ROAD, 2), "x_n1_r1");
    walk.sim.open_week().unwrap().unwrap();
    let village = walk.tile(ROAD, 3);
    let road = walk.tile(ROAD, 4);
    let go = |sim: &mut Simulation, tiles| {
        let cmd = PlayerCommand::WalkTiles {
            tiles,
            guards: false,
        };
        sim.apply_now(cmd, None).unwrap().result.unwrap();
    };

    go(&mut walk.sim, vec![village, road]);
    assert!(known_quotes(&walk.sim).is_empty());
    go(&mut walk.sim, vec![village]);
    let seen = known_quotes(&walk.sim);
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].node, node(&walk.sim, VILLAGE));
    assert!(!seen[0].prices.is_empty());

    go(&mut walk.sim, vec![road]);
    assert_eq!(known_quotes(&walk.sim), seen);
    assert_eq!(known_quotes(&common::saved_and_loaded(&walk.sim)), seen);
}

#[test]
fn immediate_walk_retry_replays_the_order_toll_and_arrival_after_load() {
    let mut walk = traveller(&[]);
    walk.load(walk.traded_good(true), UNITS);
    walk.sim.open_week().unwrap().unwrap();
    let cmd = PlayerCommand::WalkTiles {
        tiles: walk.row(ROAD, [2, 3]),
        guards: true,
    };
    let first = walk.sim.apply_now(cmd.clone(), Some(7)).unwrap();
    assert_eq!(first.result, Ok(None));
    assert_eq!(tolls(&first.events).len(), 1);
    assert!(first
        .events
        .iter()
        .any(|e| matches!(e, E::PlayerArrived(_))));
    let mut loaded = common::saved_and_loaded(&walk.sim);
    let before = loaded.world_hash();
    let retry = loaded.apply_now(cmd, Some(7)).unwrap();
    assert!(retry.replayed && !retry.events_expired);
    assert_eq!((retry.result, retry.events), (first.result, first.events));
    assert_eq!(loaded.world_hash(), before);
}

#[test]
fn immediate_walk_rejects_forged_saved_costs_and_route() {
    use fes_save::{read_save, write_save};
    let mut walk = traveller(&[]);
    walk.sim.open_week().unwrap().unwrap();
    let cmd = PlayerCommand::WalkTiles {
        tiles: walk.row(ROAD, [2, 3]),
        guards: false,
    };
    walk.sim.apply_now(cmd, None).unwrap().result.unwrap();
    let services = &walk.sim.context().services;
    let (header, clean) = read_save(&walk.sim.save()).unwrap();
    // After the last tile and stop flag come time, carriage, raw and adjusted danger, guards.
    for offset in [38, 34, 33, 25, 17, 9] {
        let mut sections = clean.clone();
        let player = sections
            .iter_mut()
            .find(|s| s.key == "agents.player")
            .unwrap();
        assert_eq!(player.version, 4);
        let at = player.bytes.len() - offset;
        player.bytes[at] ^= 1;
        let saved = write_save(&header, &sections);
        assert!(
            Simulation::load(
                (*services.database).clone(),
                (*services.map).clone(),
                &saved
            )
            .is_err(),
            "offset {offset}"
        );
    }
}

#[test]
fn immediate_walk_receipts_follow_only_visited_markets() {
    use common::trade_market::Market;
    use fes_save::{read_save, write_save};
    let mut walk = traveller(&[]);
    walk.sim.open_week().unwrap().unwrap();
    let (west, village) = (node(&walk.sim, WEST), node(&walk.sim, VILLAGE));
    let good = walk
        .sim
        .context()
        .services
        .database
        .try_get_good("produce", fes_core::QualityGrade::Mid)
        .unwrap()
        .0;
    let cell = |sim: &Simulation, town: i32| {
        sim.world()
            .get::<MarketStore>()
            .try_find_cell(town as usize, good)
            .unwrap()
    };
    let origin = cell(&walk.sim, west);
    common::set_market_offer(&mut walk.sim, origin, 3);
    let tiles = walk.row(ROAD, [2, 3]);
    let mut m = Market {
        sim: walk.sim,
        good,
        cell: origin,
        node: west,
    };
    let id = m.buy(3);
    m.now(PlayerCommand::WalkTiles {
        tiles,
        guards: false,
    })
    .unwrap();
    assert_eq!(m.sim.world().get::<PlayerState>().node, village);
    m.node = village;
    m.cell = cell(&m.sim, village);
    let (facility, warehouse) = m.warehouse();
    m.carry(facility, 1, true);
    m.consign(1);
    let mut loaded = m.copy();
    assert_eq!(
        (
            loaded.tagged(PLAYER_CART, id),
            loaded.tagged(warehouse, id),
            loaded.consigned(id)
        ),
        (1, 1, 1)
    );
    loaded.sim.step().unwrap();

    // Replace the player by a valid walker who came to the same village without visiting West.
    let mut other = traveller(&[]);
    other.stand(other.tile(ROAD, 4), "x_n1_r1");
    other.sim.open_week().unwrap().unwrap();
    let cmd = PlayerCommand::WalkTiles {
        tiles: other.row(ROAD, [3]),
        guards: false,
    };
    other.sim.apply_now(cmd, None).unwrap().result.unwrap();
    common::assert_saved_and_loaded(&other.sim);
    let (header, mut sections) = read_save(&m.sim.save()).unwrap();
    let (_, different) = read_save(&other.sim.save()).unwrap();
    *sections
        .iter_mut()
        .find(|s| s.key == "agents.player")
        .unwrap() = different
        .into_iter()
        .find(|s| s.key == "agents.player")
        .unwrap();
    let services = &m.sim.context().services;
    assert!(Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &write_save(&header, &sections)
    )
    .is_err());
}

fn queue(walk: &mut Traveller, tiles: &[i32], guards: bool) {
    let tiles = tiles.to_vec();
    let order = PlayerCommand::WalkTiles { tiles, guards };
    walk.sim.queue(order.into_command());
}

#[test]
fn the_allowance_is_what_the_next_step_finds() {
    let mut walk = Traveller::loaded(&[]);
    walk.stand(walk.tile(OPEN, 1), "x_n1_r1");
    let way = walk.row(OPEN, 2..=6);
    assert_eq!(queued(&walk), (vec![], 1000, 1000));
    for at in 0..4 {
        let before = queued(&walk).1;
        let reach = tiles_in_reach(walk.sim.context(), &walked(&[], false), false).unwrap();
        let row = reach.iter().find(|row| row.way == way[at..=at]).unwrap();
        assert!(row.time_permille > 0 && row.time_permille <= before);
        queue(&mut walk, &way[at..=at], false);
        let shown = queued(&walk);
        assert_eq!(shown, (vec![way[at]], before, row.left_permille));
        walk.sim.context_mut().commands.clear();
        walk.go(&way[at..=at]);
        assert_eq!(queued(&walk), (vec![], shown.2, shown.2));
    }
    let refused = walk.order(&way[4..], false).unwrap_err();
    let left = refused.args.iter().find(|arg| arg.0 == "left_permille");
    assert_eq!(left.unwrap().1, i64::from(queued(&walk).1));
    walk.close();
    assert_eq!(queued(&walk), (vec![], 1000, 1000));
}

/// Two steps, one order that is refused, one step, one that no longer fits.
#[test]
fn the_queued_steps_are_those_the_week_walks() {
    let mut walk = Traveller::loaded(&["road.base_fee,200"]);
    walk.stand(walk.tile(OPEN, 1), "x_n1_r1");
    let way = walk.row(OPEN, 2..=6);
    for order in [&way[..2], &way[4..], &way[2..3], &way[3..]] {
        queue(&mut walk, order, true);
    }
    let (steps, now, after) = queued(&walk);
    assert_eq!((&steps[..], now), (&way[..3], 1000));
    assert!(0 < after && after < 1000);
    let events = walk.sim.step().unwrap().events;
    let walked = events.iter().filter_map(|event| match event {
        E::PlayerWalked(walk) => Some(walk.to),
        _ => None,
    });
    assert_eq!(walked.collect::<Vec<_>>(), [way[1], way[2]]);
    assert_eq!(walk.player().walk.unwrap().tile, way[2]);
    assert_eq!(queued(&walk), (vec![], 1000, 1000));
}

#[test]
fn a_queued_walk_the_coins_do_not_cover_is_not_shown() {
    let mut walk = Traveller::loaded(&[]);
    walk.stand(walk.tile(OPEN, 1), "x_n1_r1");
    let way = walk.row(OPEN, [2, 3]);
    let bill = |walk: &Traveller, to: usize| {
        let rows = tiles_in_reach(walk.sim.context(), &walked(&[], false), false).unwrap();
        let row = rows.into_iter().find(|row| row.way == way[..=to]).unwrap();
        row.carriage + row.base_fee
    };
    let (one, both) = (bill(&walk, 0), bill(&walk, 1));
    assert!(0 < one && one < both);
    queue(&mut walk, &way[..1], false);
    queue(&mut walk, &way[1..], false);
    for (coins, steps) in [(both, 2), (both - 1, 1), (one - 1, 0)] {
        let player = walk.sim.context_mut().world.get_mut::<PlayerState>();
        player.coins.fill(coins);
        assert_eq!(queued(&walk).0, way[..steps]);
    }
}

#[test]
fn a_week_that_ends_in_a_settlement_leaves_no_time() {
    let mut walk = traveller(&[]);
    let way = walk.row(ROAD, [2, 3]);
    queue(&mut walk, &way, false);
    let on = walk.row(ROAD, [4]);
    queue(&mut walk, &on, false);
    assert_eq!(queued(&walk), (way.clone(), 1000, 0));
    walk.sim.context_mut().commands.clear();
    walk.go(&way);
    assert_eq!(queued(&walk), (vec![], 0, 0));
}

/// Both outcomes: coins to the households, or goods out of the world.
#[test]
fn an_encounter_takes_coins_or_goods() {
    let mut seen = [false; 2];
    for turn in 1..=20 {
        let mut walk = Traveller::loaded(&["danger.value_scale,1"]);
        set_turn(&mut walk.sim, turn);
        walk.stand(walk.tile(OPEN, 1), "x_n1_r1");
        walk.go(&[walk.tile(OPEN, 2)]);
        let (coins, goods) = (walk.coins(), walk.cart());
        let events = walk.close();
        let E::TripEncounter(met) = events[0] else {
            panic!("{events:?}");
        };
        assert_eq!(met.destination, -1);
        let lost = coins - walk.coins();
        let units = goods[0].1 - walk.cart().first().map_or(0, |row| row.1);
        if met.loss == LOSS_CASH {
            assert_eq!((lost, units), (met.loss_value, 0));
        } else {
            assert!(lost == 0 && units > 0 && met.loss_value > 0);
        }
        seen[usize::from(met.loss == LOSS_CASH)] = true;
        if seen == [true; 2] {
            return;
        }
    }
    panic!("one outcome never came: {seen:?}");
}

#[test]
fn two_runs_and_a_reload_on_the_way_are_equal() {
    let map = LandMap::new(&["road.base_fee,200"]);
    let run = |reload: bool| {
        let mut walk = Traveller::loaded(&["road.base_fee,200"]);
        let mut all = Vec::new();
        for way in [vec![2, 3, 4], vec![5, 6], vec![], vec![7]] {
            if !way.is_empty() {
                let order = PlayerCommand::WalkTiles {
                    tiles: walk.row(ROAD, way),
                    guards: true,
                };
                let hash = walk.sim.world_hash();
                let error = walk
                    .sim
                    .preview_queued(order.clone().into_command().as_ref())
                    .error;
                assert_eq!((error, walk.sim.world_hash()), (None, hash));
                walk.sim.queue(order.into_command());
            }
            all.extend(walk.sim.step().unwrap().events);
            if reload {
                let db = fes_data::database::GameDatabase::load(&map).unwrap();
                let file = fes_data::MapDef::load(&map).unwrap();
                walk.sim = Simulation::load(db, file, &walk.sim.save()).unwrap();
            }
        }
        assert!(all.iter().any(|e| matches!(e, E::PlayerWalked(_))));
        assert_eq!(walk.player().walk.unwrap().tile, walk.tile(ROAD, 7));
        (walk.sim.world_hash(), tolls(&all), fees(&all))
    };
    assert_eq!(run(false), run(false));
    assert_eq!(run(true), run(false));
}
