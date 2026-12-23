//! Money, velocity, the Cambridge ratio, real balances and real interest of a period.
use crate::agents::FinanceState;
use crate::stats::regional::RegionalTotals;
use fes_core::Fx;

/// Changes of the logs on the period before, raw `Fx`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuantityCheck {
    pub dln_m: i64,
    pub dln_v: i64,
    pub dln_y: i64,
    pub dln_p_deflator: i64,
    /// Money and velocity less prices and output: rounding only.
    pub residual_deflator: i64,
    pub dln_p_cpi: Option<i64>,
    /// The gap of the two price measures.
    pub residual_cpi: Option<i64>,
}

/// The means of the period's weeks, in Q16 of the scope's coins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Money {
    /// Coins issued, for the continents and the world.
    pub m0_mean_q16: Option<i128>,
    pub m1_mean_q16: i128,
    pub m2_mean_q16: i128,
    /// Nominal GDP of the period over mean M1.
    pub velocity: Option<Fx>,
    pub cambridge_k: Option<Fx>,
    /// M1 at the prices of the year-2 basket.
    pub real_balances_q16: Option<i128>,
    pub check: Option<QuantityCheck>,
}

/// `value / base` where the base is above zero and the ratio fits.
fn ratio(value: i128, base: i128) -> Option<Fx> {
    if base <= 0 {
        return None;
    }
    let ratio = value.checked_mul(i128::from(Fx::ONE_RAW))? / base;
    i64::try_from(ratio).ok().map(Fx::from_raw)
}

/// `cpi` is the year-2 basket at base 10000.
pub fn money(
    totals: &RegionalTotals,
    weeks: u32,
    gdp_nominal: i128,
    cpi: Option<i128>,
    has_issuer: bool,
) -> Money {
    let m1 = totals.m1_mean_q16(weeks);
    let real_balances = |cpi: i128| m1.checked_mul(10_000)?.checked_div(cpi);
    Money {
        m0_mean_q16: has_issuer.then(|| totals.issued_sum_q16 / i128::from(weeks.max(1))),
        m1_mean_q16: m1,
        m2_mean_q16: totals.m2_mean_q16(weeks),
        velocity: ratio(gdp_nominal, m1),
        cambridge_k: ratio(m1, gdp_nominal),
        real_balances_q16: cpi.and_then(real_balances),
        check: None,
    }
}

/// Yearly rates; the real ones over the inflation published last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RealRates {
    pub inflation: Fx,
    pub loan_nominal: Fx,
    pub loan_real: Fx,
    pub bond_nominal: Option<Fx>,
    pub bond_real: Option<Fx>,
}

/// The continent's inflation of the last new year; none before the first publication.
pub fn published_inflation(finance: &FinanceState, continent: i32) -> Option<Fx> {
    let continent = usize::try_from(continent).ok()?;
    let figure = finance.published_inflation.get(continent)?;
    (finance.published_year >= 0).then_some(Fx::from_raw(*figure))
}

/// None without an inflation figure or when prices fell to nothing.
pub fn real_rates(inflation: Option<Fx>, loan: Fx, bond: Option<Fx>) -> Option<RealRates> {
    let inflation = inflation?;
    let growth = Fx::ONE + inflation;
    if growth <= Fx::ZERO {
        return None;
    }
    let real = |rate: Fx| (Fx::ONE + rate) / growth - Fx::ONE;
    Some(RealRates {
        inflation,
        loan_nominal: loan,
        loan_real: real(loan),
        bond_nominal: bond,
        bond_real: bond.map(real),
    })
}
