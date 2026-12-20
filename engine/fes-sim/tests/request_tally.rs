//! The request-board study tally (request-board plan, Task 1): units balance by poster kind, every
//! weighed request has one outcome, and partial deliveries count as delivered units.
use crate::common;

use fes_core::testing::free_data_dir;
use fes_data::FileDataSource;
use fes_sim::agents::requests::tally::{PosterKind, RequestOutcome, RequestTally};
use fes_sim::agents::requests::{settle, NewRequest, Poster, Request, RequestBoard, RequestFilled};
use fes_sim::economy::MarketStore;
use fes_sim::{Simulation, SimulationBuilder};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

const KINDS: [PosterKind; 2] = [PosterKind::Town, PosterKind::Facility];

/// Free data as shipped, seed 1, after `weeks` weeks.
fn free_world(weeks: i32) -> Simulation {
    let source = FileDataSource::new(free_data_dir());
    let mut sim = SimulationBuilder::from_data(&source, 1)
        .expect("builder")
        .build()
        .expect("build");
    for _ in 0..weeks {
        sim.step().expect("step");
    }
    sim
}

/// Units still on the board by poster kind: open and reserved (units in flight are reserved).
fn open_now(board: &RequestBoard) -> [i64; 2] {
    let mut open = [0; 2];
    for q in board.requests().iter().filter(|q| !q.closed) {
        open[PosterKind::of(q.poster) as usize] += q.outstanding();
    }
    open
}

#[test]
fn units_balance_by_poster_kind() {
    let sim = free_world(26);
    let t: RequestTally = sim.request_tally();
    let open = open_now(sim.world().get::<RequestBoard>());
    for kind in KINDS {
        let k = kind as usize;
        assert!(t.posted[k] > 0, "{kind:?} posted requests");
        assert_eq!(
            t.posted[k] + t.topped_up[k],
            t.delivered[k] + t.expired[k] + t.lost[k] + open[k],
            "{kind:?}: {t:?}, open {open:?}"
        );
    }
}

/// Each decision point records one outcome of its own, or none when every request it weighed was
/// refused. Loaded takes are on, so loaded and empty groups both reach the point.
#[test]
fn every_decision_point_has_at_most_one_decision() {
    let source = common::study_config::free_with(&["request.loaded_takes,1".to_string()]);
    let mut sim = common::build(&source, 1);
    for _ in 0..26 {
        sim.step().expect("step");
    }
    let t = sim.request_tally();
    let decided: u64 = RequestOutcome::POINT.iter().map(|&o| t.decision(o)).sum();
    assert!(t.decision_points > 0 && t.weighed > 0, "{t:?}");
    assert!(
        t.decision(RequestOutcome::HasCargo) > 0,
        "loaded groups decided: {t:?}"
    );
    assert_eq!(t.decision_points, decided + t.all_refused, "{t:?}");
}

/// A town node and a good its market stocks with room for `room` consigned units.
fn town_cell(sim: &Simulation, room: i32) -> (i32, i32) {
    let markets = sim.world().get::<MarketStore>();
    for (node, &start) in markets.market_cell_start.iter().enumerate() {
        let cells = start..start + markets.market_cell_count[node];
        if let Some(c) = cells
            .map(|c| c as usize)
            .find(|&c| markets.consign_room(c) >= room)
        {
            return (node as i32, markets.cell_good[c]);
        }
    }
    panic!("a market cell with room")
}

#[test]
fn delivered_units_count_partial_deliveries() {
    let mut sim = common::build_sample(&[]);
    common::quiet_merchants(&mut sim);
    let (node, good) = town_cell(&sim, 10);
    let poster = Poster::Town(node);
    let turn = sim.turn();
    let before = sim.request_tally();
    let world = &mut sim.context_mut().world;
    let board = world.get_mut::<RequestBoard>();
    let r = board.push(Request::new(NewRequest {
        poster,
        node,
        good,
        min_grade: fes_core::GoodId(good).grade(),
        quantity: 40,
        reward: 0,
        posted: turn,
        deadline: turn + 8,
    }));
    assert!(board.take_lot(r, 0, 10, 0, -1), "a merchant lot of 10");
    let delivery = settle::deliver_to_poster(world, r, 10);
    assert_eq!(delivery.units, 10);
    let board = world.get_mut::<RequestBoard>();
    assert!(board.end_lot(0, 10, 0).is_some());
    board.top_up(r, 8);
    assert_eq!(board.requests()[r].outstanding(), 38);
    let filled = Arc::new(AtomicUsize::new(0));
    let seen = Arc::clone(&filled);
    let ctx = sim.context_mut();
    ctx.events.subscribe::<RequestFilled>(move |e, _| {
        if e.poster == poster && e.good == good {
            seen.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    });
    settle::sweep(&mut ctx.world, &mut ctx.events, turn);
    ctx.dispatch_events().expect("dispatch");
    let t = sim.request_tally();
    let town = PosterKind::Town as usize;
    assert_eq!(t.posted[town] - before.posted[town], 40);
    assert_eq!(t.delivered[town] - before.delivered[town], 10);
    assert_eq!(t.topped_up[town] - before.topped_up[town], 8);
    assert_eq!(filled.load(Ordering::Relaxed), 0, "no RequestFilled");
}
