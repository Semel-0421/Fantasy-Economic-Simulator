//! The statutory rate of a late debt without an agreed rate: a share of the base rate
//! (`bank.loan_interest_permille`), one share for each kind of debt.
//! Every value is [Draft] until the balancing pass.

use super::reader::Reader;
use super::SimulationConfig;
use crate::DataError;
use fes_core::Fx;
use std::ops::{Index, IndexMut};

macro_rules! late_debts {
    ($($kind:ident => $key:literal,)*) => {
        /// A debt that has no agreed rate and bears the statutory one while it is late.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum LateDebt {
            $($kind,)*
        }

        impl LateDebt {
            pub const ALL: &'static [Self] = &[$(Self::$kind,)*];

            /// Its share's key in `config.csv`.
            pub fn key(self) -> &'static str {
                match self {
                    $(Self::$kind => $key,)*
                }
            }
        }
    };
}

late_debts! {
    Wage => "statutory.wage_permille",
    Toll => "statutory.toll_permille",
    CompanyTax => "statutory.company_tax_permille",
    CompanyTaxRefund => "statutory.company_tax_refund_permille",
    SeveranceTax => "statutory.severance_tax_permille",
    Upkeep => "statutory.upkeep_permille",
    RouteFee => "statutory.route_fee_permille",
    AdvanceRefund => "statutory.advance_refund_permille",
    ShipperDamages => "statutory.shipper_damages_permille",
    ConsignorDamages => "statutory.consignor_damages_permille",
    PartnerCapital => "statutory.partner_capital_permille",
    InsuranceClaim => "statutory.insurance_claim_permille",
    Commission => "statutory.commission_permille",
}

/// Each kind's share of the base rate.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatutoryShares([Fx; LateDebt::ALL.len()]);

impl StatutoryShares {
    pub(super) const DEFAULT: Self = Self([Fx::ONE; LateDebt::ALL.len()]);
}

impl Index<LateDebt> for StatutoryShares {
    type Output = Fx;

    fn index(&self, kind: LateDebt) -> &Fx {
        &self.0[kind as usize]
    }
}

impl IndexMut<LateDebt> for StatutoryShares {
    fn index_mut(&mut self, kind: LateDebt) -> &mut Fx {
        &mut self.0[kind as usize]
    }
}

/// A share at its default stays out of the data hash.
pub(super) fn apply(c: &mut SimulationConfig, r: &mut Reader) -> Result<(), DataError> {
    for &kind in LateDebt::ALL {
        let (key, default) = (kind.key(), c.statutory_shares[kind]);
        let share = r.permille(key, default)?;
        if share < Fx::ZERO {
            return Err(DataError::Format(format!(
                "config.csv: {key} must be >= 0."
            )));
        }
        r.forget_default(key, share == default);
        c.statutory_shares[kind] = share;
    }
    Ok(())
}
