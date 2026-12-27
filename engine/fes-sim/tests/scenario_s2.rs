//! Scenario 2 "Shares and Bonds" (spec 5.4) played on the full-scale world: the golden path (buy
//! the workshop before its orders, sell on the rumour, buy the nation's bonds), the passive path,
//! the holder who stays through the losses, and the dividend and coupon presentations.
#![cfg(feature = "scenario")]
use crate::scenario_play;

use fes_sim::agents::asset_prices::{share_price, Refs};
use fes_sim::agents::facilities::FacilityTable;
use fes_sim::agents::share_capital::{outside_cap, outstanding, ShareIssuer};
use fes_sim::commands::securities::{BuyShare, SellShare};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::{SimEventRecord as E, Simulation};
use scenario_play::*;

fn s2() -> Simulation {
    start(def("s2_shares_and_bonds"))
}

/// Presses Next week until week `w` has ended.
fn until(sim: &mut Simulation, w: i32, all: &mut Vec<E>) {
    while statement(sim).weeks < w {
        all.extend(week(sim));
    }
}

fn buy_workshop(sim: &mut Simulation, count: i32) {
    let facility = workshop(sim);
    order(sim, Box::new(BuyShare { facility, count }));
}

/// The presentation payment of a scripted event: its `coins`.
fn paid(events: &[E], id: &str) -> i64 {
    dialogs(events)
        .into_iter()
        .find(|d| d.0 == id)
        .map_or(0, |d| d.1)
}

/// The texts talk of a level-1 tool workshop in k0n0r1c3 and, as the first week ends, of about 140
/// gold a share.
#[test]
fn workshop_row_is_the_toolsmith_in_its_town() {
    let mut sim = s2();
    let company = workshop(&sim);
    let row = company as usize;
    let table = sim.world().get::<FacilityTable>();
    let def = &sim.context().services.database.facilities[table.def_index[row] as usize];
    assert_eq!(def.key, "toolsmith");
    assert_eq!(table.node[row], node(&sim, "k0n0r1c3"));
    let config = &sim.context().services.database.config;
    assert_eq!(table.level[row], 1);
    assert_eq!(
        outstanding(sim.world(), config, ShareIssuer::Facility(company)),
        100
    );
    assert_eq!(outside_cap(sim.world(), config, row), 49);
    week(&mut sim);
    let ctx = sim.context();
    let r = Refs {
        db: &ctx.services.database,
        nodes: ctx.services.get::<NodeTable>(),
        banks: ctx.services.get::<NodeBanks>(),
    };
    let price = share_price(sim.world(), r, row);
    assert!((12_600..=15_400).contains(&price), "price {price}");
}

/// The workshop's group cannot pay for all of them when the rumour comes: the nation's households
/// buy on, and what the preview names is sold (DEC-129).
#[test]
#[ignore = "long gate: plays eight weeks on the full-scale world"]
fn the_shares_can_be_sold_on_the_rumour() {
    let mut sim = s2();
    let mut events = Vec::new();
    buy_workshop(&mut sim, GOLDEN_SHARES);
    until(&mut sim, 7, &mut events);
    assert!(dialogs(&events).iter().any(|d| d.0 == "rumour"));
    let sale = SellShare {
        facility: workshop(&sim),
        count: GOLDEN_SHARES,
    };
    let preview = sim.preview_queued(&sale);
    assert_eq!(preview.error, None);
    sim.queue(Box::new(sale));
    let sold = week(&mut sim);
    let told = sold.iter().filter_map(|event| match event {
        E::SharesSold(sold) => Some(*sold),
        _ => None,
    });
    assert_eq!(told.collect::<Vec<_>>(), preview.share_sales);
    let [sale] = preview.share_sales[..] else {
        panic!("one sale: {:?}", preview.share_sales);
    };
    println!("s2 sale on the rumour: {sale:?}");
    assert!(sale.to_group + sale.to_households > 0);
    events.extend(sold);
    let objective = |event: &&E| matches!(event, E::ObjectiveDone { .. });
    assert_eq!(events.iter().filter(objective).count(), 2);
}

#[test]
#[ignore = "long gate: plays the scenario on the full-scale world"]
fn golden_path_profits_from_the_orders_the_dividend_and_the_coupon() {
    let mut sim = start_fresh(def("s2_shares_and_bonds"));
    assert_eq!(coins(&sim), 1_000_000);
    let Investments {
        events: ev,
        face,
        rumour_end,
    } = golden_s2(&mut sim, None);
    assert!(dialogs(&ev[..rumour_end]).iter().any(|d| d.0 == "rumour"));
    assert!(face >= 1_000_000, "face {face}");
    let s = statement(&sim);
    assert_honest(&s);
    assert_eq!(
        paid(&ev, "dividend"),
        i64::from(GOLDEN_SHARES) * 1_000,
        "dividend presentation"
    );
    // 8% of the face still held in week 17 (the weekly payments repay a little principal).
    let coupon = paid(&ev, "coupon");
    assert!(
        coupon > face * 79 / 1000 && coupon <= face * 8 / 100,
        "coupon {coupon}"
    );
    assert_eq!(s.weeks, 22);
    assert!(
        s.net_profit >= 130_000,
        "golden must clear 1.3x target: {s:?}"
    );
    assert_eq!(ended(&ev), Some((s.net_profit, 2)));
    println!("s2 golden: {s:?}");
}

#[test]
fn scheduled_decisions_are_never_more_than_three_weeks_apart() {
    use fes_sim::scenario::Trigger;
    let def = def("s2_shares_and_bonds");
    let mut weeks = vec![0, def.weeks];
    for event in &def.events {
        let week = match event.trigger {
            Trigger::Week(w) => w,
            _ => event.fallback_week.expect("every event needs a deadline"),
        };
        weeks.push(week);
    }
    weeks.sort();
    for pair in weeks.windows(2) {
        assert!(pair[1] - pair[0] <= 3, "quiet gap: {pair:?}");
    }
}

#[test]
#[ignore = "long gate: plays the scenario on the full-scale world"]
fn holding_through_the_losses_gives_back_the_gain() {
    let mut sim = s2();
    let mut ev = Vec::new();
    buy_workshop(&mut sim, 49);
    until(&mut sim, 7, &mut ev);
    let before = statement(&sim).net_profit;
    until(&mut sim, 8, &mut ev);
    let after = statement(&sim).net_profit;
    assert!(after < before - 200_000, "losses: {before} -> {after}");
    assert_honest(&statement(&sim));
}

#[test]
#[ignore = "long gate: plays the scenario on the full-scale world"]
fn ignoring_everything_ends_with_an_honest_statement() {
    let mut sim = s2();
    let ev = finish(&mut sim);
    let s = statement(&sim);
    assert_honest(&s);
    assert_eq!(
        (s.weeks, s.net_profit, s.revenue, s.holdings),
        (22, 0, 0, 0)
    );
    assert_eq!(ended(&ev), Some((0, 0)));
    assert_eq!(paid(&ev, "dividend"), 0, "no shares, no dividend");
    assert_eq!(paid(&ev, "coupon"), 0, "no bonds, no coupon");
    for id in ["review_bonds", "coupon_choice"] {
        assert!(dialogs(&ev).iter().any(|d| d.0 == id), "missing {id}");
    }
}
