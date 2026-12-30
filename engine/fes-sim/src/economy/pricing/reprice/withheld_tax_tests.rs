//! Company tax on what a shop sale leaves its seller after the luxury tax.
use super::*;
use crate::agents::groups::KIND_TRADING_COMPANY;
use crate::agents::intermediation::agency::offer::FacilityRetailQuotes;
use crate::agents::intermediation::carriage::company_rate;
use crate::agents::intermediation::expected_profit::{
    expected_profit, ExpectedProfit, ProfitForecast, RetailDelivery,
};
use crate::agents::intermediation::tax::{
    TaxAmount, TaxEntryKind, TaxJurisdictionPeriod, TaxPeriodKey,
};
use crate::agents::intermediation::tax_books::accrue_week;
use crate::agents::ContractTable;
use crate::economy::markets::InventoryBasis;
use crate::schedule::TierSchedule;
use std::sync::Arc;

/// What a company paid for a unit, in the currency of the market.
pub(super) const COST: i64 = 7;

impl MarketFixture {
    /// Puts a seller under company tax at home.
    pub(super) fn tax(&mut self, seller: Account) {
        let Account::Group(group) = seller else {
            unreachable!("a company");
        };
        let ctx = self.sim.context_mut();
        let groups = ctx.world.get_mut::<GroupTable>();
        groups.kind[group as usize] = KIND_TRADING_COMPANY;
        let node = groups.node[group as usize];
        let period = TaxJurisdictionPeriod {
            nation: 0,
            currency: ctx.services.get::<NodeTable>().continent[node as usize],
            rate_permille: company_rate(ctx, group, 0),
            end_turn: None,
        };
        let key = TaxPeriodKey {
            taxpayer: seller,
            start_turn: 0,
        };
        let ledger = &mut ctx.world.get_mut::<ContractTable>().company_tax;
        assert!(ledger.open_period(key, period));
    }

    /// A company with so many units on the shelf.
    pub(super) fn company(&mut self, foreign: bool, units: i32) -> Account {
        let seller = self.seller(foreign, units, 20);
        self.tax(seller);
        let markets = self.sim.context_mut().world.get_mut::<MarketStore>();
        assert_eq!(markets.withdraw_owned(self.cell, seller, units), units);
        let basis = InventoryBasis {
            book: COST * i64::from(units),
            ..InventoryBasis::FREE
        };
        assert!(markets.consign_owned_at(self.cell, seller, units, Some(basis), Some(0)));
        seller
    }

    pub(super) fn charge(&mut self, commission_permille: i32, storage_permille: i32) {
        let ctx = self.sim.context_mut();
        let config = &mut Arc::make_mut(&mut ctx.services.database).config;
        config.market_commission_permille = commission_permille;
        config.market_storage_permille_per_week = storage_permille;
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.commission_permille = commission_permille;
        markets.storage_permille_per_week = storage_permille;
    }

    pub(super) fn close_books(&mut self) {
        let ctx = self.sim.context_mut();
        accrue_week(&mut ctx.world, ctx.services.get::<NodeTable>());
    }

    /// The week's entries of a seller in the currency of the market, in coins.
    fn entries(&self, seller: Account) -> Vec<(TaxEntryKind, i64)> {
        let ledger = &self.sim.world().get::<ContractTable>().company_tax;
        let own = ledger
            .accruals()
            .iter()
            .filter(|entry| entry.actor == seller);
        let here = own.filter(|entry| entry.currency == 0);
        let coins = |raw: i128| (raw / i128::from(Fx::ONE_RAW)) as i64;
        here.map(|entry| (entry.kind, coins(entry.amount.raw())))
            .collect()
    }

    pub(super) fn fees(&self, seller: Account) -> Vec<i64> {
        let fees = self.entries(seller).into_iter();
        fees.filter(|(kind, _)| *kind == TaxEntryKind::Fee)
            .map(|(_, coins)| coins)
            .collect()
    }

