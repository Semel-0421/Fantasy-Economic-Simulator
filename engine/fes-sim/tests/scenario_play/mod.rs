//! Plays the shipped teaching scenarios (`data/scenarios/*.ron`) on the full-scale world, the way a
//! player does: queue the week's commands, press Next week.
// Kept: each integration test binary includes this module and uses only some of its helpers.
#![allow(dead_code)]
use fes_core::testing::fullscale_data_dir;
use fes_core::QualityGrade;
use fes_data::FileDataSource;
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::player::PlayerState;
use fes_sim::commands::journey::PlannedJourney;
use fes_sim::commands::trade::{BuyGoods, SellGoods};
use fes_sim::commands::{Command, CommandResult};
use fes_sim::scenario::{ScenarioDef, StatementView};
use fes_sim::world::{Criterion, NodeTable};
use fes_sim::{SimEventRecord as E, Simulation, SimulationBuilder};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
}

/// The scenario file's definition.
pub fn def(name: &str) -> ScenarioDef {
    let path = root().join("data/scenarios").join(format!("{name}.ron"));
    let text = std::fs::read_to_string(&path).expect("scenario file");
    ScenarioDef::parse(&text).expect("parse scenario")
}

/// Each caller arrives in a private copy of the run's pre-arrival world.
pub fn start(def: ScenarioDef) -> Simulation {
    let bytes = shared_world::shared(&def.id, || warm(def.clone()).snapshot().expect("snapshot"));
    let began = std::time::Instant::now();
    let key = def.id.clone();
    let world = restore(def, &bytes);
    drop(bytes);
    eprintln!("{key} restore_s={:.6}", began.elapsed().as_secs_f64());
    world.arrive().expect("arrive")
}

pub fn node(sim: &Simulation, key: &str) -> i32 {
    sim.context()
        .services
        .get::<NodeTable>()
        .try_find(key)
        .expect(key)
        .0
}

/// The base good's middle grade.
pub fn good(sim: &Simulation, key: &str) -> i32 {
    sim.context()
        .services
        .database
        .try_get_good(key, QualityGrade::Mid)
        .expect(key)
        .0
}

pub fn player(sim: &Simulation) -> &PlayerState {
    sim.context().world.get::<PlayerState>()
}

/// Coins on the player's current continent.
pub fn coins(sim: &Simulation) -> i64 {
    let ctx = sim.context();
    let p = player(sim);
    let c = ctx.services.get::<NodeTable>().continent[p.node as usize];
    p.coins[c as usize]
}

pub fn held(sim: &Simulation, good: i32) -> i32 {
    sim.context()
        .world
        .get::<CargoTable>()
        .quantity_of(PLAYER_CART, good)
}

/// Queues a command after checking the preview (with the week's queued commands) accepts it.
pub fn order(sim: &mut Simulation, cmd: Box<dyn Command>) {
    let preview = sim.preview_queued(cmd.as_ref());
    assert_eq!(preview.error, None, "command refused");
    sim.queue(cmd);
}

/// What the command's preview answers now.
pub fn refusal(sim: &mut Simulation, cmd: &dyn Command) -> CommandResult {
    sim.preview(cmd)
}

pub fn buy(sim: &mut Simulation, good: i32, quantity: i32) {
    order(
        sim,
        Box::new(BuyGoods {
            good,
            quantity,
            pay_from_deposit: false,
        }),
    );
}

pub fn sell(sim: &mut Simulation, good: i32, quantity: i32) {
    order(sim, Box::new(SellGoods { good, quantity }));
}

/// The cheapest journey to a place.
pub fn journey(sim: &Simulation, to: &str, guards: bool, insurance: bool) -> PlannedJourney {
    PlannedJourney {
        destination: node(sim, to),
        way: Criterion::Cost,
        order: Criterion::ALL,
        guards,
        insurance,
    }
}

pub fn go(sim: &mut Simulation, to: &str, guards: bool, insurance: bool) {
    let journey = journey(sim, to, guards, insurance);
    order(sim, Box::new(journey));
}

