//! A site orders on the common board what the markets in its reach lack (building race design, BM2;
//! plan K-c to K-h, task K3; regional guilds design, RB3 and RB5).
use crate::common::metals::{move_coins, set_turn};
use crate::common::on_tiles::{load, start};
use crate::common::{assert_saved_and_loaded, coin_gap, open_guilds};
use crate::lord_works::{Manor, IMPROVER};
use crate::site_week::{crossroads, settle, Yard};
use fes_core::testing::free_data_dir;
use fes_core::{GoodId, QualityGrade};
use fes_sim::agents::buildings::BuildingState;
use fes_sim::agents::cargo::{merchant_holder, CargoTable, PLAYER_CART};
use fes_sim::agents::facilities::MODE_AUTOMATED;
use fes_sim::agents::requests::settle::{deliver_to_poster, land_flights, sweep};
use fes_sim::agents::requests::{
    request_id, NewRequest, Poster, Request, RequestBoard, RequestSystem,
};
use fes_sim::agents::sites::open_site;
use fes_sim::agents::sites::orders::wanted_on_order;
use fes_sim::agents::{AgentTable, DevelopmentState, PlayerState};
use fes_sim::commands::places::BuildRoad;
use fes_sim::economy::MarketStore;
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::testing::requests::post_funded;
use fes_sim::testing::run_alone;
use fes_sim::views;
use fes_sim::world::{bill_of, NodeTable, RoadDistances, RouteTable, Site, TileWorks, Work};
use fes_sim::{Command, CommandResult, PlayerCommand, Simulation};
use TransferKind::{Deposit, SiteGoods, Withdraw};

const STONE: &str = "cut_stone";
const LUMBER: &str = "lumber";
const HARBOUR: i64 = 1_000_000;
/// What a harbour takes, and what the board pays at least at base prices.
const UNITS: i32 = 269;
const STONE_REWARD: i64 = 1_430;
const LUMBER_REWARD: i64 = 1_980;

impl Yard {
    /// A harbour in a world without its material, where every market asks the base price and no
    /// guild answers first.
    fn bare() -> Self {
        let mut yard = Self::harbour();
        open_guilds(&mut yard.sim);
        yard.level();
        yard.dry();
        yard
    }

    /// The same for a road the player has just begun, with the coins for it.
    fn bare_road() -> (Self, i64) {
        let (mut yard, [(destination, price), _]) = crossroads();
        settle(&mut yard, price);
        yard.level();
        yard.dry();
        BuildRoad { destination }.apply(yard.sim.context_mut());
        (yard, price)
    }

    fn level(&mut self) {
        for good in [STONE, LUMBER] {
            let price = self.base(good) as i32;
            for cell in self.all_cells(good) {
                self.world_mut::<MarketStore>().price[cell] = price;
            }
        }
    }

    fn good(&self, good: &str) -> i32 {
        let db = &self.sim.context().services.database;
        db.try_get_good(good, QualityGrade::Mid).unwrap().0
    }

    fn all_cells(&self, good: &str) -> Vec<usize> {
        let (markets, good) = (self.sim.world().get::<MarketStore>(), self.good(good));
        let is_it = |&cell: &usize| markets.cell_good[cell] == good;
        (0..markets.cell_count()).filter(is_it).collect()
    }

    /// The market of the good at the other end of a road from the place.
    fn next_market(&self, good: &str) -> usize {
        let routes = self.sim.context().services.get::<RouteTable>();
        let markets = self.sim.world().get::<MarketStore>();
        let ways = routes.out_of(self.place as usize).iter();
        let by_land = ways
            .map(|&way| way as usize)
            .filter(|&way| !routes.is_water(way));
        let mut ends = by_land
            .filter_map(|way| markets.try_find_cell(routes.to[way] as usize, self.good(good)));
        ends.next().expect("a market next to the place")
    }

    /// Where the work under way stands among the works.
    fn site_row(&self) -> usize {
        let mut works = self.sim.world().get::<TileWorks>().iter();
        works.position(|work| work.site.is_some()).unwrap()
    }

