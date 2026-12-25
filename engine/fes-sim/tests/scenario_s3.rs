//! Scenario 3 "Licences and Trade Abroad" (spec 5.5) played on the full-scale world: the golden
//! path (trade licence, insured and guarded trip, the foreign licence and profitable sales), the
//! passive path, and the refusals without either licence.
#![cfg(feature = "scenario")]
use crate::{common, scenario_play};

use fes_data::FileDataSource;
use fes_sim::agents::player::PlayerState;
use fes_sim::commands::journey::PlannedJourney;
use fes_sim::commands::trade::SellGoods;
use fes_sim::commands::travel::{Travel, WaitOnRoad};
use fes_sim::commands::walk::WalkTiles;
use fes_sim::commands::CommandResult;
use fes_sim::scenario::ScenarioDef;
use fes_sim::world::Criterion;
use fes_sim::{PlayerCommand, RejectCode, SimEventRecord as E, Simulation, SimulationBuilder};
use scenario_play::*;

fn s3() -> Simulation {
    start(def("s3_licences_abroad"))
}

fn hop(sim: &mut Simulation, to: &str, protected: bool, ev: &mut Vec<E>) {
    go(sim, to, protected, protected);
    ev.extend(week(sim));
    arrive(sim, ev);
}

fn refused(r: CommandResult) -> String {
    match r {
        CommandResult::Error(e) => e,
        CommandResult::Rejected(r) => r.text,
        CommandResult::Ok => "accepted".into(),
    }
}

#[test]
#[ignore = "long gate: plays the scenario on the full-scale world"]
fn golden_path_sells_abroad_under_licence() {
    let mut sim = start_fresh(def("s3_licences_abroad"));
    assert_eq!(coins(&sim), 3_000_000);
    let Abroad {
        events: ev,
        guarded,
        units_sold,
        at_sale,
    } = golden_s3(&mut sim, None);
    assert_eq!(guarded, CARGO, "guards beat the raid off");
    assert_eq!(
        units_sold, CARGO,
        "licensed cargo sold before the deadline: {:?}",
        at_sale
    );
    let sold_week = at_sale.weeks;
    let s = statement(&sim);
    assert_honest(&s);
    assert!(
        s.net_profit >= 390_000,
        "golden must clear 1.3x target: {s:?}"
    );
    assert!(
        s.costs.other >= 30_000 + 10_000,
        "licences are costs: {s:?}"
    );
    assert_eq!(ended(&ev), Some((s.net_profit, 2)));
    println!("s3 golden: sold out in week {sold_week}, {s:?}");
}

#[test]
#[ignore = "long gate: plays the scenario on the full-scale world"]
fn without_the_trade_licence_cargo_may_not_leave_the_nation() {
    let mut sim = s3();
    let g = good(&sim, "solith_jewellery");
    buy(&mut sim, g, CARGO);
    let mut ev = Vec::new();
    for to in &ROUTE[..2] {
        let leave = Travel {
            destination: node(&sim, to),
            way: None,
            guards: false,
            insurance: false,
        };
        assert_eq!(
            refused(sim.preview(&leave)),
            "accepted",
            "{to} is still home"
        );
        hop(&mut sim, to, false, &mut ev);
    }
    let out = Travel {
        destination: node(&sim, "k0"),
        way: None,
        guards: false,
        insurance: false,
    };
    assert_eq!(
        refused(sim.preview(&out)),
        "Carrying cargo out of this nation needs its trade license."
    );
}

#[test]
#[ignore = "long gate: plays the scenario on the full-scale world"]
fn without_the_foreign_licence_the_sale_is_refused() {
    let mut sim = s3();
    let mut ev = Vec::new();
    let g = abroad(&mut sim, true, &mut ev);
    let sale = SellGoods {
        good: g,
        quantity: CARGO,
    };
    assert_eq!(
        refused(sim.preview(&sale)),
        "Selling this good here needs this nation's license."
    );
}

#[test]
#[ignore = "long gate: plays the scenario on the full-scale world"]
fn ignoring_everything_ends_with_an_honest_statement() {
    let mut sim = s3();
    let ev = finish(&mut sim);
    let s = statement(&sim);
    assert_honest(&s);
    assert_eq!((s.weeks, s.net_profit, s.revenue), (30, 0, 0));
    assert_eq!(ended(&ev), Some((0, 0)));
    assert!(!dialogs(&ev).iter().any(|d| d.0 == "abroad"));
}

/// A scenario on the small free world: the refusals below hold in every scenario.
fn small_scenario() -> Simulation {
    let text = r#"(id: "t", title: "Test", seed: 3, start_node: "aur_n1_r1_c1_v1",
        start_coins: 5000, weeks: 8, objectives: [], events: [])"#;
    let def = ScenarioDef::parse(text).expect("parse");
    let source = FileDataSource::new(common::data_dir());
    SimulationBuilder::from_data(&source, 99)
        .expect("builder")
        .scenario(def)
        .build()
        .expect("build")
}

/// Scenarios trade through the weekly queue only (V44 Plan A Task 3).
#[test]
fn scenario_mode_refuses_immediate_trades() {
    let mut sim = small_scenario();
    let refused = sim.open_week().unwrap().expect_err("refused");
    assert_eq!(refused.code, RejectCode::ScenarioUnsupported);
    let cmd = PlayerCommand::BuyGoods {
        good: 0,
        quantity: 1,
        pay_from_deposit: false,
    };
    let outcome = sim.apply_now(cmd, None).unwrap();
    let reason = outcome.result.expect_err("refused");
    assert_eq!(reason.code, RejectCode::ScenarioUnsupported);
    // Nor does a scenario trip wait on the road (V44 Plan B Task 1).
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.travel_destination = 0;
    player.arrival_turn = i32::MAX;
    let reason = sim.preview(&WaitOnRoad).reject().expect("refused");
    assert_eq!(reason.code, RejectCode::ScenarioUnsupported);
    // Nor does its player walk over tiles (tile territory, spec 8.5).
    let walk = WalkTiles {
        tiles: vec![0],
        guards: false,
    };
    let reason = sim.preview(&walk).reject().expect("refused");
    assert_eq!(reason.code, RejectCode::ScenarioUnsupported);
    let journey = PlannedJourney {
        destination: 1,
        way: Criterion::Cost,
        order: Criterion::ALL,
        guards: false,
        insurance: false,
    };
    let reason = sim.preview(&journey).reject().expect("refused");
    assert_eq!(reason.code, RejectCode::ScenarioUnsupported);
}
