//! Plan 4c's long gate (Task 7 Step 1): the shipped free data, 30 years a seed, with whatever
//! emergencies, debasements, hoards and recoinages the world brings.
use crate::common;

use common::banks::assert_full_reserve;
use common::coinage::{assert_ledger_matches_supply, assert_metal_identity};
use common::credibility::{assert_hoard_identity, assert_supply_accounts};
use common::metals::assert_physical_balance;

const WEEKS_PER_YEAR: i32 = 52;

fn thirty_years(seed: u64) {
    let mut sim = common::build(&common::free_config(&[]), seed);
    let end = sim.turn() + 30 * WEEKS_PER_YEAR;
    while sim.turn() < end {
        let report = sim.step().expect("step");
        let what = format!("seed {seed}, turn {}", report.turn);
        common::assert_conserved(&sim, &what);
        assert_ledger_matches_supply(&sim, &what);
        assert_hoard_identity(&sim, &what);
        assert_full_reserve(&sim, &what);
        if report.turn % WEEKS_PER_YEAR == 0 {
            assert_supply_accounts(&sim, &what);
            assert_metal_identity(&sim, &what);
            assert_physical_balance(&sim, &what);
        }
    }
}

#[test]
#[ignore = "long gate: 30 years"]
fn credibility_long_seed_1() {
    thirty_years(1);
}

#[test]
#[ignore = "long gate: 30 years"]
fn credibility_long_seed_2() {
    thirty_years(2);
}

#[test]
#[ignore = "long gate: 30 years"]
fn credibility_long_seed_3() {
    thirty_years(3);
}
