//! Scenarios on tiles (tile territory, spec 8.5): planned journeys along the roads, scripted raids
//! on a stretch of road, and scripts that wait for the player at a place.
#![cfg(feature = "scenario")]
use crate::common::land::{node, LandMap, EAST, MIDDLE, VILLAGE, WEST};
use crate::common::{self, data_dir};
use crate::walk::{walked, Traveller};

use fes_data::{DataSource, FileDataSource};
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::player::PlayerState;
use fes_sim::commands::journey::{PlannedJourney, PlannedWay};
use fes_sim::commands::travel::{Travel, LOSS_CARGO, LOSS_NONE};
use fes_sim::commands::Command;
use fes_sim::scenario::{PendingRaid, ScenarioDef, ScenarioRules};
use fes_sim::views::{journey_quote, trip_quote};
use fes_sim::world::{Criterion, NodeTable, RouteTable, Way};
use fes_sim::{RejectCode, RejectReason, SimEventRecord as E, Simulation, SimulationBuilder};

/// The village next to the middle city, away from the west.
const BEYOND: &str = "x_n1_r2_c1_v1";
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
    let walk = loaded(config, rules);
    set_off(walk, [VILLAGE, MIDDLE], to, guards)
}

/// Sets off to `to` with a raid waiting on the road between the `ends`.
fn set_off(mut walk: Traveller, ends: [&str; 2], to: &str, guards: bool) -> (Option<u8>, usize) {
    let raid = raid(&walk.sim, ends[0], ends[1]);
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

/// A loaded cart at `start` on this map, in a scenario.
fn cart_at(map: &LandMap, start: &str) -> Traveller {
    let mut walk = Traveller { sim: map.build() };
    let good = walk.traded_good(false);
    let start = node(&walk.sim, start);
    let ctx = walk.sim.context_mut();
    let player = ctx.world.get_mut::<PlayerState>();
    player.node = start;
    player.coins.fill(1_000_000);
    ctx.world.get_mut::<CargoTable>().clear(PLAYER_CART);
    ctx.services.add(ScenarioRules::scenario()).unwrap();
    walk.load(good, 10);
    walk
}

#[test]
fn a_raid_strikes_in_its_direction_only() {
    let map = LandMap::new(&[]);
    // Four tiles between the ends, then one.
    for [from, to] in [[VILLAGE, MIDDLE], [WEST, VILLAGE]] {
        let there = set_off(cart_at(&map, from), [from, to], to, false);
        assert_eq!(there, (Some(LOSS_CARGO), 0));
        let back = set_off(cart_at(&map, to), [from, to], from, false);
        assert_eq!(back, (None, 1));
    }
}

/// A journey along the road that enters neither the village nor the middle city.
#[test]
fn a_journey_past_the_ends_of_a_stretch() {
    let map = LandMap::new(&[]).aside();
    let walk = cart_at(&map, WEST);
    let tiles = way(&walk.sim, BEYOND).unwrap().tiles;
    let ends = [walk.tile(0, 3), walk.tile(0, 8)];
    assert!(ends.iter().all(|end| !tiles.contains(end)));
    // It holds all the road between the two.
    let along = set_off(walk, [VILLAGE, MIDDLE], BEYOND, false);
    assert_eq!(along, (Some(LOSS_CARGO), 0));
    // With one tile between the ends it would have to enter the village.
    let past = set_off(cart_at(&map, WEST), [WEST, VILLAGE], BEYOND, false);
    assert_eq!(past, (None, 1));
}

#[test]
fn a_preview_leaves_the_raid_armed() {
    let mut walk = cart_at(&LandMap::new(&[]), WEST);
    let raid = raid(&walk.sim, VILLAGE, MIDDLE);
    let ctx = walk.sim.context_mut();
    ctx.services.get_mut::<ScenarioRules>().pending_raids = vec![raid];
    let order = journey(&walk.sim, MIDDLE, false);
    assert_eq!(walk.sim.preview(&order).reject(), None);
    assert!(walk.sim.preview_queued(&order).error.is_none());
    let rules = walk.sim.context().services.get::<ScenarioRules>();
    assert_eq!(rules.pending_raids, [raid]);
}

fn play(events: &str) -> Simulation {
    build(&LandMap::new(&[]), WEST, events).expect("build")
}

fn build(source: &dyn DataSource, start: &str, events: &str) -> Result<Simulation, String> {
    let text = format!(
        r#"(id: "t", title: "Test", seed: 3, start_node: "{start}", start_coins: 5000, weeks: 20,
        objectives: [], events: [{events}])"#
    );
    let def = ScenarioDef::parse(&text).expect("parse");
    SimulationBuilder::from_data(source, 3)
        .and_then(|builder| builder.scenario(def).build())
        .map_err(|e| e.to_string())
}

/// The warning at `from` of a raid on the way to `to`.
fn warning(from: &str, to: &str) -> String {
    format!(
        r#"(id: "warning", trigger: PlayerAt("{from}"), fallback_week: 15, effects: [
            Dialog("x"), Raid(from: "{from}", to: "{to}", loss_permille: 500)])"#
    )
}

#[test]
fn a_raid_needs_a_road() {
    let refused = |source: &dyn DataSource, from: &str, to: &str| {
        let built = build(source, from, &warning(from, to));
        let error = built.err().expect("no road for the raid");
        assert!(error.contains("No road from"), "{error}");
    };
    refused(&LandMap::new(&[]), WEST, EAST);
    // A way over land that leaves the road, in the shipped set.
    let shipped = FileDataSource::new(data_dir());
    let sim = common::build(&shipped, 3);
    let services = &sim.context().services;
    let (routes, nodes) = (services.get::<RouteTable>(), services.get::<NodeTable>());
    let entries = (0..routes.from.len()).filter_map(|route| routes.entry(route));
    let open = entries.into_iter().find(|entry| !entry.road);
    let open = open.expect("a way off the road");
    refused(&shipped, nodes.key_of(open.from), nodes.key_of(open.to));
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
    let mut sim = play(&warning(VILLAGE, MIDDLE));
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

#[test]
fn the_fallback_week_opens_the_road() {
    let mut sim = play(&warning(VILLAGE, MIDDLE));
    while sim.statement().expect("a scenario").weeks < 14 {
        assert_eq!(week(&mut sim), [] as [String; 0]);
        assert!(way(&sim, MIDDLE).is_err());
    }
    assert_eq!(week(&mut sim), ["warning"]);
    assert!(way(&sim, MIDDLE).is_ok());
}
