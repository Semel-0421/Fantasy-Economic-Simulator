//! Design 2026-12-26, 1.2 and 1.3: what is late bears the statutory rate of its kind by the week.
use super::*;
use crate::agents::companies::CompanyState;
use crate::agents::intermediation::custody::ClaimCause;
use crate::agents::intermediation::partnership::rig::{Firm, OPENING};
use crate::agents::intermediation::partnership::CapitalDebt;
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::merchants::exits::own_debts::write_off_own_debts;
use crate::agents::merchants::exits::rig::{Solo, TURN};
use crate::agents::seeding::continent_money;
use crate::agents::ContractTable;
use crate::stats::{Account, TransferKind};
use crate::testing::companies::stand;
use crate::SimClock;
use fes_core::Fx;
use fes_data::LateDebt;

const DEBT: i64 = 10_000;
/// One week of 10% a year on `DEBT`.
const WEEK: i64 = 19;

const KINDS: [(DebtKind, LateDebt); 14] = [
    (DebtKind::Wage, LateDebt::Wage),
    (DebtKind::Toll, LateDebt::Toll),
    (DebtKind::Tax, LateDebt::CompanyTax),
    (DebtKind::AdvanceRefund, LateDebt::AdvanceRefund),
    (DebtKind::Shipper, LateDebt::ShipperDamages),
    (DebtKind::Consignor, LateDebt::ConsignorDamages),
    (DebtKind::TaxRefund, LateDebt::CompanyTaxRefund),
    (DebtKind::EmployerUpkeep, LateDebt::Upkeep),
    (DebtKind::EmployerRouteFee, LateDebt::RouteFee),
    (DebtKind::SeveranceTax, LateDebt::SeveranceTax),
    (DebtKind::OwnUpkeep, LateDebt::Upkeep),
    (DebtKind::OwnRouteFee, LateDebt::RouteFee),
    (DebtKind::Claim, LateDebt::InsuranceClaim),
    (DebtKind::Commission, LateDebt::Commission),
];

fn grow(solo: &mut Solo) {
    let ctx = solo.ctx();
    grow_late_debts(&mut ctx.world, &ctx.services.database.config);
}

fn owed(solo: &Solo) -> Vec<i64> {
    solo.debts().into_iter().map(|debt| debt.2).collect()
}

fn money(solo: &Solo) -> Vec<i64> {
    let nodes = solo.nodes();
    (0..nodes.continent_count() as usize)
        .map(|area| continent_money(solo.world(), nodes, area))
        .collect()
}

#[test]
fn a_late_toll_owes_one_week_more_when_the_week_opens() {
    let mut solo = Solo::new(0)
        .owes(DebtKind::Toll, 1, DEBT)
        .owes_carriage_toll(1, DEBT);
    let before = money(&solo);
    crate::turn_opening::open(solo.ctx()).unwrap();
    assert_eq!(owed(&solo), [DEBT + WEEK; 2]);
    assert_eq!(money(&solo), before);
    crate::turn_opening::open(solo.ctx()).unwrap();
    assert_eq!(owed(&solo), [DEBT + WEEK; 2]);
}

#[test]
fn a_debt_of_this_week_bears_nothing() {
    let mut solo = Solo::new(0)
        .owes(DebtKind::Toll, 0, DEBT)
        .owes_carriage_toll(0, DEBT);
    grow(&mut solo);
    assert_eq!(owed(&solo), [DEBT; 2]);
}

#[test]
fn each_kind_bears_its_own_share_of_the_base_rate() {
    for (kind, late) in KINDS {
        let mut solo = Solo::with(0, |config| {
            config.loan_interest_per_year = Fx::from_permille(200);
            config.statutory_shares[late] = Fx::from_permille(500);
        });
        for (kind, _) in KINDS {
            solo = solo.owes(kind, 1, DEBT);
        }
        grow(&mut solo);
        for (other, _, owed) in solo.debts() {
            let same = KINDS.contains(&(other, late));
            let week = if same { WEEK } else { 38 };
            assert_eq!(owed, DEBT + week, "{other:?} at half of {kind:?}");
        }
    }
}

#[test]
fn share_zero_and_the_free_claim_of_a_former_owner_bear_nothing() {
    let mut solo = Solo::with(0, |config| {
        for &kind in LateDebt::ALL {
            config.statutory_shares[kind] = Fx::ZERO;
        }
    });
    for (kind, _) in KINDS {
        solo = solo.owes(kind, 5, DEBT);
    }
    grow(&mut solo);
    assert_eq!(owed(&solo), [DEBT; KINDS.len()]);

    let mut solo = Solo::new(0).owes(DebtKind::SpinOff, 5, DEBT);
    grow(&mut solo);
    assert_eq!(owed(&solo), [DEBT]);
}