    fn poster(&self) -> Poster {
        Poster::Site(self.site().id)
    }

    fn board(&mut self) -> &mut RequestBoard {
        self.world_mut::<RequestBoard>()
    }

    /// An entry for one unit of the grade above the one the site orders. Returns its row.
    fn order_finer_stone(&mut self) -> usize {
        let (good, turn) = (GoodId(self.good(STONE) + 1), self.sim.turn());
        let new = NewRequest {
            poster: self.poster(),
            node: self.place,
            good: good.0,
            min_grade: good.grade(),
            quantity: 1,
            reward: STONE_REWARD,
            posted: turn,
            deadline: turn + 8,
        };
        let payer = self.account;
        post_funded(&mut self.sim.context_mut().world, new, payer)
    }

    fn row(&self, good: &str) -> Option<usize> {
        let board = self.sim.world().get::<RequestBoard>();
        board.find(self.poster(), self.good(good))
    }

    fn order(&self, good: &str) -> Option<Request> {
        let board = self.sim.world().get::<RequestBoard>();
        self.row(good).map(|r| board.requests()[r])
    }

    /// Units still to come and the reward of each order.
    fn orders(&self) -> [Option<(i64, i64)>; 2] {
        [STONE, LUMBER].map(|good| self.order(good).map(|q| (q.outstanding(), q.reward)))
    }

    pub(crate) fn escrows(&self) -> i64 {
        let board = self.sim.world().get::<RequestBoard>();
        board.requests().iter().map(|q| q.escrow).sum()
    }

    /// The payments of this week from the account of the site's order.
    fn paid_by_order(&self, id: i32) -> Vec<Record> {
        let (turn, escrow) = (self.sim.turn(), Account::RequestEscrow(id));
        let records = self.sim.world().journal.records().iter();
        let own = records.filter(|r| r.turn == turn && r.payer == escrow);
        own.copied().collect()
    }

    /// The player stands at the place with coins and so much stone in the cart.
    fn visit(&mut self, coins: i64, stone: i32) {
        let (place, good) = (self.place, self.good(STONE));
        let nodes = self.sim.context().services.get::<NodeTable>();
        let player = Account::Player(nodes.continent[place as usize]);
        let near = self.near();
        move_coins(&mut self.sim, player, near, coins);
        self.world_mut::<PlayerState>().node = place;
        let cargo = self.world_mut::<CargoTable>();
        cargo.clear(PLAYER_CART);
        cargo.change(PLAYER_CART, good, stone);
    }

    fn take(&mut self, quantity: i64) {
        let q = self.order(STONE).expect("an order");
        let request = request_id(q.poster, q.good);
        let take = PlayerCommand::TakeRequest { request, quantity }.into_command();
        let answer = take.validate(self.sim.context());
        assert!(matches!(answer, CommandResult::Ok), "{answer:?}");
        take.apply(self.sim.context_mut());
    }

    fn player_coins(&self) -> i64 {
        self.sim.world().get::<PlayerState>().coins.iter().sum()
    }

    fn in_cart(&self) -> i32 {
        let cargo = self.sim.world().get::<CargoTable>();
        cargo.quantity_of(PLAYER_CART, self.good(STONE))
    }

    fn got(&self) -> i32 {
        self.site().got[0]
    }

    fn titled(&self, owner: Account) -> i32 {
        self.sim
            .world()
            .get::<MarketStore>()
            .owned_by(self.cell(STONE), owner)
    }
}

