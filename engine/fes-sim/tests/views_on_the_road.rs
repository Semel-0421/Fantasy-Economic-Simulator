//! The views that asked before: gone from a town, the player is offered nothing of it.
use crate::common;
use crate::walk::{traveller, walked};

use common::land::{node, EAST, MIDDLE};
use fes_sim::commands::journey::PlannedJourney;
use fes_sim::commands::{Command, RejectCode};
use fes_sim::views;
use fes_sim::world::Criterion;
use fes_sim::Simulation;

fn planned(sim: &Simulation) -> PlannedJourney {
    PlannedJourney {
        destination: node(sim, EAST),
        way: Criterion::Time,
        order: Criterion::ALL,
        guards: false,
        insurance: false,
    }
}

/// What each view offers of the town the player stands in; all false for "nothing here".
fn offers(sim: &Simulation, good: i32) -> Vec<(&'static str, bool)> {
    let ctx = sim.context();
    let home = views::purse(ctx).node;
    let to = node(sim, MIDDLE);
    let quotes = views::known_quotes(sim);
    let banks = views::private_banks(ctx).banks;
    let hoards = views::credibility(ctx);
    let market = views::stock_markets(ctx);
    let journey = views::journey_quote(ctx, to, Criterion::ALL, false, false);
    vec![
        ("settlement", views::settlement(sim).is_ok()),
        ("trade_board", views::trade_board(sim, good, false).is_ok()),
        ("journey_quote", journey.is_ok()),
        ("hoard_counter", hoards.hoard_counter.is_some()),
        ("loan_room", banks.iter().any(|b| b.loan_refused.is_empty())),
        ("tradable", market.iter().any(|m| m.tradable != 0)),
        ("exchange", !views::exchange(ctx).is_empty()),
        (
            "known_quotes",
            quotes.iter().any(|q| q.node == home && q.weeks_ago == 0),
        ),
    ]
}

#[test]
fn a_town_offers_only_to_the_player_who_stands_in_it() {
    let good = traveller(&[]).traded_good(false);
    let mut trip = traveller(&[]);
    for (view, offered) in offers(&trip.sim, good) {
        assert!(offered, "{view} in the town");
    }
    let order = planned(&trip.sim);
    order.apply(trip.sim.context_mut());
    let mut walk = traveller(&[]);
    let next = walk.row(1, [2]);
    walk.go(&next);
    for (away, sim) in [("trip", &trip.sim), ("tile", &walk.sim)] {
        for (view, offered) in offers(sim, good) {
            assert!(!offered, "{view} on a {away}");
        }
        let ctx = sim.context();
        let quote = views::trip_quote(sim, node(sim, MIDDLE), None, false, false);
        assert_eq!(quote.unwrap_err().code, RejectCode::Travelling);
        assert_eq!(views::venture_exchange(ctx), []);
        assert_eq!(
            views::settlement(sim).unwrap_err().code,
            RejectCode::RemoteNode
        );
        assert!(views::player_place(ctx).unwrap().on_the_road);
    }
    // A walk goes on from the tile; a trip does not.
    let reach = |sim: &Simulation| views::tiles_in_reach(sim.context(), &walked(&[], false), false);
    assert_eq!(reach(&trip.sim).unwrap_err().code, RejectCode::Travelling);
    assert!(!reach(&walk.sim).unwrap().is_empty());
}
