//! A trail is a back way (hex trails, spec 5.5): no gate, no keeper, no cover, for the player and
//! for whole worlds. The merchants' own sums are tested beside their code.
use crate::common;
use common::metals::assert_physical_balance;
use common::trails::{node, route, routes, TrailMap, EAST, EAST_CITY, WEST, WEST_CITY};
use common::{assert_conserved, assert_saved_and_loaded, build_written_roads};
use fes_core::{DetRandom, Fx};
use fes_sim::agents::cargo::{merchant_holder, CargoTable, PLAYER_CART};
use fes_sim::agents::money_ledger::state_account;
use fes_sim::agents::player::PlayerState;
use fes_sim::agents::AgentTable;
use fes_sim::clock::WEEKS_PER_QUARTER;
use fes_sim::commands::travel::{cargo_fits, cargo_may_leave, trade_licenses_needed, Travel};
use fes_sim::economy::MarketStore;
use fes_sim::stats::aggregate::Scope;
use fes_sim::stats::office::Period;
use fes_sim::stats::{Account, Record, TransferKind};
use fes_sim::views::{macro_release, map_tiles, trip_quote, TripQuoteView};
use fes_sim::world::{NodeBanks, NodeSpecialties, NodeTable, NodeTolls, RouteHazards, RouteTable};
use fes_sim::{Command, CommandResult, RejectCode, Simulation};

/// The villages joined by a road with the turns and the charge of the trail and its danger.
const TWIN: &str = "1,300,0,,";
const TWIN_DANGER: &str = "terrain.road.danger_permille,4000";

fn by_trail() -> Simulation {
    at_west(TrailMap::new(&["terrain.trail.danger_permille,4000"]))
}

fn by_road() -> Simulation {
    at_west(TrailMap::new(&[TWIN_DANGER]).road(TWIN))
}

/// The player in the western village, rich and without a licence.
fn at_west(map: TrailMap) -> Simulation {
    let mut sim = map.build();
    let at = node(&sim, WEST);
    let player = sim.context_mut().world.get_mut::<PlayerState>();
    player.node = at;
    player.travel_destination = -1;
    player.coins.fill(100_000_000);
    sim
}

/// Puts units of the first good the eastern city trades in the cart.
fn load(sim: &mut Simulation, units: i32) -> i32 {
    let city = node(sim, EAST_CITY) as usize;
    let markets = sim.world().get::<MarketStore>();
    let good = markets.cell_good[markets.market_cell_start[city] as usize];
    let world = &mut sim.context_mut().world;
    world
        .get_mut::<CargoTable>()
        .change(PLAYER_CART, good, units);
    good
}

fn quote_east(sim: &Simulation, guards: bool, insurance: bool) -> TripQuoteView {
    trip_quote(sim, node(sim, EAST), None, guards, insurance).expect("a way east")
}

fn travel(sim: &Simulation, to: &str, guards: bool, insurance: bool) -> Travel {
    Travel {
        destination: node(sim, to),
        way: None,
        guards,
        insurance,
    }
}

/// Applies a command that passes its checks.
fn send(sim: &mut Simulation, trip: &Travel) -> CommandResult {
    let result = trip.validate(sim.context());
    if result == CommandResult::Ok {
        trip.apply(sim.context_mut());
    }
    result
}

#[test]
fn player_pays_no_tariff_by_trail_and_pays_it_by_road() {
    let (mut trail, mut road) = (by_trail(), by_road());
    for sim in [&mut trail, &mut road] {
        load(sim, 20);
    }
    assert_eq!(quote_east(&trail, false, false).toll, 0);
    assert!(quote_east(&road, false, false).toll > 0);
}

#[test]
fn no_specialty_surcharge_by_trail() {
    let toll = |mut sim: Simulation| {
        let east = node(&sim, EAST);
        let specialties = sim.context().services.get::<NodeSpecialties>();
        let base = specialties.base_good[specialties.start[east as usize] as usize];
        let tolls = sim.context_mut().services.get_mut::<NodeTolls>();
        tolls.tariff.fill(0);
        tolls.specialty_surcharge.fill(Fx::ONE.raw());
        let cart = sim.context_mut().world.get_mut::<CargoTable>();
        cart.change(PLAYER_CART, base * fes_core::QualityGrade::COUNT as i32, 5);
        quote_east(&sim, false, false).toll
    };
    assert!(toll(by_road()) > 0);
    assert_eq!(toll(by_trail()), 0);
}

