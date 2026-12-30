//! The request board and facility requests (economy-flow spec 6.2, 6.3): posting with escrow, the
//! reward rise and its cap, the upkeep floor, one request per poster and good, the deadline refund,
//! withdrawal, and the money ledger counting the escrow.
use crate::common;

use common::{assert_conserved, assert_saved_and_loaded, build_sample};
use fes_core::QualityGrade;
use fes_sim::agents::facilities::OWNER_PLAYER;
use fes_sim::agents::production::bankruptcy::go_bankrupt;
use fes_sim::agents::production::lines::{build_lines, Lines, AID_LINE, AID_QUALITY, INPUT_LINE};
use fes_sim::agents::requests::least::least_reward;
use fes_sim::agents::requests::post::{economics, reward_cap, start_reward, units};
use fes_sim::agents::requests::settle::{deliver_to_poster, sweep};
use fes_sim::agents::requests::{NewRequest, Poster, Request, RequestBoard};
use fes_sim::agents::{DevelopmentState, FacilityTable, InputStore};
use fes_sim::economy::{MarketFlows, MarketStore};
use fes_sim::event_record::SimEventRecord;
use fes_sim::stats::Account;
use fes_sim::testing::requests::post_funded;
use fes_sim::world::{NodeSpecialties, NodeTable, RoadDistances};
use fes_sim::Simulation;

const NO_DIVIDENDS: &str = "facility.dividend_permille,0";

/// Inspect posted escrow before a carrier accepts or delivers the order.
pub(crate) fn posting_sample(rows: &[&str]) -> Simulation {
    fes_sim::SimulationBuilder::from_data(&common::sample_config(rows), 42)
        .unwrap()
        .remove_system("agents.home_surplus")
        .remove_system("agents.merchants")
        .build()
        .unwrap()
}

fn lines(sim: &Simulation) -> Lines {
    let s = &sim.context().services;
    let w = sim.world();
    build_lines(
        &s.database,
        s.get::<NodeTable>(),
        w.get::<MarketStore>(),
        s.get::<MarketFlows>(),
        s.get::<NodeSpecialties>(),
        s.get::<RoadDistances>(),
        w.get::<FacilityTable>(),
        w.get::<DevelopmentState>(),
    )
}

/// Escrow checks keep production idle independently of the grades other facilities make.
fn idle_sample(rows: &[&str]) -> Simulation {
    fes_sim::SimulationBuilder::from_data(&common::sample_config(rows), 42)
        .unwrap()
        .remove_system("agents.production")
        .build()
        .unwrap()
}

/// A non-state facility with one required input, a market for it, no aids and an output with a
/// market: its row, the input's line, and the input's good and cell.
pub(crate) fn one_input_facility(sim: &Simulation) -> (usize, usize, i32, usize) {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    let lines = lines(sim);
    for f in 0..facilities.count() {
        let def = &db.facilities[facilities.def_index[f] as usize];
        let recipe = &db.recipes[def.method(db.era()).recipe];
        if def.state_owned || recipe.inputs.len() != 1 || !recipe.aids.is_empty() {
            continue;
        }
        let range = lines.start[f]..lines.start[f + 1];
        let input = range
            .clone()
            .find(|&k| lines.is_input[k] == INPUT_LINE && lines.cell[k] >= 0);
        let has_output = range
            .clone()
            .any(|k| lines.is_input[k] == 0 && lines.cell[k] >= 0);
        if let (Some(k), true) = (input, has_output) {
            return (f, k, lines.good[k], lines.cell[k] as usize);
        }
    }
    panic!("no facility with exactly one required input");
}

/// Prices every output cell of the facility at `price`.
pub(crate) fn price_outputs(sim: &mut Simulation, f: usize, price: i32) {
    let lines = lines(sim);
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    for k in lines.start[f]..lines.start[f + 1] {
        if lines.is_input[k] == 0 && lines.cell[k] >= 0 {
            m.price[lines.cell[k] as usize] = price;
        }
    }
}

fn set_cash(sim: &mut Simulation, f: usize, cash: i64) {
    sim.context_mut().world.get_mut::<FacilityTable>().cash[f] = cash;
}

fn cash(sim: &Simulation, f: usize) -> i64 {
    sim.world().get::<FacilityTable>().cash[f]
}

fn empty_store(sim: &mut Simulation, f: usize) {
    let store = sim.context_mut().world.get_mut::<InputStore>();
    let goods: Vec<(i32, i64)> = store.slots(f).iter().map(|s| (s.good, s.qty)).collect();
    for (good, qty) in goods {
        store.take(f, good, qty);
    }
}

