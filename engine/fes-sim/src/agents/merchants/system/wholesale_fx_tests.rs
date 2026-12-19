use super::*;
use crate::agents::{cargo::merchant_holder, CargoTable, FacilityTable};
use crate::clock::WEEKS_PER_QUARTER;
use crate::economy::HouseholdCash;
use crate::stats::aggregate::Scope;
use crate::stats::office::{office_table, Period, Table};
use crate::stats::visibility::EconomicActor;
use crate::stats::{Account, Sector, TransferKind};
use std::collections::BTreeMap;
use std::sync::Arc;

fn close_until(ctx: &mut SimContext, turn: i32) {
    while ctx.turn() < turn {
        crate::stats::finish_turn(ctx);
        ctx.clock_mut().advance();
    }
}

struct ForeignMarket {
    from: i32,
    route: usize,
    cell: usize,
    seller: usize,
    home: i32,
    local: i32,
}

fn prepare_foreign_market(rig: &mut Rig) -> ForeignMarket {
    let a = rig.group;
    let ctx = rig.sim.context_mut();
    let config = &mut Arc::make_mut(&mut ctx.services.database).config;
    config.exchange_fee = Fx::ZERO;
    config.hedge_fee = Fx::ZERO;
    config.statistics_publish_lag_weeks = 0;
    let nodes = ctx.services.get::<NodeTable>();
    let home = nodes.continent[ctx.world.get::<AgentTable>().home[a] as usize];
    let routes = ctx.services.get::<RouteTable>();
    let markets = ctx.world.get::<MarketStore>();
    let route = (0..routes.from.len())
        .find(|&r| {
            let from = routes.from[r] as usize;
            nodes.continent[from] != home
                && nodes.continent[routes.to[r] as usize] == home
                && markets.market_cell_count[from] > 0
        })
        .expect("a return route from a foreign market");
    let from = routes.from[route];
    let local = nodes.continent[from as usize];
    let cell = markets.market_cell_start[from as usize] as usize;
    let seller = ctx
        .world
        .get::<FacilityTable>()
        .node
        .iter()
        .position(|&n| nodes.continent[n as usize] == local)
        .unwrap();
    let owner = Account::Facility(seller as i32);
    let rates = &mut ctx.world.get_mut::<CurrencyState>().exchange_rate;
    rates[home as usize] = Fx::ONE;
    rates[local as usize] = Fx::from_int(2);
    rig.system.caches.prepare_coins(ctx);
    ctx.services.get_mut::<RouteTable>().base_fee[route] = 8;
    rig.system.caches.route_cost[route] = Fx::ONE_RAW;
    rig.system.caches.route_danger[route] = 0;
    let tolls = ctx.services.get_mut::<NodeTolls>();
    tolls.tariff.fill(0);
    tolls.specialty_surcharge.fill(0);
    let agents = ctx.world.get_mut::<AgentTable>();
    agents.node[a] = from;
    agents.cash[a] = 100;
    let reserves = &mut ctx.world.get_mut::<BankState>().international_reserve;
    reserves[home as usize] = 0;
    reserves[local as usize] = 100;
    let markets = ctx.world.get_mut::<MarketStore>();
    for lot in markets.quote_owned(cell, Account::Genesis, i32::MAX) {
        markets.withdraw_owned(cell, lot.owner, lot.units);
    }
    markets.price[cell] = 10;
    assert!(markets.consign_owned(cell, owner, 10));
    ctx.world.journal.clear();
    ForeignMarket {
        from,
        route,
        cell,
        seller,
        home,
        local,
    }
}