#[test]
fn player_without_a_licence_may_leave_by_trail_with_cargo() {
    let mut sim = by_trail();
    load(&mut sim, 5);
    let trip = travel(&sim, EAST, false, false);
    assert!(cargo_may_leave(sim.context(), route(&sim, WEST, EAST)));
    assert_eq!(trip.validate(sim.context()), CommandResult::Ok);
}

#[test]
fn player_without_a_licence_may_not_leave_by_road_with_cargo() {
    let mut sim = by_road();
    load(&mut sim, 5);
    let trip = travel(&sim, EAST, false, false);
    let refused = trip.validate(sim.context());
    assert_eq!(refused.reject().unwrap().code, RejectCode::NoLicence);
}

#[test]
fn a_trade_licence_is_needed_by_road_and_not_by_trail() {
    let asked = [by_road(), by_trail()].map(|sim| {
        let nodes = sim.context().services.get::<NodeTable>();
        trade_licenses_needed(nodes, routes(&sim), route(&sim, WEST, EAST))
            .next()
            .is_some()
    });
    assert_eq!(asked, [true, false]);
}

/// No map gives one pair both, so a road is laid beside the trail by hand. The player takes the
/// road, the first way in the table, and its toll and its licence count.
#[test]
fn a_trail_beside_a_road_does_not_open_the_road() {
    let mut sim = by_trail();
    let trail = route(&sim, WEST, EAST);
    let road = route(&sim, WEST_CITY, WEST);
    let (west, east) = (node(&sim, WEST), node(&sim, EAST));
    let table = sim.context_mut().services.get_mut::<RouteTable>();
    (table.from[road], table.to[road]) = (west, east);
    table.rebuild_out_lists(table.out_start.len());
    load(&mut sim, 20);
    assert_eq!(route(&sim, WEST, EAST), road);
    assert!(quote_east(&sim, false, false).toll > 0);
    let trip = travel(&sim, EAST, false, false);
    let refused = trip.validate(sim.context());
    assert_eq!(refused.reject().unwrap().code, RejectCode::NoLicence);
    let nodes = sim.context().services.get::<NodeTable>();
    let asked = [road, trail].map(|r| {
        trade_licenses_needed(nodes, routes(&sim), r)
            .next()
            .is_some()
    });
    assert_eq!(asked, [true, false]);
    assert_eq!(
        [road, trail].map(|r| cargo_may_leave(sim.context(), r)),
        [false, true]
    );
}

/// The preview and the command refuse it alike, with an empty cart too.
#[test]
fn an_empty_cart_gets_no_insurance_on_a_trail() {
    let sim = by_trail();
    let refused = travel(&sim, EAST, false, true).validate(sim.context());
    let refused = refused.reject().expect("a refusal").clone();
    assert_eq!(refused.text, "No insurance on a trail.");
    assert_eq!(
        trip_quote(&sim, node(&sim, EAST), None, false, true),
        Err(refused)
    );
    let plain = travel(&sim, EAST, false, false);
    assert_eq!(plain.validate(sim.context()), CommandResult::Ok);
    assert!(trip_quote(&sim, node(&sim, EAST), None, false, false).is_ok());
}

#[test]
fn insurance_on_a_trail_is_refused() {
    let mut sim = by_trail();
    load(&mut sim, 5);
    let before = sim.save();
    let insured = travel(&sim, EAST, true, true);
    let refused = send(&mut sim, &insured).reject().expect("a refusal");
    assert_eq!(refused.code, RejectCode::Other);
    assert_eq!(refused.text, "No insurance on a trail.");
    let quoted = trip_quote(&sim, node(&sim, EAST), None, true, true);
    assert_eq!(quoted, Err(refused.clone()));
    assert!(trip_quote(&sim, node(&sim, WEST_CITY), None, true, true).is_ok());
    assert_eq!(sim.save(), before);
    let guarded = travel(&sim, EAST, true, false);
    assert_eq!(send(&mut sim, &guarded), CommandResult::Ok);
    assert!(sim.world().get::<PlayerState>().is_travelling());
}

