//! Plan 4c package C1b Task 8: the fiscal figures fixed at a year's close and their view (A10).
use crate::common::build_sample;
use crate::common::fiscal::{
    cap_of, crown_of, fill_purse, fiscal, fiscal_mut, fund_of, indebted_world, player_room,
    service_due, service_paid, turn_records,
};
use fes_sim::economy::fiscal::FiscalYear;
use fes_sim::economy::fiscal_math::{debt_ratio, tax_cover};
use fes_sim::{views, Simulation};

fn step_to(sim: &mut Simulation, turn: i32) {
    while sim.turn() < turn {
        sim.step().expect("step");
    }
}

fn published(sim: &Simulation) -> Vec<FiscalYear> {
    let nations = views::fiscal(sim.context()).nations;
    nations.into_iter().map(|n| n.published).collect()
}

#[test]
fn a_nation_without_debt_shows_no_tax_cover() {
    let mut sim = build_sample(&["credit.state_debt_permille,0"]);
    assert!(published(&sim).iter().all(|p| p.year == -1));
    for (turn, year) in [(13, 0), (52, 0)] {
        step_to(&mut sim, turn);
        for p in published(&sim) {
            assert_eq!(p.year, year);
            assert!(p.expected > 0 && p.receipts > 0);
            assert_eq!((p.tax_cover, p.service_due, p.debt_ratio), (None, 0, 0));
        }
    }
}

#[test]
fn the_view_shows_what_the_state_uses() {
    let mut sim = indebted_world();
    step_to(&mut sim, 52);
    let figures = published(&sim);
    assert_eq!(figures.len(), fiscal(&sim).nation_count());
    for (n, p) in figures.iter().enumerate() {
        assert_eq!(p.year, 0);
        assert_eq!(p.expected, fiscal(&sim).expected[n]);
        assert_eq!(p.receipts, fiscal(&sim).last_receipts[n]);
        assert_eq!(p.pledge_cap, cap_of(&sim, n));
        assert_eq!(p.room, player_room(&sim, n));
        let due = service_due(&sim, n, &[]);
        assert!(due > 0, "the nation has a bond");
        assert_eq!(p.service_due, due);
        assert_eq!(p.tax_cover, tax_cover(due, p.expected, 250));
        assert_eq!(p.debt_ratio, debt_ratio(due, p.expected, 250));
        assert!(p.debt_ratio * p.tax_cover.unwrap() <= 1_000_000);
        assert_eq!(
            (p.fund, p.arrears),
            (fund_of(&sim, n), fiscal(&sim).arrears[n])
        );
    }
}

#[test]
fn the_view_shows_what_the_accounts_hold_now() {
    let mut sim = indebted_world();
    fill_purse(&mut sim, 0, 7_000);
    fiscal_mut(&mut sim).arrears[0] = 3;
    let nations = views::fiscal(sim.context()).nations;
    for (n, row) in nations.iter().enumerate() {
        assert_eq!(row.nation, n as i32);
        assert_eq!(
            (row.fund_now, row.crown_now),
            (fund_of(&sim, n), crown_of(&sim, n))
        );
        assert_eq!(row.behind_now, n == 0);
    }
    assert!(nations[0].crown_now >= 7_000);
}

#[test]
fn the_figures_do_not_move_inside_a_year() {
    let mut sim = indebted_world();
    step_to(&mut sim, 52);
    let fixed = published(&sim);
    let mut funds = Vec::new();
    for _ in 0..51 {
        sim.step().expect("step");
        assert_eq!(published(&sim), fixed, "turn {}", sim.turn());
        let now = views::fiscal(sim.context()).nations[0].fund_now;
        assert_eq!(now, fund_of(&sim, 0));
        funds.push(now);
    }
    assert!(funds.iter().any(|&f| f != funds[0]), "the fund moved");
    sim.step().expect("week 51");
    assert!(published(&sim).iter().all(|p| p.year == 1));
}

#[test]
fn the_sources_of_service_sum_to_what_was_paid() {
    let mut sim = indebted_world();
    let nations = fiscal(&sim).nation_count();
    for year in 0..2 {
        let mut paid = vec![(0, 0); nations];
        // This world starts in week 26 of year 0 and gets its bonds then: no service came before.
        while sim.turn() < 52 * (year + 1) {
            sim.step().expect("step");
            let records = turn_records(&sim);
            for (n, (fund, wallet)) in paid.iter_mut().enumerate() {
                let (f, w) = service_paid(&records, n);
                *fund += f;
                *wallet += w;
            }
        }
        for (p, (fund, wallet)) in published(&sim).iter().zip(paid) {
            assert_eq!(p.year, year);
            assert!(fund + wallet > 0, "year {year} has service");
            assert_eq!(p.paid_from_fund, fund);
            assert_eq!(p.paid_from_excess + p.paid_under_target, wallet);
        }
        let f = fiscal(&sim);
        assert!(f.paid_from_fund.iter().all(|&c| c == 0), "a new count");
        assert!(f.crown_received.iter().all(|&c| c == 0), "a new count");
    }
}

#[test]
fn closed_figures_survive_a_save() {
    let mut sim = indebted_world();
    step_to(&mut sim, 51);
    fill_purse(&mut sim, 0, 7_000);
    step_to(&mut sim, 53);
    let services = &sim.context().services;
    let loaded = Simulation::load(
        (*services.database).clone(),
        (*services.map).clone(),
        &sim.save(),
    )
    .expect("loads");
    let view = views::fiscal(sim.context());
    assert!(view.nations[0].published.crown_received >= 7_000);
    assert_eq!(view, views::fiscal(loaded.context()));
}

#[cfg(feature = "serde")]
#[test]
fn the_fiscal_view_round_trips() {
    let mut sim = indebted_world();
    step_to(&mut sim, 13);
    let view = views::fiscal(sim.context());
    let json = serde_json::to_string(&view).unwrap();
    assert_eq!(
        serde_json::from_str::<views::FiscalView>(&json).unwrap(),
        view
    );
}
