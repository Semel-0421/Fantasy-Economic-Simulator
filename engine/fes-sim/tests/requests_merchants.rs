//! Merchants take requests (economy-flow spec 6.4): weighing, the bond, the road hop by hop, the
//! payment from escrow, the deadline, bankruptcy and saving mid-delivery.
use crate::common;

use common::{build_written_roads, continent_count, continent_money, written_roads_config};
use fes_sim::agents::facilities::MODE_AUTOMATED;
use fes_sim::agents::requests::least::open_entry;
use fes_sim::agents::requests::{NewRequest, Poster, RequestBoard};
use fes_sim::agents::{AgentTable, CargoTable, FacilityTable, InputStore, LodState};
use fes_sim::economy::MarketStore;
use fes_sim::stats::Account;
use fes_sim::world::{NodeTable, RoadDistances, RouteTable};
use fes_sim::Simulation;

const NO_DIVIDENDS: &str = "facility.dividend_permille,0";
pub(crate) const UNITS: i64 = 20;
const MERCHANT_HOLDER_BASE: i32 = 2 << 28;

pub(crate) struct Scene {
    pub(crate) sim: Simulation,
    /// The poster facility, its node and the good.
    pub(crate) f: usize,
    pub(crate) node: i32,
    pub(crate) good: i32,
    /// The merchant group, and the node it starts at (the source market).
    pub(crate) a: usize,
    pub(crate) source: i32,
    pub(crate) price: i64,
    pub(crate) money0: Vec<i64>,
}

fn find_one_input_facility(sim: &Simulation) -> (usize, i32) {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    let markets = sim.world().get::<MarketStore>();
    for f in 0..facilities.count() {
        let def = &db.facilities[facilities.def_index[f] as usize];
        let recipe = &db.recipes[def.method(db.era()).recipe];
        if def.state_owned || recipe.inputs.len() != 1 || !recipe.aids.is_empty() {
            continue;
        }
        let good = recipe.inputs[0].good.0;
        if markets
            .try_find_cell(facilities.node[f] as usize, good)
            .is_some()
        {
            return (f, good);
        }
    }
    panic!("no facility with one input");
}

/// A request of last week for `good` at facility `f`, escrow taken from its cash.
fn post(sim: &mut Simulation, f: usize, good: i32, reward: i64, deadline: i32) -> usize {
    let node = sim.world().get::<FacilityTable>().node[f];
    let turn = sim.context().turn();
    let new = NewRequest {
        poster: Poster::Facility(f as i32),
        node,
        good,
        min_grade: fes_core::GoodId(good).grade(),
        quantity: UNITS,
        reward,
        posted: turn - 1,
        deadline,
    };
    let paid = [(Account::Facility(f as i32), reward * UNITS)];
    let ctx = sim.context_mut();
    open_entry(&mut ctx.world, &ctx.services, new, &paid).expect("a paid entry")
}

fn reachable_source(sim: &Simulation, node: i32, good: i32) -> i32 {
    let roads = sim.context().services.get::<RoadDistances>();
    let detailed = &sim.context().services.get::<LodState>().detail;
    let continent = &sim.context().services.get::<NodeTable>().continent;
    let markets = sim.world().get::<MarketStore>();
    roads
        .within(node, 3)
        .iter()
        .map(|&(n, _)| n)
        .find(|&n| {
            continent[n as usize] == continent[node as usize]
                && markets.try_find_cell(n as usize, good).is_some()
                && detailed[n as usize] == detailed[node as usize]
        })
        .expect("a market of the good within reach")
}

