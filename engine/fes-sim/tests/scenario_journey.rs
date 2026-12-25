//! Scenarios on tiles (tile territory, spec 8.5): planned journeys along the roads, scripted raids
//! on a stretch of road, and scripts that wait for the player at a place.
#![cfg(feature = "scenario")]
use crate::common::land::{node, LandMap, EAST, MIDDLE, VILLAGE, WEST};
use crate::walk::{walked, Traveller};

use fes_sim::commands::journey::{PlannedJourney, PlannedWay};
use fes_sim::commands::travel::{Travel, LOSS_CARGO, LOSS_NONE};
use fes_sim::commands::Command;
use fes_sim::scenario::{PendingRaid, ScenarioDef, ScenarioRules};
use fes_sim::views::{journey_quote, trip_quote};
use fes_sim::world::{Criterion, Way};
use fes_sim::{RejectCode, RejectReason, SimEventRecord as E, Simulation, SimulationBuilder};

/// Open ground hardly dearer than the road.
const CHEAP_GROUND: &[&str] = &["road.charge.plains,1", "trail.charge.plains,2"];

fn journey(sim: &Simulation, to: &str, guards: bool) -> PlannedJourney {
    PlannedJourney {
        destination: node(sim, to),
        way: Criterion::Cost,
        order: Criterion::ALL,
        guards,
        insurance: false,
    }
}

fn refusal(sim: &Simulation, order: &dyn Command) -> RejectReason {
    let refused = order.validate(sim.context()).reject();
    refused.expect("a refusal")
}

fn way(sim: &Simulation, to: &str) -> Result<PlannedWay, RejectReason> {
    let to = node(sim, to);
    let quote = journey_quote(sim.context(), to, Criterion::ALL, false, false)?;
    let [cheapest, ..] = quote.ways;
    Ok(cheapest)
}

/// A loaded cart in the west city, with these rules.
fn loaded(config: &[&str], rules: ScenarioRules) -> Traveller {
    let mut walk = Traveller::loaded(config);
    walk.sim.context_mut().services.add(rules).unwrap();
    walk
}

fn raid(sim: &Simulation, from: &str, to: &str) -> PendingRaid {
    PendingRaid {
        from: node(sim, from),
        to: node(sim, to),
        loss_permille: 500,
    }
}

#[test]
fn a_scenario_goes_by_planned_journey_only() {
    let walk = loaded(&[], ScenarioRules::scenario());
    let sim = &walk.sim;
    let order = journey(sim, MIDDLE, false);
    assert_eq!(order.validate(sim.context()).reject(), None);
    let on_foot = refusal(sim, &walked(&[walk.tile(1, 2)], false));
    assert_eq!(on_foot.code, RejectCode::ScenarioUnsupported);
    let trips = [(VILLAGE, Way::Land), (EAST, Way::Water)];
    for (to, way) in trips {
        let trip = Travel {
            destination: node(sim, to),
            way: Some(way),
            guards: false,
            insurance: false,
        };
        let refused = refusal(sim, &trip);
        assert_eq!(refused.code, RejectCode::ScenarioUnsupported);
        let quote = trip_quote(sim, trip.destination, trip.way, false, false);
        assert_eq!(quote, Err(refused));
    }
}

#[test]
fn a_scenario_keeps_to_the_roads() {
    let free = Traveller::loaded(CHEAP_GROUND);
    let round = way(&free.sim, EAST).expect("off the road over the border");
    assert!(!round.insurable && round.licences.is_empty());
    let walk = loaded(CHEAP_GROUND, ScenarioRules::scenario());
    let refused = way(&walk.sim, EAST).unwrap_err();
    assert_eq!(refused.code, RejectCode::NoLicence);
    assert!(way(&walk.sim, MIDDLE).unwrap().insurable);
}

