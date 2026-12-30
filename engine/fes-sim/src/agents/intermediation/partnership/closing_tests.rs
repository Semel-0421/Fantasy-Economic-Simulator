use super::super::leaving::tests::{capital_of, debts_of, deficit, dismiss, leave, member, Spent};
use super::super::rig::{Firm, OPENING};
use super::*;
use crate::agents::cargo::{warehouse_holder, CargoLot};
use crate::agents::groups::{
    KIND_CLOSED_COMPANY, KIND_COMPANY, KIND_COMPANY_ESTATE, KIND_PRIVATE_ENTERPRISE,
};
use crate::agents::intermediation::custody::ClaimCause;
use crate::agents::intermediation::hiring::lifecycle::{release, row_available};
use crate::agents::intermediation::interest::MOST_OWED;
use crate::agents::intermediation::partnership::quarter::settle_members;
use crate::agents::intermediation::{
    CarriageAssignment, CarriageIntake, CarriageProgress, CarriageTerms, Debt, DebtKind,
    LateLiability,
};
use crate::agents::intermediation::{CarriageTollArrear, RiskTerms, SettlementStatus};
use crate::agents::merchants::exits::dormancy::note_bankruptcy;
use crate::agents::merchants::exits::estate::{pay_estates, ClientGoods};
use crate::agents::merchants::exits::liquidation::settle_bankruptcy;
use crate::agents::merchants::exits::own_debts::{collect_own_debts, oldest_age};
use crate::agents::merchants::exits::{list_bankrupts, BankruptcyCause};
use crate::agents::{CargoTable, GroupTable};
use crate::economy::markets::InventoryBasis;
use crate::economy::{clear_market_order, MarketOrder, MarketStore};
use crate::pipeline::begin_turn;
use crate::stats::TransferKind;
use crate::{SimClock, Simulation};

const NEXT_OPENING: i32 = OPENING + 13;

fn kind(firm: &Firm) -> u8 {
    firm.world().get::<GroupTable>().kind[firm.company as usize]
}

fn at(firm: &mut Firm, turn: i32) {
    firm.world_mut().get_mut::<SimClock>().turn = turn;
}

fn opening(firm: &mut Firm) {
    at(firm, NEXT_OPENING);
    begin_turn(firm.ctx_mut()).unwrap();
}

fn fall(firm: &mut Firm, row: usize) {
    let row = firm.rows[row];
    settle_bankruptcy(firm.ctx_mut(), row, false);
    note_bankruptcy(firm.ctx_mut(), row);
}

/// Losses booked for the account, in order.
fn lost(firm: &Firm, creditor: Account) -> Vec<i64> {
    let losses = firm.world().journal.accruals().iter();
    let own = losses.filter(|loss| loss.kind == TransferKind::WriteOff && loss.payee == creditor);
    own.map(|loss| loss.amount).collect()
}

fn write_offs(firm: &Firm) -> usize {
    firm.table().intermediation.liquidation_write_offs.len()
}

/// A client owes the company 30, so it cannot close.
pub(crate) fn block(firm: &mut Firm) {
    let debtor = Account::Merchant(firm.next_row());
    let debt = Debt {
        debtor,
        creditor: Account::Group(firm.company),
        currency: firm.currency(),
        kind: DebtKind::Shipper,
        accrual_turn: OPENING,
        row: None,
        outstanding: 30,
    };
    firm.table_mut().intermediation.debts.push(debt);
}

/// The client pays.
fn unblock(firm: &mut Firm) {
    let company = firm.company;
    let debts = &mut firm.table_mut().intermediation.debts;
    debts.retain(|debt| debt.creditor != Account::Group(company));
    firm.world_mut().get_mut::<GroupTable>().cash[company as usize] += 30;
}

/// The open claims and the group of the row's estate.
fn estate_of(firm: &Firm, row: usize) -> (i32, Vec<(PayRank, i64)>) {
    let estate = &firm.table().exits.estates[&firm.rows[row]];
    let claims = estate.batches.iter().flat_map(|batch| &batch.claims);
    let open = claims.filter(|claim| claim.open > 0);
    (
        estate.group,
        open.map(|claim| (claim.rank, claim.open)).collect(),
    )
}

fn pay_all(firm: &mut Firm, pay: fn(&mut SimContext, &mut ExchangeBudget)) {
    let mut budget = ExchangeBudget::take(firm.world_mut());
    pay(firm.ctx_mut(), &mut budget);
    budget.put_back(firm.world_mut());
}

fn old_debt(firm: &mut Firm, coins: i64) -> Account {
    let creditor = Account::Merchant(firm.next_row());
    let debt = CapitalDebt {
        debtor: Account::Group(firm.company),
        creditor,
        currency: firm.currency(),
        made: OPENING - 13,
        taken_over: None,
        before_successor: true,
        outstanding: coins,
    };
    firm.table_mut().partnership.capital_debts.push(debt);
    creditor
}

