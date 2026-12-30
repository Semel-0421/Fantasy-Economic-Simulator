//! The planned journey (tile territory, spec 7.4 to 7.6 and section 9 "Two ways").
use crate::common;
use crate::walk::{encounters, fees, tolls, traveller, walked, Traveller};

use common::land::{node, tiles, LandMap, EAST, MIDDLE, VILLAGE, WEST};
use common::metals::set_turn;
use fes_core::Fx;
use fes_data::TileTerrain;
use fes_sim::agents::player::PlayerState;
use fes_sim::commands::journey::{PlannedJourney, PlannedWay};
use fes_sim::commands::places::BuildRoad;
use fes_sim::commands::travel::{WaitOnRoad, LOSS_CARGO, LOSS_CASH};
use fes_sim::commands::Command;
use fes_sim::views::{journey_quote, player_place, JourneyQuote};
use fes_sim::world::Criterion::{self, Cost, Safety, Time};
use fes_sim::world::{TileCosts, TileRoads, TileWorks, WorkHolder, WorkKind};
use fes_sim::{PlayerCommand, RejectCode, RejectReason, SimEventRecord as E, Simulation};

const DEFAULT: [Criterion; 3] = Criterion::ALL;
/// Open ground is hardly dearer than the road, so that the way round a gate pays.
const CHEAP_GROUND: &[&str] = &["road.charge.plains,1", "trail.charge.plains,2"];
/// Row and columns of the road.
const ROAD: i32 = 1;

fn quote(walk: &Traveller, to: &str, order: [Criterion; 3]) -> Result<JourneyQuote, RejectReason> {
    let to = node(&walk.sim, to);
    journey_quote(walk.sim.context(), to, order, false, false)
}

fn journey(walk: &Traveller, to: &str, way: Criterion) -> PlannedJourney {
    PlannedJourney {
        destination: node(&walk.sim, to),
        way,
        order: DEFAULT,
        guards: false,
        insurance: false,
    }
}

fn refusal(walk: &Traveller, order: &PlannedJourney) -> RejectCode {
    let hash = walk.sim.world_hash();
    let reason = order.validate(walk.sim.context()).reject();
    assert_eq!(walk.sim.world_hash(), hash, "a check changes nothing");
    reason.expect("a refusal").code
}

fn set_off(walk: &mut Traveller, order: &PlannedJourney) -> Vec<E> {
    let money = walk.money();
    let refused = order.validate(walk.sim.context()).reject();
    assert_eq!(refused, None);
    order.apply(walk.sim.context_mut());
    assert_eq!(walk.money(), money, "coins are conserved");
    walk.events()
}

fn price(way: &PlannedWay) -> i64 {
    let tolls: i64 = way.tolls.iter().map(|&(_, coins)| coins).sum();
    way.carriage + way.base_fee + way.guards + way.insurance + tolls
}

#[test]
fn the_cheapest_way_goes_round_the_gate_and_the_order_picks() {
    let walk = Traveller::loaded(CHEAP_GROUND);
    let seen = quote(&walk, MIDDLE, DEFAULT).unwrap();
    let [cheap, fast, safe] = &seen.ways;
    assert_eq!([cheap.by, fast.by, safe.by], [Cost, Time, Safety]);
    let road = walk.row(ROAD, 1..=8);
    assert_eq!((&fast.tiles, &safe.tiles), (&road, &road));
    assert!(fast.insurable && !cheap.insurable);
    let gate = node(&walk.sim, "x_n1_r2");
    assert!(fast.tolls.iter().any(|toll| toll.0 == gate));
    assert!(cheap.tolls.iter().all(|toll| toll.0 != gate));
    assert!(price(cheap) < price(fast) && cheap.danger > safe.danger);
    assert_eq!(seen.recommended, Cost);
    let safely = quote(&walk, MIDDLE, [Safety, Cost, Time]).unwrap();
    // The fastest and the safest have the same tiles; the first of them is named.
    assert_eq!(safely.recommended, Time);
    // On today's ground the road is the cheapest too.
    let walk = Traveller::loaded(&[]);
    let seen = quote(&walk, MIDDLE, DEFAULT).unwrap();
    assert!(seen.ways.iter().all(|way| way.tiles == road));
}

