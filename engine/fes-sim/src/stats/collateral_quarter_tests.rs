use super::aggregate::Scope;
use super::office::{office_table, Period, Table};
use super::production_accounts::{Observation, ProductionClass};
use super::visibility::EconomicActor;
use super::{finish_turn, Account, Sector, TransferKind};
use crate::agents::credit::{fill_pledged, issue_bill, CollateralOrder};
use crate::agents::groups::{KIND_PRIVATE_ENTERPRISE, KIND_WHOLESALER};
use crate::agents::seeding::continent_money;
use crate::agents::{BankState, BillRoom, FacilityTable, GroupTable};
use crate::economy::{CurrencyState, MarketStore};
use crate::world::{NodeBanks, NodeTable};
use crate::SimContext;
use fes_core::{Fx, WorldLevel};
use std::collections::BTreeMap;
use std::sync::Arc;

fn currency_balances(ctx: &SimContext) -> Vec<i64> {
    let nodes = ctx.services.get::<NodeTable>();
    (0..nodes.continent_count() as usize)
        .map(|c| continent_money(&ctx.world, nodes, c))
        .collect()
}

fn balances(ctx: &SimContext, parties: [Account; 4]) -> [i64; 4] {
    let mut cash = [0; 4];
    for (account, coins) in Account::balances(&ctx.world) {
        if let Some(i) = parties.iter().position(|p| *p == account) {
            cash[i] += coins;
        }
    }
    cash
}

type CashFlows = BTreeMap<(Sector, Sector, TransferKind), i64>;

struct SaleMarket {
    parties: [Account; 4],
    cell: usize,
    node: i32,
    good: i32,
    category: i32,
    nation: i32,
    scope: Scope,
}

fn prepare_market(ctx: &mut SimContext) -> SaleMarket {
    let config = &mut Arc::make_mut(&mut ctx.services.database).config;
    config.bill_cap_weeks = 8;
    config.bill_discount = Fx::from_permille(20);
    config.bill_bank_floor = Fx::ZERO;
    config.statistics_publish_lag_weeks = 0;
    let nodes = ctx.services.get::<NodeTable>();
    let markets = ctx.world.get::<MarketStore>();
    let facilities = ctx.world.get::<FacilityTable>();
    let (f, &node) = facilities
        .node
        .iter()
        .enumerate()
        .find(|&(_, &node)| {
            nodes.ancestor_at(node, WorldLevel::Nation) >= 0
                && markets.market_cell_count[node as usize] > 0
        })
        .unwrap();
    let nation = ctx.services.get::<NodeBanks>().nation_of(nodes, node);
    let scope = Scope::Nation(nodes.ancestor_at(node, WorldLevel::Nation));
    let cell = markets.market_cell_start[node as usize] as usize;
    let good = markets.cell_good[cell];
    let category = markets.good_category[good as usize];
    let groups = ctx.world.get_mut::<GroupTable>();
    let buyer = groups.add(KIND_PRIVATE_ENTERPRISE, node, -1, 120, false);
    let operator = (0..groups.count())
        .find(|&g| groups.kind[g] == KIND_WHOLESALER && groups.node[g] == node)
        .map(|g| g as i32)
        .unwrap_or_else(|| groups.add_wholesaler(node));
    let facilities = ctx.world.get_mut::<FacilityTable>();
    if facilities.group[f] < 0 {
        facilities.group[f] = operator;
    }
    let parties = [
        Account::Facility(f as i32),
        Account::Group(buyer),
        Account::Group(operator),
        Account::BankReserve(nation),
    ];
    let bank = ctx.world.get_mut::<BankState>();
    bank.reserve[nation as usize] = bank.player_deposit[nation as usize] + 98;
    let room = ctx.world.get_mut::<BillRoom>();
    room.room[nation as usize] = 100;
    room.bank_room[nation as usize] = 98;
    ctx.world.journal.clear();
    SaleMarket {
        parties,
        cell,
        node,
        good,
        category,
        nation,
        scope,
    }
}

fn produce_collateral(ctx: &mut SimContext, market: &SaleMarket) {
    let (node, cell, good, seller) = (market.node, market.cell, market.good, market.parties[0]);
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.price[cell] = 20;
    assert!(markets.consign_owned(cell, seller, 10));
    let rates = ctx.world.get::<CurrencyState>().exchange_rate.clone();
    ctx.world.production_evidence.current.record(
        ctx.services.get::<NodeTable>(),
        &rates,
        node,
        0,
        Observation::goods(ProductionClass::FacilityOutput, good, 10, Some(200)),
    );
}

fn pledge_collateral(ctx: &mut SimContext, market: &SaleMarket) -> u64 {
    let [seller, _, _, lender] = market.parties;
    let cell = market.cell;
    let id = issue_bill(ctx, cell, seller, lender, 10, 100, true).unwrap();
    let secured = ctx
        .world
        .get::<BillRoom>()
        .secured
        .iter()
        .find(|b| b.id == id)
        .unwrap();
    assert_eq!(
        (
            secured.borrower,
            secured.lender,
            secured.advance,
            secured.balance
        ),
        (seller, lender, 98, 100)
    );
    assert_eq!(ctx.world.get::<MarketStore>().pledged_units(id), 10);
    assert!(!ctx
        .world
        .get_mut::<MarketStore>()
        .pledge(cell, seller, 1, id + 1));
    id
}

