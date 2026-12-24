use super::super::figures::RowFigures;
use super::super::quarter::settle_members;
use super::super::rig::{Firm, OPENING};
use super::*;
use crate::agents::bank_npc::merchant_borrower;
use crate::agents::groups::KIND_COMPANY;
use crate::agents::intermediation::custody::ClaimCause;
use crate::agents::intermediation::hiring::lifecycle::release;
use crate::agents::intermediation::tax::TaxEntryKind;
use crate::agents::intermediation::{CarriageIntake, CarriageProgress, DebtKind};
use crate::agents::merchants::exits::liquidation::settle_bankruptcy;
use crate::agents::merchants::exits::own_debts::{collect_own_debts, oldest_age};
use crate::agents::merchants::exits::{list_bankrupts, BankruptcyCause};
use crate::agents::{AgentTable, GroupTable, NpcLoanTable};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::stats::TransferKind;
use crate::world::NodeBanks;
use crate::SimClock;
use std::collections::BTreeMap;

pub(in super::super) fn leave(firm: &mut Firm, row: usize) -> Leaving {
    let (company, row) = (firm.company, firm.rows[row]);
    settle_leaving(firm.ctx_mut(), company, row)
}

/// The whole exit of a forced member, without a receiver of its own.
pub(in super::super) fn dismiss(firm: &mut Firm, row: usize) {
    let (company, row) = (firm.company, firm.rows[row]);
    assert!(release(firm.ctx_mut(), row, company, None, true, false).unwrap());
}

pub(in super::super) fn member(firm: &Firm, row: usize) -> Account {
    Account::Merchant(firm.rows[row])
}

pub(in super::super) fn debts_of(firm: &Firm, debtor: Account) -> Vec<(DebtKind, i64)> {
    let debts = firm.table().intermediation.debts.iter();
    let own = debts.filter(|debt| debt.debtor == debtor);
    own.map(|debt| (debt.kind, debt.outstanding)).collect()
}

pub(in super::super) fn capital_of(firm: &Firm, debtor: Account) -> Vec<(i64, Account)> {
    let debts = firm.table().partnership.capital_debts.iter();
    let own = debts.filter(|debt| debt.debtor == debtor);
    own.map(|debt| (debt.outstanding, debt.creditor)).collect()
}

fn taken(firm: &Firm, row: usize) -> i64 {
    let debts = debts_of(firm, member(firm, row));
    debts.iter().map(|(_, coins)| coins).sum()
}

fn equity(firm: &Firm) -> i64 {
    firm.figures().equity()
}

/// Two partners who paid in 100 each, without coins.
fn pair() -> Firm {
    Firm::trading().partner(0, 100, 0, 0).partner(0, 100, 0, 0)
}

#[test]
fn example_6_a_dismissed_partner_bears_its_own_loss() {
    let mut firm = Firm::trading()
        .partner(30, 165, 230, 40)
        .partner(100, 165, 100, 0)
        .lots(0, 70);
    settle_members(firm.ctx_mut());
    let total = firm.total_coins();
    let left = leave(&mut firm, 0);
    assert_eq!(
        (left.excess, firm.cash(0), firm.assets(0).lots),
        (0, 30, 70)
    );
    assert_eq!((equity(&firm), firm.total_coins()), (100, total));
}

#[test]
fn example_8_the_first_leaver_takes_over_wages() {
    let mut firm = Firm::trading()
        .partner(0, 300, 50, 0)
        .cart(50)
        .partner(0, 100, 30, 0)
        .cart(30)
        .wages(200)
        .owes(DebtKind::Tax, Account::BankReserve(0), 40);
    for debt in &mut firm.table_mut().intermediation.debts {
        debt.accrual_turn = OPENING - 13;
    }
    settle_members(firm.ctx_mut());
    dismiss(&mut firm, 0);
    let company = Account::Group(firm.company);
    assert_eq!(debts_of(&firm, member(&firm, 0)), [(DebtKind::Wage, 170)]);
    let rest = [(DebtKind::Wage, 30), (DebtKind::Tax, 40)];
    assert_eq!(debts_of(&firm, company), rest);
    assert_eq!(oldest_age(firm.world(), firm.rows[0]), 13);
    assert!(capital_of(&firm, member(&firm, 0)).is_empty());
    assert!(firm.reload().save() == firm.sim.save());
}

