use super::*;
use crate::agents::bank_seizure::dealer_bid;
use crate::agents::demand_forecast::RetailProjection;
use crate::agents::intermediation::{Debt, DebtKind};
use crate::agents::production::job::FacilityLack;
use crate::agents::ContractTable;
use crate::economy::markets::{WholesaleBidPass, WholesaleBids};
use crate::economy::pricing::demand::CurveMemo;
use crate::economy::{HouseholdCash, MarketStore};
use crate::schedule::TierSchedule;
use crate::seasons::sold_out::WeekDemand;
use crate::stats::{Account, Record, TransferKind};
use crate::world::{node_currency, NodeTable};
use crate::{Simulation, SimulationBuilder};
use fes_core::testing::flat_free_data_dir;
use fes_data::FileDataSource;

const THIN: u8 = 0;
const STOCK: u8 = 1;
const PRICE: i32 = 10_000;

/// A market with one dealer who has coins, and an empty shelf that its households ask for.
struct Market {
    sim: Simulation,
    node: i32,
    cell: usize,
    dealer: i32,
}

impl Market {
    fn new(style: u8) -> Self {
        let source = FileDataSource::new(flat_free_data_dir());
        let builder = SimulationBuilder::from_data(&source, 42).unwrap();
        let mut sim = builder.build().unwrap();
        let ctx = sim.context_mut();
        ctx.schedule = TierSchedule::every_turn();
        let node = ctx.services.get::<NodeTable>();
        let node = node.try_find("aur_n1_r1_c1").unwrap().0;
        let groups = ctx.world.get_mut::<GroupTable>();
        let dealer = groups.market_operator(node);
        let dealer = dealer.unwrap_or_else(|| groups.add_wholesaler(node));
        groups.cash[dealer as usize] = 100_000_000;
        let payer = ctx.world.household_account_node(node) as usize;
        let goods = &ctx.services.database.goods;
        let markets = ctx.world.get_mut::<MarketStore>();
        let start = markets.market_cell_start[node as usize] as usize;
        let keeps = |&cell: &usize| {
            let good = &goods[markets.cell_good[cell] as usize];
            good.traits.spoil_permille == 0
        };
        let cell = (start..).find(keeps).unwrap();
        let good = markets.cell_good[cell];
        for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
            markets.withdraw_owned(cell, lot.owner, lot.units);
        }
        (
            markets.price[cell],
            markets.good_base_price[good as usize],
            markets.good_base_demand[good as usize],
        ) = (PRICE, PRICE, 0);
        let homes = ctx.world.get_mut::<HouseholdCash>();
        homes.cash[payer] = 1_000_000;
        homes.pending_units[cell] = 100;
        ctx.world.get_mut::<Dispositions>().set_style(dealer, style);
        Self {
            sim,
            node,
            cell,
            dealer,
        }
    }

    fn ctx(&mut self) -> &mut SimContext {
        self.sim.context_mut()
    }

    fn account(&self) -> Account {
        Account::Group(self.dealer)
    }

    /// The dealer's coins and what it paid for this quarter's units, a coin each; the quarter then
    /// closes.
    fn close_quarter(&mut self, cash: i64, bought_coins: i64) {
        let dealer = self.dealer as usize;
        let ctx = self.ctx();
        ctx.clock_mut().turn = 12;
        let groups = ctx.world.get_mut::<GroupTable>();
        groups.cash[dealer] = cash;
        let rows = groups.count();
        let books = ctx.world.get_mut::<TradeBooks>();
        books.fit(rows);
        books.bought[dealer] += bought_coins;
        books.bought_coins[dealer] = bought_coins;
        close_week(ctx);
    }

    fn cash(&self) -> i64 {
        self.sim.world().get::<GroupTable>().cash[self.dealer as usize]
    }

    /// What the dealer has paid out, as tax and to whom else.
    fn paid(&self) -> (i64, Vec<(Account, i64)>) {
        let records = self.sim.world().journal.records().iter();
        let own = records.filter(|r| r.payer == self.account());
        let (tax, rest): (Vec<&Record>, Vec<&Record>) =
            own.partition(|r| r.kind == TransferKind::Tax);
        assert!(rest.iter().all(|r| r.kind == TransferKind::Dividend));
        (
            tax.iter().map(|r| r.amount).sum(),
            rest.iter().map(|r| (r.payee, r.amount)).collect(),
        )
    }

    fn owe(&mut self, outstanding: i64) {
        let (node, debtor) = (self.node, self.account());
        let ctx = self.ctx();
        let currency = node_currency(ctx.services.get::<NodeTable>(), node);
        let table = ctx.world.get_mut::<ContractTable>();
        table.intermediation.debts.push(Debt {
            debtor,
            creditor: Account::Households(node),
            currency,
            kind: DebtKind::Claim,
            accrual_turn: 0,
            row: None,
            outstanding,
        });
    }
}

