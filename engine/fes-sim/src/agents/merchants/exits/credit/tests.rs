use super::super::liquidation::tests::{
    abroad, coins_by_currency, free_of_charges, set_group_cash, Case,
};
use super::super::rig::{Solo, TURN};
use super::super::{list_bankrupts, step_down_vehicles};
use super::*;
use crate::agents::bank_system::BankSystem;
use crate::agents::credit::{finance_consignments, service_bills, CreditStats};
use crate::agents::facilities::OWNER_PLAYER;
use crate::agents::groups::KIND_GUILD;
use crate::agents::intermediation::{DebtKind::OwnUpkeep, Employment};
use crate::agents::merchant_vehicles::{vehicle_good, CART, PACK};
use crate::agents::{AgentTable, BankState, CargoTable, GroupTable};
use crate::economy::markets::dealer_offer;
use crate::economy::{HouseholdCash, MarketStore};
use crate::stats::{Record, TransferKind};
use crate::System;
use BankruptcyCause::{Bill, Loan};

impl Case {
    fn listed(&mut self) -> Vec<(i32, BankruptcyCause)> {
        list_bankrupts(self.solo.ctx())
    }

    fn at(&mut self, week: i32) {
        self.solo.world_mut().get_mut::<SimClock>().turn = week;
    }

    /// The week's bank run; the loan has been overdue for `weeks`.
    fn bank_week(&mut self, weeks: i32) {
        self.solo
            .world_mut()
            .get_mut::<NpcLoanTable>()
            .overdue_weeks[0] = weeks;
        BankSystem.execute(self.solo.ctx()).unwrap();
    }

    fn balance(&self) -> i64 {
        self.world().get::<NpcLoanTable>().balance[0]
    }

    /// What the row has paid its lenders.
    fn repaid(&self) -> i64 {
        let records = self.world().journal.records().iter();
        let to_lenders = |r: &&Record| {
            let kinds = [TransferKind::Repay, TransferKind::Interest];
            r.payer == self.account() && kinds.contains(&r.kind)
        };
        records.filter(to_lenders).map(|r| r.amount).sum()
    }

    fn may_borrow(&self) -> bool {
        let config = &self.solo.sim.context().services.database.config;
        may_take_credit(self.world(), config, self.solo.row)
    }
}

#[test]
fn cargo_abroad_is_seized() {
    for reserve in [100_000, 0] {
        let mut s = abroad(1000);
        let bank = s.solo.world_mut().get_mut::<BankState>();
        bank.international_reserve.fill(reserve);
        let lender = s.loan(10_000);
        s.cargo(8);
        let (coins, held) = (coins_by_currency(&s), s.cash(lender));
        s.bank_week(20);
        let recovered = s.cash(lender) - held;
        assert_eq!(s.balance(), 10_000 - recovered);
        assert_eq!(recovered > 0, reserve > 0, "only what the exchange can pay");
        let cargo = s.world().get::<CargoTable>();
        let left = cargo.quantity_of(crate::agents::cargo::merchant_holder(0), s.good);
        assert_eq!(left == 0, reserve > 0);
        let mut after = coins_by_currency(&s);
        after[s.solo.currency() as usize] += recovered;
        assert_eq!(after, coins);
    }
}

#[test]
fn a_seizure_abroad_takes_no_more_than_the_loan() {
    let mut s = abroad(1000);
    let bank = s.solo.world_mut().get_mut::<BankState>();
    bank.international_reserve.fill(100_000);
    let lender = s.loan(1);
    s.cargo(8);
    let held = s.cash(lender);
    s.bank_week(20);
    assert_eq!(s.cash(lender) - held, 1);
    assert!(s.world().get::<NpcLoanTable>().borrower.is_empty());
    let cargo = s.world().get::<CargoTable>();
    let holder = crate::agents::cargo::merchant_holder(0);
    assert!(cargo.quantity_of(holder, s.good) > 0);
}

#[test]
fn a_loan_ends_one_week_after_its_limit() {
    let mut s = Case::new(0, 0);
    s.loan(100);
    s.bank_week(25);
    assert!(s.listed().is_empty());
    s.bank_week(26);
    assert_eq!(s.listed(), [(s.solo.row, Loan)]);
}

#[test]
fn the_bank_pays_a_loan_and_a_bill_from_the_vault() {
    let mut s = Case::new(1_000, 0);
    s.solo.leave_at_bank(1_000);
    s.loan(100);
    s.bank_week(26);
    assert!(s.listed().is_empty());
    let after_loan = s.repaid();
    assert!(after_loan > 0);
    s.bill(10, 40);
    let due = s.world().get::<BillRoom>().secured[0].due;
    s.at(due);
    service_bills(s.solo.ctx());
    assert!(s.world().get::<BillRoom>().secured.is_empty());
    assert_eq!(s.repaid(), after_loan + 40);
    assert_eq!((s.solo.cash(), s.solo.at_bank()), (0, 1_000 - s.repaid()));
}