#[test]
fn example_10_a_leaver_is_paid_its_part() {
    let mut firm = Firm::trading()
        .company_coins(100)
        .partner(100, 100, 0, 300)
        .partner(100, 100, 100, 0);
    let total = firm.total_coins();
    leave(&mut firm, 1);
    let coins = (firm.company_cash(), firm.cash(0), firm.cash(1));
    assert_eq!((coins, firm.total_coins()), ((100, 100, 100), total));
}

#[test]
fn example_11_each_bears_the_same() {
    let mut firm = Firm::trading()
        .partner(0, 180, 0, 0)
        .partner(0, 100, 0, 0)
        .wages(120);
    let first = firm.rows[0];
    let stakes = &mut firm.table_mut().partnership.stakes;
    stakes.get_mut(&first).unwrap().base = 100;
    leave(&mut firm, 0);
    leave(&mut firm, 1);
    assert_eq!((taken(&firm, 0), taken(&firm, 1)), (20, 100));
}

#[test]
fn example_12_f_is_not_paid_twice() {
    let mut firm = Firm::trading().hire(60, 0, 100).cart(100);
    let row = firm.rows[0];
    let accounts = &mut firm.table_mut().partnership.accounts;
    accounts.get_mut(&row).unwrap().held = 40;
    let left = leave(&mut firm, 0);
    let assets = firm.assets(0);
    assert_eq!((left.excess, firm.company_cash()), (0, 60));
    assert_eq!(
        (assets.coins, assets.vehicle, assets.own_debts),
        (0, 100, 0)
    );
    let book = &firm.table().partnership;
    assert!(!book.accounts.contains_key(&row) && book.capital_debts.is_empty());
}

#[test]
fn example_14_a_deposit_is_not_paid_to_a_leaver() {
    let mut firm = Firm::trading()
        .company_coins(80)
        .partner(0, 100, 0, 0)
        .partner(0, 100, 200, 0)
        .lots(1, 200);
    firm.deposit(80);
    leave(&mut firm, 0);
    let owed = capital_of(&firm, Account::Group(firm.company));
    assert_eq!(owed, [(100, member(&firm, 0))]);
    assert_eq!((firm.company_cash(), equity(&firm)), (80, 100));
}

#[test]
fn a_debt_tagged_with_another_row_shows_no_profit() {
    let road = Account::BankReserve(0);
    let mut firm = Firm::trading()
        .partner(0, 100, 100, 0)
        .cart(100)
        .partner(150, 100, 100, 50)
        .owes(DebtKind::EmployerRouteFee, road, 250);
    let stayer = firm.rows[1];
    firm.table_mut().intermediation.debts[0].row = Some(stayer);
    let figures = |firm: &Firm| {
        let (account, assets) = (firm.account(1), &firm.assets(1));
        let row = RowFigures { account, assets };
        (row.profit(), row.own_left())
    };
    let (before, capital) = (figures(&firm), firm.account(1).capital);
    leave(&mut firm, 0);
    let share = taken(&firm, 0);
    assert!(share > 0);
    assert_eq!(figures(&firm), before);
    assert_eq!(firm.account(1).capital, capital + share);
}

#[test]
fn a_leaver_with_a_loan_gives_no_lots() {
    for (loan, given) in [(0, 10), (20, 0)] {
        let mut firm = Firm::trading()
            .partner(0, 100, 0, 0)
            .shelf(10, 10, 10)
            .partner(0, 100, 0, 0)
            .wages(300);
        let (row, home) = (firm.rows[0], firm.world().get::<AgentTable>().home[0]);
        if loan > 0 {
            let nation = firm.ctx().services.get::<NodeBanks>();
            let nation = nation.nation_of(firm.nodes(), home);
            let loans = firm.world_mut().get_mut::<NpcLoanTable>();
            loans.add(merchant_borrower(row), nation, loan, 10);
        }
        let left = leave(&mut firm, 0);
        assert_eq!(firm.shelf_units(Account::Group(firm.company)), given);
        assert_eq!(firm.shelf_units(member(&firm, 0)), 10 - given);
        assert_eq!(left.excess, 0);
        assert!(taken(&firm, 0) > 0);
    }
}