#[test]
fn what_is_quoted_is_what_is_paid() {
    let config = [CHEAP_GROUND, &["road.base_fee,7"]].concat();
    for (way, guards, insurance) in [
        (Cost, false, false),
        (Time, true, true),
        (Safety, true, false),
    ] {
        let mut walk = Traveller::loaded(&config);
        let to = node(&walk.sim, MIDDLE);
        let order = PlannedJourney {
            guards,
            insurance,
            ..journey(&walk, MIDDLE, way)
        };
        let seen = journey_quote(walk.sim.context(), to, DEFAULT, guards, insurance).unwrap();
        let seen = seen.ways.into_iter().find(|w| w.by == way).unwrap();
        assert!(seen.affordable && seen.carriage > 0);
        assert_eq!((seen.guards > 0, seen.insurance > 0), (guards, insurance));
        assert_eq!(seen.base_fee, 7, "once, though the way passes a settlement");
        // The coins of the bill are enough, one less is not.
        let purse = |walk: &mut Traveller, coins| {
            let player = walk.sim.context_mut().world.get_mut::<PlayerState>();
            player.coins.fill(0);
            player.coins[seen.currency as usize] = coins;
        };
        purse(&mut walk, price(&seen) - 1);
        assert_eq!(refusal(&walk, &order), RejectCode::NoFunds);
        purse(&mut walk, price(&seen));
        let events = set_off(&mut walk, &order);
        assert_eq!(tolls(&events), seen.tolls);
        let E::JourneyStarted(paid) = events[0] else {
            panic!("{events:?}");
        };
        let fees = (paid.carriage, paid.base_fee, paid.guards, paid.insurance);
        assert_eq!(fees, (seen.carriage, 7, seen.guards, seen.insurance));
        if encounters(&events) == 0 {
            assert_eq!(walk.coins(), 0);
        }
    }
}

#[test]
fn the_pass_is_the_tolls_met_one_by_one_and_no_slower() {
    let mut walk = Traveller::loaded(&[]);
    walk.licence("x_n1");
    let seen = quote(&walk, EAST, DEFAULT).unwrap();
    let fast = &seen.ways[1];
    assert_eq!(fast.tiles, walk.row(ROAD, 1..=12));
    let costs = walk.sim.context().services.get::<TileCosts>();
    let time = |a: i32, b: i32| costs.step(a as usize, b as usize).unwrap().half_permille();
    // As far as each week goes, but never to end it in a settlement on the way.
    let (mut weeks, mut left) = (vec![Vec::new()], 2000);
    for pair in fast.tiles.windows(2) {
        let time = time(pair[0], pair[1]);
        if time > left {
            weeks.push(Vec::new());
            left = 2000;
        }
        left -= time;
        weeks.last_mut().unwrap().push(pair[1]);
    }
    let mut paid = Vec::new();
    for week in &weeks {
        paid.extend(tolls(&walk.go(week)));
        walk.close();
    }
    walk.close();
    assert_eq!(walk.player().node, node(&walk.sim, EAST));
    assert_eq!(paid, fast.tolls);
    assert!(fast.weeks as usize <= weeks.len());
}

#[test]
fn a_way_without_its_licence_is_not_offered() {
    let mut walk = Traveller::loaded(&[]);
    let border = |way: &PlannedWay| {
        let row = |tile: i32| tile / 14;
        let at = way
            .tiles
            .windows(2)
            .find(|w| w[0] % 14 == 9 && w[1] % 14 == 10);
        at.is_some_and(|w| row(w[0]) == ROAD && row(w[1]) == ROAD)
    };
    let without = quote(&walk, EAST, DEFAULT).unwrap();
    for way in &without.ways {
        assert!(!border(way) && way.licences.is_empty(), "{way:?}");
    }
    walk.licence("x_n1");
    let with = quote(&walk, EAST, DEFAULT).unwrap();
    assert!(border(&with.ways[1]) && with.ways[1].insurable);
    let nation = node(&walk.sim, "x_n1");
    assert_eq!(
        with.ways[1]
            .licences
            .iter()
            .map(|l| l.1)
            .collect::<Vec<_>>(),
        [nation]
    );
    // An empty cart needs none and pays for no goods.
    let empty = quote(&traveller(&["road.base_fee,0"]), EAST, DEFAULT).unwrap();
    assert!(border(&empty.ways[1]) && empty.ways[1].licences.is_empty());
    assert_eq!(empty.ways.each_ref().map(price), [0; 3]);
}