#[test]
fn a_recourse_bill_ends_one_week_after_its_limit() {
    let mut s = Case::new(0, 0);
    s.bill(10, 40);
    let due = s.world().get::<BillRoom>().secured[0].due;
    s.at(due + 13);
    service_bills(s.solo.ctx());
    assert!(s.listed().is_empty());
    s.at(due + 14);
    service_bills(s.solo.ctx());
    assert_eq!(s.listed(), [(s.solo.row, Bill)]);
}

#[test]
fn a_non_recourse_bill_ends_as_before() {
    let mut s = Case::new(0, 0);
    s.bill(10, 40);
    let bill = &mut s.solo.world_mut().get_mut::<BillRoom>().secured[0];
    bill.recourse = false;
    let (id, due) = (bill.id, bill.due);
    s.at(due + 14);
    service_bills(s.solo.ctx());
    assert!(s.listed().is_empty());
    assert!(s.may_borrow(), "the goods still stand for the bill");
    let markets = s.solo.world_mut().get_mut::<MarketStore>();
    markets.release_pledge(id);
    let lost = s.solo.ctx().services.get::<CreditStats>().bills_lost;
    service_bills(s.solo.ctx());
    let stats = s.solo.ctx().services.get::<CreditStats>();
    assert_eq!(stats.bills_lost - lost, 40);
    assert!(s.listed().is_empty());
    assert!(!s.may_borrow());
}

#[test]
fn no_credit_for_52_weeks_after_a_loss_even_when_hired() {
    for lost_loan in [true, false] {
        let mut s = Case::new(0, 0);
        if lost_loan {
            s.loan(100);
        } else {
            s.bill(10, 40);
        }
        s.next_week();
        let owner = s.solo.owner;
        set_group_cash(s.solo.ctx(), owner, 1_000_000);
        s.settle();
        let employment = Employment {
            employer: owner,
            pre_hire_group: None,
        };
        let table = s.solo.table_mut();
        table.intermediation.employment.insert(0, employment);
        s.at(TURN + 1 + 51);
        assert!(!s.may_borrow());
        s.at(TURN + 1 + 52);
        assert!(s.may_borrow());
    }
}

#[test]
fn a_loan_paid_in_full_brings_no_wait() {
    let mut s = Case::new(100, 0);
    s.loan(100);
    s.next_week();
    s.settle();
    let rows = &s.world().get::<ContractTable>().exits.rows;
    assert_eq!(rows[&s.solo.row].credit_lost_week, None);
}

#[test]
fn a_listed_row_draws_no_bill() {
    let bills = |age: Option<i32>| {
        let solo = Solo::with(-5, |config| {
            free_of_charges(config);
            config.bill_cap_weeks = 4;
        });
        let mut s = Case::of(solo, 0);
        let (row, cell, owner) = (s.account(), s.cell, s.solo.owner as usize);
        let world = s.solo.world_mut();
        world.get_mut::<BillRoom>().room.fill(1000);
        let groups = world.get_mut::<GroupTable>();
        (groups.kind[owner], groups.cash[owner]) = (KIND_GUILD, 1000);
        assert!(world.get_mut::<MarketStore>().consign_owned(cell, row, 10));
        if let Some(age) = age {
            let creditor = s.solo.households();
            s.owes(OwnUpkeep, age, 5, creditor);
        }
        finance_consignments(s.solo.ctx());
        let bills = &s.world().get::<BillRoom>().secured;
        bills.iter().filter(|bill| bill.borrower == row).count()
    };
    assert_eq!(bills(None), 1);
    assert_eq!(bills(Some(4)), 1);
    assert_eq!(bills(Some(5)), 0);
}

#[test]
fn a_player_owned_rows_loan_ends_too() {
    let mut s = Case::new(0, 0);
    s.solo.world_mut().get_mut::<AgentTable>().owner[0] = OWNER_PLAYER;
    s.loan(100);
    s.bank_week(26);
    assert_eq!(s.listed(), [(s.solo.row, Loan)]);
}

#[test]
fn a_cart_steps_down_two_weeks_before_the_limit() {
    for (age, dealer_cash, expected) in [
        (3, 100, (PACK, 35)),
        (3, 0, (CART, 0)),
        (2, 100, (CART, 0)),
        (4, 100, (CART, 0)),
    ] {
        let mut s = Case::new(0, dealer_cash);
        let cart = vehicle_good(&s.solo.ctx().services.database, CART).unwrap();
        let home = s.solo.home as usize;
        let world = s.solo.world_mut();
        world.get_mut::<AgentTable>().vehicle[0] = CART;
        let markets = world.get_mut::<MarketStore>();
        let cell = markets.try_find_cell(home, cart).expect("a cart market");
        let price = (1..).find(|&price| dealer_offer(price, 0) == 35);
        markets.price[cell] = price.unwrap();
        world.get_mut::<HouseholdCash>().pending_units[cell] = 1000;
        let creditor = s.solo.households();
        s.owes(OwnUpkeep, age, 50, creditor);
        step_down_vehicles(s.solo.ctx());
        let agents = s.world().get::<AgentTable>();
        assert_eq!((agents.vehicle[0], agents.cash[0]), expected, "age {age}");
        assert_eq!(s.solo.debts().len(), 1, "the coins serve it next week");
    }
}
