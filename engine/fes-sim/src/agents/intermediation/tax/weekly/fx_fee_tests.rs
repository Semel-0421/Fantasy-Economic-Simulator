//! The exchange fee of a tax or toll paid in another currency lowers the taxable profit once.
use super::*;
use crate::agents::facilities::OWNER_NPC;
use crate::agents::finance::IncomeTaxState;
use crate::agents::groups::{KIND_GUILD, KIND_TRADING_COMPANY};
use crate::agents::income_tax::{pay_severance_tax_arrears, reopen_facility_annual_windows};
use crate::agents::intermediation::arrears::claim_tests::close_week;
use crate::agents::intermediation::partnership::closing::{pay_retained, tests::block};
use crate::agents::intermediation::partnership::leaving::tests::dismiss;
use crate::agents::intermediation::partnership::rig::{Firm, OPENING};
use crate::agents::intermediation::tax::{TaxEntryKind, TaxJurisdictionPeriod};
use crate::agents::intermediation::TaxRegime;
use crate::agents::{AgentTable, BankState, FacilityTable, GroupTable};
use crate::economy::settlement::across::{CoinRoute, Exact};
use crate::economy::settlement::exchange::ExchangeBudget;
use crate::world::node_currency;
use fes_core::WorldLevel;

const FEE_PERMILLE: i64 = 100;

/// A company that owes `coins` to a treasury of another currency area since the opening.
struct Abroad(Firm);

impl Abroad {
    fn owes(kind: DebtKind, coins: i64) -> Self {
        let mut firm = Firm::trading().partner(100, 100, 0, 0).company_coins(400);
        firm.tax_period();
        let (nodes, home) = (firm.nodes(), firm.currency());
        let nations = nodes.level_start(WorldLevel::Nation);
        let foreign = |nation: &i32| node_currency(nodes, nations + nation) != home;
        let nation = (0..).find(foreign).unwrap();
        let currency = node_currency(nodes, nations + nation);
        let world = firm.world_mut();
        world.get_mut::<CurrencyState>().exchange_rate.fill(Fx::ONE);
        let reserves = &mut world.get_mut::<BankState>().international_reserve;
        reserves.fill(1_000);
        let debtor = match kind {
            DebtKind::SeveranceTax => Account::Merchant(firm.rows[0]),
            _ => Account::Group(firm.company),
        };
        firm.table_mut().intermediation.debts.push(Debt {
            debtor,
            creditor: Account::BankReserve(nation),
            currency,
            kind,
            accrual_turn: OPENING,
            row: None,
            outstanding: coins,
        });
        Self(firm)
    }

    /// Another company of the same kind and seat, with open books.
    fn other_company(&mut self) -> i32 {
        let (home, currency) = (self.0.home, self.0.currency());
        let groups = self.0.world_mut().get_mut::<GroupTable>();
        let other = groups.add(KIND_TRADING_COMPANY, home, -1, 0, false);
        self.open_books(other, OPENING, currency);
        other
    }

    fn open_books(&mut self, group: i32, start_turn: i32, currency: i32) {
        let key = TaxPeriodKey {
            taxpayer: Account::Group(group),
            start_turn,
        };
        let terms = TaxJurisdictionPeriod {
            nation: 0,
            currency,
            rate_permille: 200,
            end_turn: None,
        };
        assert!(self.0.table_mut().company_tax.open_period(key, terms));
    }

    fn debt(&mut self) -> &mut Debt {
        &mut self.0.table_mut().intermediation.debts[0]
    }

    fn work_for(&mut self, row: i32, group: i32) {
        self.0.world_mut().get_mut::<AgentTable>().group[row as usize] = group;
    }

    /// The end of the given week after the opening, as `finish_turn` does it.
    fn finish_week(&mut self, week: i32) {
        let ctx = self.0.ctx_mut();
        ctx.world.get_mut::<SimClock>().turn = OPENING + week;
        pay_retained(ctx);
        close_week(ctx, Fx::from_permille(FEE_PERMILLE));
    }

    fn fees_paid(&self) -> Vec<i64> {
        let records = self.0.world().journal.records().iter();
        let fees = records.filter(|record| record.kind == TransferKind::FxFee);
        fees.map(|record| record.amount).collect()
    }

