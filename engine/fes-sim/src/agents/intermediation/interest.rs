//! Statutory interest of late debts without an agreed rate (design 2026-12-26, 1.2 and 1.3): a
//! claim that grows by the week, no coin.
use super::{Debt, DebtKind};
use crate::agents::companies::bankrupt_companies;
use crate::agents::credit_system::BondRate;
use crate::agents::finance_system::base_rate;
use crate::agents::ContractTable;
use crate::stats::Account;
use crate::world::WorldState;
use crate::SimClock;
use fes_core::Fx;
use fes_data::{LateDebt, SimulationConfig};

/// The largest amount interest lets one debt reach, and the largest a save may hold of one: its
/// value in another currency and the sums of a debtor's debts have room above it.
pub(crate) const MOST_OWED: i64 = i64::MAX >> Fx::FRACTION_BITS;

/// Whether a saved amount can be the open part of a debt.
pub(crate) fn owable(coins: i64) -> bool {
    (1..=MOST_OWED).contains(&coins)
}

fn grown(owed: i64, interest: i64) -> i64 {
    owed.saturating_add(interest).min(MOST_OWED.max(owed))
}

impl DebtKind {
    /// The share of the base rate it bears while late; `None`: agreed free of interest.
    fn statutory(self) -> Option<LateDebt> {
        Some(match self {
            Self::Wage => LateDebt::Wage,
            Self::Toll => LateDebt::Toll,
            Self::Tax | Self::AnnualTax => LateDebt::CompanyTax,
            Self::TaxRefund => LateDebt::CompanyTaxRefund,
            Self::SeveranceTax => LateDebt::SeveranceTax,
            Self::EmployerUpkeep | Self::OwnUpkeep => LateDebt::Upkeep,
            Self::EmployerRouteFee | Self::OwnRouteFee => LateDebt::RouteFee,
            Self::AdvanceRefund => LateDebt::AdvanceRefund,
            Self::Shipper => LateDebt::ShipperDamages,
            Self::Consignor => LateDebt::ConsignorDamages,
            Self::Claim => LateDebt::InsuranceClaim,
            Self::Commission => LateDebt::Commission,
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
            let owed = summed.iter().map(|(_, debt)| debt.outstanding);
            let sum = owed.fold(0, i64::saturating_add);
            let oldest = &mut *summed[0].1;
            let interest = self.interest(oldest.kind.statutory(), oldest.accrual_turn, sum);
            oldest.outstanding = grown(oldest.outstanding, interest);
        }
    }

    fn interest(&self, kind: impl Into<Option<LateDebt>>, due_since: i32, owed: i64) -> i64 {
        match kind.into() {
            Some(kind) if due_since < self.week => {
                let rate = base_rate(self.config) * self.config.statutory_shares[kind];
                BondRate::agreed(rate).weekly(owed.min(MOST_OWED))
            }
            _ => 0,
        }
    }

    /// The interest that has run up on `principal`, with that of this week.
    fn run_up(&self, kind: LateDebt, since: i32, (principal, interest): (i64, i64)) -> i64 {
        let owed = principal.saturating_add(interest);
        grown(owed, self.interest(kind, since, owed)) - principal
    }
}

/// Every debt left unpaid by an earlier week grows by one week of its rate. Runs once a week,
/// before anything collects. What a bankrupt company owes stands still.
pub(crate) fn grow_late_debts(world: &mut WorldState, config: &SimulationConfig) {
    let week = world.get::<SimClock>().turn;
    let bankrupt = bankrupt_companies(world);
    let grows = |debtor| !matches!(debtor, Account::Group(group) if bankrupt.contains(&group));
    let Some(table) = world.try_get_mut::<ContractTable>() else {
        return;
    };
    let late = Late { config, week };
    let (taxes, summed): (Vec<_>, Vec<_>) = table
        .intermediation
        .debts
        .iter_mut()
        .filter(|debt| grows(debt.debtor))
        .partition(|debt| debt.kind.collection_kind() == DebtKind::Tax);
    let tax_balance = |turn, owed| grown(owed, late.interest(LateDebt::CompanyTax, turn, owed));
    for debt in taxes {
        debt.outstanding = tax_balance(debt.accrual_turn, debt.outstanding);
    }
    table.company_tax.grow_arrears(|group, turn, owed| {
        if bankrupt.contains(&group) {
            owed
        } else {
            tax_balance(turn, owed)
        }
    });
    let tolls = table.carriage_progress.values_mut();
    let tolls = tolls.flat_map(|progress| &mut progress.toll_arrears);
    let tolls = tolls.map(|arrear| (Some(arrear.dispatch), &mut arrear.debt));
    let tolls = tolls.filter(|(_, debt)| grows(debt.debtor));
    late.grow_summed(summed.into_iter().map(|debt| (None, debt)).chain(tolls));
    let claims = table.custody.claims.iter_mut();
    for claim in claims.filter(|claim| grows(claim.debt.debtor)) {
        let debt = &claim.debt;
        let interest = late.interest(debt.kind.statutory(), debt.accrual_turn, claim.remaining());
        claim.debt.outstanding = grown(debt.outstanding, interest);
    }
    let debts = table.partnership.capital_debts.iter_mut();
    for debt in debts.filter(|debt| grows(debt.debtor)) {
        let kind = LateDebt::PartnerCapital;
        let interest = late.interest(kind, debt.due_since(), debt.outstanding);
        debt.outstanding = grown(debt.outstanding, interest);
    }
    for (id, progress) in &mut table.carriage_progress {
        let Some(mut owed) = progress.late_liability else {
            continue;
        };
        let terms = &table.intermediation.carriage[id];
        if !grows(terms.carrier) {
            continue;
        }
        let value = table.detailed_carriage[id].deadline_value.as_ref();
        let (damages, penalty) = terms.unpaid_liability(value, progress);
        let run_up = |due| late.run_up(LateDebt::ShipperDamages, owed.since, due);
        let damages = run_up((damages, owed.damages_interest));
        let penalty = run_up((penalty, owed.penalty_interest));
        (owed.damages_interest, owed.penalty_interest) = (damages, penalty);
        progress.late_liability = Some(owed);
    }
}

#[cfg(test)]
mod tests;