/// Example 8: both partners are dismissed after 13 unpaid weeks.
fn example_8() -> Firm {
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
    dismiss(&mut firm, 1);
    firm
}

#[test]
fn example_8_the_last_partner_takes_the_rest_and_nothing_is_written_off() {
    let firm = example_8();
    let rest = [(DebtKind::Wage, 30), (DebtKind::Tax, 40)];
    assert_eq!(debts_of(&firm, member(&firm, 1)), rest);
    assert_eq!(write_offs(&firm), 0);
    assert_eq!(kind(&firm), KIND_CLOSED_COMPANY);
    assert_eq!(debts_of(&firm, Account::Group(firm.company)), []);
    assert!(firm.reload().save() == firm.sim.save());
}

#[test]
fn example_8_creditors_reach_the_members() {
    let mut firm = example_8();
    at(&mut firm, OPENING + 1);
    let bankrupts = list_bankrupts(firm.ctx());
    let fallen = [0, 1].map(|row| (firm.rows[row], BankruptcyCause::OwnDebt));
    assert_eq!(bankrupts, fallen);
    let mut got = vec![];
    for (row, bid) in [(0, 35), (1, 20)] {
        firm.dealer(bid);
        firm.world_mut().journal.clear();
        let debtor = firm.rows[row];
        settle_bankruptcy(firm.ctx_mut(), debtor, false);
        let records = firm.world().journal.records().iter();
        let paid = records.filter(|record| {
            record.payer == Account::Merchant(debtor)
                && matches!(record.payee, Account::Households(_))
        });
        got.push(paid.map(|record| record.amount).sum::<i64>());
    }
    assert_eq!(got, [35, 20]);
    assert_eq!(estate_of(&firm, 0).1, [(PayRank::Wage, 135)]);
    let rest = [(PayRank::Wage, 10), (PayRank::Tax, 40)];
    assert_eq!(estate_of(&firm, 1).1, rest);
}

/// Example 15: lots of 100, wages of 100 and a client that still owes 30.
fn example_15() -> Firm {
    let firm = Firm::trading().partner(0, 100, 0, 0).wages(100);
    let company = Account::Group(firm.company);
    let mut firm = firm.shelf_of(company, (10, 10, 10));
    block(&mut firm);
    dismiss(&mut firm, 0);
    assert_eq!(kind(&firm), KIND_COMPANY_ESTATE);
    assert_eq!(debts_of(&firm, member(&firm, 0)), []);
    assert_eq!(firm.shelf_units(company), 10);
    firm
}

fn client_pays(firm: &mut Firm) {
    unblock(firm);
    pay_retained(firm.ctx_mut());
    let company = Account::Group(firm.company);
    assert_eq!(debts_of(firm, company), [(DebtKind::Wage, 70)]);
    assert_eq!(firm.company_cash(), 0);
}

#[test]
fn example_15_goods_and_debts_stay_together() {
    let mut firm = example_15();
    leave_company_plot(&mut firm);
    client_pays(&mut firm);
    opening(&mut firm);
    assert_eq!(kind(&firm), KIND_CLOSED_COMPANY);
    assert_eq!(firm.shelf_units(member(&firm, 0)), 10);
    assert_eq!(debts_of(&firm, member(&firm, 0)), [(DebtKind::Wage, 70)]);
    assert_eq!(write_offs(&firm), 0);
    let (node, company) = (firm.home, Account::Group(firm.company));
    let heir = member(&firm, 0);
    let plots = &firm.world().get::<LandState>().closed;
    assert!(plots.iter().all(|plot| plot.owner != company));
    assert!(plots
        .iter()
        .any(|plot| plot.node == node && plot.owner == heir));

    let (buyer, plot) = company_plot_buyer(&mut firm);
    let price = plot.cost();
    let before = firm.cash(0);
    let ctx = firm.ctx_mut();
    let place = (ctx.services.get(), &ctx.services.database.config);
    assert_eq!(
        take_plot(
            &mut ctx.world,
            place,
            plot,
            node,
            buyer,
            TransferKind::Construction
        ),
        Some(price)
    );
    assert_eq!(firm.cash(0) - before, price);
}