    pub(super) fn taxable(&self, seller: Account) -> i64 {
        let signed = |(kind, coins): (TaxEntryKind, i64)| match kind.is_revenue() {
            true => coins,
            false => -coins,
        };
        self.entries(seller).into_iter().map(signed).sum()
    }
}

#[test]
fn a_company_is_taxed_on_a_sale_without_the_luxury_tax_withheld() {
    for foreign in [false, true] {
        let mut rig = MarketFixture::new(1_000, 60, 20);
        rig.charge(50, 50);
        let seller = rig.company(foreign, 3);
        crate::economy::settlement::accrue_storage(rig.sim.context_mut()).unwrap();
        assert_eq!(rig.buy(3), 3);
        rig.close_books();
        let ctx = rig.sim.context();
        let rent = ctx.world.journal.accruals().iter();
        let rent = rent.filter(|due| due.payer == seller).map(|due| due.amount);
        let storage: i64 = rent.sum();
        let commission = posted(ctx, TransferKind::MarketCommission);
        assert_eq!(
            (posted(ctx, TransferKind::Tax), commission, storage),
            (4, 2, 3)
        );
        let profit = 60 - 4 - commission - storage - 3 * COST;
        assert_eq!(rig.taxable(seller), profit, "abroad: {foreign}");
    }
}

/// The foreign sale leaves nothing to convert, so no currency flow links it to its charges.
#[test]
fn a_sale_that_leaves_no_receipt_deducts_its_tax() {
    let mut rig = MarketFixture::new(1, 4, 0);
    rig.charge(0, 500);
    let config = &mut Arc::make_mut(&mut rig.sim.context_mut().services.database).config;
    config.luxury_tax = Fx::from_permille(500);
    let seller = rig.company(true, 1);
    let ctx = rig.sim.context_mut();
    ctx.world.get_mut::<CurrencyState>().exchange_rate[1] = Fx::from_int(4);
    crate::economy::settlement::accrue_storage(ctx).unwrap();
    ctx.world.get_mut::<MarketStore>().price[rig.cell] = 4;
    assert_eq!(rig.buy(1), 1);
    rig.close_books();
    let ctx = rig.sim.context();
    assert!(ctx.world.journal.foreign_flows().is_empty());
    assert_eq!(posted(ctx, TransferKind::Tax), 2);
    assert_eq!(rig.fees(seller), [2]);
}

#[test]
fn only_a_company_whose_sale_is_taxed_deducts() {
    for (allowance, fees) in [(20, vec![4]), (60, vec![])] {
        let mut rig = MarketFixture::new(0, 60, allowance);
        rig.charge(0, 0);
        let seller = rig.company(false, 3);
        assert_eq!(rig.buy(3), 3);
        rig.close_books();
        assert_eq!(rig.fees(seller), fees, "necessities of {allowance}");
    }
    let mut rig = MarketFixture::new(0, 60, 20);
    let seller = rig.seller(false, 3, 20);
    assert_eq!(rig.buy(3), 3);
    rig.close_books();
    assert_eq!(posted(rig.sim.context(), TransferKind::Tax), 4);
    assert_eq!(rig.entries(seller), [], "a seller outside company tax");
}

#[test]
fn the_deductions_of_a_place_add_up_to_its_tax() {
    for foreign in [false, true] {
        let mut rig = MarketFixture::new(1_000, 60, 20);
        rig.charge(0, 0);
        let first = rig.company(false, 1);
        let second = rig.company(foreign, 2);
        assert_eq!(rig.buy(3), 3);
        rig.close_books();
        assert_eq!([first, second].map(|seller| rig.fees(seller)), [[1], [3]]);
        assert_eq!(posted(rig.sim.context(), TransferKind::Tax), 4);
    }
}

