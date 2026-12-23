use super::*;
use crate::agents::intermediation::arrears::{collect_arrears, collect_operating_arrears};
use crate::agents::intermediation::hiring::pay_weekly_wages;
use crate::agents::merchants::exits::rig::{Solo, TURN};
use crate::agents::merchants::exits::BankruptcyCause;
use crate::agents::merchants::go_bankrupt_all;
use crate::agents::{GroupTable, IncomeTaxState};
use fes_core::Fx;
use DebtKind::{OwnRouteFee, OwnUpkeep, SeveranceTax, Tax, Toll, Wage};

#[test]
fn unpaid_upkeep_is_owed_with_its_week() {
    let mut solo = Solo::new(0);
    solo.run_merchants();
    assert_eq!(solo.debts(), [(OwnUpkeep, TURN, 10)]);
    assert_eq!(solo.age(), 0);
    let accrued = solo.world().journal.accruals().iter();
    let accrued: Vec<_> = accrued
        .filter(|entry| entry.payer == solo.debtor())
        .map(|entry| (entry.kind, entry.amount))
        .collect();
    assert_eq!(accrued, [(TransferKind::Wage, 10)]);
}

fn five_weeks_of_upkeep(coins: i64) -> Solo {
    (1..=5).fold(Solo::new(coins), |solo, age| solo.owes(OwnUpkeep, age, 10))
}

#[test]
fn a_row_that_can_pay_is_not_bankrupt() {
    let mut solo = five_weeks_of_upkeep(500);
    assert_eq!(solo.age(), 5);
    assert!(solo.is_bankrupt());
    solo.collect();
    assert_eq!((solo.cash(), solo.debts()), (450, vec![]));
    assert!(!solo.is_bankrupt());
}

#[test]
fn part_payment_takes_the_oldest_weeks() {
    let mut solo = five_weeks_of_upkeep(30);
    solo.collect();
    assert_eq!(solo.cash(), 0);
    let left: i64 = solo.debts().iter().map(|debt| debt.2).sum();
    assert_eq!((left, solo.age()), (20, 2));
    assert!(!solo.is_bankrupt());
}

#[test]
fn one_paid_week_does_not_reset_the_age() {
    let mut solo = Solo::new(10).owes(OwnUpkeep, 5, 20);
    // This week's upkeep is paid in the job, and nothing is left for the old debt.
    solo.run_merchants();
    assert_eq!(solo.cash(), 0);
    assert_eq!(solo.debts(), [(OwnUpkeep, TURN - 5, 20)]);
    assert_eq!(solo.age(), 5);
    assert!(solo.is_bankrupt());
}

#[test]
fn equal_ages_are_paid_by_rank() {
    let mut solo = Solo::new(15)
        .owes(OwnUpkeep, 2, 10)
        .owes(Tax, 2, 10)
        .owes(Wage, 2, 10);
    let treasury = Account::BankReserve(0);
    solo.table_mut().intermediation.debts[1].creditor = treasury;
    solo.collect();
    let week = TURN - 2;
    assert_eq!(solo.debts(), [(OwnUpkeep, week, 10), (Tax, week, 5)]);
}

#[test]
fn payroll_and_arrears_leave_an_own_account_debt_alone() {
    let mut solo = Solo::new(100)
        .owes(Wage, 3, 10)
        .owes(Toll, 3, 10)
        .owes(OwnRouteFee, 3, 10)
        .owes(DebtKind::EmployerUpkeep, 3, 10);
    let before = solo.debts();
    let ctx = solo.ctx();
    let (world, nodes) = (&mut ctx.world, ctx.services.get::<NodeTable>());
    pay_weekly_wages(world, nodes, 0);
    let mut budget = ExchangeBudget::take(world);
    let mut conversion = Conversion {
        budget: &mut budget,
        fee_rate: Fx::ZERO,
    };
    collect_arrears(world, nodes, &mut conversion);
    collect_operating_arrears(world, nodes, &mut conversion);
    budget.put_back(world);
    assert_eq!((solo.debts(), solo.cash()), (before, 100));
}

#[test]
fn a_shippers_toll_is_collected_aged_and_written_off() {
    let mut solo = Solo::new(4).owes_carriage_toll(5, 10);
    assert_eq!(solo.age(), 5);
    solo.collect();
    let arrears = |solo: &Solo| {
        let progress = &solo.world().get::<ContractTable>().carriage_progress[&7];
        let arrears = progress.toll_arrears.iter();
        let arrears = arrears.map(|arrear| (arrear.dispatch, arrear.debt.outstanding));
        arrears.collect::<Vec<_>>()
    };
    assert_eq!((solo.cash(), arrears(&solo)), (0, vec![(3, 6)]));
    assert!(solo.is_bankrupt());
    let owner = solo.owner as usize;
    solo.world_mut().get_mut::<GroupTable>().cash[owner] = 1_000_000;
    let households = solo.households();
    let row = solo.row as usize;
    go_bankrupt_all(solo.ctx(), [(row, BankruptcyCause::OwnDebt)]);
    assert!(solo.cash() > 0, "started again");
    assert_eq!(arrears(&solo), []);
    let lost = solo.world().journal.accruals().iter();
    let lost: Vec<_> = lost
        .filter(|entry| entry.kind == TransferKind::WriteOff)
        .map(|entry| (entry.payee, entry.amount))
        .collect();
    assert_eq!(lost, [(households, 6)]);
}

#[test]
fn severance_tax_keeps_the_opening_cash_reference() {
    let mut solo = Solo::new(24).owes(SeveranceTax, 1, 6);
    solo.table_mut().intermediation.debts[0].creditor = Account::BankReserve(0);
    let rows = solo.world().get::<AgentTable>().count();
    let taxes = solo.world_mut().get_mut::<IncomeTaxState>();
    taxes.merchant_start.resize(rows, 0);
    let start = |solo: &Solo| solo.world().get::<IncomeTaxState>().merchant_start[0];
    let before = start(&solo);
    solo.collect();
    assert_eq!((solo.cash(), solo.debts()), (18, vec![]));
    assert_eq!(start(&solo), before - 6);
}

/// Example 17: a former partner's debt to its company is paid as capital into it.
#[test]
fn a_debt_to_the_former_company_is_paid_last_of_its_week() {
    let mut solo = Solo::new(15).owes(OwnUpkeep, 1, 10);
    let owed = CapitalDebt {
        debtor: solo.debtor(),
        creditor: Account::Group(solo.owner),
        currency: solo.currency(),
        made: TURN - 1,
        taken_over: Some(TURN - 1),
        before_successor: false,
        outstanding: 40,
    };
    solo.table_mut().partnership.capital_debts.push(owed);
    assert_eq!(solo.age(), 1);
    solo.collect();
    let left = &solo
        .world()
        .get::<ContractTable>()
        .partnership
        .capital_debts;
    assert_eq!((left[0].outstanding, solo.debts()), (35, vec![]));
    let last = solo.world().journal.records().last().unwrap();
    assert_eq!(
        (last.payee, last.amount, last.kind),
        (Account::Group(solo.owner), 5, TransferKind::InternalFunding)
    );
}
