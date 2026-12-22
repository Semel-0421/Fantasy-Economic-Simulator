//! Lane B's long gate (Plan 4 execution, section 2): the shipped free data, 30 years, one test per
//! seed. Every turn: coins conserved, the ledger equals the supply, the supply on or under the path.
//! Every new year: the metal identity, and the mint stays within the room its path gave it.
use crate::common;

use common::coinage::{
    assert_ledger_matches_supply, assert_metal_identity, assert_on_or_under_path,
};
use fes_core::testing::free_data_dir;
use fes_data::FileDataSource;
use fes_sim::economy::coinage::Coinage;
use fes_sim::economy::CurrencyState;
use fes_sim::Simulation;

const WEEKS_PER_YEAR: i32 = 52;

fn supply(sim: &Simulation) -> Vec<i64> {
    sim.world().get::<CurrencyState>().coin_supply.clone()
}

fn thirty_years(seed: u64) {
    let mut sim = common::build(&FileDataSource::new(free_data_dir()), seed);
    let end = sim.turn() + 30 * WEEKS_PER_YEAR;
    while sim.turn() < end {
        let before = supply(&sim);
        let report = sim.step().expect("step");
        let what = format!("seed {seed}, turn {}", report.turn);
        common::assert_conserved(&sim, &what);
        assert_ledger_matches_supply(&sim, &what);
        assert_on_or_under_path(&sim, &what);
        common::fiscal::assert_fiscal_state(&sim, &what);
        if report.turn % WEEKS_PER_YEAR == 0 {
            assert_metal_identity(&sim, &what);
            common::metals::assert_physical_balance(&sim, &what);
            let coins = sim.world().get::<Coinage>();
            assert!(
                coins
                    .offered
                    .iter()
                    .chain(&coins.sold)
                    .flatten()
                    .all(|&n| n == 0),
                "{what}: bullion sold or offered"
            );
            let rights = sim
                .world()
                .get::<fes_sim::economy::mining_rights::MiningRights>();
            let facilities = sim.world().get::<fes_sim::agents::FacilityTable>();
            assert!(
                rights
                    .facility
                    .iter()
                    .all(|&f| (f as usize) < facilities.count()),
                "{what}: right without a facility"
            );
            let path = &sim.world().get::<Coinage>().path_target;
            for (c, (now, was)) in supply(&sim).iter().zip(&before).enumerate() {
                assert!(
                    now - was <= (path[c] - was).max(0),
                    "{what}: mint of continent {c}"
                );
            }
        }
    }
}

#[test]
#[ignore = "long gate: 30 years"]
fn money_long_seed_1() {
    thirty_years(1);
}

#[test]
#[ignore = "long gate: 30 years"]
fn money_long_seed_2() {
    thirty_years(2);
}

#[test]
#[ignore = "long gate: 30 years"]
fn money_long_seed_3() {
    thirty_years(3);
}