    /// The week after the opening and the coins of each exchange fee in the tax books.
    fn fees_deducted(&self) -> Vec<(i32, i64)> {
        let entries = self.0.table().company_tax.accruals().iter();
        let fees = entries.filter(|entry| entry.kind == TaxEntryKind::ExchangeFee);
        let coins = TaxAmount::from_coins(1).raw();
        fees.map(|fee| (fee.week - OPENING, (fee.amount.raw() / coins) as i64))
            .collect()
    }

    /// The company whose books hold each exchange fee.
    fn deducting(&self) -> Vec<Account> {
        let entries = self.0.table().company_tax.accruals().iter();
        let fees = entries.filter(|entry| entry.kind == TaxEntryKind::ExchangeFee);
        fees.map(|fee| fee.period.taxpayer).collect()
    }

    fn paid_and_deducted(kind: DebtKind) -> (Vec<i64>, Vec<(i32, i64)>) {
        let mut abroad = Self::owes(kind, 40);
        for week in 1..=3 {
            abroad.finish_week(week);
        }
        assert!(abroad.0.table().intermediation.debts.is_empty());
        (abroad.fees_paid(), abroad.fees_deducted())
    }
}

#[test]
fn the_fee_of_a_late_company_tax_is_deducted_in_the_next_week() {
    let books = Abroad::paid_and_deducted(DebtKind::Tax);
    assert_eq!(books, (vec![4], vec![(2, 4)]));
}

#[test]
fn the_fee_of_a_late_toll_is_deducted_in_the_next_week() {
    let books = Abroad::paid_and_deducted(DebtKind::Toll);
    assert_eq!(books, (vec![4], vec![(2, 4)]));
}

#[test]
fn the_fee_of_a_late_severance_tax_is_deducted_in_the_next_week() {
    let books = Abroad::paid_and_deducted(DebtKind::SeveranceTax);
    assert_eq!(books, (vec![4], vec![(2, 4)]));
}

/// The use of a right abroad (era change R14), bought once the books of the week are read.
#[test]
fn the_fee_of_a_royalty_abroad_is_deducted_in_the_next_week() {
    let mut abroad = Abroad::owes(DebtKind::Toll, 40);
    let seller = abroad.0.table_mut().intermediation.debts.remove(0).creditor;
    let ends = (Account::Group(abroad.0.company), seller);
    abroad.finish_week(1);
    let ctx = abroad.0.ctx_mut();
    let (nodes, mut config) = (
        ctx.services.get::<NodeTable>(),
        ctx.services.database.config.clone(),
    );
    config.exchange_fee = Fx::from_permille(FEE_PERMILLE);
    let route = CoinRoute::between(&ctx.world, (nodes, &config), ends).unwrap();
    let fill = route.pay(&mut ctx.world, (40, TransferKind::Royalty), Exact::Whole);
    assert_eq!((fill.source, fill.destination, fill.fee), (40, 40, 4));
    abroad.finish_week(2);
    abroad.finish_week(3);
    assert_eq!(abroad.fees_deducted(), [(2, 4)]);
}

#[test]
fn a_retained_company_deducts_the_fee_of_its_tax_once() {
    let mut abroad = Abroad::owes(DebtKind::Tax, 40);
    block(&mut abroad.0);
    dismiss(&mut abroad.0, 0);
    let estates = &abroad.0.table().intermediation.company_estates;
    assert!(estates.contains_key(&abroad.0.company));
    let company = abroad.0.company as usize;
    abroad.0.world_mut().get_mut::<GroupTable>().cash[company] = 100;
    for week in 1..=3 {
        abroad.finish_week(week);
    }
    assert_eq!(abroad.fees_paid().len(), 1);
    assert_eq!(abroad.fees_deducted(), [(1, abroad.fees_paid()[0])]);
}