#[test]
fn a_leaving_across_currencies_conserves_both() {
    let (firm, currencies) = Firm::abroad(200, 300, 100);
    let mut firm = firm.partner(100, 300, 100, 0);
    settle_members(firm.ctx_mut());
    let before = firm.by_currency(currencies);
    let (company, row) = (firm.company, firm.rows[0]);
    return_capital(firm.ctx_mut(), company, row);
    let due = entitlement(firm.ctx(), company, row);
    assert!(due > firm.cash(0));
    leave(&mut firm, 0);
    assert_eq!(firm.by_currency(currencies), before);
    assert_eq!(firm.cash(0), due);
    assert!(firm.table().partnership.capital_debts.is_empty());
}

#[test]
fn dead_stock_buys_nothing() {
    let mut firm = Firm::trading()
        .partner(0, 100, 0, 0)
        .shelf(9, 10, 0)
        .partner(0, 100, 0, 0)
        .wages(100);
    let left = leave(&mut firm, 0);
    assert_eq!(firm.shelf_units(Account::Group(firm.company)), 0);
    assert_eq!((left.excess, left.holding, taken(&firm, 0)), (0, -50, 50));
}

#[test]
fn a_leaver_bears_tax_not_yet_assessed() {
    let paid = |tax| {
        let mut firm = pair().company_coins(200);
        if tax > 0 {
            firm.tax_due(tax);
        }
        leave(&mut firm, 0);
        firm.cash(0)
    };
    assert_eq!((paid(0), paid(20)), (100, 90));
}

#[test]
fn a_split_debt_keeps_its_sum_week_and_row() {
    let road = Account::BankReserve(0);
    let mut firm = pair()
        .wages(70)
        .owes(DebtKind::EmployerRouteFee, road, 31)
        .owes(DebtKind::EmployerRouteFee, road, 99);
    let stayer = firm.rows[1];
    let debts = &mut firm.table_mut().intermediation.debts;
    debts[1].accrual_turn = OPENING - 9;
    debts[2].row = Some(stayer);
    let sums = |firm: &Firm| {
        let mut sums = BTreeMap::new();
        for debt in &firm.table().intermediation.debts {
            let key = (debt.accrual_turn, debt.row, debt.creditor, debt.currency);
            *sums.entry(key).or_insert(0) += debt.outstanding;
        }
        sums
    };
    let before = sums(&firm);
    leave(&mut firm, 0);
    assert_eq!(sums(&firm), before);
    // The oldest of the rank first: 70 of wages, then 30 of the 31.
    let own = [(DebtKind::Wage, 70), (DebtKind::EmployerRouteFee, 30)];
    assert_eq!(debts_of(&firm, member(&firm, 0)), own);
}

/// It owes 90 of the 100 it holds. The group that takes it in pays them, else they are severance.
#[test]
fn a_severance_is_owed_on_the_excess_only() {
    for (purse, price) in [(1000, 90), (0, 0)] {
        let mut firm = Firm::trading()
            .partner(0, 100, 0, 0)
            .cart(100)
            .partner(0, 100, 0, 0);
        firm.deposit(80);
        firm.world_mut().get_mut::<GroupTable>().cash.fill(purse);
        let mut firm = firm.company_coins(0);
        firm.tax_period();
        dismiss(&mut firm, 0);
        let company = Account::Group(firm.company);
        let entries = firm.table().company_tax.accruals().iter();
        let awards = entries
            .filter(|entry| entry.actor == company && entry.kind == TaxEntryKind::Severance)
            .map(|entry| entry.amount.raw());
        let award: i128 = awards.sum();
        assert_eq!(firm.company_cash(), price);
        assert_eq!(award, TaxAmount::from_coins(90 - price).raw());
    }
}

#[derive(Clone, Copy)]
pub(in super::super) enum Spent {
    Deposit,
    TaxDue,
}