#[test]
fn it_orders_four_weeks_of_what_is_missing() {
    let mut yard = Yard::bare();
    let db = &yard.sim.context().services.database;
    let bill = bill_of(db, db.buildings.get("temple"), 500_000, 16);
    assert_eq!(bill.goods[0].1, 96);
    let wanted = |steps, got, outstanding| {
        let site = Site {
            id: 0,
            price: bill.price,
            weeks: bill.weeks,
            steps,
            got: vec![got; 3],
            idle: 0,
        };
        wanted_on_order(&bill, &site, 0, outstanding)
    };
    assert_eq!(wanted(0, 0, 0), 24);
    assert_eq!(wanted(0, 5, 10), 9);
    assert_eq!(wanted(0, 0, 30), 0, "never less than nothing");
    assert_eq!(wanted(14, 84, 0), 12, "no more than the bill");

    let gap = coin_gap(&yard.sim);
    yard.week();
    assert_eq!(
        yard.orders(),
        [Some((68, STONE_REWARD)), Some((21, LUMBER_REWARD))]
    );
    let paid = 68 * STONE_REWARD + 21 * LUMBER_REWARD;
    assert_eq!((yard.paid(Deposit), yard.escrows()), (paid, paid));
    assert_eq!((yard.purse(), yard.bids()), (HARBOUR - paid, (17, 6)));
    let (stone, turn) = (yard.order(STONE).unwrap(), yard.sim.turn());
    assert_eq!(
        (stone.node, stone.posted, stone.deadline),
        (yard.place, turn, turn + 8)
    );
    assert_eq!(coin_gap(&yard.sim), gap);
}

/// Only what is missing in reach is ordered.
#[test]
fn what_the_shelves_offer_is_not_ordered() {
    let mut yard = Yard::bare();
    yard.offer(STONE, 40, yard.base(STONE));
    yard.week();
    assert_eq!((yard.got(), yard.left(STONE)), (17, 23));
    assert_eq!(yard.order(STONE).unwrap().open, 68 - 17 - 23);
    let mut full = Yard::bare();
    full.stock();
    full.week();
    assert_eq!(full.orders(), [None, None]);
}

/// With coins for some of it, as many as the least reward pays for; without coins for one, none.
/// What the bids of the week are for is not spent again.
#[test]
fn a_poor_builder_orders_fewer() {
    let bids = |yard: &Yard| 17 * yard.base(STONE) + 6 * yard.base(LUMBER);
    for (over, orders) in [
        (3 * STONE_REWARD + 1_429, [Some((3, STONE_REWARD)), None]),
        (STONE_REWARD - 1, [None, None]),
        (
            68 * STONE_REWARD + LUMBER_REWARD,
            [Some((68, STONE_REWARD)), Some((1, LUMBER_REWARD))],
        ),
    ] {
        let mut yard = Yard::bare();
        let coins = bids(&yard) + over;
        yard.fund(coins);
        yard.week();
        assert_eq!((yard.orders(), yard.bids()), (orders, (17, 6)), "{over}");
    }
}

#[test]
fn the_reward_is_above_the_prices_around() {
    let mut yard = Yard::bare();
    let next = yard.next_market(STONE);
    yard.world_mut::<MarketStore>().price[next] = 1_700;
    yard.week();
    let reward = |yard: &Yard| yard.order(STONE).map(|q| (q.open, q.reward));
    assert_eq!(reward(&yard), Some((68, 1_870)));
    // A twentieth more in a week without an answer, at least one gold coin, never over the cap.
    let gap = coin_gap(&yard.sim);
    for _ in 0..2 {
        yard.week();
        assert_eq!(reward(&yard), Some((68, 1_950)));
    }
    let lumber = yard.order(LUMBER).unwrap();
    assert_eq!(lumber.reward, (1_980 + 100) + 104, "two rises");
    assert_eq!(yard.escrows(), 68 * 1_950 + 21 * 2_184);
    assert_eq!(yard.purse() + yard.escrows(), HARBOUR);
    assert_eq!(coin_gap(&yard.sim), gap);
}

/// An entry somebody has taken from keeps its reward.
#[test]
fn a_taken_order_does_not_rise() {
    let mut yard = Yard::bare();
    yard.week();
    let r = yard.row(STONE).unwrap();
    assert!(yard.board().take_lot(r, 0, 40, 0, -1));
    yard.week();
    assert_eq!(yard.orders()[0], Some((68, STONE_REWARD)));
}

