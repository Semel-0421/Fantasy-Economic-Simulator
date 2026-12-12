use super::*;
use crate::agents::money_ledger::state_account;
use crate::agents::{groups::KIND_PRIVATE_ENTERPRISE, BankState, GroupTable};
use crate::economy::pricing::{demand::CurveMemo, foreign::MarketExchange};
use crate::economy::{CurrencyState, HouseholdCash};
use crate::stats::{Account, TransferKind};
use crate::world::{NodeBanks, NodeTable};
use crate::{SimContext, Simulation};

struct MarketFixture {
    sim: Simulation,
    market: usize,
    cell: usize,
    payer: usize,
    home: i32,
    operator: Account,
}

impl MarketFixture {
    fn new(reserve: i64, available: i64, allowance: i64) -> Self {
        let mut sim = crate::stats::journal_tests::fixture();
        let ctx = sim.context_mut();
        let config = &mut std::sync::Arc::make_mut(&mut ctx.services.database).config;
        config.luxury_tax = Fx::from_permille(100);
        config.exchange_fee = Fx::from_permille(50);
        let nodes = ctx.services.get::<NodeTable>();
        let banks = ctx.services.get::<NodeBanks>();
        let market = (0..nodes.count())
            .find(|&node| {
                nodes.continent[node] == 0
                    && banks.nation_of(nodes, node as i32) >= 0
                    && ctx.world.get::<MarketStore>().market_cell_count[node] > 0
            })
            .unwrap();
        let home = nodes
            .continent
            .iter()
            .position(|&currency| currency == 1)
            .unwrap() as i32;
        let operator = Account::Group(
            ctx.world
                .get_mut::<GroupTable>()
                .add_wholesaler(market as i32),
        );
        let currency = ctx.world.get_mut::<CurrencyState>();
        currency.exchange_rate[0] = Fx::ONE;
        currency.exchange_rate[1] = Fx::from_ratio(1, 2);
        ctx.world.get_mut::<BankState>().international_reserve[1] = reserve;
        let payer = ctx.world.household_account_node(market as i32) as usize;
        let cash = ctx.world.get_mut::<HouseholdCash>();
        cash.cash[payer] = available;
        cash.desired_necessity[payer] = allowance;
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.lots = Default::default();
        let cell = markets.market_cell_start[market] as usize;
        markets.price[cell] = 20;
        ctx.world.journal.clear();
        Self {
            sim,
            market,
            cell,
            payer,
            home,
            operator,
        }
    }

    fn seller(&mut self, foreign: bool, units: i32, intake: i32) -> Account {
        let ctx = self.sim.context_mut();
        let at = if foreign {
            self.home
        } else {
            self.market as i32
        };
        let seller = Account::Group(ctx.world.get_mut::<GroupTable>().add(
            KIND_PRIVATE_ENTERPRISE,
            at,
            -1,
            0,
            false,
        ));
        let markets = ctx.world.get_mut::<MarketStore>();
        markets.price[self.cell] = intake;
        assert!(markets.consign_owned(self.cell, seller, units));
        markets.price[self.cell] = 20;
        seller
    }

    fn buy(&mut self, units: i64) -> i64 {
        let ctx = self.sim.context_mut();
        let market_store = ctx.world.get_mut::<MarketStore>();
        let mut markets = std::mem::replace(market_store, MarketStore::new(0, 0, 0));
        let household = ctx.world.get_mut::<HouseholdCash>();
        let mut cash = std::mem::replace(household, HouseholdCash::new(0, 0));
        let mut books = Books {
            fx: MarketExchange::new(&mut ctx.world, &ctx.services, &markets, 0),
            markets: &mut markets,
            cash: &mut cash,
            necessity_wanted: &mut [],
            necessity_met: &mut [],
            curve: &mut CurveMemo::default(),
        };
        let bought = buy(&mut books, self.market, self.market, self.cell, units);
        books.fx.finish();
        *ctx.world.get_mut::<MarketStore>() = markets;
        *ctx.world.get_mut::<HouseholdCash>() = cash;
        crate::agents::purses_systems::settle_spending(ctx);
        bought
    }
}

fn money(ctx: &SimContext) -> [i64; 2] {
    let nodes = ctx.services.get::<NodeTable>();
    let mut total = [0; 2];
    for (account, amount) in Account::balances(&ctx.world) {
        total[nodes.continent[account.node(&ctx.world) as usize] as usize] += amount;
    }
    total
}

fn posted(ctx: &SimContext, kind: TransferKind) -> i64 {
    ctx.world
        .journal
        .records()
        .iter()
        .filter(|record| record.kind == kind)
        .map(|record| record.amount)
        .sum()
}