/// A world with a request at facility `f` and one group with no cargo at a market that stocks the
/// good: the poster's own (`far` false) or another within road reach. No other market has stock, and
/// no maker beside the poster could fill the request from its output.
pub(crate) fn scene(extra: &[&str], reward_permille: i64, far: bool) -> Scene {
    let mut config = vec![NO_DIVIDENDS];
    config.extend_from_slice(extra);
    let mut sim = common::build(&written_roads_config(&config), 42);
    common::open_guilds(&mut sim);
    let (f, good) = find_one_input_facility(&sim);
    let node = sim.world().get::<FacilityTable>().node[f];
    let source = if far {
        reachable_source(&sim, node, good)
    } else {
        node
    };
    let source_cell = sim
        .world()
        .get::<MarketStore>()
        .try_find_cell(source as usize, good)
        .unwrap();
    {
        let seller = fes_sim::stats::Account::Households(
            fes_sim::stats::Account::Households(source).node(sim.world()),
        );
        let markets = sim.context_mut().world.get_mut::<MarketStore>();
        clear_lots(markets);
        assert!(markets.consign_owned(source_cell, seller, 5_000));
    }
    let price = i64::from(sim.world().get::<MarketStore>().price[source_cell]);
    {
        let store = sim.context_mut().world.get_mut::<InputStore>();
        let held: Vec<(i32, i64)> = store.slots(f).iter().map(|s| (s.good, s.qty)).collect();
        for (g, q) in held {
            store.take(f, g, q);
        }
    }
    let facilities = sim.context_mut().world.get_mut::<FacilityTable>();
    facilities.cash[f] = 1_000_000_000;
    for other in (0..facilities.count()).filter(|&other| other != f) {
        if facilities.node[other] == node {
            facilities.level[other] = 0;
        }
    }
    let a = {
        let w = &mut sim.context_mut().world;
        let agents = w.get_mut::<AgentTable>();
        let a = (0..agents.count())
            .find(|&a| agents.mode[a] == MODE_AUTOMATED)
            .expect("an automated group");
        agents.home[a] = source;
        agents.node[a] = source;
        agents.destination[a] = -1;
        agents.arrival_turn[a] = -1;
        agents.cash[a] = 1_000_000;
        for other in 0..agents.count() {
            if other != a {
                agents.mode[other] = MODE_AUTOMATED + 1;
            }
        }
        w.get_mut::<CargoTable>()
            .clear(MERCHANT_HOLDER_BASE + a as i32);
        a
    };
    let turn = sim.context().turn();
    post(&mut sim, f, good, price * reward_permille / 1000, turn + 8);
    let money0 = money(&sim);
    Scene {
        sim,
        f,
        node,
        good,
        a,
        source,
        price,
        money0,
    }
}

fn clear_lots(markets: &mut MarketStore) {
    for cell in 0..markets.cell_count() {
        for lot in markets.quote_owned(cell, fes_sim::stats::Account::Genesis, i32::MAX) {
            markets.withdraw_owned(cell, lot.owner, lot.units);
        }
    }
}

fn board(sim: &Simulation) -> &RequestBoard {
    sim.world().get::<RequestBoard>()
}

fn group_cash(s: &Scene) -> i64 {
    s.sim.world().get::<AgentTable>().cash[s.a]
}

fn held(s: &Scene) -> i64 {
    s.sim.world().get::<InputStore>().held(s.f, s.good)
}

fn step(s: &mut Scene) {
    s.sim.step().expect("step");
}

#[test]
fn merchant_takes_a_better_request_over_free_trade() {
    let mut s = scene(&[], 4000, true);
    assert_ne!(s.source, s.node, "goods of the wanting place fill nothing");
    for _ in 0..12 {
        step(&mut s);
        if held(&s) > 0 {
            break;
        }
    }
    assert!(
        held(&s) > 0,
        "the group bought at the source and delivered here"
    );
    assert!(group_cash(&s) > 0);
    assert!(board(&s.sim).lot_of(s.a as i32).is_none());
    assert_money(&s, "after delivery");
}

#[test]
fn merchant_keeps_free_trade_when_it_pays_more() {
    // The reward beats the prices around by a tenth, a trip of its own by more (at four times the
    // price the first week ends with a lot). Later weeks are left out: the shelf it buys from
    // empties, and the reward follows its price.
    let mut s = scene(&[], 500, true);
    step(&mut s);
    assert!(board(&s.sim).lot_of(s.a as i32).is_none());
    assert_eq!(board(&s.sim).requests()[0].reserved, 0);
    let cargo = s.sim.world().get::<CargoTable>();
    let own = cargo.quantity_of(MERCHANT_HOLDER_BASE + s.a as i32, s.good);
    assert!(own > 0, "it trades the same good on its own account");
}