#[test]
fn example_15_with_a_bankrupt_heir() {
    let mut firm = example_15();
    leave_company_plot(&mut firm);
    let (row, company) = (firm.rows[0], firm.company);
    at(&mut firm, OPENING + 1);
    fall(&mut firm, 0);
    client_pays(&mut firm);
    opening(&mut firm);
    assert_eq!(kind(&firm), KIND_CLOSED_COMPANY);
    let (group, claims) = estate_of(&firm, 0);
    assert_eq!(claims, [(PayRank::Wage, 70)]);
    assert_eq!(debts_of(&firm, member(&firm, 0)), []);
    assert_eq!(firm.shelf_units(Account::Group(group)), 10);
    let former_company = Account::Group(company);
    let plots = &firm.world().get::<LandState>().closed;
    assert!(plots.iter().all(|plot| plot.owner != former_company));
    assert!(plots
        .iter()
        .any(|plot| plot.node == firm.home && plot.owner == Account::Group(group)));
    assert!(firm.reload().save() == firm.sim.save());

    let owner = firm.world().get::<AgentTable>().group[row as usize];
    assert_ne!(owner, company);
    let markets = firm.world_mut().get_mut::<MarketStore>();
    let lots = markets.titled_lots();
    let mut lots = lots.filter(|(_, lot)| lot.owner == Account::Group(group));
    let (cell, _) = lots.next().unwrap();
    drop(lots);
    markets.price[cell] = 9;
    let groups = firm.world_mut().get_mut::<GroupTable>();
    let buyer = groups.add(KIND_COMPANY, groups.node[owner as usize], -1, 1000, false);
    let had = groups.cash[owner as usize];
    let order = MarketOrder {
        buyer: Account::Group(buyer),
        cell,
        units: 10,
        limit: i32::MAX,
    };
    assert_eq!(clear_market_order(firm.ctx_mut(), order).unwrap().gross, 90);
    pay_all(&mut firm, pay_estates);
    let gained = firm.world().get::<GroupTable>().cash[owner as usize] - had;
    let records = firm.world().journal.records().iter();
    let paid = records.filter(|record| {
        record.kind == TransferKind::EstateRecovery
            && matches!(record.payee, Account::Households(_))
    });
    let paid: i64 = paid.map(|record| record.amount).sum();
    assert_eq!((paid, gained), (70, 20));
}

#[test]
fn stored_goods_of_a_retained_company_join_the_estate() {
    let mut firm = example_15();
    let (row, company) = (firm.rows[0], firm.company);
    let holder = warehouse_holder(0);
    let cargo = firm.world_mut().get_mut::<CargoTable>();
    let lot = CargoLot::new(3, None);
    cargo.add_titled_lot(holder, 0, Account::Group(company), None, lot);
    at(&mut firm, OPENING + 1);
    fall(&mut firm, 0);
    client_pays(&mut firm);
    opening(&mut firm);
    let estate = &firm.table().exits.estates[&row];
    let stored: i32 = estate.stored.iter().map(|goods| goods.lot.units).sum();
    let shelved = firm.shelf_units(Account::Group(estate.group));
    assert_eq!(stored + shelved, 13);
    let cargo = firm.world().get::<CargoTable>();
    let left = cargo.available_title(holder, 0, Account::Group(company));
    assert_eq!(left, 0);
    assert!(firm.reload().save() == firm.sim.save());
}

#[test]
fn example_16_a_successor_is_not_liable_for_an_older_capital_debt() {
    let mut firm = Firm::trading()
        .partner(0, 100, 0, 0)
        .hire(80, 0, 80)
        .cart(100);
    firm.dealer(40);
    dismiss(&mut firm, 0);
    let (former, company) = (member(&firm, 0), Account::Group(firm.company));
    assert_eq!(capital_of(&firm, company), [(100, former)]);
    dismiss(&mut firm, 1);
    assert_eq!(kind(&firm), KIND_CLOSED_COMPANY);
    assert_eq!((firm.cash(1), firm.cash(0)), (40, 40));
    assert_eq!(lost(&firm, former), [60]);
    assert!(firm.reload().save() == firm.sim.save());
    assert!(firm.table().partnership.capital_debts.is_empty());
}

#[test]
fn a_successors_capital_in_goods_counts_for_the_limit() {
    let mut firm = Firm::trading().partner(0, 0, 50, 0).lots(0, 50);
    old_debt(&mut firm, 100);
    let company = firm.company;
    assert_eq!(property_above_debts(firm.ctx(), company), 50);
    assert_eq!(uncovered(firm.ctx(), company), 50);
}

#[test]
fn a_successor_leaving_others_owes_no_part_of_an_older_capital_debt() {
    let mut firm = Firm::trading().partner(0, 0, 0, 0).hire(0, 0, 0);
    let former = old_debt(&mut firm, 100);
    leave(&mut firm, 0);
    assert!(capital_of(&firm, member(&firm, 0)).is_empty());
    let company = Account::Group(firm.company);
    assert_eq!(capital_of(&firm, company), [(100, former)]);
}