#[test]
fn foreign_purchase_and_later_freight_reconcile_in_their_own_quarters() {
    let mut rig = Rig::new();
    let ForeignMarket {
        from,
        route,
        cell,
        seller,
        home,
        local,
    } = prepare_foreign_market(&mut rig);
    let a = rig.group;
    let ctx = rig.sim.context_mut();
    let owner = Account::Facility(seller as i32);
    let to = ctx.services.get::<RouteTable>().to[route];
    let markets = ctx.world.get::<MarketStore>();
    let good = markets.cell_good[cell];
    let category = markets.good_category[good as usize];
    let worker = ctx.world.household_account_node(from) as usize;
    let worker_start = ctx.world.get::<HouseholdCash>().cash[worker];
    let seller_start = ctx.world.get::<FacilityTable>().cash[seller];
    close_until(ctx, WEEKS_PER_QUARTER - 1);

    rig.with_job(CART, None, false, |job, a| {
        assert!(job.s.cargo_holder.is_empty());
        assert!(job.buy_load(a, from, cell as i32, 4));
    });
    let ctx = rig.sim.context_mut();
    assert_cargo_title(ctx, a, good, cell, owner);
    assert_eq!(
        ctx.world.get::<FacilityTable>().cash[seller] - seller_start,
        40
    );
    assert_eq!(ctx.world.get::<AgentTable>().cash[a], 20);
    let reserves = &ctx.world.get::<BankState>().international_reserve;
    assert_eq!(
        (reserves[home as usize], reserves[local as usize]),
        (80, 60)
    );
    let [sale] = ctx.world.journal.goods() else {
        panic!("one foreign sale")
    };
    assert_eq!((sale.turn, sale.qty, sale.value), (12, 4, 40));
    close_until(ctx, WEEKS_PER_QUARTER);

    rig.with_job(CART, None, false, |job, a| {
        job.depart(a, from, route as i32)
    });
    let ctx = rig.sim.context_mut();
    assert_eq!(ctx.world.get::<AgentTable>().destination[a], to);
    assert_cargo_title(ctx, a, good, cell, owner);
    assert_eq!(ctx.world.get::<AgentTable>().cash[a], 8);
    assert_eq!(
        ctx.world.get::<HouseholdCash>().cash[worker] - worker_start,
        6
    );
    let reserves = &ctx.world.get::<BankState>().international_reserve;
    assert_eq!(
        (reserves[home as usize], reserves[local as usize]),
        (92, 54)
    );
    assert!(ctx.world.journal.goods().is_empty());
    assert_eq!(ctx.world.journal.records().len(), 2);
    assert!(ctx
        .world
        .journal
        .records()
        .iter()
        .all(|r| r.turn == 13 && r.kind == TransferKind::Fee));
    close_until(ctx, 2 * WEEKS_PER_QUARTER);

    assert_published_quarters(ctx, a, home, local, category);
}

fn assert_cargo_title(ctx: &SimContext, merchant: usize, good: i32, cell: usize, seller: Account) {
    assert_eq!(
        ctx.world
            .get::<CargoTable>()
            .quantity_of(merchant_holder(merchant as i32), good),
        4
    );
    assert_eq!(ctx.world.get::<MarketStore>().owned_by(cell, seller), 6);
    let cargo = ctx.world.get::<CargoTable>();
    let lots: Vec<_> = cargo.basis_lots().collect();
    assert_eq!(lots.len(), 1);
    assert_eq!(lots[0].0, merchant_holder(merchant as i32));
    assert_eq!(lots[0].1, good);
    assert_eq!(lots[0].2.units, 4);
    assert_eq!(lots[0].2.basis.unwrap().book, 80);
}

#[test]
fn internal_resale_reconciles_group_basis_between_cargo_and_dealer() {
    resale_reconciles(true);
}

#[test]
fn external_resale_reconciles_buyer_basis_and_seller_cost_even_at_a_loss() {
    resale_reconciles(false);
}

fn resale_reconciles(internal: bool) {
    use crate::agents::groups::KIND_COMPANY;
    use crate::economy::markets::InventoryBasis;
    let mut rig = Rig::new();
    let ctx = rig.sim.context_mut();
    let node = ctx.world.get::<AgentTable>().home[rig.group];
    let dealer = ctx.world.get_mut::<GroupTable>().add_wholesaler(node);
    let company = if internal {
        dealer
    } else {
        ctx.world
            .get_mut::<GroupTable>()
            .add(KIND_COMPANY, node, -1, 0, false)
    };
    rig.system.caches.refresh_insurers(ctx);
    let seller = ctx
        .world
        .get::<FacilityTable>()
        .node
        .iter()
        .position(|&n| n == node)
        .unwrap();
    ctx.world.get_mut::<FacilityTable>().group[seller] = company;
    ctx.world.get_mut::<AgentTable>().group[rig.group] = company;
    let market = ctx.world.get_mut::<MarketStore>();
    let cell = market.market_cell_start[node as usize] as usize;
    for lot in market.quote_owned(cell, Account::Genesis, i32::MAX) {
        market.withdraw_owned(cell, lot.owner, lot.units);
    }
    market.price[cell] = 10;
    let owner = Account::Facility(seller as i32);
    assert!(market.consign_owned_with_basis(
        cell,
        owner,
        10,
        InventoryBasis {
            book: 90,
            group: None,
            tax: None
        }
    ));
    ctx.world.journal.clear();

    rig.with_job(PACK, None, false, |job, a| {
        job.s.cash[a] = 100;
        assert!(job.buy_load(a, node, cell as i32, 10));
        job.x.resale_room.insert(cell, 4);
        job.s.group_cash[dealer as usize] = 32;
        let mut carried = 10;
        job.sell_for_coins(a, node, 0, cell as i32, 8, &mut carried);
        assert_eq!(carried, 6);
    });

    assert_resale_books(rig.sim.context(), cell, (dealer, company), internal);
}