#[test]
fn interest_runs_on_unpaid_interest() {
    let mut solo = Solo::new(0).owes(DebtKind::Toll, 1, 1_000_000);
    grow(&mut solo);
    assert_eq!(owed(&solo), [1_001_923]);
    solo.world_mut().get_mut::<SimClock>().turn += 1;
    grow(&mut solo);
    assert_eq!(owed(&solo), [1_001_923 + 1_926]);
}

#[test]
fn the_interest_is_paid_with_the_debt() {
    let mut solo = Solo::new(3 * DEBT).owes(DebtKind::OwnUpkeep, 1, DEBT);
    let before = money(&solo);
    grow(&mut solo);
    assert!(solo.world().journal.records().is_empty());
    solo.collect();
    assert!(solo.debts().is_empty());
    assert_eq!(solo.cash(), 2 * DEBT - WEEK);
    assert_eq!(money(&solo), before);
}

#[test]
fn a_write_off_takes_the_interest_with_it() {
    let mut solo = Solo::new(0).owes(DebtKind::Wage, 1, DEBT);
    grow(&mut solo);
    let row = solo.row;
    write_off_own_debts(solo.world_mut(), row);
    assert!(solo.debts().is_empty());
    let written: Vec<_> = solo.world().journal.accruals().iter().collect();
    assert_eq!(written.len(), 1);
    assert_eq!(
        (written[0].kind, written[0].amount),
        (TransferKind::WriteOff, DEBT + WEEK)
    );
}

#[test]
fn a_capital_debt_bears_interest_from_the_week_it_was_due_to_its_debtor() {
    let mut firm = Firm::trading().partner(0, 0, 0, 0);
    let debt = |made, taken_over| CapitalDebt {
        debtor: Account::Group(firm.company),
        creditor: Account::Merchant(firm.rows[0]),
        currency: firm.currency(),
        made,
        taken_over,
        before_successor: false,
        outstanding: DEBT,
    };
    let week = OPENING - 1;
    let debts = [
        debt(week, None),
        debt(OPENING, None),
        debt(week, Some(OPENING)),
    ];
    firm.table_mut().partnership.capital_debts = debts.to_vec();
    let ctx = firm.ctx_mut();
    grow_late_debts(&mut ctx.world, &ctx.services.database.config);
    let owed = firm.table().partnership.capital_debts.iter();
    let owed: Vec<_> = owed.map(|debt| debt.outstanding).collect();
    assert_eq!(owed, [DEBT + WEEK, DEBT, DEBT]);
}

/// NC15: neither its debts nor what it owes a partner or for goods in its keeping.
#[test]
fn nothing_grows_for_a_bankrupt_company() {
    let mut firm = Firm::trading().partner(0, 0, 0, 0);
    let debtor = Account::Group(firm.company);
    let creditor = Account::Merchant(firm.rows[0]);
    let currency = firm.currency();
    let debt = Debt {
        debtor,
        creditor,
        currency,
        kind: DebtKind::Commission,
        accrual_turn: OPENING - 1,
        row: None,
        outstanding: DEBT,
    };
    let table = firm.table_mut();
    table.intermediation.debts = vec![debt.clone()];
    table.custody.add_claim(0, ClaimCause::Damages, debt);
    table.partnership.capital_debts = vec![CapitalDebt {
        debtor,
        creditor,
        currency,
        made: OPENING - 1,
        taken_over: None,
        before_successor: false,
        outstanding: DEBT,
    }];
    let mut owed_when = |state| {
        let company = firm.company;
        let ctx = firm.ctx_mut();
        stand(&mut ctx.world, company, (state, false));
        grow_late_debts(&mut ctx.world, &ctx.services.database.config);
        let table = firm.table();
        [
            table.intermediation.debts[0].outstanding,
            table.partnership.capital_debts[0].outstanding,
            table.custody.claims[0].remaining(),
        ]
    };
    assert_eq!(owed_when(CompanyState::Bankrupt), [DEBT; 3]);
    let growing = owed_when(CompanyState::WindingUp);
    assert!(growing.iter().all(|&owed| owed > DEBT), "{growing:?}");
}

#[test]
fn a_custody_claim_bears_interest_on_what_is_still_open() {
    let mut solo = Solo::new(0);
    let debt = |age| Debt {
        creditor: Account::Facility(0),
        ..solo.debt(DebtKind::Shipper, age, 2 * DEBT)
    };
    let debts = [debt(1), debt(1), debt(0)];
    let ledger = &mut solo.table_mut().custody;
    for debt in debts {
        ledger.add_claim(0, ClaimCause::Damages, debt);
    }
    ledger.claims[0].paid = DEBT;
    ledger.claims[1].written_off = 2 * DEBT;
    grow(&mut solo);
    let claims = &solo.world().get::<ContractTable>().custody.claims;
    let open: Vec<_> = claims.iter().map(|claim| claim.remaining()).collect();
    assert_eq!(open, [DEBT + WEEK, 0, 2 * DEBT]);
    assert_eq!(solo.world().get::<SimClock>().turn, TURN);
}