fn freight() -> CarriageTerms {
    CarriageTerms {
        shipper: Account::Group(1),
        carrier: Account::Group(2),
        owner: Account::Group(1),
        custodian: Account::Merchant(0),
        lot: 7,
        signed_units: 9,
        delivered_units: 0,
        losses: Vec::new(),
        allowance_units: 0,
        deadline_turn: 6,
        replacement_deadline_turn: 10,
        unit_price: 9,
        freight: 30,
        currency: 0,
        risk: RiskTerms::default(),
        replacement: None,
        penalty: 0,
        status: SettlementStatus::Open,
        settlements: Vec::new(),
        closed_turn: None,
    }
}

#[test]
fn the_interest_on_an_open_delay_penalty_is_a_debt_of_the_company() {
    let mut firm = Firm::trading().partner(0, 100, 0, 0);
    let (row, carrier) = (firm.rows[0], Account::Group(firm.company));
    let currency = firm.currency();
    let table = firm.table_mut();
    let terms = CarriageTerms {
        carrier,
        currency,
        penalty: 100,
        ..freight()
    };
    table.intermediation.carriage.insert(0, terms);
    let load = CarriageAssignment {
        row,
        destination: 0,
        good: 0,
        deadline_value: None,
        replacement_losses: Vec::new(),
    };
    table.detailed_carriage.insert(0, load);
    let mut progress = CarriageProgress::new(CarriageIntake::MarketShelf, 0, 0);
    progress.penalties_paid = 40;
    table.carriage_progress.insert(0, progress);
    let owed = |firm: &Firm| (firm.figures().debts, firm.assets(0).tagged_debts);
    assert_eq!(owed(&firm), (60, 60));

    let late = LateLiability {
        damages_interest: 5,
        penalty_interest: 7,
        ..LateLiability::since(OPENING)
    };
    let progress = &mut firm.table_mut().carriage_progress;
    let progress = progress.get_mut(&0).unwrap();
    progress.late_liability = Some(late);
    assert_eq!(owed(&firm), (67, 67));
    let progress = &mut firm.table_mut().carriage_progress;
    progress.get_mut(&0).unwrap().penalties_paid = 100;
    assert_eq!(owed(&firm), (7, 7));

    let table = firm.table_mut();
    table.intermediation.carriage.get_mut(&0).unwrap().penalty = MOST_OWED - 7;
    let progress = table.carriage_progress.get_mut(&0).unwrap();
    progress.penalties_paid = 0;
    assert_eq!(owed(&firm), (MOST_OWED, MOST_OWED));
}

#[test]
fn a_retained_company_pays_clients_before_tax() {
    let bank = Account::BankReserve(0);
    let firm = Firm::trading().partner(0, 100, 0, 0);
    let mut firm = firm.owes(DebtKind::Tax, bank, 20);
    block(&mut firm);
    dismiss(&mut firm, 0);
    assert_eq!(kind(&firm), KIND_COMPANY_ESTATE);
    let claim = Debt {
        debtor: Account::Group(firm.company),
        creditor: bank,
        currency: firm.currency(),
        kind: DebtKind::Shipper,
        accrual_turn: OPENING,
        row: None,
        outstanding: 20,
    };
    let table = firm.table_mut();
    table.custody.add_claim(0, ClaimCause::Damages, claim);
    let progress = CarriageProgress::new(CarriageIntake::MarketShelf, 0, 0);
    table.carriage_progress.insert(0, progress);
    table.intermediation.carriage.insert(0, freight());
    unblock(&mut firm);
    pay_retained(firm.ctx_mut());
    assert_eq!(firm.table().custody.claims[0].remaining(), 0);
    let company = Account::Group(firm.company);
    assert_eq!(debts_of(&firm, company), [(DebtKind::Tax, 10)]);
}

#[test]
fn a_retained_company_pays_claims_tolls_and_commissions_at_their_rank() {
    let mut firm = Firm::trading().partner(0, 100, 0, 0);
    block(&mut firm);
    dismiss(&mut firm, 0);
    let (bank, client) = (Account::BankReserve(0), Account::Group(1));
    let mut firm = firm
        .owes(DebtKind::Commission, client, 6)
        .owes(DebtKind::Toll, bank, 5)
        .owes(DebtKind::Tax, bank, 7)
        .owes(DebtKind::Claim, client, 10)
        .owes(DebtKind::AdvanceRefund, client, 3);
    let table = firm.table_mut();
    let toll = &mut table.intermediation.debts;
    let toll = toll.iter_mut().find(|debt| debt.kind == DebtKind::Toll);
    let toll = toll.expect("the toll owed");
    toll.accrual_turn -= 1;
    // A toll of a carriage is older still.
    let debt = Debt {
        accrual_turn: OPENING - 2,
        outstanding: 4,
        ..toll.clone()
    };
    let mut progress = CarriageProgress::new(CarriageIntake::MarketShelf, 3, 4);
    let arrear = CarriageTollArrear { dispatch: 3, debt };
    progress.toll_arrears.push(arrear);
    table.carriage_progress.insert(7, progress);
    unblock(&mut firm);
    firm.world_mut().journal.clear();
    pay_retained(firm.ctx_mut());
    let company = Account::Group(firm.company);
    assert_eq!(debts_of(&firm, company), [(DebtKind::Commission, 5)]);
    assert!(firm.table().carriage_progress[&7].toll_arrears.is_empty());
    let paid = firm.world().journal.records().iter();
    let paid: Vec<_> = paid.map(|entry| (entry.kind, entry.amount)).collect();
    let ranked = [
        (TransferKind::Claim, 10),
        (TransferKind::Withdraw, 3),
        (TransferKind::CompanyTax, 7),
        (TransferKind::ShipperToll, 4),
        (TransferKind::ShipperToll, 5),
        (TransferKind::AgencyCommission, 1),
    ];
    assert_eq!(paid, ranked);
    // The tolls were deducted when they accrued.
    let turn = firm.world().get::<SimClock>().turn;
    let deducted = firm.table().company_tax.capitalized.indices_at(turn);
    assert_eq!(deducted.collect::<Vec<_>>(), [3, 4]);
}

