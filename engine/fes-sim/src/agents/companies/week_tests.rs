use super::*;
use crate::agents::intermediation::custody::ClaimCause;
use crate::agents::intermediation::partnership::CapitalDebt;
use crate::agents::intermediation::{CarriageIntake, CarriageProgress, CarriageTollArrear, Debt};

const COMPANY: i32 = 5;
const TURN: i32 = 30;

fn debt(kind: DebtKind, debtor: Account, since: i32) -> Debt {
    Debt {
        debtor,
        creditor: Account::Households(0),
        currency: 0,
        kind,
        accrual_turn: since,
        row: None,
        outstanding: 10,
    }
}

/// The oldest late debt of the company when `owe` has filled the ledgers.
fn oldest(owe: impl FnOnce(&mut ContractTable)) -> Option<i32> {
    let mut table = ContractTable::default();
    owe(&mut table);
    let mut all = Standings(BTreeMap::from([(COMPANY, Standing::default())]));
    all.note_debts(&table, TURN);
    all.0[&COMPANY].oldest_debt
}

fn owed(kind: DebtKind, debtor: Account, since: i32) -> Option<i32> {
    oldest(|table| {
        let debts = &mut table.intermediation.debts;
        debts.push(debt(kind, debtor, since));
    })
}

#[test]
fn a_debt_is_late_from_the_week_after_and_a_toll_at_once() {
    let own = Account::Group(COMPANY);
    for kind in [DebtKind::Tax, DebtKind::Wage, DebtKind::Claim] {
        assert_eq!(owed(kind, own, TURN), None);
        assert_eq!(owed(kind, own, TURN - 1), Some(TURN - 1));
    }
    assert_eq!(owed(DebtKind::Toll, own, TURN), Some(TURN));
    for other in [Account::Facility(COMPANY), Account::Group(COMPANY + 1)] {
        assert_eq!(owed(DebtKind::Toll, other, 0), None);
    }
}

#[test]
fn every_ledger_is_read_and_the_oldest_debt_counts() {
    let own = Account::Group(COMPANY);
    let toll = |table: &mut ContractTable, since| {
        let mut progress = CarriageProgress::new(CarriageIntake::MarketShelf, 3, 4);
        let debt = debt(DebtKind::Toll, own, since);
        progress
            .toll_arrears
            .push(CarriageTollArrear { dispatch: 3, debt });
        table.carriage_progress.insert(7, progress);
    };
    let claim = |table: &mut ContractTable, since, paid| {
        let debt = debt(DebtKind::Claim, own, since);
        table.custody.add_claim(7, ClaimCause::Damages, debt);
        table.custody.claims[0].paid = paid;
    };
    let capital = |table: &mut ContractTable, made, taken_over| {
        table.partnership.capital_debts.push(CapitalDebt {
            debtor: own,
            creditor: Account::Merchant(0),
            currency: 0,
            outstanding: 10,
            made,
            taken_over,
            before_successor: false,
        });
    };
    assert_eq!(oldest(|table| toll(table, TURN)), Some(TURN));
    assert_eq!(oldest(|table| claim(table, 9, 0)), Some(9));
    assert_eq!(oldest(|table| claim(table, 9, 10)), None, "it is paid");
    assert_eq!(oldest(|table| capital(table, 8, None)), Some(8));
    assert_eq!(oldest(|table| capital(table, 8, Some(TURN))), None);
    let all = |table: &mut ContractTable| {
        toll(table, 12);
        claim(table, 11, 0);
        capital(table, 13, None);
    };
    assert_eq!(oldest(all), Some(11));
}