/// Production eats every grade, so a store full of another one has no room for the wanted one.
#[test]
fn merchant_brings_nothing_to_a_store_full_of_another_grade() {
    let mut s = scene(&[], 4000, true);
    common::overfill_with_another_grade(&mut s.sim, s.f, s.good);
    for _ in 0..3 {
        step(&mut s);
        assert!(board(&s.sim).lot_of(s.a as i32).is_none());
    }
}

#[test]
fn delivery_pays_escrow_and_returns_bond() {
    let mut s = scene(&[], 4000, true);
    let escrow0 = board(&s.sim).requests()[0].escrow;
    step(&mut s);
    let lot = *board(&s.sim).lot_of(s.a as i32).expect("took a lot");
    assert!(lot.bond > 0);
    assert_eq!(
        lot.bond,
        RequestBoard::bond_for(100, 4 * s.price, lot.units)
    );
    assert_eq!(board(&s.sim).requests()[0].reserved, lot.units);
    assert_money(&s, "lot taken");
    let mut weeks = 0;
    while board(&s.sim).lot_of(s.a as i32).is_some() {
        step(&mut s);
        assert_money(&s, "on the road");
        weeks += 1;
        assert!(weeks < 12, "the lot is delivered or ended");
    }
    assert_eq!(held(&s), lot.units, "the goods reached the poster");
    assert_eq!(board(&s.sim).bond_coins(), 0, "the bond is back");
    let mine = board(&s.sim)
        .requests()
        .iter()
        .find(|q| q.poster == Poster::Facility(s.f as i32) && q.good == s.good);
    assert!(mine.is_none_or(|q| q.reserved == 0 && q.escrow < escrow0));
}

/// The tables may be built again while the group carries the lot: it goes on by the fastest way.
#[test]
fn a_lot_under_way_outlives_the_entry_it_was_chosen_by() {
    let mut s = scene(&[], 4000, true);
    let (group, source) = (s.a as i32, s.source);
    let ctx = s.sim.context_mut();
    let requests = ctx.world.get_mut::<RequestBoard>();
    assert!(requests.take_lot(0, group, UNITS, 0, source));
    requests.set_bought(group);
    ctx.world.get_mut::<CargoTable>().add_with_basis(
        MERCHANT_HOLDER_BASE + group,
        s.good,
        UNITS as i32,
        None,
    );
    let none = RoadDistances::build(ctx.services.get(), ctx.services.get(), 0);
    assert_eq!(none.turns(source, s.node), None);
    *ctx.services.get_mut::<RoadDistances>() = none;
    let mut weeks = 0;
    while board(&s.sim).lot_of(group).is_some() {
        step(&mut s);
        weeks += 1;
        assert!(weeks < 12, "the lot is delivered or ended");
    }
    assert_eq!(held(&s), UNITS, "the goods reached the poster");
}

#[test]
fn late_delivery_forfeits_bond_to_poster() {
    let mut s = scene(&["request.bond_permille,1000"], 4000, true);
    step(&mut s);
    let lot = *board(&s.sim).lot_of(s.a as i32).expect("took a lot");
    // The deadline falls before the goods arrive.
    let turn = s.sim.context().turn();
    s.sim
        .context_mut()
        .world
        .get_mut::<RequestBoard>()
        .set_deadline(0, turn);
    s.sim
        .context_mut()
        .world
        .get_mut::<AgentTable>()
        .arrival_turn[s.a] += 5;
    let cash0 = s.sim.world().get::<FacilityTable>().cash[s.f];
    let escrow = board(&s.sim).requests()[0].escrow;
    let ctx = s.sim.context_mut();
    fes_sim::agents::requests::settle::sweep(&mut ctx.world, &mut ctx.events, turn);
    assert!(
        board(&s.sim)
            .lot_of(s.a as i32)
            .is_none_or(|l| l.bond != lot.bond),
        "the reservation ended"
    );
    assert_eq!(board(&s.sim).bond_coins(), 0);
    let gain = s.sim.world().get::<FacilityTable>().cash[s.f] - cash0;
    assert_eq!(
        gain,
        escrow + lot.bond,
        "escrow refunded and bond forfeited"
    );
    assert_money(&s, "after the deadline");
}

