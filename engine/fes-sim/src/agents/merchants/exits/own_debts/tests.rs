use super::*;
use crate::agents::groups::KIND_COMPANY;
use crate::agents::intermediation::arrears::{collect_arrears, collect_operating_arrears};
use crate::agents::intermediation::hiring::pay_weekly_wages;
use crate::agents::merchants::exits::rig::{Solo, TURN};
use crate::agents::merchants::exits::BankruptcyCause;
use crate::agents::merchants::go_bankrupt_all;
use crate::agents::{BankState, GroupTable, IncomeTaxState};
use crate::economy::CurrencyState;
use crate::world::node_currency;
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

/// Its coins wait at the bank while it is away from a branch: the bank pays what its hands lack.
#[test]
fn a_row_with_coins_at_the_bank_is_not_bankrupt() {
    let mut solo = five_weeks_of_upkeep(500);
    solo.leave_at_bank(480);
    solo.collect();
    assert_eq!((solo.cash(), solo.debts()), (0, vec![]));
    assert_eq!(solo.at_bank(), 450);
    assert!(!solo.is_bankrupt());
}

#[test]
fn what_the_bank_keeps_ends_with_the_debts() {
    let mut solo = five_weeks_of_upkeep(30);
    solo.leave_at_bank(20);
    solo.collect();
    let left: i64 = solo.debts().iter().map(|debt| debt.2).sum();
    assert_eq!((solo.cash(), solo.at_bank(), left), (0, 0, 20));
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
fn a_claim_taken_over_from_a_company_is_paid() {
    let mut solo = Solo::new(100).owes(DebtKind::Claim, 3, 40);
    solo.collect();
    assert_eq!((solo.cash(), solo.debts()), (60, vec![]));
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

/// The row owes `owed` coins to a new company at `node`, which has none.
fn owes_company(solo: &mut Solo, node: i32, owed: (i64, i32)) -> usize {
    let groups = solo.world_mut().get_mut::<GroupTable>();
    let creditor = groups.add(KIND_COMPANY, node, -1, 0, false);
    let debt = Debt {
        creditor: Account::Group(creditor),
        currency: owed.1,
        ..solo.debt(DebtKind::Shipper, 1, owed.0)
    };
    solo.table_mut().intermediation.debts.push(debt);
    creditor as usize
}

fn abroad(solo: &Solo) -> i32 {
    let (nodes, home) = (solo.nodes(), solo.currency());
    let mut all = 0..nodes.count() as i32;
    let abroad = all.find(|&node| node_currency(nodes, node) != home);
    abroad.expect("a place abroad")
}

/// The row has `cash` this week and the exchange `coins` of every currency; what the creditor has
/// then.
fn a_week(solo: &mut Solo, creditor: usize, (cash, coins): (i64, i64)) -> i64 {
    let row = solo.row as usize;
    let world = solo.world_mut();
    world.get_mut::<AgentTable>().cash[row] = cash;
    let reserves = &mut world.get_mut::<BankState>().international_reserve;
    reserves.fill(coins);
    world.exchange_budget = None;
    solo.collect();
    solo.world().get::<GroupTable>().cash[creditor]
}

/// The row owes 10 coins of its former currency, each worth 4 where it and its creditor live now.
#[test]
fn a_payment_below_one_coin_of_the_debt_is_not_made() {
    let mut solo = Solo::new(0);
    let signed = node_currency(solo.nodes(), abroad(&solo));
    let (home, currency) = (solo.home, solo.currency());
    let rates = &mut solo.world_mut().get_mut::<CurrencyState>().exchange_rate;
    rates[signed as usize] = Fx::from_int(4);
    rates[currency as usize] = Fx::ONE;
    let creditor = owes_company(&mut solo, home, (10, signed));
    for cash in 0..4 {
        assert_eq!(a_week(&mut solo, creditor, (cash, 0)), 0);
        assert_eq!((solo.cash(), solo.debts()[0].2), (cash, 10));
    }
    assert_eq!(a_week(&mut solo, creditor, (7, 0)), 4);
    assert_eq!((solo.cash(), solo.debts()[0].2), (3, 9));
}

/// Whatever the parts, every coin that leaves the debtor ends a part of the debt, and the creditor
/// gets its whole worth, no more and no less.
#[test]
fn a_debt_paid_in_parts_is_paid_once() {
    const RICH: i64 = 1_000_000;
    let mut rng = fes_core::DetRandom::new(11);
    let mut below = |limit| i64::from(rng.next_int(limit));
    let mut solo = Solo::new(0);
    let places = [solo.home, abroad(&solo)];
    let mut parts = 0;
    for case in 0..200 {
        let rates = &mut solo.world_mut().get_mut::<CurrencyState>().exchange_rate;
        rates.fill_with(|| Fx::from_ratio(1 + below(60), 1 + below(12)));
        let currencies = rates.len();
        let node = places[below(2) as usize];
        let to = node_currency(solo.nodes(), node) as usize;
        let (owed, signed) = (1 + below(300), below(currencies as i32) as usize);
        let rates = solo.world().get::<CurrencyState>();
        let least = fes_data::money::LEAST_DEBT_COST.min(owed);
        let whole = rates.convert(owed, signed, to).max(least);
        let creditor = owes_company(&mut solo, node, (owed, signed as i32));
        let (mut left, mut had, mut week) = (owed, 0, 0);
        while left > 0 {
            let rich = if week > 40 { RICH } else { 0 };
            let (cash, coins) = (rich + below(40), rich + below(40));
            let got = a_week(&mut solo, creditor, (cash, coins));
            let open = solo.debts().first().map_or(0, |debt| debt.2);
            let seen = (case, week, (owed, signed, whole), (left, open), (had, got));
            assert_eq!(solo.cash() < cash, open < left, "{seen:?}");
            assert_eq!(got > had, open < left, "{seen:?}");
            assert!(got <= whole && week <= 41, "{seen:?}");
            parts += i32::from(open > 0 && open < left);
            (left, had, week) = (open, got, week + 1);
        }
        assert_eq!(had, whole, "case {case}: {owed} of {signed}");
    }
    assert!(parts > 200, "{parts}");
}