#[test]
fn a_journey_goes_straight_to_its_end() {
    let mut walk = traveller(&[]);
    let order = journey(&walk, MIDDLE, Time);
    set_off(&mut walk, &order);
    let turn = walk.sim.turn();
    let place = |walk: &Traveller| player_place(walk.sim.context()).unwrap();
    let seen = place(&walk);
    assert_eq!((seen.week, seen.weeks, seen.arrival_turn), (0, 2, turn + 2));
    assert_eq!(seen.way, walk.row(ROAD, 1..=8));
    assert!(seen.on_the_road && seen.destination == order.destination);
    assert_eq!(refusal(&walk, &order), RejectCode::Travelling);
    walk.close();
    assert_eq!(place(&walk).week, 1);
    let turned = walked(&walk.row(ROAD, [2]), false);
    let turned = turned.validate(walk.sim.context()).reject().unwrap();
    assert_eq!(turned.code, RejectCode::Travelling);
    // An empty cart may wait; the week does not bring it nearer.
    WaitOnRoad.apply(walk.sim.context_mut());
    walk.close();
    assert_eq!(place(&walk).week, 1);
    walk.close();
    assert_eq!(place(&walk).week, 2);
    walk.close();
    let seen = place(&walk);
    assert_eq!((seen.node, seen.on_the_road), (order.destination, false));
    assert!(seen.way.is_empty() && walk.player().journey.is_none());

    let mut loaded = Traveller::loaded(&[]);
    let order = journey(&loaded, MIDDLE, Time);
    set_off(&mut loaded, &order);
    loaded.close();
    let waits = WaitOnRoad.validate(loaded.sim.context()).reject().unwrap();
    assert_eq!(waits.code, RejectCode::CarryingGoods);
}

#[test]
fn a_journey_rolls_once_at_departure_and_insurance_pays_for_goods() {
    let mut seen = [false; 2];
    for turn in 1..=20 {
        let mut walk = Traveller::loaded(&["danger.value_scale,1"]);
        set_turn(&mut walk.sim, turn);
        let order = PlannedJourney {
            insurance: true,
            ..journey(&walk, MIDDLE, Time)
        };
        let goods = walk.cart()[0].1;
        let before = walk.sim.world().inventory_write_offs().clone();
        let events = set_off(&mut walk, &order);
        let met = events.iter().find_map(|event| match event {
            E::TripEncounter(met) => Some(*met),
            _ => None,
        });
        let met = met.expect("a certain encounter");
        assert_eq!(
            (encounters(&events), met.destination),
            (1, order.destination)
        );
        let left = walk.cart().first().map_or(0, |row| row.1);
        assert!(met.loss == LOSS_CASH || met.loss == LOSS_CARGO);
        assert_eq!(met.loss == LOSS_CARGO, left < goods);
        assert_eq!(met.loss == LOSS_CARGO, met.refund > 0);
        let evidence = walk.sim.world().inventory_write_offs();
        assert_eq!(met.loss == LOSS_CARGO, evidence != &before);
        for _ in 0..2 {
            assert_eq!(encounters(&walk.close()), 0, "the roll was at departure");
        }
        seen[usize::from(met.loss == LOSS_CASH)] = true;
        if seen == [true; 2] {
            return;
        }
    }
    panic!("one outcome never came: {seen:?}");
}

