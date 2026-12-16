//! Scenario 1 "First Venture" (spec 5.3) played on the full-scale world: the golden path to three
//! times the starting coins, the passive path, the protected opening, and the scripted raid met
//! with guards, with insurance only and with nothing.
#![cfg(feature = "scenario")]
mod scenario_play;

use fes_sim::commands::travel::{LOSS_CARGO, LOSS_NONE};
use fes_sim::stats::{Account, TransferKind};
use fes_sim::{SimEventRecord as E, Simulation};
use scenario_play::*;

const VILLAGE: &str = "k0n0r0c1v2";
const TOWN: &str = "k0n0r0c1";
const REGION: &str = "k0n0r0";
/// The contract's destination: a town two weeks past the region.
const DEST: &str = "k0n0r0c0";
const ORDER: i32 = 6;
/// A forty-unit load is fully covered by the opening fief and limits the town entry toll.
const PRODUCE: i32 = 40;

fn s1() -> Simulation {
    start(def("s1_first_venture"))
}

/// Produce bought in the village and sold in the town, the order accepted there and its hand tools
/// bought in the town. Returns the events so far.
fn to_the_contract(sim: &mut Simulation) -> Vec<E> {
    let produce = good(sim, "produce");
    let tools = good(sim, "hand_tools");
    let mut ev = Vec::new();
    buy(sim, produce, PRODUCE);
    go(sim, TOWN, false, false);
    ev.extend(week(sim));
    arrive(sim, &mut ev);
    assert_eq!(held(sim, produce), PRODUCE);
    assert!(
        dialogs(&ev).iter().any(|d| d.0 == "offer"),
        "offer at the town"
    );
    sim.accept_contract("order").expect("accept");
    until_traders_pay(sim, produce, &mut ev);
    sell(sim, produce, PRODUCE);
    buy(sim, tools, ORDER);
    go(sim, REGION, false, false);
    ev.extend(week(sim));
    arrive(sim, &mut ev);
    assert_eq!(
        held(sim, produce),
        0,
        "the town accepted the full first load"
    );
    assert_eq!(held(sim, tools), ORDER);
    ev
}

/// The trip that meets the raid; returns its encounter.
fn raided_trip(sim: &mut Simulation, guards: bool, insurance: bool) -> (Vec<E>, E) {
    let mut ev = Vec::new();
    go(sim, DEST, guards, insurance);
    ev.extend(week(sim));
    arrive(sim, &mut ev);
    let encounter = ev
        .iter()
        .find(|e| matches!(e, E::TripEncounter(_)))
        .cloned()
        .expect("the scripted raid");
    (ev, encounter)
}

#[test]
fn golden_path_reaches_three_times_the_starting_coins() {
    let mut sim = s1();
    assert_eq!(coins(&sim), 500);
    assert_eq!(player(&sim).node, node(&sim, VILLAGE));
    let buyer = Account::Group(0);
    let hold = sim
        .world()
        .journal_archive
        .read_period(25)
        .expect("opening quarter archive")
        .expect("opening quarter exists");
    let is_buyer_leg =
        |entry: &fes_sim::stats::Record| entry.payer == buyer && entry.payee == buyer;
    assert!(hold.journal.records().iter().any(|entry| {
        is_buyer_leg(entry)
            && entry.turn == 20
            && entry.kind == TransferKind::Deposit
            && entry.amount == 160
    }));
    let opening_turn = sim.turn();
    let mut ev = to_the_contract(&mut sim);
    let initial_payment: i64 = ev
        .iter()
        .filter_map(|event| match event {
            E::GoodsTraded(trade) if trade.turn == opening_turn && trade.bought => {
                Some(i64::from(trade.filled) * i64::from(trade.price))
            }
            _ => None,
        })
        .sum();
    let records = sim.world().journal.records();
    let last_purchase = records
        .iter()
        .rposition(|entry| {
            entry.payer == Account::Player(0)
                && entry.turn == opening_turn
                && entry.kind == TransferKind::Purchase
        })
        .expect("purchase cash posted");
    let returned: i64 = records[last_purchase + 1..]
        .iter()
        .filter(|entry| {
            is_buyer_leg(entry)
                && entry.turn == opening_turn
                && entry.kind == TransferKind::Withdraw
        })
        .map(|entry| entry.amount)
        .sum();
    assert!(initial_payment > 0);
    assert_eq!(initial_payment + returned, 160);
    let (trip, encounter) = raided_trip(&mut sim, true, true);
    ev.extend(trip);
    let E::TripEncounter(x) = encounter else {
        unreachable!()
    };
    assert_eq!(
        (x.loss, x.loss_value),
        (LOSS_NONE, 0),
        "guards beat the raid off"
    );
    ev.extend(week(&mut sim));
    assert!(sim.scenario_contracts()[0].delivered);
    assert!(
        ev.iter().any(|e| matches!(e,
            E::ScenarioDialog { event, text, .. }
            if event == "delivered" && text == "Delivery complete. Promised 1600 coins; you received 1600 coins."
        )),
        "delivery dialog must fill both promise and actual payment"
    );
    assert!(
        ev.iter().any(|e| matches!(e,
            E::ScenarioDialog { event, coins: 1600, .. } if event == "order"
        )),
        "the separate delivery payment keeps the actual amount"
    );
    let weeks_to_goal = statement(&sim).weeks;
    assert!(coins(&sim) >= 3 * 500, "coins {}", coins(&sim));
    ev.extend(finish(&mut sim));
    let s = statement(&sim);
    assert_honest(&s);
    assert_eq!(s.weeks, 20);
    assert!(s.net_profit >= 1300, "golden must clear 1.3x target: {s:?}");
    assert_eq!(ended(&ev), Some((s.net_profit, 3)));
    assert!(s.costs.protection > 0 && s.costs.losses == 0, "{s:?}");
    println!("s1 golden: goal reached in week {weeks_to_goal}, {s:?}");
}

