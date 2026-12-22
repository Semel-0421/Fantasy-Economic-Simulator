//! Plan 4c Task 1: coin credibility, fiscal credit, the value function, the bond spread and the
//! targets on the path (spec V0–V6, V2a, T1).
use crate::common;

use common::build_sample;
use fes_sim::agents::credit_system::{state_room, weekly_accrual, BOND_PLAYER_HOLDER};
use fes_sim::agents::money_ledger::state_excess;
use fes_sim::agents::{BankState, BondTable};
use fes_sim::economy::coinage::{coin_value, Coinage};
use fes_sim::economy::credibility::{update_credibility, Credibility};
use fes_sim::economy::credibility_math::step_coin_base;
use fes_sim::economy::CurrencyState;
use fes_sim::stats::{transfer, Account, TransferKind};
use fes_sim::world::{NodeBanks, NodeTable};
use fes_sim::Simulation;

fn cred(sim: &Simulation) -> &Credibility {
    sim.world().get::<Credibility>()
}

fn cred_mut(sim: &mut Simulation) -> &mut Credibility {
    sim.context_mut().world.get_mut::<Credibility>()
}

fn excess(sim: &Simulation, nation: i32) -> i64 {
    let s = &sim.context().services;
    state_excess(
        sim.world(),
        s.get::<NodeTable>(),
        s.get::<NodeBanks>(),
        &s.database.config,
        nation,
    )
}

fn room(sim: &Simulation, nation: i32) -> i64 {
    let s = &sim.context().services;
    state_room(
        sim.world(),
        &s.database,
        s.get::<NodeTable>(),
        s.get::<NodeBanks>(),
        nation,
    )
}

/// Steps until the next turn to run is `turn`.
fn run_to(sim: &mut Simulation, turn: i32) {
    while sim.turn() < turn {
        sim.step().expect("step");
    }
}

/// The yearly step alone, as the mint calls it at a new year.
fn new_year(sim: &mut Simulation) {
    let db = std::sync::Arc::clone(&sim.context().services.database);
    update_credibility(&mut sim.context_mut().world, &db.config);
}

/// A sound snapshot for every nation: no deficit, no debt, not behind.
fn sound_snapshot(sim: &mut Simulation) {
    let c = cred_mut(sim);
    c.year_end_excess.fill(0);
    c.year_end_debt_ratio.fill(0);
    c.behind_at_year_end.fill(0);
}

/// Moves `coins` of the nation's wallet to the households of its capital, by a journal transfer.
fn take_from_wallet(sim: &mut Simulation, nation: i32, coins: i64) {
    let node = {
        let s = &sim.context().services;
        s.get::<NodeBanks>()
            .nation_node(s.get::<NodeTable>(), nation)
    };
    let moved = transfer(
        &mut sim.context_mut().world,
        Account::BankReserve(nation),
        Account::Households(node),
        coins,
        TransferKind::Wage,
    );
    assert_eq!(moved, coins);
}

/// A state bond of `nation` (issuer `!nation`) or a company bond of group `g` (issuer `g`).
fn add_bond(sim: &mut Simulation, issuer: i32, face: i64) -> usize {
    let bonds = sim.context_mut().world.get_mut::<BondTable>();
    bonds.issuer.push(issuer);
    bonds.holder.push(BOND_PLAYER_HOLDER);
    bonds.face.push(face);
    bonds.interest.push(0);
    bonds.behind_weeks.push(0);
    bonds.count() - 1
}

/// One week's accrual of a bond, by the rule the credit system serves bonds with.
fn one_week_of_interest(sim: &mut Simulation, issuer: i32, face: i64) -> i64 {
    let config = &sim.context().services.database.config;
    weekly_accrual(sim.world(), config, issuer, face)
}

#[test]
fn every_nation_starts_fully_credible() {
    let sim = build_sample(&[]);
    let c = cred(&sim);
    assert!(c.nation_count() > 0);
    for n in 0..c.nation_count() {
        assert_eq!((c.base[n], c.bonus[n], c.fiscal[n]), (1000, 0, 1000));
        assert_eq!(c.fineness[n], 1000);
        assert_eq!(c.coin(n), 1000);
    }
}

