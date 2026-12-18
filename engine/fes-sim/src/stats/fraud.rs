//! Player-entered adjustments to published statements, in the group's seat currency.
use super::disclosure::Statement;
use super::TransferKind;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum FraudMethod {
    InputStock,
    BadBills,
    EarlyContractRevenue,
    FinancingAsOperating,
    InsuranceReserve,
    VentureAtCost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FraudDetected {
    pub group: i32,
    pub turn: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FraudState {
    pub(crate) rows: BTreeMap<usize, FraudGroup>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FraudGroup {
    pub(crate) reserve_order: i64,
    pub(crate) financing_order: i64,
    pub(crate) reserve_gap: i64,
    pub(crate) annual_financing: i64,
    pub(crate) financing_exposure: i64,
    pub(crate) year: i32,
}

pub fn cap(s: &Statement, method: FraudMethod) -> i64 {
    match method {
        FraudMethod::InsuranceReserve => s.balance.claims_due.max(0).min(
            s.balance
                .equity
                .map_or(i64::MAX, |e| i64::MAX.saturating_sub(e)),
        ),
        FraudMethod::FinancingAsOperating => {
            // Opening capital and generic transfers are not cash raised this period.
            let issued = [
                TransferKind::ShareIssue,
                TransferKind::BondIssue,
                TransferKind::Loan,
            ]
            .iter()
            .filter_map(|k| s.income.cash_received.get(k))
            .fold(0_i64, |total, &v| total.saturating_add(v.max(0)));
            issued
                .min(s.cash_flow.financing.max(0))
                .min(i64::MAX.saturating_sub(s.cash_flow.operating))
        }
        _ => 0,
    }
}

impl FraudState {
    pub fn available(&self, group: usize, honest: &Statement, method: FraudMethod) -> i64 {
        let prior = self.rows.get(&group);
        match method {
            FraudMethod::InsuranceReserve => {
                (cap(honest, method) - prior.map_or(0, |r| r.reserve_gap)).max(0)
            }
            _ => cap(honest, method),
        }
    }

    pub fn set(&mut self, group: usize, method: FraudMethod, amount: i64) -> bool {
        if amount < 0
            || !matches!(
                method,
                FraudMethod::FinancingAsOperating | FraudMethod::InsuranceReserve
            )
        {
            return false;
        }
        let r = self.rows.entry(group).or_default();
        if method == FraudMethod::InsuranceReserve {
            r.reserve_order = amount;
        } else {
            r.financing_order = amount;
        }
        if !self.has_exposure(group) {
            self.rows.remove(&group);
        }
        true
    }

    pub fn has_exposure(&self, group: usize) -> bool {
        self.rows.get(&group).is_some_and(|r| {
            r.reserve_gap > 0
                || r.financing_exposure > 0
                || r.reserve_order > 0
                || r.financing_order > 0
        })
    }

    pub fn detect(&mut self, group: usize) -> bool {
        self.rows
            .remove(&group)
            .is_some_and(|r| r.reserve_gap > 0 || r.financing_exposure > 0)
    }

    /// Consume this quarter's instructions once. The caller supplies a dedicated
    /// deterministic audit roll in 0..1000 at year end.
    pub fn close(
        &mut self,
        group: usize,
        honest: &Statement,
        forced: bool,
        annual_audit: Option<(i32, i32, u32)>,
    ) -> (Statement, bool) {
        let Some(r) = self.rows.get_mut(&group) else {
            return (honest.clone(), false);
        };
        if r.year != honest.year {
            r.annual_financing = 0;
            r.year = honest.year;
        }
        let reserve_room = (cap(honest, FraudMethod::InsuranceReserve) - r.reserve_gap).max(0);
        r.reserve_gap += std::mem::take(&mut r.reserve_order).min(reserve_room);
        let financing = std::mem::take(&mut r.financing_order)
            .min(cap(honest, FraudMethod::FinancingAsOperating))
            .min(i64::MAX - r.financing_exposure);
        r.financing_exposure += financing;
        r.annual_financing += financing;
        let exposure = i128::from(r.reserve_gap) + i128::from(r.financing_exposure);
        if exposure == 0 {
            self.rows.remove(&group);
            return (honest.clone(), false);
        }
        let detected = forced
            || annual_audit.is_some_and(|(base, per_gap, roll)| {
                // Scale the adjustment by a known, nonzero balance in the same denomination.
                let basis = i128::from(honest.balance.equity.unwrap_or(honest.balance.cash))
                    .abs()
                    .max(1);
                let chance = i128::from(base) + i128::from(per_gap) * exposure / basis;
                i128::from(roll) < chance.clamp(0, 1000)
            });
        if detected {
            self.rows.remove(&group);
            return (honest.clone(), true);
        }
        (adjust(honest, r.reserve_gap, financing), false)
    }

    pub fn annual(&self, group: usize, honest: &Statement) -> Statement {
        self.rows.get(&group).map_or_else(
            || honest.clone(),
            |r| {
                adjust(
                    honest,
                    r.reserve_gap,
                    if r.year == honest.year {
                        r.annual_financing
                    } else {
                        0
                    },
                )
            },
        )
    }
}

fn adjust(honest: &Statement, reserve_gap: i64, financing: i64) -> Statement {
    let mut published = honest.clone();
    let reserve = reserve_gap.min(cap(honest, FraudMethod::InsuranceReserve));
    published.balance.claims_due -= reserve;
    published.balance.equity = published.balance.equity.map(|e| e + reserve);
    // Annual net financing can be negative even when an individual quarter raised cash.
    let financing = financing
        .min(i64::MAX.saturating_sub(honest.cash_flow.operating))
        .min(honest.cash_flow.financing.saturating_sub(i64::MIN));
    published.cash_flow.operating += financing;
    published.cash_flow.financing -= financing;
    published
}

#[cfg(test)]
#[path = "fraud_tests.rs"]
mod tests;