#[test]
fn no_order_when_the_least_reward_is_over_the_cap() {
    let mut yard = Yard::bare();
    let next = yard.next_market(STONE);
    yard.world_mut::<MarketStore>().price[next] = 1_780;
    yard.week();
    assert_eq!(yard.orders(), [None, Some((21, LUMBER_REWARD))]);
    // It waits for a better price, and an order whose least reward has risen over the cap ends.
    yard.world_mut::<MarketStore>().price[next] = 1_300;
    yard.week();
    assert_eq!(yard.orders()[0], Some((68, STONE_REWARD)));
    yard.world_mut::<MarketStore>().price[next] = 1_780;
    yard.week();
    assert_eq!(yard.orders()[0], None);
    let lumber = yard.order(LUMBER).unwrap();
    assert_eq!(yard.escrows(), lumber.escrow);
    assert_eq!(yard.purse() + lumber.escrow, HARBOUR);
}

/// What a recipe makes is ordered, in the same grade as a place would order.
#[test]
fn it_asks_for_the_lowest_grade_a_recipe_makes() {
    let mut yard = Yard::bare();
    yard.week();
    let db = &yard.sim.context().services.database;
    for q in [STONE, LUMBER].map(|good| yard.order(good).unwrap()) {
        let base = GoodId(q.good).base_index();
        let grades = QualityGrade::ALL
            .iter()
            .map(|&grade| GoodId::from(base, grade));
        assert_eq!(db.grade_to_order(grades), Some(GoodId(q.good)));
        assert_eq!(q.min_grade, GoodId(q.good).grade());
    }
}

#[test]
fn a_delivery_goes_to_the_site() {
    let mut yard = Yard::bare();
    yard.weeks(3);
    assert_eq!(yard.site().idle, 3);
    let r = yard.row(STONE).unwrap();
    let brought = deliver_to_poster(&mut yard.sim.context_mut().world, r, 10);
    assert_eq!((brought.units, brought.overflow), (10, 0));
    assert_eq!((yard.got(), yard.site().idle), (10, 0));
    assert_eq!((yard.left(STONE), yard.orders()[0].unwrap().0), (0, 58));
    let bids = yard.bids().0;
    yard.week();
    assert_eq!(yard.bids().0 - bids, 7, "for the rest of the week alone");
    assert_eq!(yard.orders()[0].unwrap().0, 58, "and orders nothing twice");
}

/// Somebody has taken a part of the order and the market fills: the site buys all but that part.
#[test]
fn never_more_than_the_bill() {
    let mut yard = Yard::bare();
    yard.fund(2 * HARBOUR);
    yard.week();
    let r = yard.row(STONE).unwrap();
    assert!(yard.board().take_lot(r, 0, 40, 0, -1));
    yard.stock();
    for week in 2..=16 {
        yard.week();
        let coming = yard.orders()[0].map_or(0, |(units, _)| units);
        assert!(
            i64::from(yard.got()) + coming <= i64::from(UNITS),
            "week {week}"
        );
    }
    assert_eq!((yard.got(), yard.site().steps), (UNITS - 40, 13));
    let left = yard.order(STONE).unwrap();
    assert_eq!(
        (left.open, left.reserved, left.escrow),
        (0, 40, 40 * STONE_REWARD)
    );
    let missing = 83 - yard.site().got[1];
    let open = yard.order(LUMBER).map(|q| q.open);
    assert_eq!(
        (open, missing),
        (Some(10), 10),
        "it falls with the bill's rest"
    );
    let r = yard.row(STONE).unwrap();
    deliver_to_poster(&mut yard.sim.context_mut().world, r, 40);
    yard.weeks(3);
    assert!(yard.site().is_done());
    assert_eq!((yard.got(), yard.escrows()), (UNITS, 0));
    assert_eq!(yard.left(STONE), 10_000 - (UNITS - 40));
}