#[test]
fn a_retained_company_closes_when_its_receiver_is_poor() {
    let mut firm = example_15();
    unblock(&mut firm);
    firm.world_mut().get_mut::<GroupTable>().cash.fill(0);
    opening(&mut firm);
    assert_eq!(kind(&firm), KIND_CLOSED_COMPANY);
    assert!(firm.table().intermediation.company_estates.is_empty());
}

#[test]
fn the_longest_serving_member_succeeds() {
    let mut firm = Firm::trading()
        .partner(0, 100, 0, 0)
        .hire(0, 0, 0)
        .hire(0, 0, 0)
        .hire(0, 0, 0);
    for (row, since) in [(1, 10), (2, 4), (3, 4)] {
        let row = firm.rows[row];
        let accounts = &mut firm.table_mut().partnership.accounts;
        accounts.get_mut(&row).unwrap().since = since;
    }
    leave(&mut firm, 0);
    let book = &firm.table().partnership;
    assert_eq!(book.partners(firm.company), [firm.rows[2]]);
    assert_eq!((firm.stake(2).stake, firm.stake(2).base), (0, 0));
    assert!(book.capital_debts.iter().all(|debt| debt.before_successor));
}

#[test]
fn a_capital_debt_taken_over_counts_from_the_takeover() {
    let mut firm = Firm::trading()
        .partner(0, 100, 0, 0)
        .hire(0, 0, 0)
        .cart(100);
    firm.dealer(40);
    dismiss(&mut firm, 0);
    dismiss(&mut firm, 1);
    let row = firm.rows[1];
    let passed = capital_of(&firm, member(&firm, 1));
    assert_eq!(passed, [(40, member(&firm, 0))]);
    assert!(firm.reload().save() == firm.sim.save());
    assert_eq!(oldest_age(firm.world(), row), 0);
    let weeks = firm.config().merchant_bankrupt_weeks;
    at(&mut firm, OPENING + weeks);
    let bankrupts = list_bankrupts(firm.ctx());
    assert_eq!(bankrupts, [(row, BankruptcyCause::OwnDebt)]);
}

#[test]
fn a_row_of_a_retained_company_is_not_hired() {
    let mut firm = example_15();
    let row = firm.rows[0];
    assert_eq!(retained_company_of(firm.world(), row), Some(firm.company));
    assert!(!row_available(firm.ctx(), row));
    unblock(&mut firm);
    opening(&mut firm);
    assert!(row_available(firm.ctx(), row));
}

/// Example 17 after the buyer has turned its deposit into a claim.
fn claim_on_the_first() -> Firm {
    let mut firm = deficit(Spent::Deposit);
    let contract = firm.table().prepaid.iter().rposition(|&coins| coins == 80);
    let contract = contract.unwrap();
    let table = firm.table_mut();
    table.prepaid[contract] = 0;
    let state = &mut table.intermediation;
    let terms = state.supply.get_mut(&state.supply_ids[contract]);
    terms.unwrap().closed_turn = Some(OPENING);
    firm.owes(DebtKind::Tax, Account::BankReserve(0), 80)
}

#[test]
fn a_claim_on_a_former_partner_passes_at_the_closure() {
    let mut firm = claim_on_the_first();
    dismiss(&mut firm, 1);
    assert_eq!(kind(&firm), KIND_CLOSED_COMPANY);
    let owed = capital_of(&firm, member(&firm, 0));
    assert_eq!(owed, [(40, member(&firm, 1))]);
    assert_eq!(debts_of(&firm, member(&firm, 1)), [(DebtKind::Tax, 80)]);

    let mut firm = claim_on_the_first();
    block(&mut firm);
    dismiss(&mut firm, 1);
    assert_eq!(kind(&firm), KIND_COMPANY_ESTATE);
    at(&mut firm, OPENING + 1);
    fall(&mut firm, 1);
    unblock(&mut firm);
    opening(&mut firm);
    let estate = Account::Group(estate_of(&firm, 1).0);
    assert_eq!(capital_of(&firm, member(&firm, 0)), [(40, estate)]);
    assert!(firm.reload().save() == firm.sim.save());
}