/// Example 17: the company has spent 80 it still owes, and the first partner has left.
pub(in super::super) fn deficit(spent: Spent) -> Firm {
    let mut firm = pair();
    match spent {
        Spent::Deposit => firm.deposit(80),
        Spent::TaxDue => firm.tax_due(80),
    }
    let parts = firm.figures().parts(&firm.stakes());
    assert_eq!((equity(&firm), parts), (-80, vec![-40, -40]));
    dismiss(&mut firm, 0);
    firm
}

fn worth_of_the_last(firm: &Firm) -> i64 {
    firm.figures().parts(&firm.stakes())[0]
}

#[test]
fn example_17_a_leaver_owes_its_deficit() {
    for spent in [Spent::Deposit, Spent::TaxDue] {
        let firm = deficit(spent);
        let company = Account::Group(firm.company);
        assert_eq!(debts_of(&firm, member(&firm, 0)), []);
        assert_eq!(capital_of(&firm, member(&firm, 0)), [(40, company)]);
        assert_eq!((firm.cash(0), firm.company_cash()), (0, 0));
        assert_eq!((equity(&firm), worth_of_the_last(&firm)), (-40, -40));
        if matches!(spent, Spent::Deposit) {
            assert!(firm.reload().save() == firm.sim.save());
        }
    }
}

#[test]
fn example_17_the_leaver_earns_and_pays() {
    let mut firm = deficit(Spent::Deposit);
    let row = firm.rows[0] as usize;
    firm.world_mut().get_mut::<AgentTable>().cash[row] = 40;
    let mut budget = ExchangeBudget::take(firm.world_mut());
    collect_own_debts(firm.ctx_mut(), &mut budget);
    budget.put_back(firm.world_mut());
    assert_eq!((firm.cash(0), firm.company_cash()), (0, 40));
    assert!(capital_of(&firm, member(&firm, 0)).is_empty());
    assert_eq!(equity(&firm), -40);
}

#[test]
fn example_17_the_leaver_goes_bankrupt() {
    let mut firm = deficit(Spent::Deposit);
    let row = firm.rows[0];
    assert_eq!(oldest_age(firm.world(), row), 0);
    let weeks = firm.config().merchant_bankrupt_weeks;
    firm.world_mut().get_mut::<SimClock>().turn += weeks;
    let bankrupts = list_bankrupts(firm.ctx());
    assert_eq!(bankrupts, [(row, BankruptcyCause::OwnDebt)]);
    settle_bankruptcy(firm.ctx_mut(), row, false);
    let lost = firm.world().journal.accruals().iter();
    let company = Account::Group(firm.company);
    let lost = lost.filter(|loss| loss.kind == TransferKind::WriteOff && loss.payee == company);
    assert_eq!(lost.map(|loss| loss.amount).sum::<i64>(), 40);
    assert_eq!((equity(&firm), worth_of_the_last(&firm)), (-80, -80));
}

#[test]
fn a_leaver_sells_what_it_holds_and_owes_the_rest() {
    for (deposit, sold, short) in [(80, 90, vec![]), (280, 100, vec![90])] {
        let mut firm = Firm::trading()
            .partner(0, 100, 0, 0)
            .cart(100)
            .partner(0, 100, 0, 0);
        firm.deposit(deposit);
        let left = leave(&mut firm, 0);
        let owed = capital_of(&firm, member(&firm, 0)).into_iter();
        let owed: Vec<_> = owed.map(|(coins, _)| coins).collect();
        assert_eq!((left.sold(), owed), (sold, short));
        assert_eq!(left.sold_part(1000), i128::from(sold * 10));
    }
}

#[test]
fn a_leaver_pays_with_part_of_a_lot() {
    let mut firm = Firm::trading()
        .partner(0, 100, 50, 50)
        .shelf(10, 10, 10)
        .partner(0, 100, 50, 0)
        .lots(1, 50)
        .wages(50);
    let company = Account::Group(firm.company);
    leave(&mut firm, 0);
    assert_eq!((firm.shelf_units(company), taken(&firm, 0)), (2, 5));
    let basis = |owner| -> i64 {
        let lots = firm.world().get::<MarketStore>().titled_lots();
        let own = lots.filter(|(_, lot)| lot.owner == owner);
        own.map(|(_, lot)| lot.basis.unwrap().book).sum()
    };
    assert_eq!((basis(company), basis(member(&firm, 0))), (20, 80));
}