/// The facility is short: nothing in its store, nothing on its market, plenty of cash.
fn make_short(sim: &mut Simulation, f: usize, cell: usize) {
    empty_store(sim, f);
    let inputs = lines(sim);
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    for k in inputs.start[f]..inputs.start[f + 1] {
        if inputs.is_input[k] != INPUT_LINE || inputs.cell[k] != cell as i32 {
            continue;
        }
        for (_, source, _) in inputs.inputs(k) {
            common::clear_market_cell(markets, source);
        }
    }
    // Keep other producers from replenishing the input before the request system runs.
    let facilities = sim.context_mut().world.get_mut::<FacilityTable>();
    for (id, level) in facilities.level.iter_mut().enumerate() {
        if id != f {
            *level = 0;
        }
    }
    set_cash(sim, f, 1_000_000_000);
}

/// Per-step reset that keeps the facility short and prices fixed.
fn hold_short(sim: &mut Simulation, f: usize, cell: usize, in_price: i32, out_price: i32) {
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    common::clear_market_cell(markets, cell);
    price_everywhere(markets, cell, in_price);
    price_outputs(sim, f, out_price);
    empty_store(sim, f);
}

/// The good of the cell at one price in all its markets, so no neighbour asks more.
fn price_everywhere(markets: &mut MarketStore, cell: usize, price: i32) {
    let good = markets.cell_good[cell];
    for (at, in_market) in markets.price.iter_mut().zip(&markets.cell_good) {
        if *in_market == good {
            *at = price;
        }
    }
}

/// The least reward for the good at the facility's place.
fn least_at(sim: &Simulation, f: usize, good: i32) -> i64 {
    let services = &sim.context().services;
    let node = sim.world().get::<FacilityTable>().node[f];
    let markets = sim.world().get::<MarketStore>();
    least_reward(&services.database, markets, services.get(), node, good).expect("a market around")
}

fn request_of(sim: &Simulation, f: usize, good: i32) -> Option<Request> {
    sim.world()
        .get::<RequestBoard>()
        .requests()
        .iter()
        .copied()
        .find(|q| q.poster == Poster::Facility(f as i32) && q.good == good && !q.closed)
}

fn need_of(sim: &Simulation, f: usize, k: usize) -> i64 {
    let db = &sim.context().services.database;
    let lines = lines(sim);
    let e = economics(
        db,
        sim.world().get::<FacilityTable>(),
        sim.world().get::<MarketStore>(),
        &lines,
        f,
    );
    units(&lines, k, e.output)
}

fn base_upkeep(sim: &Simulation, f: usize) -> i64 {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    let tier = db.facilities[facilities.def_index[f] as usize].tier as usize;
    db.config.facility_upkeep[tier] * i64::from(facilities.level[f])
}

/// Escrow held for all posters.
fn escrow_total(sim: &Simulation) -> i64 {
    sim.world()
        .get::<RequestBoard>()
        .requests()
        .iter()
        .map(|q| q.escrow)
        .sum()
}

/// Escrow held for one facility.
fn escrow_of(sim: &Simulation, f: usize) -> i64 {
    sim.world()
        .get::<RequestBoard>()
        .requests()
        .iter()
        .filter(|q| q.poster == Poster::Facility(f as i32))
        .map(|q| q.escrow)
        .sum()
}

/// Coins on the continents, from the ledger: it must not change over a step (a test that sets
/// cash itself takes the figure after doing so).
fn money(sim: &Simulation) -> Vec<i64> {
    (0..sim
        .world()
        .get::<fes_sim::economy::CurrencyState>()
        .continent_count())
        .map(|c| common::continent_money(sim, c))
        .collect()
}

fn named(events: &[SimEventRecord], name: &str) -> usize {
    events.iter().filter(|e| e.name() == name).count()
}

