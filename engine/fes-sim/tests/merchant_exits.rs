//! Merchant exits in a running world: the shipped free data over two openings.
use crate::common::{build, continent_count, continent_money, free_config};
use fes_sim::economy::CurrencyState;
use fes_sim::stats::merchant_exits::{
    exit_snapshot, members_without_account, Bearer, MerchantExitStats, PayRank,
};
use fes_sim::Simulation;

const WEEKS: i32 = 27;

fn world() -> Simulation {
    build(&free_config(&[]), 1)
}

fn run(sim: &mut Simulation, weeks: i32) {
    for _ in 0..weeks {
        sim.advance_week().unwrap();
    }
}

fn reload(sim: &Simulation) -> Simulation {
    let services = &sim.context().services;
    let (database, map) = (&services.database, &services.map);
    Simulation::load((**database).clone(), (**map).clone(), &sim.save()).expect("load")
}

#[test]
fn every_member_of_a_running_world_has_an_account() {
    let mut sim = world();
    let mut stakes = 0;
    for week in 0..=WEEKS {
        let missing = members_without_account(sim.world());
        assert!(missing.is_empty(), "week {week}: {missing:?}");
        stakes = stakes.max(exit_snapshot(sim.world()).stakes);
        run(&mut sim, 1);
    }
    assert!(stakes > 0, "no partner in the world");
}

#[test]
fn a_run_split_by_a_save_equals_a_straight_run() {
    let mut straight = world();
    let mut split = world();
    for week in 1..=WEEKS {
        run(&mut straight, 1);
        run(&mut split, 1);
        if [5, 13, 20].contains(&week) {
            split = reload(&split);
        }
    }
    assert_eq!(split.world_hash(), straight.world_hash());
}

#[test]
fn coins_are_conserved_over_two_openings() {
    let mut sim = world();
    // Coins of a currency less its minted supply: play mints both or neither.
    let gap = |sim: &Simulation| -> Vec<i64> {
        let supply = &sim.world().get::<CurrencyState>().coin_supply;
        let gap = |at| continent_money(sim, at) - supply[at];
        (0..continent_count(sim)).map(gap).collect()
    };
    let start = gap(&sim);
    for week in 1..=WEEKS {
        run(&mut sim, 1);
        assert_eq!(gap(&sim), start, "week {week}");
    }
}

#[test]
fn counters_survive_a_load() {
    let mut sim = world();
    run(&mut sim, 14);
    let stats = sim.context_mut().world.get_mut::<MerchantExitStats>();
    stats.bankruptcies = [1, 2, 3];
    stats.dismissals = [4, 5, 6, 7, 8, 9];
    stats
        .written_off
        .insert((PayRank::Tax, Bearer::Treasury), 10);
    stats
        .written_off
        .insert((PayRank::Capital, Bearer::Partner), 11);
    (stats.recovered, stats.dormant_weeks, stats.calls) = (12, 13, 14);
    (stats.distributions, stats.working_shares) = (15, [16, 17]);
    let stats = stats.clone();
    assert_eq!(*reload(&sim).world().get::<MerchantExitStats>(), stats);
}