/// Its yearly window has counted the fee in the facility's coins.
#[test]
fn a_fee_paid_under_the_yearly_tax_is_not_deducted_again_by_the_new_company_period() {
    const LAST_WEEK: i32 = WEEKS_PER_QUARTER - 1;
    let mut abroad = Abroad::owes(DebtKind::Toll, 40);
    let currency = abroad.0.currency();
    let home = abroad.0.home;
    let world = abroad.0.world_mut();
    let enterprise = world
        .get_mut::<GroupTable>()
        .add(KIND_GUILD, home, -1, 0, false);
    let facilities = world.get_mut::<FacilityTable>();
    (facilities.owner[0], facilities.group[0]) = (OWNER_NPC, enterprise);
    (facilities.node[0], facilities.cash[0]) = (home, 100);
    reopen_facility_annual_windows(world, &[0]);
    abroad.debt().debtor = Account::Facility(0);

    abroad.finish_week(LAST_WEEK);
    assert_eq!(abroad.fees_paid(), [4]);
    let world = abroad.0.world();
    let cash = world.get::<FacilityTable>().cash[0];
    let yearly = world.get::<IncomeTaxState>().facility_profit(0, cash);
    assert_eq!(yearly, -44);

    let opening = OPENING + WEEKS_PER_QUARTER;
    let state = &mut abroad.0.table_mut().intermediation;
    let (annual, quarterly) = (TaxRegime::Annual, TaxRegime::Quarterly);
    assert!(state.record_regime_boundary(enterprise, opening, annual, quarterly));
    abroad.open_books(enterprise, opening, currency);
    abroad.finish_week(WEEKS_PER_QUARTER);
    assert_eq!(abroad.fees_deducted(), []);
}

#[test]
fn the_fee_of_an_employed_merchant_stays_with_the_company_of_that_week() {
    for kind in [DebtKind::Toll, DebtKind::SeveranceTax] {
        for hired_again in [true, false] {
            let mut abroad = Abroad::owes(kind, 40);
            let (company, row) = (abroad.0.company, abroad.0.rows[0]);
            let other = abroad.other_company();
            abroad.debt().debtor = Account::Merchant(row);
            abroad.finish_week(1);
            abroad.work_for(row, if hired_again { other } else { -1 });
            abroad.finish_week(2);
            abroad.finish_week(3);
            assert_eq!(abroad.fees_deducted(), [(2, 4)]);
            assert_eq!(abroad.deducting(), [Account::Group(company)]);
        }
    }
}

/// In the game such a merchant pays its debts before the books of the week are read, so the
/// payment is made by hand here.
#[test]
fn a_company_does_not_deduct_the_fee_of_a_merchant_hired_after_it_paid() {
    let mut abroad = Abroad::owes(DebtKind::SeveranceTax, 40);
    let company = abroad.0.company;
    let Account::Merchant(row) = abroad.debt().debtor else {
        unreachable!("a merchant owes severance tax")
    };
    abroad.work_for(row, -1);
    abroad.finish_week(1);
    let debt = abroad.0.table_mut().intermediation.debts.remove(0);
    let ctx = abroad.0.ctx_mut();
    let nodes = ctx.services.get::<NodeTable>();
    let mut budget = ExchangeBudget::take(&mut ctx.world);
    let mut conversion = Conversion {
        budget: &mut budget,
        fee_rate: Fx::from_permille(FEE_PERMILLE),
    };
    let paid = pay_severance_tax_arrears(&mut ctx.world, nodes, &mut conversion, &debt);
    budget.put_back(&mut ctx.world);
    assert_eq!((paid, abroad.fees_paid()), (40, vec![4]));
    abroad.work_for(row, company);
    abroad.finish_week(2);
    assert_eq!(abroad.fees_deducted(), []);
}

#[test]
fn a_carried_fee_survives_a_save_and_is_deducted_once() {
    let mut abroad = Abroad::owes(DebtKind::Toll, 40);
    let (company, row) = (abroad.0.company, abroad.0.rows[0]);
    let other = abroad.other_company();
    abroad.debt().debtor = Account::Merchant(row);
    abroad.finish_week(1);
    abroad.0.sim = abroad.0.reload();
    abroad.work_for(row, other);
    for week in 2..=4 {
        abroad.finish_week(week);
    }
    assert_eq!(abroad.fees_deducted(), [(2, 4)]);
    assert_eq!(abroad.deducting(), [Account::Group(company)]);
}

#[test]
fn a_fee_of_a_payer_outside_the_company_tax_is_not_carried() {
    let mut abroad = Abroad::owes(DebtKind::Toll, 40);
    let player = Account::Player(abroad.0.currency());
    let world = abroad.0.world_mut();
    transfer(world, Account::Genesis, player, 100, TransferKind::Seeding);
    abroad.debt().debtor = player;
    abroad.finish_week(1);
    assert_eq!(abroad.fees_paid(), [4]);
    assert!(abroad.0.table().company_tax.pending_fx_fees.is_empty());
}
