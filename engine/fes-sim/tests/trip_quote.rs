//! The trip quote view (V44 Plan A Task 8): the costs `Travel` pays, read-only.
use crate::common;

use common::build_sample;
use fes_sim::agents::cargo::{CargoTable, PLAYER_CART};
use fes_sim::agents::player::PlayerState;
use fes_sim::commands::travel::{trade_licenses_needed, Travel};
use fes_sim::views::{trip_quote, TripQuoteView};
use fes_sim::world::{NodeTable, RouteTable};
use fes_sim::{Command, CommandResult, RejectCode, Simulation};

fn routes(sim: &Simulation) -> &RouteTable {
    sim.context().services.get::<RouteTable>()
}

fn nodes(sim: &Simulation) -> &NodeTable {
    sim.context().services.get::<NodeTable>()
}

/// The first route (by index) that matches `pick`.
fn route_where(sim: &Simulation, pick: impl Fn(&Simulation, usize) -> bool) -> usize {
    (0..routes(sim).count())
        .find(|&r| pick(sim, r))
        .expect("a matching route")
}

fn place(sim: &mut Simulation, node: i32) {
    let p = sim.context_mut().world.get_mut::<PlayerState>();
    p.node = node;
    p.travel_destination = -1;
    p.coins.iter_mut().for_each(|c| *c = 1_000_000);
}

fn ends(sim: &Simulation, r: usize) -> (i32, i32) {
    (routes(sim).from[r], routes(sim).to[r])
}

#[test]
fn a_place_with_no_direct_route_is_refused() {
    let mut sim = build_sample(&[]);
    let a = routes(&sim).from[0];
    // The sample world has no one-way edge, so take another route end with no route from `a`.
    let r = route_where(&sim, |s, r| {
        let b = routes(s).to[r];
        b != a && routes(s).trip(a, b, None).is_none()
    });
    let b = routes(&sim).to[r];
    place(&mut sim, a);
    let refused = trip_quote(&sim, b, None, false, false).expect_err("no direct route");
    assert_eq!(refused.code, RejectCode::Other);
}

fn coins(sim: &Simulation) -> Vec<i64> {
    sim.world().get::<PlayerState>().coins.clone()
}

#[test]
fn quote_matches_departure_postings() {
    let base = build_sample(&[]);
    let r = route_where(&base, |s, r| {
        !routes(s).is_trail(r)
            && trade_licenses_needed(nodes(s), routes(s), r)
                .next()
                .is_none()
    });
    let (a, b) = ends(&base, r);
    for (units, guards, insurance) in [(0, false, false), (1, true, false), (3, true, true)] {
        let mut sim = build_sample(&[]);
        place(&mut sim, a);
        sim.context_mut()
            .world
            .get_mut::<CargoTable>()
            .change(PLAYER_CART, 0, units);
        let q = trip_quote(&sim, b, None, guards, insurance).unwrap();
        let before = coins(&sim);
        let travel = Travel {
            destination: b,
            way: None,
            guards,
            insurance,
        };
        assert_eq!(travel.validate(sim.context()), CommandResult::Ok);
        travel.apply(sim.context_mut());
        let after = coins(&sim);
        let mut paid = vec![0i64; before.len()];
        paid[q.fee_currency as usize] += q.fee + q.passage + q.guards + q.insurance;
        paid[q.toll_currency as usize] += q.toll;
        let spent: Vec<i64> = before.iter().zip(&after).map(|(x, y)| x - y).collect();
        assert_eq!(spent, paid, "load {units}");
    }
}

#[test]
fn base_and_adjusted_weeks() {
    let mut sim = build_sample(&[]);
    let (a, b) = ends(&sim, 0);
    place(&mut sim, a);
    let q = trip_quote(&sim, b, None, false, false).unwrap();
    let r = routes(&sim).trip(a, b, None).unwrap();
    assert_eq!(
        q.base_weeks,
        sim.context().services.map.routes[r].travel_turns
    );
    assert_eq!(q.weeks, routes(&sim).travel_turns[r]);
}

#[test]
fn two_currencies_reported_apart() {
    let mut sim = build_sample(&[]);
    let r = route_where(&sim, |s, r| {
        let (a, b) = ends(s, r);
        nodes(s).continent[a as usize] != nodes(s).continent[b as usize]
    });
    let (a, b) = ends(&sim, r);
    place(&mut sim, a);
    let q = trip_quote(&sim, b, None, false, false).unwrap();
    assert_eq!(q.fee_currency, nodes(&sim).continent[a as usize]);
    assert_eq!(q.toll_currency, nodes(&sim).continent[b as usize]);
    assert_ne!(q.fee_currency, q.toll_currency);
}

#[test]
fn unaffordable_is_flagged() {
    let mut sim = build_sample(&[]);
    let (a, b) = ends(&sim, 0);
    place(&mut sim, a);
    assert!(trip_quote(&sim, b, None, true, false).unwrap().affordable);
    let p = sim.context_mut().world.get_mut::<PlayerState>();
    p.coins.iter_mut().for_each(|c| *c = 0);
    let q = trip_quote(&sim, b, None, true, false).unwrap();
    assert!(q.fee + q.guards > 0);
    assert!(!q.affordable);
}

#[test]
fn quote_is_read_only() {
    let mut sim = build_sample(&[]);
    let (a, b) = ends(&sim, 0);
    place(&mut sim, a);
    let before = sim.save();
    trip_quote(&sim, b, None, true, true).unwrap();
    assert_eq!(sim.save(), before);
}

#[test]
fn view_has_no_private_fields() {
    let mut sim = build_sample(&[]);
    let (a, b) = ends(&sim, 0);
    place(&mut sim, a);
    // Exhaustive: a new field (cargo value, encounter chance, a price) fails to compile here.
    let TripQuoteView {
        to,
        base_weeks: _,
        weeks: _,
        fee: _,
        passage: _,
        guards: _,
        insurance: _,
        insurer: _,
        fee_currency: _,
        toll: _,
        toll_currency: _,
        makers: _,
        affordable: _,
    } = trip_quote(&sim, b, None, false, false).unwrap();
    assert_eq!(to, b);
}
