use super::assets::{company_figures, row_assets};
use super::figures::RowFigures;
use super::rig::{Firm, OPENING};
use super::CapitalDebt;
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::requests::{NewRequest, Poster, RequestBoard};
use crate::stats::Account;
use crate::testing::requests::post_funded;
use fes_core::QualityGrade;

/// (loss, own capital left, profit) of a row.
fn figures(firm: &Firm, row: usize) -> (i64, i64, i64) {
    let (account, assets) = (firm.account(row), &firm.assets(row));
    let figures = RowFigures { account, assets };
    (figures.loss(), figures.own_left(), figures.profit())
}

#[test]
fn example_6_loss_and_equity() {
    let firm = Firm::trading()
        .partner(30, 165, 230, 40)
        .partner(100, 165, 100, 0)
        .lots(0, 70);
    let (loss, own_left, _) = figures(&firm, 0);
    assert_eq!((loss, own_left), (130, 0));
    let company = firm.figures();
    let stakes = firm.stakes();
    assert_eq!((company.equity(), company.gain(&stakes)), (200, -130));
    assert_eq!(company.parts(&stakes), [100, 100]);
}

#[test]
fn example_6_goods_are_not_a_loss() {
    let firm = Firm::trading().partner(60, 300, 300, 0).lots(0, 250);
    assert_eq!(figures(&firm, 0).0, -10);
}

#[test]
fn example_10_a_trading_loss_falls_on_the_own_capital_first() {
    let firm = Firm::trading().partner(100, 100, 0, 300);
    assert_eq!(figures(&firm, 0).1, 100);
}

#[test]
fn example_11_a_deficit_is_shared_by_the_first_stake() {
    let mut firm = Firm::trading()
        .partner(0, 100, 0, 0)
        .partner(0, 100, 0, 0)
        .wages(120);
    let first = firm.rows[0];
    let book = &mut firm.table_mut().partnership;
    book.stakes.get_mut(&first).unwrap().stake = 180;
    let company = firm.figures();
    assert_eq!(company.equity(), -120);
    assert_eq!(company.parts(&firm.stakes()), [-20, -100]);
}

#[test]
fn dead_stock_counts_at_its_market_value() {
    let firm = Firm::trading().partner(0, 100, 0, 0).lots_worth(0, 90, 40);
    let assets = firm.assets(0);
    assert_eq!((assets.lots, assets.lots_at_cost), (40, 90));
}

#[test]
fn a_bond_and_a_deposit_count_as_coins_set_aside() {
    let mut firm = Firm::trading().partner(0, 100, 0, 0);
    let row = firm.rows[0];
    let home = firm.world().get::<crate::agents::AgentTable>().home[row as usize];
    assert_eq!(firm.assets(0).set_aside, 0);
    let new = NewRequest {
        poster: Poster::Town(home),
        node: home,
        good: 0,
        min_grade: QualityGrade::ALL[0],
        quantity: 5,
        reward: 3,
        posted: OPENING,
        deadline: OPENING + 4,
    };
    let request = post_funded(firm.world_mut(), new, Account::Noble(home));
    let board = firm.world_mut().get_mut::<RequestBoard>();
    assert!(board.take_lot(request, row, 2, 17, home));
    let table = firm.table_mut();
    let quantity = |column: &mut Vec<i32>, value| column.push(value);
    quantity(&mut table.seller, 0);
    quantity(&mut table.buyer, !row);
    quantity(&mut table.from_node, home);
    quantity(&mut table.to_node, home);
    table.prepaid.push(48);
    assert_eq!(firm.assets(0).set_aside, 17 + 48);
}

#[test]
fn debts_held_by_a_payment_pass_still_count() {
    let mut firm = Firm::trading().partner(0, 100, 0, 0).wages(30);
    let (row, currency) = (firm.rows[0], firm.currency());
    let (company, households) = (Account::Group(firm.company), Account::Households(0));
    let debt = |debtor, kind, outstanding| Debt {
        debtor,
        creditor: households,
        currency,
        kind,
        accrual_turn: OPENING,
        row: Some(row),
        outstanding,
    };
    let state = &mut firm.table_mut().intermediation;
    state
        .debts
        .push(debt(company, DebtKind::EmployerUpkeep, 11));
    state
        .debts
        .push(debt(Account::Merchant(row), DebtKind::OwnUpkeep, 7));
    let (assets, figures) = (firm.assets(0), firm.figures());
    assert_eq!((assets.own_debts, assets.tagged_debts), (7, 11));
    assert_eq!(figures.debts, 41);
    let taken = std::mem::take(&mut firm.table_mut().intermediation.debts);
    let (world, nodes) = (firm.world(), firm.nodes());
    assert_eq!(row_assets(world, nodes, &taken, row), assets);
    assert_eq!(company_figures(world, nodes, &taken, firm.company), figures);
}

/// Example 17: what a former partner owes is an asset of the company and a debt of the row.
#[test]
fn a_claim_on_a_former_partner_counts_on_both_sides() {
    let mut firm = Firm::trading().partner(0, 100, 0, 0).hire(0, 0, 0);
    let (leaver, currency) = (firm.rows[1], firm.currency());
    let creditor = Account::Group(firm.company);
    let book = &mut firm.table_mut().partnership;
    book.accounts.remove(&leaver);
    book.capital_debts.push(CapitalDebt {
        debtor: Account::Merchant(leaver),
        creditor,
        currency,
        made: OPENING,
        taken_over: None,
        before_successor: false,
        outstanding: 40,
    });
    assert_eq!(firm.figures().equity(), 40);
    assert_eq!(firm.assets(1).own_debts, 40);
}
