//! Loaded takes (request-board plan, Task 3; `request.loaded_takes`): a group carrying a good may
//! deliver its own units to a request for it. Each test runs the scripted world of
//! `requests_merchants` with a group that holds 20 units at a node whose market has no cell for the
//! good, so it cannot sell them where it stands and reaches its decision point loaded.
use crate::common;

use common::{continent_count, continent_money, sample_config};
use fes_sim::agents::cargo::merchant_holder;
use fes_sim::agents::facilities::MODE_AUTOMATED;
use fes_sim::agents::policy::PolicyState;
use fes_sim::agents::requests::tally::{RequestOutcome, RequestTally};
use fes_sim::agents::requests::{settle, Lot, NewRequest, Poster, Request, RequestBoard};
use fes_sim::agents::{AgentTable, CargoTable, FacilityTable, InputStore, LodState};
use fes_sim::economy::MarketStore;
use fes_sim::world::{NodeTable, RoadDistances};
use fes_sim::Simulation;

const CARRIED: i32 = 20;
const WANTED: i64 = 10;

struct Scene {
    sim: Simulation,
    /// The poster facility, its node and the good.
    f: usize,
    good: i32,
    /// The loaded group, and the node it stands at.
    a: usize,
    at: i32,
    reward: i64,
    money0: Vec<i64>,
}

/// A facility with one input its own market stocks, and a node within reach, on its continent and
/// stepped alike, whose market has no cell for that input.
fn poster_and_stand(sim: &Simulation) -> (usize, i32, i32) {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    let markets = sim.world().get::<MarketStore>();
    let roads = sim.context().services.get::<RoadDistances>();
    let detail = &sim.context().services.get::<LodState>().detail;
    let continent = &sim.context().services.get::<NodeTable>().continent;
    for f in 0..facilities.count() {
        let def = &db.facilities[facilities.def_index[f] as usize];
        let recipe = &db.recipes[def.recipe];
        if def.state_owned || recipe.inputs.len() != 1 || !recipe.aids.is_empty() {
            continue;
        }
        let (good, node) = (recipe.inputs[0].good.0, facilities.node[f]);
        if markets.try_find_cell(node as usize, good).is_none() {
            continue;
        }
        let stand = roads.within(node, 3).iter().map(|&(n, _)| n).find(|&n| {
            continent[n as usize] == continent[node as usize]
                && detail[n as usize] == detail[node as usize]
                && markets.try_find_cell(n as usize, good).is_none()
        });
        if let Some(at) = stand {
            return (f, good, at);
        }
    }
    panic!("no poster with a reachable node that lacks its input");
}

fn scene(extra: &[&str]) -> Scene {
    let mut config = vec!["facility.dividend_permille,0", "merchants.weigh_sales,0"];
    config.extend_from_slice(extra);
    let mut sim = common::build(&sample_config(&config), 42);
    let (f, good, at) = poster_and_stand(&sim);
    clear_lots(sim.context_mut().world.get_mut::<MarketStore>());
    {
        let store = sim.context_mut().world.get_mut::<InputStore>();
        let held: Vec<(i32, i64)> = store.slots(f).iter().map(|s| (s.good, s.qty)).collect();
        for (g, q) in held {
            store.take(f, g, q);
        }
    }
    sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = 1_000_000_000;
    let a = {
        let w = &mut sim.context_mut().world;
        let agents = w.get_mut::<AgentTable>();
        let a = (0..agents.count())
            .find(|&a| agents.mode[a] == MODE_AUTOMATED)
            .expect("an automated group");
        agents.home[a] = at;
        agents.node[a] = at;
        agents.destination[a] = -1;
        agents.arrival_turn[a] = -1;
        agents.cash[a] = 1_000_000;
        for other in 0..agents.count() {
            if other != a {
                agents.mode[other] = MODE_AUTOMATED + 1;
            }
        }
        let cargo = w.get_mut::<CargoTable>();
        cargo.clear(merchant_holder(a as i32));
        cargo.change(merchant_holder(a as i32), good, CARRIED);
        a
    };
    let node = sim.world().get::<FacilityTable>().node[f];
    let markets = sim.world().get::<MarketStore>();
    let cell = markets.try_find_cell(node as usize, good).unwrap();
    let reward = 4 * i64::from(markets.price[cell]).max(1);
    post(&mut sim, f, good, reward);
    let money0 = money(&sim);
    Scene {
        sim,
        f,
        good,
        a,
        at,
        reward,
        money0,
    }
}

