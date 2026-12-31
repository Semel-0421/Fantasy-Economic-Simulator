//! Plan 4a long gate (Task 12 Step 1): the shipped free world, thirty years a seed. After every
//! turn every custody account is covered in full (F2), every continent keeps its coins and every
//! bank's share rows add up to its shares outstanding.
use crate::common;
use crate::common::banks::{
    assert_asset_credit_is_private, assert_full_reserve, assert_shares_identity,
};
use fes_core::testing::free_data_dir;
use fes_data::FileDataSource;

fn play(seed: u64, weeks: i32) {
    let mut sim = common::build(&FileDataSource::new(free_data_dir()), seed);
    let check = |sim: &fes_sim::Simulation| {
        let what = format!("seed {seed}, turn {}", sim.turn());
        assert_full_reserve(sim, &what);
        common::assert_conserved(sim, &what);
        assert_shares_identity(sim, &what);
        assert_asset_credit_is_private(sim, &what);
    };
    check(&sim);
    while sim.turn() < weeks {
        sim.step().expect("step");
        check(&sim);
    }
}

/// The short form of the gate, run with every test run.
#[test]
fn reserve_coins_and_shares_hold_for_a_quarter() {
    play(1, 13);
}

#[test]
#[ignore = "long gate: 30 years"]
fn reserve_coins_and_shares_hold_for_thirty_years_seed_1() {
    play(1, 30 * 52);
}

#[test]
#[ignore = "long gate: 30 years"]
fn reserve_coins_and_shares_hold_for_thirty_years_seed_2() {
    play(2, 30 * 52);
}

#[test]
#[ignore = "long gate: 30 years"]
fn reserve_coins_and_shares_hold_for_thirty_years_seed_3() {
    play(3, 30 * 52);
}