#[test]
fn snapshot_is_taken_before_the_new_years_mint() {
    let mut sim = build_sample(&[]);
    run_to(&mut sim, 51);
    // The plan sets the wallet 10 under its target, but the week's receipts lift that above it in
    // the sample; the fixture empties the wallet instead, and the snapshot is read before the outcome.
    let wallet = sim.world().get::<BankState>().reserve[0];
    take_from_wallet(&mut sim, 0, wallet.max(0));
    sim.step().expect("week 51");
    let snapshot = cred(&sim).year_end_excess[0];
    assert!(snapshot < 0, "the snapshot reads a deficit: {snapshot}");
    assert_eq!(
        cred(&sim).year_end_target[0],
        sim.world().get::<BankState>().reserve[0] - excess(&sim, 0)
    );
    sim.step().expect("new year");
    assert_eq!(cred(&sim).deficit_years[0], 1);
}

#[test]
fn deficit_run_resets_on_a_sound_year() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).year_end_excess[0] = -1;
    new_year(&mut sim);
    new_year(&mut sim);
    assert_eq!(cred(&sim).deficit_years[0], 2);
    assert_eq!(cred(&sim).sound_years[0], 0);
    cred_mut(&mut sim).year_end_excess[0] = 0;
    new_year(&mut sim);
    assert_eq!(cred(&sim).deficit_years[0], 0);
    assert_eq!(cred(&sim).sound_years[0], 1);
}

#[test]
fn clean_years_earn_the_bonus_up_to_a_tenth() {
    let mut sim = build_sample(&[]);
    sound_snapshot(&mut sim);
    for year in 1..=30 {
        new_year(&mut sim);
        assert_eq!(cred(&sim).bonus[0], (year * 5).min(100), "year {year}");
    }
    assert_eq!(cred(&sim).clean_years[0], 30);
}

#[test]
fn coin_value_is_its_metal_with_the_clean_bonus() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).bonus[0] = 50;
    assert_eq!(coin_value(cred(&sim), 0, 900, 1000), 945);
    cred_mut(&mut sim).base[0] = 500;
    assert_eq!(coin_value(cred(&sim), 0, 900, 1000), 945);
    assert_eq!(coin_value(cred(&sim), -1, 900, 1000), 900);
}

#[test]
fn bond_interest_carries_the_spread() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).fiscal[0] = 500;
    let rate = sim.context().services.database.config.state_bond_interest;
    let plain = rate.mul_int(5200) / 52;
    let accrued = one_week_of_interest(&mut sim, !0, 5200);
    // 4% + 5 points: the plain part as the credit system computes it, and weekly_spread(5200, 50).
    assert_eq!(accrued, plain + 5);
    assert_eq!(accrued, 9);
}

#[test]
fn company_bonds_carry_no_spread() {
    let mut sim = build_sample(&[]);
    cred_mut(&mut sim).fiscal.fill(0);
    let g = (0..sim.world().get::<fes_sim::agents::GroupTable>().count())
        .find(|&g| sim.world().get::<fes_sim::agents::GroupTable>().is_player[g] == 0)
        .expect("a group") as i32;
    let rate = sim.context().services.database.config.company_bond_interest;
    let accrued = one_week_of_interest(&mut sim, g, 5200);
    assert_eq!(accrued, rate.mul_int(5200) / 52);
}

#[test]
fn targets_follow_the_path_not_the_supply() {
    let mut sim = build_sample(&[]);
    let nations = cred(&sim).nation_count() as i32;
    let before: Vec<(i64, i64)> = (0..nations)
        .map(|n| (excess(&sim, n), room(&sim, n)))
        .collect();
    let path = sim.world().get::<Coinage>().path_target.clone();
    for supply in &mut sim
        .context_mut()
        .world
        .get_mut::<CurrencyState>()
        .coin_supply
    {
        *supply += *supply / 10;
    }
    assert_eq!(sim.world().get::<Coinage>().path_target, path);
    let after: Vec<(i64, i64)> = (0..nations)
        .map(|n| (excess(&sim, n), room(&sim, n)))
        .collect();
    assert_eq!(before, after);
}

