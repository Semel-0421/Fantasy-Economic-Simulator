//! Lane B's long gate (Plan 4 execution, section 2): the shipped free data, 30 years, one test per
//! seed and set-up. Every turn: coins conserved and the ledger equal to the supply. Every new year:
//! the metal identity, and standard minting within the room its path gave it.
//!
//! Two set-ups from package C2 on. The shipped one may see emergencies and debasement: supply may
//! pass the path, by extra pieces only (D4). The sound one shuts both doors and keeps the supply on
//! or under the path every turn.
use crate::common;

use common::coinage::{
    assert_ledger_matches_supply, assert_metal_identity, assert_on_or_under_path,
};
use common::credibility::assert_supply_accounts;
use fes_sim::economy::coinage::Coinage;
use fes_sim::economy::credibility::Credibility;
use fes_sim::economy::CurrencyState;
use fes_sim::Simulation;

const WEEKS_PER_YEAR: i32 = 52;

fn supply(sim: &Simulation) -> Vec<i64> {
    sim.world().get::<CurrencyState>().coin_supply.clone()
}

/// No emergency, and more deficit years needed for a debasement than the run has.
const SOUND: [&str; 2] = [
    "emergency.chance_permille,0",
    "coinage.debase_deficit_years,1000",
];

fn thirty_years(seed: u64, rows: &[&str]) {
    let mut sim = common::build(&common::free_config(rows), seed);
    let sound = !rows.is_empty();
    let end = sim.turn() + 30 * WEEKS_PER_YEAR;
    while sim.turn() < end {
        let before = supply(&sim);
        let was = sim.world().get::<Credibility>().clone();
        let report = sim.step().expect("step");
        let what = format!("seed {seed}, turn {}", report.turn);
        common::assert_conserved(&sim, &what);
        assert_ledger_matches_supply(&sim, &what);
        if sound {
            assert_on_or_under_path(&sim, &what);
        }
        common::fiscal::assert_fiscal_state(&sim, &what);
        if report.turn % WEEKS_PER_YEAR == 0 {
            assert_metal_identity(&sim, &what);
            common::metals::assert_physical_balance(&sim, &what);
            assert_supply_accounts(&sim, &what);
            assert_rights_have_facilities(&sim, &what);
            assert_mints_into_room(&sim, &before, &was, &what);
        }
    }
}

fn assert_rights_have_facilities(sim: &Simulation, what: &str) {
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
}

/// D4 at one mint: standard coin only into room, and nothing else but extra pieces.
fn assert_mints_into_room(sim: &Simulation, before: &[i64], was: &Credibility, what: &str) {
    let path = &sim.world().get::<Coinage>().path_target;
    let cred = sim.world().get::<Credibility>();
    for (c, (now, before)) in supply(sim).iter().zip(before).enumerate() {
        let minted = cred.standard_minted[c] - was.standard_minted[c];
        let extra = cred.extra_pieces[c] - was.extra_pieces[c];
        let room = (path[c] - before).max(0);
        assert!(minted <= room, "{what}: mint of continent {c}");
        assert_eq!(now - before, minted + extra, "{what}: continent {c}");
    }
}

#[test]
#[ignore = "long gate: 30 years"]
fn money_long_seed_1() {
    thirty_years(1, &[]);
}

#[test]
#[ignore = "long gate: 30 years"]
fn money_long_sound_seed_1() {
    thirty_years(1, &SOUND);
}

#[test]
#[ignore = "long gate: 30 years"]
fn money_long_seed_2() {
    thirty_years(2, &[]);
}

#[test]
#[ignore = "long gate: 30 years"]
fn money_long_sound_seed_2() {
    thirty_years(2, &SOUND);
}

#[test]
#[ignore = "long gate: 30 years"]
fn money_long_seed_3() {
    thirty_years(3, &[]);
}

#[test]
#[ignore = "long gate: 30 years"]
fn money_long_sound_seed_3() {
    thirty_years(3, &SOUND);
}
