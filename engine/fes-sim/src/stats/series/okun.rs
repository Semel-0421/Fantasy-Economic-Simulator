//! H9: the yearly moments of unemployment and the output gap by scope, Okun's coefficient.
use super::moments::{ln, pair_step, step, valid_moments};
use crate::stats::aggregate::Scope;
use crate::stats::macro_accounts::MacroPeriod;
use crate::stats::regional::RegionalPeriod;
use fes_core::Fx;
use std::collections::BTreeMap;

/// All in Q32: a year's moves are near 0.01, and their product near seven raw `Fx` steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OkunMoments {
    /// The change of the unemployment rate.
    pub mean_du: i64,
    /// Ln real GDP over its trend.
    pub mean_gap: i64,
    pub cov: i64,
    pub var_gap: i64,
    pub last_unemployment: i64,
    pub trend_ln_y: i64,
    pub years: u8,
}

pub type OkunBook = BTreeMap<Scope, OkunMoments>;

impl OkunMoments {
    /// The first year sets the level and the trend, the second the means. A year whose real GDP
    /// is not above zero is left out.
    pub(crate) fn observe_year(&mut self, unemployment: Fx, real_gdp_q16: i128, lambda_year: Fx) {
        let Some(output) = i64::try_from(real_gdp_q16)
            .ok()
            .filter(|&output| output > 0)
        else {
            return;
        };
        let (unemployment, ln_y) = (unemployment.raw() << 16, ln(Fx::from_raw(output)));
        if self.years == 0 {
            self.trend_ln_y = ln_y;
        } else {
            let change = unemployment - self.last_unemployment;
            self.observe_move(change, ln_y - self.trend_ln_y, lambda_year);
            self.trend_ln_y = step(self.trend_ln_y, ln_y, lambda_year);
        }
        self.last_unemployment = unemployment;
        self.years = self.years.saturating_add(1);
    }

    pub(crate) fn observe_move(&mut self, du: i64, gap: i64, lambda: Fx) {
        if self.years <= 1 {
            (self.mean_du, self.mean_gap) = (du, gap);
        } else {
            let means = (self.mean_du, self.mean_gap);
            ((self.mean_du, self.mean_gap), (self.cov, self.var_gap)) =
                pair_step(means, (self.cov, self.var_gap), (du, gap), lambda);
        }
    }

    pub(crate) fn valid(&self) -> bool {
        let levels = [self.last_unemployment, self.trend_ln_y];
        let means = [self.mean_du, self.mean_gap];
        // A scope whose first real GDP did not fit has a row without a year.
        (self.years > 0 || self == &Self::default())
            && valid_moments(&levels, &[], &[])
            && valid_moments(&means, &[self.cov], &[self.var_gap])
    }

    /// The change of unemployment for one of the gap; none under three years.
    pub fn coefficient(&self) -> Option<Fx> {
        if self.years < 3 || self.var_gap <= 0 {
            return None;
        }
        let ratio = i128::from(self.cov) * i128::from(Fx::ONE_RAW) / i128::from(self.var_gap);
        i64::try_from(ratio).ok().map(Fx::from_raw)
    }
}

/// `figures` and `held` are of the closed year.
pub(crate) fn close_year(
    book: &mut OkunBook,
    figures: &MacroPeriod,
    held: &RegionalPeriod,
    lambda_year: Fx,
) {
    for (&scope, row) in &figures.by_scope {
        let totals = held.by_scope.get(&scope);
        let employment = totals.and_then(|totals| totals.employment_bps());
        if let (Some(real), Some(employment)) = (row.real, employment) {
            let unemployment = Fx::from_ratio(10_000 - employment as i64, 10_000);
            let moments = book.entry(scope).or_default();
            moments.observe_year(unemployment, real.gdp, lambda_year);
        }
    }
}