#[test]
fn a_week_deducts_only_its_own_sales() {
    let mut rig = MarketFixture::new(0, 120, 20);
    rig.charge(0, 0);
    let seller = rig.company(false, 6);
    for turn in 0..2 {
        rig.sim.context_mut().clock_mut().turn = turn;
        assert_eq!(rig.buy(3), 3);
        rig.close_books();
    }
    assert_eq!(rig.fees(seller), [4, 4]);
    let noted = [0, 1].map(|sale| rig.sim.world().journal.withheld_tax(sale));
    assert_eq!(noted, [None, Some(4)], "the notes of the last week");
}

/// The consignor has the revenue of what an agent sells, so it bears the tax.
#[test]
fn the_consignor_deducts_the_tax_of_an_agency_sale() {
    let mut rig = MarketFixture::new(0, 100_000, 0);
    rig.charge(0, 0);
    let consignor = domestic_agency(&mut rig, 100);
    rig.tax(consignor);
    let agent = Account::Group(rig.sim.world().get::<GroupTable>().count() as i32 - 1);
    rig.tax(agent);
    rig.sim.context_mut().world.get_mut::<MarketStore>().price[rig.cell] = 100;
    assert_eq!(rig.buy(4), 4);
    rig.close_books();
    let ctx = rig.sim.context();
    let kinds = [TransferKind::Tax, TransferKind::AgencyCommission];
    let [tax, commission] = kinds.map(|kind| posted(ctx, kind));
    assert_eq!((tax, commission), (40, 40));
    assert_eq!(rig.taxable(consignor), 400 - tax - commission);
    assert_eq!(
        rig.entries(agent),
        [(TaxEntryKind::AgencyRevenue, commission)]
    );
}

/// Without commission, rent and freight the retail forecast and the books of the week agree: the
/// same profit after the same rate.
#[test]
fn the_forecast_and_the_books_tax_a_sale_alike() {
    let mut rig = MarketFixture::new(0, 100, 0);
    rig.charge(0, 0);
    let ctx = rig.sim.context_mut();
    ctx.clock_mut().turn = 1;
    ctx.schedule = TierSchedule::every_turn();
    let good = ctx.world.get::<MarketStore>().cell_good[rig.cell];
    let database = Arc::make_mut(&mut ctx.services.database);
    database.goods[good as usize].traits.is_luxury = true;
    // Whole coins of tax, so that the books round nothing.
    database.config.luxury_tax = Fx::from_ratio(1, 4);
    // Only the households of the place shop.
    let homes = ctx.world.get_mut::<HouseholdCash>();
    let coins = std::mem::take(&mut homes.cash[rig.payer]);
    homes.cash.fill(0);
    homes.cash[rig.payer] = coins;
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.weekly_demand[rig.cell] = 1_000;
    markets.good_base_demand[good as usize] = 1_000;
    let seller = rig.company(false, 5);
    let Account::Group(group) = seller else {
        unreachable!("a company");
    };
    let ctx = rig.sim.context();
    let shelf = ctx.world.get::<MarketStore>();
    let lot = shelf.quote_owned(rig.cell, Account::Genesis, 5)[0];
    let home = RetailDelivery {
        market: rig.market as i32,
        weeks: 0,
        surviving_share: i128::from(Fx::ONE_RAW),
        freight: TaxAmount::default(),
    };
    let quotes = FacilityRetailQuotes::default();
    let forecast = quotes.proceeds_before(ctx, rig.cell, lot, 5, home, 1);
    let rate = company_rate(ctx, group, 1);
    assert!(rate > 0);
    assert_eq!(rig.buy(5), 5);
    rig.close_books();
    assert_eq!(posted(rig.sim.context(), TransferKind::Tax), 25);
    // The forecast leaves the cost of the goods to its caller.
    let earned = ProfitForecast {
        revenue: TaxAmount::from_coins(rig.taxable(seller) + 5 * COST),
        ..ProfitForecast::default()
    };
    assert_eq!(
        forecast,
        expected_profit(earned, rate, ExpectedProfit::ZERO)
    );
}
