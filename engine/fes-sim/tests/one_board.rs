//! One board that everybody reads (regional guilds design 8.3, RB1 and RB2): what a place sees
//! and when, from where an entry can be taken, and the guild it names.
use crate::common::trails::{node, TrailMap, EAST, WEST_CITY};
use crate::common::{self, build_written_roads};
use crate::requests_aggregate as flows;
use crate::requests_merchants as groups;
use crate::requests_player::gone;

use fes_core::GoodId;
use fes_data::{DataError, DataSource};
use fes_save::{read_save, write_save};
use fes_sim::agents::facilities::OWNER_PLAYER;
use fes_sim::agents::groups::KIND_GUILD;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::regional_guilds::{guild_region, GuildIndex};
use fes_sim::agents::requests::least::open_entry;
use fes_sim::agents::requests::player::PLAYER_GROUP;
use fes_sim::agents::requests::settle::withdraw_facility;
use fes_sim::agents::requests::{request_id, NewRequest, Poster, RequestBoard, Take};
use fes_sim::agents::{FacilityTable, GroupTable};
use fes_sim::commands::requests::TakeRequest;
use fes_sim::economy::MarketStore;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::views::{self, RequestView};
use fes_sim::world::NodeTable;
use fes_sim::{Command, CommandResult, Simulation};

const CITY: &str = "aur_n1_r2_c1";
const NEAR: &str = "aur_n1_r2_c2";
const ACROSS: &str = "bor_n1_r1_c2";
const SEA_WEEKS: i32 = 4;
const REWARD: i64 = 50_000;
const QUIET: [&str; 1] = ["facility.dividend_permille,0"];

/// An entry of last week with coins handed to its payer first; its index.
fn post(sim: &mut Simulation, poster: Poster, node: i32, good: i32, deadline: i32) -> usize {
    common::open_guilds(sim);
    let turn = sim.context().turn();
    let new = NewRequest {
        poster,
        node,
        good,
        min_grade: GoodId(good).grade(),
        quantity: 10,
        reward: REWARD,
        posted: turn - 1,
        deadline: turn + deadline,
    };
    let payer = match poster {
        Poster::Facility(f) => Account::Facility(f),
        Poster::Town(_) => Account::Noble(node),
        Poster::Site(_) => unreachable!("no site orders here"),
    };
    let ctx = sim.context_mut();
    let (coins, kind) = (REWARD * 10, TransferKind::Seeding);
    transfer(&mut ctx.world, Account::Genesis, payer, coins, kind);
    open_entry(&mut ctx.world, &ctx.services, new, &[(payer, coins)]).expect("a paid entry")
}

fn traded(sim: &Simulation, node: i32) -> i32 {
    let markets = sim.world().get::<MarketStore>();
    let mut goods = 0..markets.good_weight.len() as i32;
    let sells = |&good: &i32| markets.try_find_cell(node as usize, good).is_some();
    goods.find(sells).expect("a market")
}

fn stand(sim: &mut Simulation, node: i32) {
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.node = node;
    player.travel_destination = -1;
    player.coins.fill(1_000_000_000);
}

fn id(sim: &Simulation, r: usize) -> i32 {
    let q = sim.world().get::<RequestBoard>().requests()[r];
    request_id(q.poster, q.good)
}

fn read(sim: &Simulation, id: i32) -> Option<RequestView> {
    let listed = views::requests(sim.context()).requests;
    listed.into_iter().find(|line| line.id == id)
}

fn take(sim: &Simulation, request: i32) -> CommandResult {
    let quantity = 1;
    TakeRequest { request, quantity }.validate(sim.context())
}

fn refused(sim: &Simulation, request: i32, reason: &str) {
    let CommandResult::Error(why) = take(sim, request) else {
        panic!("taken, not refused: {reason}");
    };
    assert_eq!(why, reason);
}

