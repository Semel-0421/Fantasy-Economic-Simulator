//! Waiting on the road (V44 Plan B, Task 1; D12, DEC-151): a plain move may wait a week, once per
//! week and at no cost; a trip with goods in the cart may not.
use crate::common;

use common::build_sample;
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::player::PlayerState;
use fes_sim::commands::travel::{trade_licenses_needed, WaitOnRoad};
use fes_sim::world::{NodeTable, RouteTable};
use fes_sim::{Command, PlayerCommand, RejectCode, SimEventRecord as E, Simulation};

struct Trip {
    sim: Simulation,
    to: i32,
    /// The week of departure.
    left: i32,
    weeks: i32,
    /// The events of that week.
    events: Vec<E>,
}

/// The player with an empty cart, one step after `Travel` was queued with `queued` behind it.
fn trip(queued: &[PlayerCommand]) -> Trip {
    let mut sim = build_sample(&[]);
    let services = &sim.context().services;
    let routes = services.get::<RouteTable>();
    let nodes = services.get::<NodeTable>();
    let r = (0..routes.count())
        .find(|&r| !routes.is_trail(r) && trade_licenses_needed(nodes, routes, r).next().is_none())
        .expect("a road within one nation");
    let (from, to, weeks) = (routes.from[r], routes.to[r], routes.travel_turns[r]);
    let world = &mut sim.context_mut().world;
    world.get_mut::<CargoTable>().clear(PLAYER_CART);
    let player = world.get_mut::<PlayerState>();
    player.node = from;
    player.coins.fill(1_000_000);
    let left = sim.turn();
    let travel = PlayerCommand::Travel {
        destination: to,
        way: None,
        guards: false,
        insurance: false,
    };
    sim.queue(travel.into_command());
    for cmd in queued {
        sim.queue(cmd.clone().into_command());
    }
    let events = sim.step().unwrap().events;
    Trip {
        events,
        sim,
        to,
        left,
        weeks,
    }
}

impl Trip {
    fn player(&self) -> &PlayerState {
        self.sim.world().get::<PlayerState>()
    }

    /// Queues `waits` waits, runs the week and returns its events.
    fn week(&mut self, waits: usize) -> Vec<E> {
        for _ in 0..waits {
            self.sim.queue(PlayerCommand::WaitOnRoad.into_command());
        }
        self.sim.step().unwrap().events
    }

    /// Runs weeks without waiting until the step of `turn` is done.
    fn run_past(&mut self, turn: i32) -> Vec<E> {
        let mut events = Vec::new();
        while self.sim.turn() <= turn {
            events = self.week(0);
        }
        events
    }

    fn refusal(&self) -> Option<RejectCode> {
        let result = WaitOnRoad.validate(self.sim.context());
        result.reject().map(|r| r.code)
    }
}

fn refused(events: &[E]) -> Vec<RejectCode> {
    let code = |e: &E| match e {
        E::CommandRejected { code, .. } => Some(*code),
        _ => None,
    };
    events.iter().filter_map(code).collect()
}

fn arrivals(events: &[E]) -> usize {
    let arrived = |e: &&E| matches!(e, E::PlayerArrived(_));
    events.iter().filter(arrived).count()
}

#[test]
fn a_trip_without_waits_keeps_its_length() {
    let mut t = trip(&[]);
    assert_eq!(t.player().arrival_turn, t.left + t.weeks);
    t.run_past(t.left + t.weeks - 1);
    assert!(t.player().is_travelling());
    assert_eq!(arrivals(&t.week(0)), 1);
    assert_eq!((t.player().is_travelling(), t.player().node), (false, t.to));
}

#[test]
fn a_wait_moves_the_arrival_one_week() {
    let mut t = trip(&[]);
    let coins = t.player().coins.clone();
    let events = t.week(1);
    assert_eq!(refused(&events), []);
    assert_eq!(t.player().arrival_turn, t.left + t.weeks + 1);
    assert_eq!(t.player().coins, coins);
    assert!(!events
        .iter()
        .any(|e| matches!(e, E::TripEncounter(_) | E::TripStarted(_))));
    assert_eq!(arrivals(&events), 0);
    t.run_past(t.left + t.weeks);
    assert!(t.player().is_travelling());
    assert_eq!(arrivals(&t.week(0)), 1);
    assert_eq!(t.player().node, t.to);
}

#[test]
fn a_wait_in_the_arrival_week_holds_the_player_back() {
    let mut t = trip(&[]);
    t.run_past(t.left + t.weeks - 1);
    assert_eq!(t.sim.turn(), t.player().arrival_turn);
    assert_eq!(arrivals(&t.week(1)), 0);
    assert!(t.player().is_travelling());
    assert_eq!(arrivals(&t.week(0)), 1);
}

#[test]
fn one_wait_a_week() {
    let mut t = trip(&[]);
    assert_eq!(refused(&t.week(2)), [RejectCode::WeekSpent]);
    assert_eq!(t.player().arrival_turn, t.left + t.weeks + 1);
    assert_eq!(refused(&t.week(1)), []);
    assert_eq!(t.player().arrival_turn, t.left + t.weeks + 2);
}

#[test]
fn the_week_of_departure_has_no_wait() {
    let t = trip(&[PlayerCommand::WaitOnRoad]);
    assert_eq!(refused(&t.events), [RejectCode::WeekSpent]);
    assert_eq!(t.player().arrival_turn, t.left + t.weeks);
    assert_eq!(t.refusal(), None);
}

#[test]
fn only_a_traveller_waits() {
    let sim = build_sample(&[]);
    let result = WaitOnRoad.validate(sim.context());
    assert_eq!(result.reject().unwrap().code, RejectCode::NotTravelling);
}

#[test]
fn a_trip_with_goods_does_not_wait() {
    let mut t = trip(&[]);
    let cart = |t: &mut Trip, units| {
        let world = &mut t.sim.context_mut().world;
        world.get_mut::<CargoTable>().change(PLAYER_CART, 0, units);
    };
    cart(&mut t, 1);
    assert_eq!(t.refusal(), Some(RejectCode::CarryingGoods));
    cart(&mut t, -1);
    assert_eq!(t.refusal(), None);
    cart(&mut t, 1);
    assert_eq!(refused(&t.week(1)), [RejectCode::CarryingGoods]);
    assert!(!t.player().is_travelling() || t.player().arrival_turn == t.left + t.weeks);
}

#[test]
fn a_previewed_wait_leaves_no_trace() {
    let mut t = trip(&[]);
    let hash = t.sim.world_hash();
    let preview = t.sim.preview_queued(&WaitOnRoad);
    assert_eq!(preview.error, None);
    assert_eq!(preview.purse.arrival_turn, t.left + t.weeks + 1);
    assert_eq!(t.sim.world_hash(), hash);
    assert_eq!(refused(&t.week(1)), []);
    assert_eq!(t.player().arrival_turn, t.left + t.weeks + 1);
}

#[test]
fn a_saved_wait_continues() {
    let mut t = trip(&[]);
    t.week(1);
    let services = &t.sim.context().services;
    let (db, map) = ((*services.database).clone(), (*services.map).clone());
    let mut loaded = Simulation::load(db, map, &t.sim.save()).unwrap();
    t.run_past(t.left + t.weeks + 1);
    while loaded.turn() < t.sim.turn() {
        loaded.step().unwrap();
    }
    assert!(!t.player().is_travelling());
    assert_eq!(loaded.world_hash(), t.sim.world_hash());
}