/// Sets off to `to` with a raid waiting on the road from the village to the middle city; the loss
/// of the encounter, and how many raids still wait.
fn raided(config: &[&str], active: bool, to: &str, guards: bool) -> (Option<u8>, usize) {
    let rules = ScenarioRules {
        active,
        encounters_off: true,
        ..Default::default()
    };
    let mut walk = loaded(config, rules);
    let raid = raid(&walk.sim, VILLAGE, MIDDLE);
    let ctx = walk.sim.context_mut();
    ctx.services.get_mut::<ScenarioRules>().pending_raids = vec![raid];
    let goods = walk.cart()[0].1;
    let before = walk.sim.world().inventory_write_offs().clone();
    let order = journey(&walk.sim, to, guards);
    assert_eq!(order.validate(walk.sim.context()).reject(), None);
    order.apply(walk.sim.context_mut());
    let loss = walk.events().into_iter().find_map(|event| match event {
        E::TripEncounter(met) => Some(met.loss),
        _ => None,
    });
    let robbed = loss == Some(LOSS_CARGO);
    let left = if robbed { goods - goods / 2 } else { goods };
    assert_eq!(walk.cart()[0].1, left);
    let evidence = walk.sim.world().inventory_write_offs();
    assert_eq!(evidence != &before, robbed);
    let rules = walk.sim.context().services.get::<ScenarioRules>();
    (loss, rules.pending_raids.len())
}

#[test]
fn a_raid_strikes_on_its_stretch_and_not_beside_it() {
    assert_eq!(raided(&[], true, MIDDLE, false), (Some(LOSS_CARGO), 0));
    assert_eq!(raided(&[], true, MIDDLE, true), (Some(LOSS_NONE), 0));
    // The journey ends where the stretch begins.
    assert_eq!(raided(&[], true, VILLAGE, false), (None, 1));
    // To the same place off the road, as only a world without the rule of the roads offers it.
    assert_eq!(raided(CHEAP_GROUND, false, MIDDLE, false), (None, 1));
}

fn play(events: &str) -> Simulation {
    let text = format!(
        r#"(id: "t", title: "Test", seed: 3, start_node: "{WEST}", start_coins: 5000, weeks: 20,
        objectives: [], events: [{events}])"#
    );
    let def = ScenarioDef::parse(&text).expect("parse");
    SimulationBuilder::from_data(&LandMap::new(&[]), 3)
        .and_then(|builder| builder.scenario(def).build())
        .expect("build")
}

/// The dialogs of the next week.
fn week(sim: &mut Simulation) -> Vec<String> {
    let events = sim.step().expect("step").events;
    let told = events.into_iter().filter_map(|event| match event {
        E::ScenarioDialog { event, .. } => Some(event),
        E::CommandRejected { reason, .. } => panic!("{reason}"),
        _ => None,
    });
    told.collect()
}

#[test]
fn a_script_meets_the_player_at_the_end_of_a_long_journey() {
    let mut sim = play(&format!(
        r#"(id: "there", trigger: PlayerAt("{MIDDLE}"), fallback_week: 15, effects: [Dialog("x")]),
        (id: "passed", trigger: PlayerAt("{VILLAGE}"), fallback_week: 16, effects: [Dialog("x")])"#
    ));
    let weeks = way(&sim, MIDDLE).unwrap().weeks;
    assert!(weeks >= 2);
    let order = journey(&sim, MIDDLE, false);
    sim.queue(Box::new(order));
    for _ in 0..weeks {
        assert_eq!(week(&mut sim), [] as [String; 0], "on the way");
    }
    assert_eq!(week(&mut sim), ["there"]);
}

#[test]
fn a_journey_stops_where_the_script_warns_of_the_road() {
    let mut sim = play(&format!(
        r#"(id: "warning", trigger: PlayerAt("{VILLAGE}"), fallback_week: 15, effects: [
            Dialog("x"), Raid(from: "{VILLAGE}", to: "{MIDDLE}", loss_permille: 500)])"#
    ));
    let refused = way(&sim, MIDDLE).unwrap_err();
    assert_eq!(refused.code, RejectCode::ScenarioUnsupported);
    let village = i64::from(node(&sim, VILLAGE));
    assert_eq!(refused.args, [("node".to_owned(), village)]);
    let stop = journey(&sim, VILLAGE, false);
    sim.queue(Box::new(stop));
    let mut told = Vec::new();
    while told.is_empty() {
        told = week(&mut sim);
    }
    assert_eq!(told, ["warning"]);
    assert!(sim.turn() < 10, "before the fallback");
    assert!(way(&sim, MIDDLE).is_ok());
}