fn sell_collateral(ctx: &mut SimContext, market: &SaleMarket, id: u64) {
    let buyer = market.parties[1];
    let cell = market.cell;
    assert!(fill_pledged(
        ctx,
        id,
        CollateralOrder {
            buyer,
            units: 10,
            price: 12,
            commission: 2,
            storage: 3
        }
    ));
    assert!(ctx.world.get::<BillRoom>().secured.is_empty());
    let markets = ctx.world.get::<MarketStore>();
    assert_eq!(
        (markets.pledged_units(id), markets.owned_by(cell, buyer)),
        (0, 10)
    );
    let goods = ctx.world.journal.goods();
    assert_eq!(goods.len(), 1);
    assert_eq!((goods[0].qty, goods[0].value), (10, 120));
}

fn close_week(ctx: &mut SimContext, weekly_cash: &mut CashFlows) {
    let groups = ctx.world.get::<GroupTable>();
    for r in ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|r| r.turn == ctx.turn())
    {
        *weekly_cash
            .entry((r.payer.sector(groups), r.payee.sector(groups), r.kind))
            .or_default() += r.amount;
    }
    finish_turn(ctx);
    ctx.clock_mut().turn += 1;
}

fn assert_published_flows(ctx: &SimContext, market: &SaleMarket, q: u8, weekly_cash: &CashFlows) {
    use Sector::{S11, S13};
    use TransferKind::{Interest, Loan, MarketCommission, Purchase, Repay, StorageFee};

    let scope = market.scope;
    let category = market.category;
    let period = Period::Quarter(1, q);
    let published = period
        .published(&ctx.world.stats_history, ctx.turn(), 0)
        .unwrap();
    let flows = &published.by_scope[&scope];
    assert_eq!(&flows.cash, weekly_cash);
    if q == 1 {
        assert_eq!(flows.cash, BTreeMap::from([((S13, S11, Loan), 98)]));
        assert!(flows.goods.is_empty());
    } else {
        assert_eq!(
            flows.cash,
            BTreeMap::from([
                ((S11, S11, Purchase), 120),
                ((S11, S11, MarketCommission), 2),
                ((S11, S11, StorageFee), 3),
                ((S11, S13, Repay), 98),
                ((S11, S13, Interest), 2),
            ])
        );
        assert_eq!(flows.goods, BTreeMap::from([((category, S11, S11), 120)]));
    }
    let output = ctx.world.production_evidence.quarters.back().unwrap();
    assert!(output.complete());
    let goods_made = output
        .by_industry(ctx.services.get::<NodeTable>(), scope)
        .into_iter()
        .filter(|((_, class), _)| *class == ProductionClass::FacilityOutput)
        .map(|(_, row)| row.quantity)
        .sum::<i64>();
    assert_eq!(goods_made, if q == 1 { 10 } else { 0 });
}

fn assert_published_sfc(ctx: &SimContext, market: &SaleMarket, q: u8, movement: [i64; 4]) {
    let (nation, scope, period) = (market.nation, market.scope, Period::Quarter(1, q));
    let table = office_table(ctx, EconomicActor::Bank(nation), scope, period, Table::Sfc).unwrap();
    let mut columns = [0; 6];
    for (_, cells) in table.rows {
        assert_eq!(cells.iter().sum::<i128>(), 0);
        for (column, cell) in columns.iter_mut().zip(cells) {
            *column += cell;
        }
    }
    assert_eq!(
        columns,
        [
            i128::from(movement[..3].iter().sum::<i64>()),
            0,
            i128::from(movement[3]),
            0,
            0,
            0
        ]
    );
}

#[test]
fn funded_collateral_reconciles_weekly_cash_to_two_published_quarters() {
    let mut sim = super::journal_tests::fixture();
    let ctx = sim.context_mut();
    let market = prepare_market(ctx);
    let coins = currency_balances(ctx);
    let opening = balances(ctx, market.parties);
    let mut q1 = CashFlows::new();
    for _ in 0..11 {
        close_week(ctx, &mut q1);
    }
    produce_collateral(ctx, &market);
    close_week(ctx, &mut q1);
    let bill = pledge_collateral(ctx, &market);
    close_week(ctx, &mut q1);
    let after_advance = balances(ctx, market.parties);
    let movement = std::array::from_fn(|i| after_advance[i] - opening[i]);
    assert_eq!(movement, [98, 0, 0, -98]);
    assert_eq!(currency_balances(ctx), coins);
    assert_published_flows(ctx, &market, 1, &q1);
    assert_published_sfc(ctx, &market, 1, movement);

    let mut q2 = CashFlows::new();
    sell_collateral(ctx, &market, bill);
    for _ in 0..13 {
        close_week(ctx, &mut q2);
    }
    let closing = balances(ctx, market.parties);
    let movement = std::array::from_fn(|i| closing[i] - after_advance[i]);
    assert_eq!(movement, [15, -120, 5, 100]);
    assert_eq!(currency_balances(ctx), coins);
    assert_published_flows(ctx, &market, 2, &q2);
    assert_published_sfc(ctx, &market, 2, movement);
}