#[test]
fn trail_danger_is_the_highest() {
    let danger = |sim: Simulation| {
        let r = route(&sim, WEST, EAST);
        sim.context().services.get::<RouteHazards>().base_danger[r]
    };
    let sim = TrailMap::new(&[]).build();
    let [others @ .., last] = sim.context().services.database.config.terrain_danger;
    assert!(others.iter().all(|&other| last > other));
    let trail = danger(sim);
    for terrain in ["", "mountain"] {
        let row = format!("1,3,0,{terrain},");
        let other = danger(TrailMap::new(&[]).road(&row).build());
        assert!(trail > other, "{trail} against {other} by '{terrain}'");
    }
}

#[test]
fn a_trail_is_not_water() {
    let mut sim = by_trail();
    load(&mut sim, 5);
    let q = quote_east(&sim, false, false);
    assert_eq!(q.passage, 0);
    assert!(cargo_fits(sim.context(), route(&sim, WEST, EAST)));
    let docked = |sim: &Simulation| {
        let ship = sim.world().get::<fes_sim::agents::ship::PlayerShip>();
        ship.docked_at
    };
    let before = docked(&sim);
    let trip = travel(&sim, EAST, false, false);
    assert_eq!(send(&mut sim, &trip), CommandResult::Ok);
    assert_eq!(docked(&sim), before);
}

fn step_to_arrival(sim: &mut Simulation) {
    for _ in 0..6 {
        if !sim.world().get::<PlayerState>().is_travelling() {
            return;
        }
        sim.step().expect("step");
    }
    panic!("the player did not arrive");
}

#[test]
fn tariff_is_skipped_on_the_trail_leg_only() {
    let mut sim = by_trail();
    let hazards = sim.context_mut().services.get_mut::<RouteHazards>();
    hazards.base_danger.fill(0);
    load(&mut sim, 20);
    let coins = |sim: &Simulation| sim.world().get::<PlayerState>().coins[0];
    let start = coins(&sim);
    let q = quote_east(&sim, false, false);
    let trip = travel(&sim, EAST, false, false);
    assert_eq!(send(&mut sim, &trip), CommandResult::Ok);
    assert_eq!((q.toll, start - coins(&sim)), (0, q.fee));
    step_to_arrival(&mut sim);
    assert_eq!(sim.world().get::<PlayerState>().node, node(&sim, EAST));
    load(&mut sim, 20);
    let city = node(&sim, EAST_CITY);
    assert!(trip_quote(&sim, city, None, false, false).unwrap().toll > 0);
}

#[test]
fn a_trail_trip_survives_save_and_load() {
    let mut sim = at_west(TrailMap::new(&[]).steps(6));
    load(&mut sim, 5);
    let trip = travel(&sim, EAST, true, false);
    assert_eq!(send(&mut sim, &trip), CommandResult::Ok);
    sim.step().expect("step");
    assert!(sim.world().get::<PlayerState>().is_travelling());
    assert_saved_and_loaded(&sim);
    let services = &sim.context().services;
    let mut loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .expect("load");
    assert_eq!(routes(&loaded), routes(&sim));
    for world in [&mut sim, &mut loaded] {
        step_to_arrival(world);
    }
    let (kept, back) = (
        sim.world().get::<PlayerState>(),
        loaded.world().get::<PlayerState>(),
    );
    assert_eq!((kept.node, &kept.coins), (back.node, &back.coins));
    assert_eq!(kept.node, node(&sim, EAST));
    assert_eq!(sim.world_hash(), loaded.world_hash());
}

/// Groups on the road over a trail, seen from the place they still stand in.
fn on_trails(sim: &Simulation) -> usize {
    let agents = sim.world().get::<AgentTable>();
    let table = routes(sim);
    (0..agents.count())
        .filter(|&a| agents.destination[a] >= 0)
        .filter(|&a| {
            let (at, to) = (agents.node[a], agents.destination[a]);
            let route = table.trip(at, to, None);
            route.is_some_and(|r| table.is_trail(r))
        })
        .count()
}