#[test]
fn guards_lower_the_chance_and_the_danger_is_that_of_the_tiles() {
    let walk = Traveller::loaded(&[]);
    let to = node(&walk.sim, MIDDLE);
    let ways = |guards| {
        let seen = journey_quote(walk.sim.context(), to, DEFAULT, guards, false);
        seen.unwrap().ways[1].clone()
    };
    let (alone, guarded) = (ways(false), ways(true));
    assert_eq!(alone.danger, guarded.danger);
    assert!(guarded.encounter_chance < alone.encounter_chance);
    // More than a week on the road is more dangerous than the week of 50 permille.
    assert!(alone.danger > Fx::from_permille(50).raw());
}

#[test]
fn an_order_that_is_no_journey_is_refused() {
    let mut walk = Traveller::loaded(CHEAP_GROUND);
    let good = journey(&walk, MIDDLE, Cost);
    let with = |destination| PlannedJourney {
        destination,
        ..good
    };
    let twice = PlannedJourney {
        order: [Cost, Cost, Time],
        ..good
    };
    let insured = PlannedJourney {
        insurance: true,
        ..good
    };
    let here = node(&walk.sim, WEST);
    let region = node(&walk.sim, "x_n1_r2");
    for order in [
        with(-1),
        with(i32::MAX),
        with(here),
        with(region),
        twice,
        insured,
    ] {
        assert_eq!(refusal(&walk, &order), RejectCode::Other, "{order:?}");
    }
    walk.stand(walk.tile(0, 2), "x_n1_r1");
    assert_eq!(refusal(&walk, &good), RejectCode::Travelling);

    let heavy = Traveller::loaded(&["cargo.cart.max_weight,1"]);
    assert_eq!(refusal(&heavy, &good), RejectCode::CartFull);
    let bare = Traveller {
        sim: LandMap::new(&[]).without_columns().build(),
    };
    assert_eq!(refusal(&bare, &good), RejectCode::NotOffered);
}

#[test]
fn two_runs_and_a_reload_on_a_journey_are_equal() {
    let map = LandMap::new(CHEAP_GROUND);
    let run = |reload: bool| {
        let mut walk = Traveller::loaded(CHEAP_GROUND);
        let order = PlayerCommand::PlannedJourney {
            destination: node(&walk.sim, MIDDLE),
            way: Cost,
            order: [Time, Cost, Safety],
            guards: true,
            insurance: false,
        };
        let hash = walk.sim.world_hash();
        let command = order.into_command();
        assert_eq!(walk.sim.preview_queued(command.as_ref()).error, None);
        assert_eq!(walk.sim.world_hash(), hash);
        walk.sim.queue(command);
        let mut all = Vec::new();
        for week in 0..3 {
            all.extend(walk.sim.step().unwrap().events);
            assert_eq!(walk.player().journey.is_some(), week < 2);
            if reload {
                let db = fes_data::database::GameDatabase::load(&map).unwrap();
                let file = fes_data::MapDef::load(&map).unwrap();
                let player = walk.player().clone();
                walk.sim = Simulation::load(db, file, &walk.sim.save()).unwrap();
                assert_eq!(walk.player(), &player);
            }
        }
        assert_eq!(walk.player().node, node(&walk.sim, MIDDLE));
        (walk.sim.world_hash(), tolls(&all), encounters(&all))
    };
    assert_eq!(run(false), run(false));
    assert_eq!(run(true), run(false));
}

#[test]
fn a_short_way_to_a_village_owes_the_surcharge_on_its_specialty() {
    let mut walk = traveller(&[]);
    let special = walk.traded_good(true);
    walk.load(special, 10);
    let seen = quote(&walk, VILLAGE, DEFAULT).unwrap();
    let village = node(&walk.sim, VILLAGE);
    let road = &seen.ways[1];
    assert_eq!((road.weeks, road.tolls.len()), (1, 1));
    assert_eq!(road.tolls[0].0, village);
    let order = journey(&walk, VILLAGE, Time);
    let events = set_off(&mut walk, &order);
    assert_eq!(tolls(&events), road.tolls);
}