#[test]
fn a_lost_claim_on_a_former_partner_passes_in_its_estate() {
    let mut firm = claim_on_the_first();
    let former = firm.rows[0];
    settle_bankruptcy(firm.ctx_mut(), former, false);
    dismiss(&mut firm, 1);
    let estate = &firm.table().exits.estates[&former];
    let claims = estate.batches.iter().flat_map(|batch| &batch.claims);
    let creditors: Vec<_> = claims.map(|claim| (claim.creditor, claim.open)).collect();
    assert_eq!(creditors, [(member(&firm, 1), 40)]);
}

/// The estate of the first partner owes the company 40, and 20 of a loss it bore half of, and keeps
/// three units of its goods.
fn rights_in_an_estate() -> Firm {
    let mut firm = claim_on_the_first();
    let (former, home, currency) = (firm.rows[0], firm.home, firm.currency());
    let company = Account::Group(firm.company);
    settle_bankruptcy(firm.ctx_mut(), former, false);
    let mut claim = EstateClaim::new(PayRank::Operating, Account::BankReserve(0), (40, currency));
    claim.bearers = vec![(company, 20), (Account::BankReserve(0), 20)];
    estate::inherit_claims(firm.world_mut(), former, vec![claim]);
    let basis = InventoryBasis {
        book: 30,
        group: None,
        tax: None,
    };
    let lot = CargoLot::new(3, Some(basis));
    let held = ClientGoods::new(3, company, (home, 0), lot);
    estate::hold_for_clients(firm.ctx_mut(), former, vec![held]);
    firm
}

/// The first partner's estate gets coins and pays; what `heir` recovers and its units on shelves.
fn recover(firm: &mut Firm, heir: Account) -> (i64, i32) {
    let group = estate_of(firm, 0).0;
    firm.world_mut().get_mut::<GroupTable>().cash[group as usize] = 80;
    pay_all(firm, pay_estates);
    let records = firm.world().journal.records().iter();
    let paid = records.filter(|entry| {
        (entry.payer, entry.payee, entry.kind)
            == (Account::Group(group), heir, TransferKind::EstateRecovery)
    });
    (paid.map(|entry| entry.amount).sum(), firm.shelf_units(heir))
}

#[test]
fn what_estates_owe_and_keep_passes_with_the_company() {
    let mut firm = rights_in_an_estate();
    dismiss(&mut firm, 1);
    assert_eq!(kind(&firm), KIND_CLOSED_COMPANY);
    let heir = member(&firm, 1);
    let had = firm.shelf_units(heir);
    let (coins, units) = recover(&mut firm, heir);
    assert_eq!((coins, units - had), (60, 3));
    assert_eq!(firm.company_cash(), 0);
    assert_eq!(firm.shelf_units(Account::Group(firm.company)), 0);
    assert!(firm.reload().save() == firm.sim.save());
}

#[test]
fn what_estates_owe_and_keep_passes_to_an_estate() {
    let mut firm = rights_in_an_estate();
    block(&mut firm);
    dismiss(&mut firm, 1);
    at(&mut firm, OPENING + 1);
    fall(&mut firm, 1);
    // The heir's own estate owes the company too: that ends.
    let (row, currency) = (firm.rows[1], firm.currency());
    let mut claim = EstateClaim::new(PayRank::Operating, Account::BankReserve(0), (50, currency));
    claim.bearers = vec![
        (Account::Group(firm.company), 25),
        (Account::BankReserve(0), 25),
    ];
    estate::open_batch(firm.ctx_mut(), row);
    estate::inherit_claims(firm.world_mut(), row, vec![claim]);
    unblock(&mut firm);
    opening(&mut firm);
    assert_eq!(kind(&firm), KIND_CLOSED_COMPANY);
    let (group, claims) = estate_of(&firm, 1);
    assert!(claims.contains(&(PayRank::Operating, 25)));
    assert!(firm.reload().save() == firm.sim.save());

    // The same opening put the goods on a shelf.
    let heir = Account::Group(group);
    assert_eq!(firm.shelf_units(heir), 3);
    assert_eq!(recover(&mut firm, heir), (60, 3));
    let estate = &firm.table().exits.estates[&row];
    let markets = firm.world().get::<MarketStore>();
    let of_heir = markets.titled_lots().find(|(_, lot)| lot.owner == heir);
    let (cell, lot) = of_heir.unwrap();
    assert_eq!(lot.basis.unwrap().book, 30);
    let batch = estate.batches.last().unwrap();
    assert_eq!((batch.week, batch.lots.len()), (NEXT_OPENING, 1));
    let units = markets.owned_units(cell);

    // Its creditors are paid from the sale.
    let left = |firm: &Firm| -> i64 {
        let claims = estate_of(firm, 1).1;
        claims.iter().map(|(_, open)| open).sum()
    };
    let owed = left(&firm);
    let groups = firm.world_mut().get_mut::<GroupTable>();
    let node = groups.node[group as usize];
    let buyer = groups.add(KIND_COMPANY, node, -1, 1_000_000, false);
    firm.world_mut().get_mut::<MarketStore>().price[cell] = 9;
    let order = MarketOrder {
        buyer: Account::Group(buyer),
        cell,
        units,
        limit: i32::MAX,
    };
    clear_market_order(firm.ctx_mut(), order).unwrap();
    pay_all(&mut firm, pay_estates);
    assert_eq!(firm.shelf_units(heir), 0);
    assert!(left(&firm) < owed);
}