#[test]
fn ignoring_everything_ends_with_an_honest_statement() {
    let mut sim = s1();
    let ev = finish(&mut sim);
    let s = statement(&sim);
    assert_honest(&s);
    assert_eq!((s.weeks, s.net_profit, s.revenue), (20, 0, 0));
    assert_eq!(ended(&ev), Some((0, 0)));
    let fired: Vec<String> = dialogs(&ev).into_iter().map(|d| d.0).collect();
    assert_eq!(
        fired,
        ["offer", "warning"],
        "fallback weeks still show the offer and warning"
    );
    let c = &sim.scenario_contracts()[0];
    assert!(!c.accepted && !c.delivered);
    assert!(sim.step().is_err(), "no week after the end");
}

#[test]
fn the_first_sale_pays_one_and_a_half_times_and_only_the_first_sale_is_guaranteed() {
    use fes_sim::commands::trade::SellGoods;

    let mut sim = s1();
    let produce = good(&sim, "produce");
    buy(&mut sim, produce, 10);
    sell(&mut sim, produce, 5);
    // Existing inventory in this village already satisfies its households' demand.
    let rest = SellGoods {
        good: produce,
        quantity: 5,
    };
    assert!(sim.preview_queued(&rest).error.is_some());
    let ev = week(&mut sim);
    let trades: Vec<_> = ev
        .iter()
        .filter_map(|e| match e {
            E::GoodsTraded(t) => Some((t.bought, t.filled, t.price)),
            _ => None,
        })
        .collect();
    let [(true, 10, paid), (false, 5, received)] = trades[..] else {
        panic!("expected a purchase and the protected sale: {trades:?}");
    };
    assert_eq!(received, paid * 3 / 2);
    assert_eq!(held(&sim, produce), 5);
}

#[test]
fn unprotected_the_raid_takes_half_the_cargo() {
    let mut sim = s1();
    let tools = good(&sim, "hand_tools");
    to_the_contract(&mut sim);
    let (_, encounter) = raided_trip(&mut sim, false, false);
    let E::TripEncounter(x) = encounter else {
        unreachable!()
    };
    assert_eq!(x.loss, LOSS_CARGO);
    assert!(x.loss_value > 0 && x.refund == 0, "{x:?}");
    assert_eq!(held(&sim, tools), ORDER / 2);
    week(&mut sim);
    assert!(
        !sim.scenario_contracts()[0].delivered,
        "half the crates are not the order"
    );
    assert_honest(&statement(&sim));
    assert_eq!(statement(&sim).costs.losses, x.loss_value);
}