#[test]
fn foreign_household_lots_share_the_destination_reserve() {
    let mut rig = MarketFixture::new(160, 120, 0);
    let first = rig.seller(true, 3, 20);
    let second = rig.seller(true, 3, 14);
    let ctx = rig.sim.context_mut();
    let config = &mut std::sync::Arc::make_mut(&mut ctx.services.database).config;
    config.market_commission_permille = 56;
    config.market_storage_permille_per_week = 50;
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.commission_permille = 56;
    markets.storage_permille_per_week = 50;
    markets
        .assess_storage_week(0, |_, _| Some(rig.operator))
        .unwrap();
    assert_eq!(markets.storage_owed(rig.cell, first), 3);
    assert_eq!(markets.storage_owed(rig.cell, second), 2);
    let opening = money(ctx);
    let market_reserve = ctx.world.get::<BankState>().international_reserve[0];
    assert_eq!(rig.buy(6), 5);
    let ctx = rig.sim.context();
    let markets = ctx.world.get::<MarketStore>();
    assert_eq!(markets.owned_by(rig.cell, first), 0);
    assert_eq!(markets.owned_by(rig.cell, second), 1);
    assert_eq!(ctx.world.get::<HouseholdCash>().cash[rig.payer], 20);
    assert_eq!(money(ctx), opening);
    let reserves = &ctx.world.get::<BankState>().international_reserve;
    assert_eq!(reserves, &[market_reserve + 80, 8]);
    let tax_account = state_account(
        ctx.services.get::<NodeTable>(),
        ctx.services.get::<NodeBanks>(),
        rig.market as i32,
    );
    for leg in ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|record| record.kind == TransferKind::Tax)
    {
        assert_eq!(leg.payee, tax_account);
    }
    assert_eq!(posted(ctx, TransferKind::Tax), 10);
    assert_eq!(posted(ctx, TransferKind::MarketCommission), 5);
    assert_eq!(posted(ctx, TransferKind::StorageFee), 5);
    assert_eq!(posted(ctx, TransferKind::FxFee), 8);
    assert_eq!(
        ctx.world
            .journal
            .goods()
            .iter()
            .map(|sale| sale.value)
            .sum::<i64>(),
        100
    );

    crate::pipeline::finish_turn(rig.sim.context_mut()).unwrap();
    let db = (*rig.sim.context().services.database).clone();
    let map = (*rig.sim.context().services.map).clone();
    let bytes = rig.sim.save();
    let mut loaded = Simulation::load(db, map, &bytes).unwrap();
    let shelf = loaded.world().get::<MarketStore>();
    assert_eq!(shelf.owned_by(rig.cell, second), 1);
    assert!(shelf
        .quote_owned(rig.cell, Account::Households(rig.payer as i32), 1)
        .is_empty());
    assert_eq!(loaded.save(), bytes);
    let records = loaded.world().journal.records().to_vec();
    let closing_turn = loaded.context().turn();
    crate::stats::JournalArchive::close(loaded.context_mut(), Default::default());
    let archived = loaded
        .world()
        .journal_archive
        .read_period(closing_turn)
        .unwrap()
        .unwrap();
    assert_eq!(archived.journal.records(), records);
}

#[test]
fn r7_taxes_foreign_fills_on_gross_and_leaves_domestic_allowance() {
    for (reserve, expected) in [(35, 0), (36, 1)] {
        let mut rig = MarketFixture::new(reserve, 40, 20);
        let foreign = rig.seller(true, 1, 20);
        rig.seller(false, 1, 20);
        assert_eq!(rig.buy(2), expected + 1);
        let ctx = rig.sim.context();
        assert_eq!(posted(ctx, TransferKind::Tax), 2 * expected);
        assert_eq!(
            ctx.world.get::<MarketStore>().owned_by(rig.cell, foreign),
            1 - expected as i32
        );
    }
}

#[test]
fn domestic_only_households_keep_weekly_luxury_tax() {
    let mut rig = MarketFixture::new(36, 40, 20);
    let first = rig.seller(false, 1, 20);
    let second = rig.seller(false, 1, 20);
    assert_eq!(rig.buy(2), 2);
    let ctx = rig.sim.context();
    assert_eq!(posted(ctx, TransferKind::Tax), 2);
    let paid = |seller| {
        ctx.world
            .journal
            .records()
            .iter()
            .find(|record| record.payee == seller)
            .unwrap()
            .amount
    };
    assert_eq!((paid(first), paid(second)), (19, 19));
    assert!(ctx.world.journal.foreign_flows().is_empty());
}
