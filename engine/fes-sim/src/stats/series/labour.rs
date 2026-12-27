//! H4: the wage rate of a scope and period, joined from two records that exist. No state.
use crate::stats::aggregate::{Scope, StatsHistory};
use crate::stats::office::{is_wage, Period};
use crate::stats::regional::RegionalEvidence;
use fes_core::Fx;

/// Wages paid in a period and the employment they paid for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WageRate {
    /// Cash paid on the wage kinds, in the scope's coins (the world in reference coins).
    pub wage_bill: i128,
    /// Q16 person-quarters.
    pub employed_q16: i128,
}

impl WageRate {
    /// Coins per employed person and quarter; nothing without employment.
    pub fn per_person_quarter(&self) -> Option<Fx> {
        if self.employed_q16 <= 0 {
            return None;
        }
        let unit = i128::from(Fx::ONE_RAW);
        let raw = self.wage_bill.checked_mul(unit * unit)? / self.employed_q16;
        i64::try_from(raw).ok().map(Fx::from_raw)
    }
}

/// The wage bill and the employment of a closed period. The caller applies the office's lag.
pub fn wage_rate(
    history: &StatsHistory,
    regional: &RegionalEvidence,
    scope: Scope,
    period: Period,
) -> Option<WageRate> {
    let (year, quarter, flows, people) = match period {
        Period::Quarter(year, quarter) => (year, quarter, &history.quarters, &regional.quarters),
        Period::Year(year) => (year, 0, &history.yearly, &regional.yearly),
    };
    let flows = flows
        .iter()
        .find(|stats| (stats.year, stats.quarter) == (year, quarter))?;
    let people = people
        .iter()
        .find(|p| (p.year, p.quarter) == (year, quarter) && p.complete())?;
    let wage_bill = flows.by_scope.get(&scope).map_or(0, |flows| {
        flows
            .cash
            .iter()
            .filter(|((_, _, kind), _)| is_wage(*kind))
            .map(|(_, &value)| i128::from(value))
            .sum()
    });
    Some(WageRate {
        wage_bill,
        employed_q16: people.by_scope.get(&scope)?.employed_sum_q16,
    })
}
