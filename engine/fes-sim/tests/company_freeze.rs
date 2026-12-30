//! A test run stops at a payment that a bankrupt company may not make (founding design NC32).
use crate::common::companies::{add_workshop, families, plant, Plant, STANDINGS};
use crate::common::eras::{fund, mid, shelve};
use crate::common::{assert_conserved, build_sample};
use fes_sim::agents::companies::CompanyState::{Bankrupt, Open};
use fes_sim::agents::{FacilityTable, GroupTable};
use fes_sim::stats::{transfer, Account, Record, TransferKind};
use fes_sim::testing::companies::{check_freeze, pay_by_job, stand, withhold, Looked, Standing};
use fes_sim::world::NodeTable;
use fes_sim::{Simulation, WorldState};

const COINS: i64 = 1_000_000;

/// A company with coins and one workshop with as many, seated with a family.
struct Case {
    sim: Simulation,
    seat: i32,
    row: Account,
    shop: Account,
}

impl Case {
    fn of(standing: Standing) -> Self {
        let mut sim = build_sample(&[]);
        let family = families(&sim).next().expect("a family");
        let seat = sim.world().get::<GroupTable>().node[family as usize];
        let company = plant(&mut sim, seat, Plant::default());
        let shop = add_workshop(&mut sim, seat, company, "mill");
        fund(&mut sim, company as usize, 2 * COINS);
        let world = &mut sim.context_mut().world;
        world.get_mut::<GroupTable>().cash[company as usize] -= COINS;
        world.get_mut::<FacilityTable>().cash[shop] += COINS;
        stand(world, company, standing);
        Self {
            sim,
            seat,
            row: Account::Group(company),
            shop: Account::Facility(shop as i32),
        }
    }

    fn bankrupt() -> Self {
        Self::of((Bankrupt, false))
    }

    fn world(&mut self) -> &mut WorldState {
        &mut self.sim.context_mut().world
    }

    fn homes(&self) -> Account {
        Account::Households(self.seat)
    }

    fn state(&self) -> Account {
        Account::BankReserve(0)
    }

    fn abroad(&self) -> Account {
        let nodes = self.sim.context().services.get::<NodeTable>();
        Account::InternationalReserve(nodes.continent[self.seat as usize])
    }

    fn pay(&mut self, payer: Account, payee: Account, kind: TransferKind) {
        assert_eq!(transfer(self.world(), payer, payee, 10, kind), 10);
    }

    fn check(&self) -> Looked {
        self.check_from(Looked::default())
    }

    fn check_from(&self, from: Looked) -> Looked {
        check_freeze(self.sim.world(), from)
    }
}

#[test]
#[should_panic(expected = "frozen")]
fn a_payment_from_the_row_stops_the_run() {
    let mut case = Case::bankrupt();
    let (row, homes) = (case.row, case.homes());
    case.pay(row, homes, TransferKind::Upkeep);
    case.check();
}

#[test]
#[should_panic(expected = "frozen")]
fn a_payment_by_a_job_buffer_stops_the_run() {
    let mut case = Case::bankrupt();
    let entry = Record {
        payer: case.row,
        payee: case.homes(),
        amount: 10,
        kind: TransferKind::Wage,
        turn: case.sim.turn(),
    };
    pay_by_job(case.world(), entry);
    case.check();
}

#[test]
#[should_panic(expected = "frozen")]
fn a_dividend_of_a_waiting_facility_stops_the_run() {
    let mut case = Case::bankrupt();
    let (shop, row) = (case.shop, case.row);
    case.pay(shop, row, TransferKind::Dividend);
    case.check();
}

#[test]
#[should_panic(expected = "frozen")]
fn a_tax_on_profit_of_a_waiting_facility_stops_the_run() {
    let mut case = Case::bankrupt();
    let (shop, state) = (case.shop, case.state());
    case.pay(shop, state, TransferKind::Tax);
    case.check();
}

#[test]
#[should_panic(expected = "frozen")]
fn a_payment_to_its_own_workshop_stops_the_run() {
    let mut case = Case::bankrupt();
    let (row, shop) = (case.row, case.shop);
    case.pay(row, shop, TransferKind::StorageFee);
    case.check();
}

#[test]
#[should_panic(expected = "frozen")]
fn a_week_that_closes_with_such_a_payment_stops_too() {
    let mut case = Case::bankrupt();
    case.sim.step().expect("a week without one");
    // The next week opens with it: the turn is counted up first.
    let entry = Record {
        payer: case.row,
        payee: case.homes(),
        amount: 10,
        kind: TransferKind::Dividend,
        turn: case.sim.turn(),
    };
    pay_by_job(case.world(), entry);
    case.sim.step().expect("a week");
}

