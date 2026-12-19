//! The domestic flow buys a nation's lot (Plan 4m Task 3A, [User 12-13d]).
use super::{enroll_merchant, flow_simulation, isolate_route, run_single_route, stock_markets};
use crate::agents::groups::{KIND_CARRIER, KIND_TRADING_COMPANY};
use crate::agents::{AgentTable, BankState, NobleState};
use crate::economy::markets::{consign_sovereign, is_sovereign, sovereign_seat};
use crate::economy::MarketStore;
use crate::stats::{Account, TransferKind};
use crate::world::NodeTable;
use crate::SimContext;
use fes_core::Fx;

fn crown_of(ctx: &SimContext, node: usize) -> Account {
    let nodes = ctx.services.get::<NodeTable>();
    let nations = ctx.world.get::<BankState>().reserve.len() as i32;
    (0..nations)
        .map(Account::BankReserve)
        .find(|&crown| {
            sovereign_seat(&ctx.world, nodes, crown).map(|s| s.1) == Some(nodes.continent[node])
        })
        .expect("a nation on the route's continent")
}

#[test]
fn aggregated_flow_buys_once_and_respects_its_cutoff() {
    let mut sim = flow_simulation();
    let ctx = sim.context_mut();
    let (route, from, to, source, dest) = isolate_route(ctx, false);
    enroll_merchant(ctx, 0, KIND_TRADING_COMPANY, from as i32);
    // Four units at 10 purchase + 3 toll + 8 flow wage each.
    ctx.world.get_mut::<AgentTable>().cash[0] = 84;
    stock_markets(ctx, from, to, source, dest);
    ctx.world.get_mut::<MarketStore>().lots = Default::default();
    let crown = crown_of(ctx, from);
    // Two lots, so the purchase of 4 is two fills of one nation.
    assert!(consign_sovereign(ctx, source, crown, 2, 10));
    assert!(consign_sovereign(ctx, source, crown, 8, 10));
    let Account::BankReserve(nation) = crown else {
        unreachable!()
    };
    let wallet = ctx.world.get::<BankState>().reserve[nation as usize];
    #[cfg(feature = "testing")]
    crate::economy::sovereign_sales::testing_log::take_paid();
    run_single_route(ctx, route, from, to, Fx::ONE);

    let markets = ctx.world.get::<MarketStore>();
    assert_eq!(markets.owned_by(source, crown), 6);
    let queued: i32 = markets.sovereign_fills().iter().map(|row| row.units).sum();
    assert_eq!(queued, 4);
    let paid: Vec<i64> = ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|r| r.payee == crown && r.kind == TransferKind::Purchase)
        .map(|r| r.amount)
        .collect();
    assert_eq!(paid, [20, 20]);
    let received: i64 = ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|r| r.payee == crown)
        .map(|r| r.amount)
        .sum();
    assert_eq!(received - 40, 12, "beside the sale, the toll of 3 a unit");
    let reserve = ctx.world.get::<BankState>().reserve[nation as usize];
    assert_eq!(reserve - wallet, received);
    #[cfg(feature = "testing")]
    assert_eq!(
        crate::economy::sovereign_sales::testing_log::take_paid(),
        [(nation as usize, 40)]
    );

    // A lot that arrives after the cutoff is neither counted nor quoted before it.
    let cutoff = ctx.world.get::<MarketStore>().lots.arrival_cutoff();
    assert!(consign_sovereign(ctx, source, crown, 5, 10));
    let lots = &ctx.world.get::<MarketStore>().lots;
    let buyer = Account::Merchant(0);
    assert_eq!(lots.open_units_before(source, cutoff, |_| true), 6);
    let fills = lots.quote_open_before(source, buyer, 20, cutoff, |_| true);
    assert_eq!(fills.iter().map(|f| f.units).sum::<i32>(), 6);
}

fn noble_of(ctx: &SimContext, node: usize) -> Account {
    let nodes = ctx.services.get::<NodeTable>();
    let nobles = ctx.world.get::<NobleState>().cash.len() as i32;
    (0..nobles)
        .map(Account::Noble)
        .find(|&noble| {
            sovereign_seat(&ctx.world, nodes, noble).map(|s| s.1) == Some(nodes.continent[node])
        })
        .expect("a noble on the route's continent")
}

/// A foreign route whose source cell (price 25) holds a nation's unit and `ordinary` units of the
/// source households, or, with none, a noble's unit too. Returns (route, from, to, source, crown).
fn import_scene(ctx: &mut SimContext, ordinary: i32) -> (usize, usize, usize, usize, Account) {
    let (route, from, to, source, dest) = isolate_route(ctx, true);
    enroll_merchant(ctx, 0, KIND_CARRIER, from as i32);
    enroll_merchant(ctx, 1, KIND_TRADING_COMPANY, to as i32);
    ctx.world
        .get_mut::<BankState>()
        .international_reserve
        .fill(10_000);
    stock_markets(ctx, from, to, source, dest);
    let (crown, noble) = (crown_of(ctx, from), noble_of(ctx, from));
    let markets = ctx.world.get_mut::<MarketStore>();
    markets.lots = Default::default();
    markets.price[source] = 25;
    markets.price[dest] = 75;
    assert!(consign_sovereign(ctx, source, crown, 1, 25));
    let markets = ctx.world.get_mut::<MarketStore>();
    if ordinary > 0 {
        let households = Account::Households(from as i32);
        assert!(markets.lots.consign_at(source, households, ordinary, 25));
    } else {
        assert!(consign_sovereign(ctx, source, noble, 1, 25));
    }
    (route, from, to, source, crown)
}

