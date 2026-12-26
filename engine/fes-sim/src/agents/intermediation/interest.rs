//! Statutory interest of late debts without an agreed rate (design 2026-12-26, 1.2 and 1.3): a
//! claim that grows by the week, no coin.
use super::DebtKind;
use crate::agents::credit_system::BondRate;
use crate::agents::finance_system::base_rate;
use crate::agents::ContractTable;
use crate::world::WorldState;
use crate::SimClock;
use fes_data::{LateDebt, SimulationConfig};

impl DebtKind {
    /// The share of the base rate it bears while late; `None`: agreed free of interest.
    fn statutory(self) -> Option<LateDebt> {
        Some(match self {
            Self::Wage => LateDebt::Wage,
            Self::Toll => LateDebt::Toll,
            Self::Tax => LateDebt::CompanyTax,
            Self::TaxRefund => LateDebt::CompanyTaxRefund,
            Self::SeveranceTax => LateDebt::SeveranceTax,
            Self::EmployerUpkeep | Self::OwnUpkeep => LateDebt::Upkeep,
            Self::EmployerRouteFee | Self::OwnRouteFee => LateDebt::RouteFee,
            Self::AdvanceRefund => LateDebt::AdvanceRefund,
            Self::Shipper => LateDebt::ShipperDamages,
            Self::Consignor => LateDebt::ConsignorDamages,
            Self::Claim => LateDebt::InsuranceClaim,
            Self::SpinOff => return None,
        })
    }
}

/// The interest of the week that opens.
struct Late<'a> {
    config: &'a SimulationConfig,
    week: i32,
}

impl Late<'_> {
    fn interest(&self, kind: impl Into<Option<LateDebt>>, due_since: i32, owed: i64) -> i64 {
        match kind.into() {
            Some(kind) if due_since < self.week => {
                let rate = base_rate(self.config) * self.config.statutory_shares[kind];
                BondRate::agreed(rate).weekly(owed)
            }
            _ => 0,
        }
    }
}

/// Every debt left unpaid by an earlier week grows by one week of its rate. Runs once a week,
/// before anything collects.
pub(crate) fn grow_late_debts(world: &mut WorldState, config: &SimulationConfig) {
    let week = world.get::<SimClock>().turn;
    let Some(table) = world.try_get_mut::<ContractTable>() else {
        return;
    };
    let late = Late { config, week };
    let tolls = table.carriage_progress.values_mut();
    let tolls = tolls.flat_map(|progress| &mut progress.toll_arrears);
    let tolls = tolls.map(|arrear| &mut arrear.debt);
    for debt in table.intermediation.debts.iter_mut().chain(tolls) {
        let interest = late.interest(debt.kind.statutory(), debt.accrual_turn, debt.outstanding);
        table.company_tax.grow_arrear(debt, interest);
        debt.outstanding += interest;
    }
    for claim in &mut table.custody.claims {
        let debt = &claim.debt;
        let open = claim.remaining();
        claim.debt.outstanding += late.interest(debt.kind.statutory(), debt.accrual_turn, open);
    }
    for debt in &mut table.partnership.capital_debts {
        let kind = LateDebt::PartnerCapital;
        debt.outstanding += late.interest(kind, debt.due_since(), debt.outstanding);
    }
}

#[cfg(test)]
mod tests;
