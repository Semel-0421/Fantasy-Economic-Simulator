//! Bank loans and bills of a merchant row: when they end in bankruptcy, and which rows get no new
//! ones (merchant exits, design 6.1 and 7).
use super::dormancy::rests;
use super::{own_debts, BankruptcyCause};
use crate::agents::bank_npc::merchant_of;
use crate::agents::{BillRoom, ContractTable, NpcLoanTable};
use crate::stats::Account;
use crate::world::WorldState;
use crate::SimClock;
use fes_data::SimulationConfig;
use std::collections::BTreeMap;

/// The rows whose loan or recourse bill is unpaid past its limit. A loan goes before a bill.
pub(crate) fn overdue_rows(
    world: &WorldState,
    config: &SimulationConfig,
) -> BTreeMap<i32, BankruptcyCause> {
    let limits = &config.merchant_exits;
    let turn = world.get::<SimClock>().turn;
    let mut overdue = BTreeMap::new();
    for bill in &world.get::<BillRoom>().secured {
        if let Account::Merchant(row) = bill.borrower {
            if bill.recourse && turn - bill.due > limits.bill_default_weeks {
                overdue.insert(row, BankruptcyCause::Bill);
            }
        }
    }
    let loans = world.get::<NpcLoanTable>();
    for (&borrower, &weeks) in loans.borrower.iter().zip(&loans.overdue_weeks) {
        if let Some(row) = merchant_of(borrower).filter(|_| weeks > limits.loan_default_weeks) {
            overdue.insert(row, BankruptcyCause::Loan);
        }
    }
    overdue
}

/// The rows that get no new loan or bill: bankrupt by the next list, resting, or within the wait
/// after a lost loan or bill.
pub(crate) struct Refusals {
    ages: Vec<i32>,
    overdue: BTreeMap<i32, BankruptcyCause>,
    age_limit: i32,
    wait: i32,
}

impl Refusals {
    pub fn of(world: &WorldState, config: &SimulationConfig) -> Self {
        Self {
            ages: own_debts::debt_ages(world),
            overdue: overdue_rows(world, config),
            age_limit: config.merchant_bankrupt_weeks,
            wait: config.merchant_exits.loan_wait_weeks,
        }
    }

    pub fn contain(&self, world: &WorldState, row: i32) -> bool {
        let age = self.ages[row as usize];
        let rows = &world.get::<ContractTable>().exits.rows;
        let lost = rows.get(&row).and_then(|record| record.credit_lost_week);
        let turn = world.get::<SimClock>().turn;
        age > 0 && age >= self.age_limit
            || self.overdue.contains_key(&row)
            || lost.is_some_and(|week| turn - week < self.wait)
            || rests(world, row)
    }
}

pub(crate) fn may_take_credit(world: &WorldState, config: &SimulationConfig, row: i32) -> bool {
    !Refusals::of(world, config).contain(world, row)
}

/// A lender lost coins on the row. The week stays with it through restart, hire and transfer.
pub(crate) fn note_credit_loss(world: &mut WorldState, row: i32) {
    let turn = world.get::<SimClock>().turn;
    let rows = &mut world.get_mut::<ContractTable>().exits.rows;
    rows.entry(row).or_default().credit_lost_week = Some(turn);
}

#[cfg(test)]
mod tests;