#[test]
fn ten_weeks_with_trail_trade_keep_the_coins_and_the_metal_goods() {
    let mut sim = build_written_roads(&[]);
    let mut trips = 0;
    for week in 0..10 {
        sim.step().expect("step");
        assert_conserved(&sim, &format!("trail trade, week {week}"));
        assert_physical_balance(&sim, &format!("trail trade, week {week}"));
        trips += on_trails(&sim);
    }
    assert!(trips > 0, "no group took a trail");
    assert_saved_and_loaded(&sim);
}

/// The tolls posted this week for groups that set off on a trail, and how many of those had cargo.
fn tolls_by_trail(sim: &Simulation) -> (Vec<Record>, usize) {
    let services = &sim.context().services;
    let (nodes, banks) = (services.get::<NodeTable>(), services.get::<NodeBanks>());
    let (agents, table) = (sim.world().get::<AgentTable>(), routes(sim));
    let cargo = sim.world().get::<CargoTable>();
    let week = sim.turn() - 1;
    let (mut tolls, mut loads) = (Vec::new(), 0);
    for a in (0..agents.count()).filter(|&a| agents.destination[a] >= 0) {
        let to = agents.destination[a];
        let route = table.trip(agents.node[a], to, None);
        let Some(r) = route.filter(|&r| table.is_trail(r)) else {
            continue;
        };
        if agents.arrival_turn[a] - table.travel_turns[r] != week {
            continue;
        }
        loads += usize::from(!cargo.collect(merchant_holder(a as i32)).is_empty());
        let (payer, payee) = (Account::Merchant(a as i32), state_account(nodes, banks, to));
        let posted = sim.world().journal.records().iter().filter(|e| {
            (e.turn, e.payer, e.payee) == (week, payer, payee)
                && matches!(e.kind, TransferKind::RoadToll | TransferKind::ShipperToll)
        });
        tolls.extend(posted.copied());
    }
    (tolls, loads)
}

/// The statistics office closes and publishes a quarter with trail trade, and its map stands beside
/// its figures.
#[test]
fn a_quarter_with_trail_trade_is_published_and_saved() {
    let mut sim = build_written_roads(&[]);
    let (mut trips, mut loads) = (0, 0);
    for week in 0..WEEKS_PER_QUARTER + 2 {
        sim.step().expect("step");
        trips += on_trails(&sim);
        let (tolls, loaded) = tolls_by_trail(&sim);
        assert_eq!(tolls, [], "tolls by trail in week {week}");
        loads += loaded;
        assert_saved_and_loaded(&sim);
    }
    assert!(trips > 0 && loads > 0, "no group took a load on a trail");
    let quarter = Period::Quarter(1, 1);
    let ctx = sim.context();
    let shown = macro_release(ctx, Scope::World, quarter).expect("the world's figures");
    assert!(shown.lines.iter().any(|line| line.key == "road_toll"));
    assert!(map_tiles(ctx).is_some());
}

#[test]
fn a_trail_costs_what_its_road_twin_costs_without_the_toll() {
    let (mut trail, mut road) = (by_trail(), by_road());
    let mut rng = DetRandom::for_key(7, 0, 1, 2, 3);
    for _ in 0..40 {
        let goods = trail.context().services.database.goods.len() as i32;
        let (good, units) = (rng.next_int(goods), 1 + rng.next_int(30));
        let quotes = [&mut trail, &mut road].map(|sim| {
            let cart = sim.context_mut().world.get_mut::<CargoTable>();
            cart.change(PLAYER_CART, good, units);
            quote_east(sim, true, false)
        });
        let [t, r] = quotes;
        assert_eq!(t.toll, 0);
        assert_eq!((t.weeks, t.fee, t.guards), (r.weeks, r.fee, r.guards));
        assert_eq!((t.passage, r.passage), (0, 0));
    }
    let danger = |sim: &Simulation| {
        let r = route(sim, WEST, EAST);
        sim.context().services.get::<RouteHazards>().base_danger[r]
    };
    assert_eq!(danger(&trail), danger(&road));
}
