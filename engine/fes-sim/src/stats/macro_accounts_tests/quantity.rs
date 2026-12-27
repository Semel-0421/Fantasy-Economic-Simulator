use super::*;
use crate::stats::macro_accounts::money::{money, quantity_check, Money};
use crate::stats::macro_accounts::real::Real;
use crate::stats::macro_accounts::{published, MacroFigures};
use crate::stats::office::Period;
use crate::stats::regional::RegionalTotals;
use crate::stats::series::okun::OkunMoments;

/// Eight logarithms within 2^-12 each, and what cutting a stored ratio moves its logarithm.
fn tolerance(ratios: [Fx; 4]) -> i64 {
    8 * 16 + ratios.map(|x| 65_536 / x.raw() + 1).iter().sum::<i64>()
}

fn bound(now: &MacroFigures, before: &MacroFigures) -> i64 {
    let ratios = |f: &MacroFigures| (f.money.velocity.unwrap(), f.real.unwrap().deflator);
    let ((v, p), (old_v, old_p)) = (ratios(now), ratios(before));
    tolerance([v, p, old_v, old_p])
}

fn check_scopes(sim: &Simulation, period: Period, before: Period) -> usize {
    let ctx = sim.context();
    let scopes = ctx.world.regional_evidence.quarters.back().unwrap();
    let mut checked = 0;
    for &scope in scopes.by_scope.keys() {
        let (now, then) = (published(ctx, scope, period), published(ctx, scope, before));
        let (Some(now), Some(then)) = (now, then) else {
            continue;
        };
        if let Some(check) = now.money.check {
            assert!(
                check.residual_deflator.abs() <= bound(now, then),
                "{scope:?}: {check:?}"
            );
            checked += 1;
        }
    }
    checked
}

#[test]
fn the_quantity_check_closes_with_the_deflator() {
    let mut sim = fixture();
    for _ in 0..158 {
        sim.step().unwrap();
    }
    let ctx = sim.context();
    let world_of = |period| published(ctx, Scope::World, period).unwrap();
    let mut checked = 0;
    for quarter in 2..=4 {
        let period = Period::Quarter(3, quarter);
        checked += check_scopes(&sim, period, Period::Quarter(3, quarter - 1));
    }
    checked += check_scopes(&sim, Period::Year(3), Period::Year(2));
    assert!(checked > 4);

    // The first period with real figures has none before it to compare with.
    let first = world_of(Period::Year(2));
    assert!(first.real.is_some() && first.money.check.is_none());

    let year = world_of(Period::Year(3)).money.check.unwrap();
    assert!(year.dln_p_cpi.is_some() && year.residual_cpi.is_some());
    let okun = &ctx.world.stats_series.okun;
    assert_eq!(okun[&Scope::World].years, 2);
}

#[test]
fn no_check_in_the_first_period_with_real_figures() {
    let mut sim = fixture();
    for _ in 0..106 {
        sim.step().unwrap();
    }
    let ctx = sim.context();
    let quarter = |quarter| published(ctx, Scope::World, Period::Quarter(2, quarter)).unwrap();
    assert!(quarter(3).real.is_none() && quarter(3).money.check.is_none());
    assert!(quarter(4).real.is_some() && quarter(4).money.check.is_none());
}

/// A period of nominal GDP, output and money in whole coins.
fn figures(gdp: i128, output: i128, m1: i128) -> (Money, Real, i128) {
    let totals = RegionalTotals {
        outside_sum_q16: m1 << 16,
        ..Default::default()
    };
    let deflator = Fx::from_ratio(gdp as i64, output as i64);
    let real = Real {
        gdp: output << 16,
        goods_deflator: deflator,
        deflator,
    };
    (money(&totals, 1, gdp << 16, None, true), real, gdp << 16)
}

#[test]
fn a_check_built_from_the_wrong_period_does_not_close() {
    let before = figures(1000, 800, 300);
    let now = figures(1300, 900, 350);
    let other = figures(5200, 900, 350);
    let of = |f: &(Money, Real, i128), g: &(Money, Real, i128)| {
        quantity_check((&f.0, &f.1, f.2), (&g.0, &g.1, g.2), Some((12_000, 10_000))).unwrap()
    };
    let ratios = |f: &(Money, Real, i128), g: &(Money, Real, i128)| {
        let v = |f: &(Money, Real, i128)| f.0.velocity.unwrap();
        tolerance([v(f), f.1.deflator, v(g), g.1.deflator])
    };
    let same = of(&before, &before);
    let changes = [same.dln_m, same.dln_v, same.dln_y, same.dln_p_deflator];
    assert_eq!(changes, [0; 4]);
    let right = of(&now, &before);
    assert!(right.residual_deflator.abs() <= ratios(&now, &before));
    let prices = right.dln_p_cpi.unwrap() - right.dln_p_deflator;
    assert_eq!(
        right.residual_cpi.unwrap(),
        right.residual_deflator - prices
    );

    let mixed = (now.0, other.1, now.2);
    assert!(of(&mixed, &before).residual_deflator.abs() > ratios(&mixed, &before));
}

/// Each year's unemployment in permille and real GDP in coins.
fn observed(years: &[(i64, i128)]) -> OkunMoments {
    let mut moments = OkunMoments::default();
    for &(unemployment, output) in years {
        let unemployment = Fx::from_permille(unemployment);
        moments.observe_year(unemployment, output << 16, Fx::from_permille(794));
    }
    moments
}

#[test]
fn a_steady_economy_has_zero_gap_and_no_coefficient() {
    let moments = observed(&[(50, 1000); 6]);
    assert_eq!((moments.mean_gap, moments.var_gap), (0, 0));
    assert_eq!(moments.coefficient(), None);
}

const CYCLE: [(i64, i128); 6] = [
    (50, 1000),
    (40, 1050),
    (70, 950),
    (45, 1040),
    (80, 930),
    (50, 1060),
];

#[test]
fn unemployment_that_rises_as_output_falls_gives_a_negative_coefficient() {
    assert!(observed(&CYCLE).coefficient().unwrap() < Fx::ZERO);
}

#[test]
fn no_coefficient_under_three_years() {
    assert_eq!(observed(&CYCLE[..2]).coefficient(), None);
    assert!(observed(&CYCLE[..3]).coefficient().is_some());
}

#[test]
fn a_small_okun_slope_is_recovered() {
    let hundredth = (1_i64 << 32) / 100;
    let mut moments = OkunMoments::default();
    for year in 0..12 {
        let gap = if year % 2 == 0 { hundredth } else { -hundredth };
        moments.years += 1;
        moments.observe_move(-gap / 2, gap, Fx::from_permille(794));
    }
    let off = moments.coefficient().unwrap() + Fx::from_permille(500);
    assert!(off.raw().abs() <= Fx::from_permille(25).raw());
}