#[test]
fn missed_payment_zeroes_the_fiscal_score() {
    let mut sim = build_sample(&[]);
    sound_snapshot(&mut sim);
    cred_mut(&mut sim).bonus[0] = 50;
    cred_mut(&mut sim).behind_at_year_end[0] = 1;
    new_year(&mut sim);
    let c = cred(&sim);
    assert_eq!(c.fiscal[0], 800);
    assert_eq!(c.base[0], 1000);
    assert_eq!(c.bonus[0], 55);
}

#[test]
fn behind_now_is_copied_at_the_year_end() {
    let mut sim = build_sample(&[]);
    // A bond whose weekly principal no wallet of the sample can pay.
    add_bond(&mut sim, !0, 1_000_000_000_000);
    run_to(&mut sim, 52);
    let c = cred(&sim);
    assert_eq!(c.behind_now[0], 1, "an empty wallet misses the payment");
    assert_eq!(c.behind_at_year_end[0], 1);
}

#[test]
fn coin_base_does_not_rise_in_a_year_that_began_with_a_debasement() {
    let mut sim = build_sample(&[]);
    sound_snapshot(&mut sim);
    cred_mut(&mut sim).base[0] = 800;
    cred_mut(&mut sim).debased_this_year[0] = 1;
    new_year(&mut sim);
    assert_eq!(cred(&sim).base[0], 800);
    assert_eq!(cred(&sim).debased_this_year[0], 0);
    new_year(&mut sim);
    assert_eq!(cred(&sim).base[0], 820);
}

#[test]
fn coin_base_never_goes_under_its_floor() {
    for (floor, expected) in [
        (400, [800, 600, 400, 400, 400]),
        (300, [800, 600, 400, 300, 300]),
    ] {
        let mut base = 1000;
        let seen: Vec<i64> = (0..5)
            .map(|_| {
                base = step_coin_base(base, true, 20, 200, floor);
                base
            })
            .collect();
        assert_eq!(seen, expected, "floor {floor}");
    }
}

#[test]
fn debt_alone_leaves_the_coin_at_full_value() {
    let mut sim = build_sample(&["credibility.bonus_step_permille,0"]);
    sound_snapshot(&mut sim);
    let c = cred_mut(&mut sim);
    c.year_end_debt_ratio[0] = 1000;
    c.year_end_excess[0] = -1;
    c.deficit_years[0] = 3;
    new_year(&mut sim);
    let c = cred(&sim);
    assert_eq!(c.deficit_years[0], 4);
    assert_eq!(c.coin(0), 1000);
    assert_eq!(coin_value(c, 0, 1000, 1000), 1000);
    assert!(c.fiscal[0] < 1000);
}

#[test]
fn debasement_alone_leaves_the_spread_at_zero() {
    let mut sim = build_sample(&[]);
    sound_snapshot(&mut sim);
    cred_mut(&mut sim).fineness[0] = 900;
    new_year(&mut sim);
    assert_eq!(cred(&sim).fiscal[0], 1000);
    let rate = sim.context().services.database.config.state_bond_interest;
    let accrued = one_week_of_interest(&mut sim, !0, 5200);
    assert_eq!(accrued, rate.mul_int(5200) / 52);
    assert_eq!(accrued, 4);
}

#[test]
fn coin_value_test_of_4b_is_rewritten() {
    let sim = build_sample(&[]);
    let c = cred(&sim);
    for issuer in -1..c.nation_count() as i32 {
        assert_eq!(coin_value(c, issuer, 1000, 1000), 1000, "issuer {issuer}");
    }
}

#[test]
fn credibility_is_saved_and_loaded() {
    let mut sim = build_sample(&[]);
    let c = cred_mut(&mut sim);
    c.base[0] = 640;
    c.bonus[0] = 35;
    c.fiscal[0] = 410;
    c.deficit_years[0] = 2;
    c.debased_this_year[0] = 1;
    c.year_end_excess[0] = -7;
    let before = cred(&sim).clone();
    let bytes = sim.save();
    let s = &sim.context().services;
    let loaded = Simulation::load((*s.database).clone(), (*s.map).clone(), &bytes).expect("load");
    assert_eq!(loaded.world().get::<Credibility>(), &before);
}
