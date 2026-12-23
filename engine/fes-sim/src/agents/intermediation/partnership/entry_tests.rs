use super::super::figures::RowFigures;
use super::super::rig::Firm;
use super::*;
use crate::agents::bank_npc::merchant_borrower;
use crate::agents::groups::{KIND_COMPANY, KIND_PRIVATE_ENTERPRISE};
use crate::agents::NpcLoanTable;

/// A company without members and a row beside it with `coins`, a bank loan and goods at cost.
fn beside(coins: i64, loan: i64, goods: i64) -> (Firm, i32) {
    let mut firm = Firm::trading().hire(coins, 0, 0);
    if goods > 0 {
        firm = firm.lots(0, goods);
    }
    let row = firm.rows[0];
    let home = firm.world().get::<AgentTable>().home[row as usize];
    leave_book(firm.world_mut(), row);
    let world = firm.world_mut();
    let own = (world.get_mut::<GroupTable>()).add(KIND_PRIVATE_ENTERPRISE, home, -1, 0, false);
    world.get_mut::<AgentTable>().group[row as usize] = own;
    if loan > 0 {
        let loans = world.get_mut::<NpcLoanTable>();
        loans.add(merchant_borrower(row), 0, loan, 0);
    }
    (firm, row)
}

fn found(coins: i64, loan: i64, goods: i64) -> Firm {
    let (mut firm, row) = beside(coins, loan, goods);
    let company = firm.company;
    let brought = brought(firm.ctx(), row);
    firm.world_mut().get_mut::<AgentTable>().group[row as usize] = company;
    found_partner(firm.ctx_mut(), row, company, brought);
    firm
}

fn profit(firm: &Firm) -> i64 {
    let (account, assets) = (firm.account(0), &firm.assets(0));
    RowFigures { account, assets }.profit()
}

#[test]
fn example_3_cargo_counts_as_stake_and_capital() {
    let firm = found(10, 0, 90);
    let account = firm.account(0);
    let figures = (firm.stake(0).stake, account.capital, account.own);
    assert_eq!(figures, (100, 100, 0));
}

#[test]
fn example_3_an_old_loan_lowers_both() {
    let mut firm = found(100, 60, 0);
    let entry = (firm.stake(0).stake, firm.account(0).capital, profit(&firm));
    assert_eq!(entry, (40, 40, 0));
    let row = firm.rows[0] as usize;
    let world = firm.world_mut();
    world.get_mut::<AgentTable>().cash[row] -= 60;
    let loans = world.get_mut::<NpcLoanTable>();
    let last = loans.balance.len() - 1;
    loans.balance[last] = 0;
    assert_eq!(profit(&firm), 0);
}

#[test]
fn a_paid_hire_has_an_account_and_no_stake() {
    let (mut firm, row) = beside(30, 0, 50);
    let company = firm.company;
    firm.world_mut().get_mut::<AgentTable>().group[row as usize] = company;
    enter_hire(firm.ctx_mut(), row, company);
    assert_eq!(firm.account(0).capital, 80);
    assert!(!firm.table().partnership.stakes.contains_key(&row));
}

#[test]
fn a_row_with_negative_worth_is_refused() {
    let (mut firm, row) = beside(10, 60, 0);
    assert!(!brings_something(firm.ctx(), row) && !may_enter(firm.ctx(), row, firm.company));
    // A direct hire owes nobody a stake.
    let company = firm.company as usize;
    firm.world_mut().get_mut::<GroupTable>().kind[company] = KIND_COMPANY;
    assert!(may_enter(firm.ctx(), row, firm.company));
}

#[test]
fn a_new_company_is_unlimited_and_closed() {
    let firm = found(100, 0, 0);
    let form = firm.table().partnership.forms[&firm.company];
    assert_eq!(
        (form, firm.stake(0).liability),
        (StakeForm::Closed, Liability::Unlimited)
    );
    assert_eq!(firm.figures().gain(&firm.stakes()), 0);
}

#[test]
fn leaving_ends_the_account_and_the_stake() {
    let mut firm = found(100, 0, 0);
    let row = firm.rows[0];
    leave_book(firm.world_mut(), row);
    let book = &firm.table().partnership;
    assert!(book.accounts.is_empty() && book.stakes.is_empty());
}