/// A request for `WANTED` units at facility `f`, escrow taken from its cash.
fn post(sim: &mut Simulation, f: usize, good: i32, reward: i64) {
    let node = sim.world().get::<FacilityTable>().node[f];
    let turn = sim.turn();
    sim.context_mut().world.get_mut::<FacilityTable>().cash[f] -= reward * WANTED;
    sim.context_mut()
        .world
        .get_mut::<RequestBoard>()
        .push(Request::new(NewRequest {
            poster: Poster::Facility(f as i32),
            node,
            good,
            min_grade: fes_core::GoodId(good).grade(),
            quantity: WANTED,
            reward,
            posted: turn,
            deadline: turn + 8,
        }));
}

fn clear_lots(markets: &mut MarketStore) {
    for cell in 0..markets.cell_count() {
        for lot in markets.quote_owned(cell, fes_sim::stats::Account::Genesis, i32::MAX) {
            markets.withdraw_owned(cell, lot.owner, lot.units);
        }
    }
}

fn board(s: &Scene) -> &RequestBoard {
    s.sim.world().get::<RequestBoard>()
}

fn carried(s: &Scene) -> i32 {
    s.sim
        .world()
        .get::<CargoTable>()
        .quantity_of(merchant_holder(s.a as i32), s.good)
}

fn held(s: &Scene) -> i64 {
    s.sim.world().get::<InputStore>().held(s.f, s.good)
}

fn group_cash(s: &Scene) -> i64 {
    s.sim.world().get::<AgentTable>().cash[s.a]
}

fn step(s: &mut Scene) {
    s.sim.step().expect("step");
}

fn money(sim: &Simulation) -> Vec<i64> {
    (0..continent_count(sim))
        .map(|c| continent_money(sim, c))
        .collect()
}

fn assert_money(s: &Scene, what: &str) {
    assert_eq!(s.money0, money(&s.sim), "{what}");
}

/// Steps once and returns the lot the group took from its cargo.
fn take_loaded(s: &mut Scene) -> Lot {
    step(s);
    let lot = *board(s)
        .lot_of(s.a as i32)
        .expect("took a lot from its cargo");
    assert_eq!(lot.source, -1, "the group holds the goods: nothing to buy");
    assert_eq!(lot.units, WANTED);
    assert_eq!(carried(s), CARRIED, "the lot's units are still on the cart");
    lot
}

#[test]
fn loaded_group_delivers_its_own_cargo_to_a_request() {
    let mut s = scene(&["request.loaded_takes,1"]);
    let escrow0 = board(&s).requests()[0].escrow;
    let lot = take_loaded(&mut s);
    assert_eq!(lot.bond, RequestBoard::bond_for(100, s.reward, WANTED));
    assert_money(&s, "lot taken");
    let mut weeks = 0;
    while board(&s).lot_of(s.a as i32).is_some() {
        step(&mut s);
        weeks += 1;
        assert!(weeks < 12, "the lot is delivered or ended");
    }
    assert_eq!(held(&s), WANTED, "the poster got the lot");
    let q = board(&s).requests()[0];
    assert_eq!(escrow0 - q.escrow, s.reward * WANTED, "paid from escrow");
    assert_eq!(board(&s).bond_coins(), 0, "the bond is back");
    assert!(
        i64::from(carried(&s)) <= i64::from(CARRIED) - WANTED,
        "the rest of the cargo kept its plan"
    );
    assert_money(&s, "after delivery");
}

#[test]
fn loaded_takes_off_keeps_todays_choice() {
    let mut s = scene(&[]);
    for _ in 0..3 {
        step(&mut s);
        assert!(board(&s).lot_of(s.a as i32).is_none());
    }
    assert_eq!(board(&s).requests()[0].reserved, 0);
}

#[test]
fn loaded_lot_units_are_not_sold_twice() {
    let mut s = scene(&["request.loaded_takes,1"]);
    let lot = take_loaded(&mut s);
    while board(&s).lot_of(s.a as i32).is_some() {
        assert!(
            i64::from(carried(&s)) >= lot.units,
            "no unit of the lot is sold on the way"
        );
        step(&mut s);
    }
    assert_eq!(held(&s), lot.units);
    let left = i64::from(carried(&s));
    assert!(left + held(&s) <= i64::from(CARRIED));
    assert_money(&s, "after delivery");
}

#[test]
fn loaded_lot_survives_save_and_reload() {
    let mut s = scene(&["request.loaded_takes,1"]);
    let lot = take_loaded(&mut s);
    let services = &s.sim.context().services;
    let mut loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &s.sim.save(),
    )
    .expect("load");
    assert_eq!(s.sim.world_hash(), loaded.world_hash());
    let again = *loaded
        .world()
        .get::<RequestBoard>()
        .lot_of(s.a as i32)
        .expect("the lot is saved");
    assert_eq!(again, lot, "lot and bond");
    let holder = merchant_holder(s.a as i32);
    assert_eq!(
        loaded
            .world()
            .get::<CargoTable>()
            .quantity_of(holder, s.good),
        carried(&s)
    );
    assert_eq!(
        loaded.world().get::<AgentTable>().load_cost[s.a],
        s.sim.world().get::<AgentTable>().load_cost[s.a],
        "cost basis"
    );
    for _ in 0..6 {
        s.sim.step().unwrap();
        loaded.step().unwrap();
        assert_eq!(s.sim.world_hash(), loaded.world_hash());
    }
}