/// Presses Next week; panics on a rejected command.
pub fn week(sim: &mut Simulation) -> Vec<E> {
    let events = sim.step().expect("step").events;
    for e in &events {
        if let E::CommandRejected { reason, .. } = e {
            panic!("command rejected: {reason}");
        }
    }
    events
}

/// Presses Next week until the player arrives (at most `limit` weeks).
pub fn arrive(sim: &mut Simulation, all: &mut Vec<E>) {
    for _ in 0..8 {
        if !player(sim).is_travelling() {
            return;
        }
        all.extend(week(sim));
    }
    panic!("still travelling");
}

/// Waits up to eight weeks for an executable bid for one unit of `good`.
pub fn until_traders_pay(sim: &mut Simulation, good: i32, all: &mut Vec<E>) {
    for _ in 0..8 {
        if sim
            .preview_queued(&SellGoods { good, quantity: 1 })
            .error
            .is_none()
        {
            return;
        }
        all.extend(week(sim));
    }
    panic!("no executable bid for good {good} in eight weeks");
}

/// Presses Next week until the scenario ends; returns the events.
pub fn finish(sim: &mut Simulation) -> Vec<E> {
    let mut all = Vec::new();
    while !sim.scenario_ended() {
        all.extend(week(sim));
    }
    all
}

pub fn statement(sim: &Simulation) -> StatementView {
    sim.statement().expect("scenario statement")
}

/// The statement adds up: revenue - costs = net profit = end coins + holdings - start coins.
pub fn assert_honest(s: &StatementView) {
    let c = &s.costs;
    let costs = c.purchases + c.travel + c.protection + c.losses + c.other;
    assert_eq!(s.revenue - costs, s.net_profit, "{s:?}");
    assert_eq!(
        s.end_coins + s.holdings - s.start_coins,
        s.net_profit,
        "{s:?}"
    );
}

pub fn ended(events: &[E]) -> Option<(i64, i32)> {
    events.iter().find_map(|e| match e {
        E::ScenarioEnded {
            net_profit,
            objectives_done,
            ..
        } => Some((*net_profit, *objectives_done)),
        _ => None,
    })
}

pub fn dialogs(events: &[E]) -> Vec<(String, i64)> {
    events
        .iter()
        .filter_map(|e| match e {
            E::ScenarioDialog { event, coins, .. } => Some((event.clone(), *coins)),
            _ => None,
        })
        .collect()
}

mod drivers;
pub(crate) use crate::common::shared_world;
// The preview benchmark includes the module without running a golden path.
#[allow(unused_imports)]
pub use drivers::*;
use fes_sim::WarmedSimulation;

pub fn warm(def: ScenarioDef) -> WarmedSimulation {
    let source = FileDataSource::new(fullscale_data_dir());
    SimulationBuilder::from_data(&source, 1)
        .expect("builder")
        .scenario(def)
        .pause_before_prehistory()
        .expect("pause")
        .warm_up()
        .expect("warm up")
}

pub fn restore(def: ScenarioDef, bytes: &[u8]) -> WarmedSimulation {
    let source = FileDataSource::new(fullscale_data_dir());
    let db = fes_data::database::GameDatabase::load(&source).expect("database");
    let map = fes_data::MapDef::load(&source).expect("map");
    WarmedSimulation::restore(db, map, def, bytes).expect("restore")
}

/// Publish the cut but keep playing the original, uninterrupted world.
pub fn start_fresh(def: ScenarioDef) -> Simulation {
    let key = def.id.clone();
    let began = std::time::Instant::now();
    let world = warm(def);
    let bytes = world.snapshot().expect("snapshot");
    eprintln!(
        "built {key} build_s={:.6} lock_wait_s=0 fresh",
        began.elapsed().as_secs_f64()
    );
    shared_world::publish(&key, &bytes);
    drop(bytes);
    world.arrive().expect("arrive")
}
