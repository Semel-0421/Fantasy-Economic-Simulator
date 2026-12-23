use super::*;
use crate::agents::FinanceState;
use crate::stats::macro_accounts::gdp::production;
use crate::stats::macro_accounts::money::{money, published_inflation, real_rates, Money};
use crate::stats::regional::RegionalTotals;

const ONE: i128 = Fx::ONE_RAW as i128;

/// One week with the M1.
fn holding(m1: i128) -> RegionalTotals {
    RegionalTotals {
        issued_sum_q16: m1,
        outside_sum_q16: m1,
        ..Default::default()
    }
}

fn of(gdp: i128, m1: i128) -> Money {
    money(&holding(m1), 1, gdp, None, true)
}

/// Velocity is cut to a raw unit, and so is its inverse.
fn check_identities(money: &Money, gdp: i128) {
    let m1 = money.m1_mean_q16;
    if let Some(velocity) = money.velocity {
        let short = gdp - ((i128::from(velocity.raw()) * m1) >> 16);
        assert!((0..=(m1 >> 16) + 1).contains(&short), "{gdp} {m1}");
    }
    if let (Some(k), Some(velocity)) = (money.cambridge_k, money.velocity) {
        let (k, v) = (i128::from(k.raw()), i128::from(velocity.raw()));
        let short = ONE - ((k * v) >> 16);
        assert!((0..=((k + v) >> 16) + 2).contains(&short), "{gdp} {m1}");
    }
}

const PAIRS: [(i128, i128); 3] = [(3, 7), (1_000_000_000, 3), (1, 1_000_000_000_000)];

fn a_quarter() -> Simulation {
    let mut sim = fixture();
    for _ in 0..13 {
        sim.step().unwrap();
    }
    sim
}

/// Every scope of the closed quarter: its money and nominal GDP.
fn quarter_money(sim: &Simulation) -> Vec<(Scope, Money, i128)> {
    let world = sim.world();
    let nodes = sim.context().services.get::<NodeTable>();
    let period = world.production_evidence.quarters.back().unwrap();
    let boundary = world.stats_series.boundary.quarters.back().unwrap();
    let regional = world.regional_evidence.quarters.back().unwrap();
    let figures = |(&scope, totals): (&Scope, &RegionalTotals)| {
        let gdp = production(period, boundary, nodes, scope).gdp();
        let issued = matches!(scope, Scope::World | Scope::Continent(_));
        (scope, money(totals, regional.weeks, gdp, None, issued), gdp)
    };
    regional.by_scope.iter().map(figures).collect()
}

#[test]
fn velocity_times_money_is_nominal_gdp() {
    for (gdp, m1) in PAIRS {
        let figures = of(gdp, m1);
        assert!(figures.velocity.is_some());
        check_identities(&figures, gdp);
    }
    let all = quarter_money(&a_quarter());
    assert!(all.iter().any(|(_, m, _)| m.velocity > Some(Fx::ZERO)));
    for (_, figures, gdp) in all.iter().filter(|(.., gdp)| *gdp >= 0) {
        check_identities(figures, *gdp);
    }
}

#[test]
fn k_is_the_inverse_of_velocity() {
    for (gdp, m1) in PAIRS.into_iter().chain([(5 << 16, 2 << 16)]) {
        let figures = of(gdp, m1);
        assert!(figures.cambridge_k.is_some());
        check_identities(&figures, gdp);
    }
}

#[test]
fn m2_is_at_least_m1() {
    let all = quarter_money(&a_quarter());
    assert!(all.iter().any(|(_, m, _)| m.m1_mean_q16 > 0));
    assert!(all.iter().all(|(_, m, _)| m.m2_mean_q16 >= m.m1_mean_q16));
}

#[test]
fn no_m0_below_a_continent() {
    let figures = money(&holding(10), 1, 20, None, false);
    assert_eq!(figures.m0_mean_q16, None);
    assert_eq!(figures.m1_mean_q16, 10);
    assert_eq!(figures.velocity, Some(Fx::from_int(2)));
    assert_eq!(of(20, 10).m0_mean_q16, Some(10));
}