#[test]
fn own_capital_in_lots_stays_with_the_leaver() {
    let mut firm = Firm::trading()
        .partner(0, 100, 0, 70)
        .shelf(7, 10, 10)
        .partner(0, 100, 0, 0);
    let left = leave(&mut firm, 0);
    assert_eq!((left.excess, left.holding, firm.cash(0)), (0, 70, 0));
    assert_eq!(
        (firm.shelf_units(member(&firm, 0)), taken(&firm, 0)),
        (7, 0)
    );
}

#[test]
fn a_declined_release_changes_nothing() {
    let mut firm = Firm::trading()
        .partner(20, 100, 20, 0)
        .partner(0, 100, 0, 0)
        .wages(300);
    let (row, company, home) = (
        firm.rows[0],
        firm.company,
        firm.world().get::<AgentTable>().home[0],
    );
    let groups = firm.world_mut().get_mut::<GroupTable>();
    let receiver = groups.add(KIND_COMPANY, home, -1, 0, false);
    let before = firm.sim.save();
    let target = Some(receiver);
    assert!(!release(firm.ctx_mut(), row, company, target, false, false).unwrap());
    assert!(firm.sim.save() == before);
    assert!(release(firm.ctx_mut(), row, company, target, true, false).unwrap());
    assert!(firm.sim.save() != before);
}

#[test]
fn a_client_claim_passes_without_a_write_off() {
    let mut firm = Firm::trading()
        .partner(0, 100, 0, 0)
        .cart(100)
        .partner(0, 100, 0, 0);
    let claim = Debt {
        debtor: Account::Group(firm.company),
        creditor: Account::BankReserve(0),
        currency: firm.currency(),
        kind: DebtKind::Shipper,
        accrual_turn: OPENING - 1,
        row: Some(firm.rows[0]),
        outstanding: 15,
    };
    let custody = &mut firm.table_mut().custody;
    custody.add_claim(0, ClaimCause::Damages, claim);
    let progress = &mut firm.table_mut().carriage_progress;
    progress.insert(0, CarriageProgress::new(CarriageIntake::MarketShelf, 0, 0));
    leave(&mut firm, 0);
    let claim = &firm.table().custody.claims[0];
    assert_eq!((claim.passed, claim.written_off), (15, 0));
    assert_eq!(debts_of(&firm, member(&firm, 0)), [(DebtKind::Shipper, 15)]);
    assert_eq!(firm.figures().debts, 0);
}

#[test]
fn a_debt_of_the_company_to_the_leaver_is_set_off() {
    let mut firm = pair().wages(100);
    let (row, currency) = (firm.rows[0], firm.currency());
    let older = CapitalDebt {
        debtor: Account::Group(firm.company),
        creditor: Account::Merchant(row),
        currency,
        made: OPENING - 13,
        taken_over: None,
        before_successor: false,
        outstanding: 30,
    };
    firm.table_mut().partnership.capital_debts.push(older);
    leave(&mut firm, 0);
    // C = 100 - 165: 30 are set off, 35 of the wages pass.
    assert!(firm.table().partnership.capital_debts.is_empty());
    assert_eq!(taken(&firm, 0), 35);
}

#[test]
fn a_capital_debt_taken_over_is_due_from_now() {
    let mut firm = pair();
    let former = Account::Merchant(firm.next_row());
    let older = CapitalDebt {
        debtor: Account::Group(firm.company),
        creditor: former,
        currency: firm.currency(),
        made: OPENING - 13,
        taken_over: None,
        before_successor: false,
        outstanding: 100,
    };
    firm.table_mut().partnership.capital_debts.push(older);
    leave(&mut firm, 0);
    let company = Account::Group(firm.company);
    assert_eq!(capital_of(&firm, company), [(50, former)]);
    assert_eq!(capital_of(&firm, member(&firm, 0)), [(50, former)]);
    let passed = &firm.table().partnership.capital_debts[1];
    assert_eq!(
        (passed.made, passed.taken_over),
        (OPENING - 13, Some(OPENING))
    );
}