/// Each builder gets its own coins back: a state, a house, which sets them aside again, and the
/// player.
#[test]
fn a_given_up_site_gets_its_coins_back() {
    let mut yard = Yard::bare();
    let gap = coin_gap(&yard.sim);
    yard.weeks(51);
    assert!(yard.escrows() > 0 && yard.site().idle == 51);
    yard.week();
    assert_eq!(
        (yard.site_count(), yard.escrows(), yard.purse()),
        (0, 0, HARBOUR)
    );
    assert_eq!(coin_gap(&yard.sim), gap);
    assert_saved_and_loaded(&yard.sim);

    let mut manor = Manor::new(IMPROVER);
    manor.review(12_500);
    let (cash, aside) = (manor.cash(), manor.aside());
    let paid: i64 = manor.week().iter().map(|r| r.amount).sum();
    assert!(paid > 0);
    assert_eq!((manor.cash(), manor.aside()), (cash - paid, aside - paid));
    (0..51).for_each(|_| drop(manor.week()));
    assert!(manor.work().is_none());
    assert_eq!((manor.cash(), manor.aside()), (cash, aside));

    let (mut yard, price) = Yard::bare_road();
    yard.week();
    assert_eq!(yard.player_coins() + yard.escrows(), price);
    assert!(yard.escrows() > 0);
    yard.weeks(51);
    assert_eq!((yard.site_count(), yard.escrows()), (0, 0));
    assert_eq!(yard.player_coins(), price);
}

#[test]
fn the_road_receipt_includes_escrow_released_after_the_site_buys() {
    let (mut yard, _) = Yard::bare_road();
    yard.week();
    yard.sim.context_mut().dispatch_events().unwrap();
    let poster = yard.poster();
    let held = |yard: &Yard| {
        yard.sim
            .world()
            .get::<RequestBoard>()
            .requests()
            .iter()
            .filter(|q| q.poster == poster)
            .map(|q| q.escrow)
            .sum::<i64>()
    };
    let before = held(&yard);
    assert!(before > 0);
    let turn = yard.sim.turn();
    for good in [STONE, LUMBER] {
        if let Some(r) = yard.row(good) {
            yard.board().set_deadline(r, turn);
        }
    }
    let report = yard.sim.step().unwrap();
    let mut roads = report.events.iter().filter_map(|event| match event {
        fes_sim::SimEventRecord::PlayerRoadWeek(road) => Some(road),
        _ => None,
    });
    let road = roads.next().expect("one active player road");
    assert!(roads.next().is_none());
    let after = held(&yard);
    assert!(after < before);
    assert_eq!(road.reserved, after - before);
    assert_eq!(road.remaining, (yard.site().promised() - after).max(0));
}

/// The coins of an order are out of the purse already: they are not promised a second time.
#[test]
fn coins_in_an_order_are_not_promised_twice() {
    let mut yard = Yard::bare();
    yard.week();
    assert!(yard.escrows() > 0);
    assert_eq!(yard.promised(), HARBOUR - yard.escrows());
}

/// The site is gone while the player and a flow are on their way with stone for it.
#[test]
fn a_late_cart_keeps_its_stone() {
    let mut yard = Yard::bare();
    yard.visit(20_000, 12);
    let coins = yard.player_coins();
    yard.weeks(2);
    yard.take(12);
    assert!(yard.player_coins() < coins, "a bond is held");
    let (r, turn) = (yard.row(STONE).unwrap(), yard.sim.turn());
    let source = yard.place;
    yard.board().send_flight(r, 10, source, turn + 60).unwrap();
    yard.weeks(50);
    assert_eq!(yard.site_count(), 0);
    assert_eq!((yard.player_coins(), yard.in_cart()), (coins, 12));
    land_flights(yard.sim.context_mut(), turn + 60);
    assert_eq!(yard.titled(yard.account), 10, "the builder paid for them");
    assert!(yard.sim.world().get::<RequestBoard>().flights().is_empty());
}

/// An order that ran out while paid stone was on the road: the site has it when it comes, and has
/// bought no other in its place.
#[test]
fn stone_on_the_road_outlives_its_order() {
    let mut yard = Yard::bare();
    yard.fund(2 * HARBOUR);
    yard.week();
    let (r, turn) = (yard.row(STONE).unwrap(), yard.sim.turn());
    let source = yard.place;
    yard.board().send_flight(r, 60, source, turn + 30).unwrap();
    let ctx = yard.sim.context_mut();
    sweep(&mut ctx.world, &mut ctx.events, turn + 8);
    assert_eq!(yard.orders(), [None, None]);
    yard.stock();
    yard.weeks(16);
    assert_eq!((yard.got(), yard.order(STONE)), (UNITS - 60, None));
    land_flights(yard.sim.context_mut(), turn + 30);
    assert_eq!((yard.got(), yard.titled(yard.account)), (UNITS, 0));
}