#[test]
fn velocity_is_absent_when_money_is_zero_and_k_when_gdp_is_zero() {
    assert_eq!(of(20, 0).velocity, None);
    assert_eq!(of(20, 0).cambridge_k, Some(Fx::ZERO));
    assert_eq!(of(0, 20).cambridge_k, None);
    assert_eq!(of(0, 20).velocity, Some(Fx::ZERO));
}

#[test]
fn a_ratio_that_does_not_fit_is_absent() {
    let wide = 1_000_000_000_000_000;
    let (fast, slow) = (of(wide, 1), of(1, wide));
    assert!(fast.velocity.is_none() && fast.cambridge_k.is_some());
    assert!(slow.velocity.is_some() && slow.cambridge_k.is_none());
}

#[test]
fn real_balances_halve_when_the_index_doubles() {
    let at = |cpi| money(&holding(1 << 20), 1, 1, Some(cpi), true).real_balances_q16;
    assert_eq!(at(10_000), Some(1 << 20));
    assert_eq!(at(20_000), Some(1 << 19));
    assert_eq!(at(0), None);
}

fn permille(value: i64) -> Fx {
    Fx::from_ratio(value, 1000)
}

#[test]
fn no_real_rate_before_the_first_publication() {
    let mut finance = FinanceState::new(1, 1, permille(50));
    assert_eq!(finance.published_year, -1);
    let rates =
        |finance: &FinanceState| real_rates(published_inflation(finance, 0), permille(50), None);
    assert_eq!(rates(&finance), None);
    finance.published_year = 1;
    assert_eq!(rates(&finance).unwrap().loan_real, permille(50));
}

#[test]
fn no_real_rate_when_prices_fell_to_nothing() {
    let gone = Fx::ZERO - Fx::ONE;
    assert_eq!(real_rates(Some(gone), permille(50), None), None);
}

#[test]
fn fisher_is_exact_at_zero_inflation() {
    let rates = real_rates(Some(Fx::ZERO), permille(50), Some(permille(37))).unwrap();
    assert_eq!(rates.loan_real, rates.loan_nominal);
    assert_eq!(rates.bond_real, rates.bond_nominal);
}

#[test]
fn the_real_rate_is_negative_when_inflation_exceeds_the_rate() {
    let rates = real_rates(Some(permille(80)), permille(50), None).unwrap();
    assert!(rates.loan_real < Fx::ZERO);
}

#[test]
fn the_real_rate_falls_as_inflation_rises() {
    let real = |inflation| real_rates(Some(permille(inflation)), permille(50), None);
    let [low, mid, high] = [10, 40, 90].map(|inflation| real(inflation).unwrap().loan_real);
    assert!(low > mid && mid > high);
}

#[test]
fn velocity_and_k_are_absent_when_gdp_is_negative() {
    let figures = money(&holding(10 << 16), 1, -(5 << 16), None, false);
    assert_eq!((figures.velocity, figures.cambridge_k), (None, None));
}

#[test]
fn a_real_rate_that_does_not_fit_is_absent() {
    let wide = Fx::from_int(1 << 31);
    let rates = real_rates(Some(Fx::ZERO), wide, None);
    assert_eq!(rates.unwrap().loan_real, wide);
    let widest = Fx::from_raw(i64::MAX);
    assert_eq!(
        real_rates(Some(Fx::ZERO), widest, None).unwrap().loan_real,
        widest
    );
    // Prices at a tenth: the real rate is ten times the nominal one.
    assert_eq!(real_rates(Some(permille(-900)), widest, None), None);
    let bond = real_rates(Some(permille(-900)), Fx::ZERO, Some(widest));
    assert!(bond.is_none_or(|rates| rates.bond_real.is_none()));
    assert!(
        real_rates(Some(widest), permille(50), None)
            .unwrap()
            .loan_real
            < Fx::ZERO
    );
}