/// The import counts and quotes with the closed `units_before` and `quote_before` at its cutoff:
/// sovereign stock alone counts 0 and imports nothing, 1 ordinary unit beside a nation's counts
/// and quotes 1, and with 2 ordinary units beside it the flow imports 1 for 25 (as it does with
/// no sovereign unit at all; 1 ordinary unit alone is too few for this flow to carry).
#[test]
fn import_at_its_cutoff_never_takes_a_sovereign_lot() {
    for ordinary in [0, 1, 2] {
        let mut sim = flow_simulation();
        let ctx = sim.context_mut();
        let (route, from, to, source, crown) = import_scene(ctx, ordinary);
        let buyer = Account::Merchant(1);
        let households = Account::Households(from as i32);
        let lots = &ctx.world.get::<MarketStore>().lots;
        let cutoff = lots.arrival_cutoff();
        assert_eq!(lots.units_before(source, cutoff), ordinary);
        let fills = lots.quote_before(source, buyer, 5, cutoff);
        assert_eq!(fills.iter().map(|f| f.units).sum::<i32>(), ordinary);
        assert!(fills.iter().all(|f| f.owner == households));
        assert_eq!(lots.physical_units(source), ordinary.max(1) + 1);
        run_single_route(ctx, route, from, to, Fx::ONE);
        let bought = i32::from(ordinary == 2);
        assert_import(ctx, (source, crown, buyer), ordinary, bought);
    }
}

/// The nation's unit is still on the shelf and `bought` ordinary units were paid at 25.
fn assert_import(
    ctx: &SimContext,
    (source, crown, buyer): (usize, Account, Account),
    ordinary: i32,
    bought: i32,
) {
    let purchases: i64 = ctx
        .world
        .journal
        .records()
        .iter()
        .filter(|r| r.payer == buyer && r.kind == TransferKind::Purchase)
        .map(|r| r.amount)
        .sum();
    assert_eq!(purchases, i64::from(bought) * 25, "ordinary {ordinary}");
    assert!(!ctx
        .world
        .journal
        .records()
        .iter()
        .any(|r| is_sovereign(r.payee) && r.kind == TransferKind::Purchase));
    let markets = ctx.world.get::<MarketStore>();
    assert_eq!(markets.owned_by(source, crown), 1);
    assert!(markets.sovereign_fills().is_empty());
    assert_eq!(markets.sold_owned[source], bought);
    assert_eq!(
        markets.lots.physical_units(source),
        ordinary.max(1) + 1 - bought
    );
}

/// A noble's lot sold by the domestic flow: each sale moves its coins into the noble's purse in
/// exactly one transfer (the `Account::Noble` arm of the flow's `pay_sellers`).
#[test]
fn aggregated_flow_pays_a_noble_once_per_sale() {
    let mut sim = flow_simulation();
    let ctx = sim.context_mut();
    let (route, from, to, source, dest) = isolate_route(ctx, false);
    enroll_merchant(ctx, 0, KIND_TRADING_COMPANY, from as i32);
    ctx.world.get_mut::<AgentTable>().cash[0] = 84;
    stock_markets(ctx, from, to, source, dest);
    ctx.world.get_mut::<MarketStore>().lots = Default::default();
    let noble = noble_of(ctx, from);
    assert!(consign_sovereign(ctx, source, noble, 10, 10));
    let Account::Noble(house) = noble else {
        unreachable!()
    };
    let purse = ctx.world.get::<NobleState>().cash[house as usize];
    run_single_route(ctx, route, from, to, Fx::ONE);

    let markets = ctx.world.get::<MarketStore>();
    assert_eq!(markets.owned_by(source, noble), 6);
    let records = ctx.world.journal.records();
    let purchases: Vec<(Account, i64)> = records
        .iter()
        .filter(|r| r.payee == noble && r.kind == TransferKind::Purchase)
        .map(|r| (r.payer, r.amount))
        .collect();
    let sales: Vec<(Account, i64)> = ctx
        .world
        .journal
        .goods()
        .iter()
        .filter(|g| g.seller == noble)
        .map(|g| (g.buyer, g.value))
        .collect();
    assert_eq!(purchases, [(Account::Merchant(0), 40)]);
    assert_eq!(sales, purchases, "one transfer per sale");
    let received: i64 = records
        .iter()
        .filter(|r| r.payee == noble)
        .map(|r| r.amount)
        .sum();
    assert_eq!(
        ctx.world.get::<NobleState>().cash[house as usize] - purse,
        received
    );
}