#[test]
fn the_player_can_supply_a_site() {
    let mut yard = Yard::bare();
    yard.visit(20_000, 12);
    let coins = yard.player_coins();
    yard.week();
    let id = request_id(yard.poster(), yard.good(STONE));
    yard.week();
    let reward = yard.order(STONE).unwrap().reward;
    yard.take(12);
    let gap = coin_gap(&yard.sim);
    let ctx = yard.sim.context_mut();
    run_alone(&mut RequestSystem::default(), ctx).unwrap();
    assert_eq!((yard.got(), yard.in_cart()), (12, 0));
    assert_eq!(yard.player_coins(), coins + 12 * reward);
    let paid = yard.paid_by_order(id);
    let kinds: Vec<_> = paid.iter().map(|r| (r.kind, r.amount)).collect();
    assert_eq!(kinds, [(SiteGoods, 12 * reward)]);
    assert_eq!(coin_gap(&yard.sim), gap);
}

#[test]
fn the_player_does_not_answer_its_own_site() {
    let (mut yard, _) = Yard::bare_road();
    yard.world_mut::<PlayerState>().node = yard.place;
    yard.weeks(2);
    let q = yard.order(STONE).expect("an order");
    let id = request_id(q.poster, q.good);
    let board = views::requests(yard.sim.context());
    assert!(board.requests.iter().all(|line| line.id != id));
    let take = PlayerCommand::TakeRequest {
        request: id,
        quantity: 1,
    };
    let answer = take.into_command().validate(yard.sim.context());
    let CommandResult::Error(why) = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(why, "This is your own request.");
}

/// Each counts its own lack less its own order, and gets its own goods.
#[test]
fn a_place_and_a_site_order_the_same_good() {
    let mut yard = Yard::bare();
    let (place, good, turn) = (yard.place, yard.good(STONE), yard.sim.turn());
    let town = NewRequest {
        poster: Poster::Town(place),
        node: place,
        good,
        min_grade: GoodId(good).grade(),
        quantity: 30,
        reward: STONE_REWARD,
        posted: turn,
        deadline: turn + 8,
    };
    let world = &mut yard.sim.context_mut().world;
    let r = post_funded(world, town, Account::Households(place));
    yard.week();
    assert_eq!(yard.orders()[0], Some((68, STONE_REWARD)));
    let ids = [Poster::Town(place), yard.poster()].map(|poster| request_id(poster, good));
    let board = yard.sim.world().get::<RequestBoard>();
    let found = ids.map(|id| board.find_id(id).map(|r| board.requests()[r].poster));
    assert_eq!(found, [Some(Poster::Town(place)), Some(yard.poster())]);
    deliver_to_poster(&mut yard.sim.context_mut().world, r, 30);
    assert_eq!(
        (yard.got(), yard.left(STONE)),
        (0, 30),
        "the place has its own"
    );
    assert_eq!(yard.orders()[0], Some((68, STONE_REWARD)));
}

#[test]
fn save_with_an_order_and_a_cart_on_the_way() {
    let mut yard = Yard::bare();
    yard.visit(20_000, 12);
    yard.weeks(2);
    yard.take(12);
    let (r, turn) = (yard.row(STONE).unwrap(), yard.sim.turn());
    let source = yard.place;
    yard.board().send_flight(r, 10, source, turn + 1).unwrap();
    assert_saved_and_loaded(&yard.sim);
    let sim = Simulation::load(
        (*yard.sim.context().services.database).clone(),
        (*yard.sim.context().services.map).clone(),
        &yard.sim.save(),
    );
    let mut loaded = Yard {
        sim: sim.expect("load"),
        ..yard
    };
    assert_eq!(loaded.order(STONE).unwrap().outstanding(), 68);
    set_turn(&mut loaded.sim, turn + 1);
    let ctx = loaded.sim.context_mut();
    run_alone(&mut RequestSystem::default(), ctx).unwrap();
    assert_eq!((loaded.got(), loaded.in_cart()), (22, 0));
    set_turn(&mut loaded.sim, turn + 2);
    assert_saved_and_loaded(&loaded.sim);
}