/// Fifteen weeks of two wage debts each: none of them alone bears a coin a week.
fn small_wages(cash: i64) -> Solo {
    let ages = (1..=15).flat_map(|age| [age; 2]);
    ages.fold(Solo::new(cash), |solo, age| {
        solo.owes(DebtKind::Wage, age, 150)
    })
}

/// One week of 10% a year on thirty debts of 150.
const SMALL_WEEK: i64 = 8;

#[test]
fn small_debts_to_one_creditor_bear_interest_on_their_sum() {
    let mut solo = small_wages(0).owes(DebtKind::Wage, 0, 150);
    let before = owed(&solo);
    grow(&mut solo);
    let mut expected = before.clone();
    expected[28] += SMALL_WEEK;
    assert_eq!(owed(&solo), expected, "the first of the oldest takes it");
    assert_eq!(solo.debts()[28].1, TURN - 15);
}

#[test]
fn debts_that_differ_in_a_party_a_currency_or_a_member_are_not_summed() {
    let mut solo = small_wages(0);
    let debts = &mut solo.table_mut().intermediation.debts;
    debts.truncate(5);
    debts[1].creditor = Account::Households(7);
    debts[2].debtor = Account::Group(0);
    debts[3].currency += 1;
    debts[4].row = None;
    for debt in debts {
        debt.outstanding = 300;
    }
    grow(&mut solo);
    let debts = &solo.table_mut().intermediation.debts;
    assert!(debts.iter().all(|debt| debt.outstanding == 300));
}

#[test]
fn small_debts_are_paid_with_the_interest_of_their_sum() {
    let mut solo = small_wages(DEBT);
    let before = money(&solo);
    grow(&mut solo);
    solo.collect();
    assert!(solo.debts().is_empty());
    assert_eq!(solo.cash(), DEBT - 30 * 150 - SMALL_WEEK);
    assert_eq!(money(&solo), before);
}

#[test]
fn a_write_off_of_small_debts_takes_the_interest_of_their_sum() {
    let mut solo = small_wages(0);
    grow(&mut solo);
    let row = solo.row;
    write_off_own_debts(solo.world_mut(), row);
    assert!(solo.debts().is_empty());
    let written = solo.world().journal.accruals().iter();
    let written: i64 = written.map(|loss| loss.amount).sum();
    assert_eq!(written, 30 * 150 + SMALL_WEEK);
}

#[test]
fn a_debt_never_grows_past_the_largest_amount() {
    for (kind, _) in KINDS {
        let solo = Solo::new(0).owes(kind, 1, MOST_OWED);
        let mut solo = solo
            .owes(kind, 2, MOST_OWED - 1)
            .owes_carriage_toll(1, MOST_OWED);
        grow(&mut solo);
        for owed in owed(&solo) {
            assert!(
                (MOST_OWED - 1..=MOST_OWED).contains(&owed),
                "{kind:?} {owed}"
            );
        }
    }
}

#[test]
fn a_claim_and_a_capital_debt_never_grow_past_the_largest_amount() {
    let mut firm = Firm::trading().partner(0, 0, 0, 0);
    let debt = CapitalDebt {
        debtor: Account::Group(firm.company),
        creditor: Account::Merchant(firm.rows[0]),
        currency: firm.currency(),
        made: OPENING - 1,
        taken_over: None,
        before_successor: false,
        outstanding: MOST_OWED,
    };
    let claim = Debt {
        debtor: debt.debtor,
        creditor: debt.creditor,
        currency: debt.currency,
        kind: DebtKind::Shipper,
        accrual_turn: OPENING - 1,
        row: None,
        outstanding: MOST_OWED,
    };
    let table = firm.table_mut();
    table.partnership.capital_debts = vec![debt.clone()];
    table.custody.add_claim(0, ClaimCause::Damages, claim);
    let ctx = firm.ctx_mut();
    grow_late_debts(&mut ctx.world, &ctx.services.database.config);
    let table = firm.table();
    let capital = table.partnership.capital_debts[0].outstanding;
    let claim = table.custody.claims[0].remaining();
    assert_eq!([capital, claim], [MOST_OWED; 2]);
}

#[test]
fn interest_on_a_sum_beyond_all_coins_is_bounded() {
    let solo = (0..2 * (i64::MAX / MOST_OWED)).fold(Solo::new(0), |solo, _| {
        solo.owes(DebtKind::Toll, 1, MOST_OWED)
    });
    let mut solo = solo.owes(DebtKind::Toll, 2, DEBT);
    grow(&mut solo);
    let oldest = *owed(&solo).last().unwrap();
    assert!((DEBT..=MOST_OWED).contains(&oldest));
}