/// The weeks after its making in which the board of `from` shows an entry of `at`.
fn weeks_seen(from: &str, at: &str) -> Vec<i32> {
    let mut sim = build_written_roads(&QUIET);
    let (from, at) = (node(&sim, from), node(&sim, at));
    let good = traded(&sim, at);
    let r = post(&mut sim, Poster::Town(at), at, good, 30);
    let board = sim.world().get::<RequestBoard>();
    let posted = board.requests()[r].posted;
    let nodes = sim.context().services.get::<NodeTable>();
    let seen = |&week: &i32| {
        let mut rows = board.seen_from(nodes, from, posted + week, SEA_WEEKS);
        rows.any(|row| row == r)
    };
    (0..7).filter(seen).collect()
}

#[test]
fn an_entry_is_seen_on_the_continent_the_next_week() {
    assert_eq!(weeks_seen(CITY, NEAR), [1, 2, 3, 4, 5, 6]);
    assert_eq!(weeks_seen(NEAR, NEAR), [1, 2, 3, 4, 5, 6], "nor at home");
}

#[test]
fn across_the_sea_after_four() {
    assert_eq!(weeks_seen(CITY, ACROSS), [4, 5, 6]);
}

/// The two cities of the trail map six turns apart, so the villages behind them are seven off.
struct LongRoad(TrailMap);

impl DataSource for LongRoad {
    fn exists(&self, name: &str) -> bool {
        self.0.exists(name)
    }

    fn read_text(&self, name: &str) -> Result<String, DataError> {
        let text = self.0.read_text(name)?;
        let routes = name == "map_routes.csv";
        Ok(if routes {
            text.replace(",2,1,2,,", ",6,1,2,,")
        } else {
            text
        })
    }
}

/// An entry of the east village, with the player in the west city; the village and the entry.
fn seven_apart() -> (Simulation, i32, usize) {
    let map = LongRoad(TrailMap::new(&QUIET).without_tiles());
    let mut sim = common::build(&map, 42);
    let (from, to) = (node(&sim, WEST_CITY), node(&sim, EAST));
    let good = traded(&sim, to);
    let r = post(&mut sim, Poster::Town(to), to, good, 30);
    stand(&mut sim, from);
    (sim, to, r)
}

#[test]
fn seen_from_seven_turns_away_and_not_taken_from_there() {
    let (sim, _, r) = seven_apart();
    let line = read(&sim, id(&sim, r)).expect("on the board");
    assert_eq!((line.take, line.turns_away), (Take::TooFar(7), 7));
    refused(&sim, line.id, "The request is too far away.");
}

#[test]
fn going_there_makes_it_takeable() {
    let (mut sim, to, r) = seven_apart();
    stand(&mut sim, to);
    let line = read(&sim, id(&sim, r)).expect("on the board");
    assert_eq!((line.take, line.turns_away), (Take::Now, 0));
    assert_eq!(take(&sim, line.id), CommandResult::Ok);
}

#[test]
fn across_the_sea_nothing_is_taken_within_the_reach() {
    let mut sim = build_written_roads(&QUIET);
    let (here, there) = (node(&sim, CITY), node(&sim, ACROSS));
    let good = traded(&sim, there);
    let r = post(&mut sim, Poster::Town(there), there, good, 30);
    stand(&mut sim, here);
    let id = id(&sim, r);
    assert_eq!(read(&sim, id), None, "not known yet");
    refused(&sim, id, "Unknown request.");
    sim.context_mut().world.get_mut::<fes_sim::SimClock>().turn += 3;
    let line = read(&sim, id).expect("on the board");
    assert_eq!((line.take, line.turns_away), (Take::TooFar(4), 4));
    refused(&sim, id, "The request is too far away.");
}

/// The first good a place trades whose trade has a craft guild in the region, or has none.
fn good_with_craft(sim: &Simulation, place: i32, has: bool) -> (i32, Option<i32>, Option<i32>) {
    let services = &sim.context().services;
    let region = guild_region(services.get::<NodeTable>(), place);
    let guilds = GuildIndex::of(sim.world().get::<GroupTable>());
    let markets = sim.world().get::<MarketStore>();
    let good = (0..markets.good_weight.len() as i32)
        .filter(|&good| markets.try_find_cell(place as usize, good).is_some())
        .find(|&good| guilds.craft(region, trade(sim, good)).is_some() == has)
        .expect("such a good");
    let craft = guilds.craft(region, trade(sim, good));
    (good, craft, guilds.merchants(region))
}