/// A save whose orders no site could have made is refused.
#[test]
fn an_order_must_fit_its_site() {
    let load = |change: fn(&mut Yard)| {
        let mut yard = Yard::bare();
        yard.week();
        change(&mut yard);
        let services = &yard.sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        let loaded = Simulation::load(db, map, &yard.sim.save());
        loaded.err().map(|why| why.to_string())
    };
    assert_eq!(load(|_| {}), None);
    let is_refused = |change| {
        let why = load(change);
        why.is_some_and(|why| why.contains("invalid order of a site"))
    };
    let full = |yard: &mut Yard| {
        let (at, mut work) = (yard.site_row(), yard.work().unwrap().clone());
        work.site.as_mut().unwrap().got[0] = UNITS - 67;
        let works = yard.world_mut::<TileWorks>();
        works.give_up(at);
        works.begin(work);
    };
    assert!(is_refused(full), "no room for the last unit");
    let unknown = |yard: &mut Yard| {
        let state = yard.world_mut::<BuildingState>();
        *state = BuildingState::new(state.wages_week.len());
    };
    assert!(load(unknown).is_some(), "nobody pays for it");
    let gone = |yard: &mut Yard| {
        let at = yard.site_row();
        yard.world_mut::<TileWorks>().give_up(at);
        yard.world_mut::<DevelopmentState>().projects.clear();
    };
    assert!(is_refused(gone), "an order of no site");
    let finer = |yard: &mut Yard| {
        yard.order_finer_stone();
    };
    assert!(is_refused(finer), "an entry in a grade it does not order");
    let finer_load = |yard: &mut Yard| {
        let (r, turn) = (yard.order_finer_stone(), yard.sim.turn());
        let source = yard.place;
        yard.board().send_flight(r, 1, source, turn + 30).unwrap();
        let ctx = yard.sim.context_mut();
        sweep(&mut ctx.world, &mut ctx.events, turn + 8);
        assert_eq!((yard.board().len(), yard.board().flights().len()), (0, 1));
    };
    assert!(is_refused(finer_load), "a load of such a grade");
}

#[test]
fn ids_of_three_posters_never_meet() {
    let mut seen = std::collections::BTreeSet::new();
    let posters = |id| [Poster::Facility(id), Poster::Town(id), Poster::Site(id)];
    for poster in (0..60).chain(99_980..100_000).flat_map(posters) {
        for good in [0, 1, 211, 4_095] {
            let id = request_id(poster, good);
            assert!(
                (0..i32::MAX).contains(&id) && seen.insert(id),
                "{poster:?} {good}"
            );
        }
    }
}

/// A site's number is not given again while the books of the quarter name its order.
#[test]
fn a_number_in_the_books_is_not_given_again() {
    let mut yard = Yard::bare();
    let work = Work {
        site: None,
        ..yard.work().unwrap().clone()
    };
    let begin = |yard: &mut Yard| {
        let ctx = yard.sim.context_mut();
        open_site(&mut ctx.world, &ctx.services, work.clone());
        yard.goods().last().unwrap().0
    };
    assert_eq!(yard.site().id, 0);
    yard.weeks(52);
    assert_saved_and_loaded(&yard.sim);
    assert_eq!((begin(&mut yard), begin(&mut yard)), (1, 2));
    // The last week of the quarter closes the books.
    set_turn(&mut yard.sim, 64);
    yard.sim.step().unwrap();
    assert_eq!(begin(&mut yard), 2, "the highest number");
    assert_eq!(yard.goods()[0].0, 0);

    // The books that are saved then name no order of the site that is gone.
    let mut yard = Yard::bare();
    yard.weeks(52);
    set_turn(&mut yard.sim, 64);
    let is_known = |yard: &Yard| {
        let state = yard.sim.world().get::<BuildingState>();
        state.orderer(0).is_some()
    };
    assert!(is_known(&yard));
    yard.sim.step().unwrap();
    assert!(!is_known(&yard));
    assert_saved_and_loaded(&yard.sim);
}