/// The loader joins the settlements of a continent, so the water comes after it.
fn flood(walk: &mut Traveller, column: i32) {
    let mut map = tiles(&walk.sim).clone();
    for row in 0..map.rows {
        map.terrain[walk.tile(row, column) as usize] = TileTerrain::Water;
    }
    let ctx = walk.sim.context();
    let (holders, danger) = (ctx.services.get(), ctx.services.get());
    let roads = ctx.world.get::<TileRoads>().now();
    let config = &ctx.services.database.config;
    let costs = TileCosts::new(&map, (roads, &[]), holders, danger, config);
    *walk.sim.context_mut().services.get_mut::<TileCosts>() = costs;
}

#[test]
fn a_place_over_the_water_has_no_way() {
    let mut walk = Traveller::loaded(&[]);
    flood(&mut walk, 10);
    assert!(quote(&walk, MIDDLE, DEFAULT).is_ok());
    let refused = quote(&walk, EAST, DEFAULT).unwrap_err();
    assert_eq!(refused.text, "No way over land to the destination.");
    let order = journey(&walk, EAST, Cost);
    assert_eq!(refusal(&walk, &order), RejectCode::Other);
}

#[test]
fn free_movement_after_a_journey_starts_anew() {
    let mut walk = Traveller::loaded(&["road.base_fee,7"]);
    let order = journey(&walk, MIDDLE, Time);
    set_off(&mut walk, &order);
    (0..3).for_each(|_| drop(walk.close()));
    assert_eq!(walk.player().node, order.destination);
    // By road inside the region of the destination.
    let events = walk.go(&walk.row(ROAD, [7]));
    assert_eq!(tolls(&events), []);
    assert_eq!(fees(&events)[0].1, 7);
}

/// The player has the way from the west city to its village paved.
#[test]
fn a_road_built_changes_the_next_quote_and_no_journey_under_way() {
    let config = &[
        "road.charge.plains,600",
        "trail.charge.plains,1000",
        "road.build_weeks,1",
        "road.upkeep,0",
    ];
    let pave = |walk: &mut Traveller| {
        let destination = node(&walk.sim, VILLAGE);
        walk.sim.queue(Box::new(BuildRoad { destination }));
    };
    let is_paved = |walk: &Traveller| {
        let mut works = walk.sim.world().get::<TileWorks>().iter();
        let own = works.find(|w| (w.kind, w.holder) == (WorkKind::Paving, WorkHolder::Player));
        own.expect("the paving of the player").finished
    };
    let by_road = |walk: &Traveller| quote(walk, MIDDLE, DEFAULT).unwrap().ways[1].clone();

    let mut home = Traveller::loaded(config);
    let before = by_road(&home);
    pave(&mut home);
    home.sim.step().unwrap();
    assert_eq!(
        by_road(&home).carriage,
        before.carriage,
        "still being built"
    );
    home.sim.step().unwrap();
    let after = by_road(&home);
    assert_eq!(after.tiles, before.tiles);
    assert!(after.carriage < before.carriage && after.danger < before.danger);

    let mut away = Traveller::loaded(config);
    pave(&mut away);
    let order = journey(&away, MIDDLE, Time);
    away.sim.queue(Box::new(order));
    let turn = away.sim.turn();
    let events = away.sim.step().unwrap().events;
    let paid = events.iter().find_map(|event| match event {
        E::JourneyStarted(paid) => Some(*paid),
        _ => None,
    });
    let paid = paid.expect("the journey starts");
    assert_eq!(
        (paid.carriage, tolls(&events)),
        (before.carriage, before.tolls)
    );
    let under_way = away.player().clone();
    assert_eq!(under_way.arrival_turn, turn + before.weeks);
    assert!(!is_paved(&away));
    let events = away.sim.step().unwrap().events;
    assert!(is_paved(&away), "finished in the second week");
    assert_eq!(away.player(), &under_way);
    assert_eq!(tolls(&events), []);
    away.sim.step().unwrap();
    assert_eq!(away.player().node, order.destination);
}
