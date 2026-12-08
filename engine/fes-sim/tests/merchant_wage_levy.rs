//! Merchant plan Task 3: with `labor.merchant_wage_permille` at 0 merchants pay no wage levy,
//! and the levy loop does not run.
mod common;

use common::build_sample;
use fes_sim::agents::MerchantTripStats;
use fes_sim::Simulation;

fn levied(lines: &[&str], turns: usize) -> i64 {
    let mut sim: Simulation = build_sample(lines);
    for _ in 0..turns {
        sim.step().expect("step");
    }
    sim.context()
        .services
        .get::<MerchantTripStats>()
        .spent_wages
}

#[test]
fn the_sample_levies_merchants() {
    assert!(
        levied(&[], 8) > 0,
        "the sample config must levy merchant wages"
    );
}

#[test]
fn zero_rate_levies_nothing() {
    assert_eq!(levied(&["labor.merchant_wage_permille,0"], 8), 0);
}