/// The week in which the coins of a site that is gone came back is in the books of its builder.
#[test]
fn the_refund_is_booked_from_the_account_of_the_site() {
    let mut yard = Yard::bare();
    yard.weeks(51);
    let ids = [STONE, LUMBER].map(|good| request_id(yard.poster(), yard.good(good)));
    let held = yard.escrows();
    yard.week();
    let back: Vec<Record> = ids.iter().flat_map(|&id| yard.paid_by_order(id)).collect();
    assert!(back
        .iter()
        .all(|r| (r.payee, r.kind) == (yard.account, Withdraw)));
    assert!(back.iter().map(|r| r.amount).sum::<i64>() >= held);
    let escrow = Account::RequestEscrow(ids[0]);
    assert_eq!(escrow.node(yard.sim.world()), yard.place);
}

/// A market within the reach of the carriers and out of the reach of the site.
fn far_market(yard: &Yard) -> (i32, usize) {
    let services = &yard.sim.context().services;
    let continent = &services.get::<NodeTable>().continent;
    let markets = yard.sim.world().get::<MarketStore>();
    let own = yard.cells(STONE);
    let near = services.get::<RoadDistances>().within(yard.place, 4);
    let cell = |&(node, _): &(i32, i32)| {
        let cell = markets.try_find_cell(node as usize, yard.good(STONE))?;
        let same = continent[node as usize] == continent[yard.place as usize];
        (same && !own.contains(&cell)).then_some((node, cell))
    };
    near.iter().find_map(cell).expect("another market")
}

/// Weeks of the whole engine in which one carrier with coins has stone for the site; what the site
/// got, and who was paid for it.
fn supplied(lod_mode: i32) -> (i32, Vec<Record>) {
    let (mut db, map) = load(free_data_dir());
    db.config.lod_mode = lod_mode;
    let mut yard = Yard::harbour_of(start((db, map)));
    open_guilds(&mut yard.sim);
    yard.level();
    yard.dry();
    let (source, cell) = far_market(&yard);
    let households = Account::Households(source);
    let seller = Account::Households(households.node(yard.sim.world()));
    let markets = yard.world_mut::<MarketStore>();
    assert!(markets.consign_owned(cell, seller, 2_000));
    let agents = yard.world_mut::<AgentTable>();
    let mut idle = (0..agents.count()).filter(|&a| agents.mode[a] == MODE_AUTOMATED);
    let a = idle.next().expect("a carrier");
    agents.mode.fill(MODE_AUTOMATED + 1);
    agents.mode[a] = MODE_AUTOMATED;
    (agents.home[a], agents.node[a]) = (source, source);
    (agents.destination[a], agents.arrival_turn[a]) = (-1, -1);
    agents.cash[a] = HARBOUR;
    yard.world_mut::<CargoTable>()
        .clear(merchant_holder(a as i32));
    let gap = coin_gap(&yard.sim);
    let id = request_id(yard.poster(), yard.good(STONE));
    let mut paid = Vec::new();
    for week in 0..8 {
        yard.sim.step().unwrap();
        assert_eq!(coin_gap(&yard.sim), gap, "week {week}");
        let records = yard.sim.world().journal.records().iter();
        paid.extend(
            records.filter(|r| r.payer == Account::RequestEscrow(id) && r.kind == SiteGoods),
        );
        assert_saved_and_loaded(&yard.sim);
    }
    (yard.got(), paid)
}

#[test]
fn a_merchant_brings_what_a_site_ordered() {
    let (got, paid) = supplied(1);
    assert!(got > 0);
    assert!(
        paid.iter().any(|r| matches!(r.payee, Account::Merchant(_))),
        "{paid:?}"
    );
}

#[test]
fn a_flow_brings_what_a_site_ordered() {
    let (got, paid) = supplied(2);
    assert!(got > 0);
    assert!(
        paid.iter()
            .any(|r| matches!(r.payee, Account::Households(_))),
        "{paid:?}"
    );
}