fn assert_resale_books(
    ctx: &SimContext,
    cell: usize,
    (dealer, company): (i32, i32),
    internal: bool,
) {
    use crate::economy::markets::InventoryBasis;
    let market = ctx.world.get::<MarketStore>();
    let sold = market.quote_owned(cell, Account::Genesis, 4);
    assert_eq!((sold[0].owner, sold[0].units), (Account::Group(dealer), 4));
    assert_eq!(
        sold[0].basis.unwrap(),
        InventoryBasis {
            book: 32,
            group: internal.then_some((dealer, 36)),
            tax: None
        }
    );
    let cargo = ctx.world.get::<CargoTable>();
    let (_, _, retained) = cargo.basis_lots().next().unwrap();
    assert_eq!(retained.units, 6);
    assert_eq!(
        retained.basis.unwrap(),
        InventoryBasis {
            book: 60,
            group: Some((company, 54)),
            tax: None
        }
    );
    let costs = ctx.world.journal.external_inventory_costs();
    if internal {
        assert!(costs.is_empty());
    } else {
        let [cost] = costs else {
            panic!("one external seller cost line expected");
        };
        let sale = ctx.world.journal.goods()[cost.goods_index];
        assert_eq!(
            (sale.buyer, sale.qty, sale.value),
            (Account::Group(dealer), 4, 32)
        );
        assert_eq!(cost.group, company);
        assert_eq!(
            cost.basis,
            Some(InventoryBasis {
                book: 40,
                group: Some((company, 36)),
                tax: None
            })
        );
    }
}

fn assert_published_quarters(ctx: &SimContext, a: usize, home: i32, local: i32, category: i32) {
    let history = &ctx.world.stats_history.quarters;
    let home_scope = Scope::Continent(home);
    let local_scope = Scope::Continent(local);
    use Sector::{S11, S14, S2};
    let purchase = TransferKind::Purchase;
    let fee = TransferKind::Fee;
    assert_eq!(
        history[0].by_scope[&home_scope].goods,
        BTreeMap::from([((category, S2, S11), 80)])
    );
    assert_eq!(
        history[0].by_scope[&local_scope].goods,
        BTreeMap::from([((category, S11, S2), 40)])
    );
    for (quarter, scope, lane, value) in [
        (1, home_scope, (S11, S2, purchase), 80),
        (1, local_scope, (S2, S11, purchase), 40),
        (2, home_scope, (S11, S2, fee), 12),
        (2, local_scope, (S2, S14, fee), 6),
    ] {
        let flows = &history[usize::from(quarter - 1)].by_scope[&scope];
        assert_eq!(flows.cash, BTreeMap::from([(lane, value)]));
        if quarter == 2 {
            assert!(flows.goods.is_empty());
        }
        let table = office_table(
            ctx,
            EconomicActor::Merchant(a as i32),
            scope,
            Period::Quarter(1, quarter),
            Table::Sfc,
        )
        .unwrap();
        let mut signed = [0; 6];
        for (_, row) in table.rows {
            assert_eq!(row.iter().sum::<i128>(), 0);
            for (total, v) in signed.iter_mut().zip(row) {
                *total += v;
            }
        }
        let expected = match (quarter, scope == home_scope) {
            (1, true) => [-80, 0, 0, 0, 0, 80],
            (1, false) => [40, 0, 0, 0, 0, -40],
            (2, true) => [-12, 0, 0, 0, 0, 12],
            _ => [0, 0, 0, 6, 0, -6],
        };
        assert_eq!(signed, expected);
    }
}