#[test]
fn short_facility_posts_with_escrow() {
    let mut sim = posting_sample(&[NO_DIVIDENDS]);
    let (f, k, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    let db = std::sync::Arc::clone(&sim.context().services.database);
    let price = i64::from(sim.world().get::<MarketStore>().price[cell]);
    let least = least_at(&sim, f, good);
    let need = need_of(&sim, f, k);
    assert!(need > 0);
    let cash0 = cash(&sim, f);
    let money0 = money(&sim);

    let report = sim.step().unwrap();

    let q = request_of(&sim, f, good).expect("a request");
    assert_eq!(q.reward, least, "the dearest price around plus the premium");
    assert!(q.reward > price);
    assert_eq!(q.open, 4 * need, "tops the store up to four weeks");
    assert_eq!(q.reserved, 0);
    assert_eq!(q.escrow, q.reward * q.open);
    assert_eq!(q.node, sim.world().get::<FacilityTable>().node[f]);
    assert_eq!(q.min_grade, fes_core::GoodId(good).grade());
    assert_eq!(q.deadline, q.posted + db.config.request_deadline_weeks);
    assert_eq!(cash(&sim, f), cash0 - q.escrow, "the escrow left its cash");
    assert!(named(&report.events, "RequestPosted") >= 1);
    assert_eq!(money(&sim), money0, "escrow is counted by the ledger");
}

#[test]
fn a_store_full_of_another_grade_posts_nothing() {
    let mut sim = posting_sample(&[NO_DIVIDENDS]);
    let (f, _, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    common::overfill_with_another_grade(&mut sim, f, good);
    sim.step().unwrap();
    assert!(request_of(&sim, f, good).is_none());
}

#[test]
fn a_facility_the_market_can_serve_posts_nothing() {
    let mut sim = build_sample(&[NO_DIVIDENDS]);
    let (f, _, good, cell) = one_input_facility(&sim);
    empty_store(&mut sim, f);
    set_cash(&mut sim, f, 1_000_000_000);
    common::set_market_offer(&mut sim, cell, 1_000_000_000);
    sim.step().unwrap();
    assert!(request_of(&sim, f, good).is_none());
}

#[test]
fn titled_supply_covers_a_facilitys_input_before_it_posts() {
    use fes_sim::agents::requests::post::RequestSystem;
    use fes_sim::stats::Account;
    use fes_sim::System;
    let mut sim = posting_sample(&[NO_DIVIDENDS]);
    let (f, k, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    let need = i32::try_from(need_of(&sim, f, k)).unwrap();
    assert!(need > 0);
    let node = sim.world().get::<FacilityTable>().node[f];
    let supplier = Account::Households(Account::Households(node).node(sim.world()));
    assert!(sim
        .context_mut()
        .world
        .get_mut::<MarketStore>()
        .consign_owned(cell, supplier, need));
    let mut posting = RequestSystem::default();
    posting.execute(sim.context_mut()).unwrap();
    assert!(request_of(&sim, f, good).is_none());
    assert_eq!(
        sim.context_mut()
            .world
            .get_mut::<MarketStore>()
            .withdraw_owned(cell, supplier, 1),
        1
    );
    posting.execute(sim.context_mut()).unwrap();
    assert!(request_of(&sim, f, good).is_some());
}

/// Consigns `units` to `cell` for the first noble the cell admits (Plan 4m Task 3A).
fn consign_noble(sim: &mut Simulation, cell: usize, units: i32) -> fes_sim::stats::Account {
    use fes_sim::agents::NobleState;
    use fes_sim::economy::markets::consign_sovereign;
    use fes_sim::stats::Account;
    let nobles = sim.world().get::<NobleState>().cash.len() as i32;
    let price = sim.world().get::<MarketStore>().price[cell];
    (0..nobles)
        .map(Account::Noble)
        .find(|&noble| consign_sovereign(sim.context_mut(), cell, noble, units, price))
        .expect("a noble the cell admits")
}

/// The request fill buys a noble's lot, so the count that decides a posting sees it too.
#[test]
fn a_nobles_lot_covers_a_facilitys_input_before_it_posts() {
    use fes_sim::agents::requests::post::RequestSystem;
    use fes_sim::System;
    let mut sim = posting_sample(&[NO_DIVIDENDS]);
    let (f, k, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    let need = i32::try_from(need_of(&sim, f, k)).unwrap();
    assert!(need > 0);
    let noble = consign_noble(&mut sim, cell, need);
    let mut posting = RequestSystem::default();
    posting.execute(sim.context_mut()).unwrap();
    assert!(request_of(&sim, f, good).is_none());
    assert_eq!(
        sim.context_mut()
            .world
            .get_mut::<MarketStore>()
            .withdraw_owned(cell, noble, 1),
        1
    );
    posting.execute(sim.context_mut()).unwrap();
    assert!(request_of(&sim, f, good).is_some());
}

#[test]
fn reward_rises_until_the_cap() {
    let mut sim = posting_sample(&[
        NO_DIVIDENDS,
        "request.weekly_rise_permille,1000",
        "request.deadline_weeks,100",
    ]);
    let (f, k, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    let db = std::sync::Arc::clone(&sim.context().services.database);
    let (in_price, out_price) = (100, 1_000_000);
    hold_short(&mut sim, f, cell, in_price, out_price);
    let (start, cap) = {
        let lines = lines(&sim);
        let e = economics(
            &db,
            sim.world().get::<FacilityTable>(),
            sim.world().get::<MarketStore>(),
            &lines,
            f,
        );
        (
            start_reward(&db, i64::from(in_price)),
            reward_cap(&db, sim.world().get::<MarketStore>(), &lines, &e, k),
        )
    };
    assert!(
        cap > 4 * start,
        "high output prices give a high cap: {cap} vs {start}"
    );

    let mut rewards = Vec::new();
    for _ in 0..30 {
        hold_short(&mut sim, f, cell, in_price, out_price);
        sim.step().unwrap();
        let q = request_of(&sim, f, good).expect("open");
        assert_eq!(
            q.escrow,
            q.reward * q.outstanding(),
            "escrow follows the reward"
        );
        rewards.push(q.reward);
    }
    assert_eq!(rewards[0], start);
    assert_eq!(rewards[1], 2 * start, "a thousand permille doubles it");
    assert!(rewards.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(*rewards.last().unwrap(), cap, "it stops at the cap");
    assert_eq!(rewards[rewards.len() - 2], cap);
}

#[test]
fn reward_stays_at_the_start_when_break_even_is_lower() {
    let mut sim = posting_sample(&[NO_DIVIDENDS, "request.weekly_rise_permille,1000"]);
    let (f, _, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    let db = std::sync::Arc::clone(&sim.context().services.database);
    let (in_price, out_price) = (100, 1);
    let start = start_reward(&db, i64::from(in_price));
    for _ in 0..4 {
        hold_short(&mut sim, f, cell, in_price, out_price);
        sim.step().unwrap();
        assert_eq!(request_of(&sim, f, good).expect("open").reward, start);
    }
}

/// An idle facility funded with `floor + extra(reward)`; returns the world after one step,
/// its row and good, the floor and the units a full request would ask.
fn floor_case(extra: impl Fn(i64, i64) -> i64) -> (Simulation, usize, i32, i64, i64) {
    let mut sim = posting_sample(&[NO_DIVIDENDS]);
    let (f, k, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    let db = std::sync::Arc::clone(&sim.context().services.database);
    let lines = lines(&sim);
    let e = economics(
        &db,
        sim.world().get::<FacilityTable>(),
        sim.world().get::<MarketStore>(),
        &lines,
        f,
    );
    let floor = (e.upkeep + e.inputs) * i64::from(db.config.request_facility_upkeep_floor_weeks);
    let reward = least_at(&sim, f, good);
    let full = 4 * need_of(&sim, f, k);
    // An idle facility pays no fixed wage; the request uses only what is above the planning floor.
    let cash = floor + extra(reward, full);
    set_cash(&mut sim, f, cash);
    sim.step().unwrap();
    (sim, f, good, floor, full)
}

#[test]
fn escrow_never_eats_the_upkeep_floor() {
    // Cash for half the units above the floor: half the units are asked for.
    let (sim, f, good, floor, full) = floor_case(|reward, full| reward * (full / 2) + reward - 1);
    let q = request_of(&sim, f, good).expect("a smaller request");
    assert_eq!(q.open, full / 2);
    assert!(cash(&sim, f) >= floor, "the floor is kept");

    // Cash below the floor: no request at all, and no loan.
    let (sim, f, good, floor, _) = floor_case(|_, _| -1);
    assert!(request_of(&sim, f, good).is_none());
    assert!(cash(&sim, f) >= 0);
    assert!(floor > 0);
}

#[test]
fn one_request_per_poster_and_good() {
    let mut sim = posting_sample(&[NO_DIVIDENDS]);
    common::quiet_merchants(&mut sim);
    let (f, _, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    sim.step().unwrap();
    let first = request_of(&sim, f, good).expect("posted");

    // Still short: it does not post a second one.
    common::clear_market_cell(sim.context_mut().world.get_mut::<MarketStore>(), cell);
    sim.step().unwrap();
    // A bigger need (a higher level) raises the quantity of the same request.
    sim.context_mut().world.get_mut::<FacilityTable>().level[f] = 2;
    common::clear_market_cell(sim.context_mut().world.get_mut::<MarketStore>(), cell);
    sim.step().unwrap();

    let board = sim.world().get::<RequestBoard>();
    let mine: Vec<&Request> = board
        .requests()
        .iter()
        .filter(|q| q.poster == Poster::Facility(f as i32) && q.good == good)
        .collect();
    assert_eq!(mine.len(), 1, "one request per poster and good");
    assert!(mine[0].open > first.open, "the shortfall raised it");
    assert_eq!(mine[0].escrow, mine[0].reward * mine[0].outstanding());
    assert_eq!(mine[0].posted, first.posted);
}

#[test]
fn deadline_refunds_unfilled_escrow() {
    let mut sim = idle_sample(&[
        NO_DIVIDENDS,
        "request.deadline_weeks,2",
        "request.weekly_rise_permille,0",
    ]);
    let (f, _, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    let cash0 = cash(&sim, f);
    let money0 = money(&sim);
    let t0 = sim.turn();

    sim.step().unwrap();
    let first = request_of(&sim, f, good).expect("posted");
    assert_eq!(first.deadline, t0 + 2);
    common::clear_market_cell(sim.context_mut().world.get_mut::<MarketStore>(), cell);
    let report = sim.step().unwrap();
    assert_eq!(named(&report.events, "RequestExpired"), 0, "not yet");
    common::clear_market_cell(sim.context_mut().world.get_mut::<MarketStore>(), cell);
    let report = sim.step().unwrap();

    let expired = report
        .events
        .iter()
        .find_map(|e| match e {
            SimEventRecord::RequestExpired(x) => Some(*x),
            _ => None,
        })
        .expect("the request expired");
    assert_eq!(expired.refunded, first.escrow);
    assert_eq!(expired.units, first.open);
    // The old entry is gone; the still-short facility posts afresh.
    let board = sim.world().get::<RequestBoard>();
    assert!(board
        .requests()
        .iter()
        .filter(|q| q.poster == Poster::Facility(f as i32))
        .all(|q| q.posted == t0 + 2));
    // Nothing was lost: production is idle and the refund restores all its escrow.
    assert_eq!(cash(&sim, f) + escrow_of(&sim, f), cash0);
    assert_eq!(money(&sim), money0, "after the deadline");
}

#[test]
fn closing_facility_withdraws_and_refunds() {
    let mut sim = posting_sample(&[NO_DIVIDENDS]);
    let (f, _, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    sim.step().unwrap();
    let q = request_of(&sim, f, good).expect("posted");
    assert!(q.escrow > 0);
    let before = escrow_of(&sim, f);
    let money0 = money(&sim);

    // The facility fails and a new operator takes over: its requests are withdrawn.
    go_bankrupt(sim.context_mut(), f);
    assert!(request_of(&sim, f, good).is_none());
    assert_eq!(escrow_of(&sim, f), 0, "the escrow came back");
    assert!(before > 0);
    assert_eq!(money(&sim), money0, "after withdrawal");
    let board = sim.world().get::<RequestBoard>();
    assert!(
        board
            .requests()
            .iter()
            .filter(|r| r.poster == Poster::Facility(f as i32))
            .all(|r| r.closed && r.escrow == 0 && r.outstanding() == 0),
        "the entry stays, empty, until the next sweep"
    );

    common::set_market_offer(&mut sim, cell, 1_000_000_000);
    let report = sim.step().unwrap();
    assert!(named(&report.events, "RequestExpired") >= 1);
    let board = sim.world().get::<RequestBoard>();
    assert!(board.requests().iter().all(|r| !r.closed));
    assert_eq!(money(&sim), money0, "after the sweep");
}

#[test]
#[ignore = "long gate: 52-turn conservation sweep of whole sample world"]
fn money_is_conserved_with_open_requests() {
    let mut sim = build_sample(&[]);
    // Strip every store so facilities fall back on their markets and some run short.
    let count = sim.world().get::<FacilityTable>().count();
    for f in 0..count {
        empty_store(&mut sim, f);
    }
    let mut most_escrow = 0;
    for week in 0..52 {
        sim.step().unwrap();
        assert_conserved(&sim, &format!("week {week}"));
        most_escrow = most_escrow.max(escrow_total(&sim));
    }
    assert!(most_escrow > 0, "some request held coins");
    assert_saved_and_loaded(&sim);
}

#[test]
fn player_facility_posts_only_when_opted_in() {
    let mut sim = posting_sample(&[NO_DIVIDENDS]);
    let (f, _, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    sim.context_mut().world.get_mut::<FacilityTable>().owner[f] = OWNER_PLAYER;

    sim.step().unwrap();
    assert!(request_of(&sim, f, good).is_none(), "off by default");

    sim.context_mut()
        .world
        .get_mut::<RequestBoard>()
        .set_opted_in(f as i32, true);
    common::clear_market_cell(sim.context_mut().world.get_mut::<MarketStore>(), cell);
    sim.step().unwrap();
    assert!(request_of(&sim, f, good).is_some(), "posts once opted in");
    assert_saved_and_loaded(&sim);

    sim.context_mut()
        .world
        .get_mut::<RequestBoard>()
        .set_opted_in(f as i32, false);
    assert!(!sim.world().get::<RequestBoard>().is_opted_in(f as i32));
}

/// A place's entry at its own node, paid by its house.
fn town_entry(sim: &mut Simulation, node: i32, quantity: i64, reward: i64) -> usize {
    let new = NewRequest {
        poster: Poster::Town(node),
        node,
        good: 0,
        min_grade: QualityGrade::Low,
        quantity,
        reward,
        posted: 0,
        deadline: 8,
    };
    post_funded(&mut sim.context_mut().world, new, Account::Noble(node))
}

#[test]
fn deliver_pays_the_escrow_and_reduces_open_and_reserved() {
    let mut sim = build_sample(&[]);
    let r = town_entry(&mut sim, 0, 10, 7);
    let board = sim.context_mut().world.get_mut::<RequestBoard>();
    assert_eq!(board.reserve(r, 6), 6);
    assert_eq!(board.reserve(r, 9), 4, "only the open units");
    board.release(r, 4);
    let q = board.requests()[r];
    assert_eq!((q.open, q.reserved), (4, 6));

    assert_eq!(board.deliver(r, 5), 35);
    let q = board.requests()[r];
    assert_eq!((q.open, q.reserved, q.escrow), (4, 1, 35));
    board.release(r, 1);
    assert_eq!(board.requests()[r].open, 5);
    assert_eq!(
        board.deliver(r, 50),
        35,
        "a fill with no lot takes open units"
    );
    let q = board.requests()[r];
    assert!(q.is_done());
    assert_eq!(q.escrow, 0);
    assert_eq!(board.deliver(r, 1), 0, "nothing left");
}

#[test]
fn delivery_to_a_facility_goes_into_its_store_and_a_filled_request_leaves() {
    let mut sim = posting_sample(&[NO_DIVIDENDS]);
    let (f, k, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    sim.step().unwrap();
    let q = request_of(&sim, f, good).expect("posted");
    let r = sim
        .world()
        .get::<RequestBoard>()
        .requests()
        .iter()
        .position(|x| *x == q)
        .unwrap();
    let lot = sim
        .context_mut()
        .world
        .get_mut::<RequestBoard>()
        .reserve(r, q.open);
    assert_eq!(lot, q.open);
    let held = sim.world().get::<InputStore>().held(f, good);
    let take = need_of(&sim, f, k);

    let d = deliver_to_poster(&mut sim.context_mut().world, r, take);
    assert_eq!(d.units, take);
    assert_eq!(d.coins, take * q.reward, "the escrow pays the deliverer");
    assert_eq!(d.overflow, 0);
    assert_eq!(sim.world().get::<InputStore>().held(f, good), held + take);
    let now = sim.world().get::<RequestBoard>().requests()[r];
    assert_eq!(
        (now.reserved, now.escrow),
        (q.open - take, q.escrow - d.coins)
    );

    // The rest: the request is filled, and the sweep removes it with a RequestFilled event.
    sim.context_mut()
        .world
        .get_mut::<InputStore>()
        .set_cap(f, good, 1_000_000);
    let rest = q.open - take;
    let d = deliver_to_poster(&mut sim.context_mut().world, r, rest);
    assert_eq!(d.units, rest);
    assert!(sim.world().get::<RequestBoard>().requests()[r].is_done());
    let ctx = sim.context_mut();
    let turn = ctx.turn();
    sweep(&mut ctx.world, &mut ctx.events, turn);
    assert!(request_of(&sim, f, good).is_none());
}

#[test]
fn a_full_store_refuses_goods_and_the_request_keeps_them_open() {
    let mut sim = posting_sample(&[NO_DIVIDENDS]);
    let (f, _, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    sim.step().unwrap();
    let q = request_of(&sim, f, good).unwrap();
    let r = sim
        .world()
        .get::<RequestBoard>()
        .requests()
        .iter()
        .position(|x| *x == q)
        .unwrap();
    let store = sim.context_mut().world.get_mut::<InputStore>();
    store.set_cap(f, good, 3);
    let d = deliver_to_poster(&mut sim.context_mut().world, r, 10);
    assert_eq!((d.units, d.overflow), (3, 7));
    assert_eq!(d.coins, 3 * q.reward);
    assert_eq!(
        sim.world().get::<RequestBoard>().requests()[r].open,
        q.open - 3
    );
}

#[test]
fn visible_from_follows_road_reach() {
    let mut sim = build_sample(&[]);
    let nodes = sim.context().services.get::<NodeTable>().count() as i32;
    let reach = &sim.context().services.get::<RoadDistances>().clone();
    let (from, (far, turns)) = (0..nodes)
        .find_map(|n| {
            reach
                .within(n, 8)
                .iter()
                .find(|&&(_, t)| t >= 2)
                .map(|&e| (n, e))
        })
        .expect("a node two or more turns away from another");
    assert!(far < nodes);
    let [here, there] = [from, far].map(|node| town_entry(&mut sim, node, 5, 3));
    let board = sim.context_mut().world.get_mut::<RequestBoard>();
    let seen = |max: i32| -> Vec<usize> { board.visible_from(from, reach, max, 1).collect() };
    assert_eq!(seen(0), vec![here]);
    assert_eq!(seen(turns - 1), vec![here]);
    assert_eq!(seen(turns), vec![here, there]);
    // A request with nothing open is not offered.
    board.reserve(there, 5);
    assert_eq!(
        board.visible_from(from, reach, 8, 1).collect::<Vec<_>>(),
        vec![here]
    );
}

/// The books: the facility's money is its cash plus its escrow.
fn books_profit(sim: &Simulation, f: usize) -> i64 {
    let money = cash(sim, f) + sim.world().get::<RequestBoard>().escrow_of(f as i32);
    sim.world()
        .get::<fes_sim::agents::finance::IncomeTaxState>()
        .facility_profit(f, money)
}

#[test]
fn escrow_is_not_a_loss_in_the_books() {
    let mut sim = idle_sample(&[NO_DIVIDENDS]);
    let (f, _, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    // The books open at this cash on the first turn.
    sim.step().unwrap();
    // The first step opened the books with the escrow in them; one more week.
    common::clear_market_cell(sim.context_mut().world.get_mut::<MarketStore>(), cell);
    sim.step().unwrap();
    let q = request_of(&sim, f, good).expect("posted");
    assert!(q.escrow > 0);
    // With production idle, putting cash in escrow is not a loss.
    assert_eq!(books_profit(&sim, f), 0);
    assert_eq!(
        sim.world().get::<RequestBoard>().escrow_of(f as i32),
        q.escrow
    );
}

#[test]
fn short_cash_withdraws_requests_before_counting_a_loss_week() {
    let mut sim = posting_sample(&[NO_DIVIDENDS]);
    let (f, _, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    sim.step().unwrap();
    let q = request_of(&sim, f, good).expect("posted");
    // Its cash runs out while the escrow is still held.
    set_cash(&mut sim, f, -1);
    common::set_market_offer(&mut sim, cell, 1_000_000_000);
    sim.step().unwrap();
    assert!(
        sim.world().get::<FacilityTable>().negative_cash_weeks[f] == 0,
        "the refund came before the loss week was counted"
    );
    assert!(cash(&sim, f) >= 0);
    assert_eq!(sim.world().get::<RequestBoard>().escrow_of(f as i32), 0);
    assert!(q.escrow > base_upkeep(&sim, f));
}

#[test]
fn closing_after_losses_withdraws_requests() {
    let mut sim = posting_sample(&[NO_DIVIDENDS]);
    let (f, _, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    sim.step().unwrap();
    assert!(request_of(&sim, f, good).is_some());
    // Years of losses: the yearly tax step closes it.
    let years = sim
        .context()
        .services
        .database
        .config
        .facility_close_loss_years;
    sim.context_mut()
        .world
        .get_mut::<FacilityTable>()
        .loss_years[f] = years - 1;
    sim.context_mut()
        .world
        .get_mut::<fes_sim::agents::finance::IncomeTaxState>()
        .facility_start[f] = i64::MAX / 4;
    for _ in 0..60 {
        common::set_market_offer(&mut sim, cell, 1_000_000_000);
        sim.step().unwrap();
        if sim.world().get::<FacilityTable>().level[f] == 0 {
            break;
        }
    }
    assert_eq!(sim.world().get::<FacilityTable>().level[f], 0, "closed");
    assert!(request_of(&sim, f, good).is_none());
    assert_eq!(sim.world().get::<RequestBoard>().escrow_of(f as i32), 0);
}

/// An NPC facility whose quality aid has a market and whose outputs have a higher grade's market:
/// its row, the aid's line, good and cell.
fn quality_aided_facility(sim: &Simulation) -> (usize, usize, i32, usize) {
    let db = &sim.context().services.database;
    let facilities = sim.world().get::<FacilityTable>();
    let lines = lines(sim);
    (0..facilities.count())
        .filter(|&f| {
            facilities.owner[f] != OWNER_PLAYER
                && !db.facilities[facilities.def_index[f] as usize].state_owned
        })
        .find_map(|f| {
            let range = lines.start[f]..lines.start[f + 1];
            let aid = range
                .clone()
                .find(|&k| lines.is_input[k] == AID_LINE && lines.cell[k] >= 0)?;
            range
                .clone()
                .any(|k| {
                    lines.is_input[k] == 0
                        && lines.aid_kind[k] == AID_QUALITY
                        && lines.up_cell[k] >= 0
                })
                .then(|| (f, aid, lines.good[aid], lines.cell[aid] as usize))
        })
        .expect("a facility with a quality aid")
}

/// Its outputs at 1,000,000 and their higher grades at `up`: the aid's gain is the gap.
fn price_grades(sim: &mut Simulation, f: usize, up: i32) {
    let lines = lines(sim);
    let m = sim.context_mut().world.get_mut::<MarketStore>();
    for k in lines.start[f]..lines.start[f + 1] {
        if lines.is_input[k] == 0 && lines.cell[k] >= 0 {
            m.price[lines.cell[k] as usize] = 1_000_000;
            if lines.up_cell[k] >= 0 {
                m.price[lines.up_cell[k] as usize] = up;
            }
        }
    }
}

/// The aid short on its market and in the store, with plenty of cash.
fn aid_short(rows: &[&str]) -> (Simulation, usize, i32) {
    let mut sim = posting_sample(rows);
    let (f, k, good, cell) = quality_aided_facility(&sim);
    empty_store(&mut sim, f);
    let aid = lines(&sim);
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    for (_, source, _) in aid.inputs(k) {
        common::clear_market_cell(markets, source);
    }
    price_everywhere(markets, cell, 100);
    set_cash(&mut sim, f, 1_000_000_000);
    (sim, f, good)
}

fn post(sim: &mut Simulation) {
    use fes_sim::System;
    fes_sim::agents::requests::post::RequestSystem::default()
        .execute(sim.context_mut())
        .unwrap();
}

#[test]
fn an_aid_that_does_not_pay_is_not_requested() {
    let (mut sim, f, good) = aid_short(&[NO_DIVIDENDS]);
    price_grades(&mut sim, f, 1_000_000);
    post(&mut sim);
    assert!(request_of(&sim, f, good).is_none(), "no grade gap, no gain");
    price_grades(&mut sim, f, 2_000_000);
    post(&mut sim);
    assert!(request_of(&sim, f, good).is_some(), "the gap pays for it");
}

#[test]
fn an_aid_reward_rises_only_while_the_aid_pays() {
    let (mut sim, f, good) = aid_short(&[NO_DIVIDENDS, "request.weekly_rise_permille,1000"]);
    price_grades(&mut sim, f, 2_000_000);
    post(&mut sim);
    let reward = request_of(&sim, f, good).expect("posted").reward;
    price_grades(&mut sim, f, 1_000_000);
    post(&mut sim);
    assert_eq!(request_of(&sim, f, good).expect("open").reward, reward);
    // The prices around pass its reward: what does not pay ends and gives its coins back.
    let markets = sim.context_mut().world.get_mut::<MarketStore>();
    let cell = markets.cell_good.iter().position(|&g| g == good).unwrap();
    price_everywhere(markets, cell, 1_000);
    set_cash(&mut sim, f, 1_000_000_000);
    let held = sim.world().get::<RequestBoard>().escrow_of(f as i32);
    post(&mut sim);
    assert!(request_of(&sim, f, good).is_none());
    assert_eq!(cash(&sim, f), 1_000_000_000 + held);
}

#[test]
fn a_frugal_owner_asks_for_no_aid_unless_mandated() {
    use fes_sim::agents::development::{AidPolicy, AID_MANDATE};
    use fes_sim::agents::groups::HABIT_FRUGAL;
    use fes_sim::agents::{GroupTable, PurseState};
    let (mut sim, f, good) = aid_short(&[NO_DIVIDENDS]);
    price_grades(&mut sim, f, 2_000_000);
    let group = sim.world().get::<FacilityTable>().group[f];
    assert!(group >= 0, "the facility has an owner group");
    sim.context_mut().world.get_mut::<GroupTable>().aid_habit[group as usize] = HABIT_FRUGAL;
    post(&mut sim);
    assert!(request_of(&sim, f, good).is_none(), "frugal posts none");
    let node = sim.world().get::<FacilityTable>().node[f] as usize;
    let nation = sim.world().get::<PurseState>().node_float[node];
    let db = &sim.context().services.database;
    let def = &db.facilities[sim.world().get::<FacilityTable>().def_index[f] as usize];
    let base = db.recipes[def.method(db.era()).recipe].outputs[0]
        .good
        .base_index();
    let policy = AidPolicy {
        kind: AID_MANDATE,
        nation,
        good: base,
        end_year: i32::MAX,
    };
    let world = &mut sim.context_mut().world;
    world
        .get_mut::<DevelopmentState>()
        .aid_policies
        .push(policy);
    post(&mut sim);
    assert!(
        request_of(&sim, f, good).is_some(),
        "under a mandate it does"
    );
}

#[test]
fn a_left_behind_workshop_posts_no_request() {
    let mut sim = posting_sample(&[NO_DIVIDENDS]);
    let (f, _, good, cell) = one_input_facility(&sim);
    make_short(&mut sim, f, cell);
    fes_sim::testing::eras::set_closing(
        &mut sim.context_mut().world,
        f,
        fes_sim::seasons::crops::Closing::WhenFree,
    );
    sim.step().unwrap();
    assert!(request_of(&sim, f, good).is_none());
}