#[test]
fn a_retained_company_survives_a_load() {
    let close = |ctx: &mut SimContext| {
        ctx.world.get_mut::<SimClock>().turn = NEXT_OPENING;
        begin_turn(ctx).unwrap();
    };
    let mut firm = example_15();
    unblock(&mut firm);
    let mut loaded: Simulation = firm.reload();
    assert!(loaded.save() == firm.sim.save());
    close(loaded.context_mut());
    close(firm.ctx_mut());
    assert_eq!(kind(&firm), KIND_CLOSED_COMPANY);
    assert!(loaded.save() == firm.sim.save());
}

/// The former owner's claim is paid from what the company has; the rest is lost.
#[test]
fn a_spin_off_claim_does_not_pass() {
    let mut firm = Firm::trading()
        .partner(0, 100, 0, 0)
        .company_coins(30)
        .wages(15);
    let (company, currency) = (firm.company, firm.currency());
    let home = firm.world().get::<GroupTable>().node[company as usize];
    let groups = firm.world_mut().get_mut::<GroupTable>();
    let owner = groups.add(KIND_COMPANY, home, -1, 0, false);
    let state = &mut firm.table_mut().intermediation;
    state.create_spin_off_claim(company, owner, currency, 105);
    dismiss(&mut firm, 0);
    let had = firm.world().get::<GroupTable>().cash[owner as usize];
    assert_eq!((had, firm.cash(0)), (15, 0));
    assert_eq!(debts_of(&firm, member(&firm, 0)), []);
    let losses = &firm.table().intermediation.liquidation_write_offs;
    let losses: Vec<_> = losses
        .iter()
        .map(|debt| (debt.kind, debt.outstanding))
        .collect();
    assert_eq!(losses, [(DebtKind::SpinOff, 90)]);
    assert!(firm.reload().save() == firm.sim.save());
    assert_eq!(kind(&firm), KIND_CLOSED_COMPANY);
}

#[test]
fn a_late_payment_of_capital_is_the_receivers_own() {
    let mut firm = Firm::trading().partner(0, 100, 0, 0);
    let (creditor, currency) = (member(&firm, 0), firm.currency());
    let debtor = firm.next_row();
    let debt = CapitalDebt {
        debtor: Account::Merchant(debtor),
        creditor,
        currency,
        made: OPENING - 13,
        taken_over: Some(OPENING - 1),
        before_successor: false,
        outstanding: 30,
    };
    firm.table_mut().partnership.capital_debts.push(debt);
    let agents = firm.world_mut().get_mut::<AgentTable>();
    agents.destination[debtor as usize] = -1;
    agents.cash[debtor as usize] = 30;
    pay_all(&mut firm, collect_own_debts);
    assert_eq!((firm.cash(0), firm.account(0).own), (30, 30));
}

#[test]
fn a_toll_passes_with_its_dispatch() {
    let mut firm = Firm::trading().partner(0, 100, 0, 0);
    let toll = Debt {
        debtor: Account::Group(firm.company),
        creditor: Account::BankReserve(0),
        currency: firm.currency(),
        kind: DebtKind::Toll,
        accrual_turn: OPENING - 1,
        row: Some(firm.rows[0]),
        outstanding: 7,
    };
    let mut progress = CarriageProgress::new(CarriageIntake::MarketShelf, 0, 0);
    let debt = toll.clone();
    progress
        .toll_arrears
        .push(CarriageTollArrear { dispatch: 0, debt });
    firm.table_mut().carriage_progress.insert(0, progress);
    dismiss(&mut firm, 0);
    assert_eq!(kind(&firm), KIND_CLOSED_COMPANY);
    let tolls = &firm.table().carriage_progress[&0].toll_arrears;
    let tolls: Vec<_> = tolls
        .iter()
        .map(|toll| (toll.dispatch, &toll.debt))
        .collect();
    let passed = Debt {
        debtor: member(&firm, 0),
        ..toll
    };
    assert_eq!(tolls, [(0, &passed)]);
}