fn trade(sim: &Simulation, good: i32) -> i32 {
    sim.context().services.database.goods[good as usize].category_index
}

fn guild_of(sim: &mut Simulation, place: i32, good: i32) -> Option<i32> {
    let r = post(sim, Poster::Town(place), place, good, 30);
    stand(sim, place);
    let line = read(sim, id(sim, r)).expect("on the board");
    let q = sim.world().get::<RequestBoard>().requests()[r];
    assert_eq!(q.guild, line.guild, "the player reads the same guild");
    (q.guild >= 0).then_some(q.guild)
}

#[test]
fn it_names_the_guild_that_received_it() {
    let mut sim = build_written_roads(&QUIET);
    let place = node(&sim, CITY);
    let (good, craft, _) = good_with_craft(&sim, place, true);
    assert_eq!(guild_of(&mut sim, place, good), craft);
    let services = &sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let loaded = Simulation::load(db, map, &sim.save()).expect("a sound save");
    assert_eq!(
        loaded.world().get::<RequestBoard>().requests(),
        sim.world().get::<RequestBoard>().requests()
    );
}

#[test]
fn without_a_maker_in_the_region_the_merchant_guild_receives_it() {
    let mut sim = build_written_roads(&QUIET);
    let place = node(&sim, CITY);
    let (good, craft, merchants) = good_with_craft(&sim, place, false);
    assert!(craft.is_none() && merchants.is_some());
    assert_eq!(guild_of(&mut sim, place, good), merchants);
}

#[test]
fn a_save_whose_entry_names_no_guild_is_refused() {
    let mut sim = build_written_roads(&QUIET);
    let place = node(&sim, CITY);
    let good = traded(&sim, place);
    let guild = guild_of(&mut sim, place, good).expect("a guild");
    let groups = sim.world().get::<GroupTable>();
    let firm = groups.kind.iter().position(|&kind| kind != KIND_GUILD);
    let (header, sections) = read_save(&sim.save()).expect("a save");
    let loads = |other: i32| {
        let mut sections = sections.clone();
        let mut board = sections.iter_mut().filter(|s| s.key == "agents.requests");
        let data = &mut board.next().expect("the board").bytes;
        assert_eq!(data[66..70], guild.to_le_bytes());
        data[66..70].copy_from_slice(&other.to_le_bytes());
        let services = &sim.context().services;
        let (db, map) = ((*services.database).clone(), (*services.map).clone());
        Simulation::load(db, map, &write_save(&header, &sections)).map(|_| ())
    };
    assert!(loads(-1).is_ok(), "none");
    for other in [firm.expect("a firm") as i32, groups.count() as i32, -2] {
        let error = loads(other).expect_err("refused").to_string();
        assert!(error.contains("invalid guild of a request"), "{error}");
    }
}

#[test]
fn the_board_lists_facilities_and_places_alike() {
    let mut sim = build_written_roads(&QUIET);
    let [here, near, across] = [CITY, NEAR, ACROSS].map(|key| node(&sim, key));
    let facilities = sim.world().get::<FacilityTable>();
    let f = (0..facilities.count())
        .find(|&f| facilities.node[f] == near && facilities.owner[f] != OWNER_PLAYER)
        .expect("a facility nearby");
    let [good, abroad] = [near, across].map(|place| traded(&sim, place));
    sim.context_mut().world.get_mut::<fes_sim::SimClock>().turn = 4;
    let shop = post(&mut sim, Poster::Facility(f as i32), near, good, 20);
    let town = post(&mut sim, Poster::Town(near), near, good, 9);
    let twin = post(&mut sim, Poster::Town(here), here, good, 9);
    let far = post(&mut sim, Poster::Town(across), across, abroad, 5);
    sim.context_mut().world.get_mut::<fes_sim::SimClock>().turn = 7;
    stand(&mut sim, here);
    let ids = [twin, town, shop, far].map(|r| id(&sim, r));
    let listed = views::requests(sim.context()).requests;
    let mine: Vec<_> = listed
        .iter()
        .filter(|line| ids.contains(&line.id))
        .collect();
    let order: Vec<_> = mine.iter().map(|line| line.id).collect();
    assert_eq!(
        order, ids,
        "this continent first, then the deadline, then the number"
    );
    let kinds: Vec<_> = mine.iter().map(|line| line.poster_kind).collect();
    assert_eq!(kinds, [1, 1, 0, 1]);
}

