//! Money, velocity, the Cambridge ratio, real balances and real interest of a period.
use super::real::Real;
use crate::agents::FinanceState;
use crate::stats::aggregate::MAX_FIGURE_Q16;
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
    /// Nominal GDP of the period over mean M1; none, like its inverse, when GDP is below zero.
    pub velocity: Option<Fx>,
    pub cambridge_k: Option<Fx>,
    /// M1 at the prices of the year-2 basket.
    pub real_balances_q16: Option<i128>,
    pub check: Option<QuantityCheck>,
}

impl Money {
    pub(super) fn valid(&self, has_issuer: bool) -> bool {
        let (m1, m2) = (self.m1_mean_q16, self.m2_mean_q16);
        let mut ratios = [self.velocity, self.cambridge_k].into_iter().flatten();
        (0..=MAX_FIGURE_Q16).contains(&m1)
            && (m1..=MAX_FIGURE_Q16).contains(&m2)
            && self
                .m0_mean_q16
                .is_none_or(|m0| has_issuer && (0..=MAX_FIGURE_Q16).contains(&m0))
            && ratios.all(|ratio| ratio >= Fx::ZERO)
            && self
                .real_balances_q16
                .is_none_or(|real| (0..=MAX_FIGURE_Q16).contains(&real))
    }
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
    let real_balances = |cpi: i128| {
        let real = m1.checked_mul(10_000)?.checked_div(cpi);
        real.filter(|&real| real <= MAX_FIGURE_Q16)
    };
    Money {
        m0_mean_q16: has_issuer.then(|| totals.issued_sum_q16 / i128::from(weeks.max(1))),
        m1_mean_q16: m1,
        m2_mean_q16: totals.m2_mean_q16(weeks),
        velocity: (gdp_nominal >= 0).then(|| ratio(gdp_nominal, m1)).flatten(),
        cambridge_k: ratio(m1, gdp_nominal),
        real_balances_q16: cpi.and_then(real_balances),
        check: None,
    }
}

/// The logarithm of a figure above zero.
fn log(value: i128) -> Option<i64> {
    let value = i64::try_from(value).ok()?;
    Fx::from_raw(value).checked_ln().map(Fx::raw)
}

/// A period's money, real figures and nominal GDP against those of the period before. In logs
/// money and velocity are prices and output by the definitions of velocity and the deflator, so
/// a residual above rounding means that a figure is of another period or scope.
pub fn quantity_check(
    now: (&Money, &Real, i128),
    before: (&Money, &Real, i128),
    cpi: Option<(i128, i128)>,
) -> Option<QuantityCheck> {
    let logs = |(money, real, gdp): (&Money, &Real, i128)| {
        let figures = [
            money.m1_mean_q16,
            i128::from(money.velocity?.raw()),
            real.gdp,
            i128::from(real.deflator.raw()),
        ];
        let [m, v, y, p] = figures.map(log);
        (gdp > 0).then_some([m?, v?, y?, p?])
    };
    let (now, before) = (logs(now)?, logs(before)?);
    let [dln_m, dln_v, dln_y, dln_p_deflator] = std::array::from_fn(|i| now[i] - before[i]);
    let dln_p_cpi = cpi.and_then(|(now, before)| Some(log(now)? - log(before)?));
    let residual = |dln_p: i64| dln_m + dln_v - dln_p - dln_y;
    Some(QuantityCheck {
        dln_m,
        dln_v,
        dln_y,
        dln_p_deflator,
        residual_deflator: residual(dln_p_deflator),
        dln_p_cpi,
        residual_cpi: dln_p_cpi.map(residual),
    })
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

/// None without an inflation figure, when prices fell to nothing or when a rate does not fit.
pub fn real_rates(inflation: Option<Fx>, loan: Fx, bond: Option<Fx>) -> Option<RealRates> {
    let inflation = inflation?;
    let one = i128::from(Fx::ONE_RAW);
    let growth = one + i128::from(inflation.raw());
    if growth <= 0 {
        return None;
    }
    let real = |rate: Fx| {
        let real = (one + i128::from(rate.raw())) * one / growth - one;
        i64::try_from(real).ok().map(Fx::from_raw)
    };
    Some(RealRates {
        inflation,
        loan_nominal: loan,
        loan_real: real(loan)?,
        bond_nominal: bond,
        bond_real: match bond {
            Some(bond) => Some(real(bond)?),
            None => None,
        },
    })
}