#[test]
fn bankrupt_merchant_releases_its_lot() {
    let mut s = scene(&["request.bond_permille,1000"], 4000, true);
    step(&mut s);
    let lot = *board(&s.sim).lot_of(s.a as i32).expect("took a lot");
    let cash0 = s.sim.world().get::<FacilityTable>().cash[s.f];
    let weeks = s
        .sim
        .context()
        .services
        .database
        .config
        .merchant_bankrupt_weeks;
    {
        let agents = s.sim.context_mut().world.get_mut::<AgentTable>();
        agents.cash[s.a] = -1;
        agents.arrival_turn[s.a] += 5;
    }
    common::owe_upkeep(&mut s.sim, s.a, weeks, 1);
    fes_sim::agents::MerchantSystem::default().run_detailed(s.sim.context_mut());
    assert!(board(&s.sim).lot_of(s.a as i32).is_none());
    let q = board(&s.sim).requests()[lot.request];
    assert_eq!(q.reserved, 0, "the units are back on the board");
    assert!(q.open >= lot.units);
    assert_eq!(board(&s.sim).bond_coins(), 0);
    let gain = s.sim.world().get::<FacilityTable>().cash[s.f] - cash0;
    assert_eq!(gain, lot.bond, "the forfeited bond went to the poster");
}

#[test]
fn unstocked_good_is_never_taken_and_reward_stops_at_cap() {
    let mut s = scene(&[], 2000, true);
    let first = board(&s.sim).requests()[0].reward;
    let mut top = first;
    let mut requests = fes_sim::agents::requests::post::RequestSystem::default();
    let mut merchants = fes_sim::agents::MerchantSystem::default();
    for _ in 0..7 {
        let ctx = s.sim.context_mut();
        clear_lots(ctx.world.get_mut::<MarketStore>());
        fes_sim::System::execute(&mut requests, ctx).unwrap();
        merchants.run_detailed(ctx);
        ctx.clock_mut().advance();
        assert!(board(&s.sim).lot_of(s.a as i32).is_none(), "nothing to buy");
        for q in board(&s.sim).requests() {
            if q.poster == Poster::Facility(s.f as i32) && q.good == s.good && !q.closed {
                top = top.max(q.reward);
            }
        }
    }
    // The rise is capped by the poster's break-even (never below its start reward).
    assert!(top >= first);
    assert!(
        top <= first * 3,
        "the reward stops at the cap: {top} from {first}"
    );
}

#[test]
fn save_mid_delivery_resumes_identically() {
    let mut s = scene(&[], 4000, true);
    step(&mut s);
    assert!(board(&s.sim).lot_of(s.a as i32).is_some());
    let services = &s.sim.context().services;
    let mut loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &s.sim.save(),
    )
    .expect("load");
    assert_eq!(s.sim.world_hash(), loaded.world_hash());
    for _ in 0..6 {
        s.sim.step().unwrap();
        loaded.step().unwrap();
        assert_eq!(s.sim.world_hash(), loaded.world_hash());
    }
}

#[test]
fn next_hop_follows_the_shortest_path() {
    let sim = build_written_roads(&[]);
    let routes = sim.context().services.get::<RouteTable>();
    let roads = sim.context().services.get::<RoadDistances>();
    let nodes = sim.context().services.get::<NodeTable>().count() as i32;
    let mut checked = 0;
    for from in 0..nodes {
        for &(to, turns) in roads.within(from, 8) {
            let r = roads.next_hop(routes, from, to).expect("a hop") as usize;
            let next = routes.to[r];
            assert_eq!(
                routes.travel_turns[r] + roads.turns(next, to).unwrap(),
                turns
            );
            assert_eq!(
                routes.cost_per_unit[r] + roads.cost(next, to).unwrap(),
                roads.cost(from, to).unwrap()
            );
            checked += 1;
        }
    }
    assert!(checked > 100);
    assert_eq!(roads.next_hop(routes, 0, 0), None);
}

fn money(sim: &Simulation) -> Vec<i64> {
    (0..continent_count(sim))
        .map(|c| continent_money(sim, c))
        .collect()
}

/// The coins on every continent are what they were when the scene was set up.
fn assert_money(s: &Scene, what: &str) {
    assert_eq!(s.money0, money(&s.sim), "{what}");
}
