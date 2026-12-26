//! Statutory interest of late debts without an agreed rate (design 2026-12-26, 1.2 and 1.3): a
//! claim that grows by the week, no coin.
use super::{Debt, DebtKind};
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
    /// Debts of one kind between the same two parties bear the interest of their sum, rounded
    /// once; the oldest takes it. What the payment of a debt is booked on keeps them apart: its
    /// currency, the member and the dispatch it is tagged with.
    fn grow_summed<'d>(&self, debts: impl Iterator<Item = (Option<i32>, &'d mut Debt)>) {
        let key = |(dispatch, debt): &(Option<i32>, &mut Debt)| {
            let parties = (debt.debtor, debt.creditor, debt.currency);
            (debt.kind as u8, parties, debt.row, *dispatch)
        };
        let mut late: Vec<_> = debts
            .filter(|(_, debt)| debt.accrual_turn < self.week)
            .collect();
        late.sort_by_key(|debt| (key(debt), debt.1.accrual_turn));
        for summed in late.chunk_by_mut(|a, b| key(a) == key(b)) {
            let sum = summed.iter().map(|(_, debt)| debt.outstanding).sum();
            let oldest = &mut *summed[0].1;
            oldest.outstanding += self.interest(oldest.kind.statutory(), oldest.accrual_turn, sum);
        }
    }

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
    let (taxes, summed): (Vec<_>, Vec<_>) = table
        .intermediation
        .debts
        .iter_mut()
        .partition(|debt| debt.kind == DebtKind::Tax);
    for debt in taxes {
        let interest = late.interest(LateDebt::CompanyTax, debt.accrual_turn, debt.outstanding);
        table.company_tax.grow_arrear(debt, interest);
        debt.outstanding += interest;
    }
    let tolls = table.carriage_progress.values_mut();
    let tolls = tolls.flat_map(|progress| &mut progress.toll_arrears);
    let tolls = tolls.map(|arrear| (Some(arrear.dispatch), &mut arrear.debt));
    late.grow_summed(summed.into_iter().map(|debt| (None, debt)).chain(tolls));
    for claim in &mut table.custody.claims {
        let debt = &claim.debt;
        let open = claim.remaining();
        claim.debt.outstanding += late.interest(debt.kind.statutory(), debt.accrual_turn, open);
    }
    for debt in &mut table.partnership.capital_debts {
        let kind = LateDebt::PartnerCapital;
        debt.outstanding += late.interest(kind, debt.due_since(), debt.outstanding);
    }
    for (id, progress) in &mut table.carriage_progress {
        let Some(mut owed) = progress.late_liability else {
            continue;
        };
        let value = table.detailed_carriage[id].deadline_value.as_ref();
        let (damages, penalty) =
            table.intermediation.carriage[id].unpaid_liability(value, progress);
        let interest = |owed_now| late.interest(LateDebt::ShipperDamages, owed.since, owed_now);
        let damages = interest(damages + owed.damages_interest);
        let penalty = interest(penalty + owed.penalty_interest);
        owed.damages_interest += damages;
        owed.penalty_interest += penalty;
        progress.late_liability = Some(owed);
    }
    for terms in table.intermediation.agencies.values_mut() {
        if let Some(since) = terms.commission_since {
            let balance = &mut terms.commission_balance;
            *balance += late.interest(LateDebt::Commission, since, *balance);
        }
    }
}

#[cfg(test)]
mod tests;