#[test]
fn projection_seizure_and_facility_ask_the_same_margin() {
    for (style, offer) in [(THIN, 9_800), (STOCK, 9_200)] {
        let mut m = Market::new(style);
        let (node, cell, dealer) = (m.node, m.cell, m.dealer);
        let ctx = m.ctx();
        let first = |bids: &WholesaleBids| bids.quote(1, i64::MAX).price;
        let single = WholesaleBids::at(ctx, node, cell, dealer).unwrap();
        assert_eq!(first(&single), offer, "one cell");
        let mut curve = CurveMemo::default();
        let pass = WholesaleBidPass::build(ctx, &[node]);
        let mut many = Vec::new();
        pass.node_bids(
            ctx,
            &mut pass.scratch(ctx, &mut curve),
            node,
            dealer,
            &mut many,
        );
        let of_cell = many.iter().find(|(at, _)| *at == cell).unwrap();
        assert_eq!(first(&of_cell.1), offer, "the merchants' pass");
        let lack = FacilityLack {
            cell: cell as i32,
            units: 5,
            cap: i64::from(PRICE),
        };
        let lacks =
            WholesaleBids::with_facility_lacks(ctx, (node, cell), dealer, None, &[lack]).unwrap();
        assert_eq!(first(&lacks), offer, "for a facility");
        let seized = dealer_bid(&ctx.world, &ctx.services, &ctx.schedule, node, cell, 1);
        assert_eq!(seized.unwrap().price, offer, "a seizure");
    }
}

/// The partners' styles are no dealer's: a trading company buys a shelf at the least margin.
#[test]
fn a_style_of_another_kind_asks_no_margin() {
    use crate::agents::groups::KIND_TRADING_COMPANY;
    let mut m = Market::new(STOCK);
    let (node, dealer) = (m.node, m.dealer);
    let ctx = m.ctx();
    let groups = ctx.world.get_mut::<GroupTable>();
    let company = groups.add(KIND_TRADING_COMPANY, node, -1, 0, false);
    for style in 0..3 {
        let types = ctx.world.get_mut::<Dispositions>();
        types.set_style(company, style);
        let terms = DealerTerms::of(ctx, company);
        assert_eq!(terms.margin_permille, 0);
        assert_eq!(terms.stock_room(1_000, (1, 1)), i64::MAX);
    }
    assert_eq!(DealerTerms::of(ctx, dealer).margin_permille, 80);
}

fn units_bid(mut bids: WholesaleBids) -> i64 {
    let fills = std::iter::from_fn(|| {
        let fill = bids.quote(1_000, i64::MAX);
        bids.record_fill(fill.units);
        (fill.units > 0).then_some(fill.units)
    });
    fills.sum()
}

#[test]
fn the_stockpiler_stops_at_twelve_weeks_and_thin_at_four() {
    for (style, weeks) in [(THIN, 4), (STOCK, 12)] {
        let mut m = Market::new(style);
        let (node, cell, dealer, own) = (m.node, m.cell, m.dealer, m.account());
        let retail = RetailProjection::at(m.ctx(), node, cell);
        assert_eq!((retail.funded_sales, retail.period), (100, 1));
        let mut bids = |held: i32| {
            let markets = m.ctx().world.get_mut::<MarketStore>();
            let there = markets.owned_by(cell, own);
            assert!(markets.consign_owned(cell, own, held - there));
            units_bid(WholesaleBids::at(m.ctx(), node, cell, dealer).unwrap())
        };
        let most = weeks * 100;
        assert_eq!(bids(most - 150), 100, "a week's orders");
        assert_eq!(bids(most - 3), 3, "up to the weeks it aims at");
        assert_eq!(bids(most), 0, "and none beyond");
    }
}

