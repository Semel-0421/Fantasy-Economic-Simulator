//! The domestic flow buys a nation's lot (Plan 4m Task 3A, [User 12-13d]).
use super::{enroll_merchant, flow_simulation, isolate_route, run_single_route, stock_markets};
use crate::agents::groups::KIND_TRADING_COMPANY;
use crate::agents::{AgentTable, BankState};
use crate::economy::markets::{consign_sovereign, sovereign_seat};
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
    assert!(consign_sovereign(ctx, source, crown, 10, 10));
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
    assert_eq!(paid, [40]);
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