#[test]
fn on_the_road_it_is_read_and_nothing_can_be_taken() {
    for mut away in gone() {
        let sim = &mut away.sim;
        let town = sim.world().get::<PlayerState>().node;
        let world = &mut sim.context_mut().world;
        let facilities = world.get_mut::<FacilityTable>();
        let own = (0..facilities.count()).find(|&f| facilities.level[f] > 0);
        facilities.owner[own.unwrap()] = OWNER_PLAYER;
        let [held, open] = [2, 5].map(|good| post(sim, Poster::Town(town), town, good, 9));
        let board = sim.context_mut().world.get_mut::<RequestBoard>();
        assert!(board.take_lot(held, PLAYER_GROUP, 5, 15, 0));
        let seen = views::requests(sim.context());
        assert!(seen.on_the_road);
        assert!(seen.requests.iter().any(|line| line.id == id(sim, open)));
        for line in &seen.requests {
            assert_eq!((line.take, line.turns_away), (Take::NoWay, -1));
        }
        assert_eq!(seen.lot.expect("the lot").id, id(sim, held));
        assert!(!seen.facilities.is_empty());
        let board = sim.context_mut().world.get_mut::<RequestBoard>();
        board.end_lot(PLAYER_GROUP, 0, 0);
        assert_ne!(take(sim, id(sim, open)), CommandResult::Ok);
    }
}

/// Takes the entry of a scene back and makes it again, dated `weeks` ago.
pub(crate) fn post_again(sim: &mut Simulation, f: usize, weeks: i32) {
    let turn = sim.context().turn();
    let q = sim.world().get::<RequestBoard>().requests()[0];
    let ctx = sim.context_mut();
    withdraw_facility(&mut ctx.world, &mut ctx.events, turn, f);
    let new = NewRequest {
        poster: q.poster,
        node: q.node,
        good: q.good,
        min_grade: q.min_grade,
        quantity: q.open,
        reward: q.reward,
        posted: turn - weeks,
        deadline: q.deadline,
    };
    let paid = [(Account::Facility(f as i32), q.escrow)];
    open_entry(&mut ctx.world, &ctx.services, new, &paid).expect("a paid entry");
}

/// Whether somebody takes from the entry of a scene in one week.
pub(crate) fn taken(sim: &mut Simulation) -> bool {
    let poster = sim.world().get::<RequestBoard>().requests()[0].poster;
    sim.step().expect("step");
    let mut rows = sim.world().get::<RequestBoard>().requests().iter();
    let own = rows.find(|q| q.poster == poster && !q.closed);
    own.expect("the entry").reserved > 0
}

#[test]
fn nobody_takes_in_the_week_of_posting() {
    let detailed = || groups::scene(&[], 4_000, true);
    let aggregate = || flows::scene(&[], 20, 6, 1, 1);
    assert!(
        taken(&mut detailed().sim) && taken(&mut aggregate().sim),
        "last week's"
    );
    let (mut groups, mut flows) = (detailed(), aggregate());
    post_again(&mut groups.sim, groups.f, 0);
    assert!(!taken(&mut groups.sim), "merchants");
    post_again(&mut flows.sim, flows.f, 0);
    assert!(!taken(&mut flows.sim), "flows");
}

#[test]
fn one_and_eight_workers_take_the_same() {
    let run = |workers: usize| {
        let mut s = groups::scene(&[], 4_000, true);
        s.sim.set_workers(workers);
        let mut lots = 0;
        for _ in 0..8 {
            s.sim.step().expect("step");
            lots += s.sim.world().get::<RequestBoard>().lots().len();
        }
        (lots, s.sim.world_hash())
    };
    let one = run(1);
    assert!(one.0 > 0, "somebody took a lot");
    assert_eq!(one, run(8));
}