#[test]
fn insured_the_raid_is_refunded_eighty_percent() {
    let mut sim = s1();
    to_the_contract(&mut sim);
    let (_, encounter) = raided_trip(&mut sim, false, true);
    let E::TripEncounter(x) = encounter else {
        unreachable!()
    };
    assert_eq!(x.loss, LOSS_CARGO);
    // The refund is 80% of the loss, rounded to the nearest coin (a loss of 282 refunds 226, not 225).
    assert_eq!(x.refund, (x.loss_value * 8 + 5) / 10, "{x:?}");
    let s = statement(&sim);
    assert_honest(&s);
    assert_eq!(s.costs.losses, x.loss_value - x.refund);
}

#[test]
fn a_player_who_learns_of_the_order_at_the_town_still_delivers_in_time() {
    // Only produce is bought at the start; the order is offered in the town, and the player waits a
    // week there before buying the tools and carrying them on.
    let mut sim = s1();
    let produce = good(&sim, "produce");
    let tools = good(&sim, "hand_tools");
    let mut ev = Vec::new();
    buy(&mut sim, produce, PRODUCE);
    go(&mut sim, TOWN, false, false);
    ev.extend(week(&mut sim));
    arrive(&mut sim, &mut ev);
    assert!(
        dialogs(&ev).iter().any(|d| d.0 == "offer"),
        "offer at the town"
    );
    sim.accept_contract("order").expect("accept");
    until_traders_pay(&mut sim, produce, &mut ev);
    sell(&mut sim, produce, PRODUCE);
    ev.extend(week(&mut sim));
    buy(&mut sim, tools, ORDER);
    go(&mut sim, REGION, false, false);
    ev.extend(week(&mut sim));
    arrive(&mut sim, &mut ev);
    go(&mut sim, DEST, true, true);
    ev.extend(week(&mut sim));
    arrive(&mut sim, &mut ev);
    ev.extend(week(&mut sim));
    let arrived = statement(&sim).weeks;
    assert!(
        sim.scenario_contracts()[0].delivered,
        "delivered by week {arrived}"
    );
    assert!(arrived <= 16, "delivered in week {arrived}");
    ev.extend(finish(&mut sim));
    let s = statement(&sim);
    assert_honest(&s);
    println!("s1 late path: delivered by week {arrived}, {s:?}");
}

#[test]
fn capped_purchase_returns_unused_opening_hold_and_conserves_coins() {
    use fes_sim::agents::seeding::continent_money;
    use fes_sim::client::orders::{Funding, Order};
    use fes_sim::commands::CommandSystem;
    use fes_sim::world::NodeTable;
    use fes_sim::{PlayerCommand, System};

    let mut sim = s1();
    let total =
        |s: &Simulation| continent_money(s.world(), s.context().services.get::<NodeTable>(), 0);
    let before = total(&sim);
    let cash = coins(&sim);
    let buyer = Account::Group(0);
    // The first group entry is spendable cash. Later entries include reserved funds.
    let held = |s: &Simulation| {
        Account::balances(s.world())
            .find(|&(a, _)| a == buyer)
            .map(|(_, v)| v)
    };
    let balance = held(&sim).unwrap();
    let start = sim.world().journal.records().len();
    let order = Order {
        session: 7,
        actor: 1,
        turn: sim.turn(),
        revision: sim.context().commands.len(),
        site: player(&sim).node,
        command: PlayerCommand::BuyGoods {
            good: good(&sim, "produce"),
            quantity: 1,
            pay_from_deposit: false,
        },
        reference: 1,
        funding: Some(Funding {
            currency: 0,
            allow_deposit: false,
            max_debit: 159,
        }),
    };
    let quote = order.preview(&mut sim, 7, 1).unwrap();
    assert_eq!(quote.position.error, None);
    assert_eq!(total(&sim), before);
    order.submit(&mut sim, 7, 1).unwrap();
    CommandSystem.execute(sim.context_mut()).unwrap();
    assert_eq!(sim.context().commands.outcomes(), [quote.projected]);
    let paid = cash - coins(&sim);
    assert!((1..=159).contains(&paid));
    let refund = 160 - paid;
    let records = &sim.world().journal.records()[start..];
    let purchase = records
        .iter()
        .rposition(|r| r.kind == TransferKind::Purchase)
        .unwrap();
    let returned: i64 = records[purchase + 1..]
        .iter()
        .filter(|r| r.payer == buyer && r.payee == buyer && r.kind == TransferKind::Withdraw)
        .map(|r| r.amount)
        .sum();
    assert_eq!(returned, refund);
    assert_eq!(held(&sim), Some(balance + refund));
    assert_eq!(total(&sim), before);
}