#[test]
fn wage_inputs_and_loan_of_a_waiting_facility_pass() {
    use TransferKind::{Fee, Interest, Purchase, Repay, Upkeep, Wage};
    let mut case = Case::bankrupt();
    let (shop, homes, state) = (case.shop, case.homes(), case.state());
    for kind in [Wage, Purchase, Upkeep, Fee] {
        case.pay(shop, homes, kind);
    }
    for kind in [Interest, Repay] {
        case.pay(shop, state, kind);
    }
    assert_eq!(case.check(), Looked::at(&case.sim.world().journal));
}

/// The bank posts its fee right after what it pays out, for a sale and for any other payment.
#[test]
fn the_exchange_fee_of_a_sale_of_the_row_passes() {
    for kind in [TransferKind::Purchase, TransferKind::CarriageDamages] {
        let mut case = Case::bankrupt();
        let (row, abroad) = (case.row, case.abroad());
        let homes = case.homes();
        case.pay(homes, abroad, kind);
        case.pay(abroad, row, kind);
        case.pay(row, abroad, TransferKind::FxFee);
        case.check();
    }
}

#[test]
#[should_panic(expected = "frozen")]
fn an_exchange_fee_of_the_row_without_a_receipt_stops_the_run() {
    let mut case = Case::bankrupt();
    let (row, abroad, homes) = (case.row, case.abroad(), case.homes());
    case.pay(homes, abroad, TransferKind::Purchase);
    case.pay(abroad, row, TransferKind::Purchase);
    case.pay(homes, abroad, TransferKind::Purchase);
    case.pay(row, abroad, TransferKind::FxFee);
    case.check();
}

#[test]
fn what_a_sale_of_the_row_withholds_passes() {
    let mut case = Case::bankrupt();
    let (row, homes) = (case.row, case.homes());
    case.pay(homes, row, TransferKind::Purchase);
    for kind in [TransferKind::MarketCommission, TransferKind::StorageFee] {
        case.pay(row, homes, kind);
    }
    case.check();
}

#[test]
fn an_input_bought_from_the_companys_own_shelf_passes() {
    let mut case = Case::bankrupt();
    let (shop, row) = (case.shop, case.row);
    case.pay(shop, row, TransferKind::Purchase);
    case.check();
}

#[test]
fn an_open_company_is_not_looked_at() {
    for standing in STANDINGS.into_iter().filter(|way| way.0 != Bankrupt) {
        let mut case = Case::of(standing);
        let (row, shop, homes) = (case.row, case.shop, case.homes());
        case.pay(row, homes, TransferKind::Upkeep);
        case.pay(shop, row, TransferKind::Dividend);
        case.check();
    }
}

#[test]
fn a_look_begins_where_the_last_one_ended() {
    let mut case = Case::bankrupt();
    let (row, homes) = (case.row, case.homes());
    case.pay(row, homes, TransferKind::Upkeep);
    let next = Looked::at(&case.sim.world().journal);
    assert_eq!(case.check_from(next), next);
}

/// What it paid while it was open takes nothing from what a later sale withholds.
#[test]
fn an_earlier_tax_leaves_what_the_next_look_finds_withheld() {
    let mut case = Case::of((Open, false));
    let (shop, homes, state) = (case.shop, case.homes(), case.state());
    case.pay(shop, state, TransferKind::Tax);
    let looked = case.check();
    let Account::Group(company) = case.row else {
        unreachable!("a company");
    };
    stand(case.world(), company, (Bankrupt, false));
    withhold(case.world(), shop, homes, 10);
    case.pay(shop, state, TransferKind::Tax);
    case.check_from(looked);
}

#[test]
#[should_panic(expected = "frozen")]
fn a_withheld_tax_is_not_paid_again_after_a_look() {
    let mut case = Case::bankrupt();
    let (shop, homes, state) = (case.shop, case.homes(), case.state());
    withhold(case.world(), shop, homes, 10);
    case.pay(shop, state, TransferKind::Tax);
    let looked = case.check();
    case.pay(shop, state, TransferKind::Tax);
    case.check_from(looked);
}

/// Every pass of a year meets it, the yearly ones too, with a workshop at work, goods to buy and a
/// merchant's or a family's purse beside it.
#[test]
fn a_bankrupt_company_lives_through_a_year_of_every_pass() {
    let mut case = Case::bankrupt();
    let (seat, grain) = (case.seat as usize, mid(&case.sim, "grain"));
    shelve(&mut case.sim, seat, grain, 100_000);
    let coins = case.row.spendable(case.sim.world());
    for week in 0..54 {
        case.sim.step().expect("a week");
        assert_conserved(&case.sim, &format!("week {week}"));
    }
    assert!(case.row.spendable(case.sim.world()) >= coins);
}