#[test]
fn withdrawn_request_leaves_loaded_cargo_with_the_group() {
    let mut s = scene(&["request.loaded_takes,1"]);
    let lot = take_loaded(&mut s);
    let (cash, poster_cash) = (
        group_cash(&s),
        s.sim.world().get::<FacilityTable>().cash[s.f],
    );
    let escrow = board(&s).requests()[0].escrow;
    let turn = s.sim.turn();
    let ctx = s.sim.context_mut();
    settle::withdraw_facility(&mut ctx.world, &mut ctx.events, turn, s.f);
    assert!(board(&s).lot_of(s.a as i32).is_none(), "the lot ended");
    assert_eq!(carried(&s), CARRIED, "the group keeps the goods");
    assert_eq!(board(&s).bond_coins(), 0);
    assert_eq!(
        group_cash(&s) - cash,
        lot.bond,
        "the bond is back, no payment"
    );
    assert_eq!(
        s.sim.world().get::<FacilityTable>().cash[s.f] - poster_cash,
        escrow,
        "the escrow went back to the poster"
    );
    assert_eq!(held(&s), 0);
    assert_money(&s, "after the withdrawal");
}

/// Every nation needs a license to sell the good.
fn license_everywhere(s: &mut Scene) {
    let base = s.good as usize / fes_core::QualityGrade::COUNT;
    let policy = s.sim.context_mut().world.get_mut::<PolicyState>();
    let bases = policy.base_good_count;
    for row in policy.licensed.chunks_mut(bases) {
        row[base] = 1;
    }
}

#[test]
fn loaded_take_respects_licence_and_abroad() {
    let mut licensed = scene(&[
        "request.loaded_takes,1",
        "license.merchant_share_permille,1000",
    ]);
    license_everywhere(&mut licensed);
    take_loaded(&mut licensed);

    let mut unlicensed = scene(&[
        "request.loaded_takes,1",
        "license.merchant_share_permille,0",
    ]);
    license_everywhere(&mut unlicensed);
    step(&mut unlicensed);
    assert!(
        board(&unlicensed).lot_of(unlicensed.a as i32).is_none(),
        "unlicensed"
    );

    let mut abroad = scene(&["request.loaded_takes,1"]);
    let continent = &abroad.sim.context().services.get::<NodeTable>().continent;
    let home = continent[abroad.at as usize];
    let away = (0..continent.len() as i32)
        .find(|&n| continent[n as usize] != home)
        .expect("a node on another continent");
    abroad.sim.context_mut().world.get_mut::<AgentTable>().home[abroad.a] = away;
    step(&mut abroad);
    assert!(board(&abroad).lot_of(abroad.a as i32).is_none(), "abroad");
}

fn load(s: &mut Scene, good: i32, units: i32) {
    s.sim.context_mut().world.get_mut::<CargoTable>().change(
        merchant_holder(s.a as i32),
        good,
        units,
    );
}

fn since(s: &Scene, then: &RequestTally, outcome: RequestOutcome) -> u64 {
    s.sim.request_tally().since(then).decision(outcome)
}

#[test]
fn a_loaded_take_pays_to_drag_the_whole_cart() {
    let mut s = scene(&["request.loaded_takes,1"]);
    // Units beyond the lot ride along to the poster unsold, paying the road all the way.
    let good = s.good;
    load(&mut s, good, 1_000_000);
    // Cash enough that the budget never binds: only the profit can refuse.
    s.sim.context_mut().world.get_mut::<AgentTable>().cash[s.a] = 1_000_000_000_000;
    let then = s.sim.request_tally();
    step(&mut s);
    assert!(
        board(&s).lot_of(s.a as i32).is_none(),
        "the road charges on the whole cart cost more than the lot pays"
    );
    let t = s.sim.request_tally().since(&then);
    assert_eq!(t.decision(RequestOutcome::NoProfit), 1, "{t:?}");
}

#[test]
fn loaded_weighing_skips_goods_the_group_does_not_carry() {
    let mut s = scene(&["request.loaded_takes,1"]);
    let other = (s.good + 1) % s.sim.context().services.database.goods.len() as i32;
    post(&mut s.sim, s.f, other, s.reward);
    let then = s.sim.request_tally();
    take_loaded(&mut s);
    let t = s.sim.request_tally();
    assert_eq!(
        t.weighed - then.weighed,
        1,
        "only the carried good is weighed"
    );
    assert_eq!(since(&s, &then, RequestOutcome::NoSource), 0);
    assert_eq!(since(&s, &then, RequestOutcome::Taken), 1);
}
