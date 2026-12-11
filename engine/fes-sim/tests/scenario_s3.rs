//! Scenario 3 "Licences and Trade Abroad" (spec 5.5) played on the full-scale world: the golden
//! path (trade licence, insured and guarded trip, the foreign licence and profitable sales), the
//! passive path, and the refusals without either licence.
#![cfg(feature = "scenario")]
mod scenario_play;

use fes_sim::commands::licenses::{BuyLicense, BuyTradeLicense};
use fes_sim::commands::trade::SellGoods;
use fes_sim::commands::travel::Travel;
use fes_sim::commands::CommandResult;
use fes_sim::{SimEventRecord as E, Simulation};
use scenario_play::*;

/// The way abroad and, reversed, back.
const ROUTE: [&str; 5] = ["k0n0r0", "k0n0", "k0", "k0n1", "k0n1r0"];
const MARKET: &str = "k0n1r0c1";
const CARGO: i32 = 12;
const INTERNATIONAL: i32 = -1;

fn s3() -> Simulation {
    start(def("s3_licences_abroad"))
}

fn hop(sim: &mut Simulation, to: &str, protected: bool, ev: &mut Vec<E>) {
    go(sim, to, protected, protected);
    ev.extend(week(sim));
    arrive(sim, ev);
}

/// Trade licence and CARGO jewellery bought at home, then the trip to k0n1.
fn abroad(sim: &mut Simulation, protected: bool, ev: &mut Vec<E>) -> i32 {
    let g = good(sim, "solith_jewellery");
    order(
        sim,
        Box::new(BuyTradeLicense {
            kind: INTERNATIONAL,
        }),
    );
    buy(sim, g, CARGO);
    for to in ROUTE.into_iter().chain([MARKET]) {
        hop(sim, to, protected, ev);
    }
    g
}

fn refused(r: CommandResult) -> String {
    match r {
        CommandResult::Error(e) => e,
        CommandResult::Ok => "accepted".into(),
    }
}

#[test]
fn golden_path_sells_abroad_under_licence() {
    let mut sim = s3();
    assert_eq!(coins(&sim), 30_000);
    let mut ev = Vec::new();
    let g = abroad(&mut sim, true, &mut ev);
    assert_eq!(held(&sim, g), CARGO, "guards beat the raid off");
    order(&mut sim, Box::new(BuyLicense { good: g }));
    while held(&sim, g) > 0 && !sim.scenario_ended() {
        let left = held(&sim, g);
        let sale = SellGoods {
            good: g,
            quantity: left,
        };
        if sim.preview_queued(&sale).error.is_none() {
            sim.queue(Box::new(sale));
        }
        ev.extend(week(&mut sim));
    }
    let units_sold: i32 = ev
        .iter()
        .filter_map(|e| match e {
            E::GoodsTraded(t) if !t.bought && t.good == g => Some(t.filled),
            _ => None,
        })
        .sum();
    assert_eq!(
        units_sold,
        CARGO,
        "licensed cargo sold before the deadline: {:?}",
        statement(&sim)
    );
    let sold_week = statement(&sim).weeks;
    ev.extend(finish(&mut sim));
    let s = statement(&sim);
    assert_honest(&s);
    assert!(s.net_profit >= 3900, "golden must clear 1.3x target: {s:?}");
    assert!(s.costs.other >= 300 + 100, "licences are costs: {s:?}");
    assert_eq!(ended(&ev), Some((s.net_profit, 2)));
    println!("s3 golden: sold out in week {sold_week}, {s:?}");
}

#[test]
fn without_the_trade_licence_cargo_may_not_leave_the_nation() {
    let mut sim = s3();
    let g = good(&sim, "solith_jewellery");
    buy(&mut sim, g, CARGO);
    let mut ev = Vec::new();
    for to in &ROUTE[..2] {
        let leave = Travel {
            destination: node(&sim, to),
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
        guards: false,
        insurance: false,
    };
    assert_eq!(
        refused(sim.preview(&out)),
        "Carrying cargo out of this nation needs its trade license."
    );
}

#[test]
fn without_the_foreign_licence_the_sale_is_refused() {
    let mut sim = s3();
    let mut ev = Vec::new();
    let g = abroad(&mut sim, true, &mut ev);
    let sale = SellGoods {
        good: g,
        quantity: 10,
    };
    assert_eq!(
        refused(sim.preview(&sale)),
        "Selling this good here needs this nation's license."
    );
}

#[test]
fn ignoring_everything_ends_with_an_honest_statement() {
    let mut sim = s3();
    let ev = finish(&mut sim);
    let s = statement(&sim);
    assert_honest(&s);
    assert_eq!((s.weeks, s.net_profit, s.revenue), (30, 0, 0));
    assert_eq!(ended(&ev), Some((0, 0)));
    assert!(!dialogs(&ev).iter().any(|d| d.0 == "abroad"));
}
