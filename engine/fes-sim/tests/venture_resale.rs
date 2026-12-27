//! Returning cargo belongs to the venture until a local dealer pays for it.
use crate::common;

use common::build_sample;
use fes_sim::agents::groups::KIND_WHOLESALER;
use fes_sim::agents::ventures::VentureSystem;
use fes_sim::agents::{GroupTable, VentureTable};
use fes_sim::economy::{HouseholdCash, MarketStore};
use fes_sim::stats::losses::{CarryingLossCause, CarryingLossKey};
use fes_sim::stats::Account;
use fes_sim::{System, TierSchedule};

#[test]
fn a_wreck_writes_off_the_funded_cargo_once_without_a_delivery() {
    let mut sim = build_sample(&[]);
    let ctx = sim.context_mut();
    let turn = ctx.turn();
    let voyages = ctx.world.get_mut::<VentureTable>();
    voyages.sail_until.fill(i32::MAX);
    voyages.sail_until[0] = turn;
    voyages.good[0] = 0;
    voyages.units[0] = 4;
    voyages.lost[0] = 1;
    voyages.stake[0] = 2_100;
    voyages.cargo_source[0] = voyages.far[0] + 1;
    let key = CarryingLossKey {
        node: voyages.port[0],
        good: 0,
        owner: Account::Venture(0),
        group: None,
        currency: voyages.continent[0],
        cause: CarryingLossCause::SeaWreck,
    };
    VentureSystem.execute(ctx).unwrap();
    let loss = &ctx.world.inventory_write_offs().current[&key];
    assert_eq!((loss.known_units, loss.legal_cost), (4, 2_100));
    assert!(ctx
        .world
        .venture_freight
        .quarter(1, 1)
        .unwrap()
        .delivered
        .is_empty());
    assert_eq!(ctx.world.get::<VentureTable>().cargo_source[0], 0);
}

#[test]
fn returning_venture_keeps_unfunded_units_and_settles_a_partial_bid() {
    let mut sim = build_sample(&["markets.trader_spread_permille,200"]);
    let ctx = sim.context_mut();
    ctx.schedule = TierSchedule::every_turn();
    let turn = ctx.turn();
    let port = ctx.world.get::<VentureTable>().port[0];
    let market = ctx.world.get::<MarketStore>();
    let cell = market.market_cell_start[port as usize] as usize;
    assert!(market.market_cell_count[port as usize] > 0);
    let good = market.cell_good[cell];
    let group = ctx.world.get_mut::<GroupTable>();
    let dealer = (0..group.count())
        .find(|&g| group.kind[g] == KIND_WHOLESALER && group.node[g] == port)
        .unwrap_or_else(|| group.add_wholesaler(port) as usize);
    group.cash[dealer] = 0;
    let buyer = Account::Group(dealer as i32);
    let seller = Account::Venture(0);
    let payer = Account::Households(port).node(&ctx.world) as usize;
    let cash = ctx.world.get_mut::<HouseholdCash>();
    cash.cash[payer] = 10_000_000;
    cash.pending_units[cell] = 1000;
    let market = ctx.world.get_mut::<MarketStore>();
    market.price[cell] = 1_000;
    for lot in market.quote_owned(cell, Account::Genesis, i32::MAX) {
        market.withdraw_owned(cell, lot.owner, lot.units);
    }
    let voyages = ctx.world.get_mut::<VentureTable>();
    let source = voyages.far[0];
    voyages.sail_until.fill(i32::MAX);
    voyages.sail_until[0] = turn;
    voyages.good[0] = good;
    voyages.units[0] = 4;
    voyages.lost[0] = 0;
    voyages.cash[0] = 2_000;
    voyages.proceeds[0] = 0;
    voyages.cargo_source[0] = source + 1;

    VentureSystem.execute(ctx).unwrap();
    assert_eq!(ctx.world.get::<VentureTable>().units[0], 4);
    assert_eq!(ctx.world.get::<VentureTable>().cash[0], 2_000);
    assert_eq!(ctx.world.get::<MarketStore>().owned_by(cell, buyer), 0);
    assert!(ctx
        .world
        .venture_freight
        .quarter(1, 1)
        .unwrap()
        .delivered
        .is_empty());

    ctx.world.get_mut::<GroupTable>().cash[dealer] = 1_900;
    VentureSystem.execute(ctx).unwrap();
    let voyages = ctx.world.get::<VentureTable>();
    assert_eq!(
        (voyages.units[0], voyages.cash[0], voyages.proceeds[0]),
        (2, 3_800, 1_800)
    );
    assert_eq!(ctx.world.get::<GroupTable>().cash[dealer], 100);
    assert_eq!(ctx.world.get::<MarketStore>().owned_by(cell, buyer), 2);
    assert_eq!(
        ctx.world.venture_freight.quarter(1, 1).unwrap().delivered[&(source, port, good)],
        2
    );
    let goods = ctx.world.journal.goods().last().unwrap();
    assert_eq!(
        (goods.seller, goods.buyer, goods.qty, goods.value),
        (seller, buyer, 2, 1_800)
    );
    VentureSystem.execute(ctx).unwrap();
    assert_eq!(
        ctx.world.venture_freight.quarter(1, 1).unwrap().delivered[&(source, port, good)],
        2
    );
    // Older saves can have delivering cargo without a recorded loading market.
    ctx.world.get_mut::<VentureTable>().cargo_source[0] = 0;
    ctx.world.get_mut::<GroupTable>().cash[dealer] = 1_800;
    VentureSystem.execute(ctx).unwrap();
    let freight = &ctx.world.venture_freight.quarter(1, 1).unwrap().delivered;
    assert_eq!(
        (freight[&(source, port, good)], freight[&(-1, port, good)]),
        (2, 2)
    );
}