#[test]
fn the_weeks_of_sales_count_the_market_s_own_rhythm() {
    let terms = DealerTerms {
        margin_permille: 0,
        stock_weeks: Some(4),
    };
    assert_eq!(terms.stock_room(10, (100, 1)), 390);
    assert_eq!(
        terms.stock_room(10, (100, 4)),
        90,
        "100 units in four weeks"
    );
    assert_eq!(terms.stock_room(0, (1, 8)), 1, "a rare sale is a unit");
    assert_eq!(terms.stock_room(500, (100, 1)), 0);
}

#[test]
fn a_dealer_sees_whether_its_market_went_short() {
    let mut m = Market::new(THIN);
    let (cell, dealer) = (m.cell, m.dealer as usize);
    let short = |m: &Market| m.sim.world().get::<TradeBooks>().unserved.clone();
    close_week(m.ctx());
    assert!(!short(&m).contains(&true));
    m.ctx().world.get_mut::<WeekDemand>().unmet[cell] = 1;
    close_week(m.ctx());
    m.ctx().world.get_mut::<WeekDemand>().unmet[cell] = 0;
    m.ctx().world.get_mut::<WeekDemand>().bid[cell] = 0;
    close_week(m.ctx());
    let short = short(&m);
    assert!(short[dealer], "one week is enough");
    assert_eq!(short.iter().filter(|&&short| short).count(), 1);
}

#[test]
fn the_margin_halves_twice_and_returns() {
    let mut m = Market::new(STOCK);
    let dealer = m.dealer as usize;
    let quarters = [
        ((100, true), 80, "no quarter before it"),
        ((90, false), 80, "fewer units, all served"),
        ((80, true), 40, "fewer units, some unserved"),
        ((70, true), 20, "again"),
        ((60, true), 20, "twice at most"),
        ((60, true), 40, "as many units"),
        ((10, true), 20, "fewer again"),
        ((20, false), 40, "one step a quarter"),
        ((20, false), 80, "back at its type's"),
        ((20, false), 80, "and no higher"),
    ];
    for ((bought, unserved), margin, why) in quarters {
        close_week(m.ctx());
        let books = m.ctx().world.get_mut::<TradeBooks>();
        books.bought[dealer] = bought;
        books.unserved[dealer] = unserved;
        m.close_quarter(0, 0);
        m.ctx().clock_mut().turn = 0;
        let terms = DealerTerms::of(m.sim.context(), dealer as i32);
        assert_eq!(terms.margin_permille, margin, "{why}");
    }
}

#[test]
fn the_hoard_goes_to_the_market_it_serves() {
    let mut m = Market::new(THIN);
    m.close_quarter(6_000, 5_000);
    let home = m.sim.world().household_account_node(m.node);
    assert_eq!(m.paid(), (100, vec![(Account::Households(home), 900)]));
    assert_eq!(m.cash(), 5_000, "thirteen weeks of its purchases");
    let books = m.sim.world().get::<TradeBooks>();
    assert_eq!(books.bought_coins[m.dealer as usize], 0, "a new quarter");
    m.close_quarter(5_000, 5_000);
    assert_eq!(m.cash(), 5_000, "nothing above its working money");
}

#[test]
fn an_idle_dealer_keeps_its_coins_and_buys_again() {
    let mut m = Market::new(THIN);
    let (node, cell, dealer) = (m.node, m.cell, m.dealer);
    let can_buy = |m: &mut Market| {
        let coins = m.cash();
        let bids = WholesaleBids::at(m.ctx(), node, cell, dealer).unwrap();
        bids.quote(1_000, coins).units
    };
    m.close_quarter(1_000_000, 0);
    assert_eq!((m.cash(), m.paid()), (1_000_000, (0, Vec::new())));
    assert!(can_buy(&mut m) > 0, "for its empty shelf");
    m.close_quarter(1_000_000, 1);
    assert_eq!(m.cash(), 1, "one that bought pays out as before");
    assert_eq!(can_buy(&mut m), 0);
}

#[test]
fn an_indebted_dealer_pays_nothing_out() {
    let mut m = Market::new(THIN);
    m.owe(1);
    m.close_quarter(6_000, 5_000);
    assert_eq!((m.cash(), m.paid()), (6_000, (0, Vec::new())));
    let contracts = m.ctx().world.get_mut::<ContractTable>();
    contracts.intermediation.debts[0].outstanding = 0;
    m.close_quarter(6_000, 5_000);
    assert_eq!(m.cash(), 5_000, "free of debt again");
}