/// What an old debt to the heir itself would have got goes to the other former partners.
#[test]
fn an_older_debt_to_the_heir_takes_no_part_from_the_others() {
    let mut firm = Firm::trading().partner(0, 0, 50, 0).lots(0, 50);
    let former = old_debt(&mut firm, 100);
    old_debt(&mut firm, 100);
    let heir = member(&firm, 0);
    firm.table_mut().partnership.capital_debts[1].creditor = heir;
    dismiss(&mut firm, 0);
    assert_eq!(kind(&firm), KIND_CLOSED_COMPANY);
    assert_eq!(capital_of(&firm, heir), [(50, former)]);
    assert_eq!(lost(&firm, former), [50]);
}

/// The last member of a company that cannot close yet asks to leave: it waits, and nothing of it
/// has moved. Only a forced exit hands its goods and account over before the company closes.
#[test]
fn a_last_member_that_cannot_leave_yet_keeps_everything() {
    for (target, purchase) in [(false, false), (true, false), (true, true)] {
        let mut firm = Firm::trading()
            .company_coins(20)
            .partner(30, 100, 60, 40)
            .cart(50)
            .lots(0, 20);
        block(&mut firm);
        let (company, row, home) = (firm.company, firm.rows[0], firm.home);
        let groups = firm.world_mut().get_mut::<GroupTable>();
        let receiver = target.then(|| groups.add(KIND_COMPANY, home, -1, 0, false));
        let private = groups.add(KIND_PRIVATE_ENTERPRISE, home, -1, 0, false);
        assert!(private >= 0, "a receiver exists before the exit");
        let before = firm.world().sections();
        let left = release(firm.ctx_mut(), row, company, receiver, false, purchase);
        assert!(!left.unwrap());
        let state = &mut firm.table_mut().intermediation;
        assert!(state.pending_company_exits.remove(&row).is_some());
        assert!(firm.world().sections() == before);
    }
}

use crate::agents::land::LandState;
use crate::agents::plots::{plot_closed, plot_for, take_plot, Plot};

fn leave_company_plot(firm: &mut Firm) {
    let (node, company) = (firm.home, Account::Group(firm.company));
    let n = node as usize;
    let world = firm.world_mut();
    let land = world.get_mut::<LandState>();
    land.used[n] = land.used[n].max(1);
    land.plots[n] = land.used[n] + land.player_plots[n];
    plot_closed(world, node, company, -1);
}

fn company_plot_buyer(firm: &mut Firm) -> (Account, Plot) {
    let node = firm.home;
    let groups = firm.world_mut().get_mut::<GroupTable>();
    let buyer = Account::Group(groups.add(KIND_COMPANY, node, -1, 1_000_000_000, false));
    let plot = plot_for(firm.world(), (firm.nodes(), firm.config()), node, buyer)
        .expect("the closed workshop plot");
    (buyer, plot)
}

#[test]
fn an_estate_of_a_company_sells_and_pays_its_debts() {
    let mut firm = Firm::trading().partner(0, 100, 0, 0);
    let (node, company) = (firm.home, Account::Group(firm.company));
    leave_company_plot(&mut firm);
    block(&mut firm);
    dismiss(&mut firm, 0);
    assert_eq!(kind(&firm), KIND_COMPANY_ESTATE);
    assert_eq!(firm.company_cash(), 0);

    let (buyer, plot) = company_plot_buyer(&mut firm);
    let price = plot.cost();
    let creditor = Account::Group(1);
    let mut firm =
        firm.owes(DebtKind::Commission, creditor, price)
            .owes(DebtKind::Claim, creditor, 5);
    assert!(price > 5);
    let ctx = firm.ctx_mut();
    let place = (ctx.services.get(), &ctx.services.database.config);
    assert_eq!(
        take_plot(
            &mut ctx.world,
            place,
            plot,
            node,
            buyer,
            TransferKind::Construction
        ),
        Some(price)
    );
    assert_eq!(firm.company_cash(), price);
    firm.world_mut().journal.clear();
    pay_retained(firm.ctx_mut());

    assert_eq!(debts_of(&firm, company), [(DebtKind::Commission, 5)]);
    assert_eq!(firm.company_cash(), 0);
    let paid = firm.world().journal.records().iter();
    let paid: Vec<_> = paid.map(|entry| (entry.kind, entry.amount)).collect();
    assert_eq!(
        paid,
        [
            (TransferKind::Claim, 5),
            (TransferKind::AgencyCommission, price - 5)
        ]
    );
}
